// The pages of apps that were added with Link, one to a pane. Link's own web view shows them, closed off from everything else, in a
// window of ours that lies under GPUI's drawing and is seen through a hole in it. Nothing of ours goes into such a page.
// All of it runs from the games' window's own message, like the other web views (see `play.rs`).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use futures::channel::mpsc::UnboundedSender;
use link_window::{Holding, How, Pane};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::play::{self, Key};

pub use link_window::News as Said;

const HOST: PCWSTR = w!("HappyMaskAdded");
const PROGRAM: &str = "bottle.exe";
// Where Link keeps its apps, for a check that has its own.
const FOLDER: &str = "LINK_HOME";

pub enum Order {
    // It is ready, and its page can be opened in the pane of that number. The colour is there until the page is.
    Open { holding: Box<Holding>, back: u32, quiet: bool },
    // Where it is in the window, in the screen's own dots, and how big its page is, which is what it is going to be.
    Fit { at: [i32; 4], page: (i32, i32) },
    Show(bool),
    Quiet(bool),
    // Over the other ones.
    Raise,
    Close,
}

#[derive(Debug, PartialEq)]
pub enum News {
    Said(Said),
    // One of Bombers' own keys was pressed in a page, by its place among the ones that were told.
    Key(usize),
}

struct Seat {
    host: HWND,
    // Closed before its window is.
    pane: Pane,
    at: [i32; 4],
    page: (i32, i32),
}

struct All {
    parent: HWND,
    // The lowest of the other web views. These lie under that.
    under: HWND,
    checking: bool,
    tell: UnboundedSender<play::News>,
    seats: BTreeMap<u32, Seat>,
    keys: Vec<Key>,
    // The one that has the keys.
    entered: Option<u32>,
    has_mouse: bool,
}

thread_local! {
    static ALL: RefCell<Option<All>> = const { RefCell::new(None) };
    // Apart, because it is asked while the web view is in the middle of something.
    static HELD: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

// Never held while Windows is asked for something, because Windows may ask us something meanwhile.
fn all<T>(ask: impl FnOnce(&mut All) -> T) -> Option<T> {
    ALL.with_borrow_mut(|all| all.as_mut().map(ask))
}

pub fn start(parent: HWND, under: HWND, checking: bool, tell: UnboundedSender<play::News>) -> anyhow::Result<()> {
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(hear),
            hInstance: GetModuleHandleW(None)?.into(),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: HOST,
            ..Default::default()
        };
        anyhow::ensure!(RegisterClassW(&class) != 0, "the added apps' window class was refused");
    }
    ALL.set(Some(All { parent, under, checking, tell, seats: BTreeMap::new(), keys: Vec::new(), entered: None, has_mouse: false }));
    Ok(())
}

unsafe extern "system" fn hear(host: HWND, message: u32, one: WPARAM, two: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(host, message, one, two) }
}

// It takes a while for one that has a server of its own, so not on the window's thread.
pub fn hold(id: &str) -> anyhow::Result<Holding> {
    let mut link = Command::new(program());
    link.args(["hold", id]);
    if crate::is_checking() && std::env::var_os(FOLDER).is_none() {
        link.env(FOLDER, own_folder()?);
    }
    Holding::of(link)
}

pub fn program() -> PathBuf {
    crate::brain::program().with_file_name(PROGRAM)
}

// The self-check never sees the user's own. The brain looks for them there too.
pub fn own_folder() -> anyhow::Result<PathBuf> {
    Ok(crate::brain::home()?.folder.join("link"))
}

pub fn follow(id: u32, order: Order) -> anyhow::Result<()> {
    match order {
        Order::Open { holding, back, quiet } => open(id, *holding, back, quiet)?,
        Order::Fit { at, page } => fit(id, at, page),
        Order::Show(on) => {
            let Some(host) = all(|all| all.seats.get(&id).map(|seat| seat.host)).flatten() else { return Ok(()) };
            let _ = unsafe { ShowWindow(host, if on { SW_SHOWNA } else { SW_HIDE }) };
            with(id, |pane| pane.show(on));
        }
        // No check is ever heard.
        Order::Quiet(on) => {
            let quiet = on || crate::is_checking();
            with(id, |pane| pane.quiet(quiet));
        }
        Order::Raise => {
            let Some((host, under)) = all(|all| all.seats.get(&id).map(|seat| (seat.host, all.under))).flatten() else { return Ok(()) };
            lay_under(host, under);
        }
        Order::Close => {
            let seat = all(|all| {
                all.entered = all.entered.filter(|entered| *entered != id);
                all.seats.remove(&id)
            });
            if let Some(Seat { host, pane, .. }) = seat.flatten() {
                drop(pane);
                unsafe { DestroyWindow(host)? };
            }
        }
    }
    Ok(())
}

// The pane is lent out while it is asked, so what Windows asks back meanwhile finds nothing held.
fn with(id: u32, does: impl FnOnce(&Pane)) {
    let Some(seat) = all(|all| all.seats.remove(&id)).flatten() else { return };
    does(&seat.pane);
    all(|all| all.seats.insert(id, seat));
}

fn lay_under(host: HWND, under: HWND) {
    let _ = unsafe { SetWindowPos(host, Some(under), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}

fn open(id: u32, holding: Holding, back: u32, quiet: bool) -> anyhow::Result<()> {
    let Some((parent, under, checking, has_mouse, tell)) = all(|all| (all.parent, all.under, all.checking, all.has_mouse, all.tell.clone())) else { return Ok(()) };
    let module = unsafe { GetModuleHandleW(None)? }.into();
    let style = WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN;
    let host = unsafe { CreateWindowExW(Default::default(), HOST, None, style, 0, 0, 1, 1, Some(parent), None, Some(module), None)? };
    lay_under(host, under);
    let _ = unsafe { EnableWindow(host, has_mouse) };
    let says = tell.clone();
    let how = How {
        checking,
        quiet: quiet || checking,
        back,
        tell: Box::new(move |said| drop(says.unbounded_send(play::News::Added(id, News::Said(said))))),
        is_yours: Box::new(move |number, down| is_ours(number, down, |nth| drop(tell.unbounded_send(play::News::Added(id, News::Key(nth)))))),
    };
    match Pane::open(host.0 as isize, holding, how) {
        Ok(pane) => {
            all(|all| all.seats.insert(id, Seat { host, pane, at: [0; 4], page: (0, 0) }));
            Ok(())
        }
        Err(error) => {
            let _ = unsafe { DestroyWindow(host) };
            Err(error)
        }
    }
}

// A key that Bombers has a use for never gets to the page, going down or coming up.
fn is_ours(number: u32, down: bool, tell: impl FnOnce(usize)) -> bool {
    if !down {
        return HELD.with_borrow_mut(|held| {
            let was = held.len();
            held.retain(|key| *key != number);
            held.len() != was
        });
    }
    let Some(nth) = all(|all| all.keys.iter().position(|key| key.is_pressed(number))).flatten() else { return false };
    let is_new = HELD.with_borrow_mut(|held| {
        let is_new = !held.contains(&number);
        if is_new {
            held.push(number);
        }
        is_new
    });
    if is_new {
        tell(nth);
    }
    true
}

fn fit(id: u32, at: [i32; 4], page: (i32, i32)) {
    let changed = all(|all| {
        let seat = all.seats.get_mut(&id)?;
        let was = (std::mem::replace(&mut seat.at, at), std::mem::replace(&mut seat.page, page));
        Some((seat.host, was.0 != at, was.1 != page))
    });
    let Some((host, moves, page_changes)) = changed.flatten() else { return };
    let [x, y, w, h] = at;
    if moves {
        let _ = unsafe { SetWindowPos(host, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS) };
    }
    if page_changes {
        with(id, |pane| pane.fit(page.0, page.1));
    }
}

// Whether the mouse is theirs, or Bombers' own, such as while a menu lies over them.
pub fn give_mouse(on: bool) {
    let hosts = all(|all| {
        all.has_mouse = on;
        all.seats.values().map(|seat| seat.host).collect::<Vec<_>>()
    });
    for host in hosts.unwrap_or_default() {
        let _ = unsafe { EnableWindow(host, on) };
    }
}

pub fn give_keys(to: Option<u32>) {
    let was = all(|all| (std::mem::replace(&mut all.entered, to), all.parent));
    match (to, was) {
        (Some(_), _) => take_keys(),
        (None, Some((Some(_), parent))) => drop(unsafe { SetFocus(Some(parent)) }),
        _ => {}
    }
}

// Also when the window comes back to the front.
pub fn take_keys() {
    if let Some(id) = all(|all| all.entered).flatten() {
        with(id, Pane::focus);
    }
}

pub fn has_keys() -> bool {
    all(|all| all.entered.is_some()) == Some(true)
}

pub fn keep_keys(keys: Vec<Key>) {
    all(|all| all.keys = keys);
}

pub fn is_own(key: Key) -> bool {
    all(|all| all.keys.contains(&key)) == Some(true)
}

// For the self-check.
pub fn page_with_keys() -> Option<HWND> {
    all(|all| all.seats.get(&all.entered?).map(|seat| seat.host)).flatten().and_then(play::page_in)
}

pub fn have_mouse() -> bool {
    all(|all| all.has_mouse) == Some(true)
}

// For the self-check: how big the window of a page is, and whether it is shown.
pub fn seat(id: u32) -> Option<([i32; 4], bool)> {
    let (host, at) = all(|all| all.seats.get(&id).map(|seat| (seat.host, seat.at))).flatten()?;
    Some((at, unsafe { GetWindowLongPtrW(host, GWL_STYLE) } & WS_VISIBLE.0 as isize != 0))
}
