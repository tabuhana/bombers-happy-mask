// The colours, sizes and small pieces every part of the window shares. Sizes are in the sketch's own unit.

use std::borrow::Cow;
use std::cell::Cell;

use gpui::{
    AssetSource, BoxShadow, Div, FontWeight, Hsla, IntoElement, ParentElement, Pixels, Rgba, SharedString, Styled, Svg, div, point, px,
    relative, rgb, rgba, svg,
};

use crate::theme::{Colours, Font, Sheet, Worn, blend, faint};
pub use crate::theme::ink_on;

pub const WINDOWS_ICONS: &str = "Segoe Fluent Icons";
const MONO: &str = "Cascadia Mono";
// Marks on a picture or on the wallpaper, which no theme colours.
pub const WHITE: u32 = 0xFFFFFF;

const UNIT: f32 = 14.0;
// Its letters are wide, so they are a little smaller.
const MONO_SIZE: f32 = 0.9;

thread_local! {
    static WORN: Cell<Option<Worn>> = const { Cell::new(None) };
}

// What everything after this is drawn in.
pub fn wear(worn: Worn) {
    WORN.set(Some(worn));
}

// Draws something in another theme than what is round it.
pub fn wearing<T>(worn: Worn, draw: impl FnOnce() -> T) -> T {
    let was = WORN.replace(Some(worn));
    let drawn = draw();
    WORN.set(was);
    drawn
}

pub fn worn() -> Worn {
    WORN.get().expect("the window is dressed before it is drawn")
}

pub fn colours() -> Colours {
    worn().colours
}

pub fn sheet() -> Sheet {
    worn().sheet
}

// The corners of a frame, and of what lies that far inside one.
pub fn corners(inside: f32) -> Pixels {
    px((worn().round - inside).max(0.0))
}

// The corners of something small on an app's page.
pub fn small_corners(n: f32) -> Pixels {
    em(n * (worn().round / 12.0).min(1.4))
}

pub fn border() -> f32 {
    worn().border
}

fn font(plain: &'static str) -> &'static str {
    match worn().font {
        Font::Plain => plain,
        Font::Mono => MONO,
    }
}

pub fn sans() -> &'static str {
    font("Segoe UI Variable Text")
}

pub fn display() -> &'static str {
    font("Segoe UI Variable Display")
}

pub fn serif() -> &'static str {
    font("Palatino Linotype")
}

pub fn em(n: f32) -> Pixels {
    px(UNIT * n)
}

pub fn letters(n: f32) -> Pixels {
    em(if worn().font == Font::Mono { n * MONO_SIZE } else { n })
}

pub fn ink(colour: u32) -> Hsla {
    rgb(colour).into()
}

pub fn edge(in_use: bool) -> Rgba {
    let colours = colours();
    if in_use { colours.edge_in_use } else { colours.edge }
}

// One surface for everything that floats: the bar, the widgets and the panes.
pub fn surface(in_use: bool) -> Div {
    let colours = colours();
    div()
        .rounded(corners(0.0))
        .bg(if in_use { colours.item_in_use } else { colours.item })
        .border(px(border()))
        .border_color(edge(in_use))
}

// How far below a thing its shadow can still be seen.
pub const SHADOW_REACHES: f32 = 56.0;

pub fn shadow() -> Vec<BoxShadow> {
    faint_shadow(1.0, false)
}

// What makes a bar float: an edge and a shadow. They fade as it goes outside, onto a ground of the same colour, and
// the bar itself never turns see-through on the way. A bar inside is small, and floats lower.
pub fn floats(in_use: bool, on: Rgba, shows: f32, small: bool) -> Div {
    let colours = colours();
    div()
        .absolute()
        .inset_0()
        .rounded(corners(if small { 5.0 } else { 0.0 }))
        .bg(blend(on, if in_use { colours.item_in_use } else { colours.item }, shows))
        .border(px(if small { border().min(1.0) } else { border() }))
        .border_color(faint(edge(in_use), shows))
        .shadow(faint_shadow(shows, small))
}

fn faint_shadow(shows: f32, small: bool) -> Vec<BoxShadow> {
    let (colour, falls, blurs) = if small { (rgba(0x0C081633), 2.0, 7.0) } else { (rgba(0x0C08164D), 8.0, 24.0) };
    let shows = shows * worn().casts;
    if shows <= 0.0 {
        return Vec::new();
    }
    vec![BoxShadow {
        color: faint(colour, shows).into(),
        offset: point(px(0.0), px(falls)),
        blur_radius: px(blurs),
        spread_radius: px(0.0),
        inset: false,
    }]
}

// The sketch's own curve for everything that moves.
pub fn ease(along: f32) -> f32 {
    1.0 - (1.0 - along.clamp(0.0, 1.0)).powi(5)
}

pub fn mix(from: f32, to: f32, along: f32) -> f32 {
    from + (to - from) * along
}

pub fn row() -> Div {
    div().flex().items_center()
}

pub fn column() -> Div {
    div().flex().flex_col()
}

pub fn icon(name: &'static str, size: f32, colour: impl Into<Hsla>) -> Svg {
    svg().path(name).size(em(size)).flex_none().text_color(colour)
}

pub fn words(text: impl Into<SharedString>, size: f32) -> Div {
    div().text_size(letters(size)).line_height(relative(1.2)).child(text.into())
}

pub fn strong(text: impl Into<SharedString>, size: f32) -> Div {
    words(text, size).font_weight(FontWeight::SEMIBOLD)
}

// One line, cut short with dots when it doesn't fit. It is tall enough for the tails of its letters.
pub fn one_line(text: Div) -> Div {
    text.min_w_0().truncate().line_height(relative(1.5))
}

pub fn dot(size: f32, colour: Rgba) -> impl IntoElement {
    div().size(em(size)).flex_none().rounded_full().bg(colour)
}

pub struct Assets;

macro_rules! pictures {
    ($($name:literal),* $(,)?) => {
        const PICTURES: &[(&str, &[u8])] = &[$(($name, include_bytes!(concat!("../art/", $name, ".svg")))),*];
    };
}

pictures!(
    "note", "food", "rain", "cloud", "sun", "partly", "snow", "smile", "x", "pad", "folder", "pin", "tick",
    "plus", "split", "expand", "shrink", "bomb", "book", "calendar", "undo", "redo", "front", "back", "copy", "trash", "tape", "arrange",
    "type", "print-stripes", "print-dots", "print-checks", "panes", "widgets", "wall", "theme", "picture", "bars-in", "bars-out", "art-poster", "art-lake", "art-flowers", "art-sticker", "wall-dusk", "wall-sea", "wall-meadow", "wall-paper", "wall-plum",
);

pub fn picture(name: &str) -> Option<&'static [u8]> {
    PICTURES.iter().find(|(known, _)| *known == name).map(|(_, bytes)| *bytes)
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        Ok(picture(path).map(Cow::Borrowed))
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
