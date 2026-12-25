// The web views, one for games and one for Home in 3D: child windows of ours that fill the inner screen area. The bar slides
// over them.
// All of its window work runs from its own message, because GPUI can't be called back while it is drawing.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::PathBuf;
use std::time::Duration;

use futures::channel::mpsc::UnboundedSender;
use bombers_shared::sound::{FromPage, IN_PAGE, SPEAKERS_LEAVE, from_page};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    CallDevToolsProtocolMethodCompletedHandler, CapturePreviewCompletedHandler, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler, IsDocumentPlayingAudioChangedEventHandler, NavigationCompletedEventHandler,
    NewWindowRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{STGM_CREATE, STGM_READWRITE};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, GetKeyState, GetLastInputInfo, LASTINPUTINFO, MAPVK_VK_TO_VSC, MapVirtualKeyW, SetFocus, SetKeyboardState, VK_CONTROL, VK_F10, VK_MENU, VK_SHIFT, VkKeyScanW,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SHCreateStreamOnFileEx, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w};

const DO_ORDERS: u32 = WM_APP + 1;
const TAKE_KEYS: u32 = WM_APP + 2;
const HOST: PCWSTR = w!("HappyMaskGame");
const BACKING: PCWSTR = w!("HappyMaskBacking");
// Never leaves this PC: the web view answers this address from the games folder.
const ADDRESS: &str = "games.bombers.example";
const TOWN_ADDRESS: &str = "town.bombers.example";
const FUSE_ADDRESS: &str = "fuse.bombers.example";

// Which web view.
#[derive(Clone, Copy, PartialEq)]
enum Web {
    Game,
    Town,
}

pub enum Order {
    Ready,
    Open(&'static str),
    Show,
    Enter,
    Leave,
    // The mouse is on the bar, so the game doesn't get it, or it is the game's again.
    Bar(bool),
    // The one that leaves a game, from inside it.
    GameKey(Option<Key>),
    Hide,
    Close,
    Run(String),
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

    fn is_pressed(self, number: u32) -> bool {
        self.number == number && self.held == [VK_CONTROL, VK_MENU, VK_SHIFT].map(|key| unsafe { GetKeyState(key.0.into()) } < 0)
    }
}

pub struct Folders {
    pub games: PathBuf,
    pub town: PathBuf,
    pub fuse: PathBuf,
    pub saves: PathBuf,
}

// What the mouse does over the town, and what the self-check does with its pretend one.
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
    Town(String),
    TownBroke(String),
}

struct Seat {
    host: HWND,
    controller: Option<ICoreWebView2Controller>,
    // The page to open once the web view is there.
    wanted: Option<String>,
    shown: bool,
}

struct Inside {
    parent: HWND,
    game: Seat,
    town: Seat,
    backing: HWND,
    rim: f32,
    bar: bool,
    game_key: Option<Key>,
    minimized: bool,
    folders: Folders,
    checking: bool,
    tell: UnboundedSender<News>,
    orders: VecDeque<Order>,
    environment: Option<ICoreWebView2Environment>,
    entered: bool,
}

impl Inside {
    fn seat(&mut self, web: Web) -> &mut Seat {
        match web {
            Web::Game => &mut self.game,
            Web::Town => &mut self.town,
        }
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
    unsafe {
        let module = GetModuleHandleW(None)?.into();
        let black = HBRUSH(GetStockObject(BLACK_BRUSH).0);
        for (name, hear) in [(HOST, Some(hear as _)), (BACKING, Some(hear_nothing as _))] {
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
        // The town lies over the game, which loads behind it.
        let (game, town) = (make(WINDOW_EX_STYLE::default(), HOST)?, make(WINDOW_EX_STYLE::default(), HOST)?);
        for host in [game, town] {
            SetWindowPos(host, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)?;
        }
        // It is told of the mouse, because the panes lie over it.
        let _ = EnableWindow(town, false);
        let seat = |host| Seat { host, controller: None, wanted: None, shown: false };
        INSIDE.set(Some(Inside {
            parent,
            game: seat(game),
            town: seat(town),
            backing,
            rim,
            bar: false,
            game_key: None,
            minimized: false,
            folders,
            checking,
            tell,
            orders: VecDeque::new(),
            environment: None,
            entered: false,
        }));
        anyhow::ensure!(SetWindowSubclass(parent, Some(hear_parent), 1, 0).as_bool(), "the window can't be followed");
        // The self-check's window: the real mouse passing over it would change what is checked.
        if checking {
            let _ = EnableWindow(parent, false);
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
            (Order::TownMouse(now, ..), Some(Order::TownMouse(was, ..))) => now == was && matches!(now, Mouse::Move | Mouse::Drag),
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
            if inside(|inside| inside.entered) == Some(true) {
                take_keys();
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, one, two) },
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
            if let Some(host) = inside(|inside| inside.entered.then_some(inside.game.host)).flatten() {
                let _ = unsafe { PostMessageW(Some(host), TAKE_KEYS, WPARAM(0), LPARAM(0)) };
            }
        }
        _ => {}
    }
    answer
}

fn take_keys() {
    if let Some(controller) = controller(Web::Game) {
        let _ = unsafe { controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
    }
}

fn fit() {
    let Some((parent, backing, rim, seats)) = inside(|inside| {
        let seats = [&inside.game, &inside.town].map(|seat| (seat.host, seat.controller.clone()));
        (inside.parent, inside.backing, inside.rim, seats)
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
    for window in [backing, seats[0].0, seats[1].0] {
        let _ = unsafe { SetWindowPos(window, None, rim, rim, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
    }
    for controller in seats.into_iter().filter_map(|(_, controller)| controller) {
        let _ = unsafe { controller.SetBounds(RECT { left: 0, top: 0, right: w, bottom: h }) };
    }
}

fn show(web: Web, on: bool) {
    inside(|inside| inside.seat(web).shown = on);
    see();
}

fn see() {
    let Some((backing, minimized, seats)) = inside(|inside| {
        let seats = [&inside.game, &inside.town].map(|seat| (seat.host, seat.controller.clone(), seat.shown));
        (inside.backing, inside.minimized, seats)
    }) else {
        return;
    };
    let how = |on| if on { SW_SHOWNA } else { SW_HIDE };
    unsafe {
        let _ = ShowWindow(backing, how(seats.iter().any(|(.., shown)| *shown)));
        for (nth, (host, controller, shown)) in seats.into_iter().enumerate() {
            let _ = ShowWindow(host, how(shown));
            // A game goes on while the window is minimized.
            let seen = shown && !(minimized && nth == 1);
            if let Some(controller) = controller {
                let _ = controller.SetIsVisible(seen);
            }
        }
    }
}

// Until a game is entered, and while the mouse is on the bar, the mouse belongs to what GPUI shows over the game.
fn share_mouse() {
    if let Some((host, on)) = inside(|inside| (inside.game.host, inside.entered && !inside.bar)) {
        let _ = unsafe { EnableWindow(host, on) };
    }
}

fn enter(on: bool) {
    inside(|inside| inside.entered = on);
    share_mouse();
}

fn follow(order: Order) -> webview2_com::Result<()> {
    match order {
        Order::Ready => make_environment()?,
        Order::Open(game) => {
            inside(|inside| inside.game.wanted = Some(format!("https://{ADDRESS}/{game}/index.html")));
            enter(false);
            show(Web::Game, true);
            go(Web::Game)?;
        }
        Order::Show => {
            enter(false);
            show(Web::Game, true);
        }
        Order::Enter => {
            enter(true);
            take_keys();
        }
        Order::Leave => {
            enter(false);
            if let Some(parent) = inside(|inside| inside.parent) {
                let _ = unsafe { SetFocus(Some(parent)) };
            }
        }
        Order::Bar(bar) => {
            inside(|inside| inside.bar = bar);
            share_mouse();
            if !bar && inside(|inside| inside.entered) == Some(true) {
                take_keys();
            }
        }
        Order::GameKey(key) => drop(inside(|inside| inside.game_key = key)),
        Order::Hide => show(Web::Game, false),
        Order::Close => {
            show(Web::Game, false);
            close(Web::Game)?;
            make_view(Web::Game)?;
        }
        Order::ShowTown(on) => {
            let is_new = inside(|inside| inside.town.controller.is_none() && inside.town.wanted.is_none());
            show(Web::Town, on);
            if on && is_new == Some(true) {
                inside(|inside| inside.town.wanted = Some(format!("https://{TOWN_ADDRESS}/room/index.html")));
                make_view(Web::Town)?;
            }
        }
        Order::TellTown(what) => {
            if let Some(view) = view(Web::Town)? {
                unsafe { view.PostWebMessageAsJson(&HSTRING::from(what))? };
            }
        }
        Order::TownMouse(does, x, y) => {
            let does = match does {
                Mouse::Move => "move",
                Mouse::Press => "press",
                Mouse::Drag => "drag",
                Mouse::Release => "release",
            };
            follow(Order::TellTown(format!(r#"{{"mouse":"{does}","x":{x},"y":{y}}}"#)))?;
        }
        Order::CloseTown => {
            show(Web::Town, false);
            close(Web::Town)?;
        }
        Order::PictureTown(file) => picture(Web::Town, file)?,
        Order::Run(script) => {
            if let Some(view) = view(Web::Game)? {
                let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                unsafe { view.ExecuteScript(&HSTRING::from(script), &done)? };
            }
        }
        Order::PressBack => press_back(),
        Order::TouchTop => touch_top(),
        Order::Mouse(does, x, y) => move_mouse(does, x, y),
        Order::Picture(file) => picture(Web::Game, file)?,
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
        options.set_additional_browser_arguments(format!(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,HardwareMediaKeyHandling{unseen} --autoplay-policy=no-user-gesture-required"
        ));
        CreateCoreWebView2EnvironmentWithOptions(
            None,
            &HSTRING::from(saves.as_path()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|result, environment| {
                result?;
                inside(|inside| inside.environment = environment);
                let town = inside(|inside| inside.town.wanted.is_some()).unwrap_or(false);
                for web in [Some(Web::Game), town.then_some(Web::Town)].into_iter().flatten() {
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
    let made = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |result, controller| {
        result?;
        if let Some(controller) = controller {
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
        Some((seat.wanted.take()?, controller))
    });
    let Some((page, controller)) = wanted.flatten() else { return Ok(()) };
    fit();
    see();
    unsafe { controller.CoreWebView2()?.Navigate(&HSTRING::from(page))? };
    Ok(())
}

fn prepare(web: Web, controller: ICoreWebView2Controller) -> webview2_com::Result<()> {
    let asked = inside(|inside| {
        let Folders { games, town, fuse, .. } = &inside.folders;
        let folders = match web {
            Web::Game => vec![(ADDRESS, games.clone())],
            Web::Town => vec![(TOWN_ADDRESS, town.clone()), (FUSE_ADDRESS, fuse.clone())],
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
                if inside(|inside| inside.game_key).flatten().is_some_and(|game| game.is_pressed(key)) {
                    args.SetHandled(true)?;
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN || kind == COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                        say(News::Back);
                    }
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
        // Without it the page stays on the speakers Windows uses.
        let (method, with) = SPEAKERS_LEAVE;
        view.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from(with),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|result, _| {
                if let Err(error) = result {
                    eprintln!("a game can't be given other speakers: {error}");
                }
                Ok(())
            })),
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

// For the self-check: the same key message Windows would send the web view, without touching the real keyboard.
fn press_back() {
    unsafe extern "system" fn look(hwnd: HWND, found: LPARAM) -> BOOL {
        let mut name = [0u16; 64];
        let long = unsafe { GetClassNameW(hwnd, &mut name) } as usize;
        if String::from_utf16_lossy(&name[..long]) == "Chrome_WidgetWin_1" {
            unsafe { *(found.0 as *mut HWND) = hwnd };
        }
        true.into()
    }
    let Some(host) = inside(|inside| inside.game.host) else { return };
    let mut found = HWND::default();
    unsafe {
        let _ = EnumChildWindows(Some(host), Some(look), LPARAM(&raw mut found as isize));
        if found.is_invalid() {
            say(News::Broke("no window to press the key in".into()));
            return;
        }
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
    let to = unsafe { GetFocus() };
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
    Some(hit == parent)
}
