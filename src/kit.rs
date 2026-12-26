// The small things the parts' pages are made of, as they were drawn for all of them. They have the colours of the page they are on.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{AnyElement, App, Bounds, BoxShadow, Div, ElementId, Entity, Pixels, Rgba, ScrollHandle, SharedString, Stateful, canvas, div, point, px, relative};

use bombers_shared::Colour;

use crate::field::{self, Field};
use crate::look::*;
use crate::theme::{blend, faint};
use crate::tree::Rect;

// How round a key, a frame of keys and a card are.
pub const SMALL: f32 = 0.43;
pub const MIDDLE: f32 = 0.57;
pub const CARD: f32 = 0.71;

// Calls with where it was laid out, in the window. It lies under what it is in.
pub fn measured(tell: impl Fn(Rect) + 'static) -> impl IntoElement {
    canvas(move |at: Bounds<Pixels>, _, _| tell(rect(at)), |_, _, _, _| ()).absolute().inset_0()
}

// A column that moves by itself when what opened in it is partly out of sight.
#[derive(Clone, Default)]
pub struct Follows {
    pub column: ScrollHandle,
    since: Rc<Cell<Option<Instant>>>,
}

const FOLLOWS: Duration = Duration::from_millis(700);

impl Follows {
    pub fn opened(&self) {
        self.since.set(Some(Instant::now()));
    }

    // Lies under what opened. A little of the way each frame, until all of it is there or its top is. What was open above it may have
    // closed, so it can be too high as well.
    pub fn sees(&self) -> impl IntoElement + use<> {
        let Follows { column, since } = self.clone();
        let look = move |at: Bounds<Pixels>, window: &mut gpui::Window, _: &mut App| {
            let Some(from) = since.get() else { return };
            let (room, air) = (column.bounds(), px(12.0));
            let too_high = at.top() - air - room.top();
            let under = (at.bottom() + air - room.bottom()).max(px(0.0)).min(too_high);
            let is_there = under.abs() <= px(0.5) || (under < px(0.0) && column.offset().y >= px(0.0)) || at.left() < room.left() || at.right() > room.right();
            if is_there || from.elapsed() > FOLLOWS {
                // What was just opened isn't laid out as tall as it gets in its first frame.
                if from.elapsed() > FOLLOWS / 4 {
                    since.set(None);
                }
            } else {
                let is = column.offset();
                let step = (under.abs() * 0.22).max(px(1.0)).min(under.abs());
                let to = if under < px(0.0) { (is.y + step).min(px(0.0)) } else { is.y - step };
                column.set_offset(point(is.x, to));
            }
            window.request_animation_frame();
        };
        canvas(look, |_, _, _, _| ()).absolute().inset_0()
    }
}

pub fn rect(at: Bounds<Pixels>) -> Rect {
    Rect { x: at.origin.x.into(), y: at.origin.y.into(), w: at.size.width.into(), h: at.size.height.into() }
}

pub fn line_colour(much: f32) -> Rgba {
    faint(sheet().edge, much)
}

pub fn card() -> Div {
    div().rounded(small_corners(CARD)).bg(sheet().card).border(px(border().min(1.0))).border_color(line_colour(0.55))
}

// What comes out over a page: a list, a bar of pens.
pub fn over_page() -> Div {
    let shadow = BoxShadow { color: gpui::rgba(0x00000059).into(), offset: point(px(0.0), em(0.6)), blur_radius: em(1.6), spread_radius: em(-0.5), inset: false };
    div().occlude().rounded(small_corners(CARD)).bg(sheet().card).border(px(border().min(1.0))).border_color(sheet().edge).shadow(vec![shadow])
}

// A square one with only a sign.
pub fn sign_key(id: impl Into<ElementId>, sign: &'static str, wide: f32, big: f32, is_on: bool) -> Stateful<Div> {
    let colours = sheet();
    row()
        .id(id)
        .justify_center()
        .flex_none()
        .size(em(wide))
        .rounded(small_corners(SMALL))
        .cursor_pointer()
        .when(is_on, |key| key.bg(colours.tint_on))
        .when(!is_on, |key| key.hover(|key| key.bg(colours.tint)))
        .child(icon(sign, big, colours.ink))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Weighs {
    // The one that does it.
    Most,
    Plain,
    Little,
}

pub fn key(id: impl Into<ElementId>, sign: Option<&'static str>, name: impl Into<SharedString>, weighs: Weighs) -> Stateful<Div> {
    let colours = sheet();
    let (on, ink, under) = match weighs {
        Weighs::Most => (Some(colours.mark), ink_on(colours.mark), blend(colours.mark, colours.ink, 0.14)),
        Weighs::Plain => (Some(colours.tint), colours.ink, colours.tint_on),
        Weighs::Little => (None, colours.ink, colours.tint),
    };
    row()
        .id(id)
        .justify_center()
        .flex_none()
        .gap(em(0.4))
        .h(em(1.86))
        .px(em(0.79))
        .rounded(small_corners(SMALL))
        .cursor_pointer()
        .text_color(ink)
        .when_some(on, |key, on| key.bg(on))
        .hover(|key| key.bg(under))
        .children(sign.map(|sign| icon(sign, 0.9, ink)))
        .child(strong(name, 0.93).whitespace_nowrap())
}

// One of a few, side by side.
pub fn one_of<T: Copy + PartialEq + 'static>(
    id: &'static str,
    all: &[(T, &'static str)],
    picked: T,
    pick: impl Fn(T) -> Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App)>,
) -> Div {
    let colours = sheet();
    row().flex_none().p(em(0.18)).rounded(small_corners(MIDDLE)).bg(colours.tint).children(all.iter().enumerate().map(|(nth, (one, name))| {
        let is_on = *one == picked;
        row()
            .id((id, nth))
            .h(em(1.72))
            .px(em(0.7))
            .rounded(small_corners(SMALL))
            .cursor_pointer()
            .when(is_on, |key| key.bg(colours.card))
            .text_color(if is_on { colours.ink } else { colours.soft })
            .hover(|key| key.text_color(colours.ink))
            .child(strong(*name, 0.9).whitespace_nowrap())
            .on_click(pick(*one))
    }))
}

// The box of a task.
pub fn tick(is_done: bool, size: f32) -> Div {
    let colours = sheet();
    row()
        .justify_center()
        .flex_none()
        .size(em(1.05 * size))
        .rounded(small_corners(0.22))
        .when(is_done, |tick| tick.bg(colours.mark).child(icon("tick", 0.75 * size, ink_on(colours.mark))))
        .when(!is_done, |tick| tick.border(em(0.1)).border_color(blend(colours.edge, colours.soft, 0.35)))
}

pub fn chip(name: impl Into<SharedString>, hue: Rgba) -> Div {
    let colours = sheet();
    row().flex_none().h(em(1.52)).px(em(0.52)).rounded(small_corners(SMALL)).bg(blend(colours.top, hue, 0.22)).text_color(colours.ink).child(strong(name, 0.95).whitespace_nowrap())
}

pub fn emoji(sign: impl Into<SharedString>, size: f32) -> Div {
    div().flex_none().font_family("Segoe UI Emoji").text_size(em(size)).line_height(relative(1.15)).child(sign.into())
}

// A line of its own to type in, or what is in it while it isn't typed in.
pub fn typed_line(field: &Entity<Field>, hint: &'static str, size: f32, is_typed: bool, cx: &App) -> AnyElement {
    let colours = sheet();
    field::line(field, Some(hint), size, colours.soft, is_typed.then_some(colours.ink), cx).into_any_element()
}

// Round a line to type in.
pub fn box_to_type(is_typed: bool) -> Div {
    let colours = sheet();
    row()
        .flex_none()
        .h(em(2.1))
        .px(em(0.65))
        .rounded(small_corners(SMALL))
        .bg(colours.top)
        .border(px(if is_typed { 1.5 } else { 1.0 }))
        .border_color(if is_typed { colours.mark } else { line_colour(0.9) })
}

// The hue a word always has.
pub fn hue_of(word: &str) -> Rgba {
    let colours = sheet();
    let all = [colours.green, colours.yellow, colours.blue, colours.magenta, colours.orange, colours.red];
    let sum = word.to_lowercase().bytes().fold(7_u32, |sum, byte| sum.wrapping_mul(31).wrapping_add(byte.into()));
    all[sum as usize % all.len()]
}

// What the user picked is kept as one of these, and drawn as what the theme has for it. Any other colour stays as it is.
pub const HUES: [u32; 6] = [0xE24B4B, 0xFF8A3D, 0xF6C445, 0x5B9E5B, 0x5C79C7, 0xC065B0];

// The hue of something, or without one the hue its name always has.
pub fn hue(colour: Option<Colour>, name: &str) -> Rgba {
    let Some(Colour(colour)) = colour else { return hue_of(name) };
    HUES.iter().position(|hue| *hue == colour).map_or_else(|| gpui::rgb(colour), |nth| hues()[nth])
}

// All six to pick from. Without one picked it is the one the name has.
pub fn pick_hue(id: &'static str, picked: Rgba, size: f32, pick: impl Fn(Colour) -> Box<dyn Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App)>) -> Div {
    let ink = sheet().ink;
    row().gap(em(0.2)).children(HUES.iter().zip(hues()).enumerate().map(|(nth, (kept, hue))| {
        row()
            .id((id, nth))
            .justify_center()
            .size(em(size + 0.54))
            .rounded_full()
            .cursor_pointer()
            .border(em(0.13))
            .border_color(faint(ink, if hue == picked { 1.0 } else { 0.0 }))
            .hover(|ring| ring.border_color(faint(ink, if hue == picked { 1.0 } else { 0.4 })))
            .child(div().size(em(size)).rounded_full().bg(hue))
            .on_click(pick(Colour(*kept)))
    }))
}

// Without what nobody needs behind the point.
pub fn number(is: f64) -> String {
    let said = format!("{is:.2}");
    said.trim_end_matches('0').trim_end_matches('.').to_owned()
}

// What says something about a spot of a chart. It hangs over it, and stays within what is that wide.
pub fn peek((x, y): (f32, f32), wide: f32, card: Div) -> Div {
    let room = f32::from(em(24.0));
    let edge = f32::from(em(5.5)).min(wide / 2.0);
    let middle = x.clamp(edge, wide - edge);
    div()
        .absolute()
        .left(px(middle - room / 2.0))
        .top(px(y))
        .w(px(room))
        .h_0()
        .child(row().absolute().bottom(em(0.5)).left_0().right_0().justify_center().child(over_page().flex().flex_col().py(em(0.42)).px(em(0.65)).child(card)))
}

// Six in the order they are offered everywhere.
pub fn hues() -> [Rgba; 6] {
    let colours = sheet();
    [colours.red, colours.orange, colours.yellow, colours.green, colours.blue, colours.magenta]
}

// To the day, month or year before or after.
pub fn step(id: &'static str, is_forward: bool, can: bool) -> Stateful<Div> {
    let colours = sheet();
    row()
        .id(id)
        .justify_center()
        .flex_none()
        .size(em(1.9))
        .rounded(small_corners(SMALL))
        .when_else(can, |key| key.cursor_pointer().hover(|key| key.bg(colours.tint)), |key| key.opacity(0.35))
        .child(icon(if is_forward { "chevron" } else { "back-one" }, 1.0, colours.ink))
}
