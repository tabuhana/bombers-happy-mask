// The web views, for games, Home in 3D and the games desk, and the picture of a console's game: child windows of ours that fill the
// inner screen area. The bar slides over them.
// All of its window work runs from its own message, because GPUI can't be called back while it is drawing.

use std::cell::RefCell;
use std::collections::{BTreeSet, VecDeque};
use std::ffi::c_void;
use std::path::PathBuf;
use std::time::Duration;

use crate::{added, film};
use crate::games::{ADDRESS, OWN_ADDRESS};
use futures::channel::mpsc::UnboundedSender;
use bombers_shared::sound::{FromPage, IN_PAGE, SPEAKERS_LEAVE, from_page};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::TrySuspendCompletedHandler;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    CallDevToolsProtocolMethodCompletedHandler, CapturePreviewCompletedHandler, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler, IsDocumentPlayingAudioChangedEventHandler, NavigationCompletedEventHandler,
    NewWindowRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionEffectGroup, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{STGM_CREATE, STGM_READWRITE};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetCapture, GetFocus, GetKeyState, GetLastInputInfo, LASTINPUTINFO, MAPVK_VK_TO_VSC, MapVirtualKeyW, ReleaseCapture, SetCapture, SetFocus, SetKeyboardState, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_CONTROL, VK_F10, VK_F4, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_SPACE, VkKeyScanW,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SHCreateStreamOnFileEx, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w};

const DO_ORDERS: u32 = WM_APP + 1;
const TAKE_KEYS: u32 = WM_APP + 2;
const TRY_AGAIN: u32 = WM_APP + 3;
// Right after another Happy Mask was ended, Windows is still putting its web view away and gives none to this one.
const TRIES: u32 = 20;
const TRIES_AFTER: Duration = Duration::from_secs(3);
// Windows keeps it among its buttons and lists, which nothing here needs.
const WM_MOUSELEAVE: u32 = 0x02A3;
const HOST: PCWSTR = w!("HappyMaskGame");
const CONSOLE: PCWSTR = w!("HappyMaskConsole");
const BACKING: PCWSTR = w!("HappyMaskBacking");
// Never leaves this PC: the web view answers this address from the games folder.
const TOWN_ADDRESS: &str = "town.bombers.example";
const FUSE_ADDRESS: &str = "fuse.bombers.example";
const TABLE_ADDRESS: &str = "desk.bombers.example";
const CONSOLE_FADES: Duration = Duration::from_millis(320);
// The mouse goes away over a console's game when it has lain still for this long.
const MOUSE_RESTS: Duration = Duration::from_secs(2);
// How near its top the mouse calls the bar, as in `watch.js`.
const TOP: f32 = 8.0;

// Which web view.
#[derive(Clone, Copy, PartialEq)]
enum Web {
    Game,
    Town,
    // The desk that Games opens on.
    Table,
}

pub enum Order {
    Ready,
    // The address of its page, and what the game starts from if it has saved nothing here.
    Open { page: String, old: Option<String> },
    Show,
    Enter,
    Leave,
    // The mouse is on the bar, so the game doesn't get it, or it is the game's again.
    Bar(bool),
    // The one that leaves a game, from inside it.
    // The way out of a game, and the lock. They come before the game's own.
    OwnKeys { back: Option<Key>, lock: Option<Key> },
    Hide,
    Close,
    Run(String),
    Ask(String),
    PressBack,
    TouchTop,
    Mouse(Mouse, f32, f32),
    Picture(PathBuf),
    // Home in 3D. Its page is made the first time it is shown.
    ShowTown(bool),
    TellTown(String),
    TownMouse(Mouse, f32, f32),
    CloseTown,
    PictureTown(PathBuf),
    // The games desk, the same way. It has sounds, so it is also told how loud it may be.
    ShowTable(bool),
    TellTable(String),
    TableMouse(Mouse, f32, f32),
    RunTable(String),
    // Over the other pages, or under them until it is to be seen.
    RaiseTable(bool),
    CloseTable,
    PictureTable(PathBuf),
    // The picture of a console's game: a surface its own program draws on, as a handle of ours.
    Surface(u64),
    NoSurface,
    // It fades in, or is there at once.
    ShowConsole { fades: bool },
    EnterConsole,
    HideConsole,
    // The page of an added app, by its pane.
    Added(u32, added::Order),
    // The mouse is theirs, one of them has the keys, and the keys that stay Bombers' own.
    AddedMouse(bool),
    AddedKeys(Option<u32>),
    AddedOwnKeys(Vec<Key>),
    // The wallpaper that moves.
    Film(film::Order),
}

// A key as Windows numbers it, and whether Ctrl, Alt and Shift are held.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    number: u32,
    held: [bool; 3],
}

impl Key {
    // Written as GPUI does: `alt-shift-left`.
    pub fn read(said: &str) -> Option<Key> {
        let mut rest = said;
        let held = ["ctrl-", "alt-", "shift-"].map(|name| match rest.strip_prefix(name) {
            Some(after) => {
                rest = after;
                true
            }
            None => false,
        });
        let number = match rest {
            "backspace" => 0x08,
            "tab" => 0x09,
            "enter" => 0x0D,
            "escape" => 0x1B,
            "space" => 0x20,
            "pageup" => 0x21,
            "pagedown" => 0x22,
            "end" => 0x23,
            "home" => 0x24,
            "left" => 0x25,
            "up" => 0x26,
            "right" => 0x27,
            "down" => 0x28,
            "insert" => 0x2D,
            "delete" => 0x2E,
            _ => {
                let mut letters = rest.encode_utf16();
                match (letters.next()?, letters.next()) {
                    (letter, None) => u32::try_from(unsafe { VkKeyScanW(letter) }).ok()? & 0xFF,
                    _ => rest.strip_prefix('f')?.parse::<u32>().ok().filter(|nth| (1..=24).contains(nth))? + 0x6F,
                }
            }
        };
        Some(Key { number, held })
    }

    pub fn is_pressed(self, number: u32) -> bool {
        self.number == number && self.held == [VK_CONTROL, VK_MENU, VK_SHIFT].map(|key| unsafe { GetKeyState(key.0.into()) } < 0)
    }
}

pub struct Folders {
    pub games: PathBuf,
    pub own_games: PathBuf,
    pub town: PathBuf,
    pub fuse: PathBuf,
    pub table: Option<PathBuf>,
    pub saves: PathBuf,
}

// What the mouse does over the town or the games desk, and what the self-check does with its pretend one.
#[derive(Clone, Copy, PartialEq)]
pub enum Mouse {
    Move,
    Press,
    Drag,
    Release,
}

#[derive(Debug, PartialEq)]
pub enum News {
    Drew,
    Back,
    Lock,
    // The mouse came to the top of the game, or left the game there.
    Top,
    OverTop,
    // Its page asks how loud it may be, and whether anything of it can be heard.
    WantsLevel,
    Plays(bool),
    // The window is being dragged or resized, or that has ended.
    Held(bool),
    Pace(String),
    Broke(String),
    Pictured,
    PageSaid(String),
    Town(String),
    TownBroke(String),
    Table(String),
    TableBroke(String),
    TableWantsLevel,
    // For a console's game: how much room there is for its picture in the screen's own dots, whether the keys are for it, and each of them.
    Room(u32, u32),
    Heard(bool),
    Key { code: &'static str, down: bool },
    Added(u32, added::News),
    Film(film::News),
}

struct Seat {
    host: HWND,
    controller: Option<ICoreWebView2Controller>,
    // The page to open once the web view is there.
    wanted: Option<String>,
    shown: bool,
}

// The picture of a console's game in a window of ours.
struct Glass {
    device: IDCompositionDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual,
    veil: IDCompositionEffectGroup,
    // Ours to close, unless its program is still there: that one closes what it hands over again.
    surface: HANDLE,
}

impl Glass {
    fn new(host: HWND) -> windows::core::Result<Glass> {
        unsafe {
            let device: IDCompositionDevice = DCompositionCreateDevice(None::<&IDXGIDevice>)?;
            let target = device.CreateTargetForHwnd(host, true)?;
            let (visual, veil) = (device.CreateVisual()?, device.CreateEffectGroup()?);
            visual.SetEffect(&veil)?;
            target.SetRoot(&visual)?;
            Ok(Glass { device, _target: target, visual, veil, surface: HANDLE::default() })
        }
    }

    fn hold(&mut self, surface: HANDLE) -> windows::core::Result<()> {
        self.surface = surface;
        unsafe {
            if surface.is_invalid() {
                self.visual.SetContent(None)?;
            } else {
                self.visual.SetContent(&self.device.CreateSurfaceFromHandle(surface)?)?;
            }
            self.device.Commit()
        }
    }

    // Out of black, or there at once.
    fn come(&self, fades: bool) -> windows::core::Result<()> {
        unsafe {
            if fades {
                let along = self.device.CreateAnimation()?;
                // Quick at first and slow at its end: 2t - t² over that time.
                let long = CONSOLE_FADES.as_secs_f32();
                along.AddCubic(0.0, 0.0, 2.0 / long, -1.0 / (long * long), 0.0)?;
                along.End(CONSOLE_FADES.as_secs_f64(), 1.0)?;
                self.veil.SetOpacity(&along)?;
            } else {
                self.veil.SetOpacity2(1.0)?;
            }
            self.device.Commit()
        }
    }
}

// What has the keys and the mouse while Bombers doesn't.
#[derive(Clone, Copy, PartialEq)]
enum Entered {
    Page,
    Console,
}

struct Console {
    host: HWND,
    glass: Option<Glass>,
    shown: bool,
    room: (u32, u32),
    // The mouse is at its top, or was last seen here, and lies still for so long that it isn't shown.
    at_top: bool,
    mouse: LPARAM,
    is_resting: bool,
}

struct Inside {
    parent: HWND,
    game: Seat,
    // What the wanted game had saved in the Bombers from before.
    old: Option<String>,
    // Where the wallpaper moves. What is in it is its own affair (see `film.rs`).
    film: HWND,
    town: Seat,
    table: Seat,
    console: Console,
    backing: HWND,
    rim: f32,
    bar: bool,
    own_keys: [Option<Key>; 2],
    minimized: bool,
    folders: Folders,
    checking: bool,
    tell: UnboundedSender<News>,
    orders: VecDeque<Order>,
    environment: Option<ICoreWebView2Environment>,
    // How often there was no web view to be had, one after the other.
    tried: u32,
    entered: Option<Entered>,
    // The panes whose page is shown.
    added: BTreeSet<u32>,
}

impl Inside {
    fn seat(&mut self, web: Web) -> &mut Seat {
        match web {
            Web::Game => &mut self.game,
            Web::Town => &mut self.town,
            Web::Table => &mut self.table,
        }
    }

    // From the lowest up.
    fn seats(&self) -> [&Seat; 3] {
        [&self.game, &self.town, &self.table]
    }
}

thread_local! {
    static INSIDE: RefCell<Option<Inside>> = const { RefCell::new(None) };
}

fn inside<T>(ask: impl FnOnce(&mut Inside) -> T) -> Option<T> {
    INSIDE.with_borrow_mut(|inside| inside.as_mut().map(ask))
}

fn say(news: News) {
    inside(|inside| inside.tell.unbounded_send(news).ok());
}

fn broke(web: Web, why: String) {
    say(match web {
        Web::Game => News::Broke(why),
        Web::Town => News::TownBroke(why),
        Web::Table => News::TableBroke(why),
    });
}

fn controller(web: Web) -> Option<ICoreWebView2Controller> {
    inside(|inside| inside.seat(web).controller.clone()).flatten()
}

pub fn start(
    parent: isize,
    rim: f32,
    folders: Folders,
    checking: bool,
    tell: UnboundedSender<News>,
) -> anyhow::Result<()> {
    let parent = HWND(parent as *mut c_void);
    let says = tell.clone();
    let (pictures, saves) = (folders.saves.join("pictures"), folders.saves.clone());
    unsafe {
        let module = GetModuleHandleW(None)?.into();
        let black = HBRUSH(GetStockObject(BLACK_BRUSH).0);
        for (name, hear) in [(HOST, Some(hear as _)), (CONSOLE, Some(hear_console as _)), (BACKING, Some(hear_nothing as _))] {
            let class =
                WNDCLASSW { lpfnWndProc: hear, hInstance: module, hbrBackground: black, lpszClassName: name, ..Default::default() };
            anyhow::ensure!(RegisterClassW(&class) != 0, "the web view's window class was refused");
        }
        let make = |extra, name| {
            CreateWindowExW(extra, name, None, WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN, 0, 0, 1, 1, Some(parent), None, Some(module), None)
        };
        // GPUI has the window painted at every refresh of the screen, and without this so are the ones in it.
        SetWindowLongPtrW(parent, GWL_STYLE, GetWindowLongPtrW(parent, GWL_STYLE) | WS_CLIPCHILDREN.0 as isize);
        // The window has no picture of its own under GPUI's, so what a resize uncovers would show the desktop.
        let backing = make(WS_EX_LAYERED | WS_EX_NOACTIVATE, BACKING)?;
        let _ = EnableWindow(backing, false);
        SetLayeredWindowAttributes(backing, COLORREF(0), 255, LWA_ALPHA)?;
        // The town and the games desk lie over the game, which loads behind them.
        let host = || make(WINDOW_EX_STYLE::default(), HOST);
        let (game, film, town, table) = (host()?, host()?, host()?, host()?);
        // The picture of a console's game comes over the desk it was picked on.
        let console = make(WINDOW_EX_STYLE::default(), CONSOLE)?;
        for host in [game, film, town, table, console] {
            SetWindowPos(host, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)?;
        }
        // These are told of the mouse, because what is Bombers' lies over them.
        for host in [film, town, table] {
            let _ = EnableWindow(host, false);
        }
        let seat = |host| Seat { host, controller: None, wanted: None, shown: false };
        INSIDE.set(Some(Inside {
            parent,
            game: seat(game),
            old: None,
            film,
            town: seat(town),
            table: seat(table),
            console: Console { host: console, glass: None, shown: false, room: (0, 0), at_top: false, mouse: LPARAM(0), is_resting: false },
            backing,
            rim,
            bar: false,
            own_keys: [None; 2],
            minimized: false,
            folders,
            checking,
            tell,
            orders: VecDeque::new(),
            environment: None,
            tried: 0,
            entered: None,
            added: BTreeSet::new(),
        }));
        film::start(film, pictures, saves, says.clone());
        added::start(parent, game, checking, says)?;
        anyhow::ensure!(SetWindowSubclass(parent, Some(hear_parent), 1, 0).as_bool(), "the window can't be followed");
        // The self-check's window: the real mouse passing over it would change what is checked. Windows would open its menu of the
        // window on a screen, wherever the window is, so it has none.
        if checking {
            let _ = EnableWindow(parent, false);
            SetWindowLongPtrW(parent, GWL_STYLE, GetWindowLongPtrW(parent, GWL_STYLE) & !(WS_SYSMENU.0 as isize));
        }
        fit();
    }
    // Ready before the first game is asked for, so opening one only waits for the game itself.
    order(Order::Ready);
    Ok(())
}

pub fn order(order: Order) {
    let host = inside(|inside| {
        // Only where the mouse is now counts, not the way there.
        let is_newer = match (&order, inside.orders.back()) {
            (Order::TownMouse(now, ..), Some(Order::TownMouse(was, ..))) | (Order::TableMouse(now, ..), Some(Order::TableMouse(was, ..))) => now == was && matches!(now, Mouse::Move | Mouse::Drag),
            _ => false,
        };
        if is_newer {
            inside.orders.pop_back();
        }
        inside.orders.push_back(order);
        inside.game.host
    });
    if let Some(host) = host {
        let _ = unsafe { PostMessageW(Some(host), DO_ORDERS, WPARAM(0), LPARAM(0)) };
    }
}

unsafe extern "system" fn hear(hwnd: HWND, message: u32, one: WPARAM, two: LPARAM) -> LRESULT {
    match message {
        DO_ORDERS => {
            while let Some(order) = inside(|inside| inside.orders.pop_front()).flatten() {
                if let Err(error) = follow(order) {
                    say(News::Broke(error.to_string()));
                }
            }
            LRESULT(0)
        }
        TAKE_KEYS => {
            take_keys();
            added::take_keys();
            LRESULT(0)
        }
        TRY_AGAIN => {
            if one.0 == ForWhom::Film as usize {
                film::try_again();
            } else if let Err(error) = make_environment() {
                try_later(error);
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, one, two) },
    }
}

#[derive(Clone, Copy)]
pub enum ForWhom {
    Pages,
    Film,
}

// Whether it is worth another try, which then comes by itself.
pub fn comes_again(whom: ForWhom, tried: u32, error: &webview2_com::Error) -> bool {
    eprintln!("no web view yet: {error}");
    let Some(host) = inside(|inside| inside.game.host.0 as isize).filter(|_| tried < TRIES) else { return false };
    std::thread::spawn(move || {
        std::thread::sleep(TRIES_AFTER);
        let _ = unsafe { PostMessageW(Some(HWND(host as *mut c_void)), TRY_AGAIN, WPARAM(whom as usize), LPARAM(0)) };
    });
    true
}

// Nothing of what was begun with it is of use any more. The pages that were asked for still are.
fn try_later(error: webview2_com::Error) {
    let Some(tried) = inside(|inside| {
        inside.environment = None;
        inside.tried += 1;
        inside.tried
    }) else {
        return;
    };
    if !comes_again(ForWhom::Pages, tried, &error) {
        [Web::Game, Web::Town, Web::Table].into_iter().for_each(|web| broke(web, error.to_string()));
    }
}

unsafe extern "system" fn hear_nothing(hwnd: HWND, message: u32, one: WPARAM, two: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(hwnd, message, one, two) }
}

unsafe extern "system" fn hear_parent(
    hwnd: HWND,
    message: u32,
    one: WPARAM,
    two: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // From whichever window in ours Alt and Space came, Windows opens its menu of the window, over Bombers' own.
    let opens_menu = message == WM_SYSCOMMAND && one.0 & 0xFFF0 == SC_KEYMENU as usize && two.0 == isize::from(VK_SPACE.0 as i16);
    if opens_menu && (crate::is_checking() || added::is_own(Key { number: VK_SPACE.0.into(), held: [false, true, false] })) {
        return LRESULT(0);
    }
    let answer = unsafe { DefSubclassProc(hwnd, message, one, two) };
    if crate::is_checking() {
        stay_aside(hwnd, message, two);
    }
    match message {
        WM_SIZE => {
            inside(|inside| inside.minimized = one.0 as u32 == SIZE_MINIMIZED);
            see();
            fit();
        }
        WM_DPICHANGED => fit(),
        WM_ENTERSIZEMOVE => say(News::Held(true)),
        WM_EXITSIZEMOVE => say(News::Held(false)),
        // Windows gives the keys to the outer window when it comes back to the front.
        WM_SETFOCUS => {
            let is_away = added::has_keys();
            if let Some(host) = inside(|inside| (inside.entered.is_some() || is_away).then_some(inside.game.host)).flatten() {
                let _ = unsafe { PostMessageW(Some(host), TAKE_KEYS, WPARAM(0), LPARAM(0)) };
            }
        }
        _ => {}
    }
    answer
}

fn take_keys() {
    match inside(|inside| inside.entered.map(|entered| (entered, inside.console.host))).flatten() {
        Some((Entered::Page, _)) => {
            if let Some(controller) = controller(Web::Game) {
                let _ = unsafe { controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
            }
        }
        Some((Entered::Console, host)) => drop(unsafe { SetFocus(Some(host)) }),
        None => {}
    }
}

// ---- a console's game ----

// A page gets its keys and its mouse from the web view. This window is ours, so it hands them on itself.
unsafe extern "system" fn hear_console(hwnd: HWND, message: u32, one: WPARAM, two: LPARAM) -> LRESULT {
    let usual = || unsafe { DefWindowProcW(hwnd, message, one, two) };
    match message {
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => {
            let (number, down) = (one.0 as u32, matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN));
            let is_held = |key: i32| unsafe { GetKeyState(key) } < 0;
            // Windows closes the window for that one.
            if number == u32::from(VK_F4.0) && is_held(VK_MENU.0.into()) {
                return usual();
            }
            let was_down = two.0 & (1 << 30) != 0;
            let own = inside(|inside| inside.own_keys).unwrap_or_default();
            if let Some((_, news)) = own.into_iter().zip([News::Back, News::Lock]).find(|(own, _)| own.is_some_and(|own| own.is_pressed(number))) {
                if down && !was_down {
                    say(news);
                }
                return LRESULT(0);
            }
            // With Ctrl or Alt it is meant for a program and not for the game. Letting go always counts.
            let is_for_it = !down || (!was_down && !is_held(VK_CONTROL.0.into()) && !is_held(VK_MENU.0.into()));
            if let Some(code) = crate::console::code((two.0 >> 16) as u8, two.0 & (1 << 24) != 0).filter(|_| is_for_it) {
                say(News::Key { code, down });
            }
            LRESULT(0)
        }
        // Alt and a letter would beep, and Alt and Space open the window's menu.
        WM_SYSCHAR | WM_CHAR => LRESULT(0),
        WM_SETFOCUS | WM_KILLFOCUS => {
            say(News::Heard(message == WM_SETFOCUS));
            LRESULT(0)
        }
        // Until it is entered, and while the mouse is on the bar, the mouse belongs to what GPUI shows over it. It isn't switched off
        // for that, as a window that is loses the keys.
        WM_NCHITTEST => {
            let is_its = inside(|inside| inside.entered == Some(Entered::Console) && !inside.bar) == Some(true);
            LRESULT(if is_its { HTCLIENT as isize } else { HTTRANSPARENT as isize })
        }
        WM_MOUSEMOVE => {
            move_over_console(hwnd, one, two);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            let was_at_top = inside(|inside| std::mem::take(&mut inside.console.at_top)) == Some(true);
            if was_at_top {
                say(News::OverTop);
            }
            LRESULT(0)
        }
        // Held, it is still told of the mouse, so nothing comes out at the top meanwhile.
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(hwnd) };
            take_keys();
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if unsafe { GetCapture() } == hwnd {
                let _ = unsafe { ReleaseCapture() };
            }
            LRESULT(0)
        }
        WM_TIMER => {
            unsafe {
                let _ = KillTimer(Some(hwnd), one.0);
                inside(|inside| inside.console.is_resting = true);
                SetCursor(None);
            }
            LRESULT(0)
        }
        WM_SETCURSOR => {
            let rests = inside(|inside| inside.console.is_resting) == Some(true);
            unsafe { SetCursor(if rests { None } else { LoadCursorW(None, IDC_ARROW).ok() }) };
            LRESULT(1)
        }
        _ => usual(),
    }
}

fn move_over_console(host: HWND, held: WPARAM, at: LPARAM) {
    // Windows also says so when only what is under the mouse has changed.
    let has_moved = inside(|inside| {
        let console = &mut inside.console;
        let has_moved = console.mouse != at;
        console.mouse = at;
        console.is_resting &= !has_moved;
        has_moved
    });
    if has_moved != Some(true) {
        return;
    }
    unsafe {
        SetTimer(Some(host), 1, MOUSE_RESTS.as_millis() as u32, None);
        let mut leaves = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: host, dwHoverTime: 0 };
        let _ = TrackMouseEvent(&mut leaves);
    }
    let y = f32::from((at.0 >> 16) as i16) * 96.0 / unsafe { GetDpiForWindow(host) } as f32;
    let is_at_top = y < TOP && held.0 == 0;
    let was_at_top = inside(|inside| std::mem::replace(&mut inside.console.at_top, is_at_top));
    if is_at_top && was_at_top == Some(false) {
        say(News::Top);
    }
}

fn show_surface(surface: Option<HANDLE>) -> windows::core::Result<()> {
    inside(|inside| {
        let console = &mut inside.console;
        let glass = match &mut console.glass {
            Some(glass) => glass,
            None if surface.is_none() => return Ok(()),
            none => none.insert(Glass::new(console.host)?),
        };
        let old = glass.surface;
        let held = glass.hold(surface.unwrap_or_default());
        // Its program is gone, so nobody else closes the last one.
        if surface.is_none() && !old.is_invalid() {
            let _ = unsafe { CloseHandle(old) };
        }
        held
    })
    .unwrap_or(Ok(()))
}

fn show_console(on: bool, fades: bool) -> windows::core::Result<()> {
    let was_shown = inside(|inside| std::mem::replace(&mut inside.console.shown, on));
    let mut come = Ok(());
    if on && was_shown == Some(false) {
        come = inside(|inside| inside.console.glass.as_ref().map_or(Ok(()), |glass| glass.come(fades))).unwrap_or(Ok(()));
    }
    see();
    come
}

fn fit() {
    let Some((parent, backing, console, rim, seats)) = inside(|inside| {
        let seats = inside.seats().map(|seat| (seat.host, seat.controller.clone()));
        (inside.parent, inside.backing, inside.console.host, inside.rim, seats)
    }) else {
        return;
    };
    let mut all = RECT::default();
    if unsafe { GetClientRect(parent, &mut all) }.is_err() || all.right == 0 || all.bottom == 0 {
        return;
    }
    let scale = unsafe { GetDpiForWindow(parent) } as f32 / 96.0;
    let rim = (rim * scale).round() as i32;
    let (w, h) = (all.right - rim * 2, all.bottom - rim * 2);
    let film = inside(|inside| inside.film).unwrap_or_default();
    film::fit(w, h);
    for window in [backing, film, console].into_iter().chain(seats.iter().map(|(host, _)| *host)) {
        let _ = unsafe { SetWindowPos(window, None, rim, rim, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
    }
    let room = (w.max(1) as u32, h.max(1) as u32);
    if inside(|inside| std::mem::replace(&mut inside.console.room, room)) != Some(room) {
        say(News::Room(room.0, room.1));
    }
    for controller in seats.into_iter().filter_map(|(_, controller)| controller) {
        let _ = unsafe { controller.SetBounds(RECT { left: 0, top: 0, right: w, bottom: h }) };
    }
}

fn raise_table(on: bool) {
    // Windows puts it right below the one it is told: the console's picture, which always lies over it, or the lowest of the others.
    let Some((table, below)) = inside(|inside| (inside.table.host, if on { inside.console.host } else { inside.film })) else { return };
    let _ = unsafe { SetWindowPos(table, Some(below), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
}

fn show(web: Web, on: bool) {
    inside(|inside| inside.seat(web).shown = on);
    see();
}

// A game nobody sees stands still and is silent. It wakes by itself once it is seen.
fn sleeps(controller: &ICoreWebView2Controller, on: bool, checking: bool) -> webview2_com::Result<()> {
    unsafe {
        let view = controller.CoreWebView2()?;
        view.cast::<ICoreWebView2_8>()?.SetIsMuted(on || checking)?;
        if on {
            // A frozen one can't, and its sound is off all the same.
            view.cast::<ICoreWebView2_3>()?.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))))?;
        }
    }
    Ok(())
}

pub fn see() {
    let film = inside(|inside| inside.film).unwrap_or_default();
    let Some((backing, console, minimized, checking, seats)) = inside(|inside| {
        let seats = inside.seats().map(|seat| (seat.host, seat.controller.clone(), seat.shown));
        let has_more = inside.console.shown || !inside.added.is_empty() || film::is_shown();
        (inside.backing, (inside.console.host, inside.console.shown, has_more), inside.minimized, inside.checking, seats)
    }) else {
        return;
    };
    let how = |on| if on { SW_SHOWNA } else { SW_HIDE };
    unsafe {
        let _ = ShowWindow(backing, how(console.2 || seats.iter().any(|(.., shown)| *shown)));
        let _ = ShowWindow(console.0, how(console.1));
        let _ = ShowWindow(film, how(film::is_shown()));
        film::see(film::is_shown() && !minimized);
        for (nth, (host, controller, shown)) in seats.into_iter().enumerate() {
            let _ = ShowWindow(host, how(shown));
            // A game goes on while the window is minimized.
            let seen = shown && !(minimized && nth != 0);
            if let Some(controller) = controller {
                let mut was = BOOL::default();
                let _ = controller.IsVisible(&mut was);
                let _ = controller.SetIsVisible(seen);
                if nth == 0 && was.as_bool() != seen {
                    sleeps(&controller, !seen, checking).unwrap_or_else(|error| eprintln!("a game can't be put to sleep: {error}"));
                }
            }
        }
    }
}

// Until a game is entered, and while the mouse is on the bar, the mouse belongs to what GPUI shows over the game.
fn share_mouse() {
    if let Some((host, on)) = inside(|inside| (inside.game.host, inside.entered == Some(Entered::Page) && !inside.bar)) {
        let _ = unsafe { EnableWindow(host, on) };
    }
}

fn enter(what: Option<Entered>) {
    inside(|inside| inside.entered = what);
    share_mouse();
}

fn follow(order: Order) -> webview2_com::Result<()> {
    match order {
        Order::Ready => make_environment().unwrap_or_else(try_later),
        Order::Open { page, old } => {
            inside(|inside| (inside.game.wanted, inside.old) = (Some(page), old));
            enter(None);
            show(Web::Game, true);
            go(Web::Game)?;
        }
        Order::Show => {
            enter(None);
            show(Web::Game, true);
        }
        Order::Enter => {
            enter(Some(Entered::Page));
            take_keys();
        }
        Order::Surface(handle) => show_surface(Some(HANDLE(handle as usize as *mut c_void)))?,
        Order::NoSurface => show_surface(None)?,
        Order::ShowConsole { fades } => show_console(true, fades)?,
        Order::EnterConsole => {
            inside(|inside| inside.console.is_resting = false);
            enter(Some(Entered::Console));
            take_keys();
        }
        Order::HideConsole => show_console(false, false)?,
        Order::Added(id, order) => {
            let shows = match &order {
                added::Order::Show(on) => Some(*on),
                added::Order::Close => Some(false),
                _ => None,
            };
            if let Some(shows) = shows {
                inside(|inside| if shows { inside.added.insert(id) } else { inside.added.remove(&id) });
                see();
            }
            if let Err(why) = added::follow(id, order) {
                say(News::Added(id, added::News::Said(added::Said::Broke(why.to_string()))));
            }
        }
        Order::Film(order) => {
            if let Err(why) = film::follow(order) {
                film::broke(why.to_string());
            }
        }
        Order::AddedMouse(on) => added::give_mouse(on),
        Order::AddedKeys(to) => added::give_keys(to),
        Order::AddedOwnKeys(keys) => added::keep_keys(keys),
        Order::Leave => {
            enter(None);
            if let Some(parent) = inside(|inside| inside.parent) {
                let _ = unsafe { SetFocus(Some(parent)) };
            }
        }
        Order::Bar(bar) => {
            inside(|inside| inside.bar = bar);
            share_mouse();
            if !bar {
                take_keys();
            }
        }
        Order::OwnKeys { back, lock } => drop(inside(|inside| inside.own_keys = [back, lock])),
        Order::Hide => show(Web::Game, false),
        Order::Close => {
            show(Web::Game, false);
            close(Web::Game)?;
            make_view(Web::Game)?;
        }
        Order::ShowTown(on) => show_page(Web::Town, on, TOWN_ADDRESS, "room/index.html")?,
        Order::TellTown(what) => tell(Web::Town, what)?,
        Order::TownMouse(does, x, y) => tell(Web::Town, mouse_words(does, x, y))?,
        Order::CloseTown => {
            show(Web::Town, false);
            close(Web::Town)?;
        }
        Order::PictureTown(file) => picture(Web::Town, file)?,
        Order::ShowTable(on) => show_page(Web::Table, on, TABLE_ADDRESS, "index.html")?,
        Order::TellTable(what) => tell(Web::Table, what)?,
        Order::TableMouse(does, x, y) => tell(Web::Table, mouse_words(does, x, y))?,
        Order::RunTable(script) => run(Web::Table, script)?,
        Order::RaiseTable(on) => raise_table(on),
        Order::CloseTable => {
            show(Web::Table, false);
            close(Web::Table)?;
        }
        Order::PictureTable(file) => picture(Web::Table, file)?,
        Order::Run(script) => run(Web::Game, script)?,
        Order::Ask(script) => ask(script)?,
        Order::PressBack => press_back(),
        Order::TouchTop => touch_top(),
        Order::Mouse(does, x, y) => move_mouse(does, x, y),
        Order::Picture(file) => picture(Web::Game, file)?,
    }
    Ok(())
}

// Its web view is made the first time it is shown.
fn show_page(web: Web, on: bool, address: &str, page: &str) -> webview2_com::Result<()> {
    let is_new = inside(|inside| {
        let seat = inside.seat(web);
        seat.controller.is_none() && seat.wanted.is_none()
    });
    show(web, on);
    if on && is_new == Some(true) {
        inside(|inside| inside.seat(web).wanted = Some(format!("https://{address}/{page}")));
        make_view(web)?;
    }
    Ok(())
}

fn mouse_words(does: Mouse, x: f32, y: f32) -> String {
    let does = match does {
        Mouse::Move => "move",
        Mouse::Press => "press",
        Mouse::Drag => "drag",
        Mouse::Release => "release",
    };
    format!(r#"{{"mouse":"{does}","x":{x},"y":{y}}}"#)
}

fn tell(web: Web, what: String) -> webview2_com::Result<()> {
    if let Some(view) = view(web)? {
        unsafe { view.PostWebMessageAsJson(&HSTRING::from(what))? };
    }
    Ok(())
}

fn run(web: Web, script: String) -> webview2_com::Result<()> {
    if let Some(view) = view(web)? {
        let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
        unsafe { view.ExecuteScript(&HSTRING::from(script), &done)? };
    }
    Ok(())
}

// What the game's page makes of it, for the self-check.
fn ask(script: String) -> webview2_com::Result<()> {
    if let Some(view) = view(Web::Game)? {
        let done = ExecuteScriptCompletedHandler::create(Box::new(|result, said| {
            say(News::PageSaid(result.map_or_else(|error| error.to_string(), |()| said)));
            Ok(())
        }));
        unsafe { view.ExecuteScript(&HSTRING::from(script), &done)? };
    }
    Ok(())
}

fn picture(web: Web, file: PathBuf) -> webview2_com::Result<()> {
    if let Some(view) = view(web)? {
        let stream =
            unsafe { SHCreateStreamOnFileEx(&HSTRING::from(file.as_path()), (STGM_CREATE | STGM_READWRITE).0, 0, true, None)? };
        let kept = stream.clone();
        let done = CapturePreviewCompletedHandler::create(Box::new(move |result| {
            drop(kept);
            match result {
                Ok(()) => say(News::Pictured),
                Err(error) => broke(web, error.to_string()),
            }
            Ok(())
        }));
        unsafe { view.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &done)? };
    }
    Ok(())
}

fn view(web: Web) -> webview2_com::Result<Option<ICoreWebView2>> {
    Ok(controller(web).map(|controller| unsafe { controller.CoreWebView2() }).transpose()?)
}

fn close(web: Web) -> webview2_com::Result<()> {
    let old = inside(|inside| {
        let seat = inside.seat(web);
        seat.wanted = None;
        seat.controller.take()
    });
    if let Some(old) = old.flatten() {
        unsafe { old.Close()? };
    }
    Ok(())
}

fn make_environment() -> webview2_com::Result<()> {
    let Some(saves) = inside(|inside| inside.folders.saves.clone()) else { return Ok(()) };
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        // The play key on the keyboard is Bombers' own to hand on.
        // The self-check's window is on no screen, which must not stop its pages.
        let unseen = if crate::is_checking() { ",CalculateNativeWinOcclusion" } else { "" };
        // Every page lies on this disk. Kept a second time, an old one could come back after Happy Mask or a game is made new.
        options.set_additional_browser_arguments(format!(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,HardwareMediaKeyHandling{unseen} --disable-http-cache --autoplay-policy=no-user-gesture-required"
        ));
        CreateCoreWebView2EnvironmentWithOptions(
            None,
            &HSTRING::from(saves.as_path()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|result, environment| {
                if let Err(error) = result {
                    try_later(error.into());
                    return Ok(());
                }
                inside(|inside| inside.environment = environment);
                // The others only if they were asked for meanwhile.
                for web in [Web::Game, Web::Town, Web::Table] {
                    let is_wanted = inside(|inside| {
                        let seat = inside.seat(web);
                        seat.controller.is_none() && (web == Web::Game || seat.wanted.is_some())
                    });
                    if is_wanted != Some(true) {
                        continue;
                    }
                    make_view(web).unwrap_or_else(|error| broke(web, error.to_string()));
                }
                Ok(())
            })),
        )?;
    }
    Ok(())
}

fn make_view(web: Web) -> webview2_com::Result<()> {
    let Some((Some(environment), host)) = inside(|inside| (inside.environment.clone(), inside.seat(web).host)) else {
        return Ok(());
    };
    let with = environment.clone();
    let made = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |result, controller| {
        if let Err(error) = result {
            // The first of them to hear of it tries again for all.
            if inside(|inside| inside.environment.as_ref() == Some(&with)) == Some(true) {
                try_later(error.into());
            }
            return Ok(());
        }
        if let Some(controller) = controller {
            inside(|inside| inside.tried = 0);
            prepare(web, controller).unwrap_or_else(|error| broke(web, error.to_string()));
        }
        Ok(())
    }));
    unsafe { environment.CreateCoreWebView2Controller(host, &made)? };
    Ok(())
}

// Opens the wanted page, if there is one and the web view is ready for it. Whichever comes last calls this.
fn go(web: Web) -> webview2_com::Result<()> {
    let wanted = inside(|inside| {
        let seat = inside.seat(web);
        let controller = seat.controller.clone()?;
        let page = seat.wanted.take()?;
        let old = if web == Web::Game { inside.old.take() } else { None };
        Some((page, controller, old))
    });
    let Some((page, view, old)) = wanted.flatten() else { return Ok(()) };
    fit();
    see();
    let Some(old) = old else {
        unsafe { view.CoreWebView2()?.Navigate(&HSTRING::from(page))? };
        return Ok(());
    };
    // Every game gets a web view of its own, so this one's is never there for the next.
    let script = HSTRING::from(start_from(&page, &old));
    let there = view.clone();
    let done = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |result, _| {
        // It was closed meanwhile.
        if controller(web).as_ref() != Some(&there) {
            return Ok(());
        }
        let opened = result.and_then(|()| unsafe { there.CoreWebView2()?.Navigate(&HSTRING::from(page)) });
        opened.unwrap_or_else(|error| broke(web, error.to_string()));
        Ok(())
    }));
    unsafe { view.CoreWebView2()?.AddScriptToExecuteOnDocumentCreated(&script, &done)? };
    Ok(())
}

// Before the page's own scripts, and for no other page it may lead to. `old` is what Fuse reads: the game's files by their names.
fn start_from(page: &str, old: &str) -> String {
    let [page, old] = [page, old].map(|words| serde_json::Value::from(words).to_string());
    format!("if (window === window.top && location.href.split(/[?#]/)[0] === {page}) window.__FUSE_OLD__ = JSON.parse({old});")
}

fn prepare(web: Web, controller: ICoreWebView2Controller) -> webview2_com::Result<()> {
    let asked = inside(|inside| {
        let Folders { games, own_games, town, fuse, table, .. } = &inside.folders;
        let folders = match web {
            Web::Game => vec![(ADDRESS, games.clone()), (OWN_ADDRESS, own_games.clone())],
            Web::Town => vec![(TOWN_ADDRESS, town.clone()), (FUSE_ADDRESS, fuse.clone())],
            Web::Table => table.iter().map(|table| (TABLE_ADDRESS, table.clone())).chain([(FUSE_ADDRESS, fuse.clone())]).collect(),
        };
        (folders, inside.checking)
    });
    let Some((folders, checking)) = asked else { return Ok(()) };
    let mut token = 0;
    unsafe {
        controller.SetIsVisible(false)?;
        controller.cast::<ICoreWebView2Controller2>()?.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
            A: 255,
            R: 0,
            G: 0,
            B: 0,
        })?;
        let view = controller.CoreWebView2()?;
        view.cast::<ICoreWebView2_8>()?.SetIsMuted(checking)?;

        let settings = view.Settings()?.cast::<ICoreWebView2Settings3>()?;
        settings.SetAreBrowserAcceleratorKeysEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;

        // The browser asks us before the page sees the key, so a frozen game can't swallow it.
        controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let (mut key, mut kind) = (0, COREWEBVIEW2_KEY_EVENT_KIND::default());
                args.VirtualKey(&mut key)?;
                args.KeyEventKind(&mut kind)?;
                let own = inside(|inside| inside.own_keys).unwrap_or_default();
                for (own, news) in own.into_iter().zip([News::Back, News::Lock]) {
                    if !own.is_some_and(|own| own.is_pressed(key)) {
                        continue;
                    }
                    args.SetHandled(true)?;
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                        say(news);
                    }
                }
                // It is Bombers' own key. In a game it does nothing, and Windows' menu of the window doesn't open either.
                if key == u32::from(VK_SPACE.0) && GetKeyState(i32::from(VK_MENU.0)) < 0 {
                    args.SetHandled(true)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut words = PWSTR::null();
                args.TryGetWebMessageAsString(&mut words)?;
                let words = take_pwstr(words);
                if web == Web::Town {
                    say(News::Town(words));
                } else if web == Web::Table {
                    // Its sounds are asked about by Bombers' own script in it, and not by the page.
                    say(if from_page(&words) == Some(FromPage::Wants) { News::TableWantsLevel } else { News::Table(words) });
                } else if words == "bombers:drew" {
                    say(News::Drew);
                } else if words == "bombers:top" {
                    say(News::Top);
                } else if words == "bombers:over-top" {
                    say(News::OverTop);
                } else if from_page(&words) == Some(FromPage::Wants) {
                    say(News::WantsLevel);
                } else if let Some(pace) = words.strip_prefix("bombers:pace ") {
                    say(News::Pace(pace.into()));
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                let mut fine = BOOL::default();
                if let Some(args) = args {
                    args.IsSuccess(&mut fine)?;
                }
                if !fine.as_bool() {
                    broke(web, "its page didn't load".into());
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(args) = args {
                    args.ProcessFailedKind(&mut kind)?;
                }
                // A frozen page is told about here too, and the way back still works, so it isn't ended for that.
                if kind != COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
                    broke(web, format!("the web view stopped ({})", kind.0));
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                args.map_or(Ok(()), |args| args.SetHandled(true))
            })),
            &mut token,
        )?;

        for (address, folder) in folders {
            view.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(
                &HSTRING::from(address),
                &HSTRING::from(folder.as_path()),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
            )?;
        }
        let ready = move || {
            inside(|inside| inside.seat(web).controller = Some(controller.clone()));
            go(web).unwrap_or_else(|error| broke(web, error.to_string()));
        };
        // The town says all of that itself, and a page that is watched all the time never rests.
        if web == Web::Town {
            ready();
            return Ok(());
        }
        // Without it the page stays on the speakers Windows uses.
        let (method, with) = SPEAKERS_LEAVE;
        view.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from(with),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|result, _| {
                if let Err(error) = result {
                    eprintln!("a page can't be given other speakers: {error}");
                }
                Ok(())
            })),
        )?;
        if web == Web::Table {
            view.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(IN_PAGE),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |result, _| {
                    result?;
                    ready();
                    Ok(())
                })),
            )?;
            return Ok(());
        }
        view.cast::<ICoreWebView2_8>()?.add_IsDocumentPlayingAudioChanged(
            &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(|view, _| {
                let mut plays = BOOL::default();
                if let Some(view) = view {
                    view.cast::<ICoreWebView2_8>()?.IsDocumentPlayingAudio(&mut plays)?;
                }
                say(News::Plays(plays.as_bool()));
                Ok(())
            })),
            &mut token,
        )?;
        view.AddScriptToExecuteOnDocumentCreated(
            &HSTRING::from(IN_PAGE),
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|result, _| result.map(drop))),
        )?;
        view.AddScriptToExecuteOnDocumentCreated(
            &HSTRING::from(include_str!("watch.js")),
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |result, _| {
                result?;
                ready();
                Ok(())
            })),
        )?;
    }
    Ok(())
}

// For the self-check: the web view's own window in one of ours, where Windows sends the keys that are pressed in a page.
pub fn page_in(host: HWND) -> Option<HWND> {
    unsafe extern "system" fn look(hwnd: HWND, found: LPARAM) -> BOOL {
        let mut name = [0u16; 64];
        let long = unsafe { GetClassNameW(hwnd, &mut name) } as usize;
        if String::from_utf16_lossy(&name[..long]) == "Chrome_WidgetWin_1" {
            unsafe { *(found.0 as *mut HWND) = hwnd };
        }
        true.into()
    }
    let mut found = HWND::default();
    let _ = unsafe { EnumChildWindows(Some(host), Some(look), LPARAM(&raw mut found as isize)) };
    (!found.is_invalid()).then_some(found)
}

// The same key message Windows would send it, without touching the real keyboard.
fn press_back() {
    let Some(found) = inside(|inside| inside.game.host).and_then(page_in) else {
        say(News::Broke("no window to press the key in".into()));
        return;
    };
    unsafe {
        let _ = PostMessageW(Some(found), WM_SYSKEYDOWN, WPARAM(VK_F10.0 as usize), LPARAM(0x0044_0001));
        let _ = PostMessageW(Some(found), WM_SYSKEYUP, WPARAM(VK_F10.0 as usize), LPARAM(0xC044_0001));
    }
}

// For the self-check: its window gets the keyboard of its own thread, which nobody types on. What is in front stays in front.
pub fn take_keyboard() {
    if let Some(parent) = inside(|inside| inside.parent) {
        unsafe {
            let _ = EnableWindow(parent, true);
            let _ = SetFocus(Some(parent));
        }
    }
}

pub fn leave_keyboard() {
    if let Some(parent) = inside(|inside| inside.parent) {
        unsafe {
            let _ = SetFocus(None);
            let _ = EnableWindow(parent, false);
        }
    }
}

// Only the messages, and which keys this thread takes to be held. The real keyboard isn't touched.
fn send_key(key: u32, down: bool, alt: bool) -> bool {
    let place = unsafe { MapVirtualKeyW(key, MAPVK_VK_TO_VSC) } as isize;
    let more = 1 | (place << 16) | (isize::from(alt) << 29) | if down { 0 } else { 0xC000_0000 };
    let message = match (alt || key == u32::from(VK_F10.0), down) {
        (true, true) => WM_SYSKEYDOWN,
        (true, false) => WM_SYSKEYUP,
        (false, true) => WM_KEYDOWN,
        (false, false) => WM_KEYUP,
    };
    let to = added::page_with_keys().unwrap_or_else(|| unsafe { GetFocus() });
    !to.is_invalid() && unsafe { PostMessageW(Some(to), message, WPARAM(key as usize), LPARAM(more)) }.is_ok()
}

fn held_keys(key: Key) -> impl Iterator<Item = u32> {
    [VK_CONTROL, VK_MENU, VK_SHIFT].into_iter().zip(key.held).filter(|(_, is_held)| *is_held).map(|(held, _)| u32::from(held.0))
}

// For the self-check: a key as Windows sends it, to the window that has the keyboard. False if none has.
pub fn press(key: Key) -> bool {
    let mut held = [0u8; 256];
    held_keys(key).for_each(|number| held[number as usize] = 0x80);
    let _ = unsafe { SetKeyboardState(&held) };
    let alt = key.held[1];
    held_keys(key).chain([key.number]).all(|number| send_key(number, true, alt)) && send_key(key.number, false, alt)
}

// Whose the keyboard is, for the self-check.
pub fn keyboard_is() -> String {
    let (has, parent) = (unsafe { GetFocus() }, inside(|inside| inside.parent));
    let held = [("ctrl", VK_CONTROL), ("alt", VK_MENU), ("shift", VK_SHIFT), ("windows", VK_LWIN), ("windows", VK_RWIN)];
    let held: Vec<&str> = held.into_iter().filter(|(_, key)| unsafe { GetKeyState(key.0.into()) } < 0).map(|(name, _)| name).collect();
    format!("held {held:?}, the keyboard is {}", if Some(has) == parent { "Bombers'" } else if has.is_invalid() { "nobody's" } else { "another window's" })
}

// How long nothing was done on this PC, with the keyboard or the mouse. It is only the time: not what was done, or where.
pub fn idle() -> Duration {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut last) }.as_bool() {
        return Duration::ZERO;
    }
    Duration::from_millis(unsafe { GetTickCount() }.wrapping_sub(last.dwTime).into())
}

// The window has been too busy to read it.
pub fn is_key_waiting() -> bool {
    unsafe { PeekMessageW(&mut MSG::default(), None, WM_KEYFIRST, WM_KEYLAST, PM_NOREMOVE) }.as_bool()
}

// The window is minimized, so nobody sees it.
pub fn is_away() -> bool {
    inside(|inside| inside.minimized) == Some(true)
}

// Somebody typed on this PC meanwhile, and Windows took back what this thread was told is held. The key was then another one.
pub fn was_disturbed(key: Key) -> bool {
    let is_held = |number: u16| unsafe { GetKeyState(number.into()) } < 0;
    [VK_CONTROL, VK_MENU, VK_SHIFT].into_iter().zip(key.held).any(|(number, held)| is_held(number.0) != held) || is_held(VK_LWIN.0) || is_held(VK_RWIN.0)
}

// Ctrl, Alt and Shift are let go of last.
pub fn let_up(key: Key) {
    let _ = unsafe { SetKeyboardState(&[0; 256]) };
    for number in held_keys(key) {
        send_key(number, false, false);
    }
}

// For the self-check: what Windows tells the window when the mouse flicks across its top edge. The real mouse stays put.
fn touch_top() {
    let Some(parent) = inside(|inside| inside.parent) else { return };
    let mut at = POINT { x: 300, y: 3 };
    unsafe {
        let _ = ClientToScreen(parent, &mut at);
        let both = (at.x as u16 as isize) | ((at.y as u16 as isize) << 16);
        let _ = PostMessageW(Some(parent), WM_NCMOUSEMOVE, WPARAM(HTTOP as usize), LPARAM(both));
        let _ = PostMessageW(Some(parent), WM_NCMOUSELEAVE, WPARAM(0), LPARAM(0));
    }
}

// The same for the left button, anywhere inside the window.
fn move_mouse(does: Mouse, x: f32, y: f32) {
    let Some(parent) = inside(|inside| inside.parent) else { return };
    let scale = unsafe { GetDpiForWindow(parent) } as f32 / 96.0;
    let at = LPARAM(((x * scale) as u16 as isize) | (((y * scale) as u16 as isize) << 16));
    let send = |message, held| {
        let _ = unsafe { PostMessageW(Some(parent), message, WPARAM(held), at) };
    };
    match does {
        Mouse::Press => {
            send(WM_MOUSEMOVE, 0);
            send(WM_LBUTTONDOWN, 1);
        }
        Mouse::Move => send(WM_MOUSEMOVE, 0),
        Mouse::Drag => send(WM_MOUSEMOVE, 1),
        Mouse::Release => send(WM_LBUTTONUP, 0),
    }
}

// What Windows would do with a press where the mouse was last: true drags the window, false is a press on what is there.
pub fn drags_window(x: f32, y: f32) -> Option<bool> {
    let parent = inside(|inside| inside.parent)?;
    let scale = unsafe { GetDpiForWindow(parent) } as f32 / 96.0;
    let mut at = POINT { x: (x * scale) as i32, y: (y * scale) as i32 };
    let hit = unsafe {
        let _ = ClientToScreen(parent, &mut at);
        SendMessageW(parent, WM_NCHITTEST, None, Some(LPARAM((at.x as u16 as isize) | ((at.y as u16 as isize) << 16))))
    };
    Some(hit.0 == HTCAPTION as isize)
}

// The whole screen, or as big as it was.
pub fn fill_screen(window: isize) {
    let window = HWND(window as *mut c_void);
    unsafe {
        let _ = ShowWindowAsync(window, if IsZoomed(window).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
    }
}

pub fn put_away(window: isize) {
    // Minimized the usual way, the self-check's would take the keyboard when it comes back.
    let how = if crate::is_checking() { SW_SHOWMINNOACTIVE } else { SW_MINIMIZE };
    let _ = unsafe { ShowWindowAsync(HWND(window as *mut c_void), how) };
}

// ---- the self-check's window ----

// To the right of every screen.
fn aside() -> i32 {
    unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN) + 3000 }
}

// The user may be at the PC, so nobody sees the self-check: no window on a screen, no key on the taskbar.
pub fn show_aside(window: isize, size: (f32, f32)) -> anyhow::Result<()> {
    let window = HWND(window as *mut c_void);
    unsafe {
        let extra = GetWindowLongPtrW(window, GWL_EXSTYLE) & !(WS_EX_APPWINDOW.0 as isize) | (WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE).0 as isize;
        SetWindowLongPtrW(window, GWL_EXSTYLE, extra);
        // Nor does it fly over them on its way to being minimized.
        let on = BOOL::from(true);
        DwmSetWindowAttribute(window, DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const on).cast(), size_of_val(&on) as u32)?;
        let quiet = SWP_NOZORDER | SWP_NOACTIVATE;
        SetWindowPos(window, None, aside(), 100, 1000, 700, quiet | SWP_FRAMECHANGED)?;
        // As big inside as the real one.
        let (mut outer, mut inner) = (RECT::default(), RECT::default());
        GetWindowRect(window, &mut outer)?;
        GetClientRect(window, &mut inner)?;
        let scale = GetDpiForWindow(window) as f32 / 96.0;
        let [w, h] = [size.0, size.1].map(|long| (long * scale).round() as i32);
        let (w, h) = (w + outer.right - outer.left - inner.right, h + outer.bottom - outer.top - inner.bottom);
        SetWindowPos(window, None, aside(), 100, w, h, quiet)?;
        anyhow::ensure!(MonitorFromWindow(window, MONITOR_DEFAULTTONULL).is_invalid(), "it would be on a screen");
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
    }
    Ok(())
}

// Whatever moves it, filling the screen included, it stays there. If not, the check ends.
fn stay_aside(window: HWND, message: u32, two: LPARAM) {
    match message {
        WM_WINDOWPOSCHANGING => {
            let goes = unsafe { &mut *(two.0 as *mut WINDOWPOS) };
            // Nor does it ever take the keyboard.
            goes.flags |= SWP_NOACTIVATE;
            if !goes.flags.contains(SWP_NOMOVE) {
                goes.x = aside();
            }
        }
        WM_WINDOWPOSCHANGED => unsafe {
            if IsWindowVisible(window).as_bool() && !MonitorFromWindow(window, MONITOR_DEFAULTTONULL).is_invalid() {
                let _ = ShowWindow(window, SW_HIDE);
                eprintln!("[test] FAILED: the self-check's window came onto a screen");
                std::process::exit(1);
            }
        },
        _ => {}
    }
}

// For the self-check.
pub fn minimize(on: bool) {
    if let Some(parent) = inside(|inside| inside.parent) {
        let _ = unsafe { ShowWindow(parent, if on { SW_SHOWMINNOACTIVE } else { SW_SHOWNOACTIVATE }) };
    }
}

pub fn is_minimized() -> bool {
    inside(|inside| inside.parent).is_some_and(|parent| unsafe { IsIconic(parent) }.as_bool())
}

// Whose the mouse is at a point of the window: Bombers' own, or the game's.
pub fn is_ours_at(x: f32, y: f32) -> Option<bool> {
    let parent = inside(|inside| inside.parent)?;
    let scale = unsafe { GetDpiForWindow(parent) } as f32 / 96.0;
    let at = POINT { x: (x * scale) as i32, y: (y * scale) as i32 };
    let hit = unsafe { ChildWindowFromPointEx(parent, at, CWP_SKIPINVISIBLE | CWP_SKIPDISABLED) };
    // A console's lets the mouse through while it isn't for the game.
    inside(|inside| hit == parent || (hit == inside.console.host && (inside.entered != Some(Entered::Console) || inside.bar)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_a_game_had_saved_stays_words() {
        let said = start_from("https://a/b.html", r#"{"records":{"name":"\"); alert(1); (\""}}"#);
        let old = said.split_once("JSON.parse(").and_then(|(_, rest)| rest.strip_suffix(");")).unwrap();
        let old: String = serde_json::from_str(old).unwrap();
        let old: serde_json::Value = serde_json::from_str(&old).unwrap();
        assert_eq!(old["records"]["name"], "\"); alert(1); (\"");
        assert!(said.contains(r#"=== "https://a/b.html")"#), "{said}");
    }
}
