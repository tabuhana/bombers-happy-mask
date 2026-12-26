// Home in 3D. Its page draws in a web view under the window. Here is what it is told, and what lies over it.

use std::path::PathBuf;
use std::time::Instant;

use gpui::{
    AnyElement, Context, CursorStyle, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement,
    Div, ObjectFit, ScrollEvent, Stateful, StatefulInteractiveElement, Styled, StyledImage, div, img, prelude::FluentBuilder, px, rgba,
};
use bombers_shared::Do;
use serde::Deserialize;

use super::home::{Dial, TILE, ring, swatch};
use super::stands::{Look, Stands, looks};
use super::{BAR_SLIDES, Desk, Falls, Fade, Hand, MARKER_MOVES, Stage, UNDER_BAR, View, inside};
pub use super::stands::{Behind, Part};
use crate::look::*;
use crate::play::{self, Mouse, Order};
use crate::screens::Screen;
use crate::tree::Rect;

const UNDOS: usize = 100;
// Times to pick without dragging the sun there. The first is the time it is.
const TIMES: [(&str, Option<f32>); 5] = [("Live", None), ("Morning", Some(7.5)), ("Noon", Some(12.0)), ("Evening", Some(17.5)), ("Night", Some(22.0))];

// The weather to pick, in the order a press on it in the bar goes through. The last is what the forecast says.
const SKIES: [(&str, &str, Option<Falls>); 4] =
    [("sun", "Clear", Some(Falls::Clear)), ("rain", "Rain", Some(Falls::Rain)), ("snow", "Snow", Some(Falls::Snow)), ("cloud", "Live", None)];

// What can be behind the room, and the pictures of it. The first is only the sky.
const PLACES: [(&str, &str, Option<Behind>); 4] =
    [("sky", "Sky", None), ("forest", "Forest", Some(Behind::Forest)), ("city", "City", Some(Behind::City)), ("river", "River", Some(Behind::River))];
const TONES: [u32; 14] = [
    0x4F8A5B, 0x7FA88A, 0xA7B98C, 0xE0C27A, 0xD98F5F, 0xC96A5B, 0xD9A0A8, 0x9C7FB0, 0x5E6FA8, 0x4F8FA8, 0x8FB8C4, 0xEFE6D6, 0x8A8F96, 0x24282F,
];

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
            Part::Health => Opens::Screen(Screen::Fitness),
            Part::Money => Opens::Screen(Screen::Money),
            Part::Clock => Opens::Screen(Screen::Clock),
            Part::Weather => Opens::Screen(Screen::Weather),
            Part::Moods => Opens::Screen(Screen::Moods),
            Part::RecordPlayer => Opens::Screen(Screen::Music),
            Part::Sun => Opens::Nothing,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(tag = "says", rename_all = "kebab-case")]
enum Says {
    // It waits to hear where everything stands.
    Hello,
    Drew,
    // The games menu on its television fills the window.
    In,
    // It took pictures of what is behind the room.
    View { of: String, #[serde(flatten)] view: super::views::View },
    // What is under the mouse, and the middle of its lower side.
    Over { part: Option<Part>, x: f32, y: f32 },
    // Something was moved, or another hour picked.
    Stands(Stands),
    Open { part: Part, x: f32, y: f32, w: f32, h: f32 },
    Rests { on: bool },
    // What is behind the room has come all the way: a place by its name, or none.
    Behind { is: Option<String> },
    Pace { words: String },
    Broke { why: String },
}

#[derive(Clone, PartialEq)]
struct Told {
    // What the rail takes on the left, and how far the rest goes.
    left: f32,
    free: f32,
    arranging: bool,
    // Nothing of it can be seen.
    covered: bool,
    falls: Falls,
    // From 0 to 1, how much comes down and how hard it blows.
    much: f32,
    wind: f32,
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
    file: PathBuf,
    looks: Vec<Look>,
    pub stands: Stands,
    // What the sliders say: hue, depth and light. A grey has no hue of its own, and it has to stay where it was put.
    tone: (f32, f32, f32),
    // Before a slider was taken hold of: one step back takes all of it back.
    untoned: Option<Stands>,
    before: Vec<Stands>,
    after: Vec<Stands>,
    name: Fade,
    told: Option<Told>,
    pub rests: bool,
    pub came: Option<String>,
    pub paces: Vec<String>,
}

impl Town {
    pub(super) fn new(in_3d: bool) -> Town {
        let (file, looks) = (crate::saves().join("town.json"), looks(&crate::town().join("looks")));
        let stands = Stands::load(&file, &looks);
        Town {
            tone: tone_of(stands.behind.as_ref().and_then(Behind::is_colour).unwrap_or(TONES[0])),
            untoned: None,
            stands,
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
            rests: false,
            came: None,
            paces: Vec::new(),
        }
    }

    pub(super) fn tell_stands(&self) {
        play::order(Order::TellTown(serde_json::json!({ "stands": self.stands }).to_string()));
    }

    // Its page is there.
    pub(super) fn is_ready(&self) -> bool {
        self.drew
    }

    pub(super) fn show_at_once(&mut self) {
        (self.shows, self.board) = (Fade::still(true, BAR_SLIDES), Fade::still(false, BAR_SLIDES));
    }

    pub(super) fn hide_at_once(&mut self) {
        self.shows = Fade::still(false, BAR_SLIDES);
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

    // Whether there was a step to take. The time and the weather aren't one.
    pub(super) fn step(&mut self, forward: bool) -> bool {
        let Some(stands) = (if forward { self.after.pop() } else { self.before.pop() }) else { return false };
        let Stands { hour, weather, wind, .. } = self.stands;
        let was = std::mem::replace(&mut self.stands, Stands { hour, weather, wind, ..stands });
        if forward { self.before.push(was) } else { self.after.push(was) }
        self.save();
        self.tell_stands();
        true
    }

    // The slider was let go of.
    pub(super) fn keep_tone(&mut self) {
        if let Some(was) = self.untoned.take() {
            let now = std::mem::replace(&mut self.stands, was);
            self.keep(now);
        }
    }

    pub(super) fn drop_tone(&mut self) {
        if let Some(was) = self.untoned.take() {
            self.tone = tone_of(was.behind.as_ref().and_then(Behind::is_colour).unwrap_or(TONES[0]));
            self.stands = was;
            self.tell_stands();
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
        // Over the panes there would be nothing to see of it.
        self.look_at(View::Home);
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

    // What a game still waits for, for the self-check.
    pub fn why_no_game(&self) -> String {
        format!(
            "stage {}, drew {}, open {}, town {}, films {}, desk asked {}, pages covered {}, dived {}",
            match self.stage {
                Stage::Bombers => "Bombers",
                Stage::Waiting => "Waiting",
                Stage::Leaving(_) => "Leaving",
                Stage::Game => "Game",
                Stage::Returning { .. } => "Returning",
            },
            self.game_drew,
            self.has_game(),
            self.town.shows.now(),
            self.films.shows.now(),
            self.table.is_asked(),
            self.pages_are_covered(),
            self.menu_has_dived(),
        )
    }

    // Before each frame: whether it is there, and what it has to know.
    pub(super) fn keep_town(&mut self, cx: &mut Context<Self>) {
        let in_3d = self.in_3d();
        // It goes when the panes come, like the flat one, and makes room for the games menu and for a wallpaper to be seen.
        let is_free = !self.is_at_games() && self.table.shows.now() == 0.0 && !self.walls.round.out.on;
        let wanted = in_3d && is_free && self.stage == Stage::Bombers && self.view == View::Home;
        // The desk is still over it, and it takes over from that.
        let gets_ready = in_3d && self.ways.needs_town();
        let pages_are_covered = self.pages_are_covered();
        let town = &mut self.town;
        if !wanted && town.shows.on {
            // The mouse is on something else now, whatever it was doing here.
            play::order(Order::TellTown(r#"{"mouse":"leave"}"#.into()));
        }
        if (wanted || gets_ready) && !town.asked {
            town.asked = true;
            play::order(Order::ShowTown(true));
        }
        town.shows.go(wanted && town.drew && pages_are_covered);
        town.board.go(!in_3d || (town.board.on && !town.shows.on));
        if !wanted && !gets_ready && town.asked && town.shows.now() == 0.0 {
            town.asked = false;
            play::order(Order::ShowTown(false));
        }
        let desk_makes_way = if self.is_from_desk() { self.consoles.is_near() } else { !self.table.is_asked() };
        if self.stage == Stage::Waiting && self.game_drew && self.town.shows.now() == 0.0 && self.films.shows.now() == 0.0 && desk_makes_way && pages_are_covered && self.menu_has_dived() {
            self.go_in(cx);
        }
        if !self.town.drew || !self.in_3d() {
            return;
        }
        let (falls, much, wind) = self.over_town();
        let told = Told {
            left: if self.is_arranging() { self.rail_takes() } else { 0.0 },
            arranging: self.is_arranging(),
            free: self.space.0,
            covered: (!self.town.shows.on && self.town.shows.now() == 0.0 && !gets_ready) || self.is_all_hidden(),
            falls,
            much,
            wind,
        };
        if self.town.told.as_ref() != Some(&told) {
            let words = serde_json::json!({
                "left": told.left, "free": told.free, "covered": told.covered, "arranging": told.arranging, "falls": told.falls, "much": told.much,
                "wind": told.wind,
            });
            play::order(Order::TellTown(words.to_string()));
            self.town.told = Some(told);
        }
    }

    pub(super) fn hear_town(&mut self, words: &str, cx: &mut Context<Self>) {
        let says = match serde_json::from_str(words) {
            Ok(says) => says,
            Err(error) => return eprintln!("the town said {words}: {error}"),
        };
        match says {
            Says::Hello => {
                self.town.tell_stands();
                // The desk's window shows what is behind the room.
                if self.table.is_here() {
                    play::order(Order::TellTown(r#"{"views":true}"#.into()));
                }
                return;
            }
            Says::Drew => self.town.drew = true,
            Says::In => self.town_is_at_television(),
            Says::View { of, view } => self.view_came(of, view),
            // The page says nothing of the weather and of what is behind the room but what it is told.
            Says::Stands(stands) => {
                let Stands { weather, wind, behind, .. } = self.town.stands.clone();
                self.town.keep(Stands { weather, wind, behind, ..stands });
            }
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
            Says::Behind { is } => {
                self.town.came = is;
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
        if self.ways.is_on() {
            self.give_way_up(cx);
        }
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
            (_, Some((part, _))) if arranging || *part == Part::Sun => CursorStyle::OpenHand,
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
            // The sun has its hour under it already.
            .children(self.town.over.as_ref().filter(|(part, _)| self.town.name.now() > 0.0 && *part != Part::Sun).map(|(part, at)| {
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

    pub fn put_behind(&mut self, behind: Option<Behind>, cx: &mut Context<Self>) {
        if let Some(colour) = behind.as_ref().and_then(Behind::is_colour) {
            self.town.tone = tone_of(colour);
        }
        self.change_town(cx, |stands| stands.behind = behind);
    }

    pub(super) fn turn_tone(&mut self, dial: Dial, along: f32, cx: &mut Context<Self>) {
        let town = &mut self.town;
        if town.untoned.is_none() {
            town.untoned = Some(town.stands.clone());
        }
        match dial {
            Dial::Hue => town.tone.0 = along,
            Dial::Depth => town.tone.1 = along,
            _ => town.tone.2 = along,
        }
        let (h, s, l) = town.tone;
        let behind = Some(Behind::colour(written(gpui::hsla(h, s, l, 1.0).into())));
        if town.stands.behind != behind {
            town.stands.behind = behind;
            town.tell_stands();
            cx.notify();
        }
    }

    pub(super) fn shelf_behind(&self, cx: &mut Context<Self>) -> Div {
        let is = &self.town.stands.behind;
        let places = PLACES.iter().enumerate().map(|(nth, (file, name, behind))| {
            choice(("behind", nth), behind == is)
                .h(px(98.0))
                .child(img(crate::town().join(format!("behind/{file}.jpg"))).w_full().h(px(70.0)).rounded(corners(5.0)).object_fit(ObjectFit::Cover))
                .child(strong(*name, 0.82).py(px(3.0)))
                .on_click(cx.listener(move |desk, _, _, cx| desk.put_behind(behind.clone(), cx)))
        });
        let places: Vec<_> = places.collect();
        let colour = is.as_ref().and_then(Behind::is_colour);
        let tones = TONES.into_iter().enumerate().map(|(nth, tone)| {
            ring(("tone", nth), colour == Some(tone))
                .cursor_pointer()
                .child(swatch(tone))
                .on_click(cx.listener(move |desk, _, _, cx| desk.put_behind(Some(Behind::colour(tone)), cx)))
        });
        let tones: Vec<_> = tones.collect();
        let wide = TILE * 2.0 + 8.0;
        let (hue, depth, light) = self.town.tone;
        let dials = [("Hue", Dial::Hue, hue), ("Depth", Dial::Depth, depth), ("Light", Dial::Light, light)];
        let dials: Vec<_> = dials.into_iter().map(|(name, dial, along)| self.dial(name, dial, along, cx).w(px(wide)).justify_between()).collect();
        column()
            .w(px(wide))
            .gap(px(12.0))
            .child(div().flex().flex_wrap().gap(px(8.0)).children(places))
            .child(div().flex().flex_wrap().gap(px(8.0)).children(tones))
            .child(column().gap(px(4.0)).children(dials))
    }

    pub(super) fn shelf_weather(&self, cx: &mut Context<Self>) -> Div {
        let is = self.town.stands.weather;
        let key = |nth: usize, sign: &'static str, name: &'static str, is_on: bool| {
            choice(("weather", nth), is_on).flex_row().gap(em(0.6)).h(px(44.0)).child(icon(sign, 1.3, colours().ink)).child(strong(name, 0.86))
        };
        let skies = SKIES.into_iter().enumerate().map(|(nth, (sign, name, falls))| {
            // Without a forecast there is nothing to be live.
            let name = if falls.is_none() && self.no_forecast().is_some() { "No forecast" } else { name };
            key(nth, sign, name, falls == is).on_click(cx.listener(move |desk, _, _, cx| desk.change_town(cx, |stands| stands.weather = falls)))
        });
        let skies: Vec<_> = skies.collect();
        // It goes with any of them, so it stands on its own.
        let wind = key(SKIES.len(), "wind", "Wind", self.town.stands.wind)
            .w_full()
            .mt(px(10.0))
            .on_click(cx.listener(|desk, _, _, cx| desk.change_town(cx, |stands| stands.wind = !stands.wind)));
        div().flex().flex_wrap().w(px(TILE * 2.0 + 8.0)).gap(px(8.0)).children(skies).child(wind)
    }

    // What is under the mouse, for the self-check.
    pub fn over_in_town(&self) -> Option<Part> {
        self.town.over.as_ref().filter(|_| self.town.name.on).map(|(part, _)| *part)
    }

    pub fn town_falls(&self) -> Falls {
        self.town.told.as_ref().map_or(Falls::Clear, |told| told.falls)
    }

    // The middle of its lower side.
    pub fn named_at(&self) -> (f32, f32) {
        self.town.over.as_ref().map_or((0.0, 0.0), |(_, at)| *at)
    }

    pub fn town_is_there(&self) -> bool {
        self.town.shows.now() == 1.0 && self.town.board.now() == 0.0
    }

    // Something else has its place, and it comes back after.
    pub fn town_is_gone_for_now(&self) -> bool {
        self.town.shows.now() == 0.0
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

fn tone_of(colour: u32) -> (f32, f32, f32) {
    let is = gpui::Hsla::from(gpui::rgb(colour));
    (is.h, is.s, is.l)
}

fn written(colour: gpui::Rgba) -> u32 {
    let part = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u32;
    part(colour.r) << 16 | part(colour.g) << 8 | part(colour.b)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_understands_the_page() {
        let says = serde_json::from_str(r#"{"says":"over","part":"record-player","x":1,"y":2.5}"#).unwrap();
        let stood = r#"{"says":"stands","look":"first","hour":null,"tiles":{"desk":[2,1]},"wall":{"clock":["right",2]}}"#;
        assert!(matches!(serde_json::from_str(stood).unwrap(), Says::Stands(Stands { hour: None, tiles, .. }) if tiles[&Part::Desk] == (2, 1)));
        assert!(matches!(says, Says::Over { part: Some(Part::RecordPlayer), .. }));
        let says = serde_json::from_str(r#"{"says":"over","part":null,"x":0,"y":0}"#).unwrap();
        assert!(matches!(says, Says::Over { part: None, .. }));
        assert!(matches!(serde_json::from_str(r#"{"says":"drew"}"#).unwrap(), Says::Drew));
        assert!(matches!(serde_json::from_str(r#"{"says":"behind","is":"river"}"#).unwrap(), Says::Behind { is: Some(_) }));
        assert!(matches!(serde_json::from_str(r#"{"says":"behind","is":null}"#).unwrap(), Says::Behind { is: None }));
        assert!(matches!(serde_json::from_str(r#"{"says":"in"}"#).unwrap(), Says::In));
        let view = r#"{"says":"view","of":"city","day":"a","low":"b","night":"c"}"#;
        assert!(matches!(serde_json::from_str(view).unwrap(), Says::View { of, .. } if of == "city"));
    }
}
