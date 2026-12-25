// Cards beside each other that lean: the one in the middle is wide, the others are slices of theirs. The theme picker and the
// wallpaper picker both turn through them.

use std::sync::Arc;

use gpui::{Bounds, Corners, PathBuilder, Pixels, RenderImage, ScrollEvent, size};

use super::*;

const OUT: Duration = Duration::from_millis(320);
const GLIDES: Duration = Duration::from_millis(380);
// What a card shows is this wide for its height.
pub(super) const PICTURE: (f32, f32) = (160.0, 92.0);
pub(super) const LARGEST: f32 = 640.0;
const SLICE: f32 = 46.0;
const BETWEEN_CARDS: f32 = 9.0;
// How much lower the slices are, and how far a card leans for each step up.
const LOWER: f32 = 0.86;
const LEANS: f32 = 0.13;
// What Windows scrolls for a notch of the wheel.
const NOTCH: f32 = 60.0;
// A picture that leans is put down in strips this high.
const STRIP: f32 = 2.0;

pub(super) struct Round {
    pub(super) out: Fade,
    pub(super) many: usize,
    // Which one is in the middle. They go round, so it can be past the last or before the first.
    pub(super) nth: i32,
    from: f32,
    since: Instant,
    turned: f32,
}

// One that is shown: which, how far from the middle, and its place. It leans, so that is where it is halfway up.
#[derive(Clone, Copy)]
pub(super) struct Shown {
    pub(super) nth: i32,
    pub(super) away: f32,
    pub(super) at: Rect,
}

impl Default for Round {
    fn default() -> Round {
        let now = Instant::now();
        Round { out: Fade::still(false, OUT), many: 0, nth: 0, from: 0.0, since: now.checked_sub(GLIDES).unwrap_or(now), turned: 0.0 }
    }
}

impl Round {
    // Which of the cards that is.
    pub(super) fn which(&self, nth: i32) -> usize {
        nth.rem_euclid(self.many.max(1) as i32) as usize
    }

    pub(super) fn begin_at(&mut self, nth: usize) {
        (self.nth, self.from, self.turned) = (nth as i32, nth as f32, 0.0);
    }

    pub(super) fn is_moving(&self) -> bool {
        self.out.is_moving() || (self.out.on && self.since.elapsed() < GLIDES)
    }

    fn at(&self) -> f32 {
        mix(self.from, self.nth as f32, ease(share(self.since, GLIDES)))
    }

    // Whether that is another one.
    pub(super) fn turn_to(&mut self, nth: i32) -> bool {
        if nth == self.nth {
            return false;
        }
        (self.from, self.since) = (self.at(), Instant::now());
        self.nth = nth;
        true
    }

    // The same card, the short way round from here.
    pub(super) fn nearest(&self, card: usize) -> i32 {
        let many = self.many.max(1) as i32;
        let further = (card as i32 - self.nth).rem_euclid(many);
        self.nth + if further * 2 > many { further - many } else { further }
    }

    pub(super) fn wheel(&mut self, wheel: &ScrollEvent) -> i32 {
        let turned = wheel.delta.pixel_delta(px(NOTCH / 3.0));
        let (x, y) = (f32::from(turned.x), f32::from(turned.y));
        self.turned -= if x.abs() > y.abs() { x } else { y } / NOTCH;
        let whole = self.turned.trunc();
        self.turned -= whole;
        self.nth + whole as i32
    }

    // The middle one comes last, so it lies over the others.
    pub(super) fn shown(&self, (w, h): (f32, f32)) -> Vec<Shown> {
        let out = self.out.now();
        let wide = (w * 0.5).min(LARGEST).min((h - 150.0).max(80.0) * PICTURE.0 / PICTURE.1);
        let high = wide * PICTURE.1 / PICTURE.0;
        let step = SLICE + BETWEEN_CARDS;
        let first = (wide + SLICE) / 2.0 + BETWEEN_CARDS;
        let fits = ((w / 2.0 - first) / step).ceil() as i32 + 2;
        let many = fits.min(self.many as i32 / 2 + 1);
        let at = self.at();
        // Halfway round one leaves on one side while it comes on the other, and is half as wide on both.
        let half = self.many as f32 / 2.0;
        let place = |nth: i32| {
            let away = nth as f32 - at;
            let near = away.abs().min(1.0);
            let there = if self.many == 1 { f32::from(u8::from(nth == self.nth)) } else { (half - away.abs() + 0.5).clamp(0.0, 1.0) };
            let off = (near * first + (away.abs() - 1.0).max(0.0) * step) * mix(0.72, 1.0, out);
            let size = (mix(wide, SLICE, near) * there, high * mix(1.0, LOWER, near));
            let middle = (w / 2.0 + off.copysign(away), h * 0.47 + 26.0 * (1.0 - out));
            Shown { nth, away, at: Rect { x: middle.0 - size.0 / 2.0, y: middle.1 - size.1 / 2.0, w: size.0, h: size.1 } }
        };
        let middle = at.round() as i32;
        let mut shown: Vec<Shown> = (middle - many..=middle + many).map(place).filter(|card| card.at.w > 1.0).collect();
        shown.sort_by(|a, b| b.away.abs().total_cmp(&a.away.abs()));
        shown
    }

    pub(super) fn hit(&self, room: (f32, f32), (x, y): (f32, f32)) -> Option<i32> {
        let shown = self.shown(room);
        let on = shown.iter().rev().find(|card| card.at.has(x + (y - card.at.y - card.at.h / 2.0) * LEANS, y));
        on.map(|card| card.nth)
    }

    // The middle of the card that many further, in the window.
    pub(super) fn spot(&self, room: (f32, f32), further: i32) -> Option<(f32, f32)> {
        let shown = self.shown(room);
        let at = shown.iter().find(|card| card.nth == self.nth + further)?.at;
        Some((at.x + at.w / 2.0 + RIM, at.y + at.h / 2.0 + RIM))
    }
}

fn leaning_line(mut line: PathBuilder, from: gpui::Point<Pixels>, card: Rect, (left, top, right, bottom): (f32, f32, f32, f32), round: f32) -> PathBuilder {
    let round = round.min((right - left) / 2.0).min((bottom - top) / 2.0);
    let (x, y) = (card.x + card.w / 2.0, card.y + card.h / 2.0);
    let spot = |(u, v): (f32, f32)| from + point(px(x + u - v * LEANS), px(y + v));
    line.move_to(spot((left + round, top)));
    // Each corner, what comes before it, and what comes after.
    for (corner, before, after) in [
        ((right, top), (right - round, top), (right, top + round)),
        ((right, bottom), (right, bottom - round), (right - round, bottom)),
        ((left, bottom), (left + round, bottom), (left, bottom - round)),
        ((left, top), (left, top + round), (left + round, top)),
    ] {
        line.line_to(spot(before));
        if round > 0.0 {
            line.curve_to(spot(after), spot(corner));
        }
    }
    line.close();
    line
}

// A piece of a card, from its middle, that leans as the card does.
pub(super) fn leaning(window: &mut Window, from: gpui::Point<Pixels>, card: Rect, piece: (f32, f32, f32, f32), round: f32, fill: Rgba) {
    if let Ok(line) = leaning_line(PathBuilder::fill(), from, card, piece, round).build() {
        window.paint_path(line, fill);
    }
}

// The line round a card, half of it over what is in it.
pub(super) fn leaning_border(window: &mut Window, from: gpui::Point<Pixels>, card: Rect, round: f32, wide: f32, colour: Rgba) {
    let (w, h) = (card.w / 2.0, card.h / 2.0);
    if let Ok(line) = leaning_line(PathBuilder::stroke(px(wide)), from, card, (-w, -h, w, h), round).build() {
        window.paint_path(line, colour);
    }
}

// A picture that fills a card as far as the card is open, its middle in the card's. GPUI can't lean one, so it goes strip by strip,
// each a little further along. The card's border hides the steps at its sides.
pub(super) fn leaning_picture(window: &mut Window, from: gpui::Point<Pixels>, card: Rect, image: &Arc<RenderImage>, round: f32) {
    let whole = image.size(0);
    let (wide, high) = (whole.width.0 as f32, whole.height.0 as f32);
    // As wide as the card is when it is open.
    let open = card.h * PICTURE.0 / PICTURE.1;
    let scale = (open / wide).max(card.h / high);
    let (w, h) = (wide * scale, high * scale);
    let round = round.min(card.w / 2.0).min(card.h / 2.0);
    let many = (card.h / STRIP).ceil() as usize;
    for nth in 0..many {
        let top = nth as f32 * STRIP;
        let tall = STRIP.min(card.h - top);
        let v = top + tall / 2.0 - card.h / 2.0;
        // What the round corners leave of it.
        let to_corner = (round - (card.h / 2.0 - v.abs())).max(0.0);
        let less = round - (round * round - to_corner * to_corner).max(0.0).sqrt();
        let middle = card.x + card.w / 2.0 - v * LEANS;
        let strip = Bounds::new(from + point(px(middle - card.w / 2.0 + less), px(card.y + top)), size(px(card.w - less * 2.0), px(tall)));
        let picture = Bounds::new(from + point(px(middle - w / 2.0), px(card.y + (card.h - h) / 2.0)), size(px(w), px(h)));
        if let Err(error) = window.paint_image(strip, picture, Corners::default(), image.clone(), 0, false) {
            return eprintln!("a card's picture can't be drawn: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_one_is_wide_and_every_other_is_there_once() {
        for many in [1, 2, 5, 6] {
            let mut round = Round { many, ..Round::default() };
            round.out = Fade::still(true, OUT);
            round.begin_at(many - 1);
            let shown = round.shown((1400.0, 860.0));
            let middle = shown.last().unwrap();
            assert_eq!((middle.nth, middle.at.w), (many as i32 - 1, LARGEST));
            // Together they are as wide as each would be once.
            for card in 0..many {
                let wide: f32 = shown.iter().filter(|one| round.which(one.nth) == card).map(|one| one.at.w).sum();
                assert!(wide == LARGEST || (wide - SLICE).abs() < 0.01, "{many}: {card} is {wide} wide");
            }
        }
    }

    #[test]
    fn it_turns_the_short_way_round() {
        let mut round = Round { many: 5, ..Round::default() };
        assert_eq!((round.nearest(1), round.nearest(4)), (1, -1));
        round.begin_at(4);
        assert_eq!((round.nearest(0), round.nearest(3)), (5, 3));
    }
}
