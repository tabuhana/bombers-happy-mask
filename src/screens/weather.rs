use bombers_shared::see::{Hour, Sky, Weather};
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, linear_color_stop,
    linear_gradient, prelude::FluentBuilder, relative,
};
use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::desk::Desk;
use crate::field;
use crate::look::{column, corners, display, em, icon, one_line, row, sheet, strong, words};
use crate::region::region;

// Older than this it says when it is from. A new one is asked for more often than that.
const OLD: i64 = 3 * 60 * 60;
const FEWEST_DAYS: f32 = 3.0;

fn name_of(sky: Sky) -> &'static str {
    match sky {
        Sky::Clear => "Clear",
        Sky::Partly => "Partly cloudy",
        Sky::Cloudy => "Cloudy",
        Sky::Fog => "Fog",
        Sky::Drizzle => "Light rain",
        Sky::Rain => "Rain",
        Sky::Snow => "Snow",
        Sky::Storm => "Thunderstorm",
    }
}

pub fn sign(sky: Sky, is_day: bool) -> &'static str {
    match (sky, is_day) {
        (Sky::Clear, true) => "sun",
        (Sky::Clear, false) => "moon",
        (Sky::Partly, true) => "partly",
        (Sky::Partly, false) => "partly-night",
        (Sky::Cloudy, _) => "cloud",
        (Sky::Fog, _) => "fog",
        (Sky::Drizzle, _) => "drizzle",
        (Sky::Rain, _) => "rain",
        (Sky::Snow, _) => "snow",
        (Sky::Storm, _) => "storm",
    }
}

pub fn sign_now(weather: &Weather) -> &'static str {
    sign(weather.now.sky, weather.now.is_day)
}

fn warm(degrees: f64) -> String {
    format!("{}°", region().degrees(degrees))
}

fn today(weather: &Weather) -> String {
    let sky = name_of(weather.now.sky);
    weather.days.first().map_or_else(|| sky.into(), |day| format!("{sky}, H {} L {}", warm(day.high), warm(day.low)))
}

fn from_when(weather: &Weather) -> Option<String> {
    let is_old = Timestamp::now().as_second() - weather.at.as_second() > OLD;
    is_old.then(|| {
        let at = weather.at.to_zoned(TimeZone::system());
        format!("From {} {}", at.strftime("%A"), region().time(at.time()))
    })
}

fn degrees(now: f64, size: f32) -> Div {
    words(warm(now), size).font_family(display()).font_weight(FontWeight::EXTRA_LIGHT).line_height(relative(1.05))
}

// A press on the place chooses another one.
fn place(pane: u32, name: &str, cx: &mut Context<Desk>) -> impl IntoElement + use<> {
    row()
        .id(("place", pane))
        .gap(em(0.4))
        .cursor_pointer()
        .child(icon("pin", 1.05, sheet().ink))
        .child(one_line(strong(name.to_owned(), 1.05)))
        .on_click(cx.listener(|desk, _, _, cx| desk.choose_town(true, cx)))
}

fn now(pane: u32, weather: &Weather, big: f32, cx: &mut Context<Desk>) -> Div {
    column()
        .justify_center()
        .child(place(pane, &weather.place, cx))
        .child(degrees(weather.now.degrees, big))
        .child(words(today(weather), 1.02).text_color(sheet().soft))
        .children(from_when(weather).map(|when| words(when, 0.9).text_color(sheet().soft)))
}

fn more(weather: &Weather) -> Div {
    let of = |sign: &'static str, name: &'static str, is: String| {
        row().gap(em(0.6)).child(icon(sign, 1.05, sheet().ink)).child(words(name, 0.95).text_color(sheet().soft)).child(words(is, 0.95))
    };
    let sun = weather.days.first().and_then(|day| Some(region().times(day.sunrise?, day.sunset?)));
    column()
        .gap(em(0.4))
        .mt(em(1.1))
        .child(of("heat", "Feels like", warm(weather.now.feels)))
        .child(of("wind", "Wind", region().speed(weather.now.wind)))
        .child(of("drop", "Humidity", format!("{}%", weather.now.humidity.round())))
        .children(sun.map(|sun| of("sun", "Sun", sun)))
}

fn days(weather: &Weather, room: f32) -> Div {
    let fits = (room / f32::from(em(2.2))).floor().max(FEWEST_DAYS) as usize;
    let days = &weather.days[..weather.days.len().min(fits)];
    let coldest = days.iter().map(|day| day.low).fold(f64::INFINITY, f64::min);
    let spread = (days.iter().map(|day| day.high).fold(f64::NEG_INFINITY, f64::max) - coldest).max(1.0);
    let along = move |degrees: f64| ((degrees - coldest) / spread) as f32;
    column().flex_1().min_w_0().justify_center().gap(em(0.15)).children(days.iter().enumerate().map(|(nth, day)| {
        let name = if nth == 0 { "Today".into() } else { day.day.strftime("%a").to_string() };
        row()
            .h(em(2.05))
            .gap(em(0.5))
            .child(words(name, 0.95).w(em(3.0)).flex_none())
            .child(icon(sign(day.sky, true), 1.24, sheet().ink))
            .child(words(warm(day.low), 0.95).w(em(2.3)).flex_none().text_right().text_color(sheet().soft))
            .child(
                div().relative().flex_1().h(em(0.3)).rounded_full().bg(sheet().tint).child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(relative(along(day.low)))
                        .right(relative(1.0 - along(day.high)))
                        .min_w(em(0.3))
                        .rounded_full()
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(sheet().blue, 0.0),
                            linear_color_stop(sheet().yellow, 1.0),
                        )),
                ),
            )
            .child(words(warm(day.high), 0.95).w(em(2.3)).flex_none())
    }))
}

fn hour_of(nth: usize, hour: &Hour) -> String {
    if nth == 0 { "Now".into() } else { region().hour(hour.time.hour()) }
}

fn hours(weather: &Weather, how_many: usize) -> Div {
    row().children(weather.hours.iter().take(how_many).enumerate().map(|(nth, hour)| {
        // The chance of rain or snow, where there is any to speak of.
        let wet = if hour.wet >= 20.0 { format!("{}%", hour.wet.round()) } else { String::new() };
        column()
            .flex_1()
            .items_center()
            .gap(em(0.3))
            .child(words(hour_of(nth, hour), 0.9).text_color(sheet().soft))
            .child(icon(sign(hour.sky, hour.is_day), 1.3, sheet().ink))
            .child(words(warm(hour.degrees), 0.9))
            .child(words(wet, 0.78).h(em(1.0)).text_color(sheet().blue))
    }))
}

fn towns(pane: u32, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let search = field::line(&desk.towns.search, Some("Search for a town"), 1.12, sheet().soft, Some(sheet().ink), cx);
    let back = row()
        .id(("not another town", pane))
        .justify_center()
        .size(em(2.0))
        .flex_none()
        .rounded(corners(4.0))
        .cursor_pointer()
        .hover(|key| key.bg(sheet().tint))
        .child(icon("x", 1.0, sheet().ink))
        .on_click(cx.listener(|desk, _, _, cx| desk.choose_town(false, cx)));
    let found = match desk.found_towns() {
        None => Vec::new(),
        Some(Err(why)) => vec![words(why.to_owned(), 1.0).into_any_element()],
        Some(Ok([])) => vec![words("No town goes by that", 1.0).into_any_element()],
        Some(Ok(towns)) => towns.iter().enumerate().map(|(nth, town)| {
            row()
                .id(("town", (pane as usize) << 8 | nth))
                .h(em(2.9))
                .px(em(0.8))
                .gap(em(0.6))
                .rounded(corners(4.0))
                .cursor_pointer()
                .when(nth == desk.towns.nth, |line| line.bg(sheet().tint))
                .hover(|line| line.bg(sheet().tint))
                .child(icon("pin", 1.0, sheet().ink))
                .child(strong(town.name.clone(), 1.0).flex_none())
                .child(one_line(words(town.within.clone(), 0.95).text_color(sheet().soft)))
                .on_click(cx.listener(move |desk, _, _, cx| desk.pick_town(nth, cx)))
                .into_any_element()
        }).collect(),
    };
    column()
        .size_full()
        .px(em(1.8))
        .pt(em(1.2))
        .gap(em(0.8))
        .child(
            row()
                .h(em(3.2))
                .flex_none()
                .gap(em(0.7))
                .border_b_1()
                .border_color(sheet().edge)
                .child(icon("search", 1.2, sheet().ink))
                .child(search)
                // Without one yet there is nothing to go back to.
                .child(back),
        )
        .child(column().children(found))
}

// There is no forecast to show, and why.
fn nothing(pane: u32, why: &str, cx: &mut Context<Desk>) -> Div {
    column().size_full().items_center().justify_center().gap(em(1.1)).px(em(1.6)).child(icon("pin", 2.4, sheet().ink)).child(words(why.to_owned(), 1.1).text_center()).child(
        row()
            .id(("choose a town", pane))
            .h(em(2.5))
            .px(em(1.2))
            .rounded(corners(4.0))
            .bg(sheet().tint)
            .cursor_pointer()
            .child(strong("Choose a town", 1.0))
            .on_click(cx.listener(|desk, _, _, cx| desk.choose_town(true, cx))),
    )
}

pub fn full(pane: u32, w: f32, h: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    if desk.is_choosing_town() {
        return towns(pane, desk, cx).into_any_element();
    }
    let page = div().flex().size_full().px(em(1.8)).pt(em(1.6)).pb(em(1.0)).gap(em(1.2));
    let Some(weather) = desk.forecast() else {
        return match (desk.waits_for_town(), desk.no_forecast()) {
            (_, Some(why)) => nothing(pane, why, cx).into_any_element(),
            (Some(town), None) => page.child(place(pane, town, cx)).into_any_element(),
            (None, None) => page.into_any_element(),
        };
    };
    let (narrow, low) = (w < 532.0, h < 364.0);
    if low && w >= 644.0 {
        return page
            .items_center()
            .child(now(pane, weather, 6.2, cx))
            .child(hours(weather, 8).flex_1().pl(em(2.2)).border_l_1().border_color(sheet().edge))
            .into_any_element();
    }
    let has_hours = h >= 238.0;
    // What the hours, the lines and the room round it all leave.
    let room = h - f32::from(em(if has_hours { 12.6 } else { 3.4 }));
    let top = div().flex().flex_1().min_h_0().gap(em(1.6));
    page.flex_col()
        .child(match (narrow, low) {
            (_, true) => top.child(now(pane, weather, 4.8, cx)),
            (true, false) => top.flex_col().child(now(pane, weather, 4.8, cx)).child(days(weather, room - f32::from(em(10.4)))),
            (false, false) => top.child(now(pane, weather, 6.2, cx).flex_1().when(h >= 440.0, |now| now.child(more(weather)))).child(days(weather, room)),
        })
        .when(has_hours, |page| {
            page.child(hours(weather, if narrow { 5 } else { 8 }).pt(em(0.9)).border_t_1().border_color(sheet().edge))
        })
        // Who made it, with the way there. They ask for that.
        .child(
            row().flex_none().child(
                words("Weather data by Open-Meteo.com", 0.76)
                    .id(("who made the weather", pane))
                    .text_color(sheet().soft)
                    .cursor_pointer()
                    .hover(|says| says.underline())
                    .on_click(|_, _, cx| cx.open_url("https://open-meteo.com/")),
            ),
        )
        .into_any_element()
}

pub fn face(desk: &Desk, h: f32) -> AnyElement {
    let page = column().size_full().px(em(1.0)).py(em(0.9)).justify_between();
    let Some(weather) = desk.forecast() else {
        let why = desk.no_forecast().or(desk.waits_for_town()).unwrap_or_default();
        return page.child(words(why.to_owned(), 0.95)).into_any_element();
    };
    let later = weather.hours.iter().enumerate().step_by(3).take(5);
    page.child(
        column()
            .child(degrees(weather.now.degrees, 3.4))
            .child(one_line(words(format!("{}, {}", name_of(weather.now.sky), weather.place), 0.9).text_color(sheet().soft))),
    )
    // A low one says only how it is now.
    .when(h >= 150.0, |face| {
        face.child(row().justify_between().children(later.map(|(nth, hour)| {
            column()
                .items_center()
                .gap(em(0.2))
                .text_color(sheet().soft)
                .child(words(hour_of(nth, hour), 0.8))
                .child(icon(sign(hour.sky, hour.is_day), 0.96, sheet().ink))
                .child(words(warm(hour.degrees), 0.8))
        })))
    })
    .into_any_element()
}
