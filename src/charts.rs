// Small charts, drawn in what they are given: a year of squares, a line, bars and a ring. Each comes in with `comes`, from 0 to 1.

use std::collections::HashMap;

use gpui::{Bounds, PathBuilder, Pixels, Point, Rgba, Styled, Window, canvas, fill, point, px, size};
use jiff::civil::Date;

use crate::days::Year;
use crate::look::ease;
use crate::theme::{blend, faint};

type Drawn = gpui::Canvas<()>;

fn drawn(draw: impl FnOnce(Bounds<Pixels>, &mut Window) + 'static) -> Drawn {
    canvas(|_, _, _| (), move |bounds, _, window, _| draw(bounds, window))
}

// How big the squares are, and how far from each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Squares {
    pub side: f32,
    pub gap: f32,
    pub round: f32,
}

impl Squares {
    // As big as they can be for the room there is.
    pub fn that_fit(year: &Year, wide: f32, most: f32) -> Squares {
        let step = (wide / year.weeks as f32).min(most);
        let gap = (step * 0.2).clamp(1.0, 4.0);
        Squares { side: (step - gap).max(2.0), gap, round: ((step - gap) * 0.22).min(4.0) }
    }

    pub fn step(&self) -> f32 {
        self.side + self.gap
    }

    pub fn wide(&self, year: &Year) -> f32 {
        year.weeks as f32 * self.step() - self.gap
    }

    pub fn high(&self) -> f32 {
        7.0 * self.step() - self.gap
    }

    // The day under the mouse.
    pub fn day_at(&self, year: &Year, x: f32, y: f32) -> Option<Date> {
        (x >= 0.0 && y >= 0.0).then(|| year.day((x / self.step()) as usize, (y / self.step()) as usize)).flatten()
    }
}

// What is on the squares.
pub struct Heat {
    pub days: HashMap<Date, Rgba>,
    // A day nobody said anything about.
    pub none: Rgba,
    // Only the outline of a day that is still to come.
    pub ahead: Rgba,
    pub ring: Rgba,
    pub today: Date,
    // Under the mouse.
    pub on: Option<Date>,
}

pub fn heat(year: Year, squares: Squares, heat: Heat, comes: f32) -> Drawn {
    let (wide, high) = (squares.wide(&year), squares.high());
    drawn(move |bounds, window| {
        for across in 0..year.weeks {
            // It runs over the year from the left.
            let here = ease(comes * 1.6 - 0.6 * across as f32 / year.weeks as f32);
            for down in 0..7 {
                let Some(day) = year.day(across, down) else { continue };
                let at = bounds.origin + point(px(across as f32 * squares.step()), px(down as f32 * squares.step()));
                let shown = Bounds::new(at, size(px(squares.side), px(squares.side)));
                let round = |more: f32| px(squares.round + more);
                let outline = |shown: Bounds<Pixels>, wide: f32, colour: Rgba, more: f32| {
                    fill(shown, gpui::transparent_black()).corner_radii(round(more)).border_widths(px(wide)).border_color(colour)
                };
                if day > heat.today {
                    window.paint_quad(outline(shown, 1.0, heat.ahead, 0.0));
                } else {
                    let square = heat.days.get(&day).map_or(heat.none, |colour| blend(heat.none, *colour, here));
                    window.paint_quad(fill(shown, square).corner_radii(round(0.0)));
                }
                if heat.on == Some(day) {
                    window.paint_quad(outline(shown.dilate(px(1.5)), 1.5, heat.ring, 1.5));
                } else if day == heat.today {
                    window.paint_quad(outline(shown.dilate(px(1.0)), 1.0, faint(heat.ring, 0.55 * heat.ring.a), 1.0));
                }
            }
        }
    })
    .w(px(wide))
    .h(px(high))
}

// From the least to the most of them, with a little room, and nothing from which it all would lie on one line.
pub fn reaches(values: impl IntoIterator<Item = f64>, from_nothing: bool) -> (f64, f64) {
    let (least, most) = values.into_iter().fold((f64::MAX, f64::MIN), |(least, most), value| (least.min(value), most.max(value)));
    if least > most {
        return (0.0, 1.0);
    }
    let least = if from_nothing { least.min(0.0) } else { least };
    let room = (most - least) * 0.08;
    match most - least {
        apart if apart > 0.0 => (if from_nothing { least } else { least - room }, most + room),
        _ if from_nothing && most > 0.0 => (0.0, most * 1.08),
        _ => (least - 1.0, most + 1.0),
    }
}

// Values over time. Where there is none the line goes on to the next one.
pub fn line(values: Vec<Option<f64>>, reach: (f64, f64), colour: Rgba, wide: f32, comes: f32) -> Drawn {
    line_over(values, reach, colour, (wide, 0.28), comes)
}

// The same with nothing under it.
pub fn thread(values: Vec<Option<f64>>, reach: (f64, f64), colour: Rgba, wide: f32) -> Drawn {
    line_over(values, reach, colour, (wide, 0.0), 1.0)
}

fn line_over(values: Vec<Option<f64>>, (least, most): (f64, f64), colour: Rgba, (wide, fills): (f32, f32), comes: f32) -> Drawn {
    drawn(move |bounds, window| {
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let last = values.len().saturating_sub(1).max(1) as f32;
        let points: Vec<(f32, f32)> = values
            .iter()
            .enumerate()
            .filter_map(|(nth, value)| Some((nth as f32 / last * w, h - ((value.as_ref()? - least) / (most - least)) as f32 * h * ease(comes))))
            .collect();
        let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
        let (Some(first), Some(end)) = (points.first().copied(), points.last().copied()) else { return };
        if points.len() == 1 {
            let dot = Bounds::centered_at(at(first), size(px(wide * 3.0), px(wide * 3.0)));
            return window.paint_quad(fill(dot, colour).corner_radii(px(wide * 1.5)));
        }
        let along = |line: &mut PathBuilder| {
            for (nth, two) in points.windows(2).enumerate() {
                let (one, two) = (two[0], two[1]);
                let before = nth.checked_sub(1).map_or(one, |nth| points[nth]);
                let after = points.get(nth + 2).copied().unwrap_or(two);
                let (leaves, comes) = bends(before, one, two, after);
                line.cubic_bezier_to(at(two), at(leaves), at(comes));
            }
        };
        let mut under = PathBuilder::fill();
        under.move_to(at((first.0, h)));
        under.line_to(at(first));
        along(&mut under);
        under.line_to(at((end.0, h)));
        under.close();
        if let Some(under) = under.build().ok().filter(|_| fills > 0.0) {
            let fades = gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(faint(colour, fills), 0.0),
                gpui::linear_color_stop(faint(colour, 0.0), 1.0),
            );
            window.paint_path(under, fades);
        }
        let mut line = PathBuilder::stroke(px(wide));
        line.move_to(at(first));
        along(&mut line);
        if let Ok(line) = line.build() {
            window.paint_path(line, colour);
        }
    })
    .size_full()
}

// The dots on such a line: one for each value, or only the ring at its end.
pub fn spots(values: Vec<Option<f64>>, (least, most): (f64, f64), colour: Rgba, under: Rgba, has_all: bool) -> Drawn {
    drawn(move |bounds, window| {
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let last = values.len().saturating_sub(1).max(1) as f32;
        let at = |nth: usize, value: f64| bounds.origin + point(px(nth as f32 / last * w), px(h - ((value - least) / (most - least)) as f32 * h));
        let mut spots: Vec<_> = values.iter().enumerate().filter_map(|(nth, value)| Some(at(nth, (*value)?))).collect();
        let Some(end) = spots.pop() else { return };
        for spot in spots.into_iter().filter(|_| has_all) {
            window.paint_quad(fill(Bounds::centered_at(spot, size(px(5.0), px(5.0))), colour).corner_radii(px(2.5)));
        }
        let ring = fill(Bounds::centered_at(end, size(px(9.0), px(9.0))), under);
        window.paint_quad(ring.corner_radii(px(4.5)).border_widths(px(2.0)).border_color(colour));
    })
    .size_full()
}

type Spot = (f32, f32);

// How a line bends between two points, so it goes smoothly through all of them and never over one.
fn bends(before: Spot, one: Spot, two: Spot, after: Spot) -> (Spot, Spot) {
    let slope = |a: Spot, b: Spot| if b.0 > a.0 { (b.1 - a.1) / (b.0 - a.0) } else { 0.0 };
    let here = slope(one, two);
    let tilt = |other: f32| if here * other <= 0.0 { 0.0 } else { 2.0 * here * other / (here + other) };
    let third = (two.0 - one.0) / 3.0;
    let (leaves, comes) = (if before == one { here } else { tilt(slope(before, one)) }, if after == two { here } else { tilt(slope(two, after)) });
    ((one.0 + third, one.1 + leaves * third), (two.0 - third, two.1 - comes * third))
}

// How much of all of it, going round from the top. More than all of it is a whole ring.
pub fn ring(share: f32, thick: f32, colour: Rgba, rest: Rgba) -> Drawn {
    drawn(move |bounds, window| {
        let across = f32::from(bounds.size.width.min(bounds.size.height));
        paint_ring(window, bounds.center(), (across - thick) / 2.0, share, thick, colour, rest);
    })
    .size_full()
}

fn on_circle(middle: Point<Pixels>, round: f32, turn: f32) -> Point<Pixels> {
    let way = turn * std::f32::consts::TAU;
    middle + point(px(way.sin() * round), px(-way.cos() * round))
}

// `round` is to the middle of how thick it is.
fn paint_ring(window: &mut Window, middle: Point<Pixels>, round: f32, share: f32, thick: f32, colour: Rgba, rest: Rgba) {
    let across = round * 2.0 + thick;
    let all = Bounds::centered_at(middle, size(px(across), px(across)));
    window.paint_quad(fill(all, gpui::transparent_black()).corner_radii(px(across / 2.0)).border_widths(px(thick)).border_color(rest));
    let share = share.clamp(0.0, 1.0);
    if share <= 0.0 {
        return;
    }
    let at = |turn: f32| on_circle(middle, round, turn);
    let mut arc = PathBuilder::stroke(px(thick));
    arc.move_to(at(0.0));
    // Never the whole way in one go: it would end where it begins, and be nothing.
    let half = share / 2.0;
    for turn in [half, share] {
        arc.arc_to(point(px(round), px(round)), px(0.0), false, true, at(turn));
    }
    if let Ok(arc) = arc.build() {
        window.paint_path(arc, colour);
    }
    // Its ends are round.
    for turn in [0.0, share] {
        window.paint_quad(fill(Bounds::centered_at(at(turn), size(px(thick), px(thick))), colour).corner_radii(px(thick / 2.0)));
    }
}

#[derive(Clone, Copy)]
pub struct DialInks {
    pub arc: Rgba,
    pub rest: Rgba,
    // Every fifth minute, and those between.
    pub fifth: Rgba,
    pub minute: Rgba,
    // What it lies on.
    pub under: Rgba,
}

// What is left, going round from the top, with a mark for each minute there is and a knob at its end. `thick` is of 200, as it was drawn.
pub fn dial(share: f32, minutes: Option<u32>, thick: f32, inks: DialInks) -> Drawn {
    drawn(move |bounds, window| {
        let one = f32::from(bounds.size.width.min(bounds.size.height)) / 200.0;
        let (middle, round, thick) = (bounds.center(), 86.0 * one, thick * one);
        // More of them would run into each other.
        let step = if minutes.is_some_and(|minutes| minutes > 60) { 5 } else { 1 };
        let marks = |is_fifth: bool, from: f32, wide: f32, ink: Rgba, window: &mut Window| {
            let minutes = minutes.unwrap_or(0);
            let mut lines = PathBuilder::stroke(px((wide * one).max(1.0)));
            let mut any = false;
            for minute in (0..minutes).step_by(step).filter(|minute| (minute % 5 == 0) == is_fifth) {
                let turn = minute as f32 / minutes as f32;
                lines.move_to(on_circle(middle, from * one, turn));
                lines.line_to(on_circle(middle, 100.5 * one, turn));
                any = true;
            }
            if let Some(lines) = any.then(|| lines.build().ok()).flatten() {
                window.paint_path(lines, ink);
            }
        };
        marks(false, 96.5, 1.1, inks.minute, window);
        marks(true, 95.0, 1.6, inks.fifth, window);
        paint_ring(window, middle, round, share, thick, inks.arc, inks.rest);
        if share > 0.0 && share < 1.0 {
            let across = thick * 2.4;
            let knob = Bounds::centered_at(on_circle(middle, round, share), size(px(across), px(across)));
            window.paint_quad(fill(knob, inks.under).corner_radii(px(across / 2.0)).border_widths(px(thick * 0.5)).border_color(inks.arc));
        }
    })
    .size_full()
}

// The way of the sun over a day, from its rise at the left to its set at the right. Without a share it isn't up.
pub fn daylight(share: Option<f32>, sun: Rgba, rest: Rgba, ground: Rgba) -> Drawn {
    const DOTS: usize = 27;
    drawn(move |bounds, window| {
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let round = (h - 9.0).min(w / 2.0 - 9.0).max(1.0);
        let foot = bounds.origin + point(px(w / 2.0), px(h - 2.0));
        let at = |share: f32| {
            let way = std::f32::consts::PI * (1.0 - share);
            foot + point(px(way.cos() * round), px(-way.sin() * round))
        };
        let up = share.map(|share| share.clamp(0.0, 1.0));
        for nth in 0..=DOTS {
            let share = nth as f32 / DOTS as f32;
            if up.is_none_or(|up| share > up) {
                window.paint_quad(fill(Bounds::centered_at(at(share), size(px(2.0), px(2.0))), rest).corner_radii(px(1.0)));
            }
        }
        window.paint_quad(fill(Bounds::new(bounds.origin + point(px(0.0), px(h - 2.0)), size(px(w), px(1.0))), ground));
        let Some(up) = up else { return };
        if up > 0.0 {
            let mut gone = PathBuilder::stroke(px(2.0));
            gone.move_to(at(0.0));
            for share in [up / 2.0, up] {
                gone.arc_to(point(px(round), px(round)), px(0.0), false, true, at(share));
            }
            if let Ok(gone) = gone.build() {
                window.paint_path(gone, sun);
            }
        }
        window.paint_quad(fill(Bounds::centered_at(at(up), size(px(10.0), px(10.0))), sun).corner_radii(px(5.0)));
    })
    .size_full()
}

// A clock with hands, of 40 as it was drawn.
pub fn face(minutes: u32, under: Rgba, ink: Rgba, edge: Rgba, dot: Rgba) -> Drawn {
    drawn(move |bounds, window| {
        let one = f32::from(bounds.size.width.min(bounds.size.height)) / 40.0;
        let middle = bounds.center();
        let round = |window: &mut Window, at: Point<Pixels>, across: f32, colour: Rgba| {
            window.paint_quad(fill(Bounds::centered_at(at, size(px(across), px(across))), colour).corner_radii(px(across / 2.0)));
        };
        let all = Bounds::centered_at(middle, size(px(38.8 * one), px(38.8 * one)));
        window.paint_quad(fill(all, under).corner_radii(px(19.4 * one)).border_widths(px(0.8 * one)).border_color(edge));
        for hour in 0..12 {
            let is_quarter = hour % 3 == 0;
            let (across, shows) = if is_quarter { (2.2, 0.8) } else { (1.4, 0.45) };
            round(window, on_circle(middle, 15.5 * one, hour as f32 / 12.0), across * one, faint(ink, shows));
        }
        let hands = [((minutes % 720) as f32 / 720.0, 9.0, 2.4), ((minutes % 60) as f32 / 60.0, 13.5, 1.5)];
        for (turn, long, wide) in hands {
            let end = on_circle(middle, long * one, turn);
            let mut hand = PathBuilder::stroke(px(wide * one));
            hand.move_to(middle);
            hand.line_to(end);
            if let Ok(hand) = hand.build() {
                window.paint_path(hand, ink);
            }
            round(window, end, wide * one, ink);
        }
        round(window, middle, 3.6 * one, dot);
    })
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn a_press_on_a_square_is_its_day() {
        let year = Year::up_to(date(2026, 12, 25));
        let squares = Squares::that_fit(&year, 900.0, 16.0);
        assert!(squares.wide(&year) <= 900.0 && squares.side <= 16.0);
        let (across, down) = year.spot(date(2026, 7, 1)).unwrap();
        let (x, y) = ((across as f32 + 0.4) * squares.step(), (down as f32 + 0.4) * squares.step());
        assert_eq!(squares.day_at(&year, x, y), Some(date(2026, 7, 1)));
        assert_eq!((squares.day_at(&year, -3.0, 5.0), squares.day_at(&year, 5.0, 900.0)), (None, None));
    }

    #[test]
    fn a_chart_has_room_for_all_of_it() {
        assert_eq!(reaches([], true), (0.0, 1.0));
        assert_eq!(reaches([5.0, 5.0], false), (4.0, 6.0));
        let (least, most) = reaches([70.0, 80.0], false);
        assert!(least < 70.0 && most > 80.0);
        assert_eq!(reaches([10.0, 30.0], true).0, 0.0);
    }

    #[test]
    fn a_line_never_goes_over_its_points() {
        // Up, then flat, then down: at the top it lies still.
        let (leaves, comes) = bends((0.0, 10.0), (10.0, 0.0), (20.0, 0.0), (30.0, 10.0));
        assert_eq!((leaves.1, comes.1), (0.0, 0.0));
        let (leaves, comes) = bends((0.0, 0.0), (10.0, 5.0), (20.0, 20.0), (30.0, 22.0));
        assert!((5.0..=20.0).contains(&leaves.1) && (5.0..=20.0).contains(&comes.1));
    }
}
