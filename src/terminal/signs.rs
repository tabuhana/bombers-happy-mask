// The signs that have to meet what is in the next cell: lines, blocks, and the arrows prompts are made of. No font has them the
// size of our cells, so they are drawn. All of it is counted in the screen's own dots, from the cell's corner.

use std::f32::consts::FRAC_PI_2;

pub enum Shape {
    // Left, top, right, bottom.
    Part([i32; 4]),
    // The whole cell, and how much of the colour is there.
    Shade(f32),
    Filled(Vec<(f32, f32)>),
    Line(Vec<(f32, f32)>),
}

// How each line leaves the middle: to the left, up, to the right and down. 1 is thin, 2 is thick and 3 is two lines. The ones
// that are something else are dots.
const ARMS: &str = "\
    1010 2020 0101 0202 .... .... .... .... .... .... .... .... 0011 0021 0012 0022 \
    1001 2001 1002 2002 0110 0120 0210 0220 1100 2100 1200 2200 0111 0121 0211 0112 \
    0212 0221 0122 0222 1101 2101 1201 1102 1202 2201 2102 2202 1011 2011 1021 2021 \
    1012 2012 1022 2022 1110 2110 1120 2120 1210 2210 1220 2220 1111 2111 1121 2121 \
    1211 1112 1212 2211 1221 2112 1122 2221 2122 2212 1222 2222 .... .... .... .... \
    3030 0303 0031 0013 0033 3001 1003 3003 0130 0310 0330 3100 1300 3300 0131 0313 \
    0333 3101 1303 3303 3031 1013 3033 3130 1310 3330 3131 1313 3333 .... .... .... \
    .... .... .... .... 1000 0100 0010 0001 2000 0200 0020 0002 1020 0102 2010 0201";

// Which quarters are there, from U+2596 on: 1 is the upper left, 2 the upper right, 4 the lower left and 8 the lower right.
const QUARTERS: [u8; 10] = [4, 8, 1, 13, 9, 7, 11, 2, 6, 14];

pub fn is_one(letter: char) -> bool {
    matches!(letter, '\u{2500}'..='\u{259F}' | '\u{E0B0}'..='\u{E0BF}')
}

// What it is made of, in a cell that wide and high, with lines that thin.
pub fn made_of(letter: char, (w, h): (i32, i32), thin: i32) -> Vec<Shape> {
    match letter {
        '\u{2500}'..='\u{257F}' => {
            let nth = (letter as u32 - 0x2500) as usize;
            match ARMS.as_bytes()[nth * 5..nth * 5 + 4] {
                [b'.', ..] => other_line(letter, (w, h), thin),
                [left, up, right, down] => arms([left, up, right, down].map(|arm| arm - b'0'), (w, h), thin),
                _ => unreachable!("four were taken"),
            }
        }
        '\u{E0B0}'..='\u{E0BF}' => prompt(letter, (w as f32, h as f32)),
        _ => block(letter, (w, h)),
    }
}

fn arms(arms: [u8; 4], size: (i32, i32), thin: i32) -> Vec<Shape> {
    let mut parts = Vec::new();
    for (side, weight) in arms.into_iter().enumerate().filter(|(_, weight)| *weight > 0) {
        let is_flat = side % 2 == 0;
        // It starts at the near edge, or else at the far one.
        let is_first = side < 2;
        let (long, thick) = if is_flat { size } else { (size.1, size.0) };
        let across = if is_flat { [arms[1], arms[3]] } else { [arms[0], arms[2]] };
        let band = |of: i32, wide: i32| ((of - wide) / 2, (of - wide) / 2 + wide);
        let (light, heavy) = (band(long, thin), band(long, thin * 2));
        let past = |(low, high)| if is_first { high } else { low };
        let before = if is_first { light.0 } else { light.1 };
        // How far it goes, for the corner to be whole and the inside of a double line to stay empty.
        let end = if across.contains(&2) {
            past(heavy)
        } else if across == [0, 0] || across[0] != across[1] || weight == arms[side ^ 2] {
            match across.contains(&3) {
                true => past((light.0 - thin, light.1 + thin)),
                false => past(light),
            }
        } else {
            before
        };
        let mut put = |end: i32, (low, high): (i32, i32)| {
            let (from, to) = if is_first { (0, end) } else { (end, long) };
            parts.push(Shape::Part(if is_flat { [from, low, to, high] } else { [low, from, high, to] }));
        };
        let own = band(thick, thin);
        match weight {
            1 => put(end, own),
            2 => put(end, band(thick, thin * 2)),
            _ => {
                put(if across[0] == 3 { before } else { end }, (own.0 - thin, own.0));
                put(if across[1] == 3 { before } else { end }, (own.1, own.1 + thin));
            }
        }
    }
    parts
}

fn arc((x, y): (f32, f32), (across, up): (f32, f32), from: f32) -> Vec<(f32, f32)> {
    let steps = 12;
    let at = |step: i32| (from + FRAC_PI_2 * step as f32 / steps as f32).sin_cos();
    (0..=steps).map(at).map(|(sin, cos)| (x + across * cos, y + up * sin)).collect()
}

// Broken, rounded and slanted ones.
fn other_line(letter: char, (w, h): (i32, i32), thin: i32) -> Vec<Shape> {
    let nth = letter as i32 - 0x2500;
    let (wide, high) = (w as f32, h as f32);
    let rising = || Shape::Line(vec![(0.0, high), (wide, 0.0)]);
    let falling = || Shape::Line(vec![(0.0, 0.0), (wide, high)]);
    let pieces = match nth {
        0x04..=0x07 => 3,
        0x08..=0x0B => 4,
        0x4C..=0x4F => 2,
        0x71 => return vec![rising()],
        0x72 => return vec![falling()],
        0x73 => return vec![rising(), falling()],
        _ => {
            // From the middle of one side round to the middle of another, straight as far as it can be.
            let (left, top) = ((w - thin) / 2, (h - thin) / 2);
            let (x, y) = (left as f32 + thin as f32 / 2.0, top as f32 + thin as f32 / 2.0);
            let round = x.min(wide - x);
            let (is_right, is_down) = (matches!(nth, 0x6D | 0x70), matches!(nth, 0x6D | 0x6E));
            let (across, down) = (if is_right { round } else { -round }, if is_down { round } else { -round });
            let bend = arc((x + across, y + down), (-across, -down), 0.0);
            let far = (y + down).round() as i32;
            let mut shapes = vec![Shape::Line(bend)];
            shapes.push(Shape::Part(if is_down { [left, far, left + thin, h] } else { [left, 0, left + thin, far] }));
            let far = (x + across).round() as i32;
            if is_right && far < w {
                shapes.push(Shape::Part([far, top, w, top + thin]));
            } else if !is_right && far > 0 {
                shapes.push(Shape::Part([0, top, far, top + thin]));
            }
            return shapes;
        }
    };
    let is_flat = nth % 4 < 2;
    let thick = thin * (1 + nth % 2);
    let (long, wide) = if is_flat { (w, h) } else { (h, w) };
    let gap = (long / (pieces * 3)).max(1);
    let low = (wide - thick) / 2;
    let piece = |nth: i32| {
        let (from, to) = (nth * long / pieces + gap / 2, (nth + 1) * long / pieces - (gap - gap / 2));
        Shape::Part(if is_flat { [from, low, to, low + thick] } else { [low, from, low + thick, to] })
    };
    (0..pieces).map(piece).collect()
}

fn block(letter: char, (w, h): (i32, i32)) -> Vec<Shape> {
    let nth = letter as i32 - 0x2580;
    let eighths = |of: i32, many: i32| (of * many + 4) / 8;
    let part = match nth {
        0x00 => [0, 0, w, h - eighths(h, 4)],
        0x01..=0x08 => [0, h - eighths(h, nth), w, h],
        0x09..=0x0F => [0, 0, eighths(w, 16 - nth), h],
        0x10 => [eighths(w, 4), 0, w, h],
        0x11..=0x13 => return vec![Shape::Shade((nth - 0x10) as f32 / 4.0)],
        0x14 => [0, 0, w, eighths(h, 1)],
        0x15 => [w - eighths(w, 1), 0, w, h],
        _ => {
            let (x, y) = (eighths(w, 4), h - eighths(h, 4));
            let quarters = [[0, 0, x, y], [x, 0, w, y], [0, y, x, h], [x, y, w, h]];
            let there = QUARTERS[nth as usize - 0x16];
            return quarters.into_iter().enumerate().filter(|(nth, _)| there >> nth & 1 == 1).map(|(_, part)| Shape::Part(part)).collect();
        }
    };
    vec![Shape::Part(part)]
}

// Arrows, half rounds and slants, each filled or as a line.
fn prompt(letter: char, (w, h): (f32, f32)) -> Vec<Shape> {
    let nth = letter as u32 - 0xE0B0;
    let half_round = |x: f32, across: f32| {
        let (mut round, down) = (arc((x, h / 2.0), (across, -h / 2.0), 0.0), arc((x, h / 2.0), (across, h / 2.0), 0.0));
        round.reverse();
        round.extend(down);
        round
    };
    let points = match nth {
        0 | 1 => vec![(0.0, 0.0), (w, h / 2.0), (0.0, h)],
        2 | 3 => vec![(w, 0.0), (0.0, h / 2.0), (w, h)],
        4 | 5 => half_round(0.0, w),
        6 | 7 => half_round(w, -w),
        8 => vec![(0.0, 0.0), (w, h), (0.0, h)],
        10 => vec![(w, 0.0), (w, h), (0.0, h)],
        12 => vec![(0.0, 0.0), (w, 0.0), (0.0, h)],
        14 => vec![(0.0, 0.0), (w, 0.0), (w, h)],
        9 | 15 => vec![(0.0, 0.0), (w, h)],
        _ => vec![(w, 0.0), (0.0, h)],
    };
    vec![if nth % 2 == 0 { Shape::Filled(points) } else { Shape::Line(points) }]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (8, 17);

    fn touches(letter: char) -> [bool; 4] {
        let mut sides = [false; 4];
        for shape in made_of(letter, SIZE, 1) {
            let mut at = |x: f32, y: f32| {
                let there = [x <= 0.0, y <= 0.0, x >= SIZE.0 as f32, y >= SIZE.1 as f32];
                sides.iter_mut().zip(there).for_each(|(side, there)| *side |= there);
            };
            match shape {
                Shape::Part([left, top, right, bottom]) => {
                    assert!(left < right && top < bottom, "{letter} has a part with nothing in it");
                    at(left as f32, top as f32);
                    at(right as f32, bottom as f32);
                }
                Shape::Filled(points) | Shape::Line(points) => points.into_iter().for_each(|(x, y)| at(x, y)),
                Shape::Shade(_) => sides = [true; 4],
            }
        }
        sides
    }

    #[test]
    fn lines_reach_the_sides_they_should() {
        for (letter, sides) in [
            ('─', [true, false, true, false]),
            ('┌', [false, false, true, true]),
            ('╝', [true, true, false, false]),
            ('┼', [true; 4]),
            ('╠', [false, true, true, true]),
            ('╭', [false, false, true, true]),
            ('╯', [true, true, false, false]),
            ('╿', [false, true, false, true]),
            ('█', [true; 4]),
            ('\u{E0B0}', [true, true, true, true]),
        ] {
            assert_eq!(touches(letter), sides, "{letter}");
        }
    }

    #[test]
    fn every_sign_is_something() {
        for letter in ('\u{2500}'..='\u{259F}').chain('\u{E0B0}'..='\u{E0BF}') {
            assert!(is_one(letter) && touches(letter).len() == 4 && !made_of(letter, SIZE, 1).is_empty(), "{letter}");
        }
    }

    #[test]
    fn a_double_corner_is_open_inside() {
        // Two lines each way, and none of them over the gap between.
        let gap = |x: i32, y: i32| {
            made_of('╔', SIZE, 1).iter().any(|shape| matches!(shape, Shape::Part([l, t, r, b]) if (*l..*r).contains(&x) && (*t..*b).contains(&y)))
        };
        let (x, y) = ((SIZE.0 - 1) / 2, (SIZE.1 - 1) / 2);
        assert!(!gap(x, y) && gap(x - 1, y) && gap(x, y - 1));
        assert!(!gap(x + 3, y) && gap(x + 3, y - 1) && gap(x + 3, y + 1));
    }
}
