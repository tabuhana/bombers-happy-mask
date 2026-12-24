use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba, StatefulInteractiveElement,
    Styled, div, prelude::FluentBuilder, px, relative,
};

use super::Said;
use crate::desk::Desk;
use crate::look::{column, corners, display, dot, em, ink_on, row, sheet, small_corners, strong, words};

const TODAY: usize = 23;
const LETTERS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    Great,
    Good,
    Okay,
    Low,
    Rough,
}

use Mood::*;

const MOODS: [Mood; 5] = [Great, Good, Okay, Low, Rough];
// The first of December to yesterday. Today's is what the user picked.
const DECEMBER: [Mood; TODAY - 1] = [
    Good, Okay, Good, Great, Good, Okay, Low, Okay, Good, Good, Great, Good, Okay, Rough, Low, Okay, Good, Good, Great,
    Great, Good, Okay,
];

impl Mood {
    fn name(self) -> &'static str {
        match self {
            Great => "Great",
            Good => "Good",
            Okay => "Okay",
            Low => "Low",
            Rough => "Rough",
        }
    }

    fn colour(self) -> Rgba {
        let sheet = sheet();
        match self {
            Great => sheet.yellow,
            Good => sheet.green,
            Okay => sheet.blue,
            Low => sheet.magenta,
            Rough => sheet.red,
        }
    }
}

fn mood_of(day: usize, said: &Said) -> Option<Mood> {
    if day == TODAY { Some(said.mood) } else { DECEMBER.get(day - 1).copied() }
}

// A ring round today's day, with a little air between.
fn ring(round: gpui::Pixels) -> Div {
    div().absolute().top(px(-4.0)).left(px(-4.0)).right(px(-4.0)).bottom(px(-4.0)).rounded(round).border_2().border_color(sheet().mark)
}

fn month(w: f32, h: f32, said: &Said) -> Div {
    const BETWEEN: f32 = 5.6;
    let cell = ((w.min(420.0).min((h - 119.0) * 1.08) - BETWEEN * 6.0) / 7.0).max(18.0);
    // December 2026 starts on a Tuesday.
    let square = |day: usize| {
        if !(1..=31).contains(&day) {
            return div().size(px(cell)).flex_none();
        }
        let colour = mood_of(day, said).map_or(sheet().tint, Mood::colour);
        row()
            .relative()
            .justify_center()
            .size(px(cell))
            .flex_none()
            .rounded(small_corners(0.45))
            .bg(colour)
            .text_color(if day <= TODAY { ink_on(colour) } else { sheet().soft })
            .font_weight(FontWeight::MEDIUM)
            .child(words(day.to_string(), 0.82))
            .when(day == TODAY, |square| square.child(ring(corners(2.0))))
    };
    column()
        .gap(px(BETWEEN))
        .child(strong("December", 1.5).font_family(display()).mb(em(0.6)))
        .child(row().gap(px(BETWEEN)).children(
            LETTERS.map(|letter| strong(letter, 0.76).w(px(cell)).flex_none().text_center().text_color(sheet().soft)),
        ))
        .children((0..5).map(|week| row().gap(px(BETWEEN)).children((0..7).map(|day| square(week * 7 + day)))))
}

fn pick(pane: u32, said: &Said, cx: &mut Context<Desk>) -> Div {
    div().flex().gap(em(0.45)).children(MOODS.map(|mood| {
        let on = said.mood == mood;
        column()
            .id(("mood", (pane as usize) << 8 | mood as usize))
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(em(0.35))
            .pt(em(0.6))
            .pb(em(0.5))
            .rounded(small_corners(0.7))
            .border_2()
            .border_color(if on { sheet().mark } else { sheet().tint })
            .bg(if on { sheet().card } else { sheet().tint })
            .cursor_pointer()
            .child(dot(1.35, mood.colour()))
            .child(words(mood.name(), 0.82))
            .on_click(cx.listener(move |desk, _, _, cx| {
                desk.said.mood = mood;
                cx.notify();
            }))
    }))
}

fn count(said: &Said) -> Div {
    let counts = MOODS.map(|mood| {
        let days = (1..=TODAY).filter(|day| mood_of(*day, said) == Some(mood)).count();
        (mood, days)
    });
    let most = counts.iter().map(|(_, days)| *days).max().unwrap_or(1).max(1) as f32;
    column().gap(em(0.45)).children(counts.map(|(mood, days)| {
        row()
            .gap(em(0.6))
            .child(words(mood.name(), 0.86).w(em(3.6)).flex_none())
            .child(div().flex_1().child(
                div().h(em(0.45)).rounded_full().bg(mood.colour()).w(relative(days as f32 / most)),
            ))
            .child(words(days.to_string(), 0.86).w(em(1.4)).flex_none())
    }))
}

pub fn full(pane: u32, w: f32, h: f32, said: &Said, cx: &mut Context<Desk>) -> AnyElement {
    // What today takes when it goes under the month.
    const UNDER: f32 = 172.0;
    // Too low for today to go under the month.
    let low = h < 420.0;
    let narrow = w < if low { 480.0 } else { 616.0 };
    let inside = w - 50.0;
    let calendar = match (narrow, low) {
        (true, false) => month(inside, h - UNDER, said),
        (true, true) => month(inside, h, said),
        (false, _) => month((inside - 22.0) * 0.55, h, said),
    };
    let today = column()
        .flex_1()
        .min_w_0()
        .gap(em(0.9))
        .child(strong("Today", 1.05))
        .child(pick(pane, said, cx))
        .child(
            div()
                .px(em(1.0))
                .py(em(0.9))
                .rounded(small_corners(0.8))
                .border_1()
                .border_color(sheet().edge)
                .bg(sheet().card)
                .line_height(relative(1.55))
                .child("Wrapped everything with Sam, then a long walk in the rain. Cosy evening."),
        )
        .when(!narrow && !low, |today| today.child(count(said)));
    div()
        .flex()
        .px(em(1.8))
        .py(em(1.6))
        .gap(em(1.6))
        .map(|page| if narrow { page.flex_col() } else { page })
        .child(calendar.flex_none())
        .when(!(narrow && low), |page| page.child(today))
        .into_any_element()
}

pub fn face(said: &Said) -> AnyElement {
    let week = LETTERS.iter().enumerate().map(|(at, letter)| {
        let day = 21 + at;
        column()
            .items_center()
            .gap(em(0.3))
            .child(
                div()
                    .relative()
                    .size(em(1.18))
                    .rounded_full()
                    .bg(mood_of(day, said).map_or(sheet().tint, Mood::colour))
                    .when(day == TODAY, |dot| dot.child(ring(px(99.0)))),
            )
            .child(words(*letter, 0.76).text_color(sheet().soft))
    });
    column()
        .size_full()
        .px(em(1.0))
        .justify_center()
        .gap(em(0.7))
        .child(strong("This week", 0.95))
        .child(row().justify_between().children(week))
        .into_any_element()
}
