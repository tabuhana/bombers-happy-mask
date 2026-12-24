// Home in 3D. Its page draws in a web view under the window. Here is what it is told, and what lies over it.

use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, Context, CursorStyle, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement,
    RenderImage, ScrollEvent, StatefulInteractiveElement, Styled, div, px,
};
use bombers_shared::Do;
use serde::Deserialize;

use super::{BAR_SLIDES, Desk, Fade, Hand, MARKER_MOVES, Stage, View, inside};
use crate::look::*;
use crate::play::{self, Mouse, Order};
use crate::screens::Screen;
use crate::tree::Rect;

// How much of the width stays the town's while panes are open beside it.
const BESIDE: f32 = 0.44;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    Desk,
    Television,
    RecordPlayer,
    Clock,
    Calendar,
}

enum Opens {
    Screen(Screen),
    Game,
    // What it is for isn't made yet.
    Nothing,
}

impl Part {
    fn name(self) -> &'static str {
        match self {
            Part::Desk => "Terminal",
            Part::Television => "Games",
            Part::RecordPlayer => "Music",
            Part::Clock => "Clock",
            Part::Calendar => "Calendar",
        }
    }

    fn opens(self) -> Opens {
        match self {
            Part::Desk => Opens::Screen(Screen::Terminal),
            Part::Television => Opens::Game,
            Part::Calendar => Opens::Screen(Screen::Calendar),
            Part::RecordPlayer | Part::Clock => Opens::Nothing,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "says", rename_all = "kebab-case")]
enum Says {
    Drew,
    // What is under the mouse, and the middle of its lower side.
    Over { part: Option<Part>, x: f32, y: f32 },
    Open { part: Part, x: f32, y: f32, w: f32, h: f32 },
    Rests { on: bool },
    Pace { words: String },
    Broke { why: String },
}

#[derive(Clone, PartialEq)]
struct Told {
    // How wide it is to the left of the panes.
    free: f32,
    // Nothing of it can be seen.
    covered: bool,
    ground: String,
}

pub struct Town {
    // It stopped, so Home is flat until it is asked for again.
    broke: bool,
    pub(super) shows: Fade,
    // The flat board, which stays until the town is there to take its place.
    pub(super) board: Fade,
    asked: bool,
    drew: bool,
    over: Option<(Part, (f32, f32))>,
    name: Fade,
    told: Option<Told>,
    ground: Option<(Arc<RenderImage>, String)>,
    pub rests: bool,
    pub paces: Vec<String>,
}

impl Town {
    pub(super) fn new(in_3d: bool) -> Town {
        Town {
            broke: false,
            shows: Fade::still(false, BAR_SLIDES),
            board: Fade::still(!in_3d, BAR_SLIDES),
            asked: false,
            drew: false,
            over: None,
            name: Fade::still(false, MARKER_MOVES),
            told: None,
            ground: None,
            rests: false,
            paces: Vec::new(),
        }
    }

    pub(super) fn is_moving(&self) -> bool {
        self.shows.is_moving() || self.board.is_moving() || self.name.is_moving()
    }
}

impl Desk {
    pub fn in_3d(&self) -> bool {
        self.settings.in_3d && !self.town.broke
    }

    pub fn change_view(&mut self, cx: &mut Context<Self>) {
        self.see_home(!self.in_3d(), cx);
    }

    // It goes there before the brain has heard of it.
    pub(super) fn see_home(&mut self, in_3d: bool, cx: &mut Context<Self>) {
        self.settings.in_3d = in_3d;
        self.home_is_seen(cx);
        self.choose_it(Do::new("view").with(if in_3d { "3d" } else { "flat" }), cx);
    }

    pub(super) fn home_is_seen(&mut self, cx: &mut Context<Self>) {
        self.town.broke = false;
        if self.in_3d() {
            self.arrange_home(false, cx);
        }
        self.arrange(false);
        cx.notify();
    }

    // The panes lie beside the town, so they leave it room.
    pub(super) fn beside_town(&self, all: Rect) -> Rect {
        if !self.in_3d() {
            return all;
        }
        let left = (all.w * BESIDE).round();
        Rect { x: all.x + left, w: all.w - left, ..all }
    }

    // Before each frame: whether it is there, and what it has to know.
    pub(super) fn keep_town(&mut self, cx: &mut Context<Self>) {
        let in_3d = self.in_3d();
        let wanted = in_3d && self.stage == Stage::Bombers;
        let town = &mut self.town;
        if wanted && !town.asked {
            town.asked = true;
            play::order(Order::ShowTown(true));
        }
        town.shows.go(wanted && town.drew);
        town.board.go(!in_3d || (town.board.on && !town.shows.on));
        if !wanted && town.asked && town.shows.now() == 0.0 {
            town.asked = false;
            play::order(Order::ShowTown(false));
        }
        if self.stage == Stage::Waiting && self.game_drew && self.town.shows.now() == 0.0 {
            self.leave(cx);
        }
        if !self.town.drew || !self.in_3d() {
            return;
        }
        let panes = self.view == View::Panes && self.tree.is_some();
        let settled = !self.panes.iter().any(|pane| pane.glide.is_moving());
        let told = Told {
            free: if panes { self.all().x } else { self.space.0 },
            covered: panes && self.expanded.is_some() && settled,
            ground: self.ground(),
        };
        if self.town.told.as_ref() != Some(&told) {
            let words = serde_json::json!({ "free": told.free, "covered": told.covered, "ground": told.ground });
            play::order(Order::TellTown(words.to_string()));
            self.town.told = Some(told);
        }
    }

    // The town stands in the wallpaper's own colour, quiet enough for what is on it.
    fn ground(&mut self) -> String {
        let wall = &self.home.ready.wall;
        if let Some((known, ground)) = &self.town.ground
            && Arc::ptr_eq(known, wall)
        {
            return ground.clone();
        }
        let ground = ground_of(wall.as_bytes(0).unwrap_or_default());
        self.town.ground = Some((wall.clone(), ground.clone()));
        ground
    }

    pub(super) fn hear_town(&mut self, words: &str, cx: &mut Context<Self>) {
        let says = match serde_json::from_str(words) {
            Ok(says) => says,
            Err(error) => return eprintln!("the town said {words}: {error}"),
        };
        match says {
            Says::Drew => self.town.drew = true,
            Says::Over { part: Some(part), x, y } => {
                self.town.over = Some((part, (x, y)));
                self.town.name.go(true);
            }
            // Its name fades where it was.
            Says::Over { part: None, .. } => self.town.name.go(false),
            Says::Open { part, x, y, w, h } => match part.opens() {
                Opens::Screen(screen) => self.open(screen, Some(Rect { x, y, w, h }), cx),
                Opens::Game => self.swap(cx),
                Opens::Nothing => {}
            },
            Says::Rests { on } => {
                self.town.rests = on;
                return;
            }
            Says::Pace { words } => {
                self.town.paces.push(words);
                return;
            }
            Says::Broke { why } => self.town_broke(&why, cx),
        }
        cx.notify();
    }

    // The flat Home is always there.
    pub(super) fn town_broke(&mut self, why: &str, cx: &mut Context<Self>) {
        eprintln!("Home in 3D stopped: {why}");
        self.town = Town { broke: true, ..Town::new(false) };
        play::order(Order::CloseTown);
        self.arrange(false);
        cx.notify();
    }

    fn take_town(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        self.hand = Some(Hand::Town);
        self.town.name.go(false);
        play::order(Order::TownMouse(Mouse::Press, at.0, at.1));
        cx.notify();
    }

    pub(super) fn draw_town(&self, cx: &mut Context<Self>) -> AnyElement {
        let on = self.town.over.filter(|_| self.town.name.on);
        let cursor = match (&self.hand, on) {
            (Some(Hand::Town), _) => CursorStyle::ClosedHand,
            (_, Some((part, _))) if !matches!(part.opens(), Opens::Nothing) => CursorStyle::PointingHand,
            _ => CursorStyle::Arrow,
        };
        div()
            .id("town")
            .absolute()
            .inset_0()
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, cx.listener(|desk, press: &MouseDownEvent, _, cx| desk.take_town(inside(press.position), cx)))
            .on_mouse_move(cx.listener(|desk, mouse: &MouseMoveEvent, _, _| {
                if desk.hand.is_none() {
                    let at = inside(mouse.position);
                    play::order(Order::TownMouse(Mouse::Move, at.0, at.1));
                }
            }))
            .on_scroll(cx.listener(|_, wheel: &ScrollEvent, window, _| {
                let by = f32::from(wheel.delta.pixel_delta(window.line_height()).y);
                play::order(Order::TellTown(format!(r#"{{"wheel":{by}}}"#)));
            }))
            .on_hover(cx.listener(|_, is_over: &bool, _, _| {
                if !is_over {
                    play::order(Order::TellTown(r#"{"mouse":"away"}"#.into()));
                }
            }))
            .children(self.town.over.filter(|_| self.town.name.now() > 0.0).map(|(part, at)| {
                // A box as wide as any name, so it stays under the middle of what it names.
                div()
                    .absolute()
                    .left(px(at.0 - 150.0))
                    .top(px(at.1 + 6.0))
                    .w(px(300.0))
                    .flex()
                    .justify_center()
                    .opacity(self.town.name.now())
                    .child(
                        surface(false)
                            .shadow(shadow())
                            .flex()
                            .items_center()
                            .h(px(30.0))
                            .px(em(0.9))
                            .text_color(colours().ink)
                            .child(strong(part.name(), 0.86)),
                    )
            }))
            .into_any_element()
    }

    // What is under the mouse, for the self-check.
    pub fn over_in_town(&self) -> Option<Part> {
        self.town.over.filter(|_| self.town.name.on).map(|(part, _)| part)
    }

    pub fn town_is_there(&self) -> bool {
        self.town.shows.now() == 1.0 && self.town.board.now() == 0.0
    }

    pub fn town_is_gone(&self) -> bool {
        self.town.shows.now() == 0.0 && self.town.board.now() == 1.0
    }

    // For the self-check: how often it drew since the last time it asked, and how far apart that was while something moved,
    // in milliseconds.
    pub fn frames(&mut self) -> (usize, Vec<f32>) {
        let times = self.times.replace(Vec::new()).unwrap_or_default();
        let gaps = times.windows(2).filter_map(|pair| Some((pair[1]? - pair[0]?).as_secs_f32() * 1000.0)).collect();
        (times.iter().flatten().count(), gaps)
    }

    pub(super) fn count_frame(&mut self, goes_on: bool) {
        if let Some(times) = &mut self.times {
            times.push(Some(Instant::now()));
            if !goes_on {
                times.push(None);
            }
        }
    }
}

// The middle of all its colours, made neither bright nor loud.
fn ground_of(blue_first: &[u8]) -> String {
    let mut sum = [0.0f32; 3];
    let every = blue_first.chunks_exact(4).step_by(97);
    let many = every.len().max(1) as f32;
    for dot in every {
        for (sum, part) in sum.iter_mut().zip([dot[2], dot[1], dot[0]]) {
            *sum += f32::from(part) / 255.0 / many;
        }
    }
    let [red, green, blue] = sum;
    let mut colour = gpui::Hsla::from(gpui::Rgba { r: red, g: green, b: blue, a: 1.0 });
    colour.l = colour.l.clamp(0.34, 0.5);
    colour.s = colour.s.clamp(0.0, 0.26);
    let colour = gpui::Rgba::from(colour);
    let [red, green, blue] = [colour.r, colour.g, colour.b].map(|part| (part * 255.0).round() as u8);
    format!("#{red:02x}{green:02x}{blue:02x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_is_quiet() {
        assert_eq!(ground_of(&[]), "#575757");
        let bright_blue: Vec<u8> = [255, 40, 0, 255].repeat(500);
        let ground = ground_of(&bright_blue);
        let part = |at: usize| i32::from_str_radix(&ground[at..at + 2], 16).unwrap();
        assert!(part(5) > part(1) && part(5) - part(1) < 80, "{ground}");
    }

    #[test]
    fn it_understands_the_page() {
        let says = serde_json::from_str(r#"{"says":"over","part":"record-player","x":1,"y":2.5}"#).unwrap();
        assert!(matches!(says, Says::Over { part: Some(Part::RecordPlayer), .. }));
        let says = serde_json::from_str(r#"{"says":"over","part":null,"x":0,"y":0}"#).unwrap();
        assert!(matches!(says, Says::Over { part: None, .. }));
        assert!(matches!(serde_json::from_str(r#"{"says":"drew"}"#).unwrap(), Says::Drew));
    }
}
