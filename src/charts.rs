// Small charts, drawn in what they are given: a year of squares, a line, bars and a ring. Each comes in with `comes`, from 0 to 1.

use std::collections::HashMap;

use gpui::{Bounds, PathBuilder, Pixels, Rgba, Styled, Window, canvas, fill, point, px, size};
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
pub fn line(values: Vec<Option<f64>>, (least, most): (f64, f64), colour: Rgba, wide: f32, comes: f32) -> Drawn {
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
        if let Ok(under) = under.build() {
            let fades = gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(faint(colour, 0.28), 0.0),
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

// One for each value, from 0 to 1, each in a colour of its own.
pub fn bars(values: Vec<(f32, Rgba)>, share_of_gap: f32, round: f32, comes: f32) -> Drawn {
    drawn(move |bounds, window| {
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let many = values.len().max(1) as f32;
        let step = w / many;
        let wide = (step * (1.0 - share_of_gap)).max(1.0);
        for (nth, (value, colour)) in values.iter().enumerate() {
            let here = ease(comes * 1.5 - 0.5 * nth as f32 / many);
            let tall = value.clamp(0.0, 1.0) * h * here;
            // The least there is can still be seen.
            let tall = if *value > 0.0 { tall.max(2.0) } else { continue };
            let at = bounds.origin + point(px(nth as f32 * step + (step - wide) / 2.0), px(h - tall));
            window.paint_quad(fill(Bounds::new(at, size(px(wide), px(tall))), *colour).corner_radii(px(round.min(wide / 2.0).min(tall / 2.0))));
        }
    })
    .size_full()
}

// How much of all of it, going round from the top. More than all of it is a whole ring.
pub fn ring(share: f32, thick: f32, colour: Rgba, rest: Rgba) -> Drawn {
    drawn(move |bounds, window| {
        let across = f32::from(bounds.size.width.min(bounds.size.height));
        let (middle, round) = (bounds.center(), (across - thick) / 2.0);
        let all = Bounds::centered_at(middle, size(px(across), px(across)));
        window.paint_quad(fill(all, gpui::transparent_black()).corner_radii(px(across / 2.0)).border_widths(px(thick)).border_color(rest));
        let share = share.clamp(0.0, 1.0);
        if share <= 0.0 {
            return;
        }
        let at = |turn: f32| {
            let way = turn * std::f32::consts::TAU;
            middle + point(px(way.sin() * round), px(-way.cos() * round))
        };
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
