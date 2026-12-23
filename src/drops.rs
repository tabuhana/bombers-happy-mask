// Pictures dragged onto the window from anywhere. GPUI's own drop target only takes files out of a folder. A browser, or
// Discord, hands over a picture that isn't a file yet, so this one takes its place and takes both.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use windows::Win32::Foundation::{HGLOBAL, HWND, POINT, POINTL, S_OK};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, CoCreateInstance, DVASPECT_CONTENT, FORMATETC, IDataObject, IStream, STGMEDIUM, TYMED_HGLOBAL, TYMED_ISTREAM,
};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{
    CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, CLSID_DragDropHelper, DragQueryFileW, FILEGROUPDESCRIPTORW, HDROP, IDropTargetHelper,
};
use windows::core::{PCWSTR, Ref, implement};

// A picture bigger than this is let go of.
const LARGEST: usize = 200 << 20;

pub enum Given {
    Path(PathBuf),
    Bytes(Vec<u8>),
}

// Where it is, in the window's own units, and how many there are.
pub enum Carried {
    Over { at: (f32, f32), many: usize },
    Gone,
    Dropped { at: (f32, f32), given: Vec<Given> },
}

// Only Home takes pictures. Elsewhere the mouse shows that it can't be dropped.
static WELCOME: AtomicBool = AtomicBool::new(false);

pub fn welcome(yes: bool) {
    WELCOME.store(yes, Ordering::Relaxed);
}

#[implement(IDropTarget)]
struct Catcher {
    window: HWND,
    tell: UnboundedSender<Carried>,
    // Shows what is being carried under the mouse, as in a folder.
    helper: Option<IDropTargetHelper>,
    many: Cell<usize>,
}

pub fn start(window: isize) -> anyhow::Result<UnboundedReceiver<Carried>> {
    let window = HWND(window as _);
    let (tell, carried) = unbounded();
    unsafe {
        let helper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok();
        let catcher: IDropTarget = Catcher { window, tell, helper, many: Cell::new(0) }.into();
        RevokeDragDrop(window)?;
        RegisterDragDrop(window, &catcher)?;
        #[cfg(feature = "pictures")]
        by_hand::CATCHER.with(|kept| kept.replace(Some(catcher)));
    }
    Ok(carried)
}

fn wants(format: u16, nth: i32, how: i32) -> FORMATETC {
    FORMATETC { cfFormat: format, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: nth, tymed: how as u32 }
}

fn named(format: PCWSTR) -> u16 {
    unsafe { RegisterClipboardFormatW(format) as u16 }
}

fn has(data: &IDataObject, format: u16) -> bool {
    unsafe { data.QueryGetData(&wants(format, -1, TYMED_HGLOBAL.0)) == S_OK }
}

fn memory(from: HGLOBAL) -> Vec<u8> {
    unsafe {
        let start = GlobalLock(from);
        if start.is_null() {
            return Vec::new();
        }
        let bytes = std::slice::from_raw_parts(start as *const u8, GlobalSize(from).min(LARGEST)).to_vec();
        let _ = GlobalUnlock(from);
        bytes
    }
}

fn stream(from: &IStream) -> Vec<u8> {
    let (mut all, mut part) = (Vec::new(), vec![0u8; 1 << 16]);
    while all.len() < LARGEST {
        let mut read = 0;
        let went = unsafe { from.Read(part.as_mut_ptr().cast(), part.len() as u32, Some(&mut read)) };
        if went.is_err() || read == 0 {
            break;
        }
        all.extend_from_slice(&part[..read as usize]);
    }
    all
}

fn take<T>(data: &IDataObject, what: FORMATETC, read: impl FnOnce(&STGMEDIUM) -> T) -> Option<T> {
    unsafe {
        let mut held = data.GetData(&what).ok()?;
        let taken = read(&held);
        ReleaseStgMedium(&mut held);
        Some(taken)
    }
}

fn files(data: &IDataObject) -> Vec<PathBuf> {
    let read = |held: &STGMEDIUM| unsafe {
        let list = HDROP(held.u.hGlobal.0);
        let many = DragQueryFileW(list, u32::MAX, None);
        let name = |nth| {
            let mut name = vec![0u16; DragQueryFileW(list, nth, None) as usize + 1];
            let long = DragQueryFileW(list, nth, Some(&mut name)) as usize;
            PathBuf::from(String::from_utf16_lossy(&name[..long]))
        };
        (0..many).map(name).collect()
    };
    take(data, wants(CF_HDROP.0, -1, TYMED_HGLOBAL.0), read).unwrap_or_default()
}

// How many pictures come along that aren't files yet.
fn unsaved(data: &IDataObject) -> usize {
    let list = take(data, wants(named(CFSTR_FILEDESCRIPTORW), -1, TYMED_HGLOBAL.0), |held| memory(unsafe { held.u.hGlobal }));
    let Some(list) = list.filter(|list| list.len() >= size_of::<FILEGROUPDESCRIPTORW>()) else { return 0 };
    u32::from_le_bytes([list[0], list[1], list[2], list[3]]) as usize
}

fn unsaved_one(data: &IDataObject, nth: usize) -> Option<Vec<u8>> {
    let how = TYMED_ISTREAM.0 | TYMED_HGLOBAL.0;
    let read = |held: &STGMEDIUM| unsafe {
        if held.tymed == TYMED_ISTREAM.0 as u32 { held.u.pstm.as_ref().map(stream).unwrap_or_default() } else { memory(held.u.hGlobal) }
    };
    take(data, wants(named(CFSTR_FILECONTENTS), nth as i32, how), read).filter(|bytes| !bytes.is_empty())
}

fn all(data: &IDataObject) -> Vec<Given> {
    let files = files(data);
    if !files.is_empty() {
        return files.into_iter().map(Given::Path).collect();
    }
    (0..unsaved(data)).filter_map(|nth| unsaved_one(data, nth)).map(Given::Bytes).collect()
}

impl Catcher_Impl {
    fn place(&self, at: &POINTL) -> (f32, f32) {
        let mut at = POINT { x: at.x, y: at.y };
        let scale = unsafe {
            let _ = ScreenToClient(self.window, &mut at);
            GetDpiForWindow(self.window).max(1) as f32 / 96.0
        };
        (at.x as f32 / scale, at.y as f32 / scale)
    }

    // What the mouse says about dropping here, and what Home is told.
    fn over(&self, at: &POINTL) -> DROPEFFECT {
        let many = self.many.get();
        if many == 0 || !WELCOME.load(Ordering::Relaxed) {
            let _ = self.tell.unbounded_send(Carried::Gone);
            return DROPEFFECT_NONE;
        }
        let _ = self.tell.unbounded_send(Carried::Over { at: self.place(at), many });
        DROPEFFECT_COPY
    }
}

impl IDropTarget_Impl for Catcher_Impl {
    fn DragEnter(&self, data: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let data = data.ok()?;
        self.many.set(if has(data, CF_HDROP.0) { files(data).len() } else { unsaved(data) });
        let does = self.over(at);
        unsafe {
            *effect = does;
            if let Some(helper) = &self.helper {
                let _ = helper.DragEnter(self.window, data, &POINT { x: at.x, y: at.y }, does);
            }
        }
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let does = self.over(at);
        unsafe {
            *effect = does;
            if let Some(helper) = &self.helper {
                let _ = helper.DragOver(&POINT { x: at.x, y: at.y }, does);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        let _ = self.tell.unbounded_send(Carried::Gone);
        if let Some(helper) = &self.helper {
            let _ = unsafe { helper.DragLeave() };
        }
        Ok(())
    }

    fn Drop(&self, data: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let data = data.ok()?;
        let does = self.over(at);
        unsafe {
            *effect = does;
            if let Some(helper) = &self.helper {
                let _ = helper.Drop(data, &POINT { x: at.x, y: at.y }, does);
            }
        }
        if does == DROPEFFECT_COPY {
            let _ = self.tell.unbounded_send(Carried::Dropped { at: self.place(at), given: all(data) });
        }
        Ok(())
    }
}

// For the self-check: the same calls Windows makes, with the real mouse left alone.
#[cfg(feature = "pictures")]
pub mod by_hand {
    use std::cell::RefCell;
    use std::mem::ManuallyDrop;
    use std::path::Path;

    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::System::Com::STGMEDIUM_0;
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc};
    use windows::Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateDataObject, SHCreateItemFromParsingName, SHCreateMemStream};
    use windows::core::HSTRING;

    use super::*;

    thread_local! {
        pub static CATCHER: RefCell<Option<IDropTarget>> = const { RefCell::new(None) };
    }

    #[derive(Clone, Copy, PartialEq)]
    pub enum Step {
        Enter,
        Over,
        Leave,
        Drop,
    }

    // A file out of a folder, as Explorer hands it over.
    pub fn file(path: &Path) -> anyhow::Result<IDataObject> {
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(std::path::absolute(path)?.as_path()), None)?;
            Ok(item.BindToHandler(None, &BHID_DataObject)?)
        }
    }

    // A picture that is only bytes, as a browser hands it over.
    pub fn bytes(bytes: &[u8]) -> anyhow::Result<IDataObject> {
        unsafe {
            let data: IDataObject = SHCreateDataObject(None, None, None)?;
            let list = GlobalAlloc(GMEM_MOVEABLE, size_of::<FILEGROUPDESCRIPTORW>())?;
            GlobalLock(list).cast::<FILEGROUPDESCRIPTORW>().write_unaligned(FILEGROUPDESCRIPTORW { cItems: 1, ..Default::default() });
            let _ = GlobalUnlock(list);
            let held = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: list }, ..Default::default() };
            data.SetData(&wants(named(CFSTR_FILEDESCRIPTORW), -1, TYMED_HGLOBAL.0), &held, true)?;
            let u = STGMEDIUM_0 { pstm: ManuallyDrop::new(SHCreateMemStream(Some(bytes))) };
            let held = STGMEDIUM { tymed: TYMED_ISTREAM.0 as u32, u, ..Default::default() };
            data.SetData(&wants(named(CFSTR_FILECONTENTS), 0, TYMED_ISTREAM.0), &held, true)?;
            Ok(data)
        }
    }

    // Whether the window would take it there.
    pub fn go(step: Step, data: &IDataObject, window: isize, at: (f32, f32)) -> anyhow::Result<bool> {
        let window = HWND(window as _);
        let catcher = CATCHER.with(|kept| kept.borrow().clone()).ok_or_else(|| anyhow::anyhow!("nothing takes drops"))?;
        let (mut effect, none) = (DROPEFFECT_COPY, MODIFIERKEYS_FLAGS(0));
        unsafe {
            let scale = GetDpiForWindow(window) as f32 / 96.0;
            let mut point = POINT { x: (at.0 * scale) as i32, y: (at.1 * scale) as i32 };
            let _ = ClientToScreen(window, &mut point);
            let point = POINTL { x: point.x, y: point.y };
            match step {
                Step::Enter => catcher.DragEnter(data, none, point, &mut effect)?,
                Step::Over => catcher.DragOver(none, point, &mut effect)?,
                Step::Leave => catcher.DragLeave()?,
                Step::Drop => catcher.Drop(data, none, point, &mut effect)?,
            }
        }
        Ok(effect == DROPEFFECT_COPY)
    }
}
