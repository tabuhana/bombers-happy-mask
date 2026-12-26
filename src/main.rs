mod added;
mod area;
mod art;
mod board;
mod book;
mod brain;
mod calm;
mod charts;
mod check;
mod coins;
mod console;
mod days;
mod desk;
mod drops;
mod engine;
mod field;
mod film;
mod games;
mod grid;
mod ink;
mod jar;
mod kit;
mod look;
mod pixels;
mod painting;
mod play;
mod rain;
mod region;
mod scene;
mod screens;
mod settings;
mod sorting;
mod studio;
mod terminal;
mod theme;
mod tree;
mod writing;

use std::path::{Path, PathBuf};

use bombers_shared::Heard;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use futures::future::join3;
use gpui::{App, AppContext, Bounds, Task, TitlebarOptions, WindowBounds, WindowHandle, WindowOptions, px, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND, DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};

use crate::brain::Brain;
use crate::desk::{Desk, Launch, RIM, Ready};
use crate::play::Folders;
use crate::studio::Studio;

const SIZE: (f32, f32) = (1230.0, 737.0);

fn handle_of(window: &gpui::Window) -> anyhow::Result<isize> {
    let handle = HasWindowHandle::window_handle(window).map_err(|error| anyhow::anyhow!("no window handle: {error}"))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(handle.hwnd.get()),
        other => anyhow::bail!("not a Windows window: {other:?}"),
    }
}

const KIT: &str = "../../../../game-vibes-kit/games";
const OWN_GAMES: &str = "../games";
const GAMES_DESK: &str = "../games/desk";

pub fn here() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

pub fn games() -> Vec<games::Game> {
    games::all(&here().join(KIT), &here().join(OWN_GAMES))
}

// The desk that Games opens on, if all of it is on this PC. It is written beside the games. A check can be given another.
pub fn games_desk() -> Option<PathBuf> {
    let folder = given("--desk=").map_or_else(|| here().join(GAMES_DESK), PathBuf::from);
    let folder = std::path::absolute(folder).ok()?;
    ["index.html", "models/room.glb", "models/computer.glb"].iter().all(|file| folder.join(file).is_file()).then_some(folder)
}

// The program that plays console games, beside this one or where it is built. Without it no console stands on the desk.
pub fn console_program() -> Option<PathBuf> {
    const NAME: &str = "fuse-console.exe";
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(NAME)));
    let built = std::path::absolute(here().join("../consoles/target/release").join(NAME)).ok();
    beside.into_iter().chain(built).find(|file| file.is_file())
}

// The pages and models of the 3D Home. A check can be given others, to try a new place before Home has it.
pub fn town() -> PathBuf {
    given("--town=").map_or_else(|| here().join("town"), PathBuf::from)
}

// What a check is told beside its name. What the shell round it knows is forgotten when Happy Mask starts.
pub fn given(name: &str) -> Option<String> {
    std::env::args().filter(|_| is_checking()).find_map(|word| Some(word.strip_prefix(name)?.to_owned()))
}

fn folders() -> anyhow::Result<Folders> {
    let find = |folder: PathBuf| {
        let folder = std::path::absolute(folder)?;
        anyhow::ensure!(folder.is_dir(), "there is no {}", folder.display());
        Ok(folder)
    };
    Ok(Folders {
        games: find(here().join(KIT))?,
        own_games: find(here().join(OWN_GAMES))?,
        town: find(town())?,
        fuse: find(here().join("../games/engines/3d/assets"))?,
        table: games_desk(),
        saves: saves(),
    })
}

// The self-check stays quiet, leaves the keyboard where it is, and has a Home of its own.
pub fn is_checking() -> bool {
    std::env::args().any(|word| word.starts_with("--check"))
}

pub fn saves() -> PathBuf {
    here().join(if is_checking() { "target/check-saves" } else { "saves" })
}

fn open(cx: &mut App) {
    desk::bind(cx);
    if is_checking() {
        check::begin().expect("the check can write what it needs");
    }
    let window = open_window(cx);
    let studio = Studio::new(cx.svg_renderer(), saves().join("pictures"));
    cx.spawn(async move |cx| {
        let ready = cx.background_spawn(async move { Ready::make(studio, saves().join("board.json"), SIZE) });
        let (window, ready, brain) = join3(window, ready, Brain::open(cx.background_executor().clone())).await;
        let moved_in = window.and_then(|window| cx.update(|cx| move_in(window, ready?, brain, cx)));
        if let Err(error) = moved_in {
            eprintln!("Bombers can't open: {error:#}");
            cx.update(|cx| cx.quit());
        }
    })
    .detach();
    cx.on_window_closed(|cx, _| cx.quit()).detach();
}

// With the art in it, before anything else is there.
fn open_window(cx: &mut App) -> Task<anyhow::Result<WindowHandle<Launch>>> {
    let checking = is_checking();
    let usual = WindowOptions::default();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(SIZE.0), px(SIZE.1)), cx))),
        titlebar: Some(TitlebarOptions {
            title: Some("Happy Mask".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        window_min_size: Some(size(px(720.), px(480.))),
        focus: !checking,
        // The self-check's is shown further down, outside every screen.
        show: !checking,
        // A window that isn't in front draws less often. The self-check never is, and measures.
        inactive_frame_interval: usual.inactive_frame_interval.filter(|_| !checking),
        ..usual
    };
    cx.open_window(options, move |window, cx| {
        let hwnd = handle_of(window).expect("the window has a handle");
        square_corners(hwnd);
        if checking {
            // GPUI hears of its size once it is done here.
            cx.spawn(async move |_| play::show_aside(hwnd, SIZE).expect("the self-check's window stays off the screens")).detach();
        }
        cx.new(|_| Launch::new(&brain::remembered()))
    })
}

// Home takes the place of the art, which goes on over it for a moment.
fn move_in(window: WindowHandle<Launch>, ready: Ready, brain: (Brain, UnboundedReceiver<Heard>), cx: &mut App) -> anyhow::Result<()> {
    let folders = folders()?;
    let checking = is_checking();
    window.update(cx, |launch, window, cx| {
        let launch = (launch.art.clone(), launch.began);
        let hwnd = handle_of(window).expect("the window has a handle");
        let (tell, news) = unbounded();
        play::start(hwnd, RIM, folders, checking, tell).expect("the web views' windows open");
        let carried = drops::start(hwnd).expect("the window takes drops");
        let handle = gpui::Window::window_handle(window);
        let desk = window.replace_root(cx, |_, cx| Desk::new(brain, ready, news, carried, handle, launch, cx));
        desk.read(cx).focus.clone().focus(window, cx);
        // Windows closes it, and what was typed last is still on its way.
        let closes = desk.downgrade();
        window.on_window_should_close(cx, move |_, cx| closes.update(cx, |desk, cx| desk.leave(cx)).is_err());
        if checking {
            check::run(desk, window, cx);
        }
    })
}

// Windows rounds a window its own way, always the same, and draws a line round it. Ours has the corners of what is in it.
fn square_corners(window: isize) {
    let window = HWND(window as *mut _);
    let set = |what: DWMWINDOWATTRIBUTE, to: u32| {
        let done = unsafe { DwmSetWindowAttribute(window, what, (&raw const to).cast(), size_of_val(&to) as u32) };
        if let Err(error) = done {
            eprintln!("the window's own corners stay: {error}");
        }
    };
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0 as u32);
    set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    terminal::forget_who_started_us();
    gpui_platform::application().with_assets(look::Assets).run(open);
}
