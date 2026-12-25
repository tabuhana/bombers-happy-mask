// The rain around the town as a map: the shores, lakes and borders, and the rain over them at any moment of the day to come.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use bombers_shared::see::{OutlineOf, WeatherMap};
use gpui::prelude::*;
use gpui::{Bounds, Corners, PathBuilder, Pixels, RenderImage, Rgba, canvas, fill, point, px, size};
use image::{Frame, RgbaImage};

use crate::theme::{blend, faint};

// Dots of the picture from one point to the next. The screen makes the rest of it smooth.
const DOTS: usize = 8;
// So many pictures from one hour to the next.
const STEPS: f32 = 12.0;
// In millimetres an hour: less isn't shown, and more is no stronger.
const FROM: f32 = 0.08;
const MOST: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inks {
    pub land: Rgba,
    pub lines: Rgba,
    pub light: Rgba,
    pub heavy: Rgba,
    pub town: Rgba,
}

pub struct Rain {
    map: WeatherMap,
    // The picture that is shown, and of which moment and in which colours.
    shown: Option<(f32, Inks, Arc<RenderImage>)>,
}

impl Rain {
    pub fn new(map: WeatherMap) -> Rain {
        Rain { map, shown: None }
    }

    pub fn is_of(&self, map: &WeatherMap) -> bool {
        self.map == *map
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
        let picture = RgbaImage::from_fn(((wide - 1) * DOTS) as u32, ((high - 1) * DOTS) as u32, |x, y| {
            let place = |dot: u32| (dot as f32 + 0.5) / DOTS as f32;
            let colour = colour(self.falls(at, place(x), place(y)), inks);
            // GPUI takes blue first.
            image::Rgba([colour.b, colour.g, colour.r, colour.a].map(|part| (part * 255.0).round() as u8))
        });
        Some(Arc::new(RenderImage::new(vec![Frame::new(picture)])))
    }
}

// Light rain can still be told from none, and twice as much isn't twice as strong.
fn colour(falls: f32, inks: Inks) -> Rgba {
    if falls <= FROM {
        // It fades into nothing in the colour it had, so no edge shows.
        return faint(inks.light, 0.35 * (falls / FROM).max(0.0).powi(2));
    }
    let much = ((falls / FROM).ln() / (MOST / FROM).ln()).min(1.0);
    faint(blend(inks.light, inks.heavy, much), 0.35 + 0.55 * much)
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

// All of the room it gets. `at` is in hours from the first one.
pub fn map(rain: Rc<RefCell<Rain>>, at: f32, inks: Inks) -> impl IntoElement {
    let at = (at * STEPS).round() / STEPS;
    let map = canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let mut rain = rain.borrow_mut();
            if rain.shown.as_ref().is_none_or(|(was, colours, _)| (*was, *colours) != (at, inks)) {
                let new = rain.picture(at, inks);
                let old = std::mem::replace(&mut rain.shown, new.map(|picture| (at, inks, picture)));
                if let Some((.., old)) = old
                    && let Err(error) = window.drop_image(old)
                {
                    eprintln!("an old rain map stays: {error}");
                }
            }
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let spot = |x: f32, y: f32| bounds.origin + point(px(x * w), px(y * h));
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                window.paint_quad(fill(bounds, inks.land));
                for line in rain.map.lines.iter().filter(|line| line.points.len() > 1) {
                    let (wide, shows) = match line.of {
                        OutlineOf::Shore => (1.6, 1.0),
                        OutlineOf::Lake => (1.0, 0.8),
                        OutlineOf::Border | OutlineOf::Disputed => (1.2, 0.8),
                        OutlineOf::Province => (1.0, 0.35),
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
                if let Some((.., picture)) = &rain.shown
                    && let Err(error) = window.paint_image(bounds, bounds, Corners::default(), picture.clone(), 0, false)
                {
                    eprintln!("the rain can't be shown: {error}");
                }
                // The town is in the middle.
                let town = |wide: f32| Bounds::centered_at(spot(0.5, 0.5), size(px(wide), px(wide)));
                window.paint_quad(fill(town(11.0), inks.land).corner_radii(px(5.5)));
                window.paint_quad(fill(town(7.0), inks.town).corner_radii(px(3.5)));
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
        let inks = Inks { land: ink(0.0), lines: ink(0.0), light: ink(0.2), heavy: ink(0.9), town: ink(1.0) };
        let shows = |falls: f32| colour(falls, inks).a;
        assert_eq!(shows(0.0), 0.0);
        assert!(shows(0.05) < shows(0.09) && shows(0.09) < shows(1.0) && shows(1.0) < shows(8.0));
        assert_eq!(colour(8.0, inks), colour(80.0, inks));
    }
}
