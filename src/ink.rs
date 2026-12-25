// Drawing by hand: how the mouse becomes a line, and how lines become a picture. The picture is kept in small tiles, so a page
// can be as long as it likes and only what changed is made again. How a line feels is that of Bombers' Scratch Pad.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use bombers_shared::parts::{Pen, Stroke};
use gpui::prelude::*;
use gpui::{Bounds, Corners, Pixels, RenderImage, Rgba, canvas, point, px, size};
use image::{Frame, RgbaImage};

const TILE: i32 = 256;
// Points are never closer than this. Closer ones are only a hand that shakes.
const CLOSEST: f32 = 1.1;
// As thin as a pen gets when it is hardly pressed.
const THINNEST: f32 = 0.42;
// So far apart are the dabs of a brush, of how wide it is.
const DABS: f32 = 0.08;

// ---- the hand ----

// Takes what the mouse did and says where the line goes: calmer than the hand, and thinner where it is fast.
pub struct Hand {
    points: Vec<f32>,
    // A brush doesn't get thinner.
    is_steady: bool,
    at: (f32, f32),
    hard: f32,
    speed: f32,
    last: ((f32, f32), Instant),
}

impl Hand {
    pub fn down(at: (f32, f32), pen: Pen, now: Instant) -> Hand {
        let is_steady = !matches!(pen, Pen::Pen);
        let hard = if is_steady { 1.0 } else { 0.62 };
        Hand { points: vec![at.0, at.1, hard], is_steady, at, hard, speed: 0.0, last: (at, now) }
    }

    // Whether the line got longer.
    pub fn go(&mut self, to: (f32, f32), now: Instant) -> bool {
        let (from, before) = std::mem::replace(&mut self.last, (to, now));
        let took = (now - before).as_secs_f32() * 1000.0;
        self.speed += (far(from, to) / took.max(1.0) - self.speed) * 0.3;
        // A quick hand is followed closely, and a slow one shakes.
        let follows = (0.32 + self.speed * 0.5).clamp(0.32, 0.9);
        self.at.0 += (to.0 - self.at.0) * follows;
        self.at.1 += (to.1 - self.at.1) * follows;
        if !self.is_steady {
            self.hard += ((1.1 - self.speed * 0.5).clamp(0.4, 1.0) - self.hard) * 0.2;
        }
        let goes_on = far(self.end(), self.at) >= CLOSEST;
        if goes_on {
            self.points.extend([self.at.0, self.at.1, self.hard]);
        }
        goes_on
    }

    // It ends right where the hand let go.
    pub fn up(mut self) -> Vec<f32> {
        let to = self.last.0;
        if far(self.end(), to) > 0.4 {
            self.points.extend([to.0, to.1, self.hard]);
        }
        self.points
    }

    pub fn points(&self) -> &[f32] {
        &self.points
    }

    fn end(&self) -> (f32, f32) {
        let n = self.points.len();
        (self.points[n - 3], self.points[n - 2])
    }
}

fn far(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

// ---- a line ----

#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    x: f32,
    y: f32,
    hard: f32,
}

impl Spot {
    fn to(self, other: Spot, along: f32) -> Spot {
        let mix = |a: f32, b: f32| a + (b - a) * along;
        Spot { x: mix(self.x, other.x), y: mix(self.y, other.y), hard: mix(self.hard, other.hard) }
    }

    fn far(self, other: Spot) -> f32 {
        far((self.x, self.y), (other.x, other.y))
    }
}

// The way round one point, from halfway before it to halfway behind it, so the line has no corners.
fn bend(all: &[Spot], nth: usize) -> Vec<Spot> {
    let (at, last) = (all[nth], all.len() - 1);
    let from = if nth == 0 { at } else { all[nth - 1].to(at, 0.5) };
    let to = if nth == last { at } else { at.to(all[nth + 1], 0.5) };
    let steps = ((from.far(at) + at.far(to)) / 2.0).ceil().clamp(1.0, 24.0) as usize;
    (0..=steps).map(|step| step as f32 / steps as f32).map(|along| from.to(at, along).to(at.to(to, along), along)).collect()
}

// How much of a dot is covered by something this far outside of it.
fn covers(outside: f32) -> f32 {
    (0.5 - outside).clamp(0.0, 1.0)
}

fn eased(along: f32) -> f32 {
    let along = along.clamp(0.0, 1.0);
    along * (2.0 - along)
}

// ---- the sheet ----

struct Tile {
    // Red, green, blue and how much there is of it, which the others are multiplied by.
    laid: Vec<u8>,
    // Where the line that is being drawn covers it.
    over: Vec<f32>,
    shown: Option<Arc<RenderImage>>,
}

impl Tile {
    fn new() -> Tile {
        Tile { laid: vec![0; (TILE * TILE * 4) as usize], over: Vec::new(), shown: None }
    }
}

#[derive(Clone, Copy)]
struct Paint {
    colour: [f32; 3],
    cover: f32,
    takes_away: bool,
}

// A line that isn't finished: how far it was laid.
#[derive(Default)]
struct Going {
    bends: usize,
    walked: f32,
    // Until the next dab.
    left: f32,
}

pub struct Sheet {
    // Dots to one of GPUI's points.
    scale: f32,
    // What a line without a colour gets.
    text: Rgba,
    tiles: BTreeMap<(i32, i32), Tile>,
    going: Option<(Going, Paint)>,
    // Pictures that nobody shows any more. Only the window can let go of them.
    gone: Vec<Arc<RenderImage>>,
}

impl Sheet {
    pub fn new(scale: f32, text: Rgba) -> Sheet {
        Sheet { scale, text, tiles: BTreeMap::new(), going: None, gone: Vec::new() }
    }

    pub fn is_for(&self, scale: f32, text: Rgba) -> bool {
        self.scale == scale && self.text == text
    }

    // Takes the pictures of the one before along, to be let go.
    pub fn instead_of(&mut self, other: &mut Sheet) {
        self.gone.append(&mut other.gone);
        self.gone.extend(std::mem::take(&mut other.tiles).into_values().filter_map(|tile| tile.shown));
    }

    // A whole line, which was drawn from that corner.
    pub fn lay(&mut self, stroke: &Stroke, corner: (f32, f32)) {
        self.going = None;
        if let Pen::Fill { within, across, down } = stroke.pen {
            return self.fill(stroke, corner, within, (across, down));
        }
        self.cover(stroke, corner, true);
        self.settle();
    }

    // The same line as before, with more of it. Once it is done, `lay` makes it for good.
    pub fn draw(&mut self, stroke: &Stroke, corner: (f32, f32)) {
        if !matches!(stroke.pen, Pen::Fill { .. }) {
            self.cover(stroke, corner, false);
        }
    }

    pub fn let_go(&mut self) {
        self.going = None;
        self.wipe();
    }

    fn paint_of(&self, stroke: &Stroke) -> Paint {
        let colour = stroke.colour.map_or([self.text.r, self.text.g, self.text.b], |colour| {
            let [_, r, g, b] = colour.0.to_be_bytes();
            [r, g, b].map(|part| f32::from(part) / 255.0)
        });
        Paint { colour, cover: stroke.cover.clamp(0.0, 1.0), takes_away: matches!(stroke.pen, Pen::Eraser { .. }) }
    }

    fn cover(&mut self, stroke: &Stroke, corner: (f32, f32), is_done: bool) {
        let scale = self.scale;
        let spots: Vec<Spot> = (stroke.points.chunks_exact(3))
            .map(|point| Spot { x: (point[0] + corner.0) * scale, y: (point[1] + corner.1) * scale, hard: point[2].clamp(0.0, 1.0) })
            .collect();
        let Some((&first, &last)) = spots.first().zip(spots.last()) else { return };
        let wide = (stroke.width * scale).max(0.8);
        let paint = self.paint_of(stroke);
        // The last bend still changes with the point that comes.
        let ends = if is_done { spots.len() } else { spots.len() - 1 };
        match stroke.pen {
            Pen::Line | Pen::Box { .. } | Pen::Oval { .. } => {
                self.wipe();
                self.going = Some((Going::default(), paint));
                match stroke.pen {
                    Pen::Box { is_filled } => self.shape(first, last, wide, is_filled, false),
                    Pen::Oval { is_filled } => self.shape(first, last, wide, is_filled, true),
                    _ => self.stretch((first, wide / 2.0), (last, wide / 2.0)),
                }
            }
            Pen::Pen | Pen::Marker => {
                if is_done {
                    self.wipe();
                }
                let (mut going, _) = self.going.take().unwrap_or((Going::default(), paint));
                let all: f32 = if is_done { (0..spots.len()).map(|nth| long(&bend(&spots, nth))).sum() } else { f32::INFINITY };
                let is_pen = matches!(stroke.pen, Pen::Pen);
                // It begins thinner and, once it is done, ends in a point.
                let (lead, tail) = ((wide * 1.4).min(all * 0.4), (wide * 4.0).min(all * 0.5));
                let half = |spot: Spot, walked: f32| {
                    let mut half = wide / 2.0;
                    if is_pen {
                        half *= THINNEST + (1.0 - THINNEST) * spot.hard;
                        if lead > 0.0 {
                            half *= 0.5 + 0.5 * eased(walked / lead);
                        }
                        if is_done && tail > 0.0 {
                            half *= 0.12 + 0.88 * eased((all - walked) / tail);
                        }
                    }
                    half.max(0.4)
                };
                if spots.len() == 1 {
                    let half = wide / 2.0 * if is_pen { THINNEST + (1.0 - THINNEST) * first.hard } else { 1.0 };
                    self.stretch((first, half.max(0.6)), (first, half.max(0.6)));
                } else {
                    for nth in going.bends..ends {
                        for pair in bend(&spots, nth).windows(2) {
                            let on = going.walked + pair[0].far(pair[1]);
                            self.stretch((pair[0], half(pair[0], going.walked)), (pair[1], half(pair[1], on)));
                            going.walked = on;
                        }
                        going.bends = nth + 1;
                    }
                }
                self.going = Some((going, paint));
            }
            Pen::Brush { soft, flow } | Pen::Eraser { soft, flow } => {
                if is_done {
                    self.wipe();
                }
                let (mut going, _) = self.going.take().unwrap_or((Going::default(), paint));
                let (step, soft, flow) = ((wide * DABS).max(0.7), soft.clamp(0.0, 1.0), flow.clamp(0.01, 1.0));
                let mut dab = |spot: Spot| self.dab(spot, wide / 2.0 * (THINNEST + (1.0 - THINNEST) * spot.hard), soft, flow);
                if going.bends == 0 && going.left == 0.0 {
                    dab(first);
                    going.left = step;
                }
                for nth in going.bends..ends {
                    for pair in bend(&spots, nth).windows(2) {
                        let long = pair[0].far(pair[1]);
                        let mut along = going.left;
                        while along <= long && long > 0.0 {
                            dab(pair[0].to(pair[1], along / long));
                            along += step;
                        }
                        going.left = along - long;
                    }
                    going.bends = nth + 1;
                }
                self.going = Some((going, paint));
            }
            Pen::Fill { .. } => {}
        }
    }

    // Every dot in there, with how much the line covers it already. It is told where the middle of the dot is.
    fn each(&mut self, [left, top, right, bottom]: [f32; 4], changes: impl Fn(f32, f32, f32) -> f32) {
        let (left, top) = (left.floor() as i32 - 1, top.floor() as i32 - 1);
        let (right, bottom) = (right.ceil() as i32 + 1, bottom.ceil() as i32 + 1);
        for down in top.div_euclid(TILE)..=bottom.div_euclid(TILE) {
            for across in left.div_euclid(TILE)..=right.div_euclid(TILE) {
                let (x, y) = (across * TILE, down * TILE);
                let tile = self.tiles.entry((across, down)).or_insert_with(Tile::new);
                tile.over.resize((TILE * TILE) as usize, 0.0);
                let mut is_changed = false;
                for row in (top - y).max(0)..(bottom - y).min(TILE) {
                    for column in (left - x).max(0)..(right - x).min(TILE) {
                        let over = &mut tile.over[(row * TILE + column) as usize];
                        let now = changes((x + column) as f32 + 0.5, (y + row) as f32 + 0.5, *over);
                        is_changed |= now != *over;
                        *over = now;
                    }
                }
                if is_changed {
                    self.gone.extend(tile.shown.take());
                }
            }
        }
    }

    // From one round end to another.
    fn stretch(&mut self, (a, thick): (Spot, f32), (b, thin): (Spot, f32)) {
        let most = thick.max(thin);
        let (x, y) = (b.x - a.x, b.y - a.y);
        let long = x * x + y * y;
        let around = [a.x.min(b.x) - most, a.y.min(b.y) - most, a.x.max(b.x) + most, a.y.max(b.y) + most];
        self.each(around, |across, down, over| {
            let along = if long == 0.0 { 0.0 } else { (((across - a.x) * x + (down - a.y) * y) / long).clamp(0.0, 1.0) };
            let outside = far((across, down), (a.x + x * along, a.y + y * along)) - (thick + (thin - thick) * along);
            over.max(covers(outside))
        });
    }

    fn shape(&mut self, a: Spot, b: Spot, wide: f32, is_filled: bool, is_round: bool) {
        let middle = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        let half = ((a.x - b.x).abs() / 2.0, (a.y - b.y).abs() / 2.0);
        let around = [middle.0 - half.0 - wide, middle.1 - half.1 - wide, middle.0 + half.0 + wide, middle.1 + half.1 + wide];
        self.each(around, |across, down, _| {
            let (x, y) = ((across - middle.0).abs(), (down - middle.1).abs());
            let outside = if is_round {
                // As good as exact near the line, which is where it counts.
                let (w, h) = (half.0.max(0.5), half.1.max(0.5));
                let (out, slope) = ((x / w).hypot(y / h), (x / (w * w)).hypot(y / (h * h)));
                if slope == 0.0 { -w.min(h) } else { out * (out - 1.0) / slope }
            } else {
                let (x, y) = (x - half.0, y - half.1);
                x.max(0.0).hypot(y.max(0.0)) + x.max(y).min(0.0)
            };
            covers(if is_filled { outside - wide / 2.0 } else { outside.abs() - wide / 2.0 })
        });
    }

    // It gets fuller with every dab, up to what the shape of the brush has there. So its edge stays as soft as it is.
    fn dab(&mut self, at: Spot, half: f32, soft: f32, flow: f32) {
        let hard = half * (1.0 - soft);
        self.each([at.x - half, at.y - half, at.x + half, at.y + half], |across, down, over| {
            let away = far((across, down), (at.x, at.y));
            let fades = if half - hard < 1.0 { covers(away - half) } else { 1.0 - ((away - hard) / (half - hard)).clamp(0.0, 1.0) };
            let there = if half - hard < 1.0 { fades } else { fades * fades * (3.0 - 2.0 * fades) };
            if there > over { over + (there - over) * flow } else { over }
        });
    }

    fn wipe(&mut self) {
        for tile in self.tiles.values_mut().filter(|tile| !tile.over.is_empty()) {
            tile.over = Vec::new();
            self.gone.extend(tile.shown.take());
        }
    }

    fn settle(&mut self) {
        let Some((_, paint)) = self.going.take() else { return };
        for tile in self.tiles.values_mut().filter(|tile| !tile.over.is_empty()) {
            let over = std::mem::take(&mut tile.over);
            for (dot, over) in tile.laid.chunks_exact_mut(4).zip(over).filter(|(_, over)| *over > 0.0) {
                dot.copy_from_slice(&laid_over(dot, over, paint));
            }
            self.gone.extend(tile.shown.take());
        }
    }

    // What the point lies in, going by how it looks now.
    fn fill(&mut self, stroke: &Stroke, corner: (f32, f32), within: u8, big: (f32, f32)) {
        let dots = |at: f32| (at * self.scale).round() as i32;
        let (left, top) = (dots(corner.0), dots(corner.1));
        let (w, h) = (dots(big.0), dots(big.1));
        let Some(&[x, y]) = stroke.points.first_chunk::<2>() else { return };
        let begins = (((x * self.scale).floor() as i32), ((y * self.scale).floor() as i32));
        if w <= 0 || h <= 0 || !(0..w).contains(&begins.0) || !(0..h).contains(&begins.1) {
            return;
        }
        let looks = |x: i32, y: i32| -> [u8; 4] {
            let (x, y) = (x + left, y + top);
            let tile = self.tiles.get(&(x.div_euclid(TILE), y.div_euclid(TILE)));
            let at = ((y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) * 4) as usize;
            tile.map_or([0; 4], |tile| [tile.laid[at], tile.laid[at + 1], tile.laid[at + 2], tile.laid[at + 3]])
        };
        let wanted = looks(begins.0, begins.1);
        let most = i32::from(within.min(100)) * 255 / 100;
        let is_like = |x: i32, y: i32| looks(x, y).iter().zip(wanted).all(|(is, was)| (i32::from(*is) - i32::from(was)).abs() <= most);
        // Whole stretches of a row at once. 1 is inside, and 2 is what it stops at.
        let mut found = vec![0_u8; (w * h) as usize];
        let nth = |x: i32, y: i32| (y * w + x) as usize;
        let mut open = VecDeque::from([begins]);
        while let Some((x, y)) = open.pop_front() {
            if found[nth(x, y)] == 1 {
                continue;
            }
            let (mut from, mut to) = (x, x);
            while from > 0 && found[nth(from - 1, y)] != 1 && is_like(from - 1, y) {
                from -= 1;
            }
            while to + 1 < w && found[nth(to + 1, y)] != 1 && is_like(to + 1, y) {
                to += 1;
            }
            found[nth(from, y)..=nth(to, y)].fill(1);
            for x in [from - 1, to + 1].into_iter().filter(|x| (0..w).contains(x)) {
                found[nth(x, y)] = found[nth(x, y)].max(2 * u8::from(found[nth(x, y)] == 0));
            }
            for y in [y - 1, y + 1].into_iter().filter(|y| (0..h).contains(y)) {
                let mut was_like = false;
                for x in from..=to {
                    let is_new = found[nth(x, y)] != 1;
                    let is_like = is_new && is_like(x, y);
                    if is_like && !was_like {
                        open.push_back((x, y));
                    } else if is_new && !is_like {
                        found[nth(x, y)] = 2;
                    }
                    was_like = is_like;
                }
            }
        }
        let paint = self.paint_of(stroke);
        for y in 0..h {
            for x in 0..w {
                let what = found[nth(x, y)];
                if what == 0 {
                    continue;
                }
                let (x, y) = (x + left, y + top);
                let tile = self.tiles.entry((x.div_euclid(TILE), y.div_euclid(TILE))).or_insert_with(Tile::new);
                let at = ((y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) * 4) as usize;
                let dot = &mut tile.laid[at..at + 4];
                // The soft edge of a line has it behind it, so no thin gap is left between them.
                let new = if what == 1 { laid_over(dot, 1.0, paint) } else { laid_under(dot, paint) };
                dot.copy_from_slice(&new);
                self.gone.extend(tile.shown.take());
            }
        }
    }

    fn show(&mut self, at: (i32, i32)) -> Option<Arc<RenderImage>> {
        let paint = self.going.as_ref().map(|(_, paint)| *paint);
        let tile = self.tiles.get_mut(&at)?;
        if tile.shown.is_none() {
            let mut pixels = tile.laid.clone();
            if let Some(paint) = paint.filter(|_| !tile.over.is_empty()) {
                for (dot, over) in pixels.chunks_exact_mut(4).zip(&tile.over).filter(|(_, over)| **over > 0.0) {
                    let new = laid_over(dot, *over, paint);
                    dot.copy_from_slice(&new);
                }
            }
            // GPUI takes blue first, and each colour as strong as it is.
            for dot in pixels.chunks_exact_mut(4) {
                let much = u32::from(dot[3]);
                if much > 0 {
                    let whole = |part: u8| ((u32::from(part) * 255 + much / 2) / much).min(255) as u8;
                    (dot[0], dot[1], dot[2]) = (whole(dot[2]), whole(dot[1]), whole(dot[0]));
                }
            }
            let picture = RgbaImage::from_raw(TILE as u32, TILE as u32, pixels)?;
            tile.shown = Some(Arc::new(RenderImage::new(vec![Frame::new(picture)])));
        }
        tile.shown.clone()
    }

    // For checks: the colour there, and how much there is of it.
    #[cfg(test)]
    fn looks(&self, x: i32, y: i32) -> [u8; 4] {
        let at = ((y.rem_euclid(TILE) * TILE + x.rem_euclid(TILE)) * 4) as usize;
        let tile = self.tiles.get(&(x.div_euclid(TILE), y.div_euclid(TILE)));
        tile.map_or([0; 4], |tile| [tile.laid[at], tile.laid[at + 1], tile.laid[at + 2], tile.laid[at + 3]])
    }
}

fn long(way: &[Spot]) -> f32 {
    way.windows(2).map(|pair| pair[0].far(pair[1])).sum()
}

fn laid_over(dot: &[u8], over: f32, paint: Paint) -> [u8; 4] {
    let much = over * paint.cover;
    let keeps = 1.0 - much;
    let new = |nth: usize| {
        let adds = if paint.takes_away { 0.0 } else { paint.colour.get(nth).copied().unwrap_or(1.0) * much * 255.0 };
        (f32::from(dot[nth]) * keeps + adds).round() as u8
    };
    [new(0), new(1), new(2), new(3)]
}

fn laid_under(dot: &[u8], paint: Paint) -> [u8; 4] {
    let much = (1.0 - f32::from(dot[3]) / 255.0) * paint.cover;
    let new = |nth: usize| (f32::from(dot[nth]) + paint.colour.get(nth).copied().unwrap_or(1.0) * much * 255.0).round() as u8;
    [new(0), new(1), new(2), new(3)]
}

// All of a sheet, over whatever it is put in, from its top left. It never takes the mouse.
pub fn sheet(sheet: Rc<RefCell<Sheet>>) -> impl IntoElement {
    let within = canvas(
        |_, _, _| {},
        move |at: Bounds<Pixels>, _, window, _| {
            let mut sheet = sheet.borrow_mut();
            for picture in std::mem::take(&mut sheet.gone) {
                if let Err(error) = window.drop_image(picture) {
                    eprintln!("a drawing's old picture stays: {error}");
                }
            }
            let scale = sheet.scale;
            // On whole dots, so the tiles meet and stay sharp.
            let whole = |at: Pixels| (f32::from(at) * scale).round() / scale;
            let (left, top, side) = (whole(at.origin.x), whole(at.origin.y), TILE as f32 / scale);
            let seen = window.content_mask().bounds;
            for (across, down) in sheet.tiles.keys().copied().collect::<Vec<_>>() {
                let origin = point(px(left + across as f32 * side), px(top + down as f32 * side));
                let place = Bounds { origin, size: size(px(side), px(side)) };
                if !place.intersects(&seen) {
                    continue;
                }
                let Some(picture) = sheet.show((across, down)) else { continue };
                if let Err(error) = window.paint_image(place, place, Corners::default(), picture, 0, false) {
                    eprintln!("a drawing can't be shown: {error}");
                }
            }
        },
    );
    within.absolute().inset_0()
}

// Whether a line is there, for taking a whole one away. Within `reach` of it is enough.
pub fn is_at(stroke: &Stroke, corner: (f32, f32), at: (f32, f32), reach: f32) -> bool {
    let at = (at.0 - corner.0, at.1 - corner.1);
    let spots: Vec<(f32, f32)> = stroke.points.chunks_exact(3).map(|point| (point[0], point[1])).collect();
    let Some((&a, &b)) = spots.first().zip(spots.last()) else { return false };
    let reach = reach + stroke.width / 2.0;
    let near = |a: (f32, f32), b: (f32, f32)| {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let long = x * x + y * y;
        let along = if long == 0.0 { 0.0 } else { (((at.0 - a.0) * x + (at.1 - a.1) * y) / long).clamp(0.0, 1.0) };
        far(at, (a.0 + x * along, a.1 + y * along)) <= reach
    };
    let (middle, half) = (((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), ((a.0 - b.0).abs() / 2.0, (a.1 - b.1).abs() / 2.0));
    let (x, y) = ((at.0 - middle.0).abs(), (at.1 - middle.1).abs());
    match stroke.pen {
        Pen::Box { is_filled } => {
            let is_inside = x <= half.0 + reach && y <= half.1 + reach;
            is_inside && (is_filled || x >= half.0 - reach || y >= half.1 - reach)
        }
        Pen::Oval { is_filled } => {
            let out = |more: f32| (x / (half.0 + more).max(0.5)).hypot(y / (half.1 + more).max(0.5));
            out(reach) <= 1.0 && (is_filled || out(-reach) >= 1.0)
        }
        _ if spots.len() == 1 => far(at, a) <= reach,
        _ => spots.windows(2).any(|pair| near(pair[0], pair[1])),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bombers_shared::Colour;

    use super::*;

    fn stroke(pen: Pen, colour: u32, width: f32, points: &[f32]) -> Stroke {
        Stroke { pen, colour: Some(Colour(colour)), cover: 1.0, width, on: None, points: points.into() }
    }

    fn sheet() -> Sheet {
        Sheet::new(1.0, Rgba { r: 1.0, g: 1.0, b: 1.0, a: 1.0 })
    }

    const HARD: Pen = Pen::Eraser { soft: 0.0, flow: 1.0 };

    #[test]
    fn a_line_goes_over_the_edge_of_a_tile_and_an_eraser_takes_it_away() {
        let mut sheet = sheet();
        sheet.lay(&stroke(Pen::Marker, 0xff0000, 10.0, &[200.0, 50.0, 1.0, 256.0, 50.0, 1.0, 320.0, 50.0, 1.0]), (0.0, 0.0));
        assert_eq!((sheet.looks(210, 50), sheet.looks(300, 47)), ([255, 0, 0, 255], [255, 0, 0, 255]));
        assert_eq!((sheet.looks(255, 50), sheet.looks(256, 50), sheet.looks(300, 60)), ([255, 0, 0, 255], [255, 0, 0, 255], [0; 4]));
        sheet.lay(&stroke(HARD, 0, 20.0, &[300.0, 30.0, 1.0, 300.0, 70.0, 1.0]), (0.0, 0.0));
        assert_eq!((sheet.looks(300, 50), sheet.looks(270, 50)), ([0; 4], [255, 0, 0, 255]));
    }

    #[test]
    fn a_see_through_line_is_the_same_all_along() {
        let mut sheet = sheet();
        let mut line = stroke(Pen::Marker, 0x00ff00, 12.0, &[10.0, 20.0, 1.0, 60.0, 20.0, 1.0, 60.0, 22.0, 1.0, 10.0, 22.0, 1.0]);
        line.cover = 0.5;
        sheet.lay(&line, (0.0, 0.0));
        assert_eq!((sheet.looks(30, 21), sheet.looks(58, 21)), ([0, 128, 0, 128], [0, 128, 0, 128]));
    }

    #[test]
    fn a_line_that_grows_covers_what_the_whole_one_does() {
        let points: Vec<f32> = (0..30).flat_map(|nth| [20.0 + nth as f32 * 5.0, 60.0 + (nth as f32 * 0.6).sin() * 20.0, 1.0]).collect();
        for pen in [Pen::Marker, Pen::Brush { soft: 0.0, flow: 1.0 }] {
            let (mut grows, mut whole) = (sheet(), sheet());
            for many in 1..=30 {
                grows.draw(&stroke(pen, 0xffffff, 9.0, &points[..many * 3]), (3.0, 0.0));
            }
            grows.settle();
            whole.lay(&stroke(pen, 0xffffff, 9.0, &points), (3.0, 0.0));
            // But for its very end, which was still on its way.
            for x in 10..150 {
                for y in 20..100 {
                    let (a, b) = (grows.looks(x, y)[3], whole.looks(x, y)[3]);
                    assert!(a.abs_diff(b) < 4, "{pen:?} at {x}, {y}: {a} and {b}");
                }
            }
        }
    }

    #[test]
    fn a_soft_brush_fades_and_a_little_flow_builds_up() {
        let mut sheet = sheet();
        sheet.lay(&stroke(Pen::Brush { soft: 1.0, flow: 1.0 }, 0xffffff, 40.0, &[50.0, 50.0, 1.0]), (0.0, 0.0));
        let [middle, half, edge] = [50, 60, 68].map(|x| sheet.looks(x, 50)[3]);
        assert!(middle > 240 && (90..170).contains(&half) && edge < 12, "{middle} {half} {edge}");
        let mut light = sheet_with(Pen::Brush { soft: 0.0, flow: 0.1 }, &[50.0, 150.0, 1.0]);
        let once = light.looks(50, 150)[3];
        light.lay(&stroke(Pen::Brush { soft: 0.0, flow: 0.1 }, 0xffffff, 40.0, &[50.0, 150.0, 1.0]), (0.0, 0.0));
        assert!(once < 40 && light.looks(50, 150)[3] > once);
    }

    fn sheet_with(pen: Pen, points: &[f32]) -> Sheet {
        let mut sheet = sheet();
        sheet.lay(&stroke(pen, 0xffffff, 40.0, points), (0.0, 0.0));
        sheet
    }

    #[test]
    fn it_fills_what_a_line_goes_round_and_nothing_else() {
        let mut sheet = sheet();
        let corners = [20.0, 20.0, 1.0, 320.0, 120.0, 1.0];
        sheet.lay(&stroke(Pen::Oval { is_filled: false }, 0xffffff, 4.0, &corners), (0.0, 0.0));
        assert_eq!((sheet.looks(170, 20)[3], sheet.looks(170, 70)[3], sheet.looks(20, 20)[3]), (255, 0, 0));
        let fill = Pen::Fill { within: 10, across: 400.0, down: 200.0 };
        sheet.lay(&stroke(fill, 0x0000ff, 1.0, &[170.0, 70.0, 1.0]), (0.0, 0.0));
        assert_eq!((sheet.looks(170, 70), sheet.looks(300, 70)), ([0, 0, 255, 255], [0, 0, 255, 255]));
        assert_eq!((sheet.looks(22, 22), sheet.looks(390, 190)), ([0; 4], [0; 4]));
        // Nothing shows through between the line and what fills it.
        assert!((22..170).all(|y| y > 118 || sheet.looks(170, y)[3] == 255));
        // Where nothing goes round it, it stops at the end of the sheet.
        sheet.lay(&stroke(fill, 0x00ff00, 1.0, &[2.0, 2.0, 1.0]), (0.0, 0.0));
        assert_eq!((sheet.looks(399, 199), sheet.looks(400, 100), sheet.looks(170, 70)), ([0, 255, 0, 255], [0; 4], [0, 0, 255, 255]));
    }

    #[test]
    fn a_line_is_found_where_it_is() {
        let line = stroke(Pen::Pen, 0, 4.0, &[0.0, 0.0, 1.0, 100.0, 0.0, 1.0]);
        assert!(is_at(&line, (10.0, 10.0), (60.0, 15.0), 4.0) && !is_at(&line, (10.0, 10.0), (60.0, 20.0), 4.0));
        let frame = stroke(Pen::Box { is_filled: false }, 0, 4.0, &[0.0, 0.0, 1.0, 100.0, 100.0, 1.0]);
        assert!(is_at(&frame, (0.0, 0.0), (99.0, 50.0), 2.0) && !is_at(&frame, (0.0, 0.0), (50.0, 50.0), 2.0));
        let oval = stroke(Pen::Oval { is_filled: true }, 0, 4.0, &[0.0, 0.0, 1.0, 100.0, 50.0, 1.0]);
        assert!(is_at(&oval, (0.0, 0.0), (50.0, 25.0), 0.0) && !is_at(&oval, (0.0, 0.0), (3.0, 3.0), 0.0));
    }

    #[test]
    fn the_hand_is_calmed_and_ends_where_it_let_go() {
        let began = Instant::now();
        let mut hand = Hand::down((0.0, 0.0), Pen::Pen, began);
        for nth in 1..=50_u16 {
            let shakes = if nth % 2 == 0 { 1.5 } else { -1.5 };
            hand.go((f32::from(nth) * 3.0, shakes), began + Duration::from_millis(u64::from(nth) * 8));
        }
        let points = hand.up();
        let calm = &points[30..points.len() - 3];
        assert!(calm.chunks_exact(3).all(|point| point[1].abs() < 1.2));
        assert_eq!(points[points.len() - 3..points.len() - 1], [150.0, 1.5]);
    }
}
