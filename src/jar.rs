// The jar of a month: every mood that was felt is a marble in it. It is one drawing at every size, in layers, with the theme's
// colours put in. Only the marbles keep colours of their own, which are the user's.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{AnyElement, Bounds, Corners, DevicePixels, Div, RenderImage, Rgba, SvgRenderer, SvgSize, Window, canvas, div, img, point, px, size};
use jiff::civil::Date;

use crate::look::{em, mix, sheet};
use crate::theme::{Sheet, blend, faint, light};

const BEHIND: &str = include_str!("../art/jar-behind.svg");
const FRONT: &str = include_str!("../art/jar-front.svg");
const CORK: &str = include_str!("../art/jar-cork.svg");
const LABEL: &str = include_str!("../art/jar-label.svg");
const MARBLE: &str = include_str!("../art/jar-marble.svg");

// The drawing's own units.
const WIDE: f32 = 120.0;
const HIGH: f32 = 176.0;
const ABOVE: f32 = 4.0;
const ROUND: f32 = 7.4;
const LEFT: f32 = 14.5;
const RIGHT: f32 = 105.5;
const FLOOR: f32 = 157.0;
const SHOULDER: f32 = 50.0;
// Where a marble comes from.
const NECK: (f32, f32) = (60.0, 44.0);
const TRIES: usize = 40;

// How long one falls and settles, and how long after it the next one does.
pub const FALLS: f32 = 900.0;
pub const APART: f32 = 170.0;

// A picture nobody drew for so many frames goes.
const KEPT_FOR: u64 = 240;

// How high it is for how wide it is.
pub const SHAPE: f32 = HIGH / WIDE;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Lies {
    x: f32,
    y: f32,
    // Above the shoulder there is no room for it.
    shows: bool,
}

// The same numbers every time for the same month.
fn dice(seed: u32) -> impl FnMut() -> f64 {
    let mut is = seed;
    move || {
        is = is.wrapping_add(0x6D2B_79F5);
        let mut n = is;
        n = (n ^ (n >> 15)).wrapping_mul(n | 1);
        n ^= n.wrapping_add((n ^ (n >> 7)).wrapping_mul(n | 61));
        f64::from(n ^ (n >> 14)) / 4_294_967_296.0
    }
}

// Each one tries some places across the floor, falls straight down there, and keeps the lowest. So the ones that are there never move
// when another one comes.
fn lie(many: usize, seed: u32) -> Vec<Lies> {
    let mut dice = dice(seed);
    let mut all: Vec<Lies> = Vec::with_capacity(many);
    for _ in 0..many {
        let mut lowest = Lies { x: 0.0, y: f32::MIN, shows: false };
        for _ in 0..TRIES {
            let x = LEFT + ROUND + dice() as f32 * (RIGHT - LEFT - 2.0 * ROUND);
            let rests = all.iter().filter_map(|other| {
                let apart = (other.x - x).abs();
                (apart < 2.0 * ROUND).then(|| other.y - ((2.0 * ROUND).powi(2) - apart * apart).sqrt())
            });
            let y = rests.fold(FLOOR - ROUND, f32::min);
            if y > lowest.y {
                lowest = Lies { x, y, shows: false };
            }
        }
        all.push(Lies { shows: lowest.y >= SHOULDER + ROUND, ..lowest });
    }
    all
}

fn seed(month: Date) -> u32 {
    (month.month() as u32 - 1) * 31 + month.year() as u32
}

// How far it still is from its place, and how it is squashed: across, down, wide, high. Nothing while it waits for the one before it.
fn falling(since: f32) -> Option<(f32, f32, f32, f32)> {
    let along = since / FALLS;
    let between = |from: f32, to: f32| ((along - from) / (to - from)).clamp(0.0, 1.0);
    match along {
        ..0.0 => None,
        ..0.08 => {
            let big = mix(0.5, 1.0, between(0.0, 0.08));
            Some((1.0, 1.0, big, big))
        }
        ..0.6 => {
            let fell = between(0.08, 0.6);
            let lands = ((fell - 0.875) * 8.0).max(0.0);
            Some(((1.0 - fell) * 0.92, 1.0 - fell * fell, mix(1.0, 1.12, lands), mix(1.0, 0.84, lands)))
        }
        ..0.75 => {
            let up = between(0.6, 0.75);
            Some((0.0, 0.02 * up, mix(1.12, 0.96, up), mix(0.84, 1.05, up)))
        }
        ..1.0 => {
            let down = between(0.75, 1.0);
            Some((0.0, 0.02 * (1.0 - down), mix(0.96, 1.0, down), mix(1.05, 1.0, down)))
        }
        _ => Some((0.0, 0.0, 1.0, 1.0)),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marble {
    pub colour: u32,
    // So many milliseconds ago it was dropped. Below nothing it still waits.
    pub falls: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Layer {
    Behind,
    Front,
    Cork,
    Label(&'static str),
    Marble(u32),
}

// Everything a layer is drawn from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    layer: Layer,
    wide: u32,
    colours: [u32; 7],
}

pub struct Jars {
    renderer: SvgRenderer,
    scale: f32,
    frame: u64,
    kept: RefCell<HashMap<Key, (Arc<RenderImage>, u64)>>,
    lies: RefCell<HashMap<(u32, usize), Rc<Vec<Lies>>>>,
}

fn of(colour: Rgba) -> u32 {
    let part = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u32;
    part(colour.r) << 24 | part(colour.g) << 16 | part(colour.b) << 8 | part(colour.a)
}

// The colours of a layer, as the drawing names them.
fn colours_of(layer: Layer, sheet: &Sheet) -> Vec<(&'static str, String)> {
    let is_light = light(sheet.top) > 0.5;
    let pick = |bright: f32, dark: f32| if is_light { bright } else { dark };
    let colour = |colour: Rgba| format!("#{:08x}", of(colour));
    let much = |much: f32| much.to_string();
    let glass = if is_light { blend(sheet.top, sheet.blue, 0.07) } else { blend(sheet.top, sheet.ink, 0.05) };
    let line = colour(faint(sheet.ink, pick(0.30, 0.34)));
    match layer {
        Layer::Behind => vec![("shadow", colour(faint(sheet.ink, pick(0.12, 0.28)))), ("glass", colour(glass)), ("glass_opacity", much(pick(0.8, 0.9)))],
        Layer::Front => vec![
            ("sheen", much(pick(0.10, 0.05))),
            ("line", line),
            ("light_a", much(pick(0.75, 0.32))),
            ("light_b", much(pick(0.60, 0.24))),
            ("light_c", much(pick(0.50, 0.18))),
            ("light_d", much(pick(0.70, 0.28))),
            ("light_e", much(pick(0.45, 0.16))),
            ("light_f", much(pick(0.60, 0.22))),
            ("glass", colour(glass)),
        ],
        Layer::Cork => vec![
            ("cork_top", colour(blend(sheet.orange, sheet.top, pick(0.20, 0.05)))),
            ("cork_foot", colour(blend(sheet.orange, sheet.ink, pick(0.28, 0.12)))),
            ("cork_lid", colour(blend(sheet.orange, sheet.top, pick(0.38, 0.20)))),
            ("cork_pits", colour(blend(sheet.orange, sheet.ink, pick(0.40, 0.30)))),
        ],
        Layer::Label(name) => vec![("soft", colour(sheet.soft)), ("card", colour(sheet.card)), ("edge", colour(sheet.edge)), ("ink", colour(sheet.ink)), ("name", name.into())],
        Layer::Marble(is) => {
            let is = gpui::rgb(is);
            vec![("mood", colour(is)), ("mood_lit", colour(blend(is, gpui::rgb(0xFFFFFF), 0.42))), ("mood_deep", colour(blend(is, gpui::rgb(0x000000), 0.36)))]
        }
    }
}

fn drawing_of(layer: Layer, sheet: &Sheet) -> String {
    let drawn = match layer {
        Layer::Behind => BEHIND,
        Layer::Front => FRONT,
        Layer::Cork => CORK,
        Layer::Label(_) => LABEL,
        Layer::Marble(_) => MARBLE,
    };
    colours_of(layer, sheet).into_iter().fold(drawn.to_owned(), |drawn, (name, is)| drawn.replace(&format!("{{{{{name}}}}}"), &is))
}

impl Jars {
    pub fn new(renderer: SvgRenderer) -> Jars {
        Jars { renderer, scale: 1.0, frame: 0, kept: RefCell::default(), lies: RefCell::default() }
    }

    // Before each frame.
    pub fn begin(&mut self, window: &mut Window) {
        self.scale = window.scale_factor();
        self.frame += 1;
        let frame = self.frame;
        self.kept.get_mut().retain(|_, (picture, used)| {
            let stays = frame - *used < KEPT_FOR;
            if !stays {
                let _ = window.drop_image(picture.clone());
            }
            stays
        });
    }

    fn layer(&self, layer: Layer, wide: f32) -> Option<Arc<RenderImage>> {
        let sheet = sheet();
        let wide = (wide * self.scale).round().max(1.0) as u32;
        // A marble is the same in every theme.
        let colours = match layer {
            Layer::Marble(_) => [0; 7],
            _ => [sheet.top, sheet.ink, sheet.blue, sheet.orange, sheet.card, sheet.soft, sheet.edge].map(of),
        };
        let key = Key { layer, wide, colours };
        if let Some((picture, used)) = self.kept.borrow_mut().get_mut(&key) {
            *used = self.frame;
            return Some(picture.clone());
        }
        let shape = if matches!(layer, Layer::Marble(_)) { 1.0 } else { SHAPE };
        // Exactly that: fitted to its own shape it would lose the last line of dots.
        let fits = SvgSize::ExactSize(size(DevicePixels(wide as i32), DevicePixels((wide as f32 * shape).ceil() as i32)));
        let drawn = self.renderer.parse_svg(drawing_of(layer, &sheet).as_bytes()).and_then(|drawing| self.renderer.render_parsed(&drawing, fits));
        let picture = drawn.inspect_err(|error| eprintln!("the {layer:?} of a jar can't be drawn: {error}")).ok()?;
        self.kept.borrow_mut().insert(key, (picture.clone(), self.frame));
        Some(picture)
    }

    fn lies(&self, month: Date, many: usize) -> Rc<Vec<Lies>> {
        self.lies.borrow_mut().entry((seed(month), many)).or_insert_with(|| Rc::new(lie(many, seed(month)))).clone()
    }

    // `wide` as all sizes are, in the letters of the page. The name hangs on it.
    pub fn draw(&self, wide: f32, month: Date, marbles: &[Marble], name: Option<&'static str>) -> Div {
        let wide = f32::from(em(wide));
        let whole = |picture: Option<Arc<RenderImage>>| picture.map(|picture| (picture, (0.0, -ABOVE, WIDE, HIGH)));
        let lies = self.lies(month, marbles.len());
        let inside = marbles.iter().zip(lies.iter()).filter(|(_, lies)| lies.shows).filter_map(|(marble, lies)| {
            let (across, down, w, h) = falling(marble.falls.unwrap_or(FALLS))?;
            let picture = self.layer(Layer::Marble(marble.colour), wide * 2.0 * ROUND / WIDE)?;
            let (x, foot) = (lies.x + (NECK.0 - lies.x) * across, lies.y + ROUND + (NECK.1 - lies.y) * down);
            let (w, h) = (2.0 * ROUND * w, 2.0 * ROUND * h);
            Some((picture, (x - w / 2.0, foot - h, w, h)))
        });
        let mut all: Vec<_> = whole(self.layer(Layer::Behind, wide)).into_iter().chain(inside).collect();
        all.extend(whole(self.layer(Layer::Front, wide)));
        all.extend(whole(self.layer(Layer::Cork, wide)));
        all.extend(name.and_then(|name| whole(self.layer(Layer::Label(name), wide))));
        div().flex_none().w(px(wide)).h(px(wide * SHAPE)).child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let unit = f32::from(bounds.size.width) / WIDE;
                    for (picture, (x, y, w, h)) in all {
                        let at = Bounds::new(bounds.origin + point(px(x * unit), px((y + ABOVE) * unit)), size(px(w * unit), px(h * unit)));
                        if let Err(error) = window.paint_image(at, at, Corners::default(), picture, 0, false) {
                            eprintln!("a jar can't be drawn: {error}");
                        }
                    }
                },
            )
            .size_full(),
        )
    }

    // One by itself. A picked one has a ring round it.
    pub fn marble(&self, colour: u32, across: f32, is_picked: bool) -> AnyElement {
        let across = em(across);
        let big = if is_picked { across * 0.76 } else { across * 0.92 };
        let shown = self.layer(Layer::Marble(colour), big.into());
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(across)
            .when(is_picked, |marble| marble.rounded_full().border(across * 0.06).border_color(sheet().ink))
            .children(shown.map(|picture| img(picture).size(big)))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn a_new_marble_leaves_the_others_where_they_are() {
        let month = seed(date(2026, 12, 25));
        assert_eq!(month, 11 * 31 + 2026);
        let (some, more) = (lie(27, month), lie(28, month));
        assert_eq!(some[..], more[..27]);
        // None lies in another, and all of them are in the jar.
        for (nth, one) in more.iter().enumerate() {
            assert!(one.x >= LEFT + ROUND && one.x <= RIGHT - ROUND && one.y <= FLOOR - ROUND);
            assert!(more[..nth].iter().all(|other| (one.x - other.x).hypot(one.y - other.y) >= 2.0 * ROUND - 0.01));
        }
        assert!(lie(200, month).iter().any(|lies| !lies.shows));
    }

    #[test]
    fn a_marble_ends_where_it_lies() {
        assert_eq!(falling(-1.0), None);
        assert_eq!(falling(FALLS), Some((0.0, 0.0, 1.0, 1.0)));
        let downs: Vec<f32> = (0..=54).map(|step| falling(step as f32 * 10.0).unwrap().1).collect();
        assert!(downs.windows(2).all(|two| two[1] <= two[0]));
    }

    #[test]
    fn every_colour_of_the_drawing_is_put_in() {
        let sheet = crate::theme::Theme::first().palette.sheet(crate::theme::Made::default());
        for layer in [Layer::Behind, Layer::Front, Layer::Cork, Layer::Label("May"), Layer::Marble(0xF6C445)] {
            assert!(!drawing_of(layer, &sheet).contains("{{"), "{layer:?}");
        }
    }
}
