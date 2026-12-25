// Big dots, for what looks like a game of the nineties: letters, a walking bomb, and pictures made of few of them.

use gpui::Rgba;

use crate::theme::blend;

// Ten dots high would be a line of text; these are seven, and five wide.
pub const HIGH: usize = 7;

#[rustfmt::skip]
const LETTERS: [(char, [&str; HIGH]); 42] = [
    ('A', [".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('B', ["####.", "#...#", "#...#", "####.", "#...#", "#...#", "####."]),
    ('C', [".####", "#....", "#....", "#....", "#....", "#....", ".####"]),
    ('D', ["####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####."]),
    ('E', ["#####", "#....", "#....", "####.", "#....", "#....", "#####"]),
    ('F', ["#####", "#....", "#....", "####.", "#....", "#....", "#...."]),
    ('G', [".####", "#....", "#....", "#..##", "#...#", "#...#", ".####"]),
    ('H', ["#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#"]),
    ('I', ["###", ".#.", ".#.", ".#.", ".#.", ".#.", "###"]),
    ('J', ["....#", "....#", "....#", "....#", "#...#", "#...#", ".###."]),
    ('K', ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"]),
    ('L', ["#....", "#....", "#....", "#....", "#....", "#....", "#####"]),
    ('M', ["#...#", "##.##", "#.#.#", "#.#.#", "#...#", "#...#", "#...#"]),
    ('N', ["#...#", "##..#", "##..#", "#.#.#", "#..##", "#..##", "#...#"]),
    ('O', [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
    ('P', ["####.", "#...#", "#...#", "####.", "#....", "#....", "#...."]),
    ('Q', [".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#"]),
    ('R', ["####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#"]),
    ('S', [".####", "#....", "#....", ".###.", "....#", "....#", "####."]),
    ('T', ["#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."]),
    ('U', ["#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."]),
    ('V', ["#...#", "#...#", "#...#", "#...#", "#...#", ".#.#.", "..#.."]),
    ('W', ["#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#"]),
    ('X', ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"]),
    ('Y', ["#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#.."]),
    ('Z', ["#####", "....#", "...#.", "..#..", ".#...", "#....", "#####"]),
    ('0', [".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###."]),
    ('1', [".#.", "##.", ".#.", ".#.", ".#.", ".#.", "###"]),
    ('2', [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"]),
    ('3', ["####.", "....#", "....#", ".###.", "....#", "....#", "####."]),
    ('4', ["...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#."]),
    ('5', ["#####", "#....", "####.", "....#", "....#", "#...#", ".###."]),
    ('6', [".###.", "#....", "#....", "####.", "#...#", "#...#", ".###."]),
    ('7', ["#####", "....#", "...#.", "..#..", "..#..", "..#..", "..#.."]),
    ('8', [".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###."]),
    ('9', [".###.", "#...#", "#...#", ".####", "....#", "....#", ".###."]),
    ('&', [".##..", "#..#.", "#..#.", ".##..", "#.#.#", "#..#.", ".##.#"]),
    ('\'', ["#", "#", ".", ".", ".", ".", "."]),
    ('-', ["....", "....", "....", "####", "....", "....", "...."]),
    ('.', [".", ".", ".", ".", ".", ".", "#"]),
    ('!', ["#", "#", "#", "#", "#", ".", "#"]),
    (' ', ["...", "...", "...", "...", "...", "...", "..."]),
];

// A run of dots beside each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    pub x: usize,
    pub y: usize,
    pub long: usize,
}

fn runs(rows: &[&str], sign: char) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, _) in row.chars().enumerate().filter(|(_, is)| *is == sign) {
            match runs.last_mut() {
                Some(run) if run.y == y && run.x + run.long == x => run.long += 1,
                _ => runs.push(Run { x, y, long: 1 }),
            }
        }
    }
    runs
}

// Those words, and how many dots wide they are. None when there is a letter in it that isn't drawn here.
pub fn write(words: &str) -> Option<(Vec<Run>, usize)> {
    let mut all = Vec::new();
    let mut at = 0;
    for letter in words.chars().map(|letter| if letter == '’' { '\'' } else { letter }) {
        let (_, rows) = LETTERS.iter().find(|(known, _)| *known == letter.to_ascii_uppercase())?;
        all.extend(runs(rows, '#').into_iter().map(|run| Run { x: run.x + at, ..run }));
        at += rows[0].len() + 1;
    }
    Some((all, at.saturating_sub(1)))
}

// Bombers' bomb, out for a walk. `o` is its body, `+` where the light falls on it, `f` the fuse, `*` the spark, `e` its eyes and
// `l` its feet.
pub const BOMB_WIDE: usize = 14;
pub const BOMB_HIGH: usize = 16;
#[rustfmt::skip]
const BOMB: [[&str; BOMB_HIGH]; 2] = [
    [
        "..........*.*.",
        "...........*..",
        ".........ff.*.",
        "........f.....",
        ".......oo.....",
        "....oooooo....",
        "...oooooooo...",
        "..o++ooooooo..",
        "..o+ooooeooe..",
        "..oooooeooe...",
        "..oooooooooo..",
        "..oooooooooo..",
        "...oooooooo...",
        "....oooooo....",
        "....l....l....",
        "...ll...ll....",
    ],
    [
        "...........*..",
        "..........*.*.",
        ".........ff*..",
        "........f.....",
        ".......oo.....",
        "....oooooo....",
        "...oooooooo...",
        "..o++ooooooo..",
        "..o+ooooeooe..",
        "..oooooeooe...",
        "..oooooooooo..",
        "..oooooooooo..",
        "...oooooooo...",
        "....oooooo....",
        ".....l..l.....",
        ".....ll.ll....",
    ],
];

pub fn bomb(step: usize) -> impl Iterator<Item = (char, Run)> {
    ['o', '+', 'f', '*', 'e', 'l'].into_iter().flat_map(move |sign| runs(&BOMB[step % 2], sign).into_iter().map(move |run| (sign, run)))
}

// ---- pictures ----

// So many dots each way, each the nearest of the colours there are. What isn't there is None.
#[derive(Clone, Debug, PartialEq)]
pub struct Small {
    pub many: usize,
    pub dots: Vec<Option<Rgba>>,
}

fn far(a: Rgba, b: Rgba) -> f32 {
    // Eyes are keener on green and duller on blue.
    let (r, g, b) = (a.r - b.r, a.g - b.g, a.b - b.b);
    2.0 * r * r + 4.0 * g * g + 1.5 * b * b
}

// The colours a picture may have: these, darker and lighter.
pub fn shades(of: &[Rgba], dark: Rgba, light: Rgba) -> Vec<Rgba> {
    let mut shades = vec![dark, light, blend(dark, light, 0.25), blend(dark, light, 0.5), blend(dark, light, 0.75)];
    for colour in of {
        shades.extend([*colour, blend(*colour, dark, 0.35), blend(*colour, dark, 0.65), blend(*colour, light, 0.45)]);
    }
    shades
}

// `dot` is a square picture `wide` dots wide, its colours not multiplied with how much there is of them.
pub fn small(wide: u32, dot: impl Fn(u32, u32) -> [u8; 4], many: usize, shades: &[Rgba]) -> Small {
    let part = wide as f32 / many as f32;
    let span = |at: usize| ((at as f32 * part) as u32, (((at + 1) as f32 * part).ceil() as u32).min(wide));
    let one = |x: usize, y: usize| {
        let ((left, right), (top, bottom)) = (span(x), span(y));
        let (mut sum, mut there, mut all) = ([0.0f32; 3], 0.0f32, 0.0f32);
        for (x, y) in (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))) {
            let is = dot(x, y);
            let shows = f32::from(is[3]) / 255.0;
            (0..3).for_each(|part| sum[part] += f32::from(is[part]) / 255.0 * shows);
            there += shows;
            all += 1.0;
        }
        if there < all * 0.5 {
            return None;
        }
        let is = Rgba { r: sum[0] / there, g: sum[1] / there, b: sum[2] / there, a: 1.0 };
        shades.iter().copied().min_by(|a, b| far(*a, is).total_cmp(&far(*b, is)))
    };
    Small { many, dots: (0..many * many).map(|nth| one(nth % many, nth / many)).collect() }
}

impl Small {
    // Dots of one colour beside each other, as one.
    pub fn runs(&self) -> Vec<(Run, Rgba)> {
        let mut runs: Vec<(Run, Rgba)> = Vec::new();
        for (nth, dot) in self.dots.iter().enumerate() {
            let (x, y) = (nth % self.many, nth / self.many);
            let Some(colour) = *dot else { continue };
            match runs.last_mut() {
                Some((run, is)) if run.y == y && run.x + run.long == x && *is == colour => run.long += 1,
                _ => runs.push((Run { x, y, long: 1 }, colour)),
            }
        }
        runs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_is_as_high_and_no_wider_than_it_may_be() {
        for (letter, rows) in LETTERS {
            assert!(rows.iter().all(|row| row.len() == rows[0].len() && row.len() <= 5), "{letter}");
        }
        assert!(BOMB.iter().flatten().all(|row| row.len() == BOMB_WIDE));
    }

    #[test]
    fn words_are_written_and_unknown_ones_are_not() {
        let (runs, wide) = write("it").unwrap();
        assert_eq!(wide, 9);
        assert_eq!(runs[0], Run { x: 0, y: 0, long: 3 });
        assert!(runs.contains(&Run { x: 4, y: 0, long: 5 }));
        assert!(write("Demon’s Hand").is_some() && write("Banner & Stone").is_some());
        assert_eq!(write("麻雀"), None);
    }

    #[test]
    fn a_picture_gets_few_dots_and_only_the_colours_there_are() {
        let (dark, light) = (gpui::rgb(0x101010), gpui::rgb(0xf0f0f0));
        let red = gpui::rgb(0xe04040);
        let shades = shades(&[red], dark, light);
        // Red on the left, nothing on the right.
        let small = small(80, |x, _| if x < 40 { [230, 60, 60, 255] } else { [255, 255, 255, 0] }, 8, &shades);
        let runs = small.runs();
        assert_eq!(runs.len(), 8);
        assert!(runs.iter().all(|(run, colour)| run.x == 0 && run.long == 4 && *colour == red));
    }
}
