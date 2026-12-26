// The rain around the town as a map: land and water, the rain over them at any moment of the day to come, and the shores and borders.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use bombers_shared::see::{Outline, OutlineOf, Town, WeatherMap};
use gpui::prelude::*;
use gpui::{Bounds, ContentMask, Corners, PathBuilder, Pixels, RenderImage, Rgba, Window, canvas, fill, point, px, size};
use image::{Frame, RgbaImage};

use crate::theme::{blend, faint};

// Dots of the picture from one point to the next. The screen makes the rest of it smooth.
const DOTS: usize = 8;
// So many pictures from one hour to the next.
const STEPS: f32 = 12.0;
// In millimetres an hour: less isn't shown, and more is no stronger.
const FROM: f32 = 0.08;
const MOST: f32 = 8.0;
// From here on it is heavy, and there it is as heavy as it is shown.
const HEAVY: (f32, f32) = (1.4, 3.0);
// How many dots wide the land is, and how often each of them is looked at from top to bottom.
const LAND: usize = 1100;
const LOOKS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub land: Rgba,
    pub water: Rgba,
    // Under the rain while nothing is known of the land.
    pub none: Rgba,
    pub lines: Rgba,
    pub light: Rgba,
    pub heavy: Rgba,
    pub town: Rgba,
    pub under: Rgba,
}

pub struct Rain {
    map: WeatherMap,
    // The picture that is shown, and of which moment and in which colours.
    shown: Option<(f32, Inks, Arc<RenderImage>)>,
    land: Option<(Inks, Arc<RenderImage>)>,
}

impl Rain {
    pub fn new(map: WeatherMap) -> Rain {
        Rain { map, shown: None, land: None }
    }

    pub fn is_of(&self, map: &WeatherMap) -> bool {
        self.map == *map
    }

    pub fn town(&self) -> Option<&Town> {
        Some(&self.map.town)
    }

    pub fn has_land(&self) -> bool {
        !self.map.lines.is_empty()
    }

    // Why it has none.
    pub fn no_land(&self) -> Option<&str> {
        self.map.no_lines.as_deref().filter(|_| !self.has_land())
    }

    // How wide it is for how high, so nothing is stretched there.
    pub fn shape(&self) -> f32 {
        let map = &self.map;
        let narrower = ((map.north + map.south) / 2.0).to_radians().cos();
        ((map.east - map.west) * narrower / (map.north - map.south)).clamp(0.2, 5.0) as f32
    }

    // How much falls at a dot, between the points and between the hours.
    fn falls(&self, at: f32, across: f32, down: f32) -> f32 {
        let last = self.map.rain.len().saturating_sub(1);
        let hour = (at.max(0.0) as usize).min(last);
        let of = |hour: usize| self.map.rain.get(hour).map_or(0.0, |rain| between(rain, self.map.across, across, down));
        let along = (at - hour as f32).clamp(0.0, 1.0);
        of(hour) * (1.0 - along) + of((hour + 1).min(last)) * along
    }

    fn picture(&self, at: f32, inks: Inks) -> Option<Arc<RenderImage>> {
        let wide = self.map.across;
        let high = self.map.rain.first().filter(|_| wide > 1)?.len() / wide;
        if high < 2 {
            return None;
        }
        let place = |dot: usize| (dot as f32 + 0.5) / DOTS as f32;
        Some(picture((wide - 1) * DOTS, (high - 1) * DOTS, |x, y| colour(self.falls(at, place(x), place(y)), inks)))
    }

    fn land(&self, inks: Inks) -> Option<Arc<RenderImage>> {
        let high = (LAND as f32 / self.shape()).round() as usize;
        let land = land(&self.map.lines, LAND, high)?;
        Some(picture(LAND, high, |x, y| blend(inks.water, inks.land, land[y * LAND + x])))
    }

    // Draws anew what isn't as it should be now.
    fn keep(&mut self, at: f32, inks: Inks, window: &mut Window) {
        let mut old = Vec::new();
        if self.shown.as_ref().is_none_or(|(was, colours, _)| (*was, *colours) != (at, inks)) {
            let new = self.picture(at, inks);
            old.extend(std::mem::replace(&mut self.shown, new.map(|picture| (at, inks, picture))).map(|(.., picture)| picture));
        }
        if self.has_land() && self.land.as_ref().is_none_or(|(colours, _)| *colours != inks) {
            let new = self.land(inks);
            old.extend(std::mem::replace(&mut self.land, new.map(|picture| (inks, picture))).map(|(_, picture)| picture));
        }
        for picture in old {
            if let Err(error) = window.drop_image(picture) {
                eprintln!("an old rain map stays: {error}");
            }
        }
    }
}

fn picture(wide: usize, high: usize, dot: impl Fn(usize, usize) -> Rgba) -> Arc<RenderImage> {
    let picture = RgbaImage::from_fn(wide as u32, high as u32, |x, y| {
        let colour = dot(x as usize, y as usize);
        // GPUI takes blue first.
        image::Rgba([colour.b, colour.g, colour.r, colour.a].map(|part| (part * 255.0).round() as u8))
    });
    Arc::new(RenderImage::new(vec![Frame::new(picture)]))
}

fn along(value: f32, (from, to): (f32, f32)) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

// Light rain can still be told from none, and twice as much isn't twice as strong.
fn colour(falls: f32, inks: Inks) -> Rgba {
    // It fades into nothing in the colour it had, so no edge shows.
    let begins = 0.24 * along(falls, (0.0, FROM));
    let much = ((falls / FROM).max(1.0).ln() / (MOST / FROM).ln()).min(1.0);
    faint(blend(inks.light, inks.heavy, along(falls, HEAVY)), begins + 0.61 * much)
}

// ---- which side of a shore is the land ----

type Spot = (f32, f32);

fn turns(lines: &[Outline]) -> impl Iterator<Item = (Spot, Spot)> {
    let shores = lines.iter().filter(|line| matches!(line.of, OutlineOf::Shore | OutlineOf::Lake));
    shores.flat_map(|line| line.points.windows(2).map(|two| (two[0], two[1])))
}

// Where the way from `a` to `b` is at the height `y`, or None where it isn't. A point between two of them counts once.
fn crosses((a, b): (Spot, Spot), y: f32) -> Option<f32> {
    ((a.1 <= y) != (b.1 <= y)).then(|| a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0))
}

fn turned((a, b): (Spot, Spot)) -> (Spot, Spot) {
    ((a.1, a.0), (b.1, b.0))
}

// Whether another side of the shores is there than in the corner at the top left: down the left side, then to the right.
fn is_other(lines: &[Outline], (x, y): Spot) -> bool {
    let down = turns(lines).filter_map(|way| crosses(turned(way), 0.0)).filter(|at| *at > 0.0 && *at < y).count();
    let across = turns(lines).filter_map(|way| crosses(way, y)).filter(|at| *at > 0.0 && *at < x).count();
    (down + across) % 2 == 1
}

// Whether that corner is land. Borders lie on land, and so does the town, only it can be right by the shore.
fn corner_is_land(lines: &[Outline]) -> bool {
    let is_in = |at: &&Spot| (0.0..=1.0).contains(&at.0) && (0.0..=1.0).contains(&at.1);
    let on_land = lines.iter().filter(|line| matches!(line.of, OutlineOf::Border | OutlineOf::Province));
    let points: Vec<Spot> = on_land.flat_map(|line| line.points.iter().filter(is_in).copied()).collect();
    let step = points.len() / 40 + 1;
    let round = [-0.002, 0.0, 0.002];
    let town = round.into_iter().flat_map(|x| round.map(|y| (0.5 + x, 0.5 + y)));
    let votes: Vec<bool> = points.into_iter().step_by(step).chain(town).map(|at| is_other(lines, at)).collect();
    votes.iter().filter(|other| **other).count() * 2 < votes.len()
}

// How much of each dot is land, row by row. None before anything is known.
fn land(lines: &[Outline], wide: usize, high: usize) -> Option<Vec<f32>> {
    if lines.is_empty() || wide == 0 || high == 0 {
        return None;
    }
    let rows = high * LOOKS;
    let place = |row: usize| (row as f32 + 0.5) / rows as f32;
    let mut across: Vec<Vec<f32>> = vec![Vec::new(); rows];
    let mut down = Vec::new();
    for way in turns(lines) {
        down.extend(crosses(turned(way), 0.0).filter(|at| *at > 0.0));
        let (top, foot) = (way.0.1.min(way.1.1).clamp(0.0, 1.0), way.0.1.max(way.1.1).clamp(0.0, 1.0));
        let rows = (top * rows as f32) as usize..((foot * rows as f32) as usize + 1).min(rows);
        for row in rows {
            across[row].extend(crosses(way, place(row)).filter(|at| *at > 0.0));
        }
    }
    let corner = corner_is_land(lines);
    let mut land = vec![0.0; wide * high];
    for (row, mut turns) in across.into_iter().enumerate() {
        turns.sort_by(f32::total_cmp);
        let mut is_land = corner ^ (down.iter().filter(|at| **at < place(row)).count() % 2 == 1);
        let dots = &mut land[row / LOOKS * wide..(row / LOOKS + 1) * wide];
        let mut from = 0.0;
        for to in turns.into_iter().map(|at| at.min(1.0) * wide as f32).chain([wide as f32]) {
            if is_land {
                for (nth, dot) in dots.iter_mut().enumerate().take(to.ceil() as usize).skip(from as usize) {
                    *dot += ((nth as f32 + 1.0).min(to) - (nth as f32).max(from)).max(0.0) / LOOKS as f32;
                }
            }
            (is_land, from) = (!is_land, to);
        }
    }
    Some(land)
}

// Smooth through the sixteen points around it, and never less than nothing.
fn between(rain: &[f32], wide: usize, across: f32, down: f32) -> f32 {
    let high = rain.len() / wide;
    let (left, top) = (across.floor(), down.floor());
    let at = |x: f32, y: f32| {
        let (x, y) = (x.clamp(0.0, (wide - 1) as f32) as usize, y.clamp(0.0, (high - 1) as f32) as usize);
        rain[y * wide + x]
    };
    let bend = |values: [f32; 4], t: f32| {
        let [a, b, c, d] = values;
        b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
    };
    let near = [-1.0, 0.0, 1.0, 2.0];
    bend(near.map(|y| bend(near.map(|x| at(left + x, top + y)), across - left)), down - top).max(0.0)
}

// So big that it has all of the room, with the town in the middle.
fn covers(room: Bounds<Pixels>, shape: f32) -> Bounds<Pixels> {
    let (w, h) = (f32::from(room.size.width), f32::from(room.size.height));
    Bounds::centered_at(room.center(), if w > h * shape { size(px(w), px(w / shape)) } else { size(px(h * shape), px(h)) })
}

// All of the room it gets, with its corners as round as that. `at` is in hours from the first one.
pub fn map(rain: Rc<RefCell<Rain>>, at: f32, inks: Inks, round: Pixels) -> impl IntoElement {
    let at = (at * STEPS).round() / STEPS;
    let map = canvas(
        |_, _, _| {},
        move |room: Bounds<Pixels>, _, window, _| {
            let mut rain = rain.borrow_mut();
            rain.keep(at, inks, window);
            let all = covers(room, rain.shape());
            let (w, h) = (f32::from(all.size.width), f32::from(all.size.height));
            let spot = |x: f32, y: f32| all.origin + point(px(x * w), px(y * h));
            let corners = Corners::all(round);
            window.paint_quad(fill(room, if rain.has_land() { inks.water } else { inks.none }).corner_radii(corners));
            let pictures = [rain.land.as_ref().map(|(_, picture)| picture), rain.shown.as_ref().map(|(.., picture)| picture)];
            for picture in pictures.into_iter().flatten() {
                if let Err(error) = window.paint_image(room, all, corners, picture.clone(), 0, false) {
                    eprintln!("the rain can't be shown: {error}");
                }
            }
            window.with_content_mask(Some(ContentMask { bounds: room }), |window| {
                for line in rain.map.lines.iter().filter(|line| line.points.len() > 1) {
                    let (wide, shows) = match line.of {
                        OutlineOf::Shore => (1.4, 0.5),
                        OutlineOf::Lake => (1.0, 0.4),
                        OutlineOf::Border | OutlineOf::Disputed => (1.1, 0.34),
                        OutlineOf::Province => (1.0, 0.14),
                    };
                    let mut path = PathBuilder::stroke(px(wide));
                    if line.of == OutlineOf::Disputed {
                        path = path.dash_array(&[px(5.0), px(4.0)]);
                    }
                    for (nth, (x, y)) in line.points.iter().enumerate() {
                        if nth == 0 { path.move_to(spot(*x, *y)) } else { path.line_to(spot(*x, *y)) }
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, faint(inks.lines, shows));
                    }
                }
                // The town is in the middle.
                let town = |wide: f32| Bounds::centered_at(spot(0.5, 0.5), size(px(wide), px(wide)));
                window.paint_quad(fill(town(13.0), inks.under).corner_radii(px(6.5)).border_widths(px(2.0)).border_color(inks.town));
                window.paint_quad(fill(town(5.0), inks.town).corner_radii(px(2.5)));
            });
        },
    );
    map.size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rain_goes_smoothly_through_its_points() {
        let rain = [0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        assert_eq!((between(&rain, 4, 1.0, 1.0), between(&rain, 4, 3.0, 0.0)), (4.0, 0.0));
        let half = between(&rain, 4, 1.5, 1.0);
        assert!(half > 1.5 && half < 3.0, "{half}");
        assert!((0..30).all(|x| (0..20).all(|y| between(&rain, 4, x as f32 / 10.0, y as f32 / 10.0) >= 0.0)));
    }

    #[test]
    fn more_rain_is_stronger_and_none_is_nothing() {
        let ink = |r: f32| Rgba { r, g: 0.5, b: 1.0, a: 1.0 };
        let inks = Inks { land: ink(0.0), water: ink(0.1), none: ink(0.0), lines: ink(0.0), light: ink(0.2), heavy: ink(0.9), town: ink(1.0), under: ink(0.0) };
        let shows = |falls: f32| colour(falls, inks).a;
        assert_eq!(shows(0.0), 0.0);
        assert!(shows(0.05) < shows(0.09) && shows(0.09) < shows(1.0) && shows(1.0) < shows(8.0));
        assert_eq!(colour(8.0, inks), colour(80.0, inks));
        // Only heavy rain has the other colour.
        assert!((colour(1.0, inks).r - 0.2).abs() < 0.001 && (colour(3.0, inks).r - 0.9).abs() < 0.001);
    }

    fn line(of: OutlineOf, points: &[Spot]) -> Outline {
        Outline { of, points: points.to_vec() }
    }

    #[test]
    fn the_town_is_on_land_and_the_other_side_of_the_shore_is_water() {
        // The sea is at the left, with an island, and a lake is on the land.
        let shore = line(OutlineOf::Shore, &[(0.3, -0.2), (0.3, 0.5), (0.35, 1.1)]);
        let square = |of, x: f32, y: f32| line(of, &[(x, y), (x + 0.1, y), (x + 0.1, y + 0.1), (x, y + 0.1), (x, y)]);
        let mut lines = vec![shore, square(OutlineOf::Shore, 0.1, 0.1), square(OutlineOf::Lake, 0.7, 0.7)];
        let at = |lines: &[Outline], x: f32, y: f32| land(lines, 100, 100).unwrap()[(y * 100.0) as usize * 100 + (x * 100.0) as usize];
        assert_eq!([(0.05, 0.5), (0.15, 0.15), (0.6, 0.5), (0.75, 0.75), (0.9, 0.9)].map(|(x, y)| at(&lines, x, y)), [0.0, 1.0, 1.0, 0.0, 1.0]);
        // A town that the shore was drawn on the wrong side of: the borders know better.
        lines.push(square(OutlineOf::Shore, 0.45, 0.45));
        lines.push(line(OutlineOf::Border, &(0..30).map(|nth| (0.62, nth as f32 / 30.0)).collect::<Vec<_>>()));
        assert_eq!([(0.05, 0.5), (0.5, 0.5), (0.9, 0.2)].map(|(x, y)| at(&lines, x, y)), [0.0, 0.0, 1.0]);
        // Far from any water it is all land.
        assert!(land(&lines[4..], 10, 10).unwrap().iter().all(|much| (much - 1.0).abs() < 0.001));
        assert!(land(&[], 10, 10).is_none());
    }

    #[test]
    fn the_map_covers_its_room_with_the_town_in_the_middle() {
        let room = |w: f32, h: f32| Bounds::new(point(px(10.0), px(20.0)), size(px(w), px(h)));
        for room in [room(700.0, 300.0), room(300.0, 300.0)] {
            let all = covers(room, 5.0 / 3.0);
            assert_eq!(all.center(), room.center());
            assert!(all.size.width >= room.size.width && all.size.height >= room.size.height);
        }
    }
}
