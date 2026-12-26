// A widget as one small picture in dots, where what it shows is what moves. Drawn by the Design Lead in
// `docs/design/parts/src/scenes.html`, and drawn here the same way.
// A dot holds a tone and not a colour: the theme, the hour and the weather turn tones into colours.
// Where the words lie is calm. Nothing that moves or floats is drawn there, so they need no plate, no shadow and no outline.

pub mod balloon;
pub mod bay;
pub mod garden;
pub mod record;
pub mod table;

use bombers_shared::see::Sky;
use gpui::Rgba;

use crate::board::Size;
use crate::theme::{Scenery, Sheet, blend, contrast, light};

pub const S0: u8 = 0;
pub const S1: u8 = 1;
pub const FAR: u8 = 2;
pub const MID: u8 = 3;
pub const NEAR: u8 = 4;
pub const DEEP: u8 = 5;
pub const LIGHT: u8 = 6;
pub const WARM: u8 = 7;
pub const ACC: u8 = 8;
pub const CLOUD: u8 = 9;
pub const WALL: u8 = 10;
pub const SMOKE: u8 = 11;
pub const RAIN: u8 = 12;
pub const SKY: u8 = 13;
pub const ROOF: u8 = 14;
pub const EDGE: u8 = 15;
pub const GLASS: u8 = 16;
pub const STREET: u8 = 17;
pub const WALL2: u8 = 18;
pub const FRAME: u8 = 19;
pub const LEAF: u8 = 20;
pub const SILL: u8 = 21;
pub const PAVE: u8 = 22;
pub const SHEEN: u8 = 23;
// From here on a widget's own: paper, and the colours of habits, budgets and events.
pub const OWN: u8 = 24;

const BAYER: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

// Which dots of a mix come first, from 0 to 15.
pub fn bayer(x: i32, y: i32) -> i32 {
    BAYER[((y & 3) * 4 + (x & 3)) as usize]
}

pub fn near(value: f32) -> i32 {
    (value + 0.5).floor() as i32
}

pub fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let along = ((at - from) / (to - from)).clamp(0.0, 1.0);
    along * along * (3.0 - 2.0 * along)
}

// The same picture every time.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed)
    }

    pub fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (((t ^ (t >> 14)) as f64) / 4_294_967_296.0) as f32
    }

    // From 0 up to that many, and never that many.
    pub fn below(&mut self, many: i32) -> i32 {
        (self.roll() * many as f32) as i32
    }
}

// Where words lie, in dots, with a little to spare round them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Calm {
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
    // At the top of the picture, where the sky is.
    pub is_top: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grid {
    pub w: i32,
    pub h: i32,
    pub size: Size,
}

impl Grid {
    // So many dots that all of it is covered. At the right and at the foot the last ones can be cut.
    pub fn covering(w: u32, h: u32, dot: u32, size: Size) -> Grid {
        Grid { w: w.div_ceil(dot) as i32, h: h.div_ceil(dot) as i32, size }
    }

    pub fn is_big(self) -> bool {
        self.size == Size::Big
    }

    pub fn is_wide(self) -> bool {
        self.size == Size::Wide
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Dots {
    pub w: i32,
    pub h: i32,
    pub tones: Vec<u8>,
    sky: Vec<bool>,
    calm: Vec<bool>,
    // The first row under all that lies at the top.
    calm_to: i32,
    rests: Vec<Calm>,
}

impl Dots {
    pub fn new(grid: Grid, rests: &[Calm]) -> Dots {
        let many = (grid.w * grid.h) as usize;
        let mut dots = Dots { w: grid.w, h: grid.h, tones: vec![0; many], sky: vec![false; many], calm: vec![false; many], calm_to: 0, rests: rests.to_vec() };
        for rest in rests {
            for y in rest.y0.max(0)..=rest.y1.min(grid.h - 1) {
                for x in rest.x0.max(0)..=rest.x1.min(grid.w - 1) {
                    dots.calm[(y * grid.w + x) as usize] = true;
                }
            }
            if rest.is_top {
                dots.calm_to = dots.calm_to.max((rest.y1 + 1).min(grid.h));
            }
        }
        dots
    }

    fn nth(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    // The first row that is free over these columns, so that something tall can stand right under the words and no higher.
    pub fn calm_under(&self, x0: i32, x1: i32) -> i32 {
        self.rests.iter().filter(|rest| rest.is_top && rest.x1 >= x0 && rest.x0 <= x1).map(|rest| rest.y1 + 1).max().unwrap_or(0)
    }

    pub fn set(&mut self, x: i32, y: i32, tone: u8) {
        if let Some(nth) = self.nth(x, y) {
            self.tones[nth] = tone;
            self.sky[nth] = false;
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        self.nth(x, y).map(|nth| self.tones[nth])
    }

    pub fn is_sky(&self, x: i32, y: i32) -> bool {
        self.nth(x, y).is_some_and(|nth| self.sky[nth])
    }

    // What moves: anywhere but on the words.
    pub fn put(&mut self, x: i32, y: i32, tone: u8) {
        if let Some(nth) = self.nth(x, y).filter(|nth| !self.calm[*nth]) {
            self.tones[nth] = tone;
        }
    }

    // What floats: only where the sky shows, and never on the words.
    pub fn air(&mut self, x: i32, y: i32, tone: u8) {
        if let Some(nth) = self.nth(x, y).filter(|nth| self.sky[*nth] && !self.calm[*nth]) {
            self.tones[nth] = tone;
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, tone: u8) {
        for y in y..y + h {
            for x in x..x + w {
                self.set(x, y, tone);
            }
        }
    }

    // So much of the second.
    pub fn mix(&mut self, x: i32, y: i32, one: u8, two: u8, share: f32) {
        self.set(x, y, if (bayer(x, y) as f32) < share * 16.0 { two } else { one });
    }

    pub fn disc(&mut self, cx: i32, cy: i32, r: f32, tone: u8) {
        for (x, y) in round(r) {
            self.set(cx + x, cy + y, tone);
        }
    }

    pub fn line(&mut self, from: (f32, f32), to: (f32, f32), tone: u8, moves: bool) {
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1.0);
        for step in 0..=steps as i32 {
            let along = step as f32 / steps;
            let (x, y) = (near(from.0 + (to.0 - from.0) * along), near(from.1 + (to.1 - from.1) * along));
            if moves { self.put(x, y, tone) } else { self.set(x, y, tone) }
        }
    }

    // One colour from the top down to `from`, and by `to` it has melted into the lower one, in two steps of dots.
    pub fn fill_sky(&mut self, from: f32, to: f32) {
        for y in 0..self.h {
            let along = smooth(from, to, y as f32);
            for x in 0..self.w {
                if along < 0.5 { self.mix(x, y, S0, SKY, along * 2.0) } else { self.mix(x, y, SKY, S1, (along - 0.5) * 2.0) }
                self.sky[(y * self.w + x) as usize] = true;
            }
        }
    }
}

// The dots of a disc, from its middle.
pub fn round(r: f32) -> impl Iterator<Item = (i32, i32)> {
    let far = r.ceil() as i32;
    (-far..=far).flat_map(move |y| (-far..=far).map(move |x| (x, y))).filter(move |(x, y)| (x * x + y * y) as f32 <= r * r + r * 0.6)
}

// One that twinkles.
struct Star {
    x: i32,
    y: i32,
    phase: i32,
}

impl Star {
    fn draw(&self, dots: &mut Dots, step: i32) {
        if (step + self.phase) % 40 > 2 {
            dots.air(self.x, self.y, LIGHT);
        }
    }
}

// ---- the hour ----

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moon {
    // From 0 to 1.
    pub full: f32,
    pub lit_left: bool,
    pub rise: f32,
    pub set: f32,
}

// Hours, such as 9.5.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    // None far in the north, on days that have neither.
    pub both: Option<(f32, f32)>,
    // Whether such a day is light.
    pub is_up: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Night,
    Dawn,
    Day,
    Dusk,
}

// Where the hour is between the moments, and how far along to the second.
fn moments(hour: f32, sun: Sun) -> (Moment, Moment, f32) {
    let Some((rise, set)) = sun.both else {
        let all = if sun.is_up { Moment::Day } else { Moment::Night };
        return (all, all, 0.0);
    };
    // It can set after midnight.
    let set = if set < rise { set + 24.0 } else { set };
    let hour = if hour < rise - 1.2 && hour + 24.0 < set + 1.1 { hour + 24.0 } else { hour };
    let all = [
        (rise - 1.2, Moment::Night),
        (rise, Moment::Dawn),
        (rise + 1.3, Moment::Day),
        ((set - 1.0).max(rise + 1.4), Moment::Day),
        (set.max(rise + 1.5), Moment::Dusk),
        (set.max(rise + 1.5) + 1.1, Moment::Night),
    ];
    for both in all.windows(2) {
        let ((from, one), (to, two)) = (both[0], both[1]);
        if hour >= from && hour < to {
            return (one, two, (hour - from) / (to - from));
        }
    }
    (Moment::Night, Moment::Night, 0.0)
}

// ---- tones to colours ----

// The theme's own, and its lightest and darkest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hues {
    pub blue: Rgba,
    pub orange: Rgba,
    pub yellow: Rgba,
    pub magenta: Rgba,
    pub red: Rgba,
    pub green: Rgba,
    pub pale: Rgba,
    pub dark: Rgba,
    pub scenery: Scenery,
}

impl Hues {
    pub fn of(sheet: &Sheet, scenery: Scenery) -> Hues {
        let (top, ink) = (Rgba { a: 1.0, ..sheet.top }, Rgba { a: 1.0, ..sheet.ink });
        let (pale, dark) = if light(top) > light(ink) { (top, ink) } else { (ink, top) };
        Hues { blue: sheet.blue, orange: sheet.orange, yellow: sheet.yellow, magenta: sheet.magenta, red: sheet.red, green: sheet.green, pale, dark, scenery }
    }

    fn at(&self, moment: Moment) -> [Rgba; 10] {
        let Hues { blue: b, orange: o, yellow: y, magenta: m, red: r, green: g, pale: p, dark: d, scenery } = *self;
        let mix = blend;
        match moment {
            Moment::Night => [mix(d, b, 0.22), mix(d, b, 0.36), mix(d, b, 0.27), mix(d, b, 0.17), mix(d, b, 0.1), mix(d, b, 0.04), mix(p, y, 0.1), y, mix(r, d, 0.45), mix(d, b, 0.46)],
            Moment::Dawn => {
                let v = mix(b, m, 0.55);
                [
                    mix(v, d, 0.22),
                    mix(mix(o, m, 0.35), p, 0.22),
                    mix(m, d, 0.34),
                    mix(mix(m, b, 0.3), d, 0.54),
                    mix(v, d, 0.72),
                    mix(b, d, 0.86),
                    mix(p, y, 0.3),
                    y,
                    mix(r, o, 0.3),
                    mix(mix(m, o, 0.4), p, 0.3),
                ]
            }
            Moment::Day => {
                let (v, up) = (mix(b, g, 0.4), scenery.sky.unwrap_or(b));
                [up, mix(up, p, 0.55), mix(v, d, 0.18), mix(v, d, 0.4), mix(b, d, 0.6), mix(b, d, 0.8), p, y, mix(r, o, 0.35), mix(up, p, 0.78)]
            }
            Moment::Dusk => {
                let v = mix(m, r, 0.5);
                [
                    mix(v, d, 0.24),
                    mix(o, y, 0.28),
                    mix(r, d, 0.32),
                    mix(mix(r, m, 0.4), d, 0.52),
                    mix(v, d, 0.72),
                    mix(r, d, 0.87),
                    mix(y, p, 0.45),
                    y,
                    mix(r, o, 0.5),
                    mix(mix(o, m, 0.35), p, 0.25),
                ]
            }
        }
    }
}

pub fn is_overcast(sky: Sky) -> bool {
    matches!(sky, Sky::Cloudy | Sky::Drizzle | Sky::Rain | Sky::Storm | Sky::Snow)
}

pub fn is_wet(sky: Sky) -> bool {
    matches!(sky, Sky::Drizzle | Sky::Rain | Sky::Storm)
}

// How much each greys the picture, and how much it then darkens it, or lightens it below 0.
fn greys(sky: Sky) -> (f32, f32) {
    match sky {
        Sky::Clear => (0.0, 0.0),
        Sky::Partly => (0.04, 0.0),
        Sky::Cloudy => (0.32, 0.08),
        Sky::Fog => (0.42, -0.05),
        Sky::Drizzle => (0.34, 0.12),
        Sky::Rain => (0.44, 0.22),
        Sky::Snow => (0.42, -0.12),
        Sky::Storm => (0.5, 0.5),
    }
}

fn grey(of: Rgba) -> Rgba {
    let is = 0.3 * of.r + 0.59 * of.g + 0.11 * of.b;
    Rgba { r: is, g: is, b: is, a: 1.0 }
}

// What words on a ground are written in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub ink: Rgba,
    pub soft: Rgba,
}

#[derive(Clone, Debug)]
pub struct Look {
    pub tones: Vec<Rgba>,
    pub hues: Hues,
    pub when: Moment,
}

impl std::ops::Index<u8> for Look {
    type Output = Rgba;
    fn index(&self, tone: u8) -> &Rgba {
        &self.tones[tone as usize]
    }
}

impl std::ops::IndexMut<u8> for Look {
    fn index_mut(&mut self, tone: u8) -> &mut Rgba {
        &mut self.tones[tone as usize]
    }
}

impl Look {
    pub fn new(hues: Hues, hour: f32, sun: Sun, sky: Sky) -> Look {
        let mix = blend;
        let (one, two, along) = moments(hour, sun);
        let when = if along > 0.5 { two } else { one };
        let (from, to) = (hues.at(one), hues.at(two));
        let mut look = Look { tones: vec![hues.pale; OWN as usize], hues, when };
        for nth in 0..10 {
            look.tones[nth] = mix(from[nth], to[nth], along);
        }
        // The town's own come from those: walls a little warm, glass that holds the sky.
        look[WALL] = match hues.scenery.ground {
            // The ground of a painting is the painting's own, and gets darker with the hour as everything else does.
            Some(ground) => {
                let dim = |moment| match moment {
                    Moment::Day => 0.0,
                    Moment::Dawn | Moment::Dusk => 0.3,
                    Moment::Night => 0.72,
                };
                mix(ground, hues.dark, dim(one) + (dim(two) - dim(one)) * along)
            }
            None => mix(mix(look[FAR], look[MID], 0.4), hues.orange, 0.2),
        };
        look[SMOKE] = look[S0];
        look[RAIN] = look[S0];
        look[SKY] = look[S0];
        look[ROOF] = mix(look[NEAR], look[MID], 0.35);
        look[EDGE] = match when {
            Moment::Day => mix(look[ROOF], look[S1], 0.55),
            Moment::Night => mix(look[ROOF], look[CLOUD], 0.45),
            _ => mix(look[ROOF], look[WARM], 0.45),
        };
        look[GLASS] = mix(look[S1], look[DEEP], 0.35);
        look[STREET] = mix(look[NEAR], look[DEEP], 0.45);
        look[WALL2] = mix(mix(look[WALL], hues.magenta, 0.15), hues.dark, 0.12);
        look[FRAME] = mix(look[WALL], look[DEEP], 0.5);
        look[LEAF] = mix(mix(hues.green, hues.dark, 0.32), look[NEAR], 0.25);
        look[SILL] = mix(look[WALL], look[LIGHT], 0.35);
        look[PAVE] = mix(look[STREET], look[WALL], 0.35);
        look[SHEEN] = mix(look[STREET], look[S1], 0.4);
        let (greyer, darker) = greys(sky);
        for tone in (0..OWN).filter(|tone| *tone != WARM) {
            let is = mix(look[tone], grey(look[tone]), if tone == ACC { greyer * 0.5 } else { greyer });
            look[tone] = match tone {
                _ if darker >= 0.0 => mix(is, hues.dark, darker * if tone <= S1 { 1.0 } else { 0.6 }),
                _ if tone <= NEAR || tone == CLOUD => mix(is, hues.pale, -darker),
                _ => is,
            };
        }
        // Under a grey sky the top is the deck of clouds, lighter towards the horizon.
        if is_overcast(sky) {
            let is_storm = sky == Sky::Storm;
            look[S0] = if is_storm { mix(look[S0], hues.dark, 0.3) } else { mix(mix(look[S0], grey(look[S0]), 0.35), hues.dark, 0.16) };
            look[S1] = mix(look[S1], hues.pale, if is_storm { 0.04 } else { 0.14 });
            look[CLOUD] = mix(look[S0], look[S1], 0.38);
        }
        if sky == Sky::Fog {
            look[FAR] = mix(look[FAR], look[S1], 0.62);
            look[MID] = mix(look[MID], look[S1], 0.4);
            look[ROOF] = mix(look[ROOF], look[S1], 0.18);
        }
        if sky == Sky::Snow {
            look[LIGHT] = hues.pale;
        }
        if is_wet(sky) {
            look[STREET] = mix(look[STREET], look[S1], 0.12);
        }
        look
    }

    // One more tone, of a widget's own.
    pub fn add(&mut self, colour: Rgba) -> u8 {
        self.tones.push(Rgba { a: 1.0, ..colour });
        (self.tones.len() - 1) as u8
    }

    // Those that need the sky behind them to be settled.
    fn settle_sky(&mut self) {
        self[SKY] = blend(self[S0], self[S1], 0.5);
        self[SMOKE] = if contrast(self[CLOUD], self[S1]) >= 1.3 { self[CLOUD] } else { blend(self[NEAR], self[S1], 0.4) };
        self[RAIN] = blend(self[S1], self[LIGHT], 0.55);
    }

    // Words on a tone get the theme's lightest or darkest, whichever is easier to read. When even that isn't enough, the ground moves
    // away from the words until it is. The softer one is as soft as it can be.
    pub fn words_on(&mut self, tone: u8) -> Inks {
        let Hues { pale, dark, .. } = self.hues;
        let (ink, away) = if contrast(pale, self[tone]) >= contrast(dark, self[tone]) { (pale, dark) } else { (dark, pale) };
        for _ in 0..30 {
            if contrast(ink, self[tone]) >= READS + 0.15 {
                break;
            }
            self[tone] = blend(self[tone], away, 0.06);
        }
        let ground = self[tone];
        let soft = [0.36, 0.3, 0.24, 0.18, 0.12, 0.06].into_iter().map(|by| blend(ink, ground, by)).find(|soft| contrast(*soft, ground) >= READS + 0.1);
        Inks { ink, soft: soft.unwrap_or(ink) }
    }

    // A flash lights all of it for a moment, the sky and the land so much. Behind the words only as far as they can still be read.
    fn in_a_flash(&self, grounds: &[(u8, Inks)], (sky, land): (f32, f32)) -> Vec<Rgba> {
        let pale = self.hues.pale;
        let lit = |tone: usize| if tone <= S1 as usize || tone == CLOUD as usize { sky } else { land };
        let mut all: Vec<_> = self.tones.iter().enumerate().map(|(tone, is)| if tone == WARM as usize { *is } else { blend(*is, pale, lit(tone)) }).collect();
        for (ground, words) in grounds {
            let is = |by: f32| blend(self[*ground], pale, by);
            let reads = |by: &f32| [words.ink, words.soft].into_iter().all(|ink| contrast(ink, is(*by)) >= READS + 0.1);
            all[*ground as usize] = is((0..=11).rev().map(|step| step as f32 * 0.05).find(reads).unwrap_or(0.0));
        }
        all
    }
}

pub const READS: f32 = 4.5;

// ---- one of them ----

pub struct Frame {
    pub dots: Dots,
    pub is_flash: bool,
}

type Draws = Box<dyn Fn(f32) -> Frame>;

pub struct Scene {
    pub look: Look,
    // Its colours while lightning strikes.
    lit: Option<Vec<Rgba>>,
    // Whether it is another picture a moment later.
    pub moves: bool,
    draw: Draws,
}

impl Scene {
    // The picture at a moment. Time goes by eight a second.
    pub fn at(&self, time: f32) -> (Dots, &[Rgba]) {
        let frame = (self.draw)(time);
        let tones = self.lit.as_deref().filter(|_| frame.is_flash).unwrap_or(&self.look.tones);
        (frame.dots, tones)
    }
}

// What one of them shows. Nothing else changes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Shows {
    Balloons(balloon::Spec),
    Garden(garden::Spec),
    Record(record::Spec),
    Table(table::On),
    Bay(bay::Spec),
}

impl Shows {
    pub fn scene(&self, hues: Hues, grid: Grid, rests: &[Calm], label: Option<record::Label>) -> Scene {
        match self {
            Shows::Balloons(spec) => balloon::scene(spec, hues, grid, rests),
            Shows::Garden(spec) => garden::scene(spec, hues, grid, rests),
            Shows::Record(spec) => record::scene(spec, hues, grid, rests, label),
            Shows::Table(on) => table::scene(on, hues, grid, rests),
            Shows::Bay(spec) => bay::scene(spec, hues, grid, rests),
        }
    }

    pub fn is_playing(&self) -> bool {
        matches!(self, Shows::Record(record::Spec { song: Some(song) }) if song.plays)
    }
}

// In the order an image has its colours here, each dot as many of the screen's own as `dot` says, and so big in those.
pub fn paint(dots: &Dots, tones: &[Rgba], dot: u32, (w, h): (u32, u32)) -> image::RgbaImage {
    let part = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    let tones: Vec<_> = tones.iter().map(|tone| [part(tone.b), part(tone.g), part(tone.r), 255]).collect();
    let across = w as usize;
    let mut all = Vec::with_capacity(across * h as usize * 4 + across * dot as usize * 4);
    for row in dots.tones.chunks_exact(dots.w as usize) {
        let from = all.len();
        for x in 0..across {
            all.extend_from_slice(&tones[row[x / dot as usize] as usize]);
        }
        for _ in 1..dot {
            all.extend_from_within(from..from + across * 4);
        }
    }
    all.truncate(across * h as usize * 4);
    image::RgbaImage::from_raw(w, h, all).expect("the dots cover it")
}
