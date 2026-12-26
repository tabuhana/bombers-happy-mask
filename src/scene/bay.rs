// Weather: the town on the bay, seen from the hill above it. Far hills, the town that steps down its own hill to the harbour with the
// clock tower in it, the lighthouse at the end of the pier, the water that holds the sky, and the slope we stand on with its pines.
// The sky, the smoke, the flag, the boat, the water, the lights and what falls are all the forecast. Nothing moves for show.

use std::collections::HashSet;

use bombers_shared::see::Sky;

use super::*;

// The sky's second and third tones, the light round the sun, and the water, the hills and the trees.
const SA: u8 = OWN;
const SB: u8 = OWN + 1;
const GLOW: u8 = OWN + 2;
const WATER: u8 = OWN + 3;
const WATER2: u8 = OWN + 4;
const HILL: u8 = OWN + 5;
const HILL2: u8 = OWN + 6;
const TREE: u8 = OWN + 7;
const LIT: u8 = OWN + 8;
const RAIN2: u8 = OWN + 9;

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub hour: f32,
    pub sun: Sun,
    pub moon: Option<Moon>,
    pub sky: Sky,
    // In kilometres an hour, and where it comes from.
    pub wind: f32,
    pub wind_from: f32,
    pub rain: f32,
    // No town is picked: plain daylight, and nothing that would say anything.
    pub is_quiet: bool,
}

impl Spec {
    // How strong it blows and to which side: right above 0.
    fn blows(&self) -> f32 {
        if self.is_quiet { 0.0 } else { (self.wind_from + 180.0).to_radians().sin() * (self.wind / 25.0).clamp(0.0, 1.4) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Words {
    // On the sky.
    pub top: Inks,
    // On the ground at the foot, where it says whose forecast it is, and the big one has the hours, with the bars there.
    pub foot: Inks,
    pub bar: Rgba,
}

fn is_dim(when: Moment) -> bool {
    matches!(when, Moment::Dawn | Moment::Dusk)
}

// What the words at the foot lie on. Snow lies there too, but not under the hours.
fn ground_of(spec: &Spec, is_big: bool) -> u8 {
    if spec.sky == Sky::Snow && !is_big { LIGHT } else { DEEP }
}

// The words may lie across the first two tones of the sky.
fn look_and_flash(spec: &Spec, hues: Hues, is_big: bool) -> (Look, Words, Vec<Rgba>) {
    let mix = blend;
    let mut look = Look::new(hues, spec.hour, spec.sun, spec.sky);
    let (when, is_grey) = (look.when, is_overcast(spec.sky));
    let is_low = is_dim(when) && !is_grey;
    look.add(mix(look[S0], look[S1], 0.32));
    let top = look.words_on(S0);
    // The second tone keeps away from the words as far as the softer ones need, and the third goes halfway from it to the light at the
    // horizon, so the steps stay even.
    let away = if top.ink == hues.pale { hues.dark } else { hues.pale };
    for _ in 0..30 {
        if contrast(top.soft, look[SA]) >= READS + 0.15 {
            break;
        }
        look[SA] = mix(look[SA], away, 0.06);
    }
    let light = if is_low { look[WARM] } else { look[LIGHT] };
    look.add(mix(mix(look[SA], look[S1], 0.5), look[WARM], if is_low { 0.2 } else { 0.0 }));
    look.add(mix(look[S1], light, if is_grey { 0.22 } else if when == Moment::Night { 0.3 } else { 0.5 }));
    look.add(mix(look[SB], look[NEAR], 0.42));
    look.add(mix(look[SA], look[DEEP], 0.5));
    look.add(mix(look[FAR], look[S1], if when == Moment::Night { 0.1 } else { 0.45 }));
    look.add(mix(look[FAR], look[MID], 0.45));
    // Leaves are green by day and lose it as the light goes.
    look[LEAF] = mix(
        look[LEAF],
        look[NEAR],
        match when {
            Moment::Night => 0.62,
            Moment::Day => 0.1,
            _ => 0.35,
        },
    );
    look.add(mix(look[LEAF], look[DEEP], 0.4));
    look.add(mix(look[CLOUD], light, 0.45));
    let foot = look.words_on(ground_of(spec, is_big));
    let bar = mix(look[DEEP], foot.ink, 0.5);
    look.settle_sky();
    look.add(mix(look[RAIN], look[SA], 0.5));
    // Lightning lights the town without washing it out: the bolt and the light round it do the rest. The lower sky lights up a little less,
    // as the sky by the words can hardly light up at all, so no border shows between them.
    let mut lit = look.in_a_flash(&[(S0, top), (SA, top), (DEEP, foot)], (0.28, 0.22));
    for tone in [GLOW, LIT] {
        lit[tone as usize] = mix(look[tone], hues.pale, 0.22);
    }
    lit[SB as usize] = mix(lit[SA as usize], lit[S1 as usize], 0.5);
    (look, Words { top, foot, bar }, lit)
}

pub fn look(spec: &Spec, hues: Hues, is_big: bool) -> (Look, Words) {
    let (look, words, _) = look_and_flash(spec, hues, is_big);
    (look, words)
}

// Dots that come and go without a pattern anybody sees.
fn speckle(a: i32, b: i32) -> f32 {
    let n = (a as u32).wrapping_mul(374_761_393).wrapping_add((b as u32).wrapping_mul(668_265_263));
    let n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
    ((n ^ (n >> 16)) & 15) as f32
}

fn sign(of: i32) -> i32 {
    of.signum()
}

// How far each dot is from the words, so that what shines, floats or falls thins out before it reaches them: a soft border, never a line.
fn apart(dots: &Dots) -> Vec<f32> {
    let (w, h) = (dots.w as usize, dots.h as usize);
    let mut gap: Vec<f32> = dots.calm.iter().map(|is_calm| if *is_calm { 0.0 } else { 999.0 }).collect();
    for y in 0..h {
        for x in 0..w {
            let at = y * w + x;
            let mut is = gap[at];
            if x > 0 {
                is = is.min(gap[at - 1] + 1.0);
            }
            if y > 0 {
                is = is.min(gap[at - w] + 1.0);
                if x > 0 {
                    is = is.min(gap[at - w - 1] + 1.41);
                }
                if x + 1 < w {
                    is = is.min(gap[at - w + 1] + 1.41);
                }
            }
            gap[at] = is;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let at = y * w + x;
            let mut is = gap[at];
            if x + 1 < w {
                is = is.min(gap[at + 1] + 1.0);
            }
            if y + 1 < h {
                is = is.min(gap[at + w] + 1.0);
                if x + 1 < w {
                    is = is.min(gap[at + w + 1] + 1.41);
                }
                if x > 0 {
                    is = is.min(gap[at + w - 1] + 1.41);
                }
            }
            gap[at] = is;
        }
    }
    gap
}

// One of what stands in the water: where, its tone, and the row it is mirrored at.
type Standing = (i32, i32, u8, i32);

struct Star {
    x: i32,
    y: i32,
    phase: i32,
    is_big: bool,
}

struct Cloud {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    // A heap of domes on a flat foot. The others are long and thin.
    is_puffy: bool,
    phase: f32,
    is_dark: bool,
}

struct Drop {
    x: f32,
    y: f32,
    long: i32,
    falls: f32,
    tone: u8,
}

struct Flake {
    x: f32,
    y: f32,
    falls: f32,
    phase: f32,
    is_big: bool,
}

struct Lamp {
    x: i32,
    y: i32,
    from: i32,
    wide: i32,
    foot: i32,
}

struct Bay {
    dots: Dots,
    dice: Dice,
    sky: Sky,
    wind: f32,
    is_quiet: bool,
    is_wide: bool,
    is_night: bool,
    // Windows, lamps and the lighthouse are lit.
    is_lit: bool,
    // The sun or the moon is behind clouds.
    is_veiled: bool,
    // The first row under the words, the far shore, and the first row under the picture, where the hours of the big one are.
    top: i32,
    shore: i32,
    base: i32,
    // How much bigger all of it is than on the smallest.
    grows: f32,
    gap: Vec<f32>,
    // The first row of each, for every column.
    far: Vec<i32>,
    hill: Vec<i32>,
    slope: Vec<i32>,
    // Where the town and its quay begin.
    town: i32,
    quay: i32,
    sun: Option<(f32, bool)>,
    moon: Option<f32>,
    // Which side the light comes from, for the borders that catch it: -1 left, 1 right, 0 neither.
    lit_from: i32,
    is_slope: Vec<bool>,
    is_water: Vec<bool>,
    span: f32,
    // What snow lies on.
    tops: Vec<(i32, i32)>,
    lights: Vec<(i32, i32)>,
    pots: Vec<(i32, i32)>,
    flag: Option<(i32, i32)>,
    stands: Vec<Standing>,
    boat: Vec<Standing>,
    lamp: Option<Lamp>,
    stars: Vec<Star>,
    clouds: Vec<Cloud>,
    drops: Vec<Drop>,
    rings: Vec<(i32, i32, i32)>,
    flakes: Vec<Flake>,
    // And whether it is the main one, not the fork.
    bolt: Vec<(i32, i32, bool)>,
}

pub fn scene(spec: &Spec, hues: Hues, grid: Grid, rests: &[Calm]) -> Scene {
    let (look, _, lit) = look_and_flash(spec, hues, grid.is_big());
    let bay = Bay::new(spec, look.when, grid, rests);
    let lit = (!bay.bolt.is_empty()).then_some(lit);
    Scene { look, lit, moves: !spec.is_quiet, draw: Box::new(move |time| bay.at(time)) }
}

impl Bay {
    // Everything is laid out in the room under the words: the far shore halfway down it, the near slope at its foot.
    fn new(spec: &Spec, when: Moment, grid: Grid, rests: &[Calm]) -> Bay {
        let dots = Dots::new(grid, rests);
        let base = grid.h - if grid.is_big() { near(grid.h as f32 * 80.0 / 232.0) } else { 0 };
        let top = dots.calm_to;
        let room = (base - top).max(30) as f32;
        let many = (grid.w * grid.h) as usize;
        let is_night = when == Moment::Night;
        let mut bay = Bay {
            gap: apart(&dots),
            dots,
            dice: Dice::new(11),
            sky: spec.sky,
            wind: spec.blows(),
            is_quiet: spec.is_quiet,
            is_wide: grid.is_wide(),
            is_night,
            is_lit: is_night || is_dim(when),
            is_veiled: matches!(spec.sky, Sky::Cloudy | Sky::Fog) && !spec.is_quiet,
            top,
            shore: near(top as f32 + room * 0.5),
            base,
            grows: (room / 84.0).clamp(1.0, 2.0),
            far: Vec::new(),
            hill: Vec::new(),
            slope: Vec::new(),
            town: near(grid.w as f32 * if grid.is_wide() { 0.56 } else { 0.5 }),
            quay: grid.w,
            sun: None,
            moon: None,
            lit_from: 0,
            is_slope: vec![false; many],
            is_water: vec![false; many],
            span: 1.0,
            tops: Vec::new(),
            lights: Vec::new(),
            pots: Vec::new(),
            flag: None,
            stands: Vec::new(),
            boat: Vec::new(),
            lamp: None,
            stars: Vec::new(),
            clouds: Vec::new(),
            drops: Vec::new(),
            rings: Vec::new(),
            flakes: Vec::new(),
            bolt: Vec::new(),
        };
        let peak = bay.land(room);
        bay.fill(spec, when);
        bay.hills();
        bay.houses();
        bay.near_slope(room);
        bay.water();
        bay.pier();
        if spec.sky == Sky::Snow && !spec.is_quiet {
            bay.snow(room);
        }
        // The words at its foot lie on one tone.
        for rest in rests.iter().filter(|rest| !rest.is_top) {
            const MELTS: i32 = 26;
            for (x, y) in dots_in(rest.x0 - MELTS..rest.x1 + MELTS, rest.y0 - 3..bay.base) {
                let beside = (rest.x0 - x).max(x - rest.x1).max((rest.y0 - y) * 6).max(0) as f32 / MELTS as f32;
                let is_ground = bay.dots.nth(x, y).is_some_and(|nth| bay.is_slope[nth]) || beside == 0.0;
                if is_ground && (bayer(x, y) as f32) < (1.0 - beside) * 16.0 {
                    bay.ground(x, y, ground_of(spec, grid.is_big()));
                }
            }
        }
        if !spec.is_quiet {
            bay.weather(spec, peak);
        }
        bay
    }

    // So many dots, on one of this size.
    fn n(&self, dots: f32) -> i32 {
        near(dots * self.grows).max(1)
    }

    fn column(&self, x: f32) -> usize {
        near(x).clamp(0, self.dots.w - 1) as usize
    }

    // How high anything may stand over these columns: below the words.
    fn most(&self, from: f32, to: f32) -> i32 {
        self.dots.calm_under((from.floor() as i32).max(0), (to.ceil() as i32).min(self.dots.w - 1)) + 3
    }

    // From 0 on the words to 1 so many dots away from them.
    fn free(&self, x: i32, y: i32, dots: f32) -> f32 {
        self.dots.nth(x, y).map_or(0.0, |nth| smooth(0.0, dots, self.gap[nth]))
    }

    fn thins(&self, x: i32, y: i32, dots: f32) -> bool {
        (bayer(x, y) as f32) < self.free(x, y, dots) * 16.0
    }

    // Leaves are lighter where the light falls on them.
    fn leaf(&self, i: i32) -> u8 {
        if self.lit_from != 0 && sign(i) == self.lit_from { LEAF } else { TREE }
    }

    // ---- what stands still ----

    // The lines of the land. The far hills rise highest where the words leave the most room.
    fn land(&mut self, all: f32) -> i32 {
        let (w, width) = (self.dots.w, self.dots.w as f32);
        let phase = [(); 4].map(|()| self.dice.roll() * 6.0);
        let (shore, room) = (self.shore as f32, (self.shore - self.top) as f32);
        let mut peak = (f32::INFINITY, near(width * 0.45));
        for x in near(width * 0.22)..=near(width * 0.72) {
            let at = x as f32;
            let is = self.most(at - 8.0, at + 8.0) as f32 + (at - width * 0.45).abs() * 0.05;
            if is < peak.0 {
                peak = (is, x);
            }
        }
        let peak = peak.1;
        let other = peak as f32 + if (peak as f32) < width / 2.0 { 1.0 } else { -1.0 } * width * 0.28;
        for column in 0..w {
            let x = column as f32;
            let under = (self.most(x - 1.0, x + 1.0) + 1) as f32;
            let one = (1.0 - (x - peak as f32).abs() / (width * 0.2)).max(0.0).powf(1.5);
            let two = if self.is_wide { (1.0 - (x - other).abs() / (width * 0.12)).max(0.0).powf(1.4) } else { 0.0 };
            let is = 0.2 + 0.07 * (x * 0.04 + phase[0]).sin() + 0.04 * (x * 0.11 + phase[1]).sin() + 0.52 * one + 0.22 * two;
            self.far.push(near((shore - room * is - (x * 0.37 + phase[2]).sin().abs() * (one + two) * 1.5).max(under)));
            // The hill the town stands on rises from the harbour to the right, and a low one lies behind the pines on the left.
            let right = ((x - self.town as f32) / (w - self.town) as f32).clamp(0.0, 1.0);
            let left = (1.0 - x / (width * 0.34)).clamp(0.0, 1.0);
            let rises = (right.sqrt() * room * 0.5).max(left * left * room * 0.32);
            self.hill.push(near((shore - 1.0 - rises + (x * 0.23 + phase[3]).sin() * 0.7).max(under)));
            // The one we stand on is high on the left and goes down to the water on the right.
            let rises = (1.0 - x / (width * 0.38)).max(0.0);
            let waves = (x * 0.17 + phase[0]).sin() * 0.8 + (x * 0.045 + phase[1]).sin() * 1.6;
            let is = self.base as f32 - all * 0.15 - rises * rises * all * 0.2 + waves;
            // It rises to be behind the words at its foot.
            let words = self.dots.rests.iter().filter(|rest| !rest.is_top && rest.y0 < self.base);
            let is = words.map(|rest| (rest.y0 - 5) as f32 + waves + (x - rest.x1 as f32).max(rest.x0 as f32 - x).max(0.0) * 0.4).fold(is, f32::min);
            self.slope.push(near(is.min((self.base - 2) as f32)));
        }
        peak
    }

    // They climb as high as there is sky over where they are, and rise and set on the hills.
    fn place(&self, along: f32, r: i32) -> (f32, f32) {
        let x = self.dots.w as f32 * (0.1 + 0.8 * along);
        let column = self.column(x);
        let ground = self.far[column].min(self.hill[column]) as f32;
        let r = r as f32;
        let high = (self.dots.calm_under((x - r - 3.0).floor() as i32, (x + r + 3.0).ceil() as i32) as f32 + r + 4.0).max(r + 2.0);
        (x, ground - (std::f32::consts::PI * along).sin() * (ground - high).max(0.0))
    }

    // The sky with the sun or the moon in it.
    fn fill(&mut self, spec: &Spec, when: Moment) {
        let (w, shore) = (self.dots.w, self.shore);
        let (width, middle) = (w as f32, w as f32 / 2.0);
        let is_wet = is_wet(spec.sky);
        let is_open = !self.is_quiet && !is_wet && spec.sky != Sky::Snow;
        let (sun_r, moon_r) = (self.n(7.0), self.n(5.0));
        let (mut sun, mut moon) = (None, None);
        if is_open {
            let along = match spec.sun.both {
                Some((rise, set)) => Some((spec.hour - rise).rem_euclid(24.0) / (set - rise).rem_euclid(24.0).max(0.1)).filter(|along| *along <= 1.0),
                None => spec.sun.is_up.then_some(spec.hour / 24.0),
            };
            sun = along.map(|along| (self.place(along, sun_r), !(0.1..=0.9).contains(&along)));
            moon = spec.moon.and_then(|moon| {
                let long = (moon.set - moon.rise).rem_euclid(24.0);
                let along = (spec.hour - moon.rise).rem_euclid(24.0) / if long == 0.0 { 24.0 } else { long };
                (along <= 1.0).then(|| (self.place(along, moon_r), moon))
            });
        }
        let side = |x: f32| if x < middle { -1 } else { 1 };
        self.lit_from = match (sun, moon) {
            _ if self.is_veiled => 0,
            (Some(((x, _), _)), _) => side(x),
            (None, Some(((x, _), _))) if self.is_night => side(x),
            _ => 0,
        };
        self.sun = sun.map(|((x, _), is_low)| (x, is_low));
        self.moon = moon.map(|((x, _), _)| x);

        // Four tones from the top down to the hills, each melting into the next over so many rows that it is one light and no bands.
        let (top, room) = (self.top as f32, (shore - self.top) as f32);
        let band = near(room * 0.3).max(6) as f32;
        let under = top + (band / 2.0).ceil() + 1.0;
        let one = if self.is_quiet { under } else { (top * 0.5 + 0.5).floor() };
        let two = ((top + room * 0.3 + 0.5).floor()).max(under).max(one + band);
        // Under a grey sky the light at the horizon is low, mostly behind the hills.
        let is_grey = is_overcast(spec.sky) && !self.is_quiet;
        let three = ((top + room * if is_grey { 0.9 } else { 0.68 } + 0.5).floor()).max(two + band);
        let steps = [(one, S0, SA), (two, SA, SB), (three, SB, S1)];
        for y in 0..shore.min(self.dots.h) {
            for x in 0..w {
                let mut tone = S0;
                for (at, from, to) in steps {
                    let share = ((y as f32 - at) / band + 0.5).clamp(0.0, 1.0);
                    tone = if (bayer(x, y) as f32) < share * 16.0 { to } else { from };
                    if share < 1.0 {
                        break;
                    }
                }
                let nth = (y * w + x) as usize;
                self.dots.tones[nth] = tone;
                self.dots.sky[nth] = true;
            }
        }
        // Low in the sky the light gathers, most of it towards the sun, and at dusk all along the hills.
        if is_open {
            let is_low = is_dim(when);
            let from = shore - near(room * if is_low { 0.6 } else { 0.4 });
            for y in from.max(0)..shore {
                for x in 0..w {
                    let to = |there: Option<f32>, reach: f32| there.map(|there| (1.0 - (x as f32 - there).abs() / (width * reach)).max(0.0));
                    let side = to(self.sun.map(|(x, _)| x), 0.55).or(to(self.moon, 0.4)).unwrap_or(0.0);
                    let much = if self.is_night { side * 0.45 } else { side * 0.55 + if is_low { 0.45 } else { 0.15 } };
                    let much = smooth(from as f32, shore as f32, y as f32) * much * if self.is_veiled || is_grey { 0.35 } else { 1.0 };
                    self.shine(x, y, much, 8.0);
                }
            }
        }
        if let Some((at, is_low)) = sun {
            let (reach, much) = if self.is_veiled { (2.2, 0.45) } else { (4.4, 1.0) };
            self.shines(at, sun_r, reach, much);
            let (x, y) = (near(at.0), near(at.1));
            for (i, j) in round(sun_r as f32) {
                if !self.is_veiled || bayer(x + i, y + j) < 8 {
                    self.dots.air(x + i, y + j, if is_low { WARM } else { LIGHT });
                }
            }
        }
        if let Some((at, moon)) = moon {
            if self.is_night && !self.is_veiled {
                self.shines(at, moon_r, 3.2, 0.6);
            }
            self.full_moon(at, moon_r, moon);
        }
        if self.is_night && !self.is_quiet && matches!(spec.sky, Sky::Clear | Sky::Partly) {
            for _ in 0..near(width * room / 40.0) {
                let (x, y) = (self.dice.below(w), self.dice.below(shore - 2));
                let column = x as usize;
                let is_free = self.free(x, y, 4.0) >= 1.0 && self.dots.is_sky(x, y) && self.dots.get(x, y) != Some(GLOW);
                if is_free && y < self.far[column].min(self.hill[column]) - 2 {
                    let (phase, is_big) = (self.dice.below(40), self.dice.roll() < 0.1);
                    self.stars.push(Star { x, y, phase, is_big });
                }
            }
        }
    }

    fn shine(&mut self, x: i32, y: i32, much: f32, away: f32) {
        if self.dots.is_sky(x, y) && (bayer(x, y) as f32) < much * self.free(x, y, away) * 16.0 {
            self.dots.tones[(y * self.dots.w + x) as usize] = GLOW;
        }
    }

    // A wide soft light, thinning out as it goes.
    fn shines(&mut self, (cx, cy): (f32, f32), r: i32, reach: f32, much: f32) {
        let (r, reach) = (r as f32, r as f32 * reach);
        for y in (cy - reach).floor() as i32..=(cy + reach).ceil() as i32 {
            for x in (cx - reach).floor() as i32..=(cx + reach).ceil() as i32 {
                let far = (x as f32 - cx).hypot(y as f32 - cy);
                if far <= reach {
                    self.shine(x, y, if far < r + 1.5 { 1.0 } else { ((reach - far) / (reach - r - 1.5)).powf(1.7) * much }, 14.0);
                }
            }
        }
    }

    // As full as it is, with one dark sea on it. Two would look like eyes.
    fn full_moon(&mut self, at: (f32, f32), r: i32, moon: Moon) {
        let (x, y) = (near(at.0), near(at.1));
        for j in -r - 1..=r + 1 {
            for i in -r - 1..=r + 1 {
                if (i * i + j * j) as f32 > (r * r) as f32 + r as f32 * 0.5 {
                    continue;
                }
                let half = ((r * r - j * j).max(0) as f32).sqrt();
                let half = if half == 0.0 { 1.0 } else { half };
                let border = (1.0 - 2.0 * moon.full) * half;
                let is_lit = if moon.lit_left { (i as f32) < -border + 0.3 } else { i as f32 > border - 0.3 };
                if !is_lit || (self.is_veiled && bayer(x + i, y + j) >= 7) {
                    continue;
                }
                let is_sea = !self.is_veiled && r >= 4 && matches!((i, j), (-2, -1 | 0) | (-1, -1) | (1, 2));
                self.dots.air(x + i, y + j, if is_sea { CLOUD } else { LIGHT });
            }
        }
    }

    fn hills(&mut self) {
        let (w, shore) = (self.dots.w, self.shore);
        let end = shore as f32;
        for x in 0..w {
            let from = self.far[x as usize];
            let falls = self.far[(x + 2).min(w - 1) as usize] - self.far[(x - 2).max(0) as usize];
            let (dark_from, dark_to) = ((from + self.n(4.0)) as f32, (from + self.n(14.0)) as f32);
            for y in from..shore {
                let (dot, row) = (bayer(x, y) as f32, y as f32);
                let tone = match falls * self.lit_from {
                    // Paler towards their foot.
                    _ if dot < smooth((from + 2) as f32, end + 3.0, row) * 0.6 * 16.0 => S1,
                    1.. if y == from && !self.is_night => S1,
                    // Away from the light it is in shadow under the ridge.
                    ..-1 if dot < (1.0 - smooth(dark_from, dark_to, row)) * 16.0 => HILL2,
                    _ => HILL,
                };
                self.dots.set(x, y, tone);
            }
            self.tops.push((x, from));
        }
        for x in 0..w {
            let from = self.hill[x as usize];
            if from >= shore - 1 {
                continue;
            }
            for y in from..shore {
                self.dots.mix(x, y, HILL2, HILL, smooth(from as f32, end + 4.0, y as f32) * 0.3);
            }
            self.tops.push((x, from));
        }
        // Trees along the top of the town's.
        let mut x = self.town + self.n(6.0);
        while x < w {
            let r = self.n(1.5) as f32 + self.dice.roll() * self.grows;
            let y = self.hill[x as usize];
            let far = r.ceil() as i32;
            for j in -far..=0 {
                for i in -far..=far {
                    if (i * i + j * j) as f32 <= r * r + r * 0.5 {
                        let tone = if j < 0 { self.leaf(i) } else { TREE };
                        self.dots.set(x + i, y + j, tone);
                    }
                }
            }
            self.tops.push((x, near(y as f32 - r)));
            x += self.n(3.0) + self.dice.below(self.n(4.0));
        }
    }

    // Rows of houses that climb the hill from the harbour, the back ones first, and the clock tower among them.
    fn houses(&mut self) {
        let (w, shore, town) = (self.dots.w, self.shore, self.town);
        let step = self.n(4.0);
        let highest = self.hill[town as usize..].iter().copied().min().unwrap_or(shore);
        let rows = ((shore - highest) / step).clamp(2, 6);
        for row in (0..rows).rev() {
            let foot = shore - row * step;
            let mut x = town - self.n(6.0);
            while x < w && self.hill[x.max(0) as usize] > foot - self.n(2.0) {
                x += 1;
            }
            if row == 0 {
                self.quay = x;
            }
            x += self.dice.below(3);
            let mut nth = 0;
            while x < w {
                let wide = self.n(5.0) + self.dice.below(self.n(4.0));
                if row > 0 && self.dice.roll() < 0.2 {
                    let (cx, cy, r) = (near(x as f32 + wide as f32 / 2.0), foot - self.n(2.0), self.n(2.0));
                    for (i, j) in round(r as f32) {
                        let tone = self.leaf(i);
                        self.dots.set(cx + i, cy + j, tone);
                    }
                    self.tops.push((cx, cy - r));
                    x += wide;
                    continue;
                }
                self.house(x, foot, wide, nth, row == 0);
                nth += 1;
                x += wide;
                if self.flag.is_none() && row == (rows - 1).min(2) && x as f32 > town as f32 + (w - town) as f32 * 0.25 {
                    self.flag = self.tower(x + self.n(3.0), foot);
                    x += self.n(7.0);
                }
            }
        }
        // The quay along the harbour, with its lamps.
        for x in (self.quay - 1).max(0)..w {
            self.dots.set(x, shore, PAVE);
            self.dots.set(x, shore + 1, FRAME);
        }
        let mut x = self.quay + self.n(7.0);
        while x < w - 2 {
            let high = self.n(4.0);
            self.dots.rect(x, shore - high, 1, high, DEEP);
            self.dots.set(x, shore - high - 1, if self.is_lit { WARM } else { FRAME });
            if self.is_lit {
                self.lights.push((x, shore - high - 1));
            }
            x += self.n(30.0);
        }
    }

    fn house(&mut self, x: i32, foot: i32, wide: i32, nth: i32, is_first: bool) {
        let is_gable = self.dice.roll() < 0.55;
        let roof = if is_gable { near(wide as f32 / 2.4).max(2) } else { self.n(2.0) };
        let high = self.n(3.0) + self.dice.below(self.n(3.0)) + if is_first { self.n(1.0) } else { 0 };
        let high = high.min(foot - roof - self.most(x as f32, (x + wide) as f32) - 1);
        if high < 2 {
            return;
        }
        let top = foot - high;
        self.dots.rect(x, top, wide, high, if nth % 3 == 1 { WALL2 } else { WALL });
        if self.lit_from != 0 {
            self.dots.rect(if self.lit_from > 0 { x } else { x + wide - 1 }, top, 1, high, FRAME);
        }
        if is_gable {
            let middle = x as f32 + (wide - 1) as f32 / 2.0;
            for j in 0..roof {
                let half = (j + 1) as f32 / roof as f32 * (wide as f32 / 2.0 + 0.5);
                let (from, to) = ((middle - half).ceil() as i32, (middle + half).floor() as i32);
                self.dots.rect(from, top - roof + j, to - from + 1, 1, ROOF);
                if self.lit_from != 0 {
                    self.dots.set(if self.lit_from < 0 { from } else { to }, top - roof + j, EDGE);
                }
            }
            self.tops.push((near(middle), top - roof));
        } else {
            for j in 0..roof {
                let within = roof - 1 - j;
                self.dots.rect(x - 1 + within, top - roof + j, wide + 2 - within * 2, 1, if j == 0 { EDGE } else { ROOF });
            }
            self.tops.extend((x..x + wide).map(|x| (x, top - roof)));
            if self.dice.roll() < 0.6 {
                let (at, tall) = (x + 1 + self.dice.below((wide - 3).max(1)), self.n(2.0));
                self.dots.rect(at, top - roof - tall, self.n(1.0), tall, WALL2);
                if self.pots.len() < 3 && at > 4 && at < self.dots.w - 4 {
                    self.pots.push((at, top - roof - tall - 1));
                }
            }
        }
        let share = if self.is_night { 0.5 } else if self.is_lit { 0.28 } else { 0.0 };
        for y in (top + 1..foot - 1).step_by(2) {
            for x in (x + 1..x + wide - 1).step_by(2) {
                let is_on = self.dice.roll() < share;
                self.dots.set(x, y, if is_on { WARM } else { GLASS });
                if is_on {
                    self.lights.push((x, y));
                }
            }
        }
    }

    // And where its flag is, when there is room for one at all.
    fn tower(&mut self, cx: i32, foot: i32) -> Option<(i32, i32)> {
        let (wide, cap) = (self.n(5.0) | 1, self.n(4.0));
        let high = self.n(17.0).min(foot - cap - self.n(5.0) - self.most((cx - wide) as f32, (cx + wide) as f32));
        if high < self.n(9.0) {
            return None;
        }
        let (x, top) = (cx - wide / 2, foot - high);
        self.dots.rect(x, top, wide, high, WALL2);
        if self.lit_from != 0 {
            self.dots.rect(if self.lit_from > 0 { x } else { x + wide - 1 }, top, 1, high, FRAME);
        }
        self.dots.rect(x - 1, top, wide + 2, 1, FRAME);
        let (face, at) = (wide - 2, top + self.n(2.0));
        self.dots.rect(x + 1, at, face, face, if self.is_lit { WARM } else { SILL });
        self.dots.set(cx, at + face / 2, FRAME);
        self.dots.set(cx, at + face / 2 - 1, FRAME);
        if self.is_lit {
            self.lights.push((cx, at + face - 1));
        }
        for y in (at + face + self.n(2.0)..foot - self.n(2.0)).step_by(self.n(3.0) as usize) {
            let is_on = self.is_lit && self.dice.roll() < 0.5;
            self.dots.set(cx, y, if is_on { WARM } else { GLASS });
        }
        for j in 0..cap {
            let half = near((j + 1) as f32 / cap as f32 * (wide / 2 + 1) as f32);
            self.dots.rect(cx - half, top - cap + j, half * 2 + 1, 1, ROOF);
            if self.lit_from != 0 {
                self.dots.set(cx + self.lit_from * half, top - cap + j, EDGE);
            }
        }
        self.tops.push((cx, top - cap));
        let pole = self.n(4.0);
        self.dots.rect(cx, top - cap - pole, 1, pole, DEEP);
        Some((cx, top - cap - pole))
    }

    fn ground(&mut self, x: i32, y: i32, tone: u8) {
        if let Some(nth) = self.dots.nth(x, y) {
            self.dots.set(x, y, tone);
            self.is_slope[nth] = true;
        }
    }

    // Grass along its top, reeds where it meets the water, and the pines.
    fn near_slope(&mut self, all: f32) {
        let (w, width) = (self.dots.w, self.dots.w as f32);
        for x in 0..w {
            let from = self.slope[x as usize];
            for y in from..self.base {
                let is_deep = (bayer(x, y) as f32) < smooth(from as f32, from as f32 + all * 0.22, y as f32) * 16.0;
                self.ground(x, y, if is_deep { DEEP } else { NEAR });
            }
            self.tops.push((x, from));
            if self.dice.roll() < 0.55 {
                let high = 1 + self.dice.below(self.n(3.0));
                let leans = if self.wind.abs() > 0.3 { self.wind.signum() as i32 } else { 0 };
                for j in 1..=high {
                    self.ground(x + if j == high && high > 1 { leans } else { 0 }, from - j, NEAR);
                }
            }
        }
        for nth in 0..7 {
            let x = near(width * (0.25 + nth as f32 * 0.012) + self.dice.roll() * 3.0);
            let root = self.slope[self.column(x as f32)];
            let high = self.n(5.0) + self.dice.below(self.n(6.0));
            for j in 1..=high {
                self.ground(x, root - j, DEEP);
            }
            if nth % 2 == 0 {
                for j in 1..=self.n(3.0) {
                    self.ground(x + 1, root - high + j, DEEP);
                }
            }
        }
        // Between them the sunrise is seen.
        self.pine(0.0, all * 0.8);
        if self.is_wide {
            self.pine(width * 0.055, all * 0.5);
        }
        self.pine(width * 0.2, all * 0.62);
        self.pine(width * 0.265, all * 0.42);
        self.dots.rect(0, self.base, w, self.dots.h - self.base, DEEP);
    }

    fn pine(&mut self, x: f32, high: f32) {
        let root = self.slope[self.column(x)] + self.n(1.0);
        let high = near(high).min(root - self.most(x - high * 0.22, x + high * 0.22) - 1);
        if high < self.n(10.0) {
            return;
        }
        let x = near(x);
        let tier = near(high as f32 / 6.0).max(3);
        for j in 0..high {
            let y = root - high + j;
            let half = near((j % tier) as f32 * 0.55 + j as f32 * 0.13);
            for i in -half..=half {
                let tone = self.leaf(i);
                self.ground(x + i, y, tone);
            }
            if j % tier == 0 {
                self.tops.push((x, y));
            }
        }
        for j in 0..self.n(2.0) {
            self.ground(x, root + j, DEEP);
        }
    }

    // All between the far shore and the near slope that isn't the quay, reeds or grass.
    fn water(&mut self) {
        let mut deepest = self.shore + 2;
        for x in 0..self.dots.w {
            let to = self.slope[x as usize];
            deepest = deepest.max(to);
            for y in self.shore..to.min(self.base) {
                let nth = (y * self.dots.w + x) as usize;
                if self.is_slope[nth] || (x >= self.quay - 1 && y <= self.shore + 1) {
                    continue;
                }
                self.is_water[nth] = true;
                self.dots.set(x, y, WATER);
            }
        }
        self.span = (deepest - self.shore) as f32;
    }

    // What stands in the water: the pier, the lighthouse at its end, and a boat at its mooring.
    fn pier(&mut self) {
        let end = near(self.quay as f32 - self.dots.w as f32 * if self.is_wide { 0.1 } else { 0.15 });
        let long = self.quay - end;
        let deep = near((self.slope[self.column(end as f32)] - self.shore) as f32 * 0.22).max(3);
        let foot = self.shore + deep;
        if long >= 3 {
            // Its top catches the light and its face is in shadow. It comes towards us, so it is thicker further out.
            for i in 0..=long {
                let along = i as f32 / long as f32;
                let (x, y) = (self.quay - i, near(self.shore as f32 + 1.0 + (deep - 1) as f32 * along));
                let thick = 2 + near(along * self.n(2.0) as f32);
                self.stands.push((x, y, SILL, y + thick));
                self.stands.extend((1..=thick).map(|j| (x, y + j, if j == 1 { PAVE } else { FRAME }, y + thick)));
                if i % self.n(5.0) == 2 {
                    self.stands.push((x, y + thick + 1, DEEP, y + thick));
                }
            }
            let wide = self.n(3.0);
            let high = self.n(14.0).min(foot - self.most((end - 2) as f32, (end + 2) as f32) - self.n(5.0));
            if high >= self.n(7.0) {
                let (from, stripe) = (end - wide / 2, self.n(2.0));
                for j in 0..high {
                    self.stands.extend((0..wide).map(|i| (from + i, foot - 1 - j, if (j / stripe) % 2 == 1 { ACC } else { SILL }, foot)));
                }
                let top = foot - 1 - high;
                self.stands.extend((-1..=wide).flat_map(|i| [(from + i, top, FRAME, foot), (from + i, foot, FRAME, foot)]));
                self.stands.extend((0..wide).flat_map(|i| [(from + i, top - 1, GLASS, foot), (from + i, top - 2, GLASS, foot), (from + i, top - 3, DEEP, foot)]));
                self.stands.push((end, top - 4, DEEP, foot));
                self.lamp = Some(Lamp { x: end, y: top - 1, from, wide, foot });
            }
        }
        let wide = self.n(9.0);
        let x = near((end + self.quay) as f32 / 2.0 - wide as f32 / 2.0);
        let lies = (foot + self.n(5.0)).min(self.slope[self.column(x as f32)] - self.n(3.0));
        if lies > self.shore + 4 && long >= wide + 4 {
            let (mast, high) = (x + near(wide as f32 * 0.4), self.n(11.0));
            let (sail, broad) = (high - self.n(3.0), self.n(5.0) as f32);
            self.boat.extend((0..wide).map(|i| (x + i, lies - 1, if i == wide - 1 { FRAME } else { SILL }, lies)));
            self.boat.extend((1..wide - 1).map(|i| (x + i, lies, FRAME, lies)));
            self.boat.extend((2..=high).map(|j| (mast, lies - j, DEEP, lies)));
            for j in 0..sail {
                self.boat.extend((1..=near((j + 1) as f32 / sail as f32 * broad)).map(|i| (mast + i, lies - high + 1 + j, SILL, lies)));
            }
        }
    }

    // On every ridge, roof and tree, and on the slope we stand on.
    fn snow(&mut self, all: f32) {
        let w = self.dots.w;
        self.dots.tones.iter_mut().filter(|tone| matches!(**tone, ROOF | EDGE)).for_each(|tone| *tone = CLOUD);
        for (x, y) in std::mem::take(&mut self.tops) {
            for (y, is_whole) in [(y, true), (y + 1, false)] {
                let Some(nth) = self.dots.nth(x, y).filter(|nth| !self.dots.sky[*nth]) else { break };
                if is_whole || bayer(x, y) < 8 {
                    self.dots.tones[nth] = LIGHT;
                }
            }
        }
        for x in 0..w {
            let from = self.far[x as usize];
            for y in from..(from + self.n(4.0)).min(self.shore) {
                if bayer(x, y) < 8 {
                    self.dots.tones[(y * w + x) as usize] = LIGHT;
                }
            }
            let from = self.slope[x as usize];
            let has_hours = self.base < self.dots.h;
            let to = self.base as f32 + if has_hours { 0.0 } else { all * 0.3 };
            for y in from..self.base {
                let nth = (y * w + x) as usize;
                if self.is_slope[nth] {
                    self.dots.tones[nth] = match bayer(x, y) {
                        dot if has_hours && y > self.base - self.n(6.0) && dot < 8 => DEEP,
                        dot if (dot as f32) < smooth((from + self.n(2.0)) as f32, to, y as f32) * 16.0 => CLOUD,
                        _ => LIGHT,
                    };
                }
            }
        }
    }

    // ---- what moves ----

    fn weather(&mut self, spec: &Spec, peak: i32) {
        let (w, h) = (self.dots.w, self.dots.h);
        let (width, room) = (w as f32, (self.shore - self.top) as f32);
        let is_wet = is_wet(self.sky);
        if self.sky == Sky::Partly || is_overcast(self.sky) {
            let is_puffy = self.sky == Sky::Partly;
            for _ in 0..if is_puffy { near(width / 55.0).max(2) } else { near(width / 34.0).max(3) } {
                let (least, more) = if is_puffy { ((14.0, 14.0), (5.0, 4.0)) } else { ((44.0, 70.0), (3.0, 4.0)) };
                let wide = self.n(least.0) as f32 + self.dice.roll() * self.n(least.1) as f32;
                let high = self.n(more.0) as f32 + self.dice.roll() * self.n(more.1) as f32;
                let y = self.dice.roll();
                let y = if is_puffy { self.top as f32 + room * 0.2 + y * room * 0.4 } else { y * (self.shore as f32 - room * 0.15) };
                let (x, phase) = (self.dice.roll() * (width + wide) - wide / 2.0, self.dice.roll() * 6.0);
                let is_dark = !is_puffy && is_wet && self.dice.roll() < 0.4;
                self.clouds.push(Cloud { x, y, w: wide, h: high, is_puffy, phase, is_dark });
            }
        }
        let falls = match self.sky {
            Sky::Drizzle => Some((150.0, 4.0, 2.6)),
            Sky::Rain => Some((64.0, 7.0, 4.0)),
            Sky::Storm => Some((46.0, 9.0, 5.0)),
            _ => None,
        };
        // Each has its own place in a row of numbers that fills the picture evenly, never in clumps.
        let spread = |nth: i32, by: f64, from: f64, of: i32| ((f64::from(nth) * by + from).fract() * f64::from(of)) as f32;
        if let Some((one_in, long, fast)) = falls {
            for nth in 0..near((w * h) as f32 / one_in * (0.8 + spec.rain.min(3.0) * 0.1)) {
                let is_front = nth % 4 == 0;
                self.drops.push(Drop {
                    x: spread(nth, 0.618_033_9, 0.0, w),
                    y: spread(nth, 0.754_877_7, 0.31, h + 20),
                    long: self.n(if is_front { long } else { (long * 0.6).max(3.0) }),
                    falls: if is_front { 1.5 } else { 1.0 } * fast * self.grows * (0.9 + self.dice.roll() * 0.2),
                    tone: if is_front { RAIN } else { RAIN2 },
                });
            }
            for _ in 0..(w + 4) / 5 {
                let x = self.dice.below(w);
                let y = self.shore + 3 + self.dice.below((self.slope[x as usize] - self.shore - 4).max(1));
                if self.dots.nth(x, y).is_some_and(|nth| self.is_water[nth]) {
                    let phase = self.dice.below(8);
                    self.rings.push((x, y, phase));
                }
            }
        }
        if self.sky == Sky::Snow {
            for nth in 0..(w * h + 39) / 40 {
                let falls = (0.3 + self.dice.roll() * 0.35) * self.grows;
                let (phase, is_big) = (self.dice.roll() * 6.0, self.dice.roll() < 0.25);
                self.flakes.push(Flake { x: spread(nth, 0.618_033_9, 0.0, w), y: spread(nth, 0.754_877_7, 0.1, h), falls, phase, is_big });
            }
        }
        if self.sky == Sky::Storm {
            self.lightning(peak);
        }
    }

    // One bright, thin line without a gap, from the top of the sky where the words leave room down to the far hills, and one small fork.
    fn lightning(&mut self, peak: i32) {
        let width = self.dots.w as f32;
        let mut best = (f32::INFINITY, near(width * 0.6));
        for x in near(width * 0.3)..=near(width * 0.8) {
            let is_at_peak = ((x - peak).abs() as f32) < width * 0.08;
            let is = self.dots.calm_under(x - 3, x + 3) as f32 + (x as f32 - width * 0.6).abs() * 0.04 + if is_at_peak { 4.0 } else { 0.0 };
            if is < best.0 {
                best = (is, x);
            }
        }
        let x = best.1;
        let mut seen = HashSet::new();
        let (top, foot) = (self.dots.calm_under(x - 2, x + 2), self.far[self.column(x as f32)]);
        let joints = self.zigzag((x, top), foot, 0, true, &mut seen);
        if joints.len() > 3 {
            let (x, y) = joints[((joints.len() as f32 * 0.4) as usize).max(1)];
            // It goes to the side where there are no words.
            let reach = near(width * 0.18);
            let (left, right) = (self.dots.calm_under((x - reach).max(0), x - 1), self.dots.calm_under(x + 1, (x + reach).min(self.dots.w - 1)));
            let leans = self.n(3.0) * if left <= right { -1 } else { 1 };
            self.zigzag((x, y), y + near((foot - y) as f32 * 0.45), leans, false, &mut seen);
        }
    }

    // It runs mostly down and kinks a little to one side, seldom twice the same way. Where it has its joints.
    fn zigzag(&mut self, (mut x, mut y): (i32, i32), to: i32, leans: i32, is_main: bool, seen: &mut HashSet<(i32, i32)>) -> Vec<(i32, i32)> {
        let mut joints = vec![(x, y)];
        let mut side = if leans != 0 { sign(leans) } else if self.dice.roll() < 0.5 { -1 } else { 1 };
        while y < to {
            let down = (to - y).min(self.n(4.0) + self.dice.below(self.n(7.0)));
            let mut by = side * (self.n(2.0) + self.dice.below(self.n(4.0))) + leans;
            // One that would reach the words goes the other way.
            let is_clear = |by: i32| {
                let half = (near(x as f32 + by as f32 / 2.0), near(y as f32 + down as f32 / 2.0));
                self.free(x + by, y + down, 3.0) > 0.5 && self.free(half.0, half.1, 3.0) > 0.5
            };
            if !is_clear(by) && is_clear(-by) {
                (by, side) = (-by, -side);
            }
            let steps = by.abs().max(down).max(1);
            for step in 0..=steps {
                let along = step as f32 / steps as f32;
                let (x, y) = (near(x as f32 + by as f32 * along), near(y as f32 + down as f32 * along));
                if x >= 0 && x < self.dots.w && y < self.far[x as usize] && seen.insert((x, y)) {
                    self.bolt.push((x, y, is_main));
                }
            }
            (x, y) = (x + by, y + down);
            joints.push((x, y));
            if self.dice.roll() < 0.8 {
                side = -side;
            }
        }
        joints
    }

    // How far to the side a dot of the water shows what it holds.
    fn ripples(&self, x: i32, y: i32, time: f32) -> i32 {
        if self.is_quiet {
            return 0;
        }
        let flows = 0.25 + self.wind.abs() * 0.6 + if is_wet(self.sky) { 0.25 } else { 0.0 };
        let deep = (y - self.shore) as f32;
        near((deep * 1.1 + x as f32 * 0.06 + time * 0.3 * (0.5 + flows)).sin() * (0.3 + deep / self.span * 2.0) * flows * self.grows)
    }

    fn at(&self, time: f32) -> Frame {
        let mut dots = self.dots.clone();
        let step = time.floor() as i32;
        self.stars(&mut dots, step);
        self.clouds(&mut dots, time);
        let beat = step % 52;
        let (strikes, is_flash) = (matches!(beat, 0 | 1 | 3) && !self.bolt.is_empty(), matches!(beat, 0 | 3) && !self.bolt.is_empty());
        if is_flash {
            // Light only close round the main line, so that the line itself stays the brightest and the thinnest.
            for (x, y, _) in self.bolt.iter().filter(|(.., is_main)| *is_main) {
                for x in [x - 1, x + 1] {
                    if (x + y) & 1 == 1 && self.free(x, *y, 3.0) > 0.5 {
                        dots.air(x, *y, GLOW);
                    }
                }
            }
        }
        self.smoke(&mut dots, time);
        self.waves(&mut dots, step);
        self.hold_the_sky(&mut dots, time, step);
        self.lights_on_water(&mut dots, time, step);
        self.stand(&mut dots, &self.stands, 0, time);
        let sways = (self.wind.abs() * 1.2 + if is_wet(self.sky) { 0.4 } else { 0.0 }).min(1.0);
        self.stand(&mut dots, &self.boat, if self.is_quiet { 0 } else { near((time * 0.55).sin() * sways) }, time);
        if self.is_lit && step % 20 < 3 {
            self.lighthouse(&mut dots, time);
        }
        self.rings(&mut dots, step);
        if self.sky == Sky::Fog && !self.is_quiet {
            self.fog(&mut dots, time);
        }
        self.falls(&mut dots, time);
        if strikes {
            // Over the rain, so that nothing breaks it.
            self.bolt.iter().filter(|(x, y, _)| self.free(*x, *y, 3.0) > 0.5).for_each(|(x, y, _)| dots.put(*x, *y, LIGHT));
        }
        Frame { dots, is_flash }
    }

    fn stars(&self, dots: &mut Dots, step: i32) {
        for star in &self.stars {
            let at = (step + star.phase) % 40;
            if at > 2 {
                dots.air(star.x, star.y, LIGHT);
                if star.is_big && at > 24 {
                    [(-1, 0), (1, 0), (0, -1), (0, 1)].into_iter().for_each(|(i, j)| dots.air(star.x + i, star.y + j, GLOW));
                }
            }
        }
    }

    fn clouds(&self, dots: &mut Dots, time: f32) {
        for cloud in &self.clouds {
            let drifts = time * (self.wind * 0.05 + if self.wind >= 0.0 { 0.012 } else { -0.012 }) * self.grows;
            let cx = (cloud.x + drifts + cloud.w).rem_euclid(self.dots.w as f32 + cloud.w * 2.0) - cloud.w;
            let half = cloud.w / 2.0;
            for i in -(half.ceil() as i32)..=half.ceil() as i32 {
                let along = i as f32 / half;
                if along.abs() > 1.0 {
                    continue;
                }
                let round = 1.0 - along * along;
                let high = if cloud.is_puffy { cloud.h * round.sqrt() * (0.7 + 0.3 * (i as f32 * 0.45 + cloud.phase).sin().abs()) } else { cloud.h * round };
                for j in (0..high.ceil() as i32).map(|j| j as f32) {
                    let (x, y) = (near(cx + i as f32), near(cloud.y - j + if cloud.is_puffy { 0.0 } else { high / 2.0 }));
                    let tone = if !cloud.is_puffy {
                        // It thins out towards its ends.
                        if bayer(x, y) as f32 >= (1.0 - along.abs().powf(2.5)) * 16.0 {
                            continue;
                        }
                        if cloud.is_dark { S0 } else { CLOUD }
                    } else if j == 0.0 && bayer(x, y) < 7 {
                        SB
                    } else if j >= high - 1.2 && (self.lit_from == 0 || sign(i) != -self.lit_from || j > high * 0.6) {
                        LIT
                    } else {
                        CLOUD
                    };
                    if self.thins(x, y, 7.0) {
                        dots.air(x, y, tone);
                    }
                }
            }
        }
    }

    // It leans with the wind and shows how strong that is.
    fn smoke(&self, dots: &mut Dots, time: f32) {
        const LIFE: f32 = 24.0;
        if self.is_quiet {
            return;
        }
        let lift = 1.0 - (self.wind.abs() * 0.55).min(0.62);
        for (px, py) in &self.pots {
            for nth in (0..10).map(|nth| nth as f32) {
                let age = (time * 0.7 + nth * (LIFE / 10.0)).rem_euclid(LIFE);
                let x = *px as f32 + self.wind * age * 0.6 * self.grows + ((age + nth) * 0.4).sin() * 0.5 * lift;
                let y = *py as f32 - age * 0.4 * lift * self.grows;
                let r = age / LIFE * 1.8 * self.grows;
                let far = r.ceil() as i32;
                for j in -far..=far {
                    for i in -far..=far {
                        let (x, y) = (near(x + i as f32), near(y + j as f32));
                        if (i * i + j * j) as f32 <= r * r + 0.6 && (bayer(x, y) as f32) < (1.0 - age / LIFE) * 15.0 && self.thins(x, y, 4.0) {
                            dots.put(x, y, SMOKE);
                        }
                    }
                }
            }
        }
    }

    // The flag streams out the way the wind blows, and hangs when there is none.
    fn waves(&self, dots: &mut Dots, step: i32) {
        let Some((x, y)) = self.flag else { return };
        if self.wind.abs() > 0.2 {
            let (to, long) = (if self.wind >= 0.0 { 1 } else { -1 }, self.n(4.0));
            (1..=long).for_each(|i| dots.put(x + to * i, y, ACC));
            (1..=long - step % 2).for_each(|i| dots.put(x + to * i, y + 1, ACC));
        } else {
            (0..self.n(3.0)).for_each(|j| dots.put(x + 1, y + j, ACC));
        }
    }

    // The water holds the sky and the land, darker towards us, in ripples that run with the wind.
    fn hold_the_sky(&self, dots: &mut Dots, time: f32, step: i32) {
        let (w, shore) = (self.dots.w, self.shore);
        let long = self.n(6.0) as f32;
        for y in shore..self.base {
            let k = y - shore;
            let (deep, from) = (k as f32 / self.span, shore - 1 - k);
            let (runs, stripe) = if k & 1 == 1 { (0.4, 0.14) } else { (-0.4, -0.06) };
            let runs = if self.is_quiet { 0.0 } else { step as f32 * runs };
            for x in 0..w {
                let nth = (y * w + x) as usize;
                if !self.is_water[nth] {
                    continue;
                }
                let held = (from >= 0).then(|| (from * w + (x + self.ripples(x, y, time)).clamp(0, w - 1)) as usize);
                let (tone, is_sky) = held.map_or((S0, true), |held| (dots.tones[held], dots.sky[held]));
                // Darker in short level dashes and never in a chequer: that is what makes it water. The land and the town lie in it as a
                // dark shape with flecks of their own colours.
                let share = if is_sky { 0.12 + deep * 0.3 + stripe } else { 0.62 + deep * 0.2 };
                let is_dark = speckle(((x as f32 + runs) / long).floor() as i32, y) < share * 16.0;
                dots.tones[nth] = match is_dark {
                    true if is_sky && deep < 0.45 => WATER,
                    true => WATER2,
                    false => tone,
                };
            }
        }
    }

    fn lights_on_water(&self, dots: &mut Dots, time: f32, step: i32) {
        let (w, shore) = (self.dots.w, self.shore);
        // The sun's or the moon's runs down it, wider towards us, and glitters.
        let from = match (self.sun, self.moon) {
            _ if self.is_veiled => None,
            (Some((x, is_low)), _) => Some((x, if is_low { WARM } else { LIGHT }, 1.0)),
            (None, Some(x)) if self.is_night => Some((x, LIGHT, 0.75)),
            _ => None,
        };
        if let Some((cx, tone, much)) = from {
            let long = self.n(3.0) as f32;
            for y in shore..self.base {
                let k = y - shore;
                let half = self.n(2.0) as f32 + k as f32 / self.span * w as f32 * 0.09;
                let runs = if k & 1 == 1 { 0.7 } else { -0.7 } * step as f32;
                for x in ((cx - half).floor() as i32).max(0)..=((cx + half).ceil() as i32).min(w - 1) {
                    let nth = (y * w + x) as usize;
                    if !self.is_water[nth] {
                        continue;
                    }
                    let is = 1.0 - (x as f32 - cx).abs() / half;
                    let is_seen = is * is * 11.0 * much + if k < 2 { 3.0 } else { 0.0 };
                    let dot = speckle(((x as f32 + runs) / long).floor() as i32, y * 7 + step / 6);
                    if dot < is_seen {
                        dots.tones[nth] = if dot < is_seen * 0.4 { tone } else { GLOW };
                    }
                }
            }
        }
        // Windows and lamps lie in it as broken streaks.
        for (x, y) in &self.lights {
            self.streak(dots, *x, 2 * shore - y - 1, self.n(6.0), time);
        }
    }

    fn streak(&self, dots: &mut Dots, x: i32, from: i32, long: i32, time: f32) {
        for j in 0..long.min(self.base - from) {
            let y = from + j;
            let x = (x + self.ripples(x, y, time)).clamp(0, self.dots.w - 1);
            let is_water = self.dots.nth(x, y).is_some_and(|nth| self.is_water[nth]);
            if is_water && (bayer(x, y) as f32) < (1.0 - j as f32 / long as f32) * 13.0 {
                dots.tones[(y * self.dots.w + x) as usize] = WARM;
            }
        }
    }

    // What stands in the water is held in it, broken by the ripples, and then drawn over it.
    fn stand(&self, dots: &mut Dots, all: &[Standing], down: i32, time: f32) {
        for (x, y, tone, foot) in all {
            let y = 2 * (foot + down) - (y + down) + 1;
            if y < 0 || y >= self.base {
                continue;
            }
            let x = (x + self.ripples(*x, y, time)).clamp(0, self.dots.w - 1);
            let nth = (y * self.dots.w + x) as usize;
            if self.is_water[nth] && bayer(x, y) < 8 {
                dots.tones[nth] = *tone;
            }
        }
        all.iter().for_each(|(x, y, tone, _)| dots.put(*x, y + down, *tone));
    }

    // It turns: a flash every few seconds, and its light reaches out to both sides.
    fn lighthouse(&self, dots: &mut Dots, time: f32) {
        let Some(lamp) = &self.lamp else { return };
        dots_in(lamp.from..lamp.from + lamp.wide, lamp.y - 1..lamp.y + 1).for_each(|(x, y)| dots.put(x, y, WARM));
        let reach = self.n(16.0);
        for i in 1..reach {
            for x in [lamp.x - i - lamp.wide / 2, lamp.x + i + lamp.wide / 2] {
                if (bayer(x, lamp.y) as f32) < (1.0 - i as f32 / reach as f32) * 13.0 && self.thins(x, lamp.y, 5.0) {
                    dots.put(x, lamp.y, GLOW);
                }
            }
        }
        self.streak(dots, lamp.x, 2 * lamp.foot - lamp.y + 1, self.n(8.0), time);
    }

    // A drop lands: a fleck jumps up, and then a ring spreads flat and fades.
    fn rings(&self, dots: &mut Dots, step: i32) {
        for (x, y, phase) in &self.rings {
            let ring: &[(i32, i32, u8)] = match (step + phase) % 8 {
                0 => &[(0, -1, RAIN)],
                1 => &[(0, 0, RAIN)],
                2 => &[(-1, 0, RAIN), (1, 0, RAIN)],
                3 => &[(-2, 0, RAIN2), (2, 0, RAIN2), (-1, -1, RAIN2), (1, -1, RAIN2), (-1, 1, RAIN2), (1, 1, RAIN2)],
                4 => &[(-3, 0, RAIN2), (3, 0, RAIN2)],
                _ => &[],
            };
            ring.iter().for_each(|(i, j, tone)| dots.put(x + i, y + j, *tone));
        }
    }

    // Thickest far off and low on the water. The town shows through it as shapes, and the slope we stand on is hardly touched.
    fn fog(&self, dots: &mut Dots, time: f32) {
        let w = self.dots.w;
        let from = (self.far.iter().copied().min().unwrap_or(0) - 3).max(0);
        for y in from..self.base {
            for x in 0..w {
                let nth = (y * w + x) as usize;
                if dots.sky[nth] && y < self.shore {
                    continue;
                }
                let is_town = x >= self.town - self.n(4.0) && y >= self.hill[x as usize] - self.n(4.0);
                let thick = match () {
                    () if self.is_slope[nth] => 0.05,
                    () if self.is_water[nth] => 0.38 + 0.3 * (1.0 - (y - self.shore) as f32 / self.span),
                    () => if is_town { 0.6 } else { 0.75 },
                };
                let thick = thick + 0.1 * ((x as f32 + time * 0.3 * self.grows) / (14.0 * self.grows) + y as f32 * 0.3).sin();
                if (bayer(x, y) as f32) < thick * 16.0 {
                    dots.put(x, y, S1);
                } else if thick > 0.45 {
                    dots.put(x, y, HILL);
                }
            }
        }
    }

    // Nothing falls on the plain ground under the hours.
    fn falls(&self, dots: &mut Dots, time: f32) {
        let (w, h) = (self.dots.w, self.dots.h);
        let slant = self.wind * 0.45;
        for drop in &self.drops {
            let y = (drop.y + time * drop.falls).rem_euclid((h + drop.long + 6) as f32) - drop.long as f32;
            let x = drop.x + slant * y;
            for j in (0..drop.long).map(|j| j as f32) {
                let (x, y) = (near(x - slant * j).rem_euclid(w), near(y - j));
                if y < self.base && self.thins(x, y, 10.0) {
                    dots.put(x, y, drop.tone);
                }
            }
        }
        for flake in &self.flakes {
            let y = near((flake.y + time * flake.falls).rem_euclid((h + 2) as f32) - 1.0);
            let x = near(flake.x + (time * 0.09 + flake.phase).sin() * 1.4 * self.grows + self.wind * time * 0.1 * self.grows).rem_euclid(w);
            let many = if flake.is_big { 2 } else { 1 };
            for (x, y) in dots_in(x..x + many, y..y + many) {
                if y < self.base && self.thins(x, y, 8.0) {
                    dots.put(x, y, LIGHT);
                }
            }
        }
    }
}

fn dots_in(across: std::ops::Range<i32>, down: std::ops::Range<i32>) -> impl Iterator<Item = (i32, i32)> {
    down.flat_map(move |y| across.clone().map(move |x| (x, y)))
}
