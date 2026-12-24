// Home in 3D. Its page draws in a web view under the window. Here is what it is told, and what lies over it.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    AnyElement, Context, CursorStyle, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement,
    Div, ObjectFit, RenderImage, ScrollEvent, Stateful, StatefulInteractiveElement, Styled, StyledImage, div, img, prelude::FluentBuilder, px, rgba,
};
use bombers_shared::Do;
use serde::Deserialize;

use super::home::TILE;
use super::stands::{Look, Stands, looks};
use super::{BAR_SLIDES, Desk, Fade, Hand, MARKER_MOVES, Stage, UNDER_BAR, View, inside};
pub use super::stands::Part;
use crate::look::*;
use crate::play::{self, Mouse, Order};
use crate::screens::Screen;
use crate::tree::Rect;

// How much of the width stays the town's while panes are open beside it.
const BESIDE: f32 = 0.44;
const UNDOS: usize = 100;
// Times to pick without dragging the sun there. The first is the time it is.
const TIMES: [(&str, Option<f32>); 5] = [("Live", None), ("Morning", Some(7.5)), ("Noon", Some(12.0)), ("Evening", Some(17.5)), ("Night", Some(22.0))];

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
            Part::Notebook => "Notebook",
            Part::Health => "Health",
            Part::Money => "Money",
            Part::Weather => "Weather",
            Part::Moods => "Moods",
            Part::Sun => "Time",
        }
    }

    fn opens(self) -> Opens {
        match self {
            Part::Desk => Opens::Screen(Screen::Terminal),
            Part::Television => Opens::Game,
            Part::Calendar => Opens::Screen(Screen::Calendar),
            Part::Notebook => Opens::Screen(Screen::Notebook),
            // Health is one part one day. Food is what there is of it.
            Part::Health => Opens::Screen(Screen::Food),
            Part::Weather => Opens::Screen(Screen::Weather),
            Part::Moods => Opens::Screen(Screen::Moods),
            Part::RecordPlayer | Part::Clock | Part::Money | Part::Sun => Opens::Nothing,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "says", rename_all = "kebab-case")]
enum Says {
    // It waits to hear where everything stands.
    Hello,
    Drew,
    // What is under the mouse, and the middle of its lower side. The sun says what time it is.
    Over { part: Option<Part>, x: f32, y: f32, #[serde(default)] words: Option<String> },
    // Something was moved, or another hour picked.
    Stands(Stands),
    Open { part: Part, x: f32, y: f32, w: f32, h: f32 },
    Rests { on: bool },
    Pace { words: String },
    Broke { why: String },
}

#[derive(Clone, PartialEq)]
struct Told {
    // What the rail takes on the left, and where the panes begin.
    left: f32,
    free: f32,
    // What the row at the bottom takes.
    under: f32,
    arranging: bool,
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
    // With the words for it, if it isn't just its name.
    over: Option<(Part, (f32, f32), Option<String>)>,
    file: PathBuf,
    looks: Vec<Look>,
    pub stands: Stands,
    before: Vec<Stands>,
    after: Vec<Stands>,
    name: Fade,
    told: Option<Told>,
    ground: Option<(Arc<RenderImage>, String)>,
    pub rests: bool,
    pub paces: Vec<String>,
}

impl Town {
    pub(super) fn new(in_3d: bool) -> Town {
        let (file, looks) = (crate::saves().join("town.json"), looks(&crate::here().join("town/looks")));
        Town {
            stands: Stands::load(&file, &looks),
            file,
            looks,
            before: Vec::new(),
            after: Vec::new(),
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

    pub(super) fn tell_stands(&self) {
        play::order(Order::TellTown(serde_json::json!({ "stands": self.stands }).to_string()));
    }

    fn keep(&mut self, stands: Stands) {
        let stands = stands.mended(&self.looks);
        if !stands.is_laid_out_as(&self.stands) {
            self.after.clear();
            self.before.push(self.stands.clone());
            if self.before.len() > UNDOS {
                self.before.remove(0);
            }
        }
        self.stands = stands;
        self.save();
    }

    fn save(&self) {
        if let Err(error) = crate::settings::write(&self.file, &self.stands) {
            eprintln!("the town could not be saved: {error}");
        }
    }

    pub(super) fn steps(&self) -> (bool, bool) {
        (!self.before.is_empty(), !self.after.is_empty())
    }

    // Whether there was a step to take. The time isn't one.
    pub(super) fn step(&mut self, forward: bool) -> bool {
        let Some(stands) = (if forward { self.after.pop() } else { self.before.pop() }) else { return false };
        let hour = self.stands.hour;
        let was = std::mem::replace(&mut self.stands, Stands { hour, ..stands });
        if forward { self.before.push(was) } else { self.after.push(was) }
        self.save();
        self.tell_stands();
        true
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
        self.arrange_home(false, cx);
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
            left: if self.is_arranging() { self.rail_takes() } else { 0.0 },
            arranging: self.is_arranging(),
            under: self.dock_takes(),
            free: if panes { self.all().x } else { self.space.0 },
            covered: panes && self.expanded.is_some() && settled,
            ground: self.ground(),
        };
        if self.town.told.as_ref() != Some(&told) {
            let words = serde_json::json!({
                "left": told.left, "free": told.free, "under": told.under, "covered": told.covered, "ground": told.ground, "arranging": told.arranging,
            });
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
            Says::Hello => return self.town.tell_stands(),
            Says::Drew => self.town.drew = true,
            Says::Stands(stands) => self.town.keep(stands),
            Says::Over { part: Some(part), x, y, words } => {
                self.town.over = Some((part, (x, y), words));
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
        let on = self.town.over.as_ref().filter(|_| self.town.name.on);
        let arranging = self.is_arranging();
        let cursor = match (&self.hand, on) {
            (Some(Hand::Town), _) => CursorStyle::ClosedHand,
            (_, Some((part, ..))) if arranging || *part == Part::Sun => CursorStyle::OpenHand,
            (_, Some((part, ..))) if !matches!(part.opens(), Opens::Nothing) => CursorStyle::PointingHand,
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
            .children(self.town.over.as_ref().filter(|_| self.town.name.now() > 0.0).map(|(part, at, words)| {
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
                            .child(strong(words.clone().unwrap_or_else(|| part.name().into()), 0.86)),
                    )
            }))
            .children((self.in_3d() && self.rail_shows()).then(|| {
                div().absolute().top(px(UNDER_BAR)).left_0().right_0().bottom_0().child(self.draw_shelf(cx))
            }))
            .into_any_element()
    }

    pub fn change_town(&mut self, cx: &mut Context<Self>, does: impl FnOnce(&mut Stands)) {
        let mut stands = self.town.stands.clone();
        does(&mut stands);
        self.town.keep(stands);
        self.town.tell_stands();
        cx.notify();
    }

    pub(super) fn shelf_looks(&self, cx: &mut Context<Self>) -> Div {
        let looks = self.town.looks.iter().enumerate().map(|(nth, look)| {
            let id = look.id.clone();
            choice(("look", nth), look.id == self.town.stands.look)
                .w_full()
                .h(px(152.0))
                .child(img(look.picture.clone()).w_full().h(px(122.0)).rounded(corners(5.0)).object_fit(ObjectFit::Cover))
                .child(strong(look.name.clone(), 0.82).py(px(4.0)))
                .on_click(cx.listener(move |desk, _, _, cx| {
                    let id = id.clone();
                    desk.change_town(cx, |stands| stands.look = id);
                }))
        });
        let looks: Vec<_> = looks.collect();
        column().w(px(TILE * 2.0 + 8.0)).gap(px(8.0)).children(looks)
    }

    pub(super) fn shelf_times(&self, cx: &mut Context<Self>) -> Div {
        let is = self.town.stands.hour;
        let times = TIMES.into_iter().enumerate().map(|(nth, (name, hour))| {
            choice(("time", nth), hour == is)
                .when(hour.is_none(), |time| time.w_full())
                .h(px(44.0))
                .child(strong(name, 0.86))
                .on_click(cx.listener(move |desk, _, _, cx| desk.change_town(cx, |stands| stands.hour = hour)))
        });
        let times: Vec<_> = times.collect();
        div().flex().flex_wrap().w(px(TILE * 2.0 + 8.0)).gap(px(8.0)).children(times)
    }

    // What is under the mouse, for the self-check.
    pub fn over_in_town(&self) -> Option<Part> {
        self.town.over.as_ref().filter(|_| self.town.name.on).map(|(part, ..)| *part)
    }

    // The middle of its lower side.
    pub fn named_at(&self) -> (f32, f32) {
        self.town.over.as_ref().map_or((0.0, 0.0), |(_, at, _)| *at)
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

fn choice(id: (&'static str, usize), is_on: bool) -> Stateful<Div> {
    column()
        .id(id)
        .items_center()
        .justify_center()
        .w(px(TILE))
        .rounded(corners(2.0))
        .border(px(2.0))
        .border_color(if is_on { colours().accent } else { rgba(0).into() })
        .bg(colours().well)
        .cursor_pointer()
        .hover(|choice| choice.bg(colours().on))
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
        let stood = r#"{"says":"stands","look":"first","hour":null,"tiles":{"desk":[2,1]},"wall":{"clock":["right",2]}}"#;
        assert!(matches!(serde_json::from_str(stood).unwrap(), Says::Stands(Stands { hour: None, tiles, .. }) if tiles[&Part::Desk] == (2, 1)));
        assert!(matches!(says, Says::Over { part: Some(Part::RecordPlayer), .. }));
        let says = serde_json::from_str(r#"{"says":"over","part":null,"x":0,"y":0}"#).unwrap();
        assert!(matches!(says, Says::Over { part: None, .. }));
        assert!(matches!(serde_json::from_str(r#"{"says":"drew"}"#).unwrap(), Says::Drew));
    }
}
