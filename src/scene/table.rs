// Calendar, Money, Food and Notebook: one thing each, on a desk. Nothing moves, and each changes only when what it shows does.
// Paper is always the theme's lightest.

use bombers_shared::see::Sky;

use super::record::INSIDE;
use super::*;

const PAPER: u8 = OWN;
const PAPER_EDGE: u8 = OWN + 1;
const SHADE: u8 = OWN + 2;
const RULE: u8 = OWN + 3;
const RED: u8 = OWN + 4;
const METAL: u8 = OWN + 5;

#[derive(Clone, Debug, PartialEq)]
pub enum On {
    // A block to tear off, as thick as the year still is, from 0 to 1, with a mark for each event.
    Calendar { left: f32, events: Vec<Rgba> },
    // A stack of coins each: its colour, and how much of it is left, from 0 to 1.
    Coins(Vec<(Rgba, f32)>),
    // How much of the day's aim is eaten, and what that is made of.
    Plate { share: f32, parts: Vec<(Rgba, f32)> },
    // A card with a page's words, and its pin.
    Card(Rgba),
}

pub struct Words {
    pub desk: Inks,
    // On the calendar's red band, and on paper.
    pub band: Inks,
    pub paper: Inks,
}

pub fn look(hues: Hues) -> (Look, Words) {
    let mix = blend;
    let mut look = Look::new(hues, 12.0, INSIDE, Sky::Clear);
    let Hues { pale, dark, .. } = hues;
    for own in [pale, mix(pale, dark, 0.16), dark, mix(pale, hues.blue, 0.3), hues.red, mix(pale, dark, 0.42)] {
        look.add(own);
    }
    let desk = look.words_on(WALL);
    look[SHADE] = mix(look[WALL], dark, 0.38);
    let band = look.words_on(RED);
    let paper = look.words_on(PAPER);
    look.settle_sky();
    (look, Words { desk, band, paper })
}

// Where the thing lies, in dots, so that its words can be put on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lies {
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
}

pub const BAND: i32 = 13;
// The line under a card's title, how far its lines are apart, and where the words begin.
pub const HEAD: i32 = 14;
pub const STEP: i32 = 10;
pub const MARGIN: i32 = 10;
pub const COINS_FROM: i32 = 44;

pub fn block(grid: Grid) -> Lies {
    let Grid { w, h, .. } = grid;
    Lies { x0: 4, x1: if grid.is_wide() { near(w as f32 * 0.37) } else { w - 7 }, y0: 7, y1: if grid.is_big() { near(h as f32 * 0.45) } else { h - 7 } }
}

pub fn card(grid: Grid) -> Lies {
    Lies { x0: 4, x1: grid.w - 6, y0: 6, y1: grid.h - 5 }
}

// Its middle, and how far it reaches.
pub fn plate(grid: Grid) -> (i32, i32, i32) {
    let Grid { w, h, .. } = grid;
    if grid.is_wide() {
        let r = near(h as f32 * 0.375);
        return (near(w as f32 * 0.42), h / 2 + 1, r);
    }
    let r = near(h as f32 * 0.27);
    (w - r - 5, h - r - 4, r)
}

pub fn thickness(left: f32) -> i32 {
    1 + near(left.clamp(0.0, 1.0) * 3.0)
}

pub fn scene(on: &On, hues: Hues, grid: Grid, rests: &[Calm]) -> Scene {
    let (mut look, _) = look(hues);
    let mut dots = Dots::new(grid, rests);
    dots.rect(0, 0, grid.w, grid.h, WALL);
    match on {
        On::Calendar { left, events } => calendar(&mut dots, &mut look, grid, thickness(*left), events),
        On::Coins(all) => coins(&mut dots, &mut look, grid, all),
        On::Plate { share, parts } => food(&mut dots, &mut look, grid, *share, parts),
        On::Card(pin) => note(&mut dots, &mut look, grid, *pin),
    }
    let draw = move |_: f32| Frame { dots: dots.clone(), is_flash: false };
    Scene { look, lit: None, moves: false, draw: Box::new(draw) }
}

fn calendar(dots: &mut Dots, look: &mut Look, grid: Grid, thick: i32, events: &[Rgba]) {
    let Lies { x0, x1, y0, y1 } = block(grid);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    for sheet in (1..=thick).rev() {
        let tone = if sheet % 2 != 0 { PAPER_EDGE } else { SHADE };
        dots.rect(x0 + sheet, y1 + sheet, w, 1, tone);
        dots.rect(x1 + sheet, y0 + sheet, 1, h, tone);
    }
    dots.rect(x0 + thick + 1, y1 + thick + 1, w, 1, SHADE);
    dots.rect(x1 + thick + 1, y0 + thick + 1, 1, h, SHADE);
    dots.rect(x0, y0, w, h, PAPER);
    dots.rect(x0, y0, w, BAND, RED);
    // The rings stand over the band and only dip into it, clear of the month's name.
    for x in (x0 + 5..=x1 - 4).step_by(9) {
        dots.rect(x, y0 - 4, 1, 5, METAL);
        dots.rect(x + 3, y0 - 4, 1, 5, METAL);
        dots.rect(x + 1, y0 - 5, 2, 1, METAL);
        dots.rect(x + 1, y0, 2, 1, SHADE);
    }
    if grid.is_wide() || grid.is_big() {
        for (nth, colour) in events.iter().rev().enumerate() {
            let tone = look.add(*colour);
            dots.rect(x1 - 6 - nth as i32 * 5, y1 - 5, 3, 3, tone);
        }
    }
}

fn coins(dots: &mut Dots, look: &mut Look, grid: Grid, all: &[(Rgba, f32)]) {
    let is_wide = grid.is_wide();
    let from = if is_wide { COINS_FROM } else { 6 };
    let base = grid.h - if is_wide { 21 } else { 6 };
    let most = if is_wide { 10.0 } else { 7.0 };
    let step = (grid.w - 4 - from) as f32 / all.len().max(1) as f32;
    let Hues { pale, dark, .. } = look.hues;
    for (nth, (colour, share)) in all.iter().enumerate() {
        let x = near(from as f32 + step * (nth as f32 + 0.5)) - 4;
        let [top, side, foot] = [blend(*colour, pale, 0.35), *colour, blend(*colour, dark, 0.4)].map(|tone| look.add(tone));
        dots.rect(x + 1, base + 1, 8, 1, SHADE);
        // Nothing is left of it: the ring where the coins were.
        if *share <= 0.0 {
            dots.rect(x + 1, base - 2, 7, 1, SHADE);
            dots.rect(x, base - 1, 1, 2, SHADE);
            dots.rect(x + 8, base - 1, 1, 2, SHADE);
            dots.rect(x + 1, base + 1, 7, 1, SHADE);
            continue;
        }
        for coin in 0..near(share.min(1.0) * most).max(1) {
            let y = base - coin * 3;
            dots.rect(x + 1, y - 3, 7, 1, top);
            dots.rect(x, y - 2, 9, 2, side);
            dots.rect(x + 1, y, 7, 1, foot);
        }
    }
}

fn food(dots: &mut Dots, look: &mut Look, grid: Grid, share: f32, parts: &[(Rgba, f32)]) {
    let (cx, cy, r) = plate(grid);
    for (at, r, tone) in [(1, r, SHADE), (0, r, PAPER_EDGE), (0, r - 1, PAPER), (0, r - 5, PAPER_EDGE), (0, r - 6, PAPER)] {
        dots.disc(cx + at, cy + at, r as f32, tone);
    }
    let dark = look.hues.dark;
    let tones: Vec<_> = parts.iter().map(|(colour, _)| (look.add(*colour), look.add(blend(*colour, dark, 0.25)))).collect();
    let share = share.clamp(0.0, 1.0);
    let r = r - 7;
    for y in -r..=r {
        for x in -r..=r {
            let far = ((x * x + y * y) as f32).sqrt();
            // From the top, the way a clock goes.
            let at = ((x as f32).atan2(-y as f32) / std::f32::consts::TAU).rem_euclid(1.0);
            if far > r as f32 + 0.3 || at >= share || parts.is_empty() {
                continue;
            }
            let (mut nth, mut to) = (0, 0.0);
            for (which, (_, of)) in parts.iter().enumerate() {
                nth = which;
                to += of * share;
                if at < to {
                    break;
                }
            }
            let from = to - parts[nth].1 * share;
            let is_rim = far > r as f32 - 1.2 || (at - from).abs() < 0.012 || (at - to).abs() < 0.012;
            let (is, rim) = tones[nth];
            dots.set(cx + x, cy + y, if is_rim || bayer(cx + x, cy + y) == 0 { rim } else { is });
        }
    }
    if grid.is_wide() {
        let r = r + 7;
        let (fork, knife) = (cx - r - 6, cx + r + 6);
        dots.rect(fork, cy - 4, 1, 18, METAL);
        dots.rect(fork - 2, cy - 5, 5, 1, METAL);
        for x in [-2, 0, 2] {
            dots.rect(fork + x, cy - 12, 1, 7, METAL);
        }
        dots.rect(knife, cy - 12, 3, 12, METAL);
        dots.set(knife + 2, cy - 12, WALL);
        dots.rect(knife + 2, cy - 11, 1, 11, PAPER_EDGE);
        dots.rect(knife, cy, 3, 14, SHADE);
    }
}

fn note(dots: &mut Dots, look: &mut Look, grid: Grid, pin: Rgba) {
    let Lies { x0, x1, y0, y1 } = card(grid);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let head = y0 + HEAD;
    dots.rect(x0 + 1, y0 + 1, w, h, SHADE);
    dots.rect(x0, y0, w, h, PAPER);
    dots.rect(x0, head, w, 1, RED);
    for y in (head + STEP..y1 - 1).step_by(STEP as usize) {
        dots.rect(x0, y, w, 1, RULE);
    }
    dots.rect(x0 + MARGIN, head + 1, 1, y1 - head - 1, RED);
    // The pin is in the corner, left of where words go.
    let x = x0 + 5;
    let (is, foot) = (look.add(pin), look.add(blend(pin, look.hues.dark, 0.35)));
    dots.set(x + 3, y0 + 2, SHADE);
    dots.set(x + 4, y0 + 3, SHADE);
    dots.disc(x, y0 - 1, 3.0, is);
    for (i, j) in [(1, 1), (2, 0), (0, 2)] {
        dots.set(x + i, y0 + j, foot);
    }
    dots.set(x - 1, y0 - 2, PAPER);
}
