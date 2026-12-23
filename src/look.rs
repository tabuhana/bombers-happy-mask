// The colours, sizes and small pieces every part of the window shares. Sizes are in the sketch's own unit.

use std::borrow::Cow;

use gpui::{
    AssetSource, BoxShadow, Div, FontWeight, Hsla, IntoElement, ParentElement, Pixels, Rgba, SharedString, Styled, Svg, div, point, px,
    relative, rgb, rgba, svg,
};

pub const SANS: &str = "Segoe UI Variable Text";
pub const DISPLAY: &str = "Segoe UI Variable Display";
pub const SERIF: &str = "Palatino Linotype";
pub const WINDOWS_ICONS: &str = "Segoe Fluent Icons";

pub const PLATE: u32 = 0x19171C;
pub const BAR_INK: u32 = 0xE9E4EE;
pub const BAR_INK_SOFT: u32 = 0xA39DAB;
pub const BAR_HOVER: u32 = 0x332D3C;
pub const BAR_ON: u32 = 0x423A4D;
pub const ACCENT: u32 = 0xF2B36F;
pub const CLOSE: u32 = 0xC8584F;

// One surface for everything that floats: the bar, the widgets and the panes.
pub const FRAME: u32 = 0x231F29;
pub const FRAME_IN_USE: u32 = 0x332D3C;
pub const FRAME_INK: u32 = 0xF4F0F7;
// Where a carried pane would land, and the grip on the line between two panes.
pub const MARKER: u32 = 0xF2B36F4D;
pub const GRIP: u32 = 0xFFF0E4D9;
pub const FRAME_ROUND: f32 = 12.0;
pub const PAPER_ROUND: f32 = 8.0;
// The bars inside, and every key.
pub const KEY_ROUND: f32 = 7.0;
const FRAME_EDGE: u32 = 0xFFF4EC29;
const FRAME_EDGE_IN_USE: u32 = 0xFFE2C46B;

const UNIT: f32 = 14.0;

pub fn em(n: f32) -> Pixels {
    px(UNIT * n)
}

pub fn ink(colour: u32) -> Hsla {
    rgb(colour).into()
}

pub fn edge(in_use: bool) -> Rgba {
    rgba(if in_use { FRAME_EDGE_IN_USE } else { FRAME_EDGE })
}

pub fn surface(in_use: bool) -> Div {
    div()
        .rounded(px(FRAME_ROUND))
        .bg(rgb(if in_use { FRAME_IN_USE } else { FRAME }))
        .border_1()
        .border_color(edge(in_use))
}

// How far below a thing its shadow can still be seen.
pub const SHADOW_REACHES: f32 = 56.0;

pub fn shadow() -> Vec<BoxShadow> {
    faint_shadow(1.0, false)
}

// What makes a bar float: an edge and a shadow. They fade as it goes outside, onto a ground of the same colour, and
// the bar itself never turns see-through on the way. A bar inside is small, and floats lower.
pub fn floats(in_use: bool, on: u32, shows: f32, small: bool) -> Div {
    let (from, to) = (rgb(on), rgb(if in_use { FRAME_IN_USE } else { FRAME }));
    let ground = Rgba { r: mix(from.r, to.r, shows), g: mix(from.g, to.g, shows), b: mix(from.b, to.b, shows), a: 1.0 };
    let edge = edge(in_use);
    div()
        .absolute()
        .inset_0()
        .rounded(px(if small { KEY_ROUND } else { FRAME_ROUND }))
        .bg(ground)
        .border_1()
        .border_color(Rgba { a: edge.a * shows, ..edge })
        .shadow(faint_shadow(shows, small))
}

fn faint_shadow(shows: f32, small: bool) -> Vec<BoxShadow> {
    let (colour, falls, blurs) = if small { (rgba(0x0C081633), 2.0, 7.0) } else { (rgba(0x0C08164D), 8.0, 24.0) };
    vec![BoxShadow {
        color: Rgba { a: colour.a * shows, ..colour }.into(),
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
    div().text_size(em(size)).line_height(relative(1.2)).child(text.into())
}

pub fn strong(text: impl Into<SharedString>, size: f32) -> Div {
    words(text, size).font_weight(FontWeight::SEMIBOLD)
}

// One line, cut short with dots when it doesn't fit. It is tall enough for the tails of its letters.
pub fn one_line(text: Div) -> Div {
    text.min_w_0().truncate().line_height(relative(1.5))
}

pub fn dot(size: f32, colour: u32) -> impl IntoElement {
    div().size(em(size)).flex_none().rounded_full().bg(rgb(colour))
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
    "type", "print-stripes", "print-dots", "print-checks", "panes", "widgets", "wall", "picture", "bars-in", "bars-out", "art-poster", "art-lake", "art-flowers", "art-sticker", "wall-dusk", "wall-sea", "wall-meadow", "wall-paper", "wall-plum",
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
