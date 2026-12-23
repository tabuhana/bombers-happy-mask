// What is on Home and where. Places are shares of the page, so Home keeps its shape when the window changes size.

use serde::{Deserialize, Serialize};

use crate::screens::Screen;

// The page the sizes below were drawn on.
const DRAWN_W: f32 = 1218.0;
const DRAWN_H: f32 = 687.0;

// A framed picture in its own unit, where the photo is as big as this square, whatever its shape.
const PHOTO: f32 = 176.0;
const EDGE: f32 = 12.0;
// The edge with words on it.
const LIP: f32 = 44.0;

pub const LEAST_WIDGET: (f32, f32) = (192.0, 142.0);
const LEAST_OTHER: f32 = 44.0;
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
    // Only a widget has one of its own. Everything else keeps its shape.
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
}

impl Source {
    pub fn art(name: &str) -> Source {
        Source::Art(name.into())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub source: Source,
    // The photo's width over its height.
    pub shape: f32,
    // Which frame, or none.
    pub frame: Option<usize>,
    pub above: String,
    pub below: String,
    pub tape: bool,
}

impl Look {
    pub fn bare(source: Source, shape: f32) -> Look {
        Look { source, shape, frame: None, above: String::new(), below: String::new(), tape: false }
    }

    pub fn framed(source: Source, shape: f32) -> Look {
        Look { frame: Some(0), tape: true, ..Look::bare(source, shape) }
    }

    pub fn photo(&self) -> (f32, f32) {
        (PHOTO * self.shape.sqrt(), PHOTO / self.shape.sqrt())
    }

    // How wide the frame is on the sides, above and below.
    pub fn edges(&self) -> (f32, f32, f32) {
        if self.frame.is_none() {
            return (0.0, 0.0, 0.0);
        }
        let edge = |words: &str| if words.is_empty() { EDGE } else { LIP };
        (EDGE, edge(&self.above), edge(&self.below))
    }

    pub fn size(&self) -> (f32, f32) {
        let ((w, h), (side, above, below)) = (self.photo(), self.edges());
        (w + side * 2.0, h + above + below)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum What {
    Widget(Screen),
    Icon(Screen),
    Picture(Look),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thing {
    pub id: u32,
    pub what: What,
    pub at: Place,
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

    pub fn has(self, x: f32, y: f32) -> bool {
        let (x, y) = turned((x - self.x, y - self.y), -self.turn);
        x.abs() <= self.w / 2.0 && y.abs() <= self.h / 2.0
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

    pub fn keeps_shape(&self) -> bool {
        !matches!(self.what, What::Widget(_))
    }

    pub fn turns(&self) -> bool {
        matches!(self.what, What::Picture(_))
    }

    pub fn least(&self) -> (f32, f32) {
        if self.keeps_shape() { (LEAST_OTHER, LEAST_OTHER) } else { LEAST_WIDGET }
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
            What::Widget(_) => (at.w * page.w, at.h * page.h),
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
            What::Widget(_) => (spot.w / page.w, spot.h / page.h),
            What::Icon(_) | What::Picture(_) => (spot.w / page.unit(), 0.0),
        };
        Place { x: spot.x / page.w, y: spot.y / page.h, w, h, turn: spot.turn }
    }

    // How big it is when it is first put on Home.
    fn first_size(&self) -> (f32, f32) {
        match self {
            What::Widget(Screen::Weather) => (0.25, 0.31),
            What::Widget(Screen::Moods) => (0.21, 0.27),
            What::Widget(Screen::Food | Screen::Calendar) => (0.24, 0.36),
            What::Widget(_) => (0.2, 0.37),
            What::Icon(_) => (0.066, 0.0),
            What::Picture(look) => (look.size().0 / DRAWN_W, 0.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    // Drawn in this order, the last one on top.
    pub things: Vec<Thing>,
    pub wallpaper: Source,
    made: u32,
}

impl Board {
    // Home as it is the first time.
    pub fn first() -> Board {
        let mut board = Board { things: Vec::new(), wallpaper: Source::art("wall-dusk"), made: 0 };
        let art = |name: &str, shape| What::Picture(Look::bare(Source::art(name), shape));
        let lake = Look { below: "lake day, august".into(), ..Look::framed(Source::art("art-lake"), 1.0) };
        for (what, x, y, w, h, turn) in [
            (What::Widget(Screen::Weather), 0.16, 0.215, 0.25, 0.31, 0.0),
            (art("art-poster", 2.0 / 3.0), 0.3825, 0.26, 0.155, 0.0, -2.2),
            (What::Widget(Screen::Gifts), 0.5775, 0.26, 0.185, 0.36, 0.0),
            (What::Picture(lake), 0.785, 0.24, 0.17, 0.0, 3.5),
            (art("art-sticker", 1.0), 0.286, 0.415, 0.073, 0.0, 8.0),
            (What::Widget(Screen::Moods), 0.155, 0.565, 0.21, 0.27, 0.0),
            (What::Widget(Screen::Food), 0.4175, 0.7, 0.275, 0.36, 0.0),
            (What::Widget(Screen::Piranesi), 0.685, 0.68, 0.2, 0.38, 0.0),
            (art("art-flowers", 8.0 / 15.0), 0.8825, 0.695, 0.141, 0.0, -2.5),
            (What::Icon(Screen::Notebook), 0.1, 0.83, 0.066, 0.0, 0.0),
            (What::Icon(Screen::Calendar), 0.185, 0.83, 0.066, 0.0, 0.0),
        ] {
            board.add(what, Place { x, y, w, h, turn });
        }
        board
    }

    fn add(&mut self, what: What, at: Place) -> u32 {
        self.made += 1;
        self.things.push(Thing { id: self.made, what, at });
        self.made
    }

    pub fn put_new(&mut self, what: What, (x, y): (f32, f32), page: Page) -> u32 {
        let (w, h) = what.first_size();
        self.add(what, Place { x: x / page.w, y: y / page.h, w, h, turn: 0.0 })
    }

    pub fn copy(&mut self, id: u32, page: Page) -> Option<u32> {
        let Thing { what, mut at, .. } = self.thing(id)?.clone();
        at.x += 18.0 / page.w;
        at.y += 18.0 / page.h;
        Some(self.add(what, at))
    }

    pub fn thing(&self, id: u32) -> Option<&Thing> {
        self.things.iter().find(|thing| thing.id == id)
    }

    pub fn thing_mut(&mut self, id: u32) -> Option<&mut Thing> {
        self.things.iter_mut().find(|thing| thing.id == id)
    }

    pub fn has(&self, what: &What) -> bool {
        self.things.iter().any(|thing| thing.what == *what)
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
        let id = board.put_new(What::Picture(Look::framed(Source::art("art-lake"), 1.0)), (600.0, 300.0), PAGE);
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
    fn raising_changes_only_the_order() {
        let mut board = Board::first();
        board.raise(&[1, 3], true);
        let order: Vec<_> = board.things.iter().map(|thing| thing.id).collect();
        assert_eq!(order, [2, 4, 5, 6, 7, 8, 9, 10, 11, 1, 3]);
        board.raise(&[11], false);
        assert_eq!(board.things[0].id, 11);
    }
}
