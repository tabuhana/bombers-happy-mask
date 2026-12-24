use gpui::{
    AnyElement, Div, FontWeight, IntoElement, ParentElement, Styled, div, linear_color_stop, linear_gradient,
    prelude::FluentBuilder, relative,
};

use crate::desk::Falls;
use crate::look::{column, display, em, icon, row, sheet, strong, words};

const HOURS: [(&str, &str, &str); 8] = [
    ("Now", "rain", "7°"),
    ("11", "rain", "7°"),
    ("12", "cloud", "8°"),
    ("13", "cloud", "9°"),
    ("14", "partly", "9°"),
    ("15", "partly", "8°"),
    ("16", "cloud", "7°"),
    ("17", "rain", "6°"),
];
const DAYS: [(&str, &str, i32, i32); 7] = [
    ("Today", "rain", 4, 9),
    ("Thu", "cloud", 3, 8),
    ("Fri", "snow", -1, 3),
    ("Sat", "partly", 0, 5),
    ("Sun", "sun", 1, 6),
    ("Mon", "cloud", 2, 7),
    ("Tue", "rain", 4, 9),
];
const COLDEST: f32 = -2.0;
const SPREAD: f32 = 12.0;

// What the forecast has for now, if there is one.
pub fn falls() -> Option<Falls> {
    HOURS.first().map(|(_, sky, _)| match *sky {
        "rain" => Falls::Rain,
        "snow" => Falls::Snow,
        _ => Falls::Clear,
    })
}

fn degrees(size: f32) -> Div {
    words("7°", size).font_family(display()).font_weight(FontWeight::EXTRA_LIGHT).line_height(relative(1.05))
}

fn now(big: f32) -> Div {
    column()
        .justify_center()
        .child(row().gap(em(0.4)).child(icon("pin", 1.05, sheet().ink)).child(strong("Vancouver", 1.05)))
        .child(degrees(big))
        .child(words("Light rain, H 9° L 4°", 1.02).text_color(sheet().soft))
}

fn days() -> Div {
    column().flex_1().min_w_0().justify_center().gap(em(0.15)).children(DAYS.map(|(day, sky, low, high)| {
        let along = |degree: i32| (degree as f32 - COLDEST) / SPREAD;
        row()
            .h(em(2.05))
            .gap(em(0.5))
            .child(words(day, 0.95).w(em(3.0)).flex_none())
            .child(icon(sky, 1.24, sheet().ink))
            .child(words(format!("{low}°"), 0.95).w(em(2.1)).flex_none().text_right().text_color(sheet().soft))
            .child(
                div().relative().flex_1().h(em(0.3)).rounded_full().bg(sheet().tint).child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(relative(along(low)))
                        .right(relative(1.0 - along(high)))
                        .rounded_full()
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(sheet().blue, 0.0),
                            linear_color_stop(sheet().yellow, 1.0),
                        )),
                ),
            )
            .child(words(format!("{high}°"), 0.95).w(em(2.1)).flex_none())
    }))
}

fn hours(how_many: usize) -> Div {
    row().children(HOURS.iter().take(how_many).map(|(hour, sky, warm)| {
        column()
            .flex_1()
            .items_center()
            .gap(em(0.35))
            .child(words(*hour, 0.9).text_color(sheet().soft))
            .child(icon(sky, 1.3, sheet().ink))
            .child(words(*warm, 0.9))
    }))
}

pub fn full(w: f32, h: f32) -> AnyElement {
    let (narrow, low) = (w < 532.0, h < 364.0);
    let page = div().flex().size_full().px(em(1.8)).pt(em(1.6)).pb(em(1.4)).gap(em(1.4));
    if low && w >= 644.0 {
        return page
            .items_center()
            .child(now(6.2))
            .child(hours(8).flex_1().pl(em(2.2)).border_l_1().border_color(sheet().edge))
            .into_any_element();
    }
    let top = div().flex().flex_1().min_h_0().gap(em(1.6));
    page.flex_col()
        .child(match (narrow, low) {
            (_, true) => top.child(now(4.8)),
            (true, false) => top.flex_col().child(now(4.8)).child(days()),
            (false, false) => top.child(now(6.2).flex_1()).child(days()),
        })
        .when(h >= 238.0, |page| {
            page.child(hours(if narrow { 5 } else { 8 }).pt(em(1.0)).border_t_1().border_color(sheet().edge))
        })
        .into_any_element()
}

pub fn face(h: f32) -> AnyElement {
    let later = [0, 2, 4, 6].map(|at| HOURS[at]).into_iter().chain([("18", "rain", "6°")]);
    column()
        .size_full()
        .px(em(1.0))
        .py(em(0.9))
        .justify_between()
        .child(column().child(degrees(3.4)).child(words("Light rain, Vancouver", 0.9).text_color(sheet().soft)))
        // A low one says only how it is now.
        .when(h >= 150.0, |face| face.child(row().justify_between().children(later.map(|(hour, sky, warm)| {
            column()
                .items_center()
                .gap(em(0.2))
                .text_color(sheet().soft)
                .child(words(hour, 0.8))
                .child(icon(sky, 0.96, sheet().ink))
                .child(words(warm, 0.8))
        }))))
        .into_any_element()
}
