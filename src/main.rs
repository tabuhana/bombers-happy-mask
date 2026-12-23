mod art;
mod check;
mod desk;
mod look;
mod play;
mod screens;
mod tree;

use std::path::{Path, PathBuf};

use futures::channel::mpsc::unbounded;
use gpui::{App, AppContext, Bounds, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::art::Art;
use crate::desk::{Desk, RIM};

fn handle_of(window: &gpui::Window) -> anyhow::Result<isize> {
    let handle = HasWindowHandle::window_handle(window).map_err(|error| anyhow::anyhow!("no window handle: {error}"))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(handle.hwnd.get()),
        other => anyhow::bail!("not a Windows window: {other:?}"),
    }
}

fn here() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn games() -> PathBuf {
    here().join("../../../../game-vibes-kit/games")
}

fn open(cx: &mut App) {
    desk::bind(cx);
    let renderer = cx.svg_renderer();
    cx.spawn(async move |cx| {
        let art = cx.background_spawn(async move { Art::draw(&renderer) }).await?;
        cx.update(|cx| open_window(art, cx))
    })
    .detach_and_log_err(cx);
    cx.on_window_closed(|cx, _| cx.quit()).detach();
}

fn open_window(art: Art, cx: &mut App) -> anyhow::Result<()> {
    let games = std::path::absolute(games())?;
    anyhow::ensure!(games.is_dir(), "no games in {}", games.display());
    // The self-check stays quiet and leaves the keyboard where it is.
    let checking = std::env::args().any(|word| word.starts_with("--check"));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1230.), px(737.)), cx))),
        titlebar: Some(TitlebarOptions {
            title: Some("Happy Mask".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        window_min_size: Some(size(px(720.), px(480.))),
        focus: !checking,
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        let hwnd = handle_of(window).expect("the window has a handle");
        let (tell, news) = unbounded();
        play::start(hwnd, RIM, games, here().join(if checking { "target/check-saves" } else { "saves" }), checking, tell).expect("the web view's window opens");
        let desk = cx.new(|cx| Desk::new(art, news, cx));
        desk.read(cx).focus.clone().focus(window, cx);
        if checking {
            check::run(desk.clone(), window, cx);
        }
        desk
    })
    .detach_and_log_err(cx);
    Ok(())
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    gpui_platform::application().with_assets(look::Assets).run(open);
}
