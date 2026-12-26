// Music: the record that is playing, from above. It turns while it plays, and the arm goes from its rim towards the label as the song
// goes on: where the arm is, is how far the song has got. Paused, it stands still with the arm off it. A station has no end, so there
// the arm stays in one place. With nothing to play the arm is on its rest.

use bombers_shared::see::Sky;

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Song {
    // From 0 to 1. A station has none.
    pub gone: Option<f32>,
    pub plays: bool,
}

// The song's own picture on the label: this many dots across, in the colours it has.
pub type Label = std::sync::Arc<image::RgbaImage>;

#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub song: Option<Song>,
}

// It stands in a room, and there it is always light.
const NOON: f32 = 12.0;
pub const INSIDE: Sun = Sun { both: None, is_up: true };

pub fn look(hues: Hues) -> (Look, Inks) {
    let mut look = Look::new(hues, NOON, INSIDE, Sky::Clear);
    let words = look.words_on(WALL);
    look.settle_sky();
    (look, words)
}

// The player's own half: on the right, or across the top of the big one.
pub fn player(grid: Grid) -> (i32, i32, i32, i32) {
    let Grid { w, h, .. } = grid;
    if grid.is_big() {
        return (3, w - 4, 3, near(h as f32 * 0.6));
    }
    (near(w as f32 * if grid.is_wide() { 0.58 } else { 0.53 }), w - 3, 3, h - 4)
}

// How many dots across the label is, for the picture on it.
pub fn label_of(grid: Grid) -> u32 {
    let (x0, x1, y0, y1) = player(grid);
    (label(radius(x0, x1, y0, y1)) * 2 + 1) as u32
}

fn radius(x0: i32, x1: i32, y0: i32, y1: i32) -> i32 {
    ((x1 - x0 - 13) / 2).min((y1 - y0 - 6) / 2)
}

fn label(r: i32) -> i32 {
    near(r as f32 * 0.36)
}

pub fn scene(spec: &Spec, hues: Hues, grid: Grid, rests: &[Calm], cover: Option<Label>) -> Scene {
    let (mut look, _) = look(hues);
    let mut dots = Dots::new(grid, rests);
    dots.rect(0, 0, grid.w, grid.h, WALL);
    let (x0, x1, y0, y1) = player(grid);
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    dots.rect(x0 + 1, y0 + 1, w, h, FRAME);
    dots.rect(x0, y0, w, h, MID);
    dots.rect(x0, y0, w, 1, EDGE);
    dots.rect(x0, y0, 1, h, EDGE);
    let r = radius(x0, x1, y0, y1);
    let (cx, cy) = (x0 + 4 + r, near((y0 + y1) as f32 / 2.0));
    dots.disc(cx, cy, r as f32 + 1.2, FRAME);
    let label = label(r);
    // As few colours as a label that small can show, and the rest of the tones stay free.
    let pressed = cover.filter(|_| spec.song.is_some()).map(|cover| pressed(&cover, &mut look));
    for y in -r..=r {
        for x in -r..=r {
            let far = ((x * x + y * y) as f32).sqrt();
            if far > r as f32 + 0.3 {
                continue;
            }
            let tone = match () {
                () if spec.song.is_none() => if far > r as f32 - 1.5 { NEAR } else { DEEP },
                () if far < label as f32 => match &pressed {
                    Some(on) => on(x, y),
                    None if x < 0 => ACC,
                    None => LIGHT,
                },
                () if far < label as f32 + 1.2 => DEEP,
                () if near(far) % 3 == 0 && bayer(cx + x, cy + y) < 7 => NEAR,
                () => DEEP,
            };
            dots.set(cx + x, cy + y, tone);
        }
    }
    // The light catches a few grooves, longest in the middle of the shine.
    if spec.song.is_some() {
        for q in (label + 3..r - 1).step_by(2) {
            let long = 0.5 * (std::f32::consts::PI * (q - label - 3) as f32 / (r - label - 4).max(1) as f32).sin();
            let mut at = -long;
            while at <= long {
                let (sin, cos) = (at - 2.3).sin_cos();
                dots.set(near(cx as f32 + cos * q as f32), near(cy as f32 + sin * q as f32), FAR);
                at += 0.6 / q as f32;
            }
        }
    }
    dots.set(cx, cy, LIGHT);
    let hangs = (x1 - 6, y0 + 6);
    dots.disc(hangs.0, hangs.1, 3.0, FRAME);
    dots.disc(hangs.0, hangs.1, 1.2, LIGHT);
    let rest = (x1 - 5, cy + near(r as f32 * 0.55));
    dots.rect(rest.0 - 1, rest.1, 3, 2, FRAME);
    dots.disc(x1 - 6, y1 - 5, 2.0, FRAME);
    dots.set(x1 - 6, y1 - 6, LIGHT);
    let song = spec.song;
    let tip = match song {
        None => (rest.0 as f32, rest.1 as f32),
        Some(song) => {
            let gone = song.gone.map_or(0.45, |gone| gone.clamp(0.0, 1.0));
            tip((cx as f32, cy as f32), (hangs.0 as f32, hangs.1 as f32), (r - 2) as f32 - gone * (r - label - 5) as f32)
        }
    };
    let has_cover = pressed.is_some();
    let draw = move |time: f32| {
        let mut dots = dots.clone();
        if let Some(song) = song {
            // Its mark goes round. On a cover it's on the rim of the label, where it can be seen.
            let turned = if song.plays { time * 0.43 } else { 0.6 };
            let (sin, cos) = turned.sin_cos();
            for far in if has_cover { [label, label + 1] } else { [label - 2, label - 3] } {
                dots.set(near(cx as f32 + cos * far as f32), near(cy as f32 + sin * far as f32), if has_cover { LIGHT } else { DEEP });
            }
        }
        let is_up = song.is_some_and(|song| !song.plays);
        let (hx, hy) = (hangs.0 as f32, hangs.1 as f32);
        if is_up {
            dots.line((hx + 1.0, hy + 2.0), (tip.0 + 2.0, tip.1 + 1.0), FRAME, false);
        }
        let lift = if is_up { -2.0 } else { 0.0 };
        dots.line((hx, hy + lift), (tip.0, tip.1 + lift), LIGHT, false);
        dots.line((hx + 1.0, hy + 1.0 + lift), (tip.0 + 1.0, tip.1 + 1.0 + lift), FRAME, false);
        let (x, y) = (near(tip.0), near(tip.1) + lift as i32);
        dots.rect(x - 1, y - 1, 3, 3, LIGHT);
        dots.set(x + 1, y + 1, FRAME);
        Frame { dots, is_flash: false }
    };
    Scene { look, lit: None, moves: song.is_some_and(|song| song.plays), draw: Box::new(draw) }
}

// The label in at most 48 colours, as tones of its own.
fn pressed(cover: &image::RgbaImage, look: &mut Look) -> Box<dyn Fn(i32, i32) -> u8> {
    let mut known: Vec<([u8; 3], u8)> = Vec::new();
    let (w, h) = (cover.width() as i32, cover.height() as i32);
    let all: Vec<u8> = cover
        .pixels()
        .map(|dot| {
            let is = [0, 1, 2].map(|part| dot[part] & 0xE0 | 0x10);
            let apart = |of: &[u8; 3]| of.iter().zip(is).map(|(a, b)| a.abs_diff(b) as u32).sum::<u32>();
            if let Some((_, tone)) = known.iter().find(|(of, _)| *of == is) {
                return *tone;
            }
            if known.len() == 48 {
                return known.iter().min_by_key(|(of, _)| apart(of)).expect("there are 48").1;
            }
            let part = |part: u8| f32::from(part) / 255.0;
            let tone = look.add(Rgba { r: part(dot[0]), g: part(dot[1]), b: part(dot[2]), a: 1.0 });
            known.push((is, tone));
            tone
        })
        .collect();
    Box::new(move |x, y| all[((y + h / 2).clamp(0, h - 1) * w + (x + w / 2).clamp(0, w - 1)) as usize])
}

// Where the needle is, when it is that far from the middle of the record: as far from where the arm hangs as the arm is long.
fn tip(middle: (f32, f32), hangs: (f32, f32), far: f32) -> (f32, f32) {
    let (dx, dy) = (hangs.0 - middle.0, hangs.1 - middle.1);
    let apart = dx.hypot(dy);
    let arm = apart * 0.93;
    let along = (apart * apart + far * far - arm * arm) / (2.0 * apart);
    let off = (far * far - along * along).max(0.0).sqrt();
    let (ux, uy) = (dx / apart, dy / apart);
    let (x, y) = (middle.0 + ux * along, middle.1 + uy * along);
    let both = [(x - uy * off, y + ux * off), (x + uy * off, y - ux * off)];
    if both[0].1 > both[1].1 { both[0] } else { both[1] }
}
