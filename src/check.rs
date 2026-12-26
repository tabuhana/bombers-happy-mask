// `happy-mask.exe --check` tries the swap by itself, `--check-panes` the panes, `--check-home` Home, `--check-looks` the two looks, `--check-themes` the themes, `--check-glass` glass, `--check-town` Home in 3D, `--check-places` only what stands behind it,
// `--check-parts` the built-in parts, `--check-shown` the weather, the music and this PC, `--check-games` the games menu, `--check-desk` the games desk and the consoles, `--check-every` each game once,
// `--check-flat` the 2D Home as somebody's own, `--check-scenes` the widgets that are a small living scene, `--check-walls` the wallpapers, `--check-apps` the apps menu, `--check-added` what Link added, `--check-lock` the lock, `--check-terminal` the terminal, `--check-brain` Bombers' brain, `--check-old` what a game had saved in the Bombers from before, `--check-alone` doing without it, and then the window closes.
// The real mouse and keys are left alone.

mod daily;
mod every;
mod flat;
mod old;
mod parts;
mod scenes;
mod ways;

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::Context as _;
use bombers_shared::{Ask, Do, Heard, Talk, Tell};
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{App, AsyncWindowContext, Entity, Keystroke, ScrollDelta, ScrollEvent, Window, px};

use crate::art::{Comes, Goes};
use crate::brain;
#[cfg(feature = "pictures")]
use crate::board::Style;
use crate::board::{Board, Cut, Look, Print, Side, Source, Spot, What};
#[cfg(feature = "pictures")]
use crate::desk::RIM;
use crate::desk::{Desk, Falls, KeySpot, LockSpot, SoundSpot};
use crate::desk::town::{Behind, Part};
#[cfg(feature = "pictures")]
use crate::drops::by_hand::{self, Step};
use crate::look::picture;
use crate::play::{self, Mouse, Order};
use crate::screens::Screen;
use crate::terminal::Terminal;
use crate::theme::{Made, Theme, too_faint};
use crate::tree::Rect;

const GAME: &str = "apex-burn";

const A_THEME: &str = r##"
[colors.primary]
background = "#102a2e"
foreground = "#d8ece6"

[colors.normal]
black = "#17383d"
red = "#e88873"
green = "#8fcf9b"
yellow = "#e3c878"
blue = "#7fc0d8"
magenta = "#c5a3dc"
cyan = "#86d3c8"
white = "#d8ece6"
"##;

// A brain that goes once the check is over, and shows no icon meanwhile.
const LEAVES: &str = "background = \"off\"\n";

// What was chosen before the window opened.
const CHOSEN: &str = r#"
background = "off"
theme = "nord"
items = "terminal"
bars = "outside"

[terminal]
gaps = 13

[app-themes]
food = "white"
"#;

// The brain `--check-brain` starts itself, to be able to stop it.
static OURS: Mutex<Option<Child>> = Mutex::new(None);

// The others open Games on its menu, which is what there is without the desk.
pub fn has_desk() -> bool {
    matches!(asked().as_str(), "--check-desk" | "--check-every")
}

pub fn asked() -> String {
    std::env::args().find(|word| word.starts_with("--check")).unwrap_or_default()
}

// A Home and a brain of its own.
pub fn begin() -> anyhow::Result<()> {
    let saves = crate::saves();
    std::fs::create_dir_all(&saves)?;
    for file in ["home.json", "board.json", "notebook.json", "bombers.json"] {
        // `--check-alone` has what the brain said to the check before it, if there is any.
        if file != "bombers.json" || asked() != "--check-alone" {
            let _ = std::fs::remove_file(saves.join(file));
        }
    }
    for old in std::fs::read_dir(&saves)?.flatten().filter(|entry| entry.file_name().to_string_lossy().starts_with("bombers-")) {
        let _ = std::fs::remove_dir_all(old.path());
    }
    if asked() == "--check-flat" {
        let _ = std::fs::remove_dir_all(saves.join("pictures"));
    }
    // Whatever that check left, the look it would come back to is one that nobody gets by itself.
    let kept = saves.join("bombers.json");
    if asked() == "--check-alone" && kept.exists() {
        let mut said: serde_json::Value = serde_json::from_slice(&std::fs::read(&kept)?)?;
        said["chosen"]["values"]["theme"] = "everforest".into();
        std::fs::write(&kept, serde_json::to_vec(&said)?)?;
    }
    // The user's own pictures: one that can be a wallpaper, and one that is cut out.
    if asked() == "--check-walls" {
        let own = saves.join("pictures");
        let _ = std::fs::remove_dir_all(&own);
        std::fs::create_dir_all(&own)?;
        let colours = |x: u32, y: u32| image::Rgba([(x / 5) as u8, (y / 4) as u8, 150, 255]);
        image::RgbaImage::from_fn(1200, 800, colours).save(own.join("whole.png"))?;
        let round = |x: u32, y: u32| image::Rgba([230, 120, 90, if x.abs_diff(150).pow(2) + y.abs_diff(150).pow(2) < 150 * 150 { 255 } else { 0 }]);
        image::RgbaImage::from_fn(300, 300, round).save(own.join("cut-out.png"))?;
        // From before every added wallpaper had its place on a list.
        let mut before = serde_json::to_value(Board::first())?;
        before.as_object_mut().context("a Home is an object")?.retain(|name, _| name != "walls" && name != "outside");
        std::fs::write(saves.join("home.json"), serde_json::to_vec(&before)?)?;
    }
    if asked() == "--check-added" {
        lay_out_apps(&crate::added::own_folder()?.join("apps"))?;
    }
    // A theme of the user's own, made for Omarchy before it had `colors.toml`.
    let mine = brain::home()?.folder.join("themes/mine");
    std::fs::create_dir_all(&mine)?;
    std::fs::write(mine.join("alacritty.toml"), A_THEME)?;
    if asked() == "--check-shown" {
        std::fs::write(brain::home()?.folder.join("pretend.json"), parts::made_up()?)?;
    }
    if asked() == "--check-old" {
        old::lay_out(&brain::home()?.folder)?;
    }
    let is_brain = asked() == "--check-brain";
    std::fs::write(brain::home()?.folder.join("settings.toml"), if is_brain { CHOSEN } else { LEAVES })?;
    if is_brain {
        let mut ours = Command::new(brain::program());
        let mut ours = ours.arg(bombers_shared::STAY).env(bombers_shared::FOLDER, brain::home()?.folder).stdin(Stdio::null()).stdout(Stdio::piped()).spawn()?;
        let mut said = String::new();
        BufReader::new(ours.stdout.take().expect("it was asked for")).read_line(&mut said)?;
        anyhow::ensure!(said.trim() == bombers_shared::BEGAN, "the brain didn't start: {said}");
        *OURS.lock().expect("nobody broke it") = Some(ours);
    }
    Ok(())
}

// Two apps of ours, laid out the way Link does it. The second one has lost its page.
fn lay_out_apps(folder: &std::path::Path) -> anyhow::Result<()> {
    for (id, name) in [("ours-paper", "Paper"), ("ours-empty", "Empty")] {
        let app = folder.join(id);
        std::fs::create_dir_all(app.join("page"))?;
        let says = serde_json::json!({ "id": id, "name": name, "owner": "ours", "commit": "1", "day": "2026-12-25", "folder": "" });
        std::fs::write(app.join("app.json"), says.to_string())?;
        std::fs::write(app.join("page/index.html"), PAPER)?;
    }
    Ok(())
}

// Only ever for the home folder of a check.
const PIN: &str = "a check’s own";

const PAPER: &str = "<!doctype html><title>Paper</title><style>body{margin:0;background:#e8b04a}</style><input autofocus>";

struct Check<'a> {
    desk: Entity<Desk>,
    cx: &'a mut AsyncWindowContext,
    failed: usize,
}

pub fn run(desk: Entity<Desk>, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let mut check = Check { desk, cx, failed: 0 };
            let done = match asked().as_str() {
                "--check-panes" => check.panes().await,
                "--check-home" => check.home().await,
                "--check-looks" => check.looks().await,
                "--check-themes" => check.themes().await,
                "--check-glass" => check.glass().await,
                "--check-flat" => check.flat().await,
                "--check-scenes" => check.scenes().await,
                "--check-town" => check.town().await,
                "--check-places" => check.only_places().await,
                "--check-terminal" => check.terminals().await,
                "--check-keys" => check.windows_keys().await,
                "--check-key-list" => check.key_list().await,
                "--check-picker" => check.picker().await,
                "--check-saver" => check.saver().await,
                "--check-apps" => check.apps().await,
                "--check-added" => check.added().await,
                "--check-lock" => check.lock().await,
                "--check-games" => check.games().await,
                "--check-desk" => check.games_desk().await,
                "--check-every" => check.every_game().await,
                "--check-walls" => check.wallpapers().await,
                "--check-art" => check.art().await,
                "--check-parts" => check.parts().await,
                "--check-shown" => check.shown().await,
                "--check-old" => check.old_saves().await,
                "--check-brain" => check.brain().await,
                "--check-alone" => check.alone().await,
                _ => check.swap().await,
            };
            if let Err(error) = done {
                eprintln!("[check] stopped: {error}");
                check.failed += 1;
            }
            eprintln!("[check] {}", if check.failed == 0 { "ALL PASSED".into() } else { format!("{} FAILED", check.failed) });
            let _ = check.cx.update(|_, cx| cx.quit());
        })
        .detach();
}

impl Check<'_> {
    async fn wait(&mut self, millis: u64) {
        self.cx.background_executor().timer(Duration::from_millis(millis)).await;
    }

    fn ask<T>(&mut self, ask: impl FnOnce(&mut Desk, &mut gpui::Context<Desk>) -> T) -> anyhow::Result<T> {
        let desk = self.desk.clone();
        self.cx.update(|_, cx| desk.update(cx, ask))
    }

    async fn until(&mut self, what: &str, longest: u64, is_so: impl Fn(&Desk) -> bool) -> anyhow::Result<()> {
        for waited in 0..longest / 20 {
            if self.ask(|desk, _| is_so(desk))? {
                self.tell(&format!("{what} ({} ms)", waited * 20), true);
                return Ok(());
            }
            self.wait(20).await;
        }
        self.tell(what, false);
        Ok(())
    }

    fn tell(&mut self, what: &str, fine: bool) {
        eprintln!("[check] {}: {what}", if fine { "ok" } else { "FAILED" });
        self.failed += usize::from(!fine);
    }

    // What GPUI drew, saved from its own scene. The screen is not read.
    fn picture(&mut self, name: &str) -> anyhow::Result<()> {
        #[cfg(feature = "pictures")]
        self.cx.update(|window, _| -> anyhow::Result<()> {
            Ok(window.render_to_image()?.save(shots().join(format!("{name}.png")))?)
        })??;
        #[cfg(not(feature = "pictures"))]
        let _ = name;
        Ok(())
    }

    // How much of the window what lies under it is seen through.
    #[cfg(feature = "pictures")]
    fn clear_dots(&mut self) -> anyhow::Result<f32> {
        let picture = self.cx.update(|window, _| window.render_to_image())??;
        Ok(picture.pixels().filter(|dot| dot.0[3] == 0).count() as f32 / picture.pixels().len() as f32)
    }

    fn where_is(&mut self, screen: Screen) -> anyhow::Result<Rect> {
        let panes = self.ask(|desk, _| desk.panes())?;
        let found = panes.into_iter().find(|(_, shown, _)| *shown == Some(screen));
        found.map(|(.., at)| at).ok_or_else(|| anyhow::anyhow!("{} is not open", screen.name()))
    }

    async fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        play::order(Order::Mouse(Mouse::Press, from.0, from.1));
        for step in 1..=8 {
            let along = step as f32 / 8.0;
            let at = (from.0 + (to.0 - from.0) * along, from.1 + (to.1 - from.1) * along);
            play::order(Order::Mouse(Mouse::Drag, at.0, at.1));
            self.wait(15).await;
        }
        self.wait(320).await;
    }

    async fn release(&mut self, at: (f32, f32)) {
        play::order(Order::Mouse(Mouse::Release, at.0, at.1));
        self.wait(560).await;
    }

    async fn click(&mut self, at: (f32, f32)) {
        play::order(Order::Mouse(Mouse::Press, at.0, at.1));
        self.release(at).await;
    }

    fn keys(&mut self, keys: &'static str) -> anyhow::Result<()> {
        for key in keys.split(' ') {
            let mut key = Keystroke::parse(key)?;
            if key.key == "space" {
                key.key_char = Some(" ".into());
            }
            self.cx.update(|window, cx| window.dispatch_keystroke(key, cx))?;
        }
        Ok(())
    }

    // The way a real press comes in, to whichever window has the keyboard. The other way skips Windows, and works also when no
    // window has it.
    async fn press(&mut self, key: &str) -> anyhow::Result<()> {
        let key = play::Key::read(key).ok_or_else(|| anyhow::anyhow!("{key} is no key"))?;
        if !play::press(key) {
            self.tell("no window has the keyboard", false);
        }
        self.wait(70).await;
        // Let go of sooner, it would be another key.
        for _ in 0..100 {
            if !play::is_key_waiting() {
                break;
            }
            self.wait(10).await;
        }
        if play::was_disturbed(key) {
            eprintln!("[check] somebody typed on this PC just now, so {key:?} was another key");
        }
        play::let_up(key);
        self.wait(60).await;
        Ok(())
    }

    // Bombers' own keys, once.
    async fn own_keys(&mut self, place: &str) -> anyhow::Result<()> {
        let shows = |desk: &Desk| desk.panes().iter().map(|(_, screen, _)| *screen).collect::<Vec<_>>();
        let keys = [("alt-n", Screen::Notebook), ("alt-c", Screen::Calendar), ("alt-enter", Screen::Terminal)];
        for (nth, (key, screen)) in keys.into_iter().enumerate() {
            self.press(key).await?;
            self.until(&format!("{place}, {key} opens {}", screen.name()), 1500, |desk| {
                shows(desk).len() == nth + 1 && shows(desk).contains(&Some(screen))
            })
            .await?;
        }
        self.wait(400).await;
        self.press("alt-m").await?;
        self.until(&format!("{place}, with the terminal in use, alt-m brings the bar"), 1500, Desk::dock_is_out).await?;
        self.press("alt-m").await?;
        self.until("and puts it away", 1500, Desk::dock_is_away).await?;
        for left in [2, 1, 0] {
            self.press("alt-w").await?;
            self.until(&format!("{place}, alt-w closes one, {left} left"), 1500, |desk| desk.panes().len() == left).await?;
            self.wait(400).await;
        }
        self.press("alt-m").await?;
        self.until(&format!("{place}, alt-m brings the bar"), 1500, Desk::dock_is_out).await?;
        self.press("escape").await?;
        self.until("escape puts it away", 1500, Desk::dock_is_away).await?;
        self.press("alt-a").await?;
        self.until(&format!("{place}, alt-a arranges Home"), 1500, Desk::is_arranging).await?;
        self.press("alt-a").await?;
        self.until("and is done with it", 1500, |desk| !desk.is_arranging()).await
    }

    async fn click_key(&mut self, spot: KeySpot) -> anyhow::Result<()> {
        let at = self.ask(|desk, _| desk.key_spot(spot))?.ok_or_else(|| anyhow::anyhow!("{spot:?} isn't shown"))?;
        self.click(at).await;
        Ok(())
    }

    fn line_of(&mut self, name: &str) -> anyhow::Result<usize> {
        let found = self.ask(|desk, _| desk.key_lines())?.iter().position(|(shown, _)| shown == name);
        found.ok_or_else(|| anyhow::anyhow!("{name} isn't on the list"))
    }

    // The keys come in as Windows sends them here too.
    async fn key_list(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        let has = |desk: &Desk, name: &str, key: &str| desk.key_lines().iter().any(|(shown, is)| shown == name && is == key);
        self.press("alt-k").await?;
        self.until("alt-k brings the list of keys", 1500, Desk::keys_are_out).await?;
        let (lines, keys) = self.ask(|desk, _| (desk.key_lines(), desk.brain().state.chosen.keys.len()))?;
        self.tell(&format!("every key is on it: {lines:?}"), lines.len() == keys && lines.iter().all(|(name, key)| !name.is_empty() && !key.is_empty()));
        self.picture("q1-keys")?;
        for key in ["n", "o", "t", "e"] {
            self.press(key).await?;
        }
        self.until("typing searches it", 1000, |desk| desk.key_lines().first().is_some_and(|(name, key)| name == "Open Notebook" && key == "alt-n")).await?;
        self.picture("q2-search")?;
        self.press("enter").await?;
        self.until("return does it, and the list goes", 1500, |desk| desk.keys_are_away() && desk.panes().len() == 1).await?;
        self.press("alt-k").await?;
        self.until("it comes over a pane too, with nothing typed", 1500, |desk| desk.keys_are_out() && desk.key_lines().len() == keys).await?;
        self.press("alt-k").await?;
        self.until("its own key puts it away", 1500, Desk::keys_are_away).await?;
        self.press("alt-k").await?;
        self.wait(500).await;
        self.press("alt-w").await?;
        self.until("another key does what it does, and puts it away", 1500, |desk| desk.keys_are_away() && desk.panes().is_empty()).await?;

        self.press("alt-k").await?;
        self.wait(500).await;
        let book = self.line_of("Open Notebook")?;
        self.click_key(KeySpot::Key(book)).await?;
        self.now("a press on a key waits for the new one", |desk| desk.key_change() == Some(String::new()))?;
        self.picture("q3-waits")?;
        self.press("escape").await?;
        self.now("escape only stops that", |desk| desk.key_change().is_none() && desk.keys_are_out())?;
        self.click_key(KeySpot::Key(book)).await?;
        for (key, why) in [("n", "typing"), ("ctrl-c", "typing"), ("alt-tab", "Windows")] {
            self.press(key).await?;
            self.now(&format!("{key} is refused, and says why"), |desk| desk.key_change().is_some_and(|says| says.contains(why)))?;
        }
        self.picture("q4-refused")?;
        self.press("alt-j").await?;
        self.until("a free one is given at once", 1500, |desk| has(desk, "Open Notebook", "alt-j") && desk.key_change().is_none()).await?;
        self.picture("q5-given")?;
        self.press("escape").await?;
        self.press("alt-j").await?;
        self.until("and it works at once", 1500, |desk| desk.panes().len() == 1).await?;
        self.press("alt-n").await?;
        self.wait(400).await;
        self.now("the old one does nothing any more", |desk| desk.panes().len() == 1)?;

        self.press("alt-k").await?;
        self.wait(500).await;
        let book = self.line_of("Open Notebook")?;
        self.click_key(KeySpot::Key(book)).await?;
        self.press("alt-c").await?;
        self.now("while it waits, a key does nothing but be asked for", |desk| {
            desk.panes().len() == 1 && desk.key_change().as_deref() == Some("open calendar") && has(desk, "Open Calendar", "alt-c")
        })?;
        self.picture("q6-taken")?;
        self.click_key(KeySpot::Leave).await?;
        self.now("left alone nothing changes", |desk| {
            has(desk, "Open Notebook", "alt-j") && has(desk, "Open Calendar", "alt-c") && desk.key_change().is_none()
        })?;
        self.click_key(KeySpot::Key(book)).await?;
        self.press("alt-c").await?;
        self.click_key(KeySpot::Take).await?;
        self.until("taken, the other one has none", 1500, |desk| has(desk, "Open Notebook", "alt-c") && has(desk, "Open Calendar", "")).await?;
        self.picture("q7-lost")?;
        let calendar = self.line_of("Open Calendar")?;
        self.click_key(KeySpot::Back(calendar)).await?;
        self.now("putting it back asks too", |desk| desk.key_change().as_deref() == Some("open notebook"))?;
        self.press("enter").await?;
        self.until("and return takes it back", 1500, |desk| has(desk, "Open Calendar", "alt-c") && has(desk, "Open Notebook", "alt-n")).await?;
        let (book, home) = (self.line_of("Open Notebook")?, self.line_of("Home")?);
        for (line, key) in [(book, "alt-j"), (home, "ctrl-alt-shift-up")] {
            self.click_key(KeySpot::Key(line)).await?;
            self.press(key).await?;
            self.wait(300).await;
        }
        self.now("two are changed", |desk| has(desk, "Open Notebook", "alt-j") && has(desk, "Home", "ctrl-alt-shift-up"))?;
        self.picture("q8-two")?;
        self.click_key(KeySpot::AllBack).await?;
        self.until("one press puts all of them back", 1500, |desk| desk.key_lines() == lines).await?;
        self.press("escape").await?;
        self.until("escape closes it", 1500, Desk::keys_are_away).await?;

        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home in 3D is there", 8000, Desk::town_is_there).await?;
        self.press("alt-k").await?;
        self.until("it comes over the 3D Home", 1500, Desk::keys_are_out).await?;
        self.both("q9-over-3d").await?;
        self.press("f10").await?;
        self.until("the games' key brings the games in its place", 2000, |desk| desk.menu_is_out() && desk.keys_are_away()).await?;
        self.press("alt-k").await?;
        self.until("over which it comes too", 1500, Desk::keys_are_out).await?;
        self.press("escape").await?;
        self.until("and goes", 1500, |desk| desk.keys_are_away() && desk.menu_is_out()).await?;
        self.press("enter").await?;
        self.until("the game is there", 8000, Desk::is_in_game).await?;
        let trouble = self.ask(|desk, cx| {
            desk.do_line("keys", cx);
            desk.keys_are_away()
        })?;
        self.tell("in a game it doesn't come", trouble);
        play::leave_keyboard();
        Ok(())
    }

    // Over the middle of the window.
    fn wheel(&mut self, notches: f32) -> anyhow::Result<()> {
        self.cx.update(|window, cx| {
            let delta = ScrollDelta::Lines(gpui::point(0.0, notches * 3.0));
            let wheel = ScrollEvent { position: gpui::point(px(600.0), px(400.0)), delta, ..Default::default() };
            window.dispatch_event(gpui::PlatformInput::Scroll(wheel), cx);
        })?;
        Ok(())
    }

    async fn app_spot(&mut self, what: &str) -> anyhow::Result<(f32, f32)> {
        self.wait(60).await;
        let at = self.ask(|desk, _| desk.app_spot(what))?;
        at.ok_or_else(|| anyhow::anyhow!("{what} isn't in the menu"))
    }

    async fn carry(&mut self, from: (f32, f32), to: (f32, f32)) {
        play::order(Order::Mouse(Mouse::Press, from.0, from.1));
        for step in 1..=12 {
            let along = step as f32 / 12.0;
            self.wait(16).await;
            play::order(Order::Mouse(Mouse::Drag, from.0 + (to.0 - from.0) * along, from.1 + (to.1 - from.1) * along));
        }
        self.wait(450).await;
    }

    // Whatever happens in it, no PIN is left behind.
    async fn lock(&mut self) -> anyhow::Result<()> {
        let done = self.locks().await;
        if self.ask(|desk, _| desk.lock().is_made)? {
            self.wait(2500).await;
            self.ask(|desk, _| desk.end_locks(PIN))?;
            self.until("the PIN is gone in the end", 6000, |desk| !desk.lock().is_made).await?;
        }
        done
    }

    async fn press_lock(&mut self, spot: LockSpot) -> anyhow::Result<()> {
        let at = self.ask(|desk, _| desk.lock_spot(&spot))?;
        let at = at.ok_or_else(|| anyhow::anyhow!("{spot:?} can't be seen"))?;
        self.click(at).await;
        Ok(())
    }

    async fn locks(&mut self) -> anyhow::Result<()> {
        const NOTHING: Option<(bool, bool, bool)> = Some((false, false, false));
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        self.press("alt-l").await?;
        self.until("without a PIN alt-l leads to where one is made", 3000, |desk| desk.locks_out() == Some((true, false, false)) && !desk.lock_lists()).await?;
        self.picture("k1-new-pin")?;
        self.ask(|desk, cx| desk.type_pin("12", cx))?;
        self.now("a short one is refused", |desk| desk.lock_trouble().is_some())?;
        self.ask(|desk, cx| desk.type_pin(PIN, cx))?;
        self.wait(200).await;
        self.ask(|desk, cx| desk.type_pin("something else", cx))?;
        self.now("and two that aren't the same", |desk| desk.lock_trouble().is_some() && !desk.lock().is_made)?;
        for _ in 0..2 {
            self.ask(|desk, cx| desk.type_pin(PIN, cx))?;
            self.wait(200).await;
        }
        self.until("typed twice there is a PIN, and all that can be locked", 5000, |desk| desk.lock().is_made && desk.lock_lists() && desk.locks_out().is_some()).await?;
        self.wait(300).await;
        self.press_lock(LockSpot::Switch("weather".into())).await?;
        self.press_lock(LockSpot::Switch("games".into())).await?;
        self.until("a press locks one of them", 3000, |desk| !desk.lock().shows("weather") && !desk.lock().shows("games") && desk.lock().shows("music")).await?;
        self.wait(400).await;
        self.picture("k2-list")?;
        self.press("escape").await?;
        self.until("escape puts it away", 1500, |desk| desk.locks_out() == NOTHING).await?;
        self.picture("k3-home")?;

        self.ask(|desk, cx| desk.open(Screen::Weather, None, cx))?;
        self.wait(700).await;
        self.now("nothing of the weather is left to see", |desk| desk.forecast().is_none())?;
        self.picture("k4-pane")?;
        self.ask(|desk, cx| desk.type_pin("not this one", cx))?;
        self.until("a wrong PIN says so, and opens nothing", 3000, |desk| desk.lock_trouble() == Some("That isn’t your PIN") && !desk.lock().shows("weather")).await?;
        self.wait(120).await;
        self.picture("k5-wrong")?;
        self.wait(2500).await;
        self.ask(|desk, cx| desk.type_pin(PIN, cx))?;
        self.until("the right one opens it", 5000, |desk| desk.lock().shows("weather") && !desk.lock().shows("games")).await?;

        self.press("f10").await?;
        self.until("the games ask first", 3000, |desk| desk.locks_out() == Some((false, false, true)) && !desk.is_at_the_games()).await?;
        self.picture("k6-games")?;
        self.press("escape").await?;
        self.until("escape leaves them closed", 1500, |desk| desk.locks_out() == NOTHING && !desk.lock().shows("games")).await?;
        self.press("f10").await?;
        self.wait(500).await;
        self.ask(|desk, cx| desk.type_pin(PIN, cx))?;
        self.until("with the PIN they come by themselves", 9000, |desk| desk.lock().shows("games") && desk.is_at_the_games()).await?;
        self.press("f10").await?;
        self.wait(900).await;
        self.press("alt-l").await?;
        self.until("alt-l closes what is locked again", 3000, |desk| !desk.lock().shows("weather") && !desk.lock().shows("games")).await?;

        self.ask(|desk, cx| desk.press_for_check("locks", cx))?;
        self.wait(500).await;
        self.ask(|desk, cx| desk.type_pin(PIN, cx))?;
        self.until("the panel asks for it before it shows the list", 5000, |desk| desk.lock_lists() && desk.locks_out().is_some()).await?;
        self.wait(300).await;
        self.press_lock(LockSpot::Switch("everything".into())).await?;
        self.until("all of Bombers can be locked", 3000, |desk| !desk.lock().shows_anything() && desk.locks_out() == Some((false, true, false))).await?;
        self.picture("k7-all")?;
        self.press("alt-space").await?;
        self.press("alt-n").await?;
        self.wait(300).await;
        self.now("no key gets past it", |desk| !desk.lock().shows_anything() && desk.apps_are_away() && desk.panes().len() == 1)?;
        self.ask(|desk, cx| desk.type_pin(PIN, cx))?;
        self.until("and the PIN opens it", 5000, |desk| desk.lock().shows_anything() && desk.locks_out() == NOTHING).await?;
        self.ask(|desk, cx| desk.press_for_check("locks", cx))?;
        self.wait(500).await;
        self.ask(|desk, cx| desk.type_pin(PIN, cx))?;
        self.until("the panel comes once more", 5000, |desk| desk.lock_lists() && desk.locks_out().is_some()).await?;
        self.wait(300).await;
        self.press_lock(LockSpot::Off).await?;
        self.until("without a lock everything is there again", 5000, |desk| !desk.lock().is_made && desk.lock().shows("weather") && desk.lock().shows("games")).await?;
        Ok(())
    }

    async fn added(&mut self) -> anyhow::Result<()> {
        const PAPER: &str = "ours-paper";
        if !crate::added::program().exists() {
            eprintln!("[check] NOT CHECKED: Link isn't on this PC");
            return Ok(());
        }
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        self.press("alt-space").await?;
        self.until("what Link added is in the apps menu", 12000, |desk| desk.app_lines().0.iter().any(|line| line == "start ours-paper")).await?;
        self.now("before all the games", |desk| {
            let lines = desk.app_lines().0;
            let at = |what: &str| lines.iter().position(|line| line == what);
            at("start ours-paper") < at("game")
        })?;
        self.wait(400).await;
        self.picture("l1-menu")?;
        let spot = self.app_spot("start ours-paper").await?;
        self.click(spot).await;
        self.until("a press opens it in a pane", 1500, |desk| desk.apps_are_away() && desk.panes().len() == 1 && !desk.added_is_closed(PAPER)).await?;
        self.picture("l2-comes")?;
        self.until("its page is there, with nothing over it", 15000, |desk| desk.added_is_open(PAPER)).await?;
        self.wait(500).await;
        self.now("its window is as big as the pane below its bar", |desk| desk.added_lies_right(PAPER))?;
        self.now("the mouse is its own", |_| crate::added::have_mouse())?;
        self.picture("l3-open")?;

        self.press("alt-space").await?;
        self.until("a key pressed in its page brings the menu over it", 2000, |desk| desk.apps_are_out() && !crate::added::have_mouse()).await?;
        self.wait(400).await;
        self.picture("l4-under-the-menu")?;
        #[cfg(feature = "pictures")]
        {
            let clear = self.clear_dots()?;
            self.tell(&format!("which lets nothing of it through: {:.1}% of the window shows the page", clear * 100.0), (0.05..0.6).contains(&clear));
        }
        self.press("escape").await?;
        self.until("escape leaves it to the page again", 1500, |desk| desk.apps_are_away() && crate::added::have_mouse()).await?;
        self.ask(|desk, cx| desk.open(Screen::Weather, None, cx))?;
        self.wait(700).await;
        self.now("another pane comes beside it, and its window makes room", |desk| desk.panes().len() == 2 && desk.added_lies_right(PAPER))?;
        self.picture("l5-beside")?;
        self.ask(|desk, cx| desk.start_added(PAPER, cx))?;
        self.wait(300).await;
        self.now("it isn't opened twice", |desk| desk.panes().len() == 2)?;

        self.press("f10").await?;
        self.until("the games come over it, once it is covered", 9000, |desk| !desk.sees_added() && (desk.table_is_there() || desk.menu_is_out())).await?;
        self.now("and it rests", |desk| desk.added_seat(PAPER).is_some_and(|(_, shown)| !shown))?;
        self.press("f10").await?;
        self.until("back, it is still there", 4000, |desk| desk.added_is_open(PAPER)).await?;
        self.ask(|desk, cx| desk.press_for_check("home", cx))?;
        self.until("Home comes over it", 2000, |desk| desk.added_seat(PAPER).is_some_and(|(_, shown)| !shown)).await?;
        self.picture("l6-home")?;

        self.ask(|desk, cx| desk.start_added(PAPER, cx))?;
        self.until("it comes back", 2000, |desk| desk.added_is_open(PAPER)).await?;
        std::fs::remove_file(crate::added::own_folder()?.join("apps/ours-empty/page/index.html"))?;
        self.ask(|desk, cx| desk.start_added("ours-empty", cx))?;
        self.until("one that can't be opened says why", 12000, |desk| desk.added_trouble("ours-empty").is_some()).await?;
        self.wait(500).await;
        self.picture("l7-trouble")?;
        self.ask(|desk, cx| desk.close_added(PAPER, cx))?;
        self.until("closed, it is all gone", 2000, |desk| desk.added_is_closed(PAPER) && desk.added_seat(PAPER).is_none()).await?;
        Ok(())
    }

    async fn apps(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        let is_on = |desk: &Desk, what: &str| {
            let (all, nth) = desk.app_lines();
            all.get(nth).is_some_and(|line| line == what)
        };
        let has = |desk: &Desk, what: &str| desk.app_lines().0.iter().any(|line| line == what);
        self.press("alt-space").await?;
        self.picture("a1-coming")?;
        self.until("alt-space brings the apps", 1500, |desk| desk.apps_are_out() && desk.app_pictures_are_read()).await?;
        let (all, nth) = self.ask(|desk, _| desk.app_lines())?;
        let sorted = |start: &str| all.iter().any(|line| line.starts_with(start));
        self.tell(&format!("what opens is in it, and nothing else: {all:?}"), nth == 0 && sorted("open ") && sorted("play ") && !sorted("theme"));
        self.picture("a2-apps")?;
        self.press("right").await?;
        self.press("down").await?;
        self.now("the arrows move along it", |desk| desk.app_lines().1 == 8)?;
        self.press("up").await?;
        self.press("left").await?;
        self.now("and back", |desk| desk.app_lines().1 == 0)?;

        for key in ["w", "e", "t", "h"] {
            self.press(key).await?;
        }
        self.until("typing finds the weather, also with a letter missing", 1000, |desk| is_on(desk, "open weather")).await?;
        self.picture("a3-search")?;
        self.press("enter").await?;
        self.until("return opens it, and the menu goes", 1500, |desk| {
            desk.apps_are_away() && desk.panes().iter().map(|(_, screen, _)| *screen).eq([Some(Screen::Weather)])
        })
        .await?;
        self.press("alt-space").await?;
        self.until("it comes over a pane too, with nothing typed", 1500, |desk| desk.apps_are_out() && desk.app_lines().0.len() == all.len()).await?;
        let weather = self.app_spot("open weather").await?;
        self.click(weather).await;
        self.until("what is open already isn't opened twice", 1500, |desk| desk.apps_are_away() && desk.panes().len() == 1).await?;

        self.press("alt-space").await?;
        self.wait(500).await;
        for key in ["v", "i", "e", "w"] {
            self.press(key).await?;
        }
        self.until("it finds what Bombers can do too", 1000, |desk| has(desk, "view")).await?;
        let view = self.app_spot("view").await?;
        self.click(view).await;
        self.now("a setting shows its choices, on the one that is on", |desk| desk.app_lines() == (vec!["view flat".into(), "view 3d".into()], 0))?;
        self.picture("a4-choices")?;
        self.press("backspace").await?;
        self.now("backspace goes back out of it", |desk| desk.app_lines().0.len() == all.len())?;
        for key in ["q", "q", "x"] {
            self.press(key).await?;
        }
        self.now("nothing goes by that", |desk| desk.app_lines().0.is_empty())?;
        self.picture("a5-nothing")?;
        self.press("escape").await?;
        self.now("escape takes back what was typed", |desk| desk.apps_are_out() && desk.app_lines().0.len() == all.len())?;
        self.press("escape").await?;
        self.until("and then puts it away", 1500, Desk::apps_are_away).await?;
        self.press("alt-w").await?;
        self.until("it is back on Home", 1500, |desk| desk.is_at_home() && desk.panes().is_empty()).await?;

        self.kept_in_the_bar().await?;
        self.press("f10").await?;
        self.until("the games are there", 2000, Desk::menu_is_out).await?;
        self.press("alt-space").await?;
        self.until("the apps come over them", 1500, Desk::apps_are_out).await?;
        self.press("alt-space").await?;
        self.until("their own key puts them away", 1500, |desk| desk.apps_are_away() && desk.menu_is_out()).await?;
        self.press("f10").await?;
        self.until("Home is there again", 2000, Desk::is_at_home).await
    }

    async fn kept_in_the_bar(&mut self) -> anyhow::Result<()> {
        let order = |desk: &Desk| {
            let (lines, kept) = desk.dock_lines();
            lines[..kept].to_vec()
        };
        let brain = |desk: &Desk| desk.brain().state.chosen.bar.iter().map(ToString::to_string).collect::<Vec<_>>();
        let before = self.ask(|desk, _| order(desk))?;
        self.tell(&format!("the bar has what it came with: {before:?}"), before.first().is_some_and(|line| line == "apps") && before.len() >= 4);
        self.press("alt-m").await?;
        self.until("the bar is out", 900, Desk::dock_is_out).await?;
        let [apps, last] = self.ask(|desk, _| [desk.dock_spot(0), desk.dock_spot(before.len() - 1)])?;
        self.carry(last, (apps.0 - 14.0, apps.1 - 6.0)).await;
        self.picture("a6-carried")?;
        play::order(Order::Mouse(Mouse::Release, apps.0 - 14.0, apps.1 - 6.0));
        let mut wanted = before.clone();
        wanted.rotate_right(1);
        self.until("the last one is dragged to the front, and does nothing else", 1500, |desk| order(desk) == wanted && brain(desk).first() == wanted.first() && desk.is_at_home()).await?;
        self.wait(300).await;
        self.picture("a7-moved")?;

        self.press("alt-space").await?;
        self.until("the menu is there", 1500, Desk::apps_are_out).await?;
        let calendar = self.app_spot("open calendar").await?;
        self.carry(calendar, (apps.0 + 30.0, apps.1)).await;
        self.now("lifted out of the menu, that goes and the bar comes", |desk| desk.apps_are_away() && desk.dock_is_out())?;
        self.picture("a8-from-the-menu")?;
        play::order(Order::Mouse(Mouse::Release, apps.0 + 30.0, apps.1));
        self.until("and it stays in the bar", 1500, |desk| order(desk).contains(&"open calendar".to_owned()) && order(desk).len() == before.len() + 1).await?;
        self.ask(|desk, cx| desk.ask_about(Do::new("open").with("calendar"), None, cx))?;
        self.until("a right click asks", 900, |desk| desk.dock_asks()).await?;
        self.wait(250).await;
        self.picture("a9-asks")?;
        self.press("escape").await?;
        self.until("escape stops that", 900, |desk| !desk.dock_asks()).await?;
        self.point((400.0, 300.0)).await;
        self.until("and the bar goes", 1500, Desk::dock_is_away).await
    }

    async fn games(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        let chosen = |desk: &Desk| {
            let (games, nth) = desk.menu_games();
            games.get(nth).cloned().unwrap_or_default()
        };
        self.press("f10").await?;
        self.picture("v1-coming")?;
        self.until("f10 brings the games", 2000, |desk| desk.menu_is_out() && desk.faces_are_drawn()).await?;
        let (games, _) = self.ask(|desk, _| desk.menu_games())?;
        self.tell(&format!("{} of them", games.len()), games.len() == 23 && games.iter().any(|game| game == GAME));
        self.wait(1500).await;
        self.now("and none of them starts by itself", |desk| !desk.has_game() && desk.menu_is_out())?;
        self.picture("v2-games")?;
        self.ask(|desk, _| desk.frames())?;
        self.wait(3000).await;
        self.paced("the games menu")?;

        self.press("right").await?;
        self.picture("v3-turning")?;
        self.until("the arrow goes to the next", 1000, |desk| desk.menu_is_out() && chosen(desk) == games[1]).await?;
        self.wait(500).await;
        self.picture("v4-next")?;
        self.press("end").await?;
        self.until("end goes to the last", 1000, |desk| chosen(desk) == games[games.len() - 1]).await?;
        self.press("right").await?;
        self.wait(500).await;
        self.picture("v5-last")?;
        self.now("after which there is none", |desk| chosen(desk) == games[games.len() - 1])?;
        self.press("home").await?;
        self.until("home goes to the first", 1000, |desk| desk.menu_is_out() && chosen(desk) == games[0]).await?;
        self.wheel(-1.0)?;
        self.until("the wheel moves it too", 1000, |desk| desk.menu_is_out() && chosen(desk) == games[1]).await?;
        let at = self.ask(|desk, _| desk.menu_spot(Some(0)))?.unwrap_or_default();
        self.click(at).await;
        self.now("a press on another chooses it, and starts nothing", |desk| chosen(desk) == games[0] && desk.is_home() && !desk.has_game())?;
        self.press("n").await?;
        self.until("a letter goes to a game that begins with it", 1000, |desk| chosen(desk) == "neon-swarm").await?;

        for theme in ["white", "glass", "matte-black", "gruvbox"] {
            self.ask(|desk, cx| desk.choose_theme(None, Some(theme), cx))?;
            self.dressed(&format!("v6-{theme}")).await?;
        }
        self.ask(|desk, cx| desk.choose_theme(None, Some("happy-mask"), cx))?;
        self.press("alt-t").await?;
        self.until("the themes come over it", 1500, Desk::picker_is_out).await?;
        self.press("escape").await?;
        self.until("and go", 1500, |desk| desk.picker_is_away() && desk.menu_is_out()).await?;

        let first = self.ask(|desk, _| chosen(desk))?;
        self.press("enter").await?;
        self.until("return plays the chosen one", 9000, |desk| desk.is_in_game() && desk.game_now() == Some(first.as_str())).await?;
        self.wait(800).await;
        self.press("f10").await?;
        self.until("f10 in the game brings the games back", 2000, |desk| desk.menu_is_out() && desk.is_home()).await?;
        self.now("on the one that goes on behind them", |desk| chosen(desk) == first && desk.game_now() == Some(first.as_str()))?;
        self.wait(300).await;
        self.picture("v7-goes-on")?;
        self.press("f10").await?;
        self.until("and f10 again goes back into it", 2000, Desk::is_in_game).await?;
        self.wait(500).await;
        self.press("f10").await?;
        self.until("out of it again", 2000, |desk| desk.menu_is_out() && desk.is_home()).await?;
        self.press("home").await?;
        self.until("another is chosen", 1000, |desk| desk.menu_is_out() && chosen(desk) == games[0]).await?;
        let start = self.ask(|desk, _| desk.menu_spot(None))?.unwrap_or_default();
        self.click(start).await;
        self.until("its key plays it, and the first one ends", 9000, |desk| desk.is_in_game() && desk.game_now() == Some(games[0].as_str())).await?;
        self.wait(500).await;
        self.press("f10").await?;
        self.until("back once more", 2000, |desk| desk.menu_is_out() && desk.is_home()).await?;
        self.press("escape").await?;
        self.until("escape leaves the games", 2000, |desk| desk.menu_is_away() && desk.is_at_home()).await?;
        self.now("and the game is kept", Desk::has_game)?;
        self.wait(1500).await;
        self.ask(|desk, _| desk.paces.clear())?;
        self.wait(4000).await;
        self.now("but draws nothing meanwhile, and is silent", |desk| desk.paces.is_empty() && !desk.game_sound().1)?;
        self.picture("v8-home")?;

        self.press("alt-n").await?;
        self.until("a pane opens", 1500, |desk| desk.panes().len() == 1 && !desk.is_at_home()).await?;
        self.press("f10").await?;
        self.until("the games come over the panes", 2000, Desk::menu_is_out).await?;
        self.now("without the bar at the bottom", Desk::dock_is_away)?;
        self.press("escape").await?;
        self.until("which are there after", 2000, |desk| desk.menu_is_away() && desk.panes().len() == 1 && !desk.is_at_home()).await?;
        self.press("f10").await?;
        self.until("and again", 2000, Desk::menu_is_out).await?;
        self.press("alt-c").await?;
        self.until("a key for something else leaves them for it", 2000, |desk| desk.menu_is_away() && desk.panes().len() == 2).await?;
        self.press("alt-w").await?;
        self.press("alt-w").await?;
        self.until("back on Home", 1500, |desk| desk.panes().is_empty() && desk.is_at_home()).await?;

        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home in 3D is there", 8000, Desk::town_is_there).await?;
        self.press("f10").await?;
        self.until("the games come over the 3D Home", 2000, |desk| desk.menu_is_out() && desk.town_is_gone_for_now()).await?;
        self.wait(300).await;
        self.both("v9-over-3d").await?;
        self.press("escape").await?;
        self.until("which is there after", 3000, |desk| desk.menu_is_away() && desk.town_is_there()).await?;
        self.ask(|desk, cx| desk.play(&games[0], cx))?;
        self.until("a game asked for by name", 9000, Desk::is_in_game).await?;
        self.ask(|desk, cx| desk.press_mark(cx))?;
        self.until("the bomb mark ends it, and is on Home at once", 3000, |desk| desk.menu_is_away() && desk.town_is_there() && !desk.has_game()).await?;
        play::leave_keyboard();
        Ok(())
    }

    // Where the menu and the picture of it are the same, from 0 to 1. The bar lies over the top of the one.
    fn menu_is_as_pictured(&mut self) -> anyhow::Result<f32> {
        #[cfg(feature = "pictures")]
        {
            let desk = self.desk.clone();
            return self.cx.update(|window, cx| -> anyhow::Result<f32> {
                let scale = window.scale_factor();
                let (seen, drawn) = (window.render_to_image()?, desk.read(cx).menu_picture(scale));
                let (rim, below) = ((RIM * scale).round() as u32, (90.0 * scale) as u32);
                // The corners are round.
                let side = (30.0 * scale) as u32;
                let (mut same, mut all) = (0u32, 0u32);
                for y in below..drawn.height() - side {
                    for x in side..drawn.width() - side {
                        let (a, b) = (seen.get_pixel(x + rim, y + rim).0, drawn.get_pixel(x, y).0);
                        same += u32::from((0..3).all(|part| a[part].abs_diff(b[part]) <= 3));
                        all += 1;
                    }
                }
                Ok(same as f32 / all as f32)
            })?;
        }
        #[cfg(not(feature = "pictures"))]
        Ok(1.0)
    }

    // The window, and beside it the desk under it.
    async fn with_desk(&mut self, name: &str) -> anyhow::Result<()> {
        self.picture(name)?;
        play::order(Order::PictureTable(shots().join(format!("{name}-desk.png"))));
        self.wait(500).await;
        Ok(())
    }

    // A cartridge of our own on the desk, played and left. Its screen is white until A was pressed.
    async fn game_boy(&mut self) -> anyhow::Result<()> {
        if self.ask(|desk, _| !desk.console_is_running())? {
            eprintln!("[check] NOT CHECKED: there is no console program on this PC");
            return Ok(());
        }
        self.until("the console program listens", 3000, |desk| desk.cartridges().is_some()).await?;
        let bad = crate::saves().join("not-a-game.gb");
        std::fs::write(&bad, "words")?;
        self.ask(|desk, _| desk.put_on_desk(bad.clone()))?;
        self.wait(900).await;
        self.with_desk("g8-no-game").await?;
        let file = crate::saves().join("check.gb");
        std::fs::write(&file, cartridge_of_ours())?;
        self.ask(|desk, _| desk.put_on_desk(file.clone()))?;
        self.until("a game dropped on the desk is in the crate", 3000, |desk| desk.cartridges().is_some_and(|all| all.len() == 1)).await?;
        self.wait(600).await;
        self.press("right").await?;
        self.press("enter").await?;
        self.wait(1600).await;
        self.with_desk("g9-crate").await?;
        self.press("enter").await?;
        self.until("return plugs it in and it is played", 9000, |desk| desk.is_in_game() && desk.game_goes_on_console()).await?;
        self.wait(600).await;
        self.now("without the desk", Desk::table_is_hidden)?;
        self.ask(|desk, _| desk.ask_console_picture())?;
        self.until("its screen is white", 2000, |desk| desk.console_shows().is_some_and(|bright| bright > 0.7)).await?;
        self.press("x").await?;
        self.wait(200).await;
        self.ask(|desk, _| desk.ask_console_picture())?;
        self.until("a key reaches it", 2000, |desk| desk.console_shows().is_some_and(|bright| bright < 0.3)).await?;
        self.picture("g10-played")?;
        self.press("f10").await?;
        self.until("f10 leads back to the desk", 4000, |desk| desk.is_home() && desk.table_is_there()).await?;
        self.now("with the game kept", Desk::game_goes_on_console)?;
        self.with_desk("g11-back").await?;
        self.wait(1500).await;
        self.press("enter").await?;
        self.until("and return goes on with it", 6000, Desk::is_in_game).await?;
        self.ask(|desk, _| desk.ask_console_picture())?;
        self.until("where it was", 2000, |desk| desk.console_shows().is_some_and(|bright| bright < 0.3)).await?;
        self.ask(|desk, cx| desk.press_mark(cx))?;
        self.until("the bomb mark ends it, and is on Home", 4000, |desk| desk.is_home() && !desk.has_game() && desk.table_is_away()).await?;
        self.until("the console program is gone too", 2000, |desk| !desk.console_is_running()).await?;
        Ok(())
    }

    // Games as the user has them: first the desk, and the menu on its computer.
    async fn games_desk(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        self.now("the desk is on this PC", Desk::has_table)?;
        self.hold_weather()?;
        self.press("f10").await?;
        self.now("Home stays until the desk is there", |desk| !desk.table_is_there() && !desk.menu_is_out())?;
        self.at_desk("f10 brings the desk", 9000).await?;
        self.now("no game, no menu and no bar at the bottom", |desk| !desk.has_game() && desk.menu_is_away() && desk.dock_is_away() && desk.bar_is_out())?;
        self.now("and it was told how loud it may be", Desk::table_is_told_its_level)?;
        self.with_desk("g1-desk").await?;
        self.until("it rests once nothing moves", 12000, |desk| desk.table.rests).await?;

        self.press("enter").await?;
        self.wait(500).await;
        self.with_desk("g2-on-the-way").await?;
        self.until("return goes into the computer, where the menu is", 5000, Desk::menu_is_out).await?;
        self.until("and the desk is hidden under it", 1500, Desk::table_is_hidden).await?;
        self.ask(|desk, cx| {
            desk.hold_menu(true);
            cx.notify();
        })?;
        self.wait(200).await;
        self.picture("g3-menu")?;
        let same = self.menu_is_as_pictured()?;
        self.tell(&format!("the picture on the glass is the menu, {:.2}% of it", same * 100.0), same > 0.995);
        self.ask(|desk, _| desk.hold_menu(false))?;
        self.press("right").await?;
        self.wait(400).await;
        self.press("escape").await?;
        self.until("escape leads back to the desk", 3000, Desk::table_is_there).await?;
        self.wait(250).await;
        self.with_desk("g4-back").await?;
        self.until("which rests again", 6000, |desk| desk.table.rests).await?;

        self.press("alt-space").await?;
        self.until("the apps come over the desk", 1500, Desk::apps_are_out).await?;
        self.with_desk("g5-apps").await?;
        self.press("escape").await?;
        self.until("escape puts only them away", 1500, |desk| desk.apps_are_away() && desk.table_is_there()).await?;

        for theme in ["white", "gruvbox"] {
            self.ask(|desk, cx| desk.choose_theme(None, Some(theme), cx))?;
            self.wait(1500).await;
            self.with_desk(&format!("g6-{theme}")).await?;
        }
        self.ask(|desk, cx| desk.choose_theme(None, Some("happy-mask"), cx))?;
        self.wait(1200).await;

        // Where the computer stands, from the desk's own numbers.
        let computer = (400.0, 345.0);
        play::order(Order::Mouse(Mouse::Move, computer.0, computer.1));
        self.until("the mouse is on the computer", 2000, Desk::mouse_is_on_something).await?;
        self.click(computer).await;
        self.until("a press on it goes in too", 5000, Desk::menu_is_out).await?;
        self.press("enter").await?;
        self.until("return plays the chosen game", 9000, Desk::is_in_game).await?;
        self.wait(600).await;
        self.now("without the desk", Desk::table_is_hidden)?;
        self.press("f10").await?;
        self.until("f10 comes back to the menu", 3000, |desk| desk.menu_is_out() && desk.is_home()).await?;
        self.press("escape").await?;
        self.until("escape to the desk", 3000, Desk::table_is_there).await?;
        self.wait(2500).await;
        self.press("escape").await?;
        self.until("and once more to Home", 4000, |desk| desk.table_is_away() && desk.is_at_home() && desk.dock_is_away()).await?;
        self.now("with the game kept", Desk::has_game)?;
        self.until("the desk is hidden and stands still", 1500, Desk::table_is_hidden).await?;

        self.press("f10").await?;
        self.at_desk("the desk is there soon the next time", 1500).await?;
        self.press("enter").await?;
        self.until("into the menu", 5000, Desk::menu_is_out).await?;
        self.ask(|desk, cx| desk.do_line("home", cx))?;
        self.until("Home straight from the menu", 2000, |desk| desk.menu_is_away() && desk.table_is_away() && desk.is_at_home()).await?;
        self.press("f10").await?;
        self.at_desk("after which Games opens on the desk", 1500).await?;
        self.with_desk("g7-again").await?;
        self.press("alt-c").await?;
        self.until("a key for something else leaves it for that", 2000, |desk| desk.table_is_away() && desk.panes().len() == 1).await?;
        self.press("alt-w").await?;
        self.until("back on Home", 1500, |desk| desk.panes().is_empty() && desk.is_at_home()).await?;

        self.ways().await?;

        // It is asked for by its name, so the desk was never on the way.
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("a game by its name", 9000, Desk::is_in_game).await?;
        self.press("f10").await?;
        self.until("leads to the menu", 3000, |desk| desk.menu_is_out() && desk.is_home()).await?;
        self.press("escape").await?;
        self.until("and from there to the desk", 3000, Desk::table_is_there).await?;
        self.game_boy().await?;
        play::leave_keyboard();
        Ok(())
    }

    async fn wallpapers(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        let is_on = |desk: &Desk, name: &str| {
            let (middle, wears, _) = desk.picked_wall();
            middle == name && wears
        };
        self.press("alt-b").await?;
        self.picture("y1-coming")?;
        self.until("alt-b brings the wallpapers, with the one in use in the middle", 4000, |desk| desk.walls_are_out() && is_on(desk, "Dusk")).await?;
        self.now("the user's own is one of them, but not one that is cut out", |desk| desk.picked_wall().2 == 10)?;
        self.picture("y2-walls")?;
        self.press("right").await?;
        self.until("the arrow goes to the next, which is tried on", 3000, |desk| desk.walls_are_out() && is_on(desk, "Sea") && !desk.wears_its_own()).await?;
        self.picture("y3-next")?;
        self.press("escape").await?;
        self.until("escape puts the old one back", 3000, |desk| desk.walls_are_away() && desk.wears_its_own()).await?;
        self.picture("y4-back")?;
        self.press("alt-b").await?;
        self.until("it comes again, on the old one", 2000, |desk| desk.walls_are_out() && is_on(desk, "Dusk")).await?;
        self.press("left").await?;
        self.until("round the other way is the user's own", 3000, |desk| desk.walls_are_out() && is_on(desk, "Your picture")).await?;
        self.picture("y5-own")?;
        self.press("enter").await?;
        self.until("return keeps it", 3000, |desk| desk.walls_are_away() && desk.wears_its_own() && is_on(desk, "Your picture")).await?;
        self.picture("y6-kept")?;
        self.press("alt-b").await?;
        self.until("it is in the middle now", 2000, |desk| desk.walls_are_out() && is_on(desk, "Your picture")).await?;
        self.wheel(-1.0)?;
        self.until("the wheel moves it too", 3000, |desk| desk.walls_are_out() && is_on(desk, "Dusk")).await?;
        let next = self.ask(|desk, _| desk.wall_spot(1))?.unwrap_or_default();
        self.click(next).await;
        self.until("a press on a slice brings it to the middle", 3000, |desk| desk.walls_are_out() && is_on(desk, "Sea")).await?;
        let middle = self.ask(|desk, _| desk.wall_spot(0))?.unwrap_or_default();
        self.click(middle).await;
        self.until("a press on the middle one keeps it", 3000, |desk| desk.walls_are_away() && desk.wears_its_own() && is_on(desk, "Sea")).await?;

        self.press("alt-b").await?;
        self.until("once more", 2000, Desk::walls_are_out).await?;
        self.ask(|desk, _| desk.frames())?;
        for _ in 0..30 {
            self.press("right").await?;
            self.wait(60).await;
        }
        self.until("round and round", 3000, Desk::walls_are_out).await?;
        self.paced("going past the wallpapers")?;
        self.press("alt-t").await?;
        self.until("the themes take their place, with the old one back", 3000, |desk| desk.walls_are_away() && desk.picker_is_out() && desk.wears_its_own()).await?;
        self.press("alt-b").await?;
        self.until("and they the themes'", 3000, |desk| desk.picker_is_away() && desk.walls_are_out()).await?;
        for theme in ["glass", "white"] {
            self.ask(|desk, cx| desk.choose_theme(None, Some(theme), cx))?;
            self.dressed(&format!("y7-{theme}")).await?;
        }
        self.ask(|desk, cx| desk.choose_theme(None, Some("happy-mask"), cx))?;
        self.wait(500).await;
        #[cfg(feature = "pictures")]
        {
            let file = shots().join("a hill.png");
            image::RgbaImage::from_fn(900, 600, |x, y| if y > 300 + x / 9 { image::Rgba([70, 120, 80, 255]) } else { image::Rgba([240, 200, 150, 255]) }).save(&file)?;
            let window = self.cx.update(|window, _| crate::handle_of(window))??;
            let carried = by_hand::file(&file)?;
            let at = Desk::in_window((620.0, 300.0));
            for step in [Step::Enter, Step::Over, Step::Drop] {
                by_hand::go(step, &carried, window, at)?;
            }
            self.until("a picture dropped here is the wallpaper", 4000, |desk| desk.walls_are_away() && desk.wears_its_own()).await?;
            self.press("alt-b").await?;
            self.until("called what its file is", 4000, |desk| desk.walls_are_out() && is_on(desk, "a hill")).await?;
            self.now("and nothing new lies on Home", |desk| !desk.is_carrying())?;
            self.picture("y8-dropped")?;
        }
        self.press("escape").await?;
        self.until("escape closes them", 3000, Desk::walls_are_away).await?;
        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home in 3D is there", 8000, Desk::town_is_there).await?;
        self.press("alt-b").await?;
        self.until("there the room makes way for them", 4000, |desk| desk.walls_are_out() && desk.town_is_gone_for_now()).await?;
        self.both("y9-over-3d").await?;
        self.press("escape").await?;
        self.until("and comes back", 4000, |desk| desk.walls_are_away() && desk.town_is_there()).await?;
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("the game is there", 8000, Desk::is_in_game).await?;
        let stays_away = self.ask(|desk, cx| {
            desk.do_line("wallpaper", cx);
            desk.walls_are_away()
        })?;
        self.tell("in a game it doesn't come", stays_away);
        play::leave_keyboard();
        Ok(())
    }

    async fn picker(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        let first = self.ask(|desk, _| desk.settings.theme.clone())?;
        let wears = |desk: &Desk, theme: &str| desk.picked_theme() == (theme.to_owned(), theme.to_owned()) && desk.is_dressed();
        for key in ["alt-n", "alt-c"] {
            self.press(key).await?;
            self.wait(500).await;
        }
        self.press("alt-t").await?;
        self.until("alt-t brings the themes, with the one in use in the middle", 1500, |desk| desk.picker_is_out() && wears(desk, &first)).await?;
        self.picture("k1-themes")?;
        self.press("right").await?;
        self.until("the arrow goes to the next, and everything tries it on", 1500, |desk| {
            let (middle, wears) = desk.picked_theme();
            middle != first && middle == wears && desk.settings.theme == first && desk.is_dressed()
        })
        .await?;
        self.picture("k2-next")?;
        self.press("left").await?;
        self.until("and back", 1500, |desk| wears(desk, &first)).await?;
        for (notches, home) in [(-1.0, false), (1.0, true)] {
            self.wheel(notches)?;
            self.until("the wheel moves it too", 1500, |desk| desk.picker_is_out() && (desk.picked_theme().0 == first) == home).await?;
        }
        for key in ["t", "o", "k", "y"] {
            self.press(key).await?;
        }
        self.until("typing goes to a name", 1500, |desk| desk.picker_is_out() && wears(desk, "tokyo-night")).await?;
        self.picture("k3-typed")?;
        self.press("escape").await?;
        self.until("escape puts the old one back", 1500, |desk| desk.picker_is_away() && desk.picked_theme().1 == first && desk.is_dressed()).await?;
        self.picture("k4-back")?;

        self.press("alt-t").await?;
        self.until("it comes again", 1500, Desk::picker_is_out).await?;
        let next = self.ask(|desk, _| desk.card_spot(2))?.unwrap_or_default();
        self.click(next).await;
        self.until("a press on a slice brings it to the middle", 1500, |desk| desk.picker_is_out() && desk.picked_theme().0 != first).await?;
        self.wait(1200).await;
        for key in ["n", "o", "r", "d"] {
            self.press(key).await?;
        }
        self.until("typing works after that too", 1500, |desk| desk.picker_is_out() && wears(desk, "nord")).await?;
        self.press("enter").await?;
        self.until("return keeps it", 2000, |desk| desk.picker_is_away() && desk.settings.theme == "nord" && desk.is_kept() && desk.is_dressed()).await?;
        self.picture("k5-kept")?;
        self.press("alt-t").await?;
        self.until("it is in the middle now", 1500, |desk| desk.picker_is_out() && wears(desk, "nord")).await?;
        for key in ["g", "l", "a", "s", "s"] {
            self.press(key).await?;
        }
        self.until("glass is tried on as glass", 1500, |desk| desk.picker_is_out() && wears(desk, "glass")).await?;
        self.picture("k6-glass")?;
        let middle = self.ask(|desk, _| desk.card_spot(0))?.unwrap_or_default();
        self.click(middle).await;
        self.until("a press on the middle one keeps it", 2000, |desk| desk.picker_is_away() && desk.settings.theme == "glass" && desk.is_kept()).await?;
        let made = self.ask(|desk, _| desk.settings.made)?;
        self.tell("with what it is made of", made == Made::Glass);
        self.ask(|desk, cx| desk.choose_theme(None, Some(&first), cx))?;
        self.until("as it was", 2000, |desk| desk.settings.theme == first && desk.is_dressed()).await?;

        self.press("alt-t").await?;
        self.until("once more", 1500, Desk::picker_is_out).await?;
        self.paced("the themes coming")?;
        for _ in 0..30 {
            self.press("right").await?;
            self.wait(60).await;
        }
        self.until("round and round", 2000, Desk::picker_is_out).await?;
        self.paced("going past the themes")?;
        self.press("alt-w").await?;
        self.until("another key does what it does, with the old one back", 1500, |desk| {
            desk.picker_is_away() && desk.panes().len() == 1 && desk.picked_theme().1 == first
        })
        .await?;

        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home in 3D is there", 8000, Desk::town_is_there).await?;
        self.press("alt-t").await?;
        self.until("it comes over the 3D Home", 1500, Desk::picker_is_out).await?;
        self.both("k7-over-3d").await?;
        self.press("escape").await?;
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("the game is there", 8000, Desk::is_in_game).await?;
        let stays_away = self.ask(|desk, cx| {
            desk.do_line("theme", cx);
            desk.picker_is_away()
        })?;
        self.tell("in a game it doesn't come", stays_away);
        play::leave_keyboard();
        Ok(())
    }

    // Only pictures of it, to look at.
    async fn art(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.picture("p0-opening")?;
        self.until("Home is there", 3000, |desk| desk.saver_is_away() && !desk.is_opening()).await?;
        self.ask(|desk, cx| desk.do_line("screensaver", cx))?;
        self.until("the screensaver is there", 2000, Desk::saver_is_out).await?;
        for (nth, (comes, goes)) in Comes::ALL.into_iter().zip(Goes::ALL).enumerate() {
            for (part, at) in [("a", 1.0), ("b", 1.9), ("c", 2.8), ("d", 9.0), ("e", 15.6), ("f", 16.5), ("g", 17.4)] {
                self.ask(|desk, _| desk.show_act(comes, goes, at))?;
                self.wait(60).await;
                self.picture(&format!("p{nth}{part}"))?;
            }
        }
        Ok(())
    }

    async fn saver(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.now("the word is there while Bombers opens", Desk::is_opening)?;
        self.picture("o1-opening")?;
        self.until("and goes when Home is there", 1500, |desk| desk.saver_is_away() && !desk.is_opening()).await?;
        self.wait(900).await;
        play::take_keyboard();
        let mixer = self.ask(|desk, _| desk.brain().state.mixer.clone())?;
        self.press("alt-k").await?;
        self.wait(500).await;
        for key in "s c r e e n s".split(' ') {
            self.press(key).await?;
        }
        self.until("typing in the list of keys finds it, and its key", 1000, |desk| {
            desk.key_lines().first().is_some_and(|(name, key)| name == "Screensaver" && key == "alt-z")
        })
        .await?;
        self.now("and when it comes by itself, each as a line of its own", |desk| {
            let lines = desk.key_lines();
            let after = lines.iter().filter(|(name, _)| name.starts_with("Screensaver by itself ")).count();
            after == 5 && !lines.iter().any(|(name, _)| name == "Screensaver by itself")
        })?;
        self.picture("o2-found")?;
        self.press("enter").await?;
        self.until("return brings it", 2000, |desk| desk.saver_is_out() && desk.keys_are_away()).await?;
        self.ask(|desk, _| desk.frames())?;
        let ways = Comes::ALL.into_iter().zip(Goes::ALL).enumerate();
        for (nth, (comes, goes)) in ways {
            // Coming together, there, and falling apart.
            for (part, at) in [("a", 1.5), ("b", 2.7), ("c", 9.0), ("d", 15.9), ("e", 16.9)] {
                self.ask(|desk, _| desk.show_act(comes, goes, at))?;
                self.wait(60).await;
                self.picture(&format!("o3-{nth}{part}"))?;
            }
            let _ = self.ask(|desk, _| desk.frames())?;
            for at in [0.0, 14.4] {
                self.ask(|desk, _| desk.show_act(comes, goes, at))?;
                self.wait(4000).await;
            }
            self.paced(&format!("{comes:?} and {goes:?}"))?;
        }
        self.ask(|desk, _| desk.show_act(Comes::Rain, Goes::Wind, 20.5))?;
        self.until("over, another way comes", 1000, |desk| {
            let (act, _) = desk.act();
            act.comes != Comes::Rain && act.goes != Goes::Wind
        })
        .await?;
        self.press("alt-n").await?;
        self.until("a key only leaves it", 2000, |desk| desk.saver_is_away() && desk.panes().is_empty()).await?;
        self.press("alt-n").await?;
        self.until("and works again after", 1000, |desk| desk.panes().len() == 1).await?;
        self.ask(|desk, cx| desk.do_line("screensaver", cx))?;
        self.until("it comes over a pane", 2000, Desk::saver_is_out).await?;
        self.click((600.0, 400.0)).await;
        self.until("a press leaves it", 2000, |desk| desk.saver_is_away() && desk.panes().len() == 1).await?;
        self.elsewhere("screensaver").await?;
        self.until("another program can ask for it", 2000, Desk::saver_is_out).await?;
        self.elsewhere("open calendar").await?;
        self.until("what is asked for then is shown", 2000, |desk| desk.saver_is_away() && desk.panes().len() == 2).await?;

        self.ask(|desk, cx| desk.sit_idle(600, cx))?;
        self.wait(300).await;
        self.now("it doesn't come by itself", Desk::saver_is_away)?;
        self.elsewhere("screensaver-after 5").await?;
        self.wait(200).await;
        self.ask(|desk, cx| desk.sit_idle(4, cx))?;
        self.wait(300).await;
        self.now("nor too soon, once it may", Desk::saver_is_away)?;
        self.ask(|desk, cx| desk.sit_idle(5, cx))?;
        self.until("but after five minutes", 2000, Desk::saver_is_out).await?;

        let folder = crate::brain::home()?.folder;
        let (first, text, drawing) = (self.ask(|desk, _| desk.act().1)?, crate::saves().join("mine.txt"), crate::saves().join("mine.svg"));
        std::fs::write(&text, "  /\\_/\\ \n ( o.o )\n  > ^ < \n")?;
        self.ask(|desk, cx| desk.drop_art(text, cx))?;
        self.until("a text dropped on it is the art", 2000, |desk| desk.act().1 == 13).await?;
        self.ask(|desk, _| desk.show_act(Comes::Print, Goes::Wind, 8.0))?;
        self.wait(60).await;
        self.picture("o4-text")?;
        std::fs::write(&drawing, picture("pad").unwrap_or_default())?;
        self.ask(|desk, cx| desk.drop_art(drawing, cx))?;
        self.until("a drawing is made into letters", 4000, |desk| desk.act().1 > 100 && desk.act().1 != first).await?;
        self.ask(|desk, _| desk.show_act(Comes::Print, Goes::Wind, 8.0))?;
        self.wait(60).await;
        self.picture("o5-drawing")?;
        self.tell("and the one before is kept", folder.join("art-before-1.txt").is_file() && folder.join("art.txt").is_file());
        std::fs::remove_file(folder.join("art.txt"))?;
        self.press("space").await?;
        self.until("any key leaves it", 2000, Desk::saver_is_away).await?;
        let after = self.ask(|desk, _| desk.brain().state.mixer.clone())?;
        self.tell("nothing got quieter", mixer == after);

        for screen in [Screen::Calendar, Screen::Notebook] {
            let pane = self.ask(|desk, _| desk.panes().into_iter().find(|(_, shown, _)| *shown == Some(screen)).map(|pane| pane.0))?;
            self.ask(|desk, cx| desk.close(pane.unwrap_or_default(), cx))?;
        }
        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home in 3D is there", 8000, Desk::town_is_there).await?;
        self.ask(|desk, cx| desk.do_line("screensaver", cx))?;
        self.until("without its art it is the first again, over the 3D Home too", 2000, |desk| desk.saver_is_out() && desk.act().1 == first).await?;
        self.until("which rests under it", 3000, |desk| desk.town.rests).await?;
        self.press("escape").await?;
        self.until("escape leaves it", 2000, |desk| desk.saver_is_away() && desk.town_is_there()).await?;
        self.press("f10").await?;
        self.until("the games are there", 2000, Desk::menu_is_out).await?;
        self.press("alt-z").await?;
        self.until("alt-z brings it over them", 2000, Desk::saver_is_out).await?;
        self.press("escape").await?;
        self.until("and they are there after", 2000, |desk| desk.saver_is_away() && desk.menu_is_out()).await?;
        self.press("enter").await?;
        self.until("the game is there", 8000, Desk::is_in_game).await?;
        self.ask(|desk, cx| {
            desk.sit_idle(600, cx);
            desk.do_line("screensaver", cx);
        })?;
        self.wait(300).await;
        self.now("it never comes over a game", Desk::saver_is_away)?;
        play::leave_keyboard();
        Ok(())
    }

    async fn windows_keys(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        self.own_keys("flat").await?;
        self.press("alt-enter").await?;
        self.wait(600).await;
        for key in "e c h o space h e a r d enter".split(' ') {
            self.press(key).await?;
        }
        self.says("the terminal gets what is typed", 8000, |says| says.matches("heard").count() == 2).await?;
        self.picture("k1-typed")?;
        self.press("alt-w").await?;
        self.until("and alt-w closes it", 1500, |desk| desk.panes().is_empty()).await?;

        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home in 3D is there", 8000, Desk::town_is_there).await?;
        self.own_keys("in 3D").await?;
        self.wait(600).await;
        self.click((150.0, 150.0)).await;
        self.own_keys("after a click beside the town").await?;
        self.wait(600).await;
        let at = self.point_at(Part::Calendar).await?;
        self.click(at).await;
        self.until("a click on the town opens the calendar", 1500, |desk| desk.panes().len() == 1).await?;
        self.press("alt-w").await?;
        self.until("and alt-w closes it", 1500, |desk| desk.panes().is_empty()).await?;

        self.press("f10").await?;
        self.until("f10 goes to the games", 2000, Desk::menu_is_out).await?;
        self.press("enter").await?;
        self.until("return plays one", 8000, Desk::is_in_game).await?;
        self.wait(600).await;
        self.press("f10").await?;
        self.until("f10 comes back to them", 4000, |desk| desk.is_home() && desk.menu_is_out()).await?;
        self.press("escape").await?;
        self.until("and escape to Home", 4000, |desk| desk.menu_is_away() && desk.town_is_there()).await?;
        self.wait(400).await;
        self.own_keys("after a game").await?;
        self.picture("k2-after")?;
        play::leave_keyboard();
        Ok(())
    }

    fn thing(&mut self, is_it: impl Fn(&What) -> bool) -> anyhow::Result<(u32, What, Spot)> {
        let found = self.ask(|desk, _| desk.things())?.into_iter().rev().find(|(_, what, _)| is_it(what));
        found.ok_or_else(|| anyhow::anyhow!("it isn't on Home"))
    }

    async fn drag_on_home(&mut self, from: (f32, f32), to: (f32, f32)) {
        let (from, to) = (Desk::in_window(from), Desk::in_window(to));
        self.drag(from, to).await;
        self.release(to).await;
    }

    async fn dressed(&mut self, picture: &str) -> anyhow::Result<()> {
        self.until("everything has faded to it", 2000, Desk::is_dressed).await?;
        self.wait(300).await;
        self.picture(picture)
    }

    async fn themes(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        self.picture("t0-as-it-came")?;
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.wait(300).await;
        self.click(Desk::in_window((41.0, 41.0 + 58.0 * 6.0))).await;
        self.wait(500).await;
        self.picture("t1-the-rail")?;

        // Corners, border and gaps, by hand.
        for (nth, along, name) in [(3, 1.0, "corners"), (4, 0.75, "border"), (5, 1.0, "gaps")] {
            let (x, y) = self.ask(|desk, _| (desk.slider(nth, along), desk.slider_line(nth)))?;
            let from = self.ask(|desk, _| desk.slider(nth, 0.5))?;
            self.drag((from, y), (x, y)).await;
            self.release((x, y)).await;
            let shape = self.ask(|desk, _| desk.settings.shape)?;
            let (is, wanted) = [(shape.corners, 20.0), (shape.border, 3.0), (shape.gaps, 24.0)][nth - 3];
            self.tell(&format!("the slider sets the {name} to {is}"), (is - wanted).abs() <= 1.0);
        }
        self.wait(100).await;
        self.picture("t2-rounder")?;
        self.until("and that is kept", 1000, Desk::is_kept).await?;

        self.ask(|desk, cx| desk.choose_theme(None, Some("tokyo-night"), cx))?;
        self.wait(120).await;
        self.picture("t3-fading")?;
        self.dressed("t4-tokyo-night").await?;
        self.ask(|desk, cx| desk.make_of(Made::Terminal, cx))?;
        self.dressed("t5-terminal").await?;
        self.ask(|desk, cx| desk.arrange_home(false, cx))?;
        for screen in [Screen::Moods, Screen::Habits, Screen::Notebook] {
            self.ask(|desk, cx| desk.open(screen, None, cx))?;
            self.wait(450).await;
        }
        self.dressed("t6-terminal-panes").await?;
        self.ask(|desk, cx| desk.choose_theme(Some(Screen::Habits), Some("catppuccin-latte"), cx))?;
        self.dressed("t7-one-with-its-own").await?;
        self.ask(|desk, cx| desk.change_look(cx))?;
        self.wait(500).await;
        self.picture("t7b-bars-outside")?;
        self.ask(|desk, cx| desk.change_look(cx))?;
        self.wait(500).await;
        self.ask(|desk, cx| desk.choose_theme(None, Some("mine"), cx))?;
        self.dressed("t8-from-a-folder").await?;
        self.ask(|desk, cx| desk.make_of(Made::Solid, cx))?;
        self.ask(|desk, cx| desk.choose_theme(Some(Screen::Habits), None, cx))?;
        for theme in ["rose-pine", "gruvbox", "white", "last-horizon"] {
            self.ask(|desk, cx| desk.choose_theme(None, Some(theme), cx))?;
            self.dressed(&format!("t9-{theme}")).await?;
        }
        self.ask(|desk, cx| desk.choose_theme(None, Some("happy-mask"), cx))?;
        self.dressed("t9-happy-mask").await?;
        self.until("the last of it is kept too", 1000, Desk::is_kept).await?;

        let themes = self.ask(|desk, _| desk.themes().to_vec())?;
        let faint: Vec<String> = themes.iter().filter(|theme| theme.id != "mine").flat_map(too_faint).collect();
        self.tell(&format!("everything can be read in all {} themes {faint:?}", themes.len()), themes.len() > 26 && faint.is_empty());
        self.tell("the look for when there is no brain is still its Happy Mask", themes.contains(&Theme::first()));
        Ok(())
    }

    // How long the window takes to draw, in milliseconds, getting the picture back included.
    #[cfg(feature = "pictures")]
    fn draws_in(&mut self) -> anyhow::Result<f32> {
        self.cx.update(|window, _| {
            let start = std::time::Instant::now();
            for _ in 0..20 {
                window.render_to_image()?;
            }
            Ok(start.elapsed().as_secs_f32() * 1000.0 / 20.0)
        })?
    }

    #[cfg(not(feature = "pictures"))]
    fn draws_in(&mut self) -> anyhow::Result<f32> {
        Ok(0.0)
    }

    async fn glass(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        let solid = self.draws_in()?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("glass"), cx))?;
        self.wait(120).await;
        self.picture("g0-fading")?;
        self.dressed("g1-glass").await?;
        let is_glass = self.ask(|desk, _| desk.settings.made == Made::Glass)?;
        self.tell("the Glass theme makes things glass", is_glass);
        let glass = self.draws_in()?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("acrylic"), cx))?;
        self.dressed("g2-acrylic").await?;
        let acrylic = self.draws_in()?;
        eprintln!("[check] the window draws in {solid:.2} ms solid, {glass:.2} ms glass, {acrylic:.2} ms acrylic");

        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.ask(|desk, cx| desk.show_shelf(6, cx))?;
        self.wait(500).await;
        self.picture("g3-acrylic-page")?;
        for (nth, along, name) in [(7, 0.0, "frost"), (6, 1.0, "glass")] {
            let (x, y) = self.ask(|desk, _| (desk.slider(nth, along), desk.slider_line(nth)))?;
            let from = self.ask(|desk, _| desk.slider(nth, 0.5))?;
            self.drag((from, y), (x, y)).await;
            self.release((x, y)).await;
            let shape = self.ask(|desk, _| desk.settings.shape)?;
            let is = if name == "frost" { shape.frost } else { shape.glass };
            self.tell(&format!("the slider sets {name} to {is}"), (is - along * 100.0).abs() < 5.0);
        }
        self.ask(|desk, cx| desk.choose_theme(None, Some("glass"), cx))?;
        self.dressed("g4-glass-page").await?;
        self.ask(|desk, cx| desk.show_shelf(1, cx))?;
        self.wait(500).await;
        self.picture("g4b-glass-pictures")?;
        self.ask(|desk, cx| desk.arrange_home(false, cx))?;
        for (wall, id) in [("wall-meadow", "glass"), ("wall-paper", "glass"), ("wall-paper", "acrylic")] {
            self.ask(|desk, cx| desk.take_wallpaper(wall, cx))?;
            self.ask(|desk, cx| desk.choose_theme(None, Some(id), cx))?;
            self.wait(700).await;
            self.dressed(&format!("g5-{id}-{wall}")).await?;
        }
        self.ask(|desk, cx| desk.take_wallpaper("wall-sea", cx))?;
        for screen in [Screen::Moods, Screen::Habits, Screen::Notebook] {
            self.ask(|desk, cx| desk.open(screen, None, cx))?;
            self.wait(450).await;
        }
        self.dressed("g6-acrylic-panes").await?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("glass"), cx))?;
        self.dressed("g7-glass-panes").await?;
        self.ask(|desk, cx| desk.change_look(cx))?;
        self.wait(600).await;
        self.picture("g8-glass-outside")?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("acrylic"), cx))?;
        self.dressed("g8-acrylic-outside").await?;
        self.ask(|desk, cx| desk.make_of(Made::Glass, cx))?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("white"), cx))?;
        self.dressed("g9-white-in-acrylic").await?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("glass"), cx))?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("tokyo-night"), cx))?;
        self.dressed("g9-tokyo-night").await?;
        self.until("and that is kept", 1000, Desk::is_kept).await?;
        // A game shows through the window, and glass never lets it.
        self.ask(|desk, cx| desk.choose_theme(None, Some("glass"), cx))?;
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.wait(6000).await;
        self.picture("g10-over-a-game")?;
        Ok(())
    }

    // Asked by another program, with what it was told when it couldn't be done.
    pub(super) async fn elsewhere(&mut self, line: &str) -> anyhow::Result<Option<String>> {
        let what = Do::read(line).context("nothing was asked")?;
        let (tell, mut heard) = unbounded();
        let talk = Talk::open(brain::home()?, &brain::program(), None, move |heard| drop(tell.unbounded_send(heard)))?;
        while let Some(said) = heard.next().await {
            match said {
                Heard::Tell(Tell::State(_)) => talk.say(Ask::Do { n: 1, what: what.clone() }),
                Heard::Tell(Tell::Done { trouble, .. }) => return Ok(trouble),
                Heard::Tell(_) => {}
                Heard::Lost(why) => anyhow::bail!(why),
            }
        }
        anyhow::bail!("Bombers doesn't answer")
    }

    async fn brain(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        let first = self.ask(|desk, _| desk.settings.clone())?;
        let came = first.theme == "nord" && first.made == Made::Terminal && first.bars_outside && first.shape.gaps == 13.0;
        let own = first.own_themes.get(&Screen::Fitness).is_some_and(|theme| theme == "white");
        self.tell("the first frame already looks the way it was chosen", came && own);
        self.wait(900).await;
        self.picture("b1-as-chosen")?;

        self.ask(|desk, cx| desk.choose_theme(None, Some("glass"), cx))?;
        self.dressed("b2-glass").await?;
        self.now("a theme can say what things are made of", |desk| desk.settings.made == Made::Glass)?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("nord"), cx))?;
        self.until("and the next brings back what they were", 1000, |desk| desk.settings.made == Made::Terminal).await?;

        let trouble = self.elsewhere("theme gruvbox").await?;
        self.tell(&format!("a theme chosen in another program {trouble:?}"), trouble.is_none());
        self.until("shows here", 1000, |desk| desk.settings.theme == "gruvbox").await?;
        self.elsewhere("bars inside").await?;
        self.until("so do the bars", 1000, |desk| !desk.settings.bars_outside).await?;
        self.elsewhere("view 3d").await?;
        self.until("and Home in 3D", 8000, Desk::town_is_there).await?;
        self.elsewhere("view flat").await?;
        self.until("and flat again", 2000, Desk::town_is_gone).await?;
        for (line, screen) in [("open weather", Screen::Weather), ("open habits", Screen::Habits)] {
            let trouble = self.elsewhere(line).await?;
            let is_there = self.where_is(screen).is_ok();
            self.tell(&format!("asked there, {line} opens it {trouble:?}"), trouble.is_none() && is_there);
        }
        self.game_sound().await?;
        self.elsewhere("home").await?;
        self.until("home goes there", 1000, Desk::is_at_home).await?;
        let trouble = self.elsewhere("close").await?;
        self.tell(&format!("what can't be done says why: {trouble:?}"), trouble.is_some_and(|why| why.contains("Nothing is open")));
        self.elsewhere("wallpaper").await?;
        self.until("wallpaper brings the wallpapers", 4000, Desk::walls_are_out).await?;
        self.elsewhere("wallpaper").await?;
        self.until("and puts them away", 1500, Desk::walls_are_away).await?;
        for (line, page) in [("pictures", "Pictures"), ("widgets", "Widgets")] {
            self.elsewhere(line).await?;
            self.until(&format!("{line} is on the rail"), 1000, |desk| desk.is_arranging() && desk.shelf_shows() == Some(page)).await?;
        }

        self.keys("escape escape")?;
        self.now("escape puts Home away again", |desk| !desk.is_arranging())?;
        self.keys("alt-c")?;
        self.until("Alt+C opens the calendar", 500, |desk| desk.panes().len() == 3 && !desk.is_at_home()).await?;
        self.wait(500).await;
        self.keys("alt-f")?;
        self.wait(600).await;
        self.picture("b3-by-key")?;
        self.keys("alt-f alt-s")?;
        self.now("Alt+S splits it, and asks what to open", |desk| desk.panes().len() == 4 && desk.panes()[3].1.is_none())?;
        self.keys("alt-w alt-w")?;
        self.now("Alt+W closes one at a time", |desk| desk.panes().len() == 2)?;
        self.keys("alt-t")?;
        self.until("Alt+T shows the themes", 1500, Desk::picker_is_out).await?;
        self.keys("alt-t")?;
        self.until("and puts them away", 1500, Desk::picker_is_away).await?;
        self.ask(|desk, cx| desk.do_line("corners", cx))?;
        self.now("a setting not told what to be shows the Theme page", |desk| desk.is_arranging() && desk.shelf_shows() == Some("Theme"))?;
        self.wait(700).await;
        self.picture("b4-themes-by-key")?;

        // The brain answers a step behind the hand, and that never shows.
        let y = self.ask(|desk, _| desk.slider_line(3))?;
        let at = |desk: &Desk, step: usize| desk.slider(3, step as f32 / 120.0);
        let from = self.ask(|desk, _| at(desk, 0))?;
        play::order(Order::Mouse(Mouse::Press, from, y));
        let (mut last, mut went_back) = (0.0, false);
        for step in 0..=120 {
            let x = self.ask(|desk, _| at(desk, step))?;
            play::order(Order::Mouse(Mouse::Drag, x, y));
            self.wait(4).await;
            let is = self.ask(|desk, _| desk.settings.shape.corners)?;
            went_back |= is < last;
            last = is;
        }
        let to = self.ask(|desk, _| at(desk, 120))?;
        play::order(Order::Mouse(Mouse::Release, to, y));
        for _ in 0..40 {
            self.wait(10).await;
            went_back |= self.ask(|desk, _| desk.settings.shape.corners)? < last;
        }
        self.tell(&format!("a slider goes to {last} and never jumps back"), last == 20.0 && !went_back);
        self.until("and that is kept", 1000, Desk::is_kept).await?;

        let fresh = brain::home()?.folder.join("themes/fresh");
        std::fs::create_dir_all(&fresh)?;
        std::fs::write(fresh.join("alacritty.toml"), A_THEME)?;
        self.until("a theme put in the folder is there at once", 3000, |desk| desk.themes().iter().any(|theme| theme.id == "fresh")).await?;

        self.elsewhere("theme kanagawa").await?;
        self.wait(900).await;
        let ours = OURS.lock().expect("nobody broke it").take();
        ours.expect("it was started").kill()?;
        self.until("the brain is stopped, and the window hears of it", 2000, |desk| !desk.brain().is_here).await?;
        let note = self.ask(|desk, _| desk.noted())?;
        self.tell(&format!("it says so: {note:?}"), note.is_some());
        self.wait(150).await;
        self.picture("b5-without-it")?;
        self.now("everything stays as it was", |desk| desk.settings.theme == "kanagawa")?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("everforest"), cx))?;
        self.until("it is started again", 6000, |desk| desk.brain().is_here).await?;
        self.until("with what was chosen meanwhile", 2000, |desk| desk.settings.theme == "everforest" && desk.is_kept()).await?;
        self.now("and the rest as it was", |desk| desk.settings.shape.corners == 20.0 && desk.settings.own_themes.len() == 1)?;
        self.dressed("b6-back").await?;
        for filled in [true, false] {
            self.elsewhere("maximize").await?;
            self.wait(500).await;
            let is = self.cx.update(|window, _| window.is_maximized())?;
            self.tell(if filled { "maximize fills the screen" } else { "and again, it is as it was" }, is == filled);
        }
        self.elsewhere("minimize").await?;
        self.wait(300).await;
        // It stays that way: after filling the screen, coming back would take the keyboard. `--check-town` has it come back.
        self.tell("minimize puts it away", play::is_minimized());
        // Its copy of all that is for `--check-alone`.
        self.wait(900).await;
        let trouble = self.elsewhere("quit").await?;
        self.tell(&format!("quit answers before it goes {trouble:?}"), trouble.is_none());
        Ok(())
    }

    // Its level goes from the brain to the game's own page. The web view is muted, so nothing is heard.
    async fn game_sound(&mut self) -> anyhow::Result<()> {
        let hears = |desk: &Desk, level: f64| desk.game_sound().0.is_some_and(|told| told.contains(&format!(r#""level":{level:?},"#)));
        self.elsewhere("volume 50").await?;
        self.elsewhere("play apex-burn").await?;
        self.until("a game is told how loud it may be, once the brain knows of it", 9000, |desk| hears(desk, 0.25)).await?;
        self.until("the game opened", 8000, Desk::is_in_game).await?;
        self.now("the brain has it on its list", |desk| desk.brain().state.mixer.level(GAME).is_some())?;
        // A note without an end, made the way a game does.
        play::order(Order::Run("{ const all = new AudioContext(), note = all.createOscillator(); note.connect(all.destination); note.start(); }".into()));
        self.until("the brain hears when it plays", 4000, |desk| {
            desk.brain().state.mixer.level(GAME).is_some_and(|level| level.sound.is_playing)
        })
        .await?;
        let trouble = self.elsewhere("volume 50 for apex-burn").await?;
        self.tell(&format!("it can have a volume of its own {trouble:?}"), trouble.is_none());
        self.until("and is told", 1000, |desk| hears(desk, 0.0625)).await?;
        self.sound_in_a_game("b2b-sound-in-a-game").await?;
        self.elsewhere("volume 50 for apex-burn").await?;
        self.elsewhere("mute on").await?;
        self.until("mute makes it silent", 1000, |desk| hears(desk, 0.0)).await?;
        self.until("and then nothing of it plays", 8000, |desk| !desk.game_sound().1).await?;
        self.elsewhere("mute off").await?;
        self.until("it plays again", 4000, |desk| desk.game_sound().1 && hears(desk, 0.0625)).await?;
        self.ask(|desk, cx| desk.back(true, cx))?;
        self.until("an ended game is off the list", 3000, |desk| desk.is_home() && desk.brain().state.mixer.sounds.is_empty()).await?;
        self.elsewhere("volume 100").await?;
        Ok(())
    }

    async fn alone(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        let copied = crate::saves().join("bombers.json").exists();
        let (theme, themes) = self.ask(|desk, _| (desk.settings.theme.clone(), desk.themes().len()))?;
        if copied {
            self.tell(&format!("without the brain it looks as it did last: {theme}, {themes} themes"), theme == "everforest" && themes > 26);
        } else {
            self.tell(&format!("without the brain, ever, it looks as it came: {theme}"), theme == "happy-mask" && themes == 1);
        }
        self.ask(|desk, cx| desk.show_shelf(6, cx))?;
        self.wait(900).await;
        self.ask(|desk, cx| desk.choose_theme(None, Some("nord"), cx))?;
        self.wait(300).await;
        self.picture(if copied { "a1-with-a-copy" } else { "a2-with-nothing" })?;
        let note = self.ask(|desk, _| desk.noted())?;
        self.tell(&format!("a choice waits, and it says so: {note:?}"), note.is_some());
        self.ask(|desk, cx| desk.open(Screen::Moods, None, cx))?;
        self.wait(600).await;
        self.now("and everything else goes on", |desk| desk.panes().len() == 1)?;
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("a game isn't left silent", 9000, |desk| desk.game_sound().0.is_some_and(|told| told.contains(r#""level":1.0,"#))).await?;
        self.until("and is played", 9000, Desk::is_in_game).await?;
        self.ask(|desk, cx| desk.press_mark(cx))?;
        self.until("it ends", 3000, |desk| desk.is_home() && !desk.has_game()).await?;
        self.ask(|desk, cx| desk.play("candy-stack", cx))?;
        self.until("one that would ask for its old saves opens too", 15000, Desk::is_in_game).await?;
        Ok(())
    }

    // The window, and beside it what is under it.
    async fn both(&mut self, name: &str) -> anyhow::Result<()> {
        self.picture(name)?;
        play::order(Order::PictureTown(shots().join(format!("{name}-town.png"))));
        self.wait(500).await;
        Ok(())
    }

    fn paced(&mut self, what: &str) -> anyhow::Result<()> {
        let (paces, (_, mut frames)) = self.ask(|desk, _| (std::mem::take(&mut desk.town.paces), desk.frames()))?;
        for pace in paces {
            eprintln!("[test] {what}, the town: {pace}");
        }
        frames.sort_by(f32::total_cmp);
        if frames.len() > 60 {
            let at = |share: f32| frames[((frames.len() - 1) as f32 * share) as usize];
            let many = frames.len() as f32 * 1000.0 / frames.iter().sum::<f32>();
            let (middle, most, longest) = (at(0.5), at(0.95), at(1.0));
            eprintln!("[test] {what}, the window: {many:.0} a second, middle {middle:.1} ms, 95% within {most:.1}, longest {longest:.1}");
        }
        Ok(())
    }

    // Turns it with the mouse held, for that long.
    async fn turn(&mut self, from: (f32, f32), steps: usize) {
        for step in 0..steps {
            let x = from.0 + 160.0 * (step as f32 * 0.02).sin();
            play::order(Order::Mouse(Mouse::Drag, x, from.1));
            self.wait(6).await;
        }
    }

    // Always something moving, for the time it takes to measure it.
    async fn panes_come_and_go(&mut self) -> anyhow::Result<()> {
        let first = self.ask(|desk, _| desk.panes().len())?;
        for step in 0..12 {
            if step < 3 {
                let screen = [Screen::Moods, Screen::Weather, Screen::Notebook][step];
                self.ask(|desk, cx| desk.open(screen, None, cx))?;
            } else if step < 9 {
                let last = self.ask(|desk, _| desk.panes().last().map(|pane| pane.0))?.unwrap_or_default();
                self.ask(|desk, cx| desk.expand(last, cx))?;
            } else if let Some((last, ..)) = self.ask(|desk, _| desk.panes().split_off(first).pop())? {
                self.ask(|desk, cx| desk.close(last, cx))?;
            }
            self.wait(420).await;
        }
        Ok(())
    }

    async fn point_at(&mut self, part: Part) -> anyhow::Result<(f32, f32)> {
        let (w, h) = self.cx.update(|window, _| (f32::from(window.viewport_size().width), f32::from(window.viewport_size().height)))?;
        // From the middle outwards.
        let mut spots: Vec<_> = (0..420).map(|nth| (w * (0.08 + 0.86 * (nth % 28) as f32 / 28.0), h * (0.12 + 0.86 * (nth / 28) as f32 / 15.0))).collect();
        spots.sort_by(|a, b| (a.0 - w / 2.0).hypot(a.1 - h / 2.0).total_cmp(&(b.0 - w / 2.0).hypot(b.1 - h / 2.0)));
        for (x, y) in spots {
            play::order(Order::Mouse(Mouse::Move, x, y));
            self.wait(24).await;
            if self.ask(|desk, _| desk.over_in_town())? == Some(part) {
                self.wait(300).await;
                return Ok((x, y));
            }
        }
        anyhow::bail!("{part:?} is nowhere")
    }

    fn fills(&mut self, screen: Screen) -> anyhow::Result<()> {
        let (at, w) = (self.where_is(screen)?, f32::from(self.cx.update(|window, _| window.viewport_size())?.width));
        self.tell(&format!("{} has the whole window", screen.name()), at.x < 30.0 && at.w > w - 60.0);
        Ok(())
    }

    // Moving things, the models and the hours.
    async fn town_moves(&mut self) -> anyhow::Result<()> {
        let first = self.ask(|desk, _| desk.town.stands.clone())?;
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.until("the town shows its free places", 3000, |desk| desk.is_arranging() && desk.town.rests).await?;
        self.both("x1-arranging").await?;
        self.point_at(Part::Notebook).await?;
        let there = self.ask(|desk, _| desk.named_at())?;
        // At its lower edge, where being lifted takes it out from under the mouse.
        let mut restless = Vec::new();
        for up in (1..=22).step_by(3) {
            play::order(Order::Mouse(Mouse::Move, there.0, there.1 - up as f32));
            self.wait(100).await;
            let since = Instant::now();
            // The sun moves on once a minute, which takes a moment too.
            while since.elapsed() < Duration::from_millis(3000) && !self.ask(|desk, _| desk.town.rests)? {
                self.wait(50).await;
            }
            if !self.ask(|desk, _| desk.town.rests)? {
                restless.push(up);
            }
        }
        self.tell(&format!("it rests wherever on an edge the mouse is {restless:?}"), restless.is_empty());
        let money = self.point_at(Part::Money).await?;
        let here = self.ask(|desk, _| desk.named_at())?;
        let notebook = (money.0 + there.0 - here.0, money.1 + there.1 - here.1);
        self.click(money).await;
        self.now("a click on a tile opens nothing while arranging", |desk| desk.panes().is_empty())?;
        self.drag(money, notebook).await;
        self.both("x2-carrying").await?;
        self.keys("escape")?;
        self.wait(400).await;
        self.now("escape puts back what was carried", |desk| desk.town.stands == first)?;
        self.point_at(Part::Money).await?;
        self.drag(money, notebook).await;
        self.release(notebook).await;
        let swapped = |desk: &Desk| {
            let tiles = &desk.town.stands.tiles;
            tiles[&Part::Money] == first.tiles[&Part::Notebook] && tiles[&Part::Notebook] == first.tiles[&Part::Money]
        };
        self.now("a tile dropped on another changes places with it", swapped)?;
        self.keys("ctrl-z")?;
        self.now("that can be undone", |desk| desk.town.stands == first)?;
        self.keys("ctrl-y")?;
        self.now("and done again", swapped)?;
        self.keys("ctrl-z")?;
        self.wait(1200).await;
        let weather = self.point_at(Part::Weather).await?;
        let clock = self.point_at(Part::Clock).await?;
        self.drag(clock, weather).await;
        self.release(weather).await;
        self.now("the clock went to the other wall", |desk| desk.town.stands.wall[&Part::Clock] == first.wall[&Part::Weather])?;
        self.until("and it rests", 4000, |desk| desk.town.rests).await?;
        let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(crate::saves().join("town.json"))?)?;
        self.tell("that is kept", kept["wall"]["clock"][0] == "right");
        self.keys("ctrl-z")?;

        self.ask(|desk, cx| desk.show_shelf(0, cx))?;
        self.wait(900).await;
        self.both("x3-models").await?;
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.look = "first".into()))?;
        self.wait(1500).await;
        self.until("the first models come in their place", 6000, |desk| desk.town.rests).await?;
        self.both("x4-first").await?;
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.look = "cosy".into()))?;
        self.wait(1500).await;
        self.until("and go again", 6000, |desk| desk.town.rests).await?;

        self.ask(|desk, cx| desk.show_shelf(1, cx))?;
        for (name, hour) in [("x5-evening", 17.5), ("x6-night", 22.0)] {
            self.ask(|desk, cx| desk.change_town(cx, |stands| stands.hour = Some(hour)))?;
            self.wait(1200).await;
            self.until("the hour changes, and it rests", 4000, |desk| desk.town.rests).await?;
            self.both(name).await?;
        }
        self.ask(|desk, cx| desk.show_shelf(2, cx))?;
        self.wait(900).await;
        self.both("x8-weather-shelf").await?;
        self.now("the weather can be picked while arranging", |desk| desk.in_3d() && desk.is_arranging())?;
        self.keys("escape escape")?;
        self.until("escape ends arranging", 3000, |desk| !desk.is_arranging() && desk.town.rests).await?;
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.hour = Some(16.0)))?;
        self.wait(1200).await;
        let sun = self.point_at(Part::Sun).await?;
        self.both("x7-sun").await?;
        // It can be the moon, which is across from it.
        self.drag(sun, (sun.0 - 60.0, sun.1 + 60.0)).await;
        self.release((sun.0 - 60.0, sun.1 + 60.0)).await;
        let hour = self.ask(|desk, _| desk.town.stands.hour)?;
        self.tell(&format!("dragging the sun changes the hour: {hour:?}"), hour.is_some_and(|hour| (hour - 16.0).abs() > 0.4));
        let sun = self.point_at(Part::Sun).await?;
        self.click(sun).await;
        self.now("a click on it goes back to the time it is", |desk| desk.town.stands.hour.is_none())?;
        self.until("and it rests", 5000, |desk| desk.town.rests).await?;
        self.now("nothing else has moved", |desk| desk.town.stands == first)?;
        self.ask(|desk, _| desk.frames())?;
        self.paced("moving things")
    }

    // What falls and blows, by day and by night, and that it rests.
    async fn town_weather(&mut self) -> anyhow::Result<()> {
        let first = self.ask(|desk, _| desk.town.stands.clone())?;
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.hour = Some(10.0)))?;
        let edge = f32::from(self.cx.update(|window, _| window.viewport_size())?.height) - 2.0;
        self.wait(1200).await;
        self.both("y1-day").await?;
        self.hold((610.0, edge), 500).await;
        self.now("the bar at the bottom comes in 3D too", Desk::dock_is_out)?;
        self.both("y0-the-bar").await?;
        self.point((610.0, 300.0)).await;
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.ask(|desk, cx| desk.show_shelf(2, cx))?;
        self.wait(900).await;
        for (at, falls) in [((255.0, 89.0), Some(Falls::Rain)), ((139.0, 141.0), Some(Falls::Snow)), ((255.0, 141.0), None)] {
            self.click(at).await;
            self.now(&format!("in Arrange a press picks the weather: {falls:?}"), |desk| desk.town.stands.weather == falls)?;
        }
        self.now("live is what the forecast says", |desk| desk.town_falls() == desk.over_town().0)?;
        self.click((197.0, 203.0)).await;
        self.now("and the wind goes with it", |desk| desk.town.stands.wind && desk.town.stands.weather.is_none())?;
        self.both("y4-in-arrange").await?;
        self.ask(|desk, cx| desk.arrange_home(false, cx))?;
        for (name, falls) in [("y2-rain", Falls::Rain), ("y3-snow", Falls::Snow)] {
            self.ask(|desk, cx| desk.change_town(cx, |stands| (stands.weather, stands.wind) = (Some(falls), false)))?;
            self.wait(1500).await;
            self.both(name).await?;
        }
        self.ask(|desk, cx| desk.change_town(cx, |stands| (stands.weather, stands.wind) = (Some(Falls::Rain), true)))?;
        self.wait(1500).await;
        self.both("y5-rain-and-wind").await?;
        self.point((300.0, 200.0)).await;
        play::order(Order::TellTown(r#"{"mouse":"away"}"#.into()));
        self.wait(900).await;
        self.ask(|desk, _| (desk.frames(), std::mem::take(&mut desk.town.paces)))?;
        self.wait(3000).await;
        let frames = self.ask(|desk, _| (desk.frames().0, desk.town.rests))?;
        self.paced("rain and wind")?;
        self.tell(&format!("while it rains the window itself drew {} times", frames.0), frames.0 < 5 && !frames.1);
        self.ask(|desk, cx| desk.change_town(cx, |stands| (stands.weather, stands.wind, stands.hour) = (Some(Falls::Clear), true, Some(14.0))))?;
        self.wait(2500).await;
        self.both("y6-wind").await?;
        self.ask(|desk, cx| desk.change_town(cx, |stands| (stands.weather, stands.wind, stands.hour) = (Some(Falls::Snow), false, Some(22.0))))?;
        self.wait(2500).await;
        self.both("y7-snow-at-night").await?;
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.weather = Some(Falls::Clear)))?;
        self.wait(2500).await;
        self.both("y8-night").await?;
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.weather = Some(Falls::Snow)))?;
        self.ask(|desk, cx| desk.open(Screen::Weather, None, cx))?;
        self.wait(900).await;
        let pane = self.ask(|desk, _| desk.panes().first().map(|pane| pane.0))?.unwrap_or_default();
        self.until("behind a pane the snow rests", 3000, |desk| desk.town.rests).await?;
        self.ask(|desk, cx| desk.close(pane, cx))?;
        self.until("and it goes on after", 3000, |desk| !desk.town.rests).await?;
        let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(crate::saves().join("town.json"))?)?;
        self.tell("the weather is kept", kept["weather"] == "snow" && kept["wind"] == false);
        self.ask(|desk, cx| desk.change_town(cx, |stands| (stands.weather, stands.wind, stands.hour) = (first.weather, first.wind, first.hour)))?;
        self.until("clear again, it rests", 6000, |desk| desk.town.rests).await?;
        self.now("nothing else has moved", |desk| desk.town.stands == first)
    }

    // What is behind the room: the places, a colour, and back.
    async fn town_behind(&mut self) -> anyhow::Result<()> {
        let first = self.ask(|desk, _| desk.town.stands.clone())?;
        self.ask(|desk, cx| desk.change_town(cx, |stands| (stands.weather, stands.hour) = (Some(Falls::Clear), Some(11.0))))?;
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.ask(|desk, cx| desk.show_shelf(3, cx))?;
        self.wait(900).await;
        for (place, name, behind) in [("forest", "z1-forest", Behind::Forest), ("city", "z2-city", Behind::City), ("river", "z3-river", Behind::River)] {
            self.ask(move |desk, cx| desk.put_behind(Some(behind), cx))?;
            self.until(&format!("the {place} comes"), 9000, move |desk| desk.town.came.as_deref() == Some(place)).await?;
            self.both(name).await?;
        }
        self.ask(|desk, cx| desk.put_behind(Some(Behind::colour(0x4F8A5B)), cx))?;
        self.wait(300).await;
        self.until("a colour comes, and it rests", 9000, |desk| desk.town.rests).await?;
        self.both("z4-colour").await?;
        // The sliders for a colour of one's own.
        let hue = self.ask(|desk, _| ((desk.slider(8, 0.35), desk.slider_line(8)), (desk.slider(8, 0.9), desk.slider_line(8))))?;
        self.drag(hue.0, hue.1).await;
        self.release(hue.1).await;
        self.now("the slider changes the colour", |desk| {
            desk.town.stands.behind.as_ref().and_then(Behind::is_colour).is_some_and(|colour| colour != 0x4F8A5B)
        })?;
        self.keys("ctrl-z")?;
        self.now("one step back takes back all of it", |desk| desk.town.stands.behind == Some(Behind::colour(0x4F8A5B)))?;
        let kept: serde_json::Value = serde_json::from_slice(&std::fs::read(crate::saves().join("town.json"))?)?;
        self.tell("the colour is kept", kept["behind"]["colour"] == "#4f8a5b");
        self.ask(|desk, cx| desk.arrange_home(false, cx))?;
        self.places().await?;
        self.ask(move |desk, cx| desk.change_town(cx, |stands| *stands = first))?;
        self.until("only the sky again, it rests", 9000, |desk| desk.town.rests).await
    }

    // Each place through the day, from all sides and in all weathers. `--only=forest` looks at one of them.
    async fn places(&mut self) -> anyhow::Result<()> {
        let only = crate::given("--only=");
        for (place, behind) in [("forest", Behind::Forest), ("city", Behind::City), ("river", Behind::River)] {
            if only.as_ref().is_some_and(|only| only != place) {
                continue;
            }
            self.ask(|desk, cx| desk.change_town(cx, |stands| (stands.weather, stands.wind) = (Some(Falls::Clear), false)))?;
            for (when, hour) in [("day", 11.0), ("low", 17.6), ("night", 22.0)] {
                let behind = behind.clone();
                self.ask(move |desk, cx| desk.change_town(cx, |stands| (stands.behind, stands.hour) = (Some(behind), Some(hour))))?;
                self.until(&format!("the {place}, {when}"), 9000, move |desk| desk.town.came.as_deref() == Some(place)).await?;
                self.wait(2500).await;
                self.both(&format!("z5-{place}-{when}")).await?;
            }
            self.ask(|desk, _| (desk.frames(), std::mem::take(&mut desk.town.paces)))?;
            self.wait(10500).await;
            self.paced(&format!("the {place} by itself"))?;
            // From the other three sides, where something of it has to make way.
            self.ask(|desk, cx| desk.change_town(cx, |stands| stands.hour = Some(11.0)))?;
            for side in 1..4 {
                self.turn_town(90.0).await?;
                self.both(&format!("z6-{place}-side-{side}")).await?;
            }
            self.turn_town(90.0).await?;
            for (falls, fall, wind) in [("rain", Falls::Rain, true), ("snow", Falls::Snow, false)] {
                self.ask(move |desk, cx| desk.change_town(cx, |stands| (stands.weather, stands.wind) = (Some(fall), wind)))?;
                self.wait(2500).await;
                self.ask(|desk, _| (desk.frames(), std::mem::take(&mut desk.town.paces)))?;
                self.wait(3000).await;
                self.paced(&format!("the {place} in {falls}"))?;
                self.both(&format!("z8-{place}-{falls}")).await?;
            }
        }
        Ok(())
    }

    // The places alone, for when one of them is new.
    async fn only_places(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home in 3D is there", 8000, Desk::town_is_there).await?;
        let first = self.ask(|desk, _| desk.town.stands.clone())?;
        self.places().await?;
        self.ask(move |desk, cx| desk.change_town(cx, |stands| *stands = first))
    }

    // Where the clock is seen, and where it hangs then.
    async fn clock_at(&mut self, at: (f32, f32)) -> anyhow::Result<Option<(f32, f32)>> {
        play::order(Order::Mouse(Mouse::Move, at.0 + 1.0, at.1));
        self.wait(100).await;
        play::order(Order::Mouse(Mouse::Move, at.0, at.1));
        self.wait(500).await;
        self.ask(|desk, _| (desk.over_in_town() == Some(Part::Clock)).then(|| desk.named_at()))
    }

    async fn turn_a_bit(&mut self) {
        self.drag((500.0, 200.0), (420.0, 230.0)).await;
        self.release((420.0, 230.0)).await;
    }

    // In real rain neither the 3D Home nor the desk's window ever comes to rest.
    fn hold_weather(&mut self) -> anyhow::Result<()> {
        self.ask(|desk, cx| desk.change_town(cx, |stands| (stands.weather, stands.wind) = (Some(Falls::Clear), false)))
    }

    // The room is turned by so many degrees, a full pull for each.
    async fn turn_town(&mut self, degrees: f32) -> anyhow::Result<()> {
        let to = (500.0 - degrees.to_radians() / 0.0075, 200.0);
        self.drag((500.0, 200.0), to).await;
        self.release(to).await;
        self.wait(700).await;
        Ok(())
    }

    // Turned and left alone, it goes back to how it was looked at.
    async fn goes_back(&mut self) -> anyhow::Result<()> {
        let at = self.point_at(Part::Clock).await?;
        let first = self.clock_at(at).await?;
        let is_first = |now: Option<(f32, f32)>| {
            now.zip(first).is_some_and(|(now, first)| (now.0 - first.0).abs() < 1.5 && (now.1 - first.1).abs() < 1.5)
        };
        self.turn_a_bit().await;
        play::order(Order::TellTown(r#"{"wheel":300}"#.into()));
        self.wait(1500).await;
        let is_turned = !is_first(self.clock_at(at).await?);
        self.tell("it can be turned", is_turned);
        self.ask(|desk, _| (desk.frames(), std::mem::take(&mut desk.town.paces)))?;
        self.wait(11_000).await;
        self.until("while it waits to go back it rests", 2500, |desk| desk.town.rests).await?;
        // The clock on the wall and the light wake it for a moment every minute, and that isn't it.
        let mut goes = false;
        for _ in 0..50 {
            self.wait(100).await;
            if self.ask(|desk, _| !desk.town.rests)? {
                self.wait(1800).await;
                goes = self.ask(|desk, _| !desk.town.rests)?;
                if goes {
                    break;
                }
            }
        }
        self.tell("left alone for fifteen seconds it goes back", goes);
        self.wait(800).await;
        self.now("slowly", |desk| !desk.town.rests)?;
        self.both("u1-going-back").await?;
        self.turn_a_bit().await;
        self.until("a drag stops it", 1500, |desk| desk.town.rests).await?;
        let stays = !is_first(self.clock_at(at).await?);
        self.tell("and it stays where that left it", stays);
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.wait(19_000).await;
        self.until("while Home is arranged it stays too", 2500, |desk| desk.town.rests).await?;
        self.ask(|desk, cx| desk.arrange_home(false, cx))?;
        self.wait(1500).await;
        let stays = !is_first(self.clock_at(at).await?);
        self.tell("as it was", stays);
        self.wait(13_000).await;
        self.until("afterwards it goes back", 6000, |desk| !desk.town.rests).await?;
        self.wait(1500).await;
        self.until("and rests", 6000, |desk| desk.town.rests).await?;
        self.paced("going back")?;
        let now = self.clock_at(at).await?;
        self.tell(&format!("it is back where it was: {first:?} {now:?}"), is_first(now));
        self.wait(17_000).await;
        self.until("and nothing draws for it any more", 2500, |desk| desk.town.rests).await?;
        self.both("u2-back").await
    }

    // Every part the mouse finds from there.
    async fn all_named(&mut self) -> anyhow::Result<Vec<Part>> {
        let size = self.cx.update(|window, _| window.viewport_size())?;
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let mut found = Vec::new();
        for nth in 0..300 {
            play::order(Order::Mouse(Mouse::Move, w * (0.12 + 0.76 * (nth % 20) as f32 / 20.0), h * (0.12 + 0.72 * (nth / 20) as f32 / 15.0)));
            self.wait(24).await;
            if let Some(part) = self.ask(|desk, _| desk.over_in_town())?
                && !found.contains(&part)
            {
                found.push(part);
            }
        }
        found.sort();
        Ok(found)
    }

    // Right round, with a stop at each eighth.
    async fn walls(&mut self) -> anyhow::Result<()> {
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.hour = Some(10.0)))?;
        let (left, right) = ([Part::Clock, Part::Moods], [Part::Calendar, Part::Weather]);
        for nth in 0..=8 {
            if nth > 0 {
                play::order(Order::Mouse(Mouse::Press, 500.0, 200.0));
                for step in 1..=20 {
                    self.wait(12).await;
                    play::order(Order::Mouse(Mouse::Drag, 500.0 - 5.236 * step as f32, 200.0));
                }
                // Held still, so it doesn't turn on by itself.
                self.wait(140).await;
                play::order(Order::Mouse(Mouse::Release, 395.28, 200.0));
                self.wait(900).await;
            }
            self.both(&format!("v{nth}-round")).await?;
            // From the front both walls are there, from the sides one, and from the back none.
            let wanted = match nth {
                0 | 8 => [true, true],
                2 => [true, false],
                4 => [false, false],
                6 => [false, true],
                _ => continue,
            };
            let found = self.all_named().await?;
            let has = [left, right].map(|wall| wall.iter().any(|part| found.contains(part)));
            self.tell(&format!("{} degrees round, what can be pressed on the walls: {has:?}", nth * 45), has == wanted);
        }
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.hour = None))
    }

    async fn town(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        eprintln!("[test] flat, left alone");
        self.wait(5000).await;
        let before = self.ask(|desk, _| format!("{:?}", desk.things()))?;
        self.ask(|desk, _| desk.frames())?;
        self.panes_come_and_go().await?;
        self.paced("flat, with panes moving")?;
        self.hold_weather()?;
        // In a place something always moves.
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.behind = None))?;
        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home in 3D is there", 8000, Desk::town_is_there).await?;
        self.until("and it rests", 4000, |desk| desk.town.rests).await?;
        self.now("that is kept", |desk| desk.is_kept() && desk.settings.in_3d)?;
        self.both("w1-town").await?;
        eprintln!("[test] left alone");
        self.paced("coming")?;
        self.wait(12_000).await;
        let frames = self.ask(|desk, _| desk.frames().0)?;
        self.tell(&format!("left alone for ten seconds, the window drew {frames} times"), frames < 5);
        // Not to the moment: once a minute the clock's hand moves.
        self.until("and the town rests", 1500, |desk| desk.town.rests).await?;
        self.town_weather().await?;
        self.goes_back().await?;
        self.walls().await?;
        self.ask(|desk, _| desk.frames())?;
        self.wait(300).await;
        self.paced("the weather and the walls")?;
        eprintln!("[test] turning");

        play::order(Order::Mouse(Mouse::Press, 610.0, 660.0));
        self.turn((610.0, 660.0), 450).await;
        self.both("w2-turned").await?;
        play::order(Order::Mouse(Mouse::Release, 610.0, 660.0));
        self.paced("turning")?;
        let panes = self.ask(|desk, _| desk.panes().len())?;
        self.tell("turning it opens nothing", panes == 0);
        self.wait(700).await;
        self.town_moves().await?;
        self.town_behind().await?;

        let at = self.point_at(Part::Desk).await?;
        self.click(at).await;
        let is_there = self.where_is(Screen::Terminal).is_ok();
        self.says("the desk opens a terminal", 8000, |says| is_there && says.contains('$')).await?;
        self.until("the town rests behind it", 3000, |desk| desk.town.rests).await?;
        self.fills(Screen::Terminal)?;
        self.paced("a terminal opening over the town")?;
        self.picture("w2b-terminal")?;
        self.wait(300).await;
        self.paced("a picture taken")?;
        let terminal = self.ask(|desk, _| desk.panes().first().map(|pane| pane.0))?.unwrap_or_default();
        self.ask(|desk, cx| desk.close(terminal, cx))?;
        self.until("closed, the town is there again", 2000, Desk::town_is_there).await?;
        self.until("and it rests", 4000, |desk| desk.town.rests).await?;
        self.wait(1200).await;
        self.paced("the town coming back")?;
        self.both("w2c-back").await?;

        let at = self.point_at(Part::Calendar).await?;
        self.both("w3-named").await?;
        self.click(at).await;
        self.fills(Screen::Calendar)?;
        self.until("the town rests behind it", 3000, |desk| desk.town.rests).await?;
        self.picture("w4-open")?;
        self.paced("opening")?;
        self.ask(|desk, cx| desk.open(Screen::Moods, None, cx))?;
        self.wait(600).await;
        let (left, right) = (self.where_is(Screen::Calendar)?, self.where_is(Screen::Moods)?);
        self.tell("the second one splits it", (left.w - right.w).abs() < 2.0 && right.x > left.x + left.w);
        self.picture("w5-two")?;
        self.paced("splitting")?;
        play::order(Order::TellTown(r#"{"wheel":-200}"#.into()));
        self.wait(300).await;
        let rests = self.ask(|desk, _| desk.town.rests)?;
        self.tell("behind panes it rests, whatever happens to it", rests);
        self.keys("alt-h")?;
        self.until("Home shows the town, with the panes still open", 2000, |desk| desk.town_is_there() && desk.panes().len() == 2).await?;
        for screen in [Screen::Moods, Screen::Calendar] {
            let last = self.ask(|desk, _| desk.panes().into_iter().find(|(_, shown, _)| *shown == Some(screen)).map(|pane| pane.0))?;
            self.ask(|desk, cx| desk.close(last.unwrap_or_default(), cx))?;
        }
        self.wait(1200).await;

        play::minimize(true);
        eprintln!("[test] minimized");
        self.wait(9_000).await;
        play::minimize(false);
        self.wait(1200).await;
        let rests = self.ask(|desk, _| desk.town.rests)?;
        self.tell("it comes back from being minimized, and rests", rests);
        self.both("w7-back").await?;

        // Glass has nothing to bend here, but must never be see-through.
        self.ask(|desk, cx| desk.choose_theme(None, Some("glass"), cx))?;
        self.ask(|desk, cx| desk.open(Screen::Calendar, None, cx))?;
        self.wait(1500).await;
        self.both("w9-glass").await?;
        let last = self.ask(|desk, _| desk.panes().last().map(|pane| pane.0))?.unwrap_or_default();
        self.ask(|desk, cx| desk.close(last, cx))?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("happy-mask"), cx))?;
        self.wait(1200).await;

        let at = self.point_at(Part::Television).await?;
        self.click(at).await;
        self.until("the television opens the games", 3000, Desk::menu_is_out).await?;
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("the game is there", 8000, Desk::is_in_game).await?;
        self.ask(|desk, cx| desk.do_line("home", cx))?;
        self.until("and back comes the town", 3000, |desk| desk.is_home() && desk.town_is_there()).await?;
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("the game goes on", 3000, Desk::is_in_game).await?;
        self.ask(|desk, cx| desk.back(true, cx))?;
        self.until("and ends", 3000, |desk| desk.menu_is_out() && !desk.has_game()).await?;
        self.ask(|desk, cx| desk.do_line("home", cx))?;
        self.until("with the town after the games", 3000, |desk| desk.menu_is_away() && desk.town_is_there()).await?;
        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home is flat again", 2000, Desk::town_is_gone).await?;
        self.wait(200).await;
        self.picture("w8-flat")?;
        let after = self.ask(|desk, _| format!("{:?}", desk.things()))?;
        self.tell("and nothing on it has changed", before == after);
        Ok(())
    }

    // ---- the terminal ----

    fn terminal<T>(&mut self, does: impl FnOnce(&mut Terminal, &mut gpui::Context<Terminal>) -> T) -> anyhow::Result<T> {
        let terminal = self.ask(|desk, _| desk.terminal_in_use().cloned())?.context("no terminal has the keys")?;
        self.cx.update(|_, cx| terminal.update(cx, does))
    }

    async fn says(&mut self, what: &str, longest: u64, is_so: impl Fn(&str) -> bool) -> anyhow::Result<()> {
        let mut says = String::new();
        for waited in 0..longest / 20 {
            says = self.terminal(|terminal, _| terminal.says())?;
            if is_so(&says) {
                self.tell(&format!("{what} ({} ms)", waited * 20), true);
                return Ok(());
            }
            self.wait(20).await;
        }
        self.tell(&format!("{what}. It says:\n{}", says.trim()), false);
        Ok(())
    }

    fn run_in_it(&mut self, line: &str) -> anyhow::Result<()> {
        self.terminal(|terminal, cx| terminal.put(line, cx))?;
        self.keys("enter")
    }

    // Nothing is copied: the clipboard is the user's.
    async fn terminals(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        let saves = crate::saves();
        let _ = std::fs::remove_dir_all(saves.join("dropped"));
        std::fs::write(saves.join("show"), a_show())?;
        let note = saves.join("my notes.txt");
        std::fs::write(&note, "found by its path\n")?;
        std::fs::write(saves.join("many"), (1..=300_000).map(|nth| format!("{nth}\n")).collect::<String>())?;
        self.wait(900).await;
        self.ask(|desk, cx| desk.open(Screen::Terminal, None, cx))?;
        self.wait(60).await;
        self.keys("e c h o space e a r l y enter")?;
        self.says("what is typed before the shell is there isn't lost", 8000, |says| says.matches("early").count() == 2).await?;
        self.run_in_it("cat show")?;
        self.says("it shows a file", 3000, |says| says.contains("the end")).await?;
        self.wait(400).await;
        self.picture("m1-colours")?;
        self.run_in_it("clear; echo \"found $(env | grep -c ^CLAUDECODE=), notes at $TATL_HOME\"")?;
        self.says("it has nothing of what started this program, and notes of its own", 3000, |says| {
            says.contains("found 0, notes at") && says.contains("check-saves")
        })
        .await?;

        self.run_in_it("clear; cat -v")?;
        self.wait(400).await;
        self.keys("escape")?;
        self.wait(150).await;
        self.keys("a enter")?;
        self.says("escape gets to the program", 2000, |says| says.contains("^[a")).await?;
        self.keys("ctrl-c")?;
        self.wait(400).await;
        self.run_in_it("clear; sleep 100")?;
        self.wait(400).await;
        self.keys("ctrl-c")?;
        self.wait(400).await;
        self.run_in_it("echo free")?;
        self.says("Ctrl+C stops one", 2000, |says| says.matches("free").count() == 2).await?;

        self.ask(|desk, cx| desk.open(Screen::Moods, None, cx))?;
        self.wait(700).await;
        let at = self.where_is(Screen::Terminal)?;
        self.click((at.x + at.w / 2.0, at.y + at.h - 40.0)).await;
        let (columns, lines) = self.terminal(|terminal, _| terminal.size())?;
        self.run_in_it("clear; stty size")?;
        self.says(&format!("the shell knows it is {columns} by {lines} now"), 3000, |says| says.contains(&format!("{lines} {columns}"))).await?;

        self.run_in_it("clear")?;
        let pane = self.ask(|desk, _| desk.panes().iter().find(|(_, screen, _)| *screen == Some(Screen::Terminal)).map(|pane| pane.0))?.unwrap_or_default();
        for nth in 1..=8 {
            self.ask(|desk, cx| desk.expand(pane, cx))?;
            self.wait(450).await;
            self.run_in_it(&format!("echo {nth}"))?;
            self.wait(150).await;
        }
        let says = self.terminal(|terminal, _| terminal.says())?;
        let heard = (1..=8).filter(|nth| says.lines().any(|line| line == nth.to_string())).count();
        self.tell(&format!("of 8 things typed right after a new size it heard {heard} whole"), heard == 8);

        self.run_in_it("clear; echo pick me")?;
        self.says("cleared", 3000, |says| says.starts_with("pick me")).await?;
        let (from, to) = self.terminal(|terminal, _| (terminal.cell(0, 0), terminal.cell(3, 0)))?;
        self.wait(100).await;
        self.drag((from.0 - 3.0, from.1), (to.0 + 3.0, to.1)).await;
        self.release((to.0 + 3.0, to.1)).await;
        let chosen = self.terminal(|terminal, _| terminal.chosen())?;
        self.tell(&format!("dragging over it chooses {chosen:?}"), chosen.as_deref() == Some("pick"));
        self.picture("m2-chosen")?;
        let word = self.terminal(|terminal, _| terminal.cell(5, 0))?;
        for does in [Mouse::Press, Mouse::Release, Mouse::Press, Mouse::Release] {
            play::order(Order::Mouse(does, word.0, word.1));
        }
        self.wait(200).await;
        let chosen = self.terminal(|terminal, _| terminal.chosen())?;
        self.tell(&format!("a double press chooses a word: {chosen:?}"), chosen.as_deref() == Some("me"));

        #[cfg(feature = "pictures")]
        {
            let window = self.cx.update(|window, _| crate::handle_of(window))??;
            let carried = by_hand::file(&note)?;
            let middle = (at.x + at.w / 4.0, at.y + at.h / 2.0);
            let moods = self.where_is(Screen::Moods)?;
            let refused = !by_hand::go(Step::Enter, &carried, window, (moods.x + moods.w / 2.0, moods.y + 200.0))?;
            self.tell("the pane beside it takes no files", refused);
            self.terminal(|terminal, cx| terminal.put("clear; cat ", cx))?;
            let takes = by_hand::go(Step::Over, &carried, window, middle)?;
            self.wait(400).await;
            self.picture("m3-carried-over")?;
            by_hand::go(Step::Drop, &carried, window, middle)?;
            let typed = format!("\"{}\" ", note.to_string_lossy().replace('\\', "/"));
            self.says("a file dropped on it types its path, in quotes", 2000, |says| {
                says.replace('\n', "").contains(typed.trim())
            })
            .await?;
            self.tell("the mouse showed it would", takes);
            self.wait(400).await;
            self.picture("m4-dropped")?;
            self.keys("enter")?;
            self.says("and the shell can find it", 2000, |says| says.starts_with("found by its path")).await?;
            self.terminal(|terminal, cx| terminal.put("clear; ls -l ", cx))?;
            let carried = by_hand::bytes("a lake.png", &std::fs::read(shots().join("m1-colours.png"))?)?;
            for step in [Step::Enter, Step::Over, Step::Drop] {
                by_hand::go(step, &carried, window, middle)?;
            }
            self.says("a picture that wasn't a file has a path too", 3000, |says| says.replace('\n', "").contains("dropped/a lake.png\"")).await?;
            self.keys("enter")?;
            self.says("and is there", 2000, |says| says.starts_with("-rw")).await?;
        }

        self.run_in_it("clear; seq 1 400")?;
        self.says("it scrolls along", 3000, |says| says.contains("\n400")).await?;
        self.terminal(|terminal, cx| terminal.scroll(alacritty_terminal::grid::Scroll::Delta(50), cx))?;
        self.wait(50).await;
        self.picture("m5-scrolling")?;
        self.wait(300).await;
        let scrolled = self.terminal(|terminal, _| terminal.scrolled())?;
        self.keys("a")?;
        let after = self.terminal(|terminal, _| terminal.scrolled())?;
        self.tell(&format!("it scrolls back by {scrolled}, and typing goes to the end"), scrolled == 50 && after == 0);
        self.keys("backspace")?;
        self.ask(|desk, _| desk.frames())?;
        let began = std::time::Instant::now();
        self.run_in_it("clear; cat many")?;
        self.says("a flood of lines gets through", 20_000, |says| says.contains("\n300000")).await?;
        let (frames, took) = (self.ask(|desk, _| desk.frames().0)?, began.elapsed().as_secs_f32());
        eprintln!("[test] 300000 lines took {took:.1} s, and the window drew {:.0} times a second", frames as f32 / took);

        for (theme, name) in [("tokyo-night", "m6-tokyo-night"), ("catppuccin-latte", "m7-latte"), ("white", "m8-white")] {
            self.ask(|desk, cx| desk.choose_theme(None, Some(theme), cx))?;
            self.run_in_it("clear; cat show")?;
            self.dressed(name).await?;
        }
        self.ask(|desk, cx| desk.make_of(Made::Terminal, cx))?;
        self.ask(|desk, cx| desk.choose_theme(None, Some("gruvbox"), cx))?;
        self.dressed("m9-terminal-look").await?;
        self.ask(|desk, _| desk.frames())?;
        self.wait(6000).await;
        let frames = self.ask(|desk, _| desk.frames().0)?;
        self.tell(&format!("left alone for six seconds, it drew {frames} times"), frames < 4);

        for (how, does) in [("exit closes its pane", "exit"), ("Alt+W ends the shell and what runs in it", "sleep 1000")] {
            let pid = self.terminal(|terminal, _| terminal.pid())?.context("it isn't running")?;
            self.run_in_it(does)?;
            self.wait(300).await;
            if does != "exit" {
                self.keys("alt-w")?;
            }
            self.until(how, 3000, |desk| desk.panes().iter().all(|(_, screen, _)| *screen != Some(Screen::Terminal))).await?;
            self.wait(700).await;
            let listed = Command::new("tasklist").args(["/NH", "/FI", &format!("PID eq {pid}")]).output()?;
            self.tell("and nothing of it is left", !String::from_utf8_lossy(&listed.stdout).contains(&pid.to_string()));
            if does == "exit" {
                self.ask(|desk, cx| desk.open(Screen::Terminal, None, cx))?;
                self.wait(60).await;
                self.says("another one opens", 8000, |says| says.contains('$')).await?;
            }
        }
        Ok(())
    }

    async fn looks(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(1200).await;
        let outside = |desk: &Desk| desk.bars_are_outside() == (1.0, 1.0);
        let floating = |desk: &Desk| desk.bars_are_outside() == (0.0, 0.0);
        self.now("the bars float at first", floating)?;
        let w = f32::from(self.cx.update(|window, _| window.viewport_size())?.width);
        let key = (w - 159.0, 30.0);
        play::order(Order::Mouse(Mouse::Press, key.0, key.1));
        play::order(Order::Mouse(Mouse::Release, key.0, key.1));
        self.wait(70).await;
        self.picture("l1-on-its-way")?;
        self.until("the key in the bar puts them outside", 1000, outside).await?;
        self.picture("l2-home-outside")?;
        self.until("and that is kept", 1000, |desk| desk.is_kept() && desk.settings.bars_outside).await?;

        for screen in [Screen::Moods, Screen::Habits, Screen::Monitor] {
            self.ask(|desk, cx| desk.open(screen, None, cx))?;
            self.wait(560).await;
        }
        self.ask(|desk, cx| {
            desk.scroll_last(40.0);
            cx.notify();
        })?;
        self.wait(60).await;
        self.picture("l3-panes-outside")?;
        let before = self.ask(|desk, _| desk.arrangement())?;
        self.ask(|desk, cx| desk.change_look(cx))?;
        self.until("back to floating", 2000, floating).await?;
        self.wait(120).await;
        self.picture("l4-panes-floating")?;
        let after = self.ask(|desk, _| desk.arrangement())?;
        self.tell("nothing in the panes moved, scrolling too", before == after);
        self.ask(|desk, cx| {
            desk.change_look(cx);
            desk.change_look(cx);
        })?;
        self.wait(600).await;
        self.now("pressed twice at once it is as it was", |desk| floating(desk) && desk.is_kept() && !desk.settings.bars_outside)?;
        self.ask(|desk, cx| desk.change_look(cx))?;
        self.until("and outside again", 2000, outside).await?;

        self.click((30.0, 25.0)).await;
        self.now("the bomb key goes to Home", Desk::is_at_home)?;
        self.click((74.0, 25.0)).await;
        self.now("the panes' key goes back to them", |desk| !desk.is_at_home())?;
        let mut right = true;
        for (x, drags) in [(28.0, false), (74.0, false), (120.0, false), (w - 155.0, false), (300.0, true), (w / 2.0, true)] {
            play::order(Order::Mouse(Mouse::Move, x, 25.0));
            self.wait(60).await;
            let does = self.cx.update(|_, _| ()).map(|()| play::drags_window(x, 25.0))?;
            if does != Some(drags) {
                eprintln!("[test] at {x} the bar gives {does:?}");
                right = false;
            }
        }
        self.tell("the bar drags the window, its keys don't", right);

        self.ask(|desk, cx| desk.play(GAME, cx))?;
        let mut seen = false;
        for _ in 0..400 {
            let (bar, _) = self.ask(|desk, _| desk.bars_are_outside())?;
            if bar > 0.0 && bar < 1.0 {
                self.wait(40).await;
                self.picture("l5-into-a-game")?;
                seen = true;
                break;
            }
            self.wait(10).await;
        }
        self.tell("a game sends the outside bar away smoothly", seen);
        self.until("the game opened", 8000, Desk::is_in_game).await?;
        self.until("with its bar away", 1000, |desk| desk.bar_is_away() && desk.bars_are_outside().0 == 0.0).await?;
        self.picture("l6-in-the-game")?;
        self.touch_top().await?;
        self.now("over a game the bar floats", |desk| desk.bars_are_outside().0 == 0.0)?;
        self.picture("l7-over-the-game")?;
        self.ask(|desk, cx| desk.back(true, cx))?;
        self.wait(70).await;
        self.picture("l8-out-of-the-game")?;
        self.until("closing it puts the bar back outside", 1500, |desk| outside(desk) && desk.bar_is_out() && desk.is_home()).await?;
        self.wait(60).await;
        self.picture("l9-back")?;
        let last = self.ask(|desk, _| desk.arrangement())?;
        self.tell("with the panes as they were", before == last);
        Ok(())
    }

    async fn home(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(700).await;
        let first = self.ask(|desk, _| desk.things())?;
        self.picture("h0-home")?;
        let near = |a: (f32, f32), b: (f32, f32), by: f32| (a.0 - b.0).hypot(a.1 - b.1) <= by;
        let is_art = |name: &'static str| move |what: &What| matches!(what, What::Picture(look) if look.source == Source::art(name));

        let (.., poster) = self.thing(is_art("art-poster"))?;
        self.drag_on_home((poster.x, poster.y), (poster.x + 80.0, poster.y)).await;
        let same = self.ask(|desk, _| desk.things())? == first;
        self.tell("nothing moves until Arrange is pressed", same);
        self.ask(|desk, _| desk.panes().len()).map(|open| self.tell("and a picture opens nothing", open == 0))?;

        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.wait(400).await;
        self.drag_on_home((poster.x, poster.y), (poster.x + 80.0, poster.y + 90.0)).await;
        let (id, _, moved) = self.thing(is_art("art-poster"))?;
        let by = (moved.x - poster.x, moved.y - poster.y);
        self.tell(&format!("a picture goes where it is dragged, by {by:.1?}"), near((moved.x, moved.y), (poster.x + 80.0, poster.y + 90.0), 9.0));
        let picked = self.ask(|desk, _| desk.picked())?;
        self.tell("and is picked", picked == [id]);
        self.picture("h1-moved")?;

        let (.., lake) = self.thing(is_art("art-lake"))?;
        self.click(Desk::in_window((lake.x, lake.y))).await;
        let (from, across) = (lake.point(1.0, 1.0), lake.point(-1.0, -1.0));
        self.drag_on_home(from, (from.0 + 40.0, from.1 + 50.0)).await;
        let (.., bigger) = self.thing(is_art("art-lake"))?;
        self.tell("a corner makes it bigger", bigger.w > lake.w + 25.0 && (bigger.w / bigger.h - lake.w / lake.h).abs() < 0.001);
        self.tell("the corner across stays put", near(bigger.point(-1.0, -1.0), across, 0.6));
        let to = bigger.point(0.7, -1.2);
        self.drag_on_home(bigger.turner(false), to).await;
        let (.., turned) = self.thing(is_art("art-lake"))?;
        self.tell(&format!("its handle turns it, {:.0} to {:.0} degrees", bigger.turn, turned.turn), turned.turn > bigger.turn + 10.0);
        self.until("it is drawn again", 1500, Desk::is_drawn).await?;
        self.picture("h2-bigger-and-turned")?;

        let is_weather = |what: &What| matches!(what, What::Widget(widget) if widget.screen == Screen::Weather);
        let (.., weather) = self.thing(is_weather)?;
        self.click(Desk::in_window((weather.x, weather.y))).await;
        let from = weather.point(1.0, 1.0);
        self.drag_on_home(from, (from.0 + 12.0, from.1 - 9.0)).await;
        let (.., now) = self.thing(is_weather)?;
        self.tell("a widget only has its own sizes", near((now.w, now.h), (weather.w, weather.h), 1.0));

        for wide in [240, 800] {
            let (drawn, turned) = self.ask(|desk, _| desk.time_a_picture(wide))??;
            self.tell(&format!("a picture {wide} wide is drawn in {drawn:.0} ms and turned in {turned:.0} ms"), turned < 100.0);
        }

        let file = shots().join("../target/check-saves/a-photo.png");
        test_photo().save(&file)?;
        let broken = shots().join("../target/check-saves/not-a-photo.png");
        std::fs::write(&broken, "hello")?;
        let is_own = |what: &What| matches!(what, What::Picture(look) if matches!(look.source, Source::File(_)));
        let look = |what: What| if let What::Picture(look) = what { Some(look) } else { None };
        #[cfg(feature = "pictures")]
        {
            let window = self.cx.update(|window, _| crate::handle_of(window))??;
            let carried = by_hand::file(&file)?;
            let at = Desk::in_window((620.0, 300.0));
            let takes = by_hand::go(Step::Enter, &carried, window, (200.0, 300.0))? && by_hand::go(Step::Over, &carried, window, at)?;
            self.tell("a file from a folder can be dropped on Home", takes);
            self.wait(400).await;
            self.picture("h3a-carried-over")?;
            by_hand::go(Step::Leave, &carried, window, at)?;
            self.wait(400).await;
            self.now("carried away again, nothing came of it", |desk| desk.things().len() == first.len() && !desk.is_carrying())?;
            for step in [Step::Enter, Step::Over, Step::Drop] {
                by_hand::go(step, &carried, window, at)?;
            }
            let count = first.len() + 1;
            self.until("a dropped photo is on Home", 3000, |desk| desk.things().len() == count).await?;
            let (.., landed) = self.thing(|what| matches!(what, What::Picture(look) if matches!(look.source, Source::File(_))))?;
            self.tell("right where it was dropped", near((landed.x, landed.y), (620.0, 300.0), 1.5));
            let own = |desk: &Desk| {
                let mut things = desk.things().into_iter().rev();
                let source = things.find_map(|(_, what, _)| if let What::Picture(look) = what { matches!(look.source, Source::File(_)).then_some(look.source) } else { None });
                source.and_then(|source| desk.path_of(&source))
            };
            let same = |path: Option<PathBuf>, file: &Path| path.is_some_and(|path| path.canonicalize().ok() == file.canonicalize().ok());
            let is = self.ask(|desk, _| own(desk))?;
            self.tell(&format!("it knows the file it came from: {is:?}"), same(is, &file));
            let moved = file.with_file_name("moved.png");
            std::fs::rename(&file, &moved)?;
            let is = self.ask(|desk, _| own(desk))?;
            self.tell(&format!("when that is gone there is our copy: {is:?}"), is.is_some_and(|path| path.is_file()));
            std::fs::rename(&moved, &file)?;
            let carried = by_hand::file(&broken)?;
            for step in [Step::Enter, Step::Drop] {
                by_hand::go(step, &carried, window, at)?;
            }
            self.wait(500).await;
            self.now("a file that isn't a picture is left out", |desk| desk.things().len() == count)?;
            self.picture("h3-photo-and-a-note")?;

            // As a browser gives it: bytes, no file. The second is of a kind only Windows opens.
            let png = std::fs::read(&file)?;
            let drawing = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100"><circle cx="50" cy="50" r="48" fill="#7FB7A3"/>
                <path d="M50 74 L28 50 a13 13 0 0 1 22-12 a13 13 0 0 1 22 12z" fill="#FFF6E4"/></svg>"##;
            for (name, bytes, is_bare) in [
                ("a picture from a web page", png, false),
                ("one of a kind only Windows opens", test_tiff(), false),
                ("a sticker someone drew (SVG)", drawing.to_vec(), true),
            ] {
                let before = self.ask(|desk, _| desk.things().len())?;
                let carried = by_hand::bytes(name, &bytes)?;
                let at = Desk::in_window((400.0, 420.0));
                for step in [Step::Enter, Step::Over, Step::Drop] {
                    by_hand::go(step, &carried, window, at)?;
                }
                self.until(&format!("{name} can be dropped too"), 3000, |desk| desk.things().len() == before + 1).await?;
                self.until("and is drawn", 1500, Desk::is_drawn).await?;
                let path = self.ask(|desk, _| own(desk))?;
                let is_kept = path.as_ref().is_some_and(|path| path.is_file() && path.extension().is_some() && path.parent().is_some_and(|folder| folder.ends_with("dropped")));
                self.tell(&format!("and is a file now: {path:?}"), is_kept);
                let (_, what, _) = self.thing(is_own)?;
                self.tell(if is_bare { "with no frame" } else { "with a frame" }, look(what).is_some_and(|look| look.style.frame.is_none() == is_bare));
                if is_bare {
                    self.picture("h3b-a-sticker")?;
                }
                self.keys("delete")?;
                self.wait(400).await;
            }
            let mine = Style { frame: Some(4), border: 5.0, cut: Cut::Soft, tape: None };
            let wanted = mine.clone();
            self.ask(|desk, cx| desk.comes_in(wanted, cx))?;
            for step in [Step::Enter, Step::Over, Step::Drop] {
                by_hand::go(step, &by_hand::file(&file)?, window, Desk::in_window((400.0, 420.0)))?;
            }
            self.wait(700).await;
            let (_, what, _) = self.thing(is_own)?;
            self.tell("new pictures come in the way that is chosen", look(what).is_some_and(|look| look.style == mine));
            self.picture("h3c-comes-in-my-way")?;
            self.keys("delete")?;
            self.wait(400).await;

            self.ask(|desk, cx| desk.open(Screen::Habits, None, cx))?;
            self.wait(560).await;
            let refused = !by_hand::go(Step::Enter, &carried, window, at)? && !by_hand::go(Step::Drop, &carried, window, at)?;
            self.tell("over an open pane it is refused", refused);
            let habits = self.where_is(Screen::Habits)?;
            self.click((habits.x + habits.w - 23.0, habits.y + 24.0)).await;
            self.ask(|desk, cx| desk.arrange_home(true, cx))?;
            self.wait(500).await;
        }
        #[cfg(not(feature = "pictures"))]
        {
            let (file, count) = (file.clone(), first.len() + 1);
            self.ask(|desk, cx| desk.put_on_home(file, (620.0, 300.0), cx))?;
            self.until("a photo is put on Home", 3000, |desk| desk.things().len() == count).await?;
            self.wait(500).await;
        }
        let (_, what, photo) = self.thing(is_own)?;
        self.tell("in a frame", look(what).is_some_and(|look| look.style.frame == Some(0) && (look.shape - 1.5).abs() < 0.01));
        let at = Desk::in_window((photo.x, photo.y));
        play::order(Order::Mouse(Mouse::Press, at.0, at.1));
        play::order(Order::Mouse(Mouse::Release, at.0, at.1));
        play::order(Order::Mouse(Mouse::Press, at.0, at.1));
        play::order(Order::Mouse(Mouse::Release, at.0, at.1));
        self.wait(300).await;
        self.keys("o u r space c a b i n backspace backspace i n")?;
        self.wait(700).await;
        let (_, what, lipped) = self.thing(is_own)?;
        let below = look(what).map(|look| look.below);
        self.tell(&format!("a double press writes under it: {below:?}"), below.as_deref() == Some("our cabin"));
        self.tell("only the frame grew", (lipped.w - photo.w).abs() < 0.5 && lipped.h > photo.h + 20.0);
        self.picture("h4-words-below")?;
        self.keys("enter")?;
        self.now("enter ends it", |desk| !desk.is_writing())?;
        self.click(Desk::in_window(lipped.point(0.0, -1.0))).await;
        self.keys("j u l y space & space < a >")?;
        self.wait(500).await;
        self.keys("shift-left shift-left shift-left")?;
        self.wait(100).await;
        self.picture("h5-words-above")?;
        self.keys("escape")?;
        let own = |check: &mut Self| -> anyhow::Result<(Look, Spot)> {
            let (_, what, spot) = check.thing(is_own)?;
            Ok((look(what).ok_or_else(|| anyhow::anyhow!("not a picture"))?, spot))
        };
        let (now, spot) = own(self)?;
        self.tell(&format!("the key on an edge writes there: {:?}", now.above), now.above == "july & <a>");
        self.click(Desk::in_window(now.from_card(spot, (now.size().0 / 2.0, now.line(Side::Below))))).await;
        self.now("a press on words opens them", Desk::is_writing)?;
        self.keys("end s")?;
        self.click(Desk::in_window((spot.x, spot.y))).await;
        let (now, _) = own(self)?;
        self.tell(&format!("and they can be changed: {:?}", now.below), now.below == "our cabins");

        let photo_wide = |look: &Look, spot: Spot| look.photo().0 * spot.w / look.size().0;
        let was = own(self)?;
        let tools = self.ask(|desk, _| (desk.slider(0, 12.0 / 44.0), desk.slider(0, 3.0 / 44.0), desk.tools_line()))?;
        self.drag((tools.0, tools.2), (tools.1, tools.2)).await;
        self.release((tools.1, tools.2)).await;
        let now = own(self)?;
        let same = (photo_wide(&was.0, was.1) - photo_wide(&now.0, now.1)).abs() < 0.5;
        self.tell(&format!("the border slides from {} to {}, the photo stays", was.0.style.border, now.0.style.border), now.0.style.border == 3.0 && same);
        self.until("it is drawn", 1500, Desk::is_drawn).await?;
        self.picture("h5a-a-thin-border")?;

        let tape = now.0.tape_on(now.1).unwrap_or_default();
        let corner = now.1.point(-0.8, -0.86);
        self.drag_on_home((tape.x, tape.y), corner).await;
        let now = own(self)?;
        let tape = now.0.tape_on(now.1).unwrap_or_default();
        self.tell("tape goes where it is dragged", near((tape.x, tape.y), corner, 2.0));
        let (from, to) = (tape.point(1.0, 0.0), (corner.0 + 60.0, corner.1 - 52.0));
        self.drag_on_home(from, to).await;
        let now = own(self)?;
        let tape = now.0.tape_on(now.1).unwrap_or_default();
        self.tell("its end can be pulled, long and round", near(tape.point(1.0, 0.0), to, 2.0));
        self.ask(|desk, cx| {
            desk.dress(cx, |style| {
                if let Some(tape) = &mut style.tape {
                    (tape.colour, tape.print) = (0xF2A7B5, Print::Dots);
                }
            });
        })?;
        self.wait(120).await;
        self.until("in another colour, with dots", 1500, Desk::is_drawn).await?;
        self.picture("h5b-my-tape")?;
        let own_tape = file.clone();
        self.ask(|desk, cx| desk.tape_with(own_tape, cx))?;
        self.wait(500).await;
        let (now, _) = own(self)?;
        self.tell("a picture can be the tape", now.style.tape.is_some_and(|tape| matches!(tape.print, Print::Own(_))));
        self.until("it is drawn", 1500, Desk::is_drawn).await?;
        self.picture("h5c-a-picture-as-tape")?;
        self.keys("delete")?;
        let (now, _) = own(self)?;
        self.tell("delete takes the tape, not the picture", now.style.tape.is_none());
        for (cut, border, name) in [(Cut::Soft, 8.0, "h5d-soft"), (Cut::Round, 16.0, "h5e-round")] {
            self.ask(|desk, cx| desk.dress(cx, |style| (style.cut, style.border, style.frame) = (cut, border, Some(6))))?;
            self.wait(120).await;
            self.until("another shape", 1500, Desk::is_drawn).await?;
            self.picture(name)?;
        }

        let (_, what, lake) = self.thing(is_art("art-lake"))?;
        let Some(words) = look(what) else { anyhow::bail!("not a picture") };
        self.click(Desk::in_window((lake.x, lake.y))).await;
        self.click(Desk::in_window(words.from_card(lake, (words.size().0 / 2.0, words.line(Side::Below))))).await;
        self.keys("end shift-left shift-left shift-left shift-left shift-left shift-left j u l y left left")?;
        self.wait(500).await;
        self.picture("h5f-typing-on-a-turned-one")?;
        self.keys("escape")?;
        let (_, what, _) = self.thing(is_art("art-lake"))?;
        let below = look(what).map(|look| look.below);
        self.tell(&format!("a turned one is written on too: {below:?}"), below.as_deref() == Some("lake day, july"));

        for (nth, name) in ["h6-shelf-widgets", "h7-shelf-pictures", "h7b-shelf-words", "h8-shelf-wallpaper"].into_iter().enumerate() {
            self.click(Desk::in_window((41.0, 41.0 + 58.0 * nth as f32))).await;
            self.picture(name)?;
        }
        self.click(Desk::in_window((41.0, 41.0 + 58.0 * 3.0))).await;
        self.now("the rail's keys open the shelf, and close it", |desk| !desk.shelf_is_out())?;
        self.picture("h8b-the-rail")?;
        self.ask(|desk, cx| desk.take_wallpaper("wall-sea", cx))?;
        self.wait(1100).await;
        self.ask(|desk, cx| desk.show_shelf(0, cx))?;
        self.wait(400).await;
        self.drag(Desk::in_window((132.0, 82.0)), Desk::in_window((930.0, 420.0))).await;
        self.picture("h8c-carried-off-the-shelf")?;
        self.release(Desk::in_window((930.0, 420.0))).await;
        self.now("the shelf is back after that", Desk::shelf_is_out)?;
        let carried = self.ask(|desk, _| desk.things())?.pop().filter(|(_, what, _)| matches!(what, What::Widget(widget) if widget.screen == Screen::ALL[0]));
        self.tell("a widget is carried off the shelf", carried.is_some_and(|(.., at)| near((at.x, at.y), (930.0, 420.0), 9.0)));
        self.picture("h9-new-wallpaper-and-widget")?;

        self.drag_on_home((4.0, 676.0), (760.0, 250.0)).await;
        let picked = self.ask(|desk, _| desk.picked())?.len();
        self.tell(&format!("a net picks several ({picked})"), picked >= 3);
        self.picture("h10-several")?;
        let before = self.ask(|desk, _| desk.things())?.len();
        self.keys("delete")?;
        self.wait(400).await;
        let left = self.ask(|desk, _| desk.things())?.len();
        self.tell("delete takes them off", left == before - picked);

        self.now("Home is saved as it is", Desk::is_saved)?;
        let steps = self.ask(|desk, cx| desk.undo_all(cx))?;
        self.wait(1200).await;
        let back = self.ask(|desk, _| desk.things())? == first;
        self.tell(&format!("undoing all {steps} steps gives the first Home back"), back);
        self.now("and that is saved", Desk::is_saved)?;
        self.until("drawn as it was", 1500, Desk::is_drawn).await?;
        self.picture("h11-undone")?;

        for screen in Screen::ALL {
            let Ok((.., at)) = self.thing(|what| matches!(what, What::Widget(widget) if widget.screen == screen)) else { continue };
            self.click(Desk::in_window((at.x, at.y + at.h * 0.4))).await;
            self.drag_on_home(at.point(1.0, 1.0), at.point(-1.0, -1.0)).await;
        }
        self.picture("h11b-smallest-widgets")?;
        self.ask(|desk, cx| desk.undo_all(cx))?;
        self.wait(500).await;

        self.keys("escape escape escape")?;
        self.now("escape ends arranging", |desk| !desk.is_arranging())?;
        self.wait(400).await;
        let is_poster = |what: &What| matches!(what, What::Picture(look) if look.source == Source::art("art-poster"));
        let (poster, ..) = self.thing(is_poster)?;
        self.ask(|desk, cx| desk.make_it_open(&[poster], Do::read("open notebook"), cx))?;
        self.wait(100).await;
        for (screen, name) in [(Screen::Notebook, "h12-notebook"), (Screen::Calendar, "h13-both")] {
            // A press on a picture opens what it is set to.
            if screen == Screen::Notebook {
                let (.., at) = self.thing(is_poster)?;
                self.click(Desk::in_window((at.x, at.y))).await;
            } else {
                self.ask(|desk, cx| desk.open(screen, None, cx))?;
                self.wait(560).await;
            }
            self.where_is(screen)?;
            self.picture(name)?;
        }
        let notebook = self.where_is(Screen::Notebook)?;
        self.click((notebook.x + notebook.w - 23.0, notebook.y + 24.0)).await;
        self.picture("h14-calendar")
    }

    // The real mouse is somewhere else, so Windows says at once that this one left. It says again that it is there, a little
    // further on each time, since the same place twice isn't heard.
    async fn hold(&mut self, at: (f32, f32), millis: u64) {
        for step in 0..=millis / 40 {
            play::order(Order::Mouse(Mouse::Move, at.0 - (step % 2) as f32 * 2.0, at.1));
            self.wait(40).await;
        }
    }

    async fn point(&mut self, at: (f32, f32)) {
        self.hold(at, 0).await;
    }

    async fn click_and_stay(&mut self, at: (f32, f32)) {
        self.hold(at, 200).await;
        play::order(Order::Mouse(Mouse::Press, at.0, at.1));
        play::order(Order::Mouse(Mouse::Release, at.0, at.1));
        self.hold(at, 700).await;
    }

    async fn row(&mut self) -> anyhow::Result<()> {
        let size = self.cx.update(|window, _| window.viewport_size())?;
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let [apps, book] = self.ask(|desk, _| [desk.dock_spot(0), desk.dock_spot(1)])?;
        self.point((w / 2.0, 300.0)).await;
        self.now("on Home the bar at the bottom is away", Desk::dock_is_away)?;
        self.picture("d0-away")?;
        self.hold((w / 2.0, h - 2.0), 60).await;
        self.picture("d1-coming")?;
        self.hold((w / 2.0, h - 2.0), 400).await;
        self.now("the bottom edge brings it", Desk::dock_is_out)?;
        self.hold(book, 240).await;
        self.picture("d2-under-the-mouse")?;
        self.click_and_stay(book).await;
        self.now("Notebook in it opens the notebook", |desk| desk.panes().iter().map(|(_, screen, _)| *screen).eq([Some(Screen::Notebook)]))?;
        self.now("it stays while the mouse is on it", Desk::dock_is_out)?;
        self.picture("d3-over-a-pane")?;
        self.point((w / 2.0, 300.0)).await;
        self.until("and goes when that leaves", 900, Desk::dock_is_away).await?;
        self.hold((60.0, h - 2.0), 80).await;
        self.point((w / 2.0, 300.0)).await;
        self.until("left halfway it goes back", 900, Desk::dock_is_away).await?;
        play::order(Order::Mouse(Mouse::Press, w / 2.0, 300.0));
        play::order(Order::Mouse(Mouse::Drag, w / 2.0, h - 2.0));
        self.wait(300).await;
        self.now("something dragged there doesn't call it", Desk::dock_is_away)?;
        play::order(Order::Mouse(Mouse::Drag, w / 2.0, 300.0));
        play::order(Order::Mouse(Mouse::Release, w / 2.0, 300.0));
        self.wait(200).await;
        self.hold((60.0, h - 2.0), 500).await;
        self.now("the bottom edge brings it back", Desk::dock_is_out)?;
        self.click_and_stay(book).await;
        self.now("the one that is open isn't opened twice", |desk| desk.panes().len() == 1)?;
        self.click_and_stay(apps).await;
        self.now("Apps brings the menu, and the bar goes", |desk| desk.apps_are_out() && desk.dock_is_away() && desk.panes().len() == 1)?;
        self.keys("escape")?;
        self.until("escape puts it away", 1500, Desk::apps_are_away).await?;
        self.point((w / 2.0, 300.0)).await;
        self.wait(400).await;
        self.keys("alt-w")?;
        self.until("it is back on Home", 1000, |desk| desk.is_at_home() && desk.dock_is_away()).await?;
        self.keys("alt-m")?;
        self.until("its key brings it", 900, Desk::dock_is_out).await?;
        self.wait(700).await;
        self.now("and it stays, wherever the mouse is", Desk::dock_is_out)?;
        self.keys("escape")?;
        self.until("escape puts it away", 900, Desk::dock_is_away).await?;
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.hold((w / 2.0, h - 2.0), 400).await;
        self.now("while arranging it leaves that place to the tools", Desk::dock_is_away)?;
        self.point((w / 2.0, 300.0)).await;
        self.ask(|desk, cx| desk.arrange_home(false, cx))?;
        self.wait(500).await;
        Ok(())
    }

    async fn sound_spot(&mut self, spot: SoundSpot, of: Option<&str>, along: f32) -> anyhow::Result<(f32, f32)> {
        self.wait(60).await;
        let at = self.ask(|desk, _| desk.sound_spot(spot, of, along))?;
        at.ok_or_else(|| anyhow::anyhow!("{spot:?} of {of:?} isn't shown"))
    }

    async fn sound_panel(&mut self) -> anyhow::Result<()> {
        let mark = self.sound_spot(SoundSpot::Mark, None, 0.5).await?;
        self.click(mark).await;
        self.now("the mark in the bar brings the sound panel out", Desk::volume_is_out)?;
        self.picture("s1-sound")?;
        let (from, to) = (self.sound_spot(SoundSpot::Track, None, 1.0).await?, self.sound_spot(SoundSpot::Track, None, 0.4).await?);
        self.drag(from, to).await;
        self.picture("s2-sliding")?;
        self.release(to).await;
        let main = |desk: &Desk| (desk.brain().state.chosen.number("volume"), desk.brain().state.chosen.word("mute").map(str::to_owned));
        self.until("the slider sets how loud everything is", 1000, |desk| main(desk).0 == Some(40.0)).await?;
        let mute = self.sound_spot(SoundSpot::Mute, None, 0.5).await?;
        self.click(mute).await;
        self.until("a press mutes it", 1000, |desk| main(desk).1.as_deref() == Some("on")).await?;
        self.picture("s3-muted")?;
        self.click(from).await;
        self.until("turned up, it can be heard again", 1000, |desk| main(desk) == (Some(100.0), Some("off".into()))).await?;
        for (notches, wanted) in [(-1.0, 95.0), (-3.0, 80.0), (9.0, 100.0)] {
            self.cx.update(|window, cx| {
                let delta = ScrollDelta::Lines(gpui::point(0.0, notches * 3.0));
                let wheel = ScrollEvent { position: gpui::point(px(mark.0), px(mark.1)), delta, ..Default::default() };
                window.dispatch_event(gpui::PlatformInput::Scroll(wheel), cx);
            })?;
            self.until(&format!("the wheel over the mark goes to {wanted}"), 1000, |desk| main(desk).0 == Some(wanted)).await?;
            self.wait(220).await;
            self.picture("s4-the-wheel")?;
        }
        let list = self.ask(|desk, _| desk.brain().state.list.iter().find(|thing| thing.id == "speakers").map(|thing| thing.choices().to_vec()))?;
        let speakers = list.unwrap_or_default();
        self.tell(&format!("{} speakers to choose from", speakers.len()), !speakers.is_empty());
        for one in [speakers.last(), speakers.first()].into_iter().flatten() {
            let at = self.sound_spot(SoundSpot::Speakers, Some(&one.id), 0.5).await?;
            self.click(at).await;
            self.until("a press chooses them", 1000, |desk| desk.brain().state.chosen.word("speakers") == Some(&one.id)).await?;
        }
        self.keys("escape")?;
        self.until("escape puts the panel away", 800, Desk::volume_is_away).await?;
        self.click(mark).await;
        self.now("and it comes again", Desk::volume_is_out)?;
        self.click(mark).await;
        self.now("the mark puts it away too", Desk::volume_is_away)?;
        self.click(mark).await;
        self.click(Desk::in_window((620.0, 420.0))).await;
        self.now("a press beside it does only that", |desk| desk.volume_is_away() && desk.panes().is_empty())?;
        Ok(())
    }

    // The panel over a game: its own row, and the mouse going from the bar to it.
    async fn sound_in_a_game(&mut self, picture: &str) -> anyhow::Result<()> {
        self.touch_top().await?;
        let mark = self.sound_spot(SoundSpot::Mark, None, 0.5).await?;
        self.click_and_stay(mark).await;
        self.now("the sound panel comes out over a game", Desk::volume_is_out)?;
        self.picture(picture)?;
        let track = self.sound_spot(SoundSpot::Track, Some(GAME), 1.0).await?;
        self.point((track.0, mark.1 + 24.0)).await;
        self.hold(track, 1000).await;
        self.now("it stays while the mouse is on it", |desk| desk.volume_is_out() && desk.bar_is_out())?;
        self.whose_mouse(true)?;
        self.click_and_stay(track).await;
        let own = |desk: &Desk| desk.brain().state.mixer.level(GAME).map(|level| (level.volume, level.is_muted));
        self.until("the game's own slider", 1000, |desk| own(desk) == Some((100.0, false))).await?;
        let mute = self.sound_spot(SoundSpot::Mute, Some(GAME), 0.5).await?;
        self.click_and_stay(mute).await;
        self.until("and its own mute", 1000, |desk| own(desk) == Some((100.0, true))).await?;
        self.now("which its page is told", |desk| desk.game_sound().0.is_some_and(|told| told.contains(r#""level":0.0,"#)))?;
        self.picture(&format!("{picture}-muted"))?;
        self.click_and_stay(mute).await;
        self.until("and undone", 1000, |desk| own(desk) == Some((100.0, false))).await?;
        self.point((300.0, 400.0)).await;
        self.until("the mouse back on the game puts panel and bar away", 2000, |desk| desk.volume_is_away() && desk.bar_is_away()).await?;
        self.whose_mouse(false)?;
        Ok(())
    }

    async fn panes(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(500).await;
        self.row().await?;
        self.sound_panel().await?;
        self.ask(|desk, cx| desk.open(Screen::Weather, None, cx))?;
        self.wait(520).await;
        self.now("the bar stays over a pane", Desk::bar_is_out)?;
        self.picture("p0-one-alone")?;
        for screen in [Screen::Moods, Screen::Habits, Screen::Calendar] {
            self.ask(|desk, cx| desk.open(screen, None, cx))?;
            if screen == Screen::Moods {
                self.wait(60).await;
                self.picture("p0-second-on-its-way")?;
            }
            self.wait(520).await;
        }
        let bar = |at: Rect| (at.x + 90.0, at.y + 24.0);
        let key = |at: Rect, from_right: f32| (at.x + at.w - 23.0 - 24.0 * from_right, at.y + 24.0);
        let middle = |at: Rect| (at.x + at.w / 2.0, at.y + at.h / 2.0);
        let near = |a: f32, b: f32| (a - b).abs() < 1.5;

        let old = self.where_is(Screen::Weather)?;
        let line = (old.x + old.w + 4.0, 300.0);
        self.drag(line, (line.0 + 60.0, 320.0)).await;
        self.picture("p1-a-line-held")?;
        self.release((line.0 + 60.0, 320.0)).await;
        let new = self.where_is(Screen::Weather)?;
        self.tell("a line between panes follows the mouse", near(new.w, old.w + 60.0));
        let line = (new.x + new.w + 4.0, 300.0);
        self.drag(line, (1200.0, 300.0)).await;
        self.release((1200.0, 300.0)).await;
        let (habits, calendar) = (self.where_is(Screen::Habits)?, self.where_is(Screen::Calendar)?);
        self.tell("and stops where a pane would get too small", near(habits.w + calendar.w, 520.0));
        let now = self.where_is(Screen::Weather)?;
        let line = (now.x + now.w + 4.0, 300.0);
        self.drag(line, (old.x + old.w + 4.0, 300.0)).await;
        self.release((old.x + old.w + 4.0, 300.0)).await;

        let (weather, moods) = (self.where_is(Screen::Weather)?, self.where_is(Screen::Moods)?);
        self.drag(bar(moods), middle(weather)).await;
        self.picture("p2-carried-onto-another")?;
        self.release(middle(weather)).await;
        let traded = self.where_is(Screen::Moods)? == weather && self.where_is(Screen::Weather)? == moods;
        self.tell("a pane dropped on another trades places with it", traded);

        let moods = self.where_is(Screen::Moods)?;
        let edge = (middle(moods).0, moods.y + moods.h - 40.0);
        let calendar = self.where_is(Screen::Calendar)?;
        self.drag(bar(calendar), edge).await;
        self.picture("p3-carried-to-an-edge")?;
        self.release(edge).await;
        let (moods, calendar) = (self.where_is(Screen::Moods)?, self.where_is(Screen::Calendar)?);
        self.tell("a pane dropped at an edge goes beside", near(moods.x, calendar.x) && near(moods.h, calendar.h) && calendar.y > moods.y);
        self.picture("p4-beside")?;

        let before = self.ask(|desk, _| desk.arrangement())?;
        self.drag(bar(calendar), (calendar.x + 30.0, calendar.y + 60.0)).await;
        self.release((calendar.x + 30.0, calendar.y + 60.0)).await;
        let after = self.ask(|desk, _| desk.arrangement())?;
        self.tell("dropped on itself, nothing changes", before == after);

        self.click(key(calendar, 1.0)).await;
        let size = self.cx.update(|window, _| window.viewport_size())?;
        let big = self.where_is(Screen::Calendar)?;
        self.tell("expand fills the space", near(big.w, f32::from(size.width) - 28.0) && near(big.h, f32::from(size.height) - 72.0));
        self.picture("p5-expanded")?;
        self.click(key(big, 1.0)).await;
        let back = self.where_is(Screen::Calendar)?;
        self.tell("and goes back", back == calendar);

        let weather = self.where_is(Screen::Weather)?;
        self.click(key(weather, 2.0)).await;
        self.picture("p6-split")?;
        let fresh = self.ask(|desk, _| desk.panes())?.into_iter().find(|(_, shown, _)| shown.is_none());
        self.tell("split opens a half to choose for", fresh.is_some());
        if let Some((id, _, at)) = fresh {
            // The middle itself is the gap between four of the choices.
            self.click((middle(at).0 - 56.0, middle(at).1 - 14.0)).await;
            let chosen = self.ask(|desk, _| desk.panes())?.into_iter().any(|(pane, shown, _)| pane == id && shown.is_some());
            self.tell("and the pick opens there", chosen);
            self.picture("p7-chosen")?;
        }
        let small = self.where_is(Screen::Weather)?;
        let count = self.ask(|desk, _| desk.panes().len())?;
        self.click(key(small, 2.0)).await;
        let still = self.ask(|desk, _| desk.panes().len())?;
        self.tell("a pane too small to split stays whole", count == still);

        for left in (0..count).rev() {
            let Some((.., at)) = self.ask(|desk, _| desk.panes())?.pop() else { break };
            self.click(key(at, 0.0)).await;
            let open = self.ask(|desk, _| desk.panes().len())?;
            if open != left {
                self.tell("the x closes a pane", false);
            }
        }
        self.wait(500).await;
        self.now("closing the last pane leaves Home, with the bar", Desk::bar_is_out)?;
        self.picture("p8-home-again")
    }

    async fn swap(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(1500).await;
        self.now("the bar stays on Home", Desk::bar_is_out)?;
        self.picture("1-home")?;
        for (screen, name) in [
            (Screen::Weather, "2-one"),
            (Screen::Moods, "3-two"),
            (Screen::Habits, "4-three"),
            (Screen::Monitor, "5-four"),
        ] {
            self.ask(|desk, cx| desk.open(screen, None, cx))?;
            self.wait(650).await;
            self.picture(name)?;
        }
        // There is nothing to scroll before it has measured.
        self.until("the monitor has something to show", 6000, |desk| desk.monitor().is_some()).await?;
        self.wait(100).await;
        self.ask(|desk, cx| {
            desk.scroll_last(60.0);
            cx.notify();
        })?;
        self.wait(100).await;
        let before = self.ask(|desk, _| desk.arrangement())?;
        self.tell("a pane is scrolled down", before.iter().any(|(_, _, scrolled)| *scrolled < -50.0));

        self.now("the bar stays over the panes", Desk::bar_is_out)?;
        self.ask(|desk, cx| desk.mouse_at((300.0, 14.0), cx))?;

        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("the game opened", 8000, Desk::is_in_game).await?;
        self.until("the bar made room at once, the mouse still on it", 200, Desk::bar_is_away).await?;
        self.now("a game has the bottom to itself", Desk::dock_is_away)?;
        self.whose_mouse(false)?;
        self.sound_in_a_game("s5-over-a-game").await?;
        self.touch_top().await?;
        self.whose_mouse(true)?;
        self.picture("6-over-the-game")?;
        self.until("the bar goes away from the game", 2000, Desk::bar_is_away).await?;
        self.whose_mouse(false)?;
        play::order(Order::Run("dispatchEvent(new PointerEvent('pointermove', { clientX: 300, clientY: 3 }))".into()));
        self.until("the mouse at the game's own top brings the bar too", 2000, Desk::bar_is_out).await?;
        self.wait(1000).await;
        self.now("the bar stays while the mouse is at the game's top", Desk::bar_is_out)?;
        self.ask(|desk, cx| desk.mouse_at((300.0, 300.0), cx))?;
        self.until("and it goes again", 2000, Desk::bar_is_away).await?;
        self.ask(|desk, _| desk.paces.clear())?;
        self.wait(5_000).await;
        eprintln!("[test] the bar slides over and over:");
        for _ in 0..3 {
            play::order(Order::TouchTop);
            self.wait(1500).await;
        }
        play::order(Order::Picture(shots().join("7-the-game.png")));
        self.wait(700).await;
        let paces = self.ask(|desk, _| desk.paces.len())?;
        self.tell(&format!("{paces} readings of the game's speed"), paces >= 4);

        play::order(Order::PressBack);
        self.until("F10 inside the game brought the games back", 2000, |desk| desk.is_home() && desk.menu_is_out()).await?;
        let after = self.ask(|desk, _| desk.arrangement())?;
        self.tell("the panes are as they were left, scrolling too", before == after);
        self.wait(100).await;
        self.picture("8-back")?;

        let kept = self.ask(|desk, _| desk.has_game())?;
        self.tell("the game is still open behind", kept);
        self.ask(|desk, cx| desk.swap(cx))?;
        self.until("going back to the running game", 2000, Desk::is_in_game).await?;

        play::order(Order::Run("setTimeout(() => { for (;;); }, 0)".into()));
        self.wait(2500).await;
        play::order(Order::PressBack);
        self.until("F10 works while the game is frozen", 2000, Desk::is_home).await?;
        self.ask(|desk, cx| desk.swap(cx))?;
        self.until("back to the frozen game", 2000, Desk::is_in_game).await?;
        self.touch_top().await?;
        self.whose_mouse(true)?;
        self.ask(|desk, cx| desk.back(true, cx))?;
        self.until("ending a frozen game", 3000, |desk| desk.is_home() && !desk.has_game()).await?;
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("the game opens again afterwards", 8000, Desk::is_in_game).await?;
        self.ask(|desk, cx| desk.back(true, cx))?;
        self.until("and closes", 2000, Desk::is_home).await?;
        self.ask(|desk, cx| desk.show_games(false, cx))?;
        self.until("under the games", 1000, Desk::menu_is_away).await?;
        let last = self.ask(|desk, _| desk.arrangement())?;
        self.tell("the panes are still as they were left", before == last);

        self.ask(|desk, cx| desk.press_mark(cx))?;
        self.until("the bar stays, back on Home", 2000, Desk::bar_is_out).await?;
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("a game opened from Home", 8000, Desk::is_in_game).await?;
        self.until("sends the bar away", 3000, Desk::bar_is_away).await?;
        self.ask(|desk, cx| desk.press_mark(cx))?;
        self.until("the bomb mark ends the game", 2000, |desk| desk.is_home() && !desk.has_game()).await?;
        self.until("and the bar is back on Home", 2000, Desk::bar_is_out).await?;

        Ok(())
    }

    fn now(&mut self, what: &str, is_so: impl Fn(&Desk) -> bool) -> anyhow::Result<()> {
        let fine = self.ask(|desk, _| is_so(desk))?;
        self.tell(what, fine);
        Ok(())
    }

    async fn touch_top(&mut self) -> anyhow::Result<()> {
        play::order(Order::TouchTop);
        self.until("touching the top brings the bar out", 2000, Desk::bar_is_out).await
    }

    fn whose_mouse(&mut self, bar_has_it: bool) -> anyhow::Result<()> {
        let size = self.cx.update(|window, _| window.viewport_size())?;
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let rim = [(w / 2.0, 3.0), (3.0, h / 2.0), (w / 2.0, h - 3.0)];
        self.tell("the rim is Bombers'", rim.iter().all(|(x, y)| play::is_ours_at(*x, *y) == Some(true)));
        let rest = [(20.0, 30.0), (60.0, 30.0), (w - 30.0, 30.0), (w / 2.0, h / 2.0), (12.0, 60.0), (w - 12.0, h - 12.0)];
        self.tell(
            if bar_has_it { "with the mouse on the bar, the game doesn't get it" } else { "without the bar, the mouse is the game's" },
            rest.iter().all(|(x, y)| play::is_ours_at(*x, *y) == Some(bar_has_it)),
        );
        Ok(())
    }
}

// A picture for the test, wider than it is high.
// Everything a program can do with letters and colours.
fn a_show() -> String {
    let names = ["black", "red", "green", "yellow", "blue", "magenta", "cyan", "white"];
    let line = |start: u8| names.iter().enumerate().map(|(nth, name)| format!("\x1b[{}m{name:<9}\x1b[0m", start + nth as u8)).collect::<String>();
    let colours = [30, 90, 40, 100].map(line).join("\n");
    let fades: String = (0..72).map(|nth| format!("\x1b[48;2;{};90;{}m ", nth * 3, 255 - nth * 3)).collect();
    let cube: String = (16..88).map(|nth| format!("\x1b[48;5;{nth}m ")).collect();
    format!(
        "{colours}\n\n\x1b[1mbold\x1b[0m \x1b[1;34mbold blue\x1b[0m \x1b[3mslanted\x1b[0m \x1b[4munder\x1b[0m \x1b[21mtwice\x1b[0m \x1b[4:3mwavy\x1b[0m \
        \x1b[9mthrough\x1b[0m \x1b[2mdim\x1b[0m \x1b[7mturned\x1b[0m\n\
        ┌──────┬──────┐ ╔══════╗ ╭────╮ ░▒▓█▀▄▌▐ \x1b[44m ~ \x1b[34;42m\u{e0b0}\x1b[30m main \x1b[32;49m\u{e0b0}\x1b[0m \u{f07c} \u{e7a8}\n\
        │ left │ right│ ║ both ║ │soft│ ▁▂▃▄▅▆▇█\n\
        ├──────┼──────┤ ╚══════╝ ╰────╯ ⠋⠙⠹⠸ → ✓ ✗\n\
        └──────┴──────┘ 日本語 한국어 🎉👍 cafe\u{301} != => ->\n\
        {fades}\x1b[0m\n{cube}\x1b[0m\nthe end\n"
    )
}

fn test_photo() -> image::RgbImage {
    image::RgbImage::from_fn(1500, 1000, |x, y| {
        let hill = 620.0 + 130.0 * (x as f32 / 210.0).sin();
        let sun = (x as f32 - 1080.0).hypot(y as f32 - 300.0);
        image::Rgb(match () {
            () if y as f32 > hill + 120.0 => [62, 96, 74],
            () if y as f32 > hill => [104, 140, 98],
            () if sun < 130.0 => [250, 226, 170],
            () => [236, 178 + (y / 14) as u8, 140],
        })
    })
}

// A small one of a kind the `image` crate isn't built to open.
#[cfg(feature = "pictures")]
fn test_tiff() -> Vec<u8> {
    let (w, h) = (60u32, 40u32);
    let mut file = b"II*\0\x08\0\0\0".to_vec();
    let start = 8 + 2 + 9 * 12 + 4;
    let entries: [(u16, u16, u32, u32); 9] = [
        (256, 4, 1, w),
        (257, 4, 1, h),
        (258, 3, 1, 8),
        (259, 3, 1, 1),
        (262, 3, 1, 1),
        (273, 4, 1, start),
        (277, 3, 1, 1),
        (278, 4, 1, h),
        (279, 4, 1, w * h),
    ];
    file.extend((entries.len() as u16).to_le_bytes());
    for (tag, kind, many, value) in entries {
        file.extend(tag.to_le_bytes());
        file.extend(kind.to_le_bytes());
        file.extend(many.to_le_bytes());
        file.extend(value.to_le_bytes());
    }
    file.extend([0; 4]);
    file.extend((0..w * h).map(|nth| (nth % w * 4) as u8));
    file
}

fn shots() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/shots"))
}

// The smallest game there can be: white until A is pressed, and black from then on.
fn cartridge_of_ours() -> Vec<u8> {
    let mut game = vec![0u8; 0x8000];
    // On to where there is room.
    game[0x100..0x104].copy_from_slice(&[0x00, 0xC3, 0x50, 0x01]);
    game[0x134..0x13B].copy_from_slice(b"BOMBERS");
    game[0x14D] = game[0x134..=0x14C].iter().fold(0u8, |sum, byte| sum.wrapping_sub(*byte).wrapping_sub(1));
    let does = [
        0x3E, 0x10, 0xE0, 0x00, 0xF0, 0x00, 0xE6, 0x01, 0x28, 0x06, // Is A pressed?
        0x3E, 0x00, 0xE0, 0x47, 0x18, 0xF0, // No: every colour is white, and it asks again.
        0x3E, 0xFF, 0xE0, 0x47, 0x18, 0xFE, // Yes: every colour is black, for good.
    ];
    game[0x150..0x150 + does.len()].copy_from_slice(&does);
    game
}
