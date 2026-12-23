// The web view a game runs in: a child window of ours that fills the inner screen area. The bar slides over it.
// All of its window work runs from its own message, because GPUI can't be called back while it is drawing.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::PathBuf;

use futures::channel::mpsc::UnboundedSender;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    AcceleratorKeyPressedEventHandler, AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    CapturePreviewCompletedHandler, CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler, NavigationCompletedEventHandler,
    NewWindowRequestedEventHandler, ProcessFailedEventHandler, WebMessageReceivedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{STGM_CREATE, STGM_READWRITE};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, VK_F10};
use windows::Win32::UI::Shell::{DefSubclassProc, SHCreateStreamOnFileEx, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR, w};

const DO_ORDERS: u32 = WM_APP + 1;
const TAKE_KEYS: u32 = WM_APP + 2;
const HOST: PCWSTR = w!("HappyMaskGame");
const BACKING: PCWSTR = w!("HappyMaskBacking");
// Never leaves this PC: the web view answers this address from the games folder.
const ADDRESS: &str = "games.bombers.example";

pub enum Order {
    Ready,
    Open(&'static str),
    Show,
    Enter,
    Leave,
    // The mouse is on the bar, so the game doesn't get it, or it is the game's again.
    Bar(bool),
    Hide,
    Close,
    Run(&'static str),
    PressBack,
    TouchTop,
    Mouse(Mouse, f32, f32),
    Picture(PathBuf),
}

// What the self-check does with its pretend mouse.
#[derive(Clone, Copy)]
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
    // The window is being dragged or resized, or that has ended.
    Held(bool),
    Pace(String),
    Broke(String),
    Pictured,
}

struct Inside {
    parent: HWND,
    host: HWND,
    backing: HWND,
    rim: f32,
    bar: bool,
    games: PathBuf,
    saves: PathBuf,
    checking: bool,
    tell: UnboundedSender<News>,
    orders: VecDeque<Order>,
    environment: Option<ICoreWebView2Environment>,
    controller: Option<ICoreWebView2Controller>,
    wanted: Option<&'static str>,
    entered: bool,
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

fn controller() -> Option<ICoreWebView2Controller> {
    inside(|inside| inside.controller.clone()).flatten()
}

pub fn start(
    parent: isize,
    rim: f32,
    games: PathBuf,
    saves: PathBuf,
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
            CreateWindowExW(extra, name, None, WS_CHILD | WS_CLIPSIBLINGS, 0, 0, 1, 1, Some(parent), None, Some(module), None)
        };
        // The window has no picture of its own under GPUI's, so what a resize uncovers would show the desktop.
        let backing = make(WS_EX_LAYERED | WS_EX_NOACTIVATE, BACKING)?;
        let _ = EnableWindow(backing, false);
        SetLayeredWindowAttributes(backing, COLORREF(0), 255, LWA_ALPHA)?;
        let host = make(WINDOW_EX_STYLE::default(), HOST)?;
        SetWindowPos(host, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE)?;
        INSIDE.set(Some(Inside {
            parent,
            host,
            backing,
            rim,
            bar: false,
            games,
            saves,
            checking,
            tell,
            orders: VecDeque::new(),
            environment: None,
            controller: None,
            wanted: None,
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
        inside.orders.push_back(order);
        inside.host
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
    match message {
        WM_SIZE | WM_DPICHANGED => fit(),
        WM_ENTERSIZEMOVE => say(News::Held(true)),
        WM_EXITSIZEMOVE => say(News::Held(false)),
        // Windows gives the keys to the outer window when it comes back to the front.
        WM_SETFOCUS => {
            if let Some(host) = inside(|inside| inside.entered.then_some(inside.host)).flatten() {
                let _ = unsafe { PostMessageW(Some(host), TAKE_KEYS, WPARAM(0), LPARAM(0)) };
            }
        }
        _ => {}
    }
    answer
}

fn take_keys() {
    if let Some(controller) = controller() {
        let _ = unsafe { controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) };
    }
}

fn fit() {
    let Some((parent, host, backing, rim, controller)) =
        inside(|inside| (inside.parent, inside.host, inside.backing, inside.rim, inside.controller.clone()))
    else {
        return;
    };
    let mut all = RECT::default();
    if unsafe { GetClientRect(parent, &mut all) }.is_err() || all.right == 0 || all.bottom == 0 {
        return;
    }
    let scale = unsafe { GetDpiForWindow(parent) } as f32 / 96.0;
    let rim = (rim * scale).round() as i32;
    let (w, h) = (all.right - rim * 2, all.bottom - rim * 2);
    for window in [backing, host] {
        let _ = unsafe { SetWindowPos(window, None, rim, rim, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
    }
    if let Some(controller) = controller {
        let _ = unsafe { controller.SetBounds(RECT { left: 0, top: 0, right: w, bottom: h }) };
    }
}

fn show(on: bool) {
    let Some((host, backing, controller)) = inside(|inside| (inside.host, inside.backing, inside.controller.clone()))
    else {
        return;
    };
    let how = if on { SW_SHOWNA } else { SW_HIDE };
    unsafe {
        let _ = ShowWindow(backing, how);
        let _ = ShowWindow(host, how);
        if let Some(controller) = controller {
            let _ = controller.SetIsVisible(on);
        }
    }
}

// Until a game is entered, and while the mouse is on the bar, the mouse belongs to what GPUI shows over the game.
fn share_mouse() {
    if let Some((host, on)) = inside(|inside| (inside.host, inside.entered && !inside.bar)) {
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
            inside(|inside| inside.wanted = Some(game));
            enter(false);
            show(true);
            go()?;
        }
        Order::Show => {
            enter(false);
            show(true);
        }
        Order::Enter => {
            enter(true);
            take_keys();
        }
        Order::Leave => {
            enter(false);
            if let Some(parent) = inside(|inside| inside.parent) {
                let _ = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(parent)) };
            }
        }
        Order::Bar(bar) => {
            inside(|inside| inside.bar = bar);
            share_mouse();
            if !bar && inside(|inside| inside.entered) == Some(true) {
                take_keys();
            }
        }
        Order::Hide => show(false),
        Order::Close => {
            show(false);
            close()?;
            make_view()?;
        }
        Order::Run(script) => {
            if let Some(view) = view()? {
                let done = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
                unsafe { view.ExecuteScript(&HSTRING::from(script), &done)? };
            }
        }
        Order::PressBack => press_back(),
        Order::TouchTop => touch_top(),
        Order::Mouse(does, x, y) => move_mouse(does, x, y),
        Order::Picture(file) => {
            if let Some(view) = view()? {
                let stream = unsafe {
                    SHCreateStreamOnFileEx(&HSTRING::from(file.as_path()), (STGM_CREATE | STGM_READWRITE).0, 0, true, None)?
                };
                let kept = stream.clone();
                let done = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                    drop(kept);
                    say(result.map_or_else(|error| News::Broke(error.to_string()), |()| News::Pictured));
                    Ok(())
                }));
                unsafe { view.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &done)? };
            }
        }
    }
    Ok(())
}

fn view() -> webview2_com::Result<Option<ICoreWebView2>> {
    Ok(controller().map(|controller| unsafe { controller.CoreWebView2() }).transpose()?)
}

fn close() -> webview2_com::Result<()> {
    let old = inside(|inside| {
        inside.wanted = None;
        inside.controller.take()
    });
    if let Some(old) = old.flatten() {
        unsafe { old.Close()? };
    }
    Ok(())
}

fn make_environment() -> webview2_com::Result<()> {
    let Some(saves) = inside(|inside| inside.saves.clone()) else { return Ok(()) };
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --autoplay-policy=no-user-gesture-required"
                .into(),
        );
        CreateCoreWebView2EnvironmentWithOptions(
            None,
            &HSTRING::from(saves.as_path()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|result, environment| {
                result?;
                inside(|inside| inside.environment = environment);
                make_view().unwrap_or_else(|error| say(News::Broke(error.to_string())));
                Ok(())
            })),
        )?;
    }
    Ok(())
}

fn make_view() -> webview2_com::Result<()> {
    let Some((Some(environment), host)) = inside(|inside| (inside.environment.clone(), inside.host)) else {
        return Ok(());
    };
    let made = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(|result, controller| {
        result?;
        if let Some(controller) = controller {
            prepare(controller).unwrap_or_else(|error| say(News::Broke(error.to_string())));
        }
        Ok(())
    }));
    unsafe { environment.CreateCoreWebView2Controller(host, &made)? };
    Ok(())
}

// Opens the wanted game, if there is one and the web view is ready for it. Whichever comes last calls this.
fn go() -> webview2_com::Result<()> {
    let Some((Some(game), Some(controller))) = inside(|inside| (inside.wanted, inside.controller.clone())) else {
        return Ok(());
    };
    inside(|inside| inside.wanted = None);
    fit();
    unsafe {
        controller.SetIsVisible(true)?;
        controller.CoreWebView2()?.Navigate(&HSTRING::from(format!("https://{ADDRESS}/{game}/index.html")))?;
    }
    Ok(())
}

fn prepare(controller: ICoreWebView2Controller) -> webview2_com::Result<()> {
    let Some((games, checking)) = inside(|inside| (inside.games.clone(), inside.checking)) else { return Ok(()) };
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
                if key == VK_F10.0 as u32 {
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
            &WebMessageReceivedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut words = PWSTR::null();
                args.TryGetWebMessageAsString(&mut words)?;
                let words = take_pwstr(words);
                if words == "bombers:drew" {
                    say(News::Drew);
                } else if words == "bombers:top" {
                    say(News::Top);
                } else if words == "bombers:over-top" {
                    say(News::OverTop);
                } else if let Some(pace) = words.strip_prefix("bombers:pace ") {
                    say(News::Pace(pace.into()));
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(|_, args| {
                let mut fine = BOOL::default();
                if let Some(args) = args {
                    args.IsSuccess(&mut fine)?;
                }
                if !fine.as_bool() {
                    say(News::Broke("the game's page didn't load".into()));
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(|_, args| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(args) = args {
                    args.ProcessFailedKind(&mut kind)?;
                }
                // A frozen page is told about here too, and the way back still works, so it isn't ended for that.
                if kind != COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
                    say(News::Broke(format!("the web view stopped ({})", kind.0)));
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

        view.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(
            &HSTRING::from(ADDRESS),
            &HSTRING::from(games.as_path()),
            COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW,
        )?;
        view.AddScriptToExecuteOnDocumentCreated(
            &HSTRING::from(include_str!("watch.js")),
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |result, _| {
                result?;
                inside(|inside| inside.controller = Some(controller.clone()));
                go().unwrap_or_else(|error| say(News::Broke(error.to_string())));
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
    let Some(host) = inside(|inside| inside.host) else { return };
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

// Whose the mouse is at a point of the window: Bombers' own, or the game's.
pub fn is_ours_at(x: f32, y: f32) -> Option<bool> {
    let parent = inside(|inside| inside.parent)?;
    let scale = unsafe { GetDpiForWindow(parent) } as f32 / 96.0;
    let at = POINT { x: (x * scale) as i32, y: (y * scale) as i32 };
    let hit = unsafe { ChildWindowFromPointEx(parent, at, CWP_SKIPINVISIBLE | CWP_SKIPDISABLED) };
    Some(hit == parent)
}
