// The art of the screensaver and the launch screen, which is a text file, and the ways its letters come together and fall apart.
// Where a letter is, is worked out from the time alone, so nothing is kept from one frame to the next.

use std::f32::consts::TAU;
use std::io::Read;
use std::path::Path;

// Drawn by us.
const FIRST: &str = include_str!("../art/bombers.txt");
const FILE: &str = "art.txt";
const MOST: (usize, usize) = (240, 80);
const MOST_BYTES: u64 = 200_000;
// How big a picture made into letters gets, two dots down to a letter.
const PICTURE: (f32, f32) = (100.0, 72.0);

const FORMS: f32 = 4.6;
const STAYS: f32 = 10.0;
const PARTS: f32 = 4.6;
const RESTS: f32 = 1.4;
const WHOLE: f32 = FORMS + STAYS + PARTS + RESTS;

// From here on it is counted in letters: across from the middle, and down.
type At = (f32, f32);

pub struct Letter {
    pub sign: char,
    at: At,
}

pub struct Art {
    pub letters: Vec<Letter>,
    pub size: At,
}

// A letter as it is drawn now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub sign: char,
    pub at: At,
    // Where it is among the theme's colours, which go round, and how much it glows with heat instead.
    pub hue: f32,
    pub heat: f32,
    pub shows: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Comes {
    // Falls into place.
    Rain,
    // From all sides, in a bend.
    Flock,
    // Every sign but its own first.
    Riddle,
    // Written from left to right.
    Print,
    // Winds in, ring by ring.
    Rings,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goes {
    Crumbles,
    // Blown away.
    Wind,
    // Rises as ashes.
    Burns,
    // Down a drain in the middle.
    Whirl,
    // Line by line, one to the left and the next to the right.
    Unravels,
}

impl Comes {
    pub const ALL: [Comes; 5] = [Comes::Rain, Comes::Flock, Comes::Riddle, Comes::Print, Comes::Rings];
}

impl Goes {
    pub const ALL: [Goes; 5] = [Goes::Crumbles, Goes::Wind, Goes::Burns, Goes::Whirl, Goes::Unravels];
}

// Once together and apart again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Act {
    pub comes: Comes,
    pub goes: Goes,
    pub seed: u32,
}

// The same for the same numbers, from 0 to 1.
fn chance(seed: u32, nth: u32) -> f32 {
    let mut mixed = seed.wrapping_mul(0x9E37_79B9) ^ nth.wrapping_mul(0x85EB_CA6B);
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2C1B_3C6D);
    mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297A_2D39);
    (mixed ^ (mixed >> 15)) as f32 / u32::MAX as f32
}

fn along(at: f32, begins: f32, takes: f32) -> f32 {
    ((at - begins) / takes).clamp(0.0, 1.0)
}

fn smooth(along: f32) -> f32 {
    along * along * (3.0 - 2.0 * along)
}

fn lands(along: f32) -> f32 {
    1.0 - (1.0 - along).powi(3)
}

fn mix(from: f32, to: f32, along: f32) -> f32 {
    from + (to - from) * along
}

impl Art {
    // The user's own, or else the first.
    pub fn of(folder: Option<&Path>) -> Art {
        let own = folder.and_then(|folder| {
            let mut own = Vec::new();
            std::fs::File::open(folder.join(FILE)).ok()?.take(MOST_BYTES).read_to_end(&mut own).ok()?;
            Some(own)
        });
        own.map(|own| Art::read(&String::from_utf8_lossy(&own))).filter(|art| !art.letters.is_empty()).unwrap_or_else(|| Art::read(FIRST))
    }

    pub fn read(text: &str) -> Art {
        let lines = text.trim_start_matches('\u{FEFF}').lines().take(MOST.1).enumerate();
        let signs = lines.flat_map(|(y, line)| line.replace('\t', "    ").chars().take(MOST.0).collect::<Vec<_>>().into_iter().enumerate().map(move |(x, sign)| (x, y, sign)));
        let signs: Vec<_> = signs.filter(|(.., sign)| !sign.is_whitespace() && !sign.is_control()).collect();
        let ends = |of: fn(&(usize, usize, char)) -> usize| {
            let all = || signs.iter().map(of);
            (all().min().unwrap_or(0) as f32, all().max().map_or(0, |last| last + 1) as f32)
        };
        let ((left, right), (top, bottom)) = (ends(|sign| sign.0), ends(|sign| sign.1));
        let size = (right - left, bottom - top);
        let letters = signs.iter().map(|(x, y, sign)| Letter { sign: *sign, at: (*x as f32 - left - size.0 / 2.0, *y as f32 - top - size.1 / 2.0) });
        Art { letters: letters.collect(), size }
    }

    // All of it in its place, while its colours go by.
    pub fn waits(&self, at: f32) -> impl Iterator<Item = Seen> + '_ {
        self.letters.iter().map(move |letter| self.at_home(letter, at * 9.0))
    }

    fn at_home(&self, letter: &Letter, at: f32) -> Seen {
        let share = self.share(letter.at);
        Seen { sign: letter.sign, at: letter.at, hue: (share.0 + share.1 * 0.25) * 0.5 + at * 0.035, heat: 0.0, shows: 1.0 }
    }

    // From 0 to 1 over the whole of it.
    fn share(&self, at: At) -> At {
        (at.0 / self.size.0.max(1.0) + 0.5, at.1 / self.size.1.max(1.0) + 0.5)
    }
}

impl Act {
    // A new way to come and a new way to go every time.
    pub fn after(last: Option<Act>, seed: u32) -> Act {
        let pick = |nth: u32, last: Option<usize>| {
            let many = 5 - usize::from(last.is_some());
            let at = ((chance(seed, nth) * many as f32) as usize).min(many - 1);
            at + usize::from(last.is_some_and(|last| at >= last))
        };
        let comes = last.and_then(|last| Comes::ALL.iter().position(|comes| *comes == last.comes));
        let goes = last.and_then(|last| Goes::ALL.iter().position(|goes| *goes == last.goes));
        Act { comes: Comes::ALL[pick(1, comes)], goes: Goes::ALL[pick(2, goes)], seed }
    }

    pub fn is_over(at: f32) -> bool {
        at >= WHOLE
    }

    // Every letter, that long after it began, in a window that reaches so far from its middle.
    pub fn look<'a>(&'a self, art: &'a Art, at: f32, reaches: At) -> impl Iterator<Item = Seen> + 'a {
        let goes = at - FORMS - STAYS;
        art.letters.iter().enumerate().map(move |(nth, letter)| {
            let by = |what: u32| chance(self.seed.wrapping_add(nth as u32), what);
            let share = art.share(letter.at);
            let seen = art.at_home(letter, at);
            if at < FORMS {
                self.comes(seen, share, at, reaches, &by)
            } else if goes < 0.0 {
                // It waves a little, and lies still where it begins and ends.
                let still = smooth(along(at, FORMS, 1.6)) * smooth(along(-goes, 0.0, 1.6));
                let wave = (at * 1.1 - letter.at.0 * 0.09).sin() * 0.26 * still;
                Seen { at: (seen.at.0, seen.at.1 + wave), ..seen }
            } else {
                self.goes(seen, share, goes, reaches, &by)
            }
        })
    }

    fn comes(&self, seen: Seen, share: At, at: f32, reaches: At, by: &impl Fn(u32) -> f32) -> Seen {
        let (x, y) = seen.at;
        match self.comes {
            Comes::Rain => {
                // The lowest first, so none falls through another.
                let falls = along(at, (1.0 - share.1) * 1.1 + by(1) * 1.7, 1.7);
                let above = y + reaches.1 + 2.0 + by(2) * 8.0;
                Seen { at: (x, y - above * (1.0 - lands(falls))), shows: along(falls, 0.0, 0.05), ..seen }
            }
            Comes::Flock => {
                let flies = smooth(along(at, by(1) * 1.5, 3.0));
                let (turn, far) = (by(2) * TAU, 1.15 + by(3) * 0.35);
                let from = (turn.cos() * reaches.0 * far, turn.sin() * reaches.1 * far);
                let bend = (1.0 - flies) * flies * (1.0 + by(4));
                let spot = (mix(from.0, x, flies) - from.1 * bend * 2.0, mix(from.1, y, flies) + from.0 * bend * 0.5);
                Seen { at: spot, shows: along(flies, 0.0, 0.1), ..seen }
            }
            Comes::Riddle => {
                let (begins, knows) = (by(1) * 1.3, 1.6 + share.0 * 1.7 + by(2) * 1.1);
                if at >= knows {
                    return seen;
                }
                const OTHERS: [char; 8] = ['░', '▒', '▓', '▄', '▀', '▌', '▐', '▒'];
                let which = chance(self.seed ^ (at * 11.0 + by(3) * 7.0) as u32, (by(4) * 9999.0) as u32);
                Seen { sign: OTHERS[((which * 8.0) as usize).min(7)], shows: smooth(along(at, begins, 0.6)) * 0.45, ..seen }
            }
            Comes::Print => {
                let since = at - 0.2 - share.0 * 3.2 - by(1) * 0.25;
                let sign = match since {
                    ..0.12 => '░',
                    ..0.26 => '▒',
                    ..0.4 => '▓',
                    _ => seen.sign,
                };
                let rises = 1.0 - lands(along(since, 0.0, 0.8));
                Seen { sign, at: (x, y - rises * 1.4), hue: seen.hue + rises * 0.2, shows: along(since, 0.0, 0.1), ..seen }
            }
            Comes::Rings => {
                let winds = smooth(along(at, share.0 * 0.6 + by(1) * 0.4, 3.4));
                // Down is as far as two across.
                let (far, turn) = ((x * x + 4.0 * y * y).sqrt(), (2.0 * y).atan2(x));
                let ring = ((by(2) * 3.0).floor() + 1.0) / 3.0;
                let (far, turn) = (mix(reaches.0 * (0.35 + ring * 0.55), far, winds), turn + (1.0 - winds) * TAU * 0.8);
                Seen { at: (turn.cos() * far, turn.sin() * far / 2.0), shows: smooth(along(at, by(3) * 0.8, 0.8)), ..seen }
            }
        }
    }

    fn goes(&self, seen: Seen, share: At, at: f32, reaches: At, by: &impl Fn(u32) -> f32) -> Seen {
        let (x, y) = seen.at;
        match self.goes {
            Goes::Crumbles => {
                let since = (at - (1.0 - share.1) * 1.2 - by(1) * 1.5).max(0.0);
                let down = 0.5 * 34.0 * since * since;
                let shows = if y + down > reaches.1 + 1.0 { 0.0 } else { 1.0 };
                Seen { at: (x + (by(2) - 0.5) * 7.0 * since, y + down), shows, ..seen }
            }
            Goes::Wind => {
                let since = (at - share.0 * 1.6 - by(1) * 0.9).max(0.0);
                let blown = since / 2.0;
                let lifts = (since * 3.0 + by(2) * TAU).sin() * blown.min(1.0) * 2.2 - since * since * (0.4 + by(3));
                Seen { sign: wears_off(seen.sign, blown), at: (x + since * since * (13.0 + by(4) * 16.0), y + lifts), shows: 1.0 - smooth(along(blown, 0.3, 0.7)), ..seen }
            }
            Goes::Burns => {
                let since = (at - (1.0 - share.1) * 1.3 - by(1) * 1.1).max(0.0);
                let burnt = since / 2.0;
                let sways = (since * 2.6 + by(2) * TAU).sin() * burnt.min(1.0) * 1.6;
                let heat = smooth(along(since, 0.0, 0.35));
                Seen { sign: wears_off(seen.sign, burnt), at: (x + sways, y - since * since * (0.9 + by(3) * 1.7)), heat, shows: 1.0 - smooth(along(burnt, 0.35, 0.65)), ..seen }
            }
            Goes::Whirl => {
                let sinks = along(at, by(1) * 0.7, 3.7);
                let (far, turn) = ((x * x + 4.0 * y * y).sqrt(), (2.0 * y).atan2(x));
                let (far, turn) = (far * (1.0 - smooth(sinks)), turn + sinks * sinks * TAU * 1.3);
                Seen { at: (turn.cos() * far, turn.sin() * far / 2.0), shows: 1.0 - along(sinks, 0.86, 0.14), ..seen }
            }
            Goes::Unravels => {
                let way = if (seen.at.1 - 0.5).rem_euclid(2.0) < 1.0 { 1.0 } else { -1.0 };
                let first = if way > 0.0 { 1.0 - share.0 } else { share.0 };
                let slides = along(at, first * 1.5 + share.1 * 0.7, 2.3);
                Seen { at: (x + way * slides.powi(3) * reaches.0 * 2.1, y), shows: 1.0 - along(slides, 0.98, 0.02), ..seen }
            }
        }
    }
}

// A speck of dust. Its place is a share of the window's.
pub struct Mote {
    pub at: At,
    pub size: f32,
    pub shows: f32,
}

// They drift up slowly, for ever.
pub fn mote(nth: u32, at: f32) -> Mote {
    let by = |what: u32| chance(nth.wrapping_mul(97), what);
    let up = (by(1) + at * (0.006 + by(2) * 0.012)).fract();
    let sways = (at * (0.15 + by(3) * 0.2) + by(4) * TAU).sin() * 0.012;
    // It isn't there yet at the bottom, nor any more at the top.
    let shows = (up * TAU / 2.0).sin() * (0.12 + by(5) * 0.24);
    Mote { at: (by(6) + sways, 1.0 - up), size: 1.0 + (by(7) * 2.0).round(), shows }
}

// A picture as letters: what stands out from what is round it, in halves of a letter.
pub fn of_picture((w, h): (u32, u32), dot: impl Fn(u32, u32) -> [u8; 4]) -> String {
    let corners = [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].map(|(x, y)| dot(x, y));
    let is_cut_out = corners.iter().any(|corner| corner[3] < 16);
    let ground = [0, 1, 2].map(|part| corners.iter().map(|corner| f32::from(corner[part])).sum::<f32>() / 4.0);
    let stands_out = |x: u32, y: u32| {
        let is = dot(x, y);
        if is_cut_out { f32::from(is[3]) } else { (0..3).map(|part| (f32::from(is[part]) - ground[part]).abs()).fold(0.0, f32::max) }
    };
    let most = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| stands_out(x, y)).fold(1.0, f32::max);
    let scale = (PICTURE.0 / w as f32).min(PICTURE.1 / h as f32);
    let (wide, high) = (((w as f32 * scale).round() as u32).max(1), ((h as f32 * scale).round() as u32).max(1));
    // The mean of all that comes to lie on one dot.
    let is_there = |x: u32, y: u32| {
        let span = |at: u32, of: u32, whole: u32| (at * whole / of, ((at + 1) * whole / of).max(at * whole / of + 1).min(whole));
        let ((left, right), (top, bottom)) = (span(x, wide, w), span(y, high, h));
        let all = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
        let sum: f32 = all.map(|(x, y)| stands_out(x, y)).sum();
        sum / ((right - left) * (bottom - top)) as f32 > most * 0.45
    };
    let line = |y: u32| {
        let signs = (0..wide).map(|x| match (is_there(x, y), y + 1 < high && is_there(x, y + 1)) {
            (true, true) => '█',
            (true, false) => '▀',
            (false, true) => '▄',
            (false, false) => ' ',
        });
        signs.collect::<String>().trim_end().to_owned() + "\n"
    };
    (0..high).step_by(2).map(line).collect()
}

// The art from now on. What was there gets a name of its own, so nothing the user made is lost.
pub fn keep(folder: &Path, text: &str) -> anyhow::Result<()> {
    let file = folder.join(FILE);
    if file.exists() {
        let free = (1..).map(|nth| folder.join(format!("art-before-{nth}.txt"))).find(|name| !name.exists());
        std::fs::rename(&file, free.expect("there is always another number"))?;
    }
    Ok(std::fs::write(file, text)?)
}

// Less and less of it is left.
fn wears_off(sign: char, along: f32) -> char {
    match along {
        ..0.2 => sign,
        ..0.4 => '▓',
        ..0.6 => '▒',
        _ => '░',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REACHES: At = (70.0, 22.0);

    fn acts() -> impl Iterator<Item = Act> {
        Comes::ALL.into_iter().zip(Goes::ALL).map(|(comes, goes)| Act { comes, goes, seed: 7 })
    }

    fn at_home(art: &Art, seen: impl Iterator<Item = Seen>) -> f32 {
        let off = |(seen, letter): (Seen, &Letter)| {
            let is_itself = seen.sign == letter.sign && seen.shows > 0.99 && seen.heat < 0.01;
            if is_itself { (seen.at.0 - letter.at.0).abs().max((seen.at.1 - letter.at.1).abs()) } else { f32::MAX }
        };
        seen.zip(&art.letters).map(off).fold(0.0, f32::max)
    }

    #[test]
    fn the_first_art_is_whole_and_in_the_middle() {
        let art = Art::read(FIRST);
        // Seven letters, which are 77 by 6.
        assert_eq!((art.letters.len(), art.size), (193, (77.0, 6.0)));
        let ends = art.letters.iter().map(|letter| letter.at.0);
        assert_eq!((ends.clone().fold(0.0, f32::min), ends.fold(0.0, f32::max)), (-art.size.0 / 2.0, art.size.0 / 2.0 - 1.0));
    }

    #[test]
    fn room_around_the_users_art_doesnt_count_and_nothing_of_it_is_too_much() {
        let art = Art::read("\u{FEFF}\r\n\r\n      ab\r\n      c\r\n\r\n");
        assert_eq!((art.letters.len(), art.size), (3, (2.0, 2.0)));
        assert!(Art::read(" \n\t\n").letters.is_empty());
        assert_eq!(Art::read(&"x".repeat(9000)).size.0, 240.0);
    }

    #[test]
    fn every_way_ends_up_whole_and_goes_without_a_jump() {
        let art = Art::read(FIRST);
        for act in acts() {
            let off = |at: f32| at_home(&art, act.look(&art, at, REACHES));
            assert!(off(FORMS - 0.001) < 0.05, "{:?} {}", act.comes, off(FORMS - 0.001));
            assert!(off(FORMS + STAYS / 2.0) < 0.3, "{:?}", act.comes);
            assert!(off(FORMS + STAYS + 0.001) < 0.05, "{:?} {}", act.goes, off(FORMS + STAYS + 0.001));
        }
    }

    #[test]
    fn nothing_is_there_before_and_after() {
        let art = Art::read(FIRST);
        for act in acts() {
            for at in [0.0, FORMS + STAYS + PARTS] {
                let left: Vec<Seen> = act.look(&art, at, REACHES).filter(|seen| seen.shows > 0.01).collect();
                assert!(left.is_empty(), "{act:?} at {at}: {:?}", left[0]);
            }
        }
    }

    #[test]
    fn a_picture_becomes_letters() {
        // A dark ring on white, and the same cut out.
        let is_ring = |x: u32, y: u32| (60..=95).contains(&(((x as f32 - 100.0).powi(2) + (y as f32 - 100.0).powi(2)).sqrt() as u32));
        let on_white = of_picture((200, 200), |x, y| if is_ring(x, y) { [20, 30, 60, 255] } else { [255, 255, 255, 255] });
        let cut_out = of_picture((200, 200), |x, y| if is_ring(x, y) { [250, 250, 250, 255] } else { [0, 0, 0, 0] });
        assert_eq!(on_white, cut_out);
        let lines: Vec<&str> = on_white.lines().collect();
        assert_eq!(lines.len(), 36);
        let middle: Vec<char> = lines[18].chars().collect();
        assert!(middle[10] == '█' && middle[36] == ' ' && middle[62] == '█', "{on_white}");
    }

    #[test]
    fn new_art_never_takes_the_old_away() {
        let folder = std::env::temp_dir().join(format!("happy-mask-art-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for text in ["one", "two", "three"] {
            keep(&folder, text).unwrap();
        }
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap();
        assert_eq!([read("art.txt"), read("art-before-1.txt"), read("art-before-2.txt")], ["three", "one", "two"]);
        assert_eq!(Art::of(Some(&folder)).letters.len(), 5);
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(Art::of(Some(&folder)).letters.len(), Art::read(FIRST).letters.len());
    }

    #[test]
    fn it_never_comes_or_goes_the_same_way_twice_in_a_row() {
        let mut last = None;
        for seed in 0..200 {
            let act = Act::after(last, seed);
            assert!(last.is_none_or(|last: Act| last.comes != act.comes && last.goes != act.goes));
            last = Some(act);
        }
    }
}
