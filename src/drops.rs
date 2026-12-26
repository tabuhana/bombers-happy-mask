// Pictures and other files dragged onto the window from anywhere. GPUI's own drop target only takes files out of a folder. A browser, or
// Discord, hands over a picture that isn't a file yet, so this one takes its place and takes both.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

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
    CFSTR_FILECONTENTS, CFSTR_FILEDESCRIPTORW, CLSID_DragDropHelper, DragQueryFileW, FILEDESCRIPTORW, HDROP, IDropTargetHelper,
};
use windows::core::{PCWSTR, Ref, implement};

use crate::studio::is_drawing;
use crate::tree::Rect;

// A picture bigger than this is let go of.
const LARGEST: usize = 200 << 20;

pub enum Given {
    Path(PathBuf),
    // Not a file yet, and what it would be called.
    Bytes { name: String, bytes: Vec<u8> },
}

// Where it is on disk, so any program can be told. What isn't anywhere yet is put with Bombers' own.
pub fn keep(given: Given) -> anyhow::Result<PathBuf> {
    let (name, bytes) = match given {
        Given::Path(path) => return Ok(path),
        Given::Bytes { name, bytes } => (name, bytes),
    };
    let folder = crate::saves().join("dropped");
    std::fs::create_dir_all(&folder)?;
    put(&folder, &file_name(&name, &bytes), &bytes)
}

// A name that can be one on Windows. Whoever hands it over has no say in the folder.
fn file_name(name: &str, bytes: &[u8]) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = name.chars().map(|letter| if letter.is_control() || "<>:\"|?*".contains(letter) { '-' } else { letter }).collect();
    let name = name.trim_matches([' ', '.']);
    let (stem, kind) = name.rsplit_once('.').filter(|(stem, _)| !stem.is_empty()).map_or((name, None), |(stem, kind)| (stem, Some(kind)));
    // Room is left for the folder, and for a number.
    let stem: String = stem.chars().take(100).collect();
    let stem = if stem.is_empty() { "picture".into() } else { stem };
    let photo = || image::guess_format(bytes).ok().and_then(|format| format.extensions_str().first().copied());
    let found = || photo().or_else(|| is_drawing(bytes).then_some("svg"));
    match kind.or_else(found) {
        Some(kind) => format!("{stem}.{kind}"),
        None => stem,
    }
}

// The same thing dropped twice is one file.
fn put(folder: &Path, name: &str, bytes: &[u8]) -> anyhow::Result<PathBuf> {
    let (stem, kind) = name.rsplit_once('.').map_or((name, String::new()), |(stem, kind)| (stem, format!(".{kind}")));
    for nth in 1.. {
        let path = folder.join(if nth == 1 { name.into() } else { format!("{stem} {nth}{kind}") });
        match std::fs::read(&path) {
            Ok(there) if there == bytes => return Ok(path),
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                std::fs::write(&path, bytes)?;
                return Ok(path);
            }
            Err(error) => return Err(error.into()),
        }
    }
    unreachable!("there is always another number")
}

// Where it is, in the window's own units, and how many there are.
pub enum Carried {
    Over { at: (f32, f32), many: usize },
    Gone,
    Dropped { at: (f32, f32), given: Vec<Given> },
}

// The parts of the window that take things. Elsewhere the mouse shows that it can't be dropped.
static WELCOME: Mutex<Vec<Rect>> = Mutex::new(Vec::new());

pub fn welcome(places: Vec<Rect>) {
    *WELCOME.lock().expect("nobody broke it") = places;
}

fn is_welcome((x, y): (f32, f32)) -> bool {
    WELCOME.lock().expect("nobody broke it").iter().any(|place| place.has(x, y))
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

// What comes along that isn't a file yet, by name.
fn unsaved(data: &IDataObject) -> Vec<String> {
    let list = take(data, wants(named(CFSTR_FILEDESCRIPTORW), -1, TYMED_HGLOBAL.0), |held| memory(unsafe { held.u.hGlobal }));
    let list = list.unwrap_or_default();
    let Some((many, list)) = list.split_first_chunk() else { return Vec::new() };
    let name = |one: &[u8]| {
        let name = unsafe { one.as_ptr().cast::<FILEDESCRIPTORW>().read_unaligned() }.cFileName;
        let long = name.iter().position(|letter| *letter == 0).unwrap_or(name.len());
        String::from_utf16_lossy(&name[..long])
    };
    list.chunks_exact(size_of::<FILEDESCRIPTORW>()).take(u32::from_le_bytes(*many) as usize).map(name).collect()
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
    let bytes = |(nth, name)| Some(Given::Bytes { name, bytes: unsaved_one(data, nth)? });
    unsaved(data).into_iter().enumerate().filter_map(bytes).collect()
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

    // What the mouse says about dropping here, and what the window is told.
    fn over(&self, at: &POINTL) -> DROPEFFECT {
        let (many, at) = (self.many.get(), self.place(at));
        if many == 0 || !is_welcome(at) {
            let _ = self.tell.unbounded_send(Carried::Gone);
            return DROPEFFECT_NONE;
        }
        let _ = self.tell.unbounded_send(Carried::Over { at, many });
        DROPEFFECT_COPY
    }
}

impl IDropTarget_Impl for Catcher_Impl {
    fn DragEnter(&self, data: Ref<'_, IDataObject>, _: MODIFIERKEYS_FLAGS, at: &POINTL, effect: *mut DROPEFFECT) -> windows::core::Result<()> {
        let data = data.ok()?;
        self.many.set(if has(data, CF_HDROP.0) { files(data).len() } else { unsaved(data).len() });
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
    use windows::Win32::UI::Shell::{BHID_DataObject, FILEGROUPDESCRIPTORW, IShellItem, SHCreateDataObject, SHCreateItemFromParsingName, SHCreateMemStream};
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
    pub fn bytes(name: &str, bytes: &[u8]) -> anyhow::Result<IDataObject> {
        unsafe {
            let mut one = FILEDESCRIPTORW::default();
            let mut letters = [0; 260];
            letters.iter_mut().zip(name.encode_utf16()).for_each(|(to, letter)| *to = letter);
            one.cFileName = letters;
            let data: IDataObject = SHCreateDataObject(None, None, None)?;
            let list = GlobalAlloc(GMEM_MOVEABLE, size_of::<FILEGROUPDESCRIPTORW>())?;
            GlobalLock(list).cast::<FILEGROUPDESCRIPTORW>().write_unaligned(FILEGROUPDESCRIPTORW { cItems: 1, fgd: [one] });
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_elsewhere_can_be_a_file() {
        let png = b"\x89PNG\r\n\x1a\n";
        for (name, wanted) in [
            ("lake.png", "lake.png"),
            ("../../sneaky.png", "sneaky.png"),
            ("what?: a \"lake\".jpg", "what-- a -lake-.jpg"),
            ("pasted", "pasted.png"),
            ("", "picture.png"),
        ] {
            assert_eq!(file_name(name, png), wanted);
        }
    }

    #[test]
    fn nothing_dropped_goes_over_something_else() {
        let folder = std::env::temp_dir().join(format!("happy-mask-drops-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let names = [&b"one"[..], b"two", b"one"].map(|bytes| put(&folder, "a.png", bytes).unwrap());
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(names, ["a.png", "a 2.png", "a.png"].map(|name| folder.join(name)));
    }
}
