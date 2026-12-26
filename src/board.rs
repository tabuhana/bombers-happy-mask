// What is on Home and where. Places are shares of the page, so Home keeps its shape when the window changes size.

use std::collections::BTreeMap;
use std::path::Path;

use bombers_shared::Do;
use serde::{Deserialize, Serialize};

use crate::desk::Falls;
use crate::screens::Screen;

// The page the sizes below were drawn on.
const DRAWN_W: f32 = 1218.0;
const DRAWN_H: f32 = 687.0;

// A picture in its own unit, where the photo is as big as this square, whatever its shape.
const PHOTO: f32 = 176.0;
pub const WIDEST_BORDER: f32 = 44.0;
// What an edge with words on it has on top of its border.
const WORDS: f32 = 32.0;
// Room round the card for smooth edges, and more where the tape hangs over.
const AIR: f32 = 4.0;
pub const TAPE_WIDTHS: (f32, f32) = (8.0, 44.0);
const TAPE_LENGTHS: (f32, f32) = (24.0, 320.0);
// How far off the middle the tape can be, in halves of the card. Past its edge a little, it still holds on.
const OFF_CARD: f32 = 1.25;

// Words lie on a line this tall, and their letters are this big.
pub const WRITE_HERE: &str = "Write here";
const WORDS_LINE: f32 = 46.0;
const WORDS_SIZE: f32 = 30.0;
// What is beside them, on both sides together.
const WORDS_AIR: f32 = 16.0;

const LEAST: f32 = 44.0;
const SNAPS_WITHIN: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Page {
    pub w: f32,
    pub h: f32,
}

impl Page {
    // What keeps its shape grows with the smaller side.
    fn unit(self) -> f32 {
        self.w.min(self.h * DRAWN_W / DRAWN_H)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    // The middle.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    // Only a widget has one. Everything else is as tall as its shape makes it.
    pub h: f32,
    pub turn: f32,
}

impl Place {
    pub fn toward(self, to: Place, along: f32) -> Place {
        let mix = |a: f32, b: f32| a + (b - a) * along;
        // The short way round.
        let turn = (to.turn - self.turn + 540.0).rem_euclid(360.0) - 180.0;
        Place {
            x: mix(self.x, to.x),
            y: mix(self.y, to.y),
            w: mix(self.w, to.w),
            h: mix(self.h, to.h),
            turn: self.turn + turn * along,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Source {
    // Comes with Happy Mask.
    Art(String),
    // The user's own, kept beside the board.
    File(String),
    // No picture, but words that were written here.
    Words(Words),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Letters {
    #[default]
    Hand,
    Plain,
    Book,
    Typed,
}

impl Letters {
    pub const ALL: [Letters; 4] = [Letters::Hand, Letters::Plain, Letters::Book, Letters::Typed];
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Words {
    pub text: String,
    #[serde(default)]
    pub letters: Letters,
    // Without one, whatever can be read on its paper.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour: Option<u32>,
}

impl Words {
    // The shape of a line of them that is that long.
    pub fn shape(long: f32) -> f32 {
        (long + WORDS_AIR) / WORDS_LINE
    }
}

impl Source {
    pub fn art(name: &str) -> Source {
        Source::Art(name.into())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Cut {
    #[default]
    Square,
    Soft,
    Round,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Print {
    #[default]
    Stripes,
    Plain,
    Dots,
    Checks,
    // A picture of the user's own, over and over along the tape.
    Own(Source),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tape {
    // Its middle, in half widths and half heights of the card, so it stays where it is stuck when the frame changes.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub turn: f32,
    pub colour: u32,
    pub print: Print,
}

impl Default for Tape {
    fn default() -> Tape {
        Tape { x: 0.0, y: -0.98, w: 68.0, h: 20.0, turn: -6.0, colour: 0xE8D49A, print: Print::Stripes }
    }
}

// How a picture is dressed. Something missing from a saved one is as it is here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    // Which frame, or none.
    pub frame: Option<usize>,
    pub border: f32,
    pub cut: Cut,
    #[serde(deserialize_with = "tape")]
    pub tape: Option<Tape>,
}

impl Default for Style {
    fn default() -> Style {
        Style { frame: Some(0), border: 12.0, cut: Cut::Square, tape: Some(Tape::default()) }
    }
}

// The first boards only kept whether there was tape.
fn tape<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Tape>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Was(bool),
        Is(Option<Tape>),
    }
    Ok(match Saved::deserialize(from)? {
        Saved::Was(on) => on.then(Tape::default),
        Saved::Is(tape) => tape,
    })
}

impl Style {
    pub fn bare() -> Style {
        Style { frame: None, tape: None, ..Style::default() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Above,
    Below,
    // The words themselves, when it is no picture.
    Inside,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub source: Source,
    // The photo's width over its height.
    pub shape: f32,
    pub above: String,
    pub below: String,
    #[serde(flatten)]
    pub style: Style,
    // The edge that is being written on. It is thick before there are words.
    #[serde(skip)]
    pub writing: Option<Side>,
}

impl Look {
    pub fn new(source: Source, shape: f32, style: Style) -> Look {
        Look { source, shape, above: String::new(), below: String::new(), style, writing: None }
    }

    // As big as it shows. A round one is cut from the middle.
    pub fn photo(&self) -> (f32, f32) {
        if self.is_words() {
            return (WORDS_LINE * self.shape, WORDS_LINE);
        }
        let shape = if self.style.cut == Cut::Round { 1.0 } else { self.shape };
        (PHOTO * shape.sqrt(), PHOTO / shape.sqrt())
    }

    pub fn takes_words(&self) -> bool {
        self.style.frame.is_some() && self.style.cut != Cut::Round && !self.is_words()
    }

    // How big the letters on that edge are, in the card's own unit.
    pub fn letters(&self, side: Side) -> f32 {
        match side {
            Side::Inside => WORDS_SIZE,
            _ => {
                let words = self.words(side);
                let many = if words.is_empty() { WRITE_HERE } else { words }.chars().count().max(1);
                (self.photo().0 / (many as f32 * 0.62)).clamp(5.0, 15.0)
            }
        }
    }

    pub fn family(&self) -> Letters {
        if let Source::Words(words) = &self.source { words.letters } else { Letters::Hand }
    }

    pub fn is_words(&self) -> bool {
        matches!(self.source, Source::Words(_))
    }

    pub fn words(&self, side: Side) -> &str {
        match side {
            Side::Above => &self.above,
            Side::Below => &self.below,
            Side::Inside => if let Source::Words(words) = &self.source { &words.text } else { "" },
        }
    }

    pub fn set_words(&mut self, side: Side, words: String) {
        match side {
            Side::Above => self.above = words,
            Side::Below => self.below = words,
            Side::Inside => {
                if let Source::Words(is) = &mut self.source {
                    is.text = words;
                }
            }
        }
    }

    // How wide the frame is on the sides, above and below.
    pub fn edges(&self) -> (f32, f32, f32) {
        if self.style.frame.is_none() {
            return (0.0, 0.0, 0.0);
        }
        let border = self.style.border;
        let edge = |side| {
            let thick = self.takes_words() && (self.writing == Some(side) || !self.words(side).is_empty());
            border + if thick { WORDS } else { 0.0 }
        };
        (border, edge(Side::Above), edge(Side::Below))
    }

    pub fn size(&self) -> (f32, f32) {
        let ((w, h), (side, above, below)) = (self.photo(), self.edges());
        (w + side * 2.0, h + above + below)
    }

    // The middle of the words on that edge, counted from the top of the card.
    pub fn line(&self, side: Side) -> f32 {
        let (_, above, below) = self.edges();
        match side {
            Side::Above => above / 2.0 + 1.0,
            Side::Below => self.size().1 - below / 2.0,
            Side::Inside => above + self.photo().1 / 2.0,
        }
    }

    // A point of the page in the card's own unit, counted from its top left corner.
    pub fn on_card(&self, spot: Spot, at: (f32, f32)) -> (f32, f32) {
        let ((w, h), (x, y)) = (self.size(), spot.within(at));
        (x * w / spot.w + w / 2.0, y * h / spot.h + h / 2.0)
    }

    pub fn from_card(&self, spot: Spot, (x, y): (f32, f32)) -> (f32, f32) {
        let (w, h) = self.size();
        spot.point(x * 2.0 / w - 1.0, y * 2.0 / h - 1.0)
    }

    // The edge at that point of the page, if it can be written on.
    pub fn edge_at(&self, spot: Spot, at: (f32, f32)) -> Option<Side> {
        let ((x, y), (w, h), (_, above, below)) = (self.on_card(spot, at), self.size(), self.edges());
        if self.is_words() {
            return ((0.0..=w).contains(&x) && (0.0..=h).contains(&y)).then_some(Side::Inside);
        }
        if !self.takes_words() || !(0.0..=w).contains(&x) {
            None
        } else if (0.0..above).contains(&y) {
            Some(Side::Above)
        } else {
            (y > h - below && y <= h).then_some(Side::Below)
        }
    }

    // Where the tape is, on a card that is there.
    pub fn tape_on(&self, spot: Spot) -> Option<Spot> {
        let (tape, by) = (self.style.tape.as_ref()?, spot.w / self.size().0);
        let (x, y) = spot.point(tape.x, tape.y);
        Some(Spot { x, y, w: tape.w * by, h: tape.h * by, turn: spot.turn + tape.turn })
    }

    pub fn put_tape(&mut self, spot: Spot, to: Spot) {
        let by = spot.w / self.size().0;
        let (x, y) = spot.within((to.x, to.y));
        if let Some(tape) = &mut self.style.tape {
            tape.x = (x * 2.0 / spot.w).clamp(-OFF_CARD, OFF_CARD);
            tape.y = (y * 2.0 / spot.h).clamp(-OFF_CARD, OFF_CARD);
            tape.w = (to.w / by).clamp(TAPE_LENGTHS.0, TAPE_LENGTHS.1);
            tape.turn = (to.turn - spot.turn + 540.0).rem_euclid(360.0) - 180.0;
        }
    }

    pub fn air(&self) -> f32 {
        let (w, h) = self.size();
        let over = self.tape_on(Spot { w, h, ..Spot::default() }).map_or(0.0, |tape| {
            let Extent { left, top, right, bottom } = tape.extent();
            (right.max(-left) - w / 2.0).max(bottom.max(-top) - h / 2.0)
        });
        over.max(0.0) + AIR
    }
}

// The sizes a widget comes in. Which of them it has depends on what it is and how it looks (see `Screen::sizes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Size {
    Small,
    Wide,
    Big,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Wide, Size::Big];

    // On the page they were drawn on. Two small ones and what is between them are as wide as a wide one.
    pub fn is(self) -> (f32, f32) {
        match self {
            Size::Small => (192.0, 142.0),
            Size::Wide => (408.0, 142.0),
            Size::Big => (260.0, 240.0),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Size::Small => "Small",
            Size::Wide => "Wide",
            Size::Big => "Big",
        }
    }

    // The one that looks most like that.
    pub fn nearest(all: &[Size], (w, h): (f32, f32)) -> Size {
        let far = |size: &Size| {
            let is = size.is();
            (w.max(1.0) / is.0).ln().abs() + (h.max(1.0) / is.1).ln().abs()
        };
        all.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(Size::Small)
    }
}

// How a widget looks. All of them show the same.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Face {
    #[default]
    Plain,
    // One small picture, where what it shows is what moves.
    Scene,
}

impl Face {
    pub fn name(self) -> &'static str {
        match self {
            Face::Plain => "Plain",
            Face::Scene => "Scene",
        }
    }
}

// The colours every theme has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hue {
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Magenta,
}

impl Hue {
    pub const ALL: [Hue; 6] = [Hue::Red, Hue::Orange, Hue::Yellow, Hue::Green, Hue::Blue, Hue::Magenta];
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedWidget")]
pub struct Widget {
    pub screen: Screen,
    pub size: Size,
    pub face: Face,
    // One of the theme's that its paper leans to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue: Option<Hue>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SavedWidget {
    // As big as somebody pulled it. `Board::settle` finds the size.
    Was(Screen),
    Is {
        screen: Screen,
        size: Size,
        #[serde(default)]
        face: Face,
        #[serde(default)]
        hue: Option<Hue>,
    },
}

impl From<SavedWidget> for Widget {
    fn from(saved: SavedWidget) -> Widget {
        match saved {
            SavedWidget::Was(screen) => Widget::new(screen, Size::Big),
            SavedWidget::Is { screen, size, face, hue } => Widget { screen, size, face, hue },
        }
    }
}

impl Widget {
    pub fn new(screen: Screen, size: Size) -> Widget {
        Widget { screen, size, face: Face::Plain, hue: None }
    }

    // With another look it can be that it doesn't come in this size.
    pub fn looking(self, face: Face) -> Widget {
        Widget { face, size: Size::nearest(self.screen.sizes(face), self.size.is()), ..self }
    }

    fn share(self) -> (f32, f32) {
        let (w, h) = self.size.is();
        (w / DRAWN_W, h / DRAWN_W)
    }

    // The size it comes in that is nearest to what it was pulled to.
    pub fn pulled_to(self, spot: Spot, page: Page) -> Widget {
        let by = DRAWN_W / page.unit();
        Widget { size: Size::nearest(self.screen.sizes(self.face), (spot.w * by, spot.h * by)), ..self }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum What {
    Widget(Widget),
    // Only read, from before a picture could open something.
    Icon(Screen),
    Picture(Look),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    pub id: u32,
    pub what: What,
    pub at: Place,
    // What it was put together with has the same number, and is taken and opened as one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub with: Option<u32>,
    // What a press on a picture does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<Do>,
    // Which page of the notebook a widget shows. Without one it is the last that was open.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

// A thing on the page as it is now: its middle, its size and how far it is turned.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub turn: f32,
}

fn turned((x, y): (f32, f32), by: f32) -> (f32, f32) {
    let (sin, cos) = by.to_radians().sin_cos();
    (x * cos - y * sin, x * sin + y * cos)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Extent {
    pub fn of(spots: impl IntoIterator<Item = Spot>) -> Option<Extent> {
        spots.into_iter().map(Spot::extent).reduce(|a, b| Extent {
            left: a.left.min(b.left),
            top: a.top.min(b.top),
            right: a.right.max(b.right),
            bottom: a.bottom.max(b.bottom),
        })
    }

    pub fn between(a: (f32, f32), b: (f32, f32)) -> Extent {
        Extent { left: a.0.min(b.0), top: a.1.min(b.1), right: a.0.max(b.0), bottom: a.1.max(b.1) }
    }

    pub fn touches(self, other: Extent) -> bool {
        self.left < other.right && other.left < self.right && self.top < other.bottom && other.top < self.bottom
    }
}

impl Spot {
    // A point given from the middle, in half widths and half heights.
    pub fn point(self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = turned((x * self.w / 2.0, y * self.h / 2.0), self.turn);
        (self.x + dx, self.y + dy)
    }

    pub fn corners(self) -> [(f32, f32); 4] {
        [self.point(-1.0, -1.0), self.point(1.0, -1.0), self.point(1.0, 1.0), self.point(-1.0, 1.0)]
    }

    // Where the turning handle is, a little above the top or below the bottom.
    pub fn turner(self, below: bool) -> (f32, f32) {
        let out = 1.0 + 48.0 / self.h.max(1.0);
        self.point(0.0, if below { out } else { -out })
    }

    // A point as it lies from the middle, when this lies straight.
    pub fn within(self, at: (f32, f32)) -> (f32, f32) {
        turned((at.0 - self.x, at.1 - self.y), -self.turn)
    }

    pub fn has(self, x: f32, y: f32) -> bool {
        let (x, y) = self.within((x, y));
        x.abs() <= self.w / 2.0 && y.abs() <= self.h / 2.0
    }

    // One end pulled to the mouse, along and round. The other end stays where it is.
    pub fn end_pulled(self, end: f32, to: (f32, f32)) -> Spot {
        let stays = self.point(-end, 0.0);
        let (dx, dy) = ((to.0 - stays.0) * end, (to.1 - stays.1) * end);
        let (long, turn) = (dx.hypot(dy).max(1.0), dy.atan2(dx).to_degrees());
        Spot { x: (stays.0 + to.0) / 2.0, y: (stays.1 + to.1) / 2.0, w: long, turn, ..self }
    }

    pub fn extent(self) -> Extent {
        let corners = self.corners();
        let least = |of: fn(&(f32, f32)) -> f32| corners.iter().map(of).fold(f32::MAX, f32::min);
        let most = |of: fn(&(f32, f32)) -> f32| corners.iter().map(of).fold(f32::MIN, f32::max);
        Extent { left: least(|at| at.0), top: least(|at| at.1), right: most(|at| at.0), bottom: most(|at| at.1) }
    }

    // Pulled by a corner to the mouse. The corner across from it stays where it is.
    pub fn pulled(self, corner: (f32, f32), to: (f32, f32), keeps_shape: bool, least: (f32, f32)) -> Spot {
        let anchor = self.point(-corner.0, -corner.1);
        let (dx, dy) = turned((to.0 - anchor.0, to.1 - anchor.1), -self.turn);
        let (dx, dy) = (dx * corner.0, dy * corner.1);
        let (w, h) = if keeps_shape {
            let by = (dx * self.w + dy * self.h) / (self.w * self.w + self.h * self.h);
            let by = by.max(least.0 / self.w.min(self.h));
            (self.w * by, self.h * by)
        } else {
            (dx.max(least.0), dy.max(least.1))
        };
        let (mx, my) = turned((corner.0 * w / 2.0, corner.1 * h / 2.0), self.turn);
        Spot { x: anchor.0 + mx, y: anchor.1 + my, w, h, ..self }
    }
}

// How far it is turned when its handle is at that point. It catches at the straight angles.
pub fn turn_to(middle: (f32, f32), to: (f32, f32), free: bool) -> f32 {
    let turn = (to.1 - middle.1).atan2(to.0 - middle.0).to_degrees() + 90.0;
    let straight = (turn / 90.0).round() * 90.0;
    let turn = if !free && (turn - straight).abs() < 3.0 { straight } else { turn };
    (turn + 540.0).rem_euclid(360.0) - 180.0
}

// A line that shows what a moving thing has lined up with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Guide {
    Down(f32),
    Across(f32),
}

// How far to nudge something so it lines up with the page or with something else, and the lines that show it.
pub fn line_up(moving: Extent, others: &[Extent], page: Page, inset: f32) -> ((f32, f32), Vec<Guide>) {
    let nearest = |mine: [f32; 3], theirs: Vec<f32>| {
        let gaps = theirs.into_iter().flat_map(|at| mine.map(|edge| (at - edge, at)));
        gaps.filter(|(gap, _)| gap.abs() <= SNAPS_WITHIN).min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()))
    };
    let mut across = vec![page.w / 2.0, inset, page.w - inset];
    let mut down = vec![page.h / 2.0, inset, page.h - inset];
    for other in others {
        across.extend([other.left, (other.left + other.right) / 2.0, other.right]);
        down.extend([other.top, (other.top + other.bottom) / 2.0, other.bottom]);
    }
    let x = nearest([moving.left, (moving.left + moving.right) / 2.0, moving.right], across);
    let y = nearest([moving.top, (moving.top + moving.bottom) / 2.0, moving.bottom], down);
    let guides = x.map(|(_, at)| Guide::Down(at)).into_iter().chain(y.map(|(_, at)| Guide::Across(at))).collect();
    ((x.map_or(0.0, |(gap, _)| gap), y.map_or(0.0, |(gap, _)| gap)), guides)
}

impl Thing {
    pub fn spot(&self, page: Page) -> Spot {
        self.what.spot(self.at, page)
    }

    pub fn put(&mut self, spot: Spot, page: Page) {
        self.at = self.what.place(spot, page);
    }

    pub fn turns(&self) -> bool {
        matches!(self.what, What::Picture(_))
    }

    pub fn least(&self) -> (f32, f32) {
        (LEAST, LEAST)
    }

    // A new look, with the photo itself staying where and as big as it was.
    pub fn restyle(&mut self, look: Look, page: Page) {
        let spot = self.spot(page);
        if let What::Picture(was) = &self.what {
            let spot = refit(spot, was, &look);
            self.what = What::Picture(look);
            self.put(spot, page);
        }
    }
}

// Where a picture is with another look, seen from the photo in it.
pub fn refit(spot: Spot, was: &Look, now: &Look) -> Spot {
    let scale = spot.w / was.size().0;
    let sinks = |look: &Look| (look.edges().1 - look.edges().2) / 2.0;
    let (dx, dy) = turned((0.0, (sinks(was) - sinks(now)) * scale), spot.turn);
    let (w, h) = now.size();
    Spot { x: spot.x + dx, y: spot.y + dy, w: w * scale, h: h * scale, turn: spot.turn }
}

impl What {
    pub fn spot(&self, at: Place, page: Page) -> Spot {
        let (w, h) = match self {
            What::Widget(_) => (at.w * page.unit(), at.h * page.unit()),
            What::Icon(_) => (at.w * page.unit(), at.w * page.unit()),
            What::Picture(look) => {
                let (w, h) = look.size();
                (at.w * page.unit(), at.w * page.unit() * h / w)
            }
        };
        Spot { x: at.x * page.w, y: at.y * page.h, w, h, turn: at.turn }
    }

    fn place(&self, spot: Spot, page: Page) -> Place {
        let (w, h) = match self {
            What::Widget(_) => (spot.w / page.unit(), spot.h / page.unit()),
            What::Icon(_) | What::Picture(_) => (spot.w / page.unit(), 0.0),
        };
        Place { x: spot.x / page.w, y: spot.y / page.h, w, h, turn: spot.turn }
    }

    // How big it is when it is first put on Home.
    fn first_size(&self) -> (f32, f32) {
        match self {
            What::Widget(widget) => widget.share(),
            What::Icon(_) => (0.066, 0.0),
            What::Picture(look) => (look.size().0 / DRAWN_W, 0.0),
        }
    }
}

// Something that is off, as it really is now, or as it was picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Shows<T> {
    #[default]
    Off,
    Live,
    At(T),
}

// The hour and the weather over the wallpaper.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outside {
    pub hour: Shows<f32>,
    pub weather: Shows<Falls>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    // Drawn in this order, the last one on top.
    pub things: Vec<Thing>,
    pub wallpaper: Source,
    // The user's own ones, the newest first.
    #[serde(default)]
    pub walls: Vec<Source>,
    #[serde(default)]
    pub outside: Outside,
    // Whether one that moves stands still. Without a word on it, it does when Windows shows less movement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still: Option<bool>,
    // How new pictures are dressed.
    #[serde(default)]
    pub comes_in: Style,
    // Where the user's own pictures were taken from, by the name of our copy.
    #[serde(default)]
    came_from: BTreeMap<String, String>,
    pub made: u32,
}

impl Board {
    // Home as it is the first time.
    pub fn first() -> Board {
        let mut board = Board {
            things: Vec::new(),
            wallpaper: Source::art("wall-dusk"),
            walls: Vec::new(),
            outside: Outside::default(),
            still: None,
            comes_in: Style::default(),
            came_from: BTreeMap::new(),
            made: 0,
        };
        let art = |name: &str, shape| What::Picture(Look::new(Source::art(name), shape, Style::bare()));
        let lake = Look { below: "lake day, august".into(), ..Look::new(Source::art("art-lake"), 1.0, Style::default()) };
        let widget = |screen, size| What::Widget(Widget::new(screen, size));
        // The middle of each on the page they were drawn on, and how wide a picture is.
        for (what, x, y, w, turn) in [
            (widget(Screen::Weather, Size::Wide), 240.0, 115.0, 0.0, 0.0),
            (art("art-poster", 2.0 / 3.0), 566.0, 184.0, 176.0, -2.2),
            (widget(Screen::Notebook, Size::Big), 830.0, 164.0, 0.0, 0.0),
            (What::Picture(lake), 1088.0, 160.0, 204.0, 3.5),
            (widget(Screen::Moods, Size::Small), 132.0, 281.0, 0.0, 0.0),
            (widget(Screen::Clock, Size::Small), 348.0, 281.0, 0.0, 0.0),
            (widget(Screen::Habits, Size::Wide), 240.0, 447.0, 0.0, 0.0),
            (widget(Screen::Calendar, Size::Big), 610.0, 478.0, 0.0, 0.0),
            (art("art-sticker", 1.0), 862.0, 414.0, 104.0, 8.0),
            (art("art-flowers", 8.0 / 15.0), 1074.0, 474.0, 172.0, -2.5),
        ] {
            let (w, h) = if let What::Widget(widget) = &what { widget.share() } else { (w / DRAWN_W, 0.0) };
            board.add(what, Place { x: x / DRAWN_W, y: y / DRAWN_H, w, h, turn });
        }
        board
    }

    // A widget from before they came in sizes becomes the one it looks most like.
    pub fn settle(&mut self) {
        for thing in &mut self.things {
            let What::Widget(widget) = &mut thing.what else { continue };
            let ((w, h), (is_w, is_h)) = (widget.share(), (thing.at.w, thing.at.h));
            if (w - is_w).abs() + (h - is_h).abs() > 0.001 {
                widget.size = Size::nearest(widget.screen.sizes(widget.face), (is_w * DRAWN_W, is_h * DRAWN_H));
                (thing.at.w, thing.at.h) = widget.share();
            }
        }
    }

    // It stays where its middle is, or where the corner across from the one that is pulled is.
    pub fn set_widget(&mut self, id: u32, to: Widget, pulled: Option<(f32, f32)>, page: Page) {
        let Some(thing) = self.thing_mut(id).filter(|thing| matches!(thing.what, What::Widget(_))) else { return };
        let was = thing.spot(page);
        thing.what = What::Widget(to);
        (thing.at.w, thing.at.h) = to.share();
        if let Some((x, y)) = pulled {
            let now = thing.spot(page);
            thing.at.x += x * (now.w - was.w) / 2.0 / page.w;
            thing.at.y += y * (now.h - was.h) / 2.0 / page.h;
        }
    }

    // ---- wallpapers ----

    // The newest comes first, and one that was there already comes to the front.
    pub fn add_wall(&mut self, wall: Source) {
        self.walls.retain(|known| *known != wall);
        self.walls.insert(0, wall.clone());
        self.wallpaper = wall;
    }

    // What was on gives way to the one that comes after it, or to the first that comes with Bombers.
    pub fn drop_wall(&mut self, wall: &Source, first: Source) {
        let Some(nth) = self.walls.iter().position(|known| known == wall) else { return };
        self.walls.remove(nth);
        if self.wallpaper == *wall {
            self.wallpaper = self.walls.get(nth.min(self.walls.len().saturating_sub(1))).cloned().unwrap_or(first);
        }
    }

    // ---- several as one ----

    // All it was put together with, and itself.
    pub fn with(&self, id: u32) -> Vec<u32> {
        match self.thing(id).and_then(|thing| thing.with) {
            Some(with) => self.things.iter().filter(|thing| thing.with == Some(with)).map(|thing| thing.id).collect(),
            None => vec![id],
        }
    }

    // Whether they are all there is of one of those.
    pub fn is_one(&self, ids: &[u32]) -> bool {
        ids.len() > 1 && ids.first().is_some_and(|id| {
            let all = self.with(*id);
            all.len() == ids.len() && all.iter().all(|id| ids.contains(id))
        })
    }

    pub fn put_together(&mut self, ids: &[u32]) {
        self.made += 1;
        let (with, opens) = (self.made, ids.iter().find_map(|id| self.thing(*id)?.opens.clone()));
        for id in ids {
            if let Some(thing) = self.thing_mut(*id) {
                thing.with = Some(with);
            }
        }
        self.set_opens(ids, opens);
    }

    pub fn take_apart(&mut self, ids: &[u32]) {
        for thing in self.things.iter_mut().filter(|thing| ids.contains(&thing.id)) {
            thing.with = None;
        }
    }

    pub fn came_from(&self, source: &Source) -> Option<&Path> {
        match source {
            Source::File(name) => self.came_from.get(name).map(Path::new),
            Source::Art(_) | Source::Words(_) => None,
        }
    }

    // The last place, if it was taken from several.
    pub fn remember(&mut self, source: &Source, path: &Path) {
        if let (Source::File(name), Some(path)) = (source, path.to_str()) {
            self.came_from.insert(name.clone(), path.into());
        }
    }

    fn add(&mut self, what: What, at: Place) -> u32 {
        self.made += 1;
        self.things.push(Thing { id: self.made, what, at, with: None, opens: None, page: None });
        self.made
    }

    pub fn put_new(&mut self, what: What, (x, y): (f32, f32), page: Page) -> u32 {
        let (w, h) = what.first_size();
        self.add(what, Place { x: x / page.w, y: y / page.h, w, h, turn: 0.0 })
    }

    pub fn put_page(&mut self, page: String, at: (f32, f32), on: Page) -> u32 {
        let id = self.put_new(What::Widget(Widget::new(Screen::Notebook, Size::Big)), at, on);
        self.say_page(id, Some(page));
        id
    }

    fn say_page(&mut self, id: u32, page: Option<String>) {
        if let Some(thing) = self.thing_mut(id) {
            thing.page = page;
        }
    }

    // What was put together stays so, and has nothing to do with what it was copied from.
    pub fn copy(&mut self, ids: &[u32], page: Page) -> Vec<u32> {
        let mut groups: BTreeMap<u32, u32> = BTreeMap::new();
        let all: Vec<Thing> = self.things.iter().filter(|thing| ids.contains(&thing.id)).cloned().collect();
        let mut fresh = Vec::new();
        for Thing { what, mut at, with, opens, page: shows, .. } in all {
            at.x += 18.0 / page.w;
            at.y += 18.0 / page.h;
            let id = self.add(what, at);
            let with = with.map(|with| *groups.entry(with).or_insert_with(|| {
                self.made += 1;
                self.made
            }));
            if let Some(thing) = self.thing_mut(id) {
                (thing.with, thing.opens, thing.page) = (with, opens, shows);
            }
            fresh.push(id);
        }
        fresh
    }

    pub fn thing(&self, id: u32) -> Option<&Thing> {
        self.things.iter().find(|thing| thing.id == id)
    }

    pub fn thing_mut(&mut self, id: u32) -> Option<&mut Thing> {
        self.things.iter_mut().find(|thing| thing.id == id)
    }

    // A widget opens what it shows.
    pub fn set_opens(&mut self, ids: &[u32], opens: Option<Do>) {
        for thing in self.things.iter_mut().filter(|thing| ids.contains(&thing.id) && matches!(thing.what, What::Picture(_))) {
            thing.opens = opens.clone();
        }
    }

    // The widget of that part, the one on top. A page that was put here by itself doesn't count.
    pub fn widget(&self, screen: Screen) -> Option<(u32, Widget)> {
        self.things.iter().rev().filter(|thing| thing.page.is_none()).find_map(|thing| match thing.what {
            What::Widget(widget) if widget.screen == screen => Some((thing.id, widget)),
            _ => None,
        })
    }

    // The one on top at that point.
    pub fn hit(&self, page: Page, (x, y): (f32, f32)) -> Option<u32> {
        self.things.iter().rev().find(|thing| thing.spot(page).has(x, y)).map(|thing| thing.id)
    }

    pub fn raise(&mut self, ids: &[u32], up: bool) {
        self.things.sort_by_key(|thing| ids.contains(&thing.id) == up);
    }

    // Nothing gets lost off the page: its middle stays on it.
    pub fn keep_in(&mut self, ids: &[u32]) {
        for thing in self.things.iter_mut().filter(|thing| ids.contains(&thing.id)) {
            thing.at.x = thing.at.x.clamp(0.0, 1.0);
            thing.at.y = thing.at.y.clamp(0.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Page = Page { w: 1218.0, h: 687.0 };

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).hypot(a.1 - b.1) < 0.05
    }

    #[test]
    fn a_picture_that_opens_something_is_kept_and_copied_so() {
        let mut board = Board::first();
        let of = |board: &Board, is_picture: bool| board.things.iter().find(|thing| matches!(thing.what, What::Picture(_)) == is_picture).unwrap().id;
        let (picture, widget) = (of(&board, true), of(&board, false));
        board.set_opens(&[picture, widget], Do::read("open weather"));
        assert!(board.thing(widget).unwrap().opens.is_none());
        let copy = board.copy(&[picture], PAGE)[0];
        assert_eq!(board.thing(copy).unwrap().opens, Do::read("open weather"));
        let again: Board = serde_json::from_str(&serde_json::to_string(&board).unwrap()).unwrap();
        assert_eq!(again, board);
    }

    #[test]
    fn several_things_are_one_until_they_are_taken_apart() {
        let mut board = Board::first();
        let pictures: Vec<u32> = board.things.iter().filter(|thing| matches!(thing.what, What::Picture(_))).map(|thing| thing.id).take(2).collect();
        assert_eq!((board.with(pictures[0]), board.is_one(&pictures)), (vec![pictures[0]], false));
        board.set_opens(&pictures[1..], Do::read("open money"));
        board.put_together(&pictures);
        // What one of them opened, all of it opens.
        assert!(pictures.iter().all(|id| board.thing(*id).unwrap().opens == Do::read("open money")));
        assert_eq!((board.with(pictures[1]), board.is_one(&pictures), board.is_one(&pictures[1..])), (pictures.clone(), true, false));
        let copies = board.copy(&pictures, PAGE);
        assert!(board.is_one(&copies) && board.is_one(&pictures));
        board.take_apart(&pictures);
        assert!(!board.is_one(&pictures) && board.is_one(&copies));
    }

    #[test]
    fn a_widget_of_any_size_becomes_one_of_those_it_comes_in() {
        assert_eq!([(300.0, 220.0), (200.0, 130.0), (500.0, 160.0)].map(|is| Size::nearest(&Size::ALL, is)), [Size::Big, Size::Small, Size::Wide]);
        let old = r#"{ "things": [{ "id": 3, "what": { "Widget": "Weather" }, "at": { "x": 0.2, "y": 0.3, "w": 0.17, "h": 0.2, "turn": 0.0 } }],
            "wallpaper": { "Art": "wall-sea" }, "made": 3 }"#;
        let mut board: Board = serde_json::from_str(old).unwrap();
        board.settle();
        let (id, widget) = board.widget(Screen::Weather).unwrap();
        assert_eq!((id, widget), (3, Widget::new(Screen::Weather, Size::Small)));
        assert!(near((board.things[0].spot(PAGE).w, board.things[0].spot(PAGE).h), (192.0, 142.0)));
        assert!(near((board.things[0].at.x, board.things[0].at.y), (0.2, 0.3)));
        // Pulled by its lower right corner, the upper left one stays.
        let was = board.things[0].spot(PAGE).point(-1.0, -1.0);
        board.set_widget(3, Widget { size: Size::Wide, ..widget }, Some((1.0, 1.0)), PAGE);
        assert!(near(board.things[0].spot(PAGE).point(-1.0, -1.0), was));
        let mut again = board.clone();
        again.settle();
        assert_eq!(again, board);
    }

    #[test]
    fn every_wallpaper_stays_until_it_is_taken_off() {
        let (one, two, first) = (Source::File("1.png".into()), Source::File("2.gif".into()), Source::art("wall-dusk"));
        let mut board = Board::first();
        board.add_wall(one.clone());
        board.add_wall(two.clone());
        assert_eq!((&board.walls, &board.wallpaper), (&vec![two.clone(), one.clone()], &two));
        board.drop_wall(&two, first.clone());
        assert_eq!((board.walls.len(), &board.wallpaper), (1, &one));
        board.drop_wall(&one, first.clone());
        assert_eq!((board.walls.len(), &board.wallpaper), (0, &first));
    }

    #[test]
    fn a_turned_picture_is_hit_where_it_is_drawn() {
        let spot = Spot { x: 100.0, y: 100.0, w: 100.0, h: 20.0, turn: 90.0 };
        assert!(spot.has(100.0, 145.0));
        assert!(!spot.has(145.0, 100.0));
        assert!(near(spot.point(1.0, 0.0), (100.0, 150.0)));
    }

    #[test]
    fn pulling_a_corner_leaves_the_one_across_alone() {
        let spot = Spot { x: 300.0, y: 200.0, w: 120.0, h: 80.0, turn: 30.0 };
        let anchor = spot.point(-1.0, -1.0);
        let free = spot.pulled((1.0, 1.0), (460.0, 330.0), false, (10.0, 10.0));
        assert!(near(free.point(-1.0, -1.0), anchor));
        assert!(near(free.point(1.0, 1.0), (460.0, 330.0)));
        let kept = spot.pulled((1.0, 1.0), (460.0, 330.0), true, (10.0, 10.0));
        assert!(near(kept.point(-1.0, -1.0), anchor));
        assert!((kept.w / kept.h - 1.5).abs() < 0.001);
        let small = spot.pulled((1.0, 1.0), anchor, true, (44.0, 44.0));
        assert!((small.h - 44.0).abs() < 0.01);
    }

    #[test]
    fn turning_catches_when_straight() {
        assert_eq!(turn_to((0.0, 0.0), (0.0, -50.0), false), 0.0);
        assert_eq!(turn_to((0.0, 0.0), (50.0, 1.0), false), 90.0);
        assert!((turn_to((0.0, 0.0), (50.0, 1.0), true) - 91.146).abs() < 0.01);
    }

    #[test]
    fn things_line_up_with_each_other_and_the_page() {
        let moving = Extent { left: 103.0, top: 300.0, right: 203.0, bottom: 400.0 };
        let other = Extent { left: 100.0, top: 20.0, right: 180.0, bottom: 60.0 };
        let ((dx, dy), guides) = line_up(moving, &[other], PAGE, 8.0);
        // The page's middle is 6.5 away, just too far to catch.
        assert_eq!((dx, dy), (-3.0, 0.0));
        assert_eq!(guides, [Guide::Down(100.0)]);
    }

    #[test]
    fn words_thicken_one_edge_and_the_photo_stays() {
        let mut board = Board::first();
        let id = board.put_new(What::Picture(Look::new(Source::art("art-lake"), 1.0, Style::default())), (600.0, 300.0), PAGE);
        let thing = board.thing_mut(id).unwrap();
        thing.at.turn = 25.0;
        let photo = |thing: &Thing| {
            let (spot, What::Picture(look)) = (thing.spot(PAGE), &thing.what) else { unreachable!() };
            let sinks = (look.edges().1 - look.edges().2) / 2.0;
            spot.point(0.0, sinks * 2.0 / look.size().1)
        };
        let was = (photo(thing), thing.spot(PAGE).w);
        let What::Picture(look) = thing.what.clone() else { unreachable!() };
        thing.restyle(Look { below: "hello".into(), ..look }, PAGE);
        assert!(near(photo(thing), was.0));
        assert!((thing.spot(PAGE).w - was.1).abs() < 0.01);
        assert!((thing.spot(PAGE).h - 232.0).abs() < 0.1);
    }

    #[test]
    fn a_board_comes_back_as_it_was_saved() {
        let board = Board::first();
        let saved = serde_json::to_string(&board).unwrap();
        assert_eq!(serde_json::from_str::<Board>(&saved).unwrap(), board);
    }

    #[test]
    fn a_picture_knows_the_file_it_came_from() {
        let mut board = Board::first();
        let (one, other) = (Source::File("a.png".into()), Source::File("b.png".into()));
        for folder in ["C:/old/lake.png", "C:/photos/lake.png"] {
            board.remember(&one, Path::new(folder));
        }
        board.remember(&Source::art("art-lake"), Path::new("C:/not/ours.png"));
        let board: Board = serde_json::from_str(&serde_json::to_string(&board).unwrap()).unwrap();
        assert_eq!(board.came_from(&one), Some(Path::new("C:/photos/lake.png")));
        assert_eq!((board.came_from(&other), board.came_from(&Source::art("art-lake"))), (None, None));
    }

    #[test]
    fn a_board_from_before_the_styles_still_opens() {
        let old = r#"{ "things": [{ "id": 17, "what": { "Picture": { "source": { "File": "a.png" }, "shape": 1.1456212, "frame": 1,
            "above": "", "below": "hello", "tape": true } }, "at": { "x": 0.8, "y": 0.3, "w": 0.2, "h": 0.0, "turn": 13.4 } },
            { "id": 9, "what": { "Picture": { "source": { "Art": "art-flowers" }, "shape": 0.5, "frame": null, "above": "",
            "below": "", "tape": false } }, "at": { "x": 0.5, "y": 0.5, "w": 0.1, "h": 0.0, "turn": 0.0 } }],
            "wallpaper": { "Art": "wall-sea" }, "made": 17 }"#;
        let board: Board = serde_json::from_str(old).unwrap();
        let style = |nth: usize| if let What::Picture(look) = &board.things[nth].what { look.style.clone() } else { unreachable!() };
        assert_eq!(style(0), Style { frame: Some(1), ..Style::default() });
        assert_eq!(style(1), Style::bare());
        assert_eq!(board.comes_in, Style::default());
    }

    #[test]
    fn the_border_changes_round_the_photo() {
        let mut look = Look::new(Source::art("art-lake"), 1.5, Style::default());
        let (w, h) = look.size();
        look.style.border = 2.0;
        assert!(near(look.size(), (w - 20.0, h - 20.0)));
        look.style.cut = Cut::Round;
        look.below = "not on a round one".into();
        assert!(near(look.size(), (PHOTO + 4.0, PHOTO + 4.0)));
    }

    #[test]
    fn tape_stays_where_it_is_put() {
        let mut look = Look::new(Source::art("art-lake"), 1.0, Style::default());
        let spot = Spot { x: 300.0, y: 200.0, w: look.size().0 * 1.5, h: look.size().1 * 1.5, turn: 20.0 };
        let was = look.tape_on(spot).unwrap();
        let to = Spot { x: was.x + 40.0, y: was.y + 60.0, ..was };
        look.put_tape(spot, to);
        assert!(near((look.tape_on(spot).unwrap().x, look.tape_on(spot).unwrap().y), (to.x, to.y)));
        let stays = to.point(-1.0, 0.0);
        look.put_tape(spot, to.end_pulled(1.0, (to.x + 70.0, to.y + 30.0)));
        let now = look.tape_on(spot).unwrap();
        assert!(near(now.point(-1.0, 0.0), stays) && near(now.point(1.0, 0.0), (to.x + 70.0, to.y + 30.0)));
    }

    #[test]
    fn a_turned_edge_is_written_on_where_it_shows() {
        let look = Look { below: "hello".into(), ..Look::new(Source::art("art-lake"), 1.0, Style::default()) };
        let spot = Spot { x: 300.0, y: 200.0, w: look.size().0, h: look.size().1, turn: 90.0 };
        let line = look.from_card(spot, (30.0, look.line(Side::Below)));
        assert_eq!(look.edge_at(spot, line), Some(Side::Below));
        assert!(near(look.on_card(spot, line), (30.0, look.line(Side::Below))));
        assert_eq!(look.edge_at(spot, (300.0, 200.0)), None);
    }

    #[test]
    fn raising_changes_only_the_order() {
        let mut board = Board::first();
        board.raise(&[1, 3], true);
        let order: Vec<_> = board.things.iter().map(|thing| thing.id).collect();
        assert_eq!(order, [2, 4, 5, 6, 7, 8, 9, 10, 1, 3]);
        board.raise(&[9], false);
        assert_eq!(board.things[0].id, 9);
    }
}
