// The desk that Games opens on. Its page draws in a web view under the window, like Home in 3D. The games menu is on its computer's
// screen: the page has a picture of it on the glass, and once that fills the window the menu itself takes its place, dot for dot.

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use bombers_shared::sound::tell_page;
use bombers_shared::{GAMES, Sound, SoundKind};
use gpui::{KeyDownEvent, ScrollEvent};
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use serde::Deserialize;

use super::games::Looks;
use super::*;
use crate::play::Mouse;

const FADES: Duration = Duration::from_millis(380);
// Once the menu has been over it for this long nothing of it is needed under there.
const GOES_UNDER: Duration = Duration::from_millis(250);
const SOUND: &str = "games-desk";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Place {
    Desk,
    Computer,
    GameBoy,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "says", rename_all = "kebab-case")]
enum Says {
    Hello,
    // Its first true frame is there, or the one that was asked for.
    Drew,
    // Where the camera goes to.
    At { place: Place },
    // What the camera went to fills the window: the menu's picture, or the glass of a console.
    In { place: Place },
    // A cartridge is plugged in.
    Play { id: String },
    // Whether the mouse is on something that can be pressed.
    Over { on: bool },
    Leave,
    Rests { on: bool },
    Pace { words: String },
    Broke { why: String },
}

// From the menu back to the desk.
#[derive(Clone, Copy, PartialEq)]
enum Out {
    No,
    // As soon as the page listens.
    Wanted,
    // It was asked for a frame with the menu's picture over the whole window.
    Asked,
}

pub struct Table {
    // It is on this PC, and didn't stop.
    is_here: bool,
    // Games is open, at the desk or further in.
    pub(super) on: bool,
    // What was there before goes, and the desk is seen.
    pub(super) shows: Fade,
    asked: bool,
    // It lies over the other pages.
    raised: Option<bool>,
    hears: bool,
    drew: bool,
    out: Out,
    is_over: bool,
    // Where its camera is, or goes.
    is_at_desk: bool,
    covered: Option<bool>,
    // What the picture on the glass shows, and at which moment of the menu.
    looks: Option<Looks>,
    pictured_at: f32,
    picture: Option<Task<()>>,
    accent: Option<Rgba>,
    level: Option<String>,
    // Says that it takes too long.
    waits: Option<Task<()>>,
    pub rests: bool,
    pub paces: Vec<String>,
}

impl Table {
    pub(super) fn new(is_here: bool) -> Table {
        Table {
            is_here,
            on: false,
            shows: Fade::still(false, FADES),
            asked: false,
            raised: None,
            hears: false,
            drew: false,
            out: Out::No,
            is_over: false,
            is_at_desk: true,
            covered: None,
            looks: None,
            pictured_at: 0.0,
            picture: None,
            accent: None,
            level: None,
            waits: None,
            rests: false,
            paces: Vec::new(),
        }
    }

    // It listens, so what it is told isn't lost.
    pub(super) fn hears(&self) -> bool {
        self.hears
    }

    pub(super) fn is_here(&self) -> bool {
        self.is_here
    }

    // Its page listens, and has drawn itself.
    pub(super) fn is_ready(&self) -> bool {
        self.hears && self.drew
    }

    // It isn't on its way out of the menu.
    pub(super) fn out_is_free(&self) -> bool {
        self.is_here && self.out == Out::No
    }

    // It looks like what is there now, and has to be over the other pages before that goes.
    pub(super) fn show_at_once(&mut self) {
        (self.shows, self.is_at_desk, self.raised) = (Fade::still(true, FADES), false, Some(true));
        play::order(Order::RaiseTable(true));
    }

    pub(super) fn hide_at_once(&mut self) {
        self.shows = Fade::still(false, FADES);
    }

    // The menu's picture isn't on the glass any more.
    pub(super) fn forget_looks(&mut self) {
        self.looks = None;
    }

    pub(super) fn is_asked(&self) -> bool {
        self.asked
    }

    pub(super) fn is_leaving_the_menu(&self) -> bool {
        self.out != Out::No
    }

    pub(super) fn hides_all(&self) -> bool {
        self.shows.now() == 1.0
    }

    pub(super) fn sound(&self) -> Option<Sound> {
        (self.on && self.hears).then(|| Sound {
            id: SOUND.into(),
            name: "Games desk".into(),
            kind: SoundKind::App,
            section: Some(GAMES.into()),
            is_playing: false,
            has_music: false,
            song: None,
            can: Vec::new(),
        })
    }
}

fn say(words: &serde_json::Value) {
    play::order(Order::TellTable(words.to_string()));
}

fn hex(colour: Rgba) -> String {
    let [r, g, b] = [colour.r, colour.g, colour.b].map(|part| (part * 255.0).round() as u8);
    format!("#{r:02x}{g:02x}{b:02x}")
}

// As a page takes a picture that has no address.
pub(super) fn as_address(picture: &RgbaImage) -> anyhow::Result<String> {
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Sub).write_image(
        picture.as_raw(),
        picture.width(),
        picture.height(),
        ExtendedColorType::Rgba8,
    )?;
    Ok(format!("data:image/png;base64,{}", BASE64_STANDARD.encode(png)))
}

impl Desk {
    // Games has the window: its desk, or the menu. While the desk is being fetched Home or the panes stay.
    pub(super) fn is_at_games(&self) -> bool {
        self.menu.out.on || (self.table.on && self.table.drew && !self.ways.is_going_in())
    }

    // The desk itself has the mouse and the keys.
    pub(super) fn is_at_table(&self) -> bool {
        self.table.on && self.table.drew && !self.menu.out.on && !self.ways.is_on() && self.stage == Stage::Bombers
    }

    pub fn show_games(&mut self, on: bool, cx: &mut Context<Self>) {
        if on && !self.brain.state.lock.shows(GAMES) {
            return self.ask_for_games(Do::new("game"), cx);
        }
        if on && !self.table.on && !self.menu.out.on {
            self.put_panels_away(cx);
            self.hand = None;
            if self.is_arranging() {
                self.arrange_home(false, cx);
            }
            if self.table.is_here {
                self.set_menu(cx);
                self.begin_way_in();
                self.table.on = true;
                if !self.table.drew {
                    self.wait_for_table(cx);
                }
                self.say_sounds();
            } else {
                self.show_menu(true, cx);
            }
        } else if !on {
            self.leave_games_closed();
            self.end_table();
            self.show_menu(false, cx);
        }
        cx.notify();
    }

    // The next time Games opens on the desk again, wherever it was left.
    pub(super) fn end_table(&mut self) {
        self.end_way();
        if self.table.on {
            if self.menu.out.on {
                // Nobody saw it under the menu, so there is nothing to fade.
                self.table.shows = Fade::still(false, FADES);
            }
            (self.table.on, self.table.out, self.table.is_over, self.table.waits) = (false, Out::No, false, None);
            self.menu.let_go();
            self.say_sounds();
        }
    }

    // One step back: from the menu to the desk, and from the desk to where Games was opened.
    pub(super) fn step_out_of_games(&mut self, cx: &mut Context<Self>) {
        if !self.menu.out.on {
            return if self.is_at_table() { self.press_table("escape") } else { self.leave_games(cx) };
        }
        if !self.table.is_here {
            return self.show_games(false, cx);
        }
        if self.table.out == Out::No {
            // The picture that goes on the glass is of this very moment.
            self.menu.hold();
            self.table.on = true;
            self.table.out = Out::Wanted;
            self.wait_for_table(cx);
            self.say_sounds();
        }
        cx.notify();
    }

    // It was on its way out to the desk, and a game is asked for.
    pub(super) fn stay_in_menu(&mut self) {
        (self.table.out, self.table.picture, self.table.waits) = (Out::No, None, None);
        self.menu.let_go();
    }

    pub(super) fn wait_for_table(&mut self, cx: &mut Context<Self>) {
        self.table.waits = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(LONGEST_WAIT).await;
            _ = desk.update(cx, |desk, cx| desk.table_broke("it takes too long", cx));
        }));
    }

    // Before each frame: whether it is there, and what it has to know.
    pub(super) fn keep_table(&mut self, scale: f32, cx: &mut Context<Self>) {
        let has_no_game = self.stage == Stage::Bombers || self.consoles.is_on_the_way(&self.stage);
        let is_under = self.menu_hides() && self.table.out == Out::No && self.menu.is_over_for(GOES_UNDER);
        let (hides_desk, pages_are_covered) = (self.consoles.hides_desk(), self.pages_are_covered());
        let (is_saved, goes_in) = (self.is_all_hidden(), self.ways.is_going_in());
        let table = &mut self.table;
        // Under the menu it stays as it is: nobody sees it.
        if !(table.on && self.menu.out.on) {
            table.shows.go(table.on && table.drew && !goes_in && self.town.shows.now() == 0.0 && pages_are_covered);
        }
        let shown = has_no_game && !is_under && (table.on || table.shows.now() > 0.0);
        if shown != table.asked {
            table.asked = shown;
            play::order(Order::ShowTable(shown));
        }
        // While it only gets ready, what is there now isn't hidden by it.
        let raised = table.shows.on || table.shows.now() > 0.0;
        if table.raised != Some(raised) {
            table.raised = Some(raised);
            play::order(Order::RaiseTable(raised));
        }
        if !table.hears {
            return;
        }
        let covered = !shown || self.menu.out.on || is_saved || hides_desk || (goes_in && table.drew);
        if table.covered != Some(covered) {
            table.covered = Some(covered);
            say(&serde_json::json!({ "covered": covered }));
        }
        // Left from the menu, it is still at the computer.
        if covered && !table.on && !table.is_at_desk {
            table.is_at_desk = true;
            say(&serde_json::json!({ "go": "desk" }));
        }
        if self.dress.is_changing() || !self.table.on {
            return;
        }
        let accent = colours().accent;
        if self.table.accent != Some(accent) {
            self.table.accent = Some(accent);
            say(&serde_json::json!({ "colours": { "accent": hex(accent) } }));
        }
        // It is taken as it stands, so not while it still comes back from a game.
        if self.table.out == Out::Wanted && self.menu_leaves() == 1.0 {
            self.table.out = Out::Asked;
            self.hand_menu_over(scale, true, false, cx);
        } else if self.table.out == Out::No && self.ways.lets_menu_on() && !self.menu.out.on && self.menu.is_read() && self.table.looks != Some(self.menu_looks(scale)) {
            let fades = self.ways.menu_fades();
            self.hand_menu_over(scale, false, fades, cx);
        }
    }

    // The menu as it is now, for a glass.
    pub(super) fn take_menu_picture(&mut self, scale: f32) -> RgbaImage {
        self.table.looks = Some(self.menu_looks(scale));
        self.table.pictured_at = self.menu.time();
        self.picture_of_menu(scale)
    }

    // Drawing it is quick; making a file of it is done aside.
    fn hand_menu_over(&mut self, scale: f32, out: bool, fades: bool, cx: &mut Context<Self>) {
        let picture = self.take_menu_picture(scale);
        self.table.picture = Some(cx.spawn(async move |desk, cx| {
            let address = cx.background_spawn(async move { as_address(&picture) }).await;
            _ = desk.update(cx, |desk, cx| match address {
                Ok(address) if out => say(&serde_json::json!({ "screen": address, "out": true })),
                Ok(address) if fades => say(&serde_json::json!({ "screen": address, "fades": 450 })),
                Ok(address) => say(&serde_json::json!({ "screen": address })),
                Err(error) => desk.table_broke(&format!("the menu can't be handed over: {error}"), cx),
            });
        }));
    }

    pub(super) fn hear_table(&mut self, words: &str, cx: &mut Context<Self>) {
        let says = match serde_json::from_str(words) {
            Ok(says) => says,
            Err(error) => return eprintln!("the games desk said {words}: {error}"),
        };
        match says {
            Says::Hello => {
                let table = &mut self.table;
                (table.hears, table.is_at_desk, table.covered, table.looks, table.accent) = (true, true, None, None, None);
                self.consoles.forget_told();
                self.ways.page_is_new();
                self.views.page_is_new();
                self.say_sounds();
            }
            Says::Drew => {
                self.table.waits = None;
                self.table.drew = true;
                if self.table.out == Out::Asked {
                    self.table.is_at_desk = false;
                    // What is under it looks the same.
                    (self.table.out, self.table.shows) = (Out::No, Fade::still(true, FADES));
                    self.menu.out = Fade::still(false, super::games::OUT);
                    self.menu.let_go();
                }
                self.desk_takes_over();
                self.desk_has_game();
            }
            Says::At { place: Place::Computer | Place::GameBoy } => self.table.is_at_desk = false,
            // It turned round while the menu was already on its way here.
            Says::At { place: Place::Desk } => {
                self.table.is_at_desk = true;
                if self.table.on && self.menu.out.on && self.table.out == Out::No && self.stage == Stage::Bombers {
                    self.menu.out = Fade::still(false, super::games::OUT);
                }
            }
            Says::In { place: Place::GameBoy } => self.console_is_at_glass(),
            Says::In { .. } if self.ways.is_going_out() => self.desk_is_at_computer(),
            Says::In { .. } if self.is_at_table() => {
                self.table.is_over = false;
                self.menu.take_over_from(self.table.pictured_at);
            }
            Says::In { .. } => {}
            Says::Play { id } => self.plug_in(&id, cx),
            Says::Over { on } => self.table.is_over = on,
            Says::Leave if self.is_at_table() => self.leave_games(cx),
            Says::Leave => {}
            Says::Rests { on } => {
                self.table.rests = on;
                return;
            }
            Says::Pace { words } => {
                self.table.paces.push(words);
                return;
            }
            Says::Broke { why } => self.table_broke(&why, cx),
        }
        cx.notify();
    }

    // The menu is always there, so Games opens on that until Bombers is opened again.
    pub(super) fn table_broke(&mut self, why: &str, cx: &mut Context<Self>) {
        eprintln!("the games desk stopped: {why}");
        let (was_on, leaves) = (self.table.on, self.table.is_leaving_the_menu() || self.ways.is_going_out());
        self.end_way();
        self.table = Table::new(false);
        self.forget_the_desk();
        self.menu.let_go();
        play::order(Order::CloseTable);
        self.say_sounds();
        if leaves {
            self.show_menu(false, cx);
        } else if was_on && !self.menu.out.on {
            self.show_menu(true, cx);
        }
        cx.notify();
    }

    pub(super) fn table_wants_level(&mut self) {
        self.table.level = None;
        self.tell_table_level();
    }

    pub(super) fn tell_table_level(&mut self) {
        let Some(level) = self.brain.level(SOUND).filter(|_| self.table.hears) else { return };
        let told = tell_page(level, self.brain.state.mixer.speakers.as_deref());
        if self.table.level.as_ref() != Some(&told) {
            play::order(Order::RunTable(told.clone()));
            self.table.level = Some(told);
        }
    }

    fn press_table(&self, key: &str) {
        say(&serde_json::json!({ "key": key }));
    }

    // Whether the key was one of its own.
    pub(super) fn press_in_table(&mut self, press: &KeyDownEvent) -> bool {
        let held = press.keystroke.modifiers;
        if held.control || held.alt || held.platform {
            return false;
        }
        let key = match press.keystroke.key.as_str() {
            "space" => "enter",
            key @ ("enter" | "escape" | "left" | "right" | "up" | "down") => key,
            _ => return false,
        };
        if !press.is_held {
            self.press_table(key);
        }
        true
    }

    pub(super) fn draw_table(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("games-desk")
            .absolute()
            .inset_0()
            .occlude()
            .cursor(if self.table.is_over { CursorStyle::PointingHand } else { CursorStyle::Arrow })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, press: &MouseDownEvent, _, _| {
                    let at = inside(press.position);
                    play::order(Order::TableMouse(Mouse::Press, at.0, at.1));
                }),
            )
            .on_mouse_move(cx.listener(|desk, mouse: &MouseMoveEvent, _, _| {
                if desk.hand.is_none() {
                    let at = inside(mouse.position);
                    play::order(Order::TableMouse(Mouse::Move, at.0, at.1));
                }
            }))
            // Through the cartridges in the crate.
            .on_scroll(cx.listener(|_, wheel: &ScrollEvent, _, _| {
                let (at, turned) = (inside(wheel.position), wheel.delta.pixel_delta(px(16.0)));
                let by = -f32::from(if turned.x.abs() > turned.y.abs() { turned.x } else { turned.y });
                if by != 0.0 {
                    say(&serde_json::json!({ "mouse": "wheel", "x": at.0, "y": at.1, "by": by }));
                }
            }))
            .on_hover(cx.listener(|_, is_over: &bool, _, _| {
                if !is_over {
                    play::order(Order::TellTable(r#"{"mouse":"away"}"#.into()));
                }
            }))
            .into_any_element()
    }

    // ---- for the self-check ----

    pub fn has_table(&self) -> bool {
        self.table.is_here
    }

    pub fn table_is_there(&self) -> bool {
        self.is_at_table() && self.table.hides_all()
    }

    pub fn table_is_away(&self) -> bool {
        !self.table.on && self.table.shows.now() == 0.0
    }

    // Under a menu or a game its web view is hidden, and the page knows that nothing of it can be seen.
    pub fn table_is_hidden(&self) -> bool {
        !self.table.asked && self.table.covered == Some(true)
    }

    pub fn mouse_is_on_something(&self) -> bool {
        self.table.is_over
    }

    pub fn table_is_told_its_level(&self) -> bool {
        self.table.level.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_understands_the_page() {
        let hear = |words: &str| serde_json::from_str::<Says>(words).unwrap();
        assert!(matches!(hear(r#"{"says":"at","place":"computer"}"#), Says::At { place: Place::Computer }));
        assert!(matches!(hear(r#"{"says":"in","place":"game-boy"}"#), Says::In { place: Place::GameBoy }));
        assert!(matches!(hear(r#"{"says":"play","id":"a1"}"#), Says::Play { .. }));
        assert!(matches!(hear(r#"{"says":"over","on":true}"#), Says::Over { on: true }));
        assert!(matches!(hear(r#"{"says":"broke","why":"no"}"#), Says::Broke { .. }));
    }

    #[test]
    fn the_picture_it_gets_is_the_one_that_was_drawn() {
        let mut picture = RgbaImage::from_pixel(3, 2, image::Rgba([10, 20, 30, 255]));
        picture.put_pixel(2, 1, image::Rgba([200, 100, 50, 255]));
        let address = as_address(&picture).unwrap();
        let png = BASE64_STANDARD.decode(address.strip_prefix("data:image/png;base64,").unwrap()).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().to_rgba8(), picture);
        assert_eq!(hex(gpui::rgb(0xff8001)), "#ff8001");
    }
}
