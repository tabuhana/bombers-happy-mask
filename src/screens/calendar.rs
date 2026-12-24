use gpui::{AnyElement, Div, IntoElement, ParentElement, Rgba, Styled, div, prelude::FluentBuilder, px, rgba};

use crate::look::{column, corners, display, em, ink_on, one_line, row, sheet, small_corners, strong, words};
use crate::theme::Sheet;

const TODAY: usize = 23;
const DAYS: usize = 31;
// December 2026 begins on a Tuesday.
const BLANKS: usize = 1;
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

type Hue = fn(&Sheet) -> Rgba;
const PINE: Hue = |sheet| sheet.green;
const CLAY: Hue = |sheet| sheet.orange;
const PLUM: Hue = |sheet| sheet.magenta;

const PLANS: [(usize, &str, &str, Hue); 11] = [
    (2, "Dentist", "09:30", CLAY),
    (5, "Market with Lin", "11:00", PINE),
    (9, "Choir", "19:00", PLUM),
    (12, "Tree up", "", PINE),
    (16, "Choir", "19:00", PLUM),
    (19, "Dinner at Sam’s", "18:30", CLAY),
    (23, "Wrap presents", "", PINE),
    (24, "Fish tacos", "18:00", CLAY),
    (25, "Lunch at Mum’s", "13:00", CLAY),
    (27, "Market lunch", "12:00", PINE),
    (31, "Fireworks", "23:30", PLUM),
];

fn plan(what: &'static str, colour: Rgba) -> Div {
    one_line(words(what, 0.76)).w_full().px(em(0.4)).py(em(0.02)).rounded(corners(4.0)).bg(colour).text_color(ink_on(colour))
}

// What is still to come, a line each.
fn agenda(most: usize) -> impl Iterator<Item = Div> {
    let sheet = sheet();
    PLANS.iter().filter(|(day, ..)| *day >= TODAY).take(most).map(move |(day, what, time, colour)| {
        row()
            .gap(em(0.7))
            .child(
                column()
                    .items_center()
                    .flex_none()
                    .w(em(2.5))
                    .child(words(WEEKDAYS[(day - 1 + BLANKS) % 7], 0.7).text_color(sheet.soft))
                    .child(strong(day.to_string(), 1.05).when(*day == TODAY, |day| day.text_color(sheet.mark))),
            )
            .child(div().w(px(3.0)).h(em(1.9)).flex_none().rounded_full().bg(colour(&sheet)))
            .child(
                column()
                    .min_w_0()
                    .child(one_line(words(*what, 0.9)))
                    .when(!time.is_empty(), |line| line.child(words(*time, 0.76).text_color(sheet.soft))),
            )
    })
}

pub fn full(w: f32, h: f32) -> AnyElement {
    let sheet = sheet();
    let page = column()
        .size_full()
        .px(em(1.5))
        .py(em(1.4))
        .gap(em(0.8))
        .child(strong("December 2026", 1.45).font_family(display()));
    if w < 560.0 || h < 380.0 {
        return page.child(column().gap(em(0.8)).children(agenda(6))).into_any_element();
    }
    let cell = |at: usize| {
        let day = (at + 1).checked_sub(BLANKS).filter(|day| (1..=DAYS).contains(day));
        let today = day == Some(TODAY);
        column()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .gap(em(0.25))
            .p(em(0.35))
            .rounded(small_corners(0.45))
            // Days outside the month have the edge too, unseen, so every week lines up.
            .border_1()
            .border_color(rgba(0))
            .when(day.is_some(), |cell| cell.border_color(if today { sheet.mark } else { sheet.edge }).bg(sheet.card))
            .children(day.map(|day| {
                strong(day.to_string(), 0.82).when(day < TODAY, |day| day.text_color(sheet.soft)).when(today, |day| day.text_color(sheet.mark))
            }))
            .children(PLANS.iter().filter(|(on, ..)| Some(*on) == day).map(|(_, what, _, colour)| plan(what, colour(&sheet))))
    };
    let weeks = (0..(BLANKS + DAYS).div_ceil(7))
        .map(|week| div().flex().flex_1().min_h_0().gap(em(0.35)).children((0..7).map(|at| cell(week * 7 + at))));
    page.child(
        column()
            .flex_1()
            .min_h_0()
            .gap(em(0.35))
            .child(row().gap(em(0.35)).children(WEEKDAYS.map(|day| words(day, 0.8).flex_1().px(em(0.35)).text_color(sheet.soft))))
            .children(weeks),
    )
    .into_any_element()
}

pub fn face(h: f32) -> AnyElement {
    let fit = ((h - 14.0) / 41.0).max(1.0) as usize;
    column().size_full().px(em(0.9)).py(em(0.9)).gap(em(0.7)).children(agenda(fit)).into_any_element()
}
