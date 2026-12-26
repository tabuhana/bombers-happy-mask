// The colours, sizes and small pieces every part of the window shares. Sizes are in the sketch's own unit.

use std::borrow::Cow;
use std::cell::Cell;
use std::time::{Duration, Instant};

use gpui::{
    AssetSource, BoxShadow, Div, FontWeight, Hsla, IntoElement, ParentElement, Pixels, Rgba, SharedString, Styled, Svg, div, point, px,
    relative, rgb, rgba, svg,
};

use gpui_renderer_d3d11::{Glass, shadow_of_glass};

use crate::theme::{Colours, Font, Sheet, Worn, blend, faint};
pub use crate::theme::ink_on;

pub const WINDOWS_ICONS: &str = "Segoe Fluent Icons";
pub const MONO: &str = "Cascadia Mono";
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

// The corners of what lies that far outside a frame. A frame that is hardly round has hardly rounder things round it.
pub fn around(outside: f32) -> Pixels {
    let round = worn().round;
    px(round + outside * (round / 8.0).min(1.0))
}

// The corners of what is in a frame: the paper, and then what lies that far inside it.
pub fn paper_corners(inside: f32) -> Pixels {
    corners(border() + frame_rim() + inside)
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

// How wide a frame is round what is in it. Glass needs some room to be seen.
pub fn frame_rim() -> f32 {
    mix(4.0, 8.0, worn().glass).round()
}

pub fn is_glass() -> bool {
    worn().glass > 0.0
}

// Glass of a colour. The less of it there is, the more of its own colour it has: with none at all it is solid.
pub fn glass(on: Rgba, round: Pixels) -> Glass {
    let Worn { glass, frost, reads: (darkest, lightest), .. } = worn();
    let held = (glass * 4.0).min(1.0);
    Glass {
        tint: Rgba { a: 1.0 - 0.85 * glass, ..on },
        // What is frosted scatters light instead of bending it.
        bend: glass * (1.0 - frost),
        frost,
        reads: (darkest * held, mix(1.0, lightest, held)),
        round: f32::from(round),
        hole: None,
    }
}

// The glass of a thing, under its border too. It comes first in it, so all the rest is on the glass.
fn lens(on: Rgba, round: Pixels, border: f32, shows: f32) -> Div {
    spread(border).bg(glass(on, round).fill().opacity(shows))
}

// Over all of what it is in, its border too.
fn spread(border: f32) -> Div {
    let out = px(-border);
    div().absolute().top(out).left(out).right(out).bottom(out)
}

// One surface for everything that floats: the bar, the widgets and the panes.
pub fn surface(in_use: bool) -> Div {
    let colours = colours();
    let on = if in_use { colours.item_in_use } else { colours.item };
    let surface = div().rounded(corners(0.0)).border(px(border())).border_color(edge(in_use));
    if is_glass() { surface.child(lens(on, corners(0.0), border(), 1.0)) } else { surface.bg(on) }
}

// A big one full of words and keys. Its glass is frosted enough that what lies under it isn't read along with them.
pub fn panel() -> Div {
    let worn = worn();
    let under = glass(colours().item, corners(0.0));
    let under = Glass { frost: under.frost.max(PANEL_FROST), ..under };
    let panel = div().rounded(corners(0.0)).border(px(worn.border)).border_color(edge(false));
    if is_glass() { panel.child(spread(worn.border).bg(under.fill())) } else { panel.bg(colours().item) }
}

// A surface that can be pressed, under the mouse.
pub fn hovered<T: Styled>(surface: T) -> T {
    let surface = surface.border_color(edge(true));
    if is_glass() { surface } else { surface.bg(colours().item_in_use) }
}

// How far a bar that floats inside is from what it is in, the window's and a frame's.
pub const BAR_LIES: f32 = 4.0;

const PANEL_FROST: f32 = 0.45;

// How far below a thing its shadow can still be seen.
pub const SHADOW_REACHES: f32 = 56.0;

pub fn shadow() -> Vec<BoxShadow> {
    faint_shadow(1.0, false)
}

// What makes a bar float: an edge and a shadow. They fade as it goes outside, onto a ground of the same colour, and
// the bar itself never turns see-through on the way. A bar inside is small, and floats lower.
pub fn floats(in_use: bool, on: Rgba, shows: f32, small: bool) -> Div {
    let colours = colours();
    let item = if in_use { colours.item_in_use } else { colours.item };
    let round = if small { paper_corners(BAR_LIES) } else { around(BAR_LIES) };
    let border = if small { border().min(1.0) } else { border() };
    let bar = div()
        .absolute()
        .inset_0()
        .rounded(round)
        .border(px(border))
        .border_color(faint(edge(in_use), shows))
        .shadow(faint_shadow(shows, small));
    // Outside, a bar of glass is part of the glass it goes onto.
    if is_glass() { bar.child(lens(item, round, border, shows)) } else { bar.bg(blend(on, item, shows)) }
}

fn faint_shadow(shows: f32, small: bool) -> Vec<BoxShadow> {
    let (colour, falls, blurs) = if small { (rgba(0x0C081633), 2.0, 7.0) } else { (rgba(0x0C08164D), 8.0, 24.0) };
    let shows = shows * worn().casts;
    if shows <= 0.0 {
        return Vec::new();
    }
    vec![BoxShadow {
        color: if is_glass() { shadow_of_glass(faint(colour, shows).into(), falls) } else { faint(colour, shows).into() },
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

pub fn share(began: Instant, of: Duration) -> f32 {
    (began.elapsed().as_secs_f32() / of.as_secs_f32()).min(1.0)
}

// Something between there and not there. Turning back halfway carries on from where it was.
pub struct Fade {
    pub on: bool,
    from: f32,
    since: Instant,
    takes: Duration,
}

impl Fade {
    pub fn still(on: bool, takes: Duration) -> Fade {
        let long_ago = Instant::now().checked_sub(takes).unwrap_or_else(Instant::now);
        Fade { on, from: if on { 1.0 } else { 0.0 }, since: long_ago, takes }
    }

    pub fn now(&self) -> f32 {
        let to = if self.on { 1.0 } else { 0.0 };
        self.from + (to - self.from) * ease(share(self.since, self.takes))
    }

    pub fn go(&mut self, on: bool) {
        if self.on != on {
            (self.from, self.since, self.on) = (self.now(), Instant::now(), on);
        }
    }

    pub fn is_moving(&self) -> bool {
        self.since.elapsed() < self.takes
    }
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

// A number or a name that is the first thing to be read.
pub fn big(text: impl Into<SharedString>, size: f32) -> Div {
    strong(text, size).font_family(display())
}

// The same on one line, no taller than it has to be.
pub fn figure(text: impl Into<SharedString>, size: f32) -> Div {
    big(text, size).line_height(relative(1.1)).whitespace_nowrap()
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
    "note", "food", "rain", "cloud", "sun", "partly", "snow", "wind", "time", "smile", "x", "pad", "folder", "pin", "tick",
    "plus", "split", "expand", "shrink", "bomb", "book", "calendar", "undo", "redo", "front", "back", "copy", "trash", "tape", "arrange",
    "type", "print-stripes", "print-dots", "print-checks", "panes", "widgets", "wall", "theme", "picture", "bars-in", "bars-out", "cube", "terminal",
    "sound", "sound-low", "sound-off", "speakers", "search", "dock-apps", "dock-apps-one", "dock-book", "dock-book-page", "dock-book-lines", "dock-book-rings",
    "dock-shell-frame", "dock-shell", "dock-shell-sign", "dock-shell-line", "dock-pad", "dock-pad-cross", "dock-pad-one", "dock-pad-two", "art-poster", "art-lake", "art-flowers", "art-sticker", "wall-dusk", "wall-sea", "wall-meadow", "wall-paper", "wall-plum", "opens", "moon", "partly-night", "fog", "drizzle", "storm", "heat", "drop", "monitor", "music", "play", "pause", "next", "previous",
    "shuffle", "repeat", "repeat-one", "heart", "heart-full",
    "dock-box-left", "dock-box-right", "dock-box-top", "dock-clock-dot", "dock-clock-face", "dock-clock-hands", "dock-clock", "dock-day-days",
    "dock-day-one", "dock-day-top", "dock-day", "dock-days-full", "dock-days-none", "dock-days-some", "dock-disc-arm", "dock-disc-label",
    "dock-disc-lines", "dock-disc", "dock-graph-line", "dock-graph", "dock-jar-lid", "dock-jar-one", "dock-jar-three", "dock-jar-two", "dock-jar",
    "dock-lift-bar", "dock-lift-ends", "dock-lift", "dock-purse-clasp", "dock-purse-coin", "dock-purse-note", "dock-purse", "dock-sky-cloud",
    "dock-sky-drops", "dock-sky-sun", "lock", "trees", "box",
    "minus", "grip", "page", "chevron", "down", "graph", "link", "pen", "brush", "marker", "line", "boxpen", "oval", "fill", "eraser", "tag", "table",
    "lies-left", "lies-middle", "lies-right", "list", "todo", "heading", "callout", "smileadd", "wallet", "dumbbell", "more", "sidebar", "rail", "feather", "jar", "journal", "sliders", "flame", "bell", "bell-off", "bowl", "scale", "trophy", "card", "coins", "piggy", "car", "house", "sunrise", "sunset", "feels", "layers", "together", "apart",
    "arrowup", "arrowdown", "swap", "target", "back-one", "receipt", "bank", "globe", "timer", "stop", "tomato", "skip",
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
