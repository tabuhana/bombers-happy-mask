use gpui::{AnyElement, Div, IntoElement, ParentElement, Styled, div, prelude::FluentBuilder, relative};

use crate::look::{column, display, em, one_line, row, sheet, small_corners, strong, words};
use crate::theme::blend;

const TODAY: usize = 2;

const WEEK: [(&str, &str, [&str; 3]); 7] = [
    ("Mon", "21 Dec", ["Oats and pear", "Miso soup, rice", "Roast squash salad"]),
    ("Tue", "22 Dec", ["Yoghurt, granola", "Squash salad wrap", "Chicken katsu curry"]),
    ("Wed", "23 Dec", ["Eggs on toast", "Leftover katsu", "Tomato and basil pasta"]),
    ("Thu", "24 Dec", ["Oats and pear", "Lentil soup", "Christmas Eve fish tacos"]),
    ("Fri", "25 Dec", ["Cinnamon rolls", "Lunch at Mum’s", ""]),
    ("Sat", "26 Dec", ["Leftover rolls", "Turkey sandwiches", "Pho, out"]),
    ("Sun", "27 Dec", ["Banana pancakes", "Market lunch", "Pizza night"]),
];
const MEALS: [&str; 3] = ["Breakfast", "Lunch", "Dinner"];

fn meal(what: &'static str, today: bool) -> Div {
    let sheet = sheet();
    words(what, 0.86)
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .line_height(relative(1.3))
        .px(em(0.55))
        .py(em(0.5))
        .rounded(small_corners(0.52))
        .border_1()
        .border_color(if today { blend(sheet.tint_on, sheet.mark, 0.4) } else { sheet.edge })
        .when(what.is_empty(), |cell| cell.border_dashed())
        .when(!what.is_empty(), |cell| cell.bg(if today { sheet.tint_on } else { sheet.card }))
}

pub fn full(w: f32) -> AnyElement {
    let sheet = sheet();
    // A narrow pane keeps today and the days next to it.
    let reach = if w < 420.0 { 0 } else if w < 728.0 { 1 } else { WEEK.len() };
    let days = || WEEK.iter().enumerate().filter(move |(at, _)| at.abs_diff(TODAY) <= reach);
    let label = || div().w(em(if reach == 0 { 5.2 } else { 6.0 })).flex_none();
    let heads = days().map(|(at, (day, date, _))| {
        column()
            .flex_1()
            .min_w_0()
            .px(em(0.45))
            .pt(em(0.3))
            .pb(em(0.4))
            .when(at == TODAY, |head| head.rounded_t(small_corners(0.52)).bg(sheet.tint_on))
            .child(strong(*day, 0.84))
            .child(words(*date, 0.84).text_color(sheet.soft))
    });
    let rows = MEALS.iter().enumerate().map(|(which, name)| {
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .gap(em(0.35))
            .child(label().child(strong(*name, 0.78).pt(em(0.6)).text_color(sheet.soft)))
            .children(days().map(move |(at, (_, _, meals))| meal(meals[which], at == TODAY)))
    });
    column()
        .size_full()
        .px(em(1.5))
        .py(em(1.4))
        .gap(em(0.8))
        .child(
            row()
                .items_baseline()
                .gap(em(0.8))
                .child(strong("This week", 1.45).font_family(display()))
                .child(words("21 to 27 December", 0.92).text_color(sheet.soft)),
        )
        .child(
            column()
                .flex_1()
                .min_h_0()
                .gap(em(0.35))
                .child(div().flex().gap(em(0.35)).child(label()).children(heads))
                .children(rows),
        )
        .into_any_element()
}

pub fn face(h: f32) -> AnyElement {
    let sheet = sheet();
    let fit = ((h - 38.0) / 34.0).max(1.0) as usize;
    let (_, _, meals) = WEEK[TODAY];
    column()
        .size_full()
        .px(em(1.0))
        .py(em(0.85))
        .gap(em(0.45))
        .child(strong("Today, Wednesday", 0.95).mb(em(0.2)))
        .children(MEALS.iter().zip(meals).take(fit).map(|(name, what)| {
            row()
                .px(em(0.55))
                .py(em(0.3))
                .rounded(small_corners(0.48))
                .border_1()
                .border_color(sheet.edge)
                .bg(sheet.card)
                .child(words(*name, 0.86).w(em(5.2)).flex_none().text_color(sheet.soft))
                .child(one_line(words(what, 0.86)))
        }))
        .into_any_element()
}
