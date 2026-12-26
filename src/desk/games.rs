// The games menu: the games on this PC beside each other in front of a world of big dots, in the theme's colours. The chosen one is
// big. Return plays it, and coming back from a game leads here. It is what is on the screen of the computer on the games desk, so it
// can also be drawn into a picture.

use std::rc::Rc;
use std::sync::Arc;

use gpui::{Bounds, KeyDownEvent, Pixels, ScrollEvent, fill, size};
use image::RgbaImage;

use super::*;
use crate::pixels::{self, BOMB_HIGH, BOMB_WIDE, HIGH, Run};
use crate::theme::{Worn, blend, ink_on, light, readable};

pub(super) const OUT: Duration = Duration::from_millis(360);
const GLIDES: Duration = Duration::from_millis(260);
// The window is about this many dots high.
const DOTS_HIGH: f32 = 190.0;
const TITLE: &str = "BOMBERS LEGACY";
// How many dots a game's picture is made of, each way, and how large it is read first.
const FACE: usize = 40;
const READ: u32 = 160;
// How long the chosen game's picture comes nearer until it fills the window, and how much of the way a dot of it then falls.
const DIVES: Duration = Duration::from_millis(620);
const FALLS: f32 = 0.35;
const HORIZON: f32 = 0.64;
const NOTCH: f32 = 60.0;

type Face = Rc<Vec<(Run, Rgba)>>;

// How near the chosen game's picture is, from 0 to 1. Turned round halfway it goes back from there.
#[derive(Clone, Copy)]
pub(super) struct Dive {
    on: bool,
    from: f32,
    since: Instant,
}

impl Dive {
    fn still(on: bool) -> Dive {
        let now = Instant::now();
        Dive { on, from: if on { 1.0 } else { 0.0 }, since: now.checked_sub(DIVES).unwrap_or(now) }
    }

    fn is(&self) -> f32 {
        let gone = self.since.elapsed().as_secs_f32() / DIVES.as_secs_f32();
        if self.on { (self.from + gone).min(1.0) } else { (self.from - gone).max(0.0) }
    }

    pub(super) fn go(&mut self, on: bool) {
        if self.on != on {
            *self = Dive { on, from: self.is(), since: Instant::now() };
        }
    }
}

pub(super) struct Menu {
    pub(super) out: Fade,
    pub(super) dive: Dive,
    games: Rc<Vec<Game>>,
    read: Vec<Option<Arc<RgbaImage>>>,
    reading: usize,
    // The pictures in the theme's colours, and which colours those were.
    faces: Rc<Vec<Option<Face>>>,
    shades: Vec<Rgba>,
    nth: usize,
    from: f32,
    since: Instant,
    began: Instant,
    // It stands still there, while the desk's page takes a picture of it.
    held: Option<f32>,
    // When it was last put on.
    on_since: Instant,
    turned: f32,
}

// All that the look of it depends on, but for the time.
#[derive(Clone, PartialEq)]
pub(super) struct Looks {
    worn: Worn,
    shades: Vec<Rgba>,
    space: (f32, f32),
    scale: f32,
    nth: usize,
    goes_on: Option<String>,
}

// What is needed to draw it.
struct Shown {
    menu: Menu,
    worn: Worn,
    goes_on: Option<String>,
    // How long the world has gone by, and since when the chosen game's name comes in, in seconds.
    at: f32,
    moved: f32,
    // How near the chosen game's picture is, and how much of it has fallen away from before the game.
    near: f32,
    gone: f32,
}

impl Menu {
    pub(super) fn new(games: Vec<Game>) -> Menu {
        let now = Instant::now();
        Menu {
            out: Fade::still(false, OUT),
            dive: Dive::still(false),
            read: vec![None; games.len()],
            reading: 0,
            faces: Rc::new(vec![None; games.len()]),
            games: Rc::new(games),
            shades: Vec::new(),
            nth: 0,
            from: 0.0,
            since: now.checked_sub(GLIDES).unwrap_or(now),
            began: now,
            held: None,
            on_since: now,
            turned: 0.0,
        }
    }

    pub(super) fn game(&self, id: &str) -> Option<&Game> {
        self.games.iter().find(|game| game.id == id)
    }

    pub(super) fn time(&self) -> f32 {
        self.held.unwrap_or_else(|| self.began.elapsed().as_secs_f32())
    }

    pub(super) fn hold(&mut self) {
        self.held = Some(self.time());
    }

    pub(super) fn let_go(&mut self) {
        self.held = None;
    }

    // The pictures of its games are read.
    pub(super) fn is_read(&self) -> bool {
        self.reading == 0 && !self.shades.is_empty()
    }

    pub(super) fn is_over_for(&self, long: Duration) -> bool {
        self.out.on && self.on_since.elapsed() >= long
    }

    // At once, from the moment a picture of it was taken, so nothing jumps.
    pub(super) fn take_over_from(&mut self, at: f32) {
        let now = Instant::now();
        self.out = Fade::still(true, OUT);
        (self.held, self.on_since) = (None, now);
        self.began = now.checked_sub(Duration::from_secs_f32(at.max(0.0))).unwrap_or(now);
    }

    fn chosen(&self) -> Option<&Game> {
        self.games.get(self.nth)
    }

    fn at(&self) -> f32 {
        mix(self.from, self.nth as f32, ease(share(self.since, GLIDES)))
    }
}

// Where everything is, in the window's own units. A dot is a whole number of the screen's, so they are all as big.
#[derive(Clone)]
struct Laid {
    dot: f32,
    // What the menu is called, and how big the dots of that are.
    title: Rect,
    sign: f32,
    // Each game's picture, the chosen one last so it lies over the others.
    tiles: Vec<(usize, Rect)>,
    // The name, how big its dots are, and the key that starts it.
    name: Rect,
    letter: f32,
    start: Rect,
}

fn lay(menu: &Menu, (w, h): (f32, f32), scale: f32) -> Laid {
    let whole = |n: f32| (n * scale).floor().max(1.0) / scale;
    let dot = whole((h / DOTS_HIGH).max(2.0));
    let at = menu.at();
    // A picture's own dots are whole too, or some would be wider than others.
    let face = |wide: f32| whole(wide / FACE as f32) * FACE as f32;
    let (big, small) = ((h * 0.36).min(w * 0.3), (h * 0.19).min(w * 0.15));
    let gap = dot * 9.0;
    let middle = (w / 2.0, h * 0.36);
    let mut tiles: Vec<(usize, Rect)> = Vec::new();
    for nth in 0..menu.games.len() {
        let away = nth as f32 - at;
        let near = away.abs().min(1.0);
        let wide = face(mix(big, small, near));
        let off = near * ((big + small) / 2.0 + gap) + (away.abs() - 1.0).max(0.0) * (small + gap);
        // The small ones stand on the same line as the big one.
        let (x, y) = (middle.0 + off.copysign(away) - wide / 2.0, middle.1 + big / 2.0 - wide);
        tiles.push((nth, Rect { x: whole_at(x, scale), y: whole_at(y, scale), w: wide, h: wide }));
    }
    tiles.sort_by(|(a, _), (b, _)| (*b as f32 - at).abs().total_cmp(&(*a as f32 - at).abs()));
    let long = menu.chosen().and_then(|game| pixels::write(&game.name)).map_or(60, |(_, long)| long) as f32;
    let letter = whole((h * 0.062 / HIGH as f32).min(w * 0.7 / long));
    let name = (long * letter + dot * 16.0, HIGH as f32 * letter + dot * 12.0);
    let name = Rect { x: whole_at(middle.0 - name.0 / 2.0, scale), y: whole_at(middle.1 + big / 2.0 + dot * 9.0, scale), w: name.0, h: name.1 };
    // Between the bar and the pictures.
    let sign = whole((h * 0.034 / HIGH as f32).max(dot));
    let title = (pixels::write(TITLE).map_or(0, |(_, long)| long) as f32 * sign + dot * 12.0, HIGH as f32 * sign + dot * 8.0);
    let title = Rect { x: whole_at(middle.0 - title.0 / 2.0, scale), y: whole_at(h * 0.12 - title.1 / 2.0, scale), w: title.0, h: title.1 };
    let start = (dot * 62.0, dot * 17.0);
    let start = Rect { x: whole_at(middle.0 - start.0 / 2.0, scale), y: name.y + name.h + dot * 5.0, w: start.0, h: start.1 };
    Laid { dot, title, sign, tiles, name, letter, start }
}

fn whole_at(n: f32, scale: f32) -> f32 {
    (n * scale).round() / scale
}

fn hash(n: i32, what: i32) -> f32 {
    let mut is = (n as u32).wrapping_mul(0x9E37_79B1) ^ (what as u32).wrapping_mul(0x85EB_CA77);
    is ^= is >> 15;
    is = is.wrapping_mul(0x2C1B_3C6D);
    is ^= is >> 12;
    (is & 0xFFFF) as f32 / 65535.0
}

// How high the land is there, from 0 to 1. Whole numbers of steps, like stairs.
fn land(x: i32, of: i32) -> f32 {
    let at = |wide: i32, what: i32| {
        let (nth, along) = (x.div_euclid(wide), x.rem_euclid(wide) as f32 / wide as f32);
        mix(hash(nth, what), hash(nth + 1, what), along)
    };
    at(46, of) * 0.7 + at(13, of + 1) * 0.3
}

enum Onto<'a> {
    Window(&'a mut Window, gpui::Point<Pixels>),
    // With how many of its dots one of the window's units is.
    Picture(&'a mut RgbaImage, f32),
}

struct World<'a> {
    onto: Onto<'a>,
    dot: f32,
    // How many times as big everything is, and where the upper left of it is then.
    zoom: f32,
    off: (f32, f32),
    // How many of the screen's dots a unit is. Every edge is on a whole one, so there is nothing between two of them.
    scale: f32,
}

impl World<'_> {
    // In dots from the upper left.
    fn put(&mut self, x: i32, y: i32, w: i32, h: i32, colour: Rgba) {
        let dot = self.dot;
        let long = |n: i32| n as f32 * dot;
        self.at(Rect { x: long(x), y: long(y), w: long(w), h: long(h) }, colour);
    }

    fn at(&mut self, rect: Rect, colour: Rgba) {
        match &mut self.onto {
            Onto::Window(window, from) => {
                let edge = |n: f32, off: f32| whole_at(n * self.zoom + off, self.scale);
                let (left, top) = (edge(rect.x, self.off.0), edge(rect.y, self.off.1));
                let (right, bottom) = (edge(rect.x + rect.w, self.off.0), edge(rect.y + rect.h, self.off.1));
                window.paint_quad(fill(Bounds::new(*from + point(px(left), px(top)), size(px(right - left), px(bottom - top))), colour));
            }
            Onto::Picture(picture, scale) => {
                let dots = |from: f32, long: f32, of: u32| {
                    let at = |n: f32| (n * *scale).round().clamp(0.0, of as f32) as u32;
                    at(from)..at(from + long)
                };
                let (across, down) = (dots(rect.x, rect.w, picture.width()), dots(rect.y, rect.h, picture.height()));
                let [r, g, b] = [colour.r, colour.g, colour.b].map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
                for y in down {
                    for x in across.clone() {
                        picture.put_pixel(x, y, image::Rgba([r, g, b, 255]));
                    }
                }
            }
        }
    }

    // Square, with the corner dots left out, and a line round it.
    fn plate(&mut self, rect: Rect, by: f32, colour: Rgba) {
        self.at(Rect { x: rect.x - by, y: rect.y, w: rect.w + by * 2.0, h: rect.h }, colour);
        self.at(Rect { x: rect.x, y: rect.y - by, w: rect.w, h: rect.h + by * 2.0 }, colour);
    }

    fn write(&mut self, words: &str, (x, y): (f32, f32), letter: f32, colour: Rgba) {
        for run in pixels::write(words).map_or(Vec::new(), |(runs, _)| runs) {
            self.at(Rect { x: x + run.x as f32 * letter, y: y + run.y as f32 * letter, w: run.long as f32 * letter, h: letter }, colour);
        }
    }
}

// A sky with stars, two ranges of hills going by, a floor of tiles, and Bombers' bomb out for a walk on it.
fn draw_world(world: &mut World, worn: &Worn, (w, h): (i32, i32), at: f32) {
    let (lines, colours) = (&worn.lines, &worn.colours);
    let ground = Rgba { a: 1.0, ..colours.plate };
    let is_dark = light(ground) < 0.5;
    let night = if is_dark { blend(ground, gpui::rgb(0x000000), 0.35) } else { ground };
    let horizon = (h as f32 * HORIZON) as i32;
    // The sky, in bands that run into each other dot by dot.
    const BANDS: i32 = 7;
    let band = |nth: i32| blend(night, blend(lines.magenta, colours.accent, 0.35), (nth as f32 / BANDS as f32).powf(1.6) * 0.62);
    for nth in 0..BANDS {
        let (top, bottom) = (horizon * nth / BANDS, horizon * (nth + 1) / BANDS);
        world.put(0, top, w, bottom - top, band(nth));
        if nth > 0 {
            for x in 0..=w / 2 {
                world.put(x * 2, top - 1, 1, 1, band(nth));
                world.put(x * 2 + 1, top, 1, 1, band(nth - 1));
            }
        }
    }
    if is_dark {
        for nth in 0..46 {
            let (x, y) = ((hash(nth, 1) * w as f32) as i32, (hash(nth, 2) * horizon as f32 * 0.7) as i32);
            let blinks = (at * (0.25 + hash(nth, 3) * 0.5) + hash(nth, 4)).fract() < 0.86;
            let colour = blend(night, [lines.bright_white, lines.yellow, lines.cyan][nth as usize % 3], if blinks { 0.75 } else { 0.3 });
            world.put(x, y, 1, 1, colour);
        }
    }
    // The hills go by, the near ones faster.
    for (of, high, speed, colour) in [
        (10, 0.3, 2.0, blend(band(BANDS - 1), lines.blue, 0.45)),
        (20, 0.17, 6.0, blend(night, lines.blue, 0.42)),
    ] {
        let gone = (at * speed) as i32;
        for x in 0..=w / 2 {
            let up = (land(x + gone / 2, of) * high * h as f32) as i32 + 2;
            world.put(x * 2 - gone % 2, horizon - up, 2, up, colour);
        }
    }
    // The floor comes nearer, tile by tile.
    let (one, other) = (blend(night, lines.cyan, 0.3), blend(night, lines.cyan, 0.16));
    world.put(0, horizon, w, h - horizon, other);
    world.put(0, horizon, w, 1, blend(night, lines.cyan, 0.6));
    for row in 3..h - horizon {
        let near = row as f32 / (h - horizon) as f32;
        // Straight ahead a tile is as deep as it is wide.
        let deep = (1.0 / near * 2.4 + at * 0.55).floor() as i32;
        let wide = near * w as f32 / 9.0;
        let many = (w as f32 / 2.0 / wide).ceil() as i32 + 1;
        for nth in -many..many {
            if (nth + deep).rem_euclid(2) == 0 {
                let (left, right) = ((w as f32 / 2.0 + nth as f32 * wide) as i32, (w as f32 / 2.0 + (nth + 1) as f32 * wide) as i32);
                let (left, right) = (left.max(0), right.min(w));
                if right > left {
                    world.put(left, horizon + row, right - left, 1, one);
                }
            }
        }
    }
    // The bomb walks from one side to the other and comes again.
    let (wide, high) = (BOMB_WIDE as i32, BOMB_HIGH as i32);
    let step = (at * 6.0) as i32;
    let x = (step * 2).rem_euclid(w + wide * 5) - wide;
    let y = h - high - ((h - horizon) as f32 * 0.16) as i32 - step % 2;
    let body = if is_dark { blend(lines.blue, night, 0.55) } else { lines.ink };
    for (sign, run) in pixels::bomb(step as usize) {
        let colour = match sign {
            'o' => body,
            '+' => blend(body, lines.bright_white, 0.6),
            'f' => lines.yellow,
            '*' => lines.red,
            'e' => lines.bright_white,
            _ => lines.magenta,
        };
        world.put(x + run.x as i32, y + run.y as i32, run.long as i32, 1, colour);
    }
}

fn draw_tile(world: &mut World, worn: &Worn, rect: Rect, face: Option<&Face>, name: &str, is_chosen: bool, is_on: bool) {
    let dot = world.dot;
    let ground = Rgba { a: 1.0, ..worn.colours.item };
    if is_chosen {
        world.plate(rect, dot * 3.0, worn.colours.accent);
    }
    world.plate(rect, dot * if is_chosen { 2.0 } else { 1.0 }, if is_chosen { ground } else { blend(ground, worn.colours.ink, 0.35) });
    world.at(rect, ground);
    let one = rect.w / FACE as f32;
    match face {
        Some(face) => {
            for (run, colour) in face.iter() {
                world.at(Rect { x: rect.x + run.x as f32 * one, y: rect.y + run.y as f32 * one, w: run.long as f32 * one, h: one }, *colour);
            }
        }
        // No picture of its own: its first letter.
        None => {
            let first: String = name.chars().take(1).collect();
            let letter = one * 4.0;
            world.write(&first, (rect.x + rect.w / 2.0 - letter * 2.5, rect.y + rect.h / 2.0 - letter * 3.5), letter, worn.colours.ink);
        }
    }
    // It is going on.
    if is_on {
        let mark = Rect { x: rect.x + rect.w - dot * 7.0, y: rect.y + dot * 3.0, w: dot * 4.0, h: dot * 4.0 };
        world.plate(mark, dot, ground);
        world.at(mark, worn.lines.green);
    }
}

impl Shown {
    fn paint(&self, onto: Onto, room: (f32, f32), scale: f32) {
        let (menu, worn, at) = (&self.menu, &self.worn, self.at);
        let laid = lay(menu, room, scale);
        let dot = laid.dot;
        let mut world = World { onto, dot, zoom: 1.0, off: (0.0, 0.0), scale };
        if self.near >= 1.0 {
            return self.paint_dots(&mut world, room);
        }
        if let Some((_, tile)) = laid.tiles.last().filter(|_| self.near > 0.0) {
            // Slowly at first and at last, and every moment as many times nearer as the one before.
            let along = self.near * self.near * (3.0 - 2.0 * self.near);
            world.zoom = (room.0.max(room.1) / tile.w).powf(along);
            let off = |middle: f32, of: f32| mix(middle, of / 2.0, along) - middle * world.zoom;
            world.off = (off(tile.x + tile.w / 2.0, room.0), off(tile.y + tile.h / 2.0, room.1));
        }
        draw_world(&mut world, worn, ((room.0 / dot).ceil() as i32, (room.1 / dot).ceil() as i32), at);
        for (tile, rect) in &laid.tiles {
            let game = &menu.games[*tile];
            draw_tile(&mut world, worn, *rect, menu.faces[*tile].as_ref(), &game.name, *tile == menu.nth, self.goes_on.as_ref() == Some(&game.id));
        }
        let plate = Rgba { a: 1.0, ..worn.colours.plate };
        world.plate(laid.title, dot, worn.colours.accent);
        world.at(laid.title, plate);
        world.write(TITLE, (laid.title.x + dot * 6.0, laid.title.y + dot * 4.0), laid.sign, readable(worn.colours.accent, plate, 4.5));
        world.plate(laid.name, dot * 2.0, worn.colours.ink);
        world.plate(laid.name, dot, plate);
        world.at(laid.name, plate);
        let Some(game) = menu.chosen() else { return };
        // The name comes in letter by letter.
        let come = (self.moved * 34.0) as usize;
        let said: String = game.name.chars().take(come.max(1)).collect();
        let long = pixels::write(&game.name).map_or(0, |(_, long)| long) as f32 * laid.letter;
        let top = laid.name.y + (laid.name.h - HIGH as f32 * laid.letter) / 2.0;
        world.write(&said, (laid.name.x + (laid.name.w - long) / 2.0, top), laid.letter, worn.colours.ink);
        // The key that starts it goes on and off, as they did.
        let accent = if (at * 1.4).fract() < 0.72 { worn.colours.accent } else { blend(worn.colours.accent, plate, 0.35) };
        world.plate(laid.start, dot, accent);
        let says = if self.goes_on.as_ref() == Some(&game.id) { "GO ON" } else { "PLAY" };
        let long = pixels::write(says).map_or(0, |(_, long)| long) as f32 * dot;
        let from = (whole_at(laid.start.x + (laid.start.w - long) / 2.0, scale), whole_at(laid.start.y + (laid.start.h - HIGH as f32 * dot) / 2.0, scale));
        world.write(says, from, dot, ink_on(worn.colours.accent));
    }
}

// When a dot falls: those in the middle first, but not like a clock.
fn falls_at(x: usize, y: usize) -> f32 {
    let off = |n: usize| (n as f32 + 0.5) / FACE as f32 - 0.5;
    let away = (off(x).hypot(off(y)) / 0.6).min(1.0);
    away * 0.6 + hash((x * FACE + y) as i32, 7) * 0.4
}

impl Shown {
    // The chosen game's picture over the whole window. While the game loads a light goes over it, and then it falls apart.
    fn paint_dots(&self, world: &mut World, (w, h): (f32, f32)) {
        let Some(game) = self.menu.chosen() else { return };
        let mut dots = vec![Rgba { a: 1.0, ..self.worn.colours.item }; FACE * FACE];
        let mut put = |run: &Run, by: usize, off: (usize, usize), colour: Rgba| {
            for y in 0..by {
                for x in 0..run.long * by {
                    if let Some(dot) = dots.get_mut((off.1 + run.y * by + y) * FACE + off.0 + run.x * by + x) {
                        *dot = colour;
                    }
                }
            }
        };
        match &self.menu.faces[self.menu.nth] {
            Some(face) => face.iter().for_each(|(run, colour)| put(run, 1, (0, 0), *colour)),
            None => {
                let first: String = game.name.chars().take(1).collect();
                let runs = pixels::write(&first).map_or(Vec::new(), |(runs, _)| runs);
                runs.iter().for_each(|run| put(run, 4, (10, 6), self.worn.colours.ink));
            }
        }
        let one = w.max(h) / FACE as f32;
        let (left, top) = ((w - one * FACE as f32) / 2.0, (h - one * FACE as f32) / 2.0);
        for (nth, colour) in dots.into_iter().enumerate() {
            let (x, y) = (nth % FACE, nth / FACE);
            let fallen = ((self.gone * (1.0 + FALLS) - falls_at(x, y)) / FALLS).max(0.0);
            let at = Rect { x: left + x as f32 * one, y: top + y as f32 * one + fallen * fallen * h * 0.7, w: one, h: one };
            if fallen >= 1.0 || at.y + one <= 0.0 || at.y >= h {
                continue;
            }
            let shine = 1.0 - ((x + y) as f32 / (FACE * 2) as f32 - (self.at * 0.7).fract() * 1.6 + 0.3).abs() * 9.0;
            world.at(at, blend(colour, gpui::rgb(0xFFFFFF).into(), shine.max(0.0) * 0.22 * (1.0 - self.gone)));
        }
    }
}

impl Desk {
    // Between the menu and the game: how much of the picture that fills the window is gone.
    fn menu_gone(&self) -> f32 {
        match self.stage {
            Stage::Bombers | Stage::Waiting => 0.0,
            Stage::Game => 1.0,
            Stage::Leaving(began) => share(began, GAME_FADES),
            Stage::Returning { began, .. } => 1.0 - share(began, GAME_FADES),
        }
    }

    // It is near enough for the game to take its place.
    pub(super) fn menu_has_dived(&self) -> bool {
        !self.menu.out.on || self.menu.dive.is() >= 1.0
    }

    // How much of what lies round it can be seen. Under the picture it goes while nobody sees it.
    pub(super) fn menu_leaves(&self) -> f32 {
        if self.menu.out.on { 1.0 - self.menu.dive.is() } else { 1.0 }
    }

    fn menu_goes_on(&self) -> Option<String> {
        self.game_is_open.then(|| self.game.id.clone())
    }

    fn menu_shown(&self) -> Shown {
        let menu = &self.menu;
        let copy = Menu { faces: menu.faces.clone(), games: menu.games.clone(), nth: menu.nth, from: menu.from, since: menu.since, ..Menu::new(Vec::new()) };
        let (near, gone) = (menu.dive.is(), self.menu_gone());
        Shown { menu: copy, worn: worn(), goes_on: self.menu_goes_on(), at: menu.time(), moved: menu.since.elapsed().as_secs_f32(), near, gone }
    }

    pub(super) fn menu_looks(&self, scale: f32) -> Looks {
        Looks { worn: worn(), shades: self.menu.shades.clone(), space: self.space, scale, nth: self.menu.nth, goes_on: self.menu_goes_on() }
    }

    // In the window's own dots.
    pub(super) fn picture_of_menu(&self, scale: f32) -> RgbaImage {
        let dots = |long: f32| ((long * scale).round() as u32).max(1);
        let mut picture = RgbaImage::new(dots(self.space.0), dots(self.space.1));
        // With all of the name, wherever it was in coming.
        let shown = Shown { moved: f32::MAX, near: 0.0, gone: 0.0, ..self.menu_shown() };
        shown.paint(Onto::Picture(&mut picture, scale), self.space, scale);
        picture
    }

    pub(super) fn menu_is_on(&self) -> bool {
        self.menu.out.on && self.stage == Stage::Bombers
    }

    // It hides Home and the panes altogether.
    pub(super) fn menu_hides(&self) -> bool {
        self.menu.out.on && !self.menu.out.is_moving()
    }

    // Behind a game it only waits.
    pub(super) fn menu_moves(&self) -> bool {
        self.menu.out.is_moving() || (self.menu.out.on && self.stage != Stage::Game)
    }

    pub(super) fn show_menu(&mut self, on: bool, cx: &mut Context<Self>) {
        if on && !self.menu.out.on {
            self.put_panels_away(cx);
            self.hand = None;
            if self.is_arranging() {
                self.arrange_home(false, cx);
            }
            self.set_menu(cx);
            (self.menu.on_since, self.menu.dive) = (Instant::now(), Dive::still(false));
        }
        self.menu.out.go(on);
        cx.notify();
    }

    // On the game that was played last.
    pub(super) fn set_menu(&mut self, cx: &mut Context<Self>) {
        if let Some(nth) = self.menu.games.iter().position(|game| game.id == self.game.id) {
            (self.menu.nth, self.menu.from) = (nth, nth as f32);
        }
        self.menu.turned = 0.0;
        self.read_faces(cx);
    }

    // Before each frame: whatever opened the game, what is behind it is the menu, or the desk for one that was plugged in there.
    pub(super) fn put_menu_behind(&mut self, cx: &mut Context<Self>) {
        if self.stage == Stage::Game && !self.menu.out.on && !self.is_from_desk() {
            self.menu.out = Fade::still(true, OUT);
            (self.menu.on_since, self.menu.dive) = (Instant::now(), Dive::still(true));
            self.set_menu(cx);
        }
    }

    // For somewhere else. Behind a game nobody sees it go.
    pub(super) fn leave_menu(&mut self, cx: &mut Context<Self>) {
        if self.stage == Stage::Bombers {
            self.show_games(false, cx);
        } else {
            self.end_table();
            (self.menu.out, self.menu.dive) = (Fade::still(false, OUT), Dive::still(false));
        }
    }

    // Once. After that only the colours change.
    fn read_faces(&mut self, cx: &mut Context<Self>) {
        let games = self.menu.games.clone();
        for (nth, game) in games.iter().enumerate() {
            let Some(icon) = game.icon.clone().filter(|_| self.menu.read[nth].is_none()) else { continue };
            let studio = self.home.ready.studio.clone();
            self.menu.reading += 1;
            cx.spawn(async move |desk, cx| {
                let read = cx.background_spawn(async move { studio.picture_of(&std::fs::read(icon)?, READ) }).await;
                let _ = desk.update(cx, |desk, cx| {
                    match read {
                        Ok(picture) if picture.width() == picture.height() => desk.menu.read[nth] = Some(Arc::new(picture)),
                        Ok(_) => eprintln!("a game's icon has to be square"),
                        Err(error) => eprintln!("a game's icon can't be read: {error:#}"),
                    }
                    desk.menu.reading -= 1;
                    desk.menu.shades.clear();
                    cx.notify();
                });
            })
            .detach();
        }
    }

    // Before each frame: the pictures are in the colours that are worn now.
    pub(super) fn keep_menu(&mut self) {
        let waits = self.dress.is_changing() && !self.menu.shades.is_empty();
        if waits || (!self.menu.out.on && !self.menu.out.is_moving() && !self.table.on) {
            return;
        }
        let worn = self.worn(None);
        let lines = &worn.lines;
        let of = [worn.colours.accent, lines.red, lines.yellow, lines.green, lines.cyan, lines.blue, lines.magenta];
        let (dark, bright) = if light(lines.paper) < light(lines.ink) { (lines.paper, lines.ink) } else { (lines.ink, lines.paper) };
        let shades = pixels::shades(&of, dark, bright);
        if self.menu.shades == shades {
            return;
        }
        let small = |picture: &Arc<RgbaImage>| {
            let small = pixels::small(picture.width(), |x, y| picture.get_pixel(x, y).0, FACE, &shades);
            Rc::new(small.runs())
        };
        self.menu.faces = Rc::new(self.menu.read.iter().map(|read| read.as_ref().map(small)).collect());
        self.menu.shades = shades;
    }

    fn choose_game(&mut self, nth: usize, cx: &mut Context<Self>) {
        let nth = nth.min(self.menu.games.len().saturating_sub(1));
        if nth != self.menu.nth {
            (self.menu.from, self.menu.since) = (self.menu.at(), Instant::now());
            self.menu.nth = nth;
        }
        cx.notify();
    }

    fn play_chosen(&mut self, cx: &mut Context<Self>) {
        if let Some(game) = self.menu.chosen().cloned() {
            self.to_game(game, cx);
        }
    }

    // Whether the key was one of its own.
    pub(super) fn press_in_menu(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let held = press.keystroke.modifiers;
        if held.control || held.alt || held.platform {
            return false;
        }
        if self.table.is_leaving_the_menu() {
            return true;
        }
        let nth = self.menu.nth;
        match press.keystroke.key.as_str() {
            "left" | "up" => self.choose_game(nth.saturating_sub(1), cx),
            "right" | "down" => self.choose_game(nth + 1, cx),
            "home" => self.choose_game(0, cx),
            "end" => self.choose_game(usize::MAX, cx),
            "enter" | "space" if press.is_held => {}
            "enter" | "space" => self.play_chosen(cx),
            "escape" => self.step_out_of_games(cx),
            key => {
                // The next one that begins with it.
                let begins = |nth: &usize| self.menu.games[*nth].name.to_lowercase().starts_with(key);
                let many = self.menu.games.len();
                match (1..=many).map(|further| (nth + further) % many).find(begins) {
                    Some(found) if key.chars().count() == 1 => self.choose_game(found, cx),
                    _ => return false,
                }
            }
        }
        true
    }

    fn press_menu(&mut self, (x, y): (f32, f32), scale: f32, cx: &mut Context<Self>) {
        if self.table.is_leaving_the_menu() || self.menu.dive.is() > 0.0 {
            return;
        }
        let laid = lay(&self.menu, self.space, scale);
        if laid.start.has(x, y) || laid.name.has(x, y) {
            return self.play_chosen(cx);
        }
        match laid.tiles.iter().rev().find(|(_, at)| at.has(x, y)) {
            Some((nth, _)) if *nth == self.menu.nth => self.play_chosen(cx),
            Some((nth, _)) => self.choose_game(*nth, cx),
            None => {}
        }
    }

    fn wheel_menu(&mut self, wheel: &ScrollEvent, cx: &mut Context<Self>) {
        if self.table.is_leaving_the_menu() {
            return;
        }
        let turned = wheel.delta.pixel_delta(px(NOTCH / 3.0));
        let (x, y) = (f32::from(turned.x), f32::from(turned.y));
        self.menu.turned -= if x.abs() > y.abs() { x } else { y } / NOTCH;
        let whole = self.menu.turned.trunc();
        self.menu.turned -= whole;
        if whole != 0.0 {
            self.choose_game(self.menu.nth.saturating_add_signed(whole as isize), cx);
        }
    }

    pub(super) fn draw_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.menu.out.now();
        if out == 0.0 {
            return None;
        }
        let shown = self.menu_shown();
        let menu = &self.menu;
        // No picture has its letter only: such a name is written the usual way, over the plate.
        let plain = menu.chosen().filter(|game| menu.dive.is() == 0.0 && pixels::write(&game.name).is_none()).map(|game| game.name.clone());
        let plain = plain.or_else(|| menu.games.is_empty().then(|| "No games here yet".to_owned()));
        let paints = move |bounds: Bounds<Pixels>, window: &mut Window| {
            let (room, scale) = ((f32::from(bounds.size.width), f32::from(bounds.size.height)), window.scale_factor());
            shown.paint(Onto::Window(window, bounds.origin), room, scale);
        };
        let menu = div()
            .id("games-menu")
            .absolute()
            .inset_0()
            .opacity(out)
            .when(self.menu.out.on, |menu| {
                menu.occlude().on_scroll(cx.listener(|desk, wheel, _, cx| desk.wheel_menu(wheel, cx))).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|desk, press: &MouseDownEvent, window, cx| desk.press_menu(inside(press.position), window.scale_factor(), cx)),
                )
            })
            .child(canvas(|_, _, _| (), move |bounds, _, window, _| paints(bounds, window)).absolute().size_full())
            .when_some(plain, |menu, plain| {
                let at = lay(&self.menu, self.space, 1.0).name;
                menu.child(at_rect(row(), at).justify_center().text_color(colours().ink).child(strong(plain, 1.5)))
            });
        Some(menu.into_any_element())
    }

    // ---- for the self-check ----

    pub fn menu_is_out(&self) -> bool {
        self.menu_is_on() && !self.menu.out.is_moving() && self.menu.dive.is() == 0.0 && self.menu.since.elapsed() >= GLIDES
    }

    pub fn menu_is_away(&self) -> bool {
        !self.menu.out.on && !self.menu.out.is_moving()
    }

    // As if it was asked for by its name.
    pub fn play(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(game) = self.menu.game(id).cloned() {
            self.to_game(game, cx);
        }
    }

    // The one that is going on.
    pub fn game_now(&self) -> Option<&str> {
        self.game_is_open.then_some(self.game.id.as_str())
    }

    // All of them, and which one is chosen.
    pub fn menu_games(&self) -> (Vec<String>, usize) {
        (self.menu.games.iter().map(|game| game.id.clone()).collect(), self.menu.nth)
    }

    // It stands still, to be compared with the picture of it that the games desk gets.
    pub fn hold_menu(&mut self, on: bool) {
        if on { self.menu.hold() } else { self.menu.let_go() }
    }

    #[cfg(feature = "pictures")]
    pub fn menu_picture(&self, scale: f32) -> RgbaImage {
        self.picture_of_menu(scale)
    }

    pub fn faces_are_drawn(&self) -> bool {
        self.menu.faces.iter().zip(self.menu.games.iter()).all(|(face, game)| face.is_some() == game.icon.is_some())
    }

    // The middle of a game's picture, and of the key that starts the chosen one, in the window.
    pub fn menu_spot(&self, nth: Option<usize>) -> Option<(f32, f32)> {
        let laid = lay(&self.menu, self.space, 1.0);
        let at = match nth {
            Some(nth) => laid.tiles.iter().find(|(is, _)| *is == nth)?.1,
            None => laid.start,
        };
        Some((at.x + at.w / 2.0 + RIM, at.y + at.h / 2.0 + RIM))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu(many: usize, nth: usize) -> Menu {
        let game = |nth: usize| Game { id: format!("g{nth}"), name: format!("Game {nth}"), ..Game::default() };
        Menu { nth, from: nth as f32, ..Menu::new((0..many).map(game).collect()) }
    }

    #[test]
    fn the_chosen_one_is_in_the_middle_and_nothing_touches() {
        for room in [(1230.0, 737.0), (714.0, 474.0), (2550.0, 1380.0)] {
            for scale in [1.0, 1.25, 1.5] {
                let laid = lay(&menu(6, 2), room, scale);
                let (nth, middle) = *laid.tiles.last().unwrap();
                assert_eq!(nth, 2);
                assert!((middle.x + middle.w / 2.0 - room.0 / 2.0).abs() <= 1.0);
                let mut tiles = laid.tiles.clone();
                tiles.sort_by_key(|(nth, _)| *nth);
                assert!(tiles.windows(2).all(|two| two[0].1.x + two[0].1.w + laid.dot * 4.0 <= two[1].1.x), "{room:?} {scale}");
                assert!(laid.name.y > middle.y + middle.h && laid.start.y > laid.name.y + laid.name.h);
                assert!(laid.start.y + laid.start.h < room.1, "{room:?}");
                // A picture's dots are whole ones of the screen.
                let one = middle.w / FACE as f32 * scale;
                assert!((one - one.round()).abs() < 0.001, "{one}");
            }
        }
    }

    #[test]
    fn the_picture_falls_apart_and_nothing_is_left() {
        let times: Vec<f32> = (0..FACE * FACE).map(|nth| falls_at(nth % FACE, nth / FACE)).collect();
        assert!(times.iter().all(|at| (0.0..=1.0).contains(at)));
        // The middle goes before the corners.
        assert!(falls_at(FACE / 2, FACE / 2) < 0.45 && falls_at(0, 0) >= 0.6);
        // At the end the last of them has fallen all the way.
        assert!(times.iter().all(|at| (1.0 + FALLS - at) / FALLS >= 1.0));
        let mut dive = Dive::still(false);
        dive.go(true);
        assert!(dive.is() < 0.5 && Dive::still(true).is() == 1.0);
    }

    #[test]
    fn the_hills_have_no_cliffs_where_two_parts_meet() {
        assert!((-300..300).all(|x| (land(x, 10) - land(x + 1, 10)).abs() < 0.06 && (0.0..=1.0).contains(&land(x, 10))));
    }
}
