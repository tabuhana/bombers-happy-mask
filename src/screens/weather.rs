// The weather of one town, as it was drawn: now, the next day by the hour, the daylight, the rain around it and ten days.

use bombers_shared::see::{Day, Hour, Sky, Weather};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, MouseButton, MouseDownEvent, Rgba, SharedString, Stateful, Transformation, div, linear_color_stop, linear_gradient, px,
    radians, relative,
};
use jiff::civil::{DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use super::listens;
use crate::charts;
use crate::days::NAMES;
use crate::desk::weather::hours_to_come;
use crate::desk::{Desk, inside};
use crate::kit::*;
use crate::look::*;
use crate::rain::{self, Inks};
use crate::region::region;
use crate::theme::{blend, faint};

const NARROW: f32 = 860.0;
const SIDE: f32 = 30.0;
// Older than this it says when it is from. A new one is asked for more often than that.
const OLD: i64 = 3 * 60 * 60;
// A smaller chance of rain isn't said.
const WET: f64 = 20.0;
pub(super) const HINT: &str = "Find a town";

fn soft(text: impl Into<SharedString>, size: f32) -> Div {
    words(text, size).text_color(sheet().soft)
}

// ---- what it says ----

pub(super) fn name_of(sky: Sky) -> &'static str {
    match sky {
        Sky::Clear => "Clear",
        Sky::Partly => "Partly cloudy",
        Sky::Cloudy => "Cloudy",
        Sky::Fog => "Fog",
        Sky::Drizzle => "Drizzle",
        Sky::Rain => "Rain",
        Sky::Snow => "Snow",
        Sky::Storm => "Storm",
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

pub(super) fn warm(degrees: f64) -> String {
    format!("{}°", region().degrees(degrees))
}

fn chance(wet: f64) -> String {
    if wet >= WET { format!("{}%", wet.round()) } else { String::new() }
}

fn from_when(weather: &Weather) -> Option<String> {
    let old = Timestamp::now().as_second() - weather.at.as_second();
    (old > OLD).then(|| {
        let at = weather.at.to_zoned(TimeZone::system());
        let time = region().time(at.time());
        if old < 24 * 60 * 60 { format!("From {time}") } else { format!("From {} {time}", at.strftime("%A")) }
    })
}

// The town's own time, and today with what comes after it.
pub(super) struct Shown<'a> {
    weather: &'a Weather,
    pub(super) now: DateTime,
    pub(super) hours: Vec<&'a Hour>,
    pub(super) days: Vec<&'a Day>,
}

impl Shown<'_> {
    pub(super) fn of(weather: &Weather) -> Shown<'_> {
        let now = weather.clock(Timestamp::now());
        Shown { weather, now, hours: hours_to_come(weather, now).collect(), days: weather.days.iter().filter(|day| day.day >= now.date()).collect() }
    }

    pub(super) fn high_and_low(&self) -> Option<String> {
        self.days.first().map(|day| format!("{} / {}", warm(day.high), warm(day.low)))
    }

    // Of all the days there are, so each bar lies on the same scale.
    fn reach(&self) -> (f64, f64) {
        let low = self.days.iter().map(|day| day.low).fold(f64::INFINITY, f64::min);
        let high = self.days.iter().map(|day| day.high).fold(f64::NEG_INFINITY, f64::max);
        if low < high { (low, high) } else { (low, low + 1.0) }
    }

    fn day_name(&self, day: &Day) -> &'static str {
        if day.day == self.now.date() { "Today" } else { NAMES[day.day.weekday().to_monday_zero_offset() as usize] }
    }

    // Every so many hours from now.
    fn every(&self, step: usize, many: usize) -> Vec<(String, &Hour)> {
        let name = |nth: usize, hour: &Hour| if nth == 0 { "Now".into() } else { region().hour(hour.time.hour()) };
        self.hours.iter().step_by(step).take(many).enumerate().map(|(nth, hour)| (name(nth, hour), *hour)).collect()
    }
}

// How much of the light is over, or nothing at night, and how long it lasts.
fn light(now: Time, rise: Time, set: Time) -> (Option<f32>, String) {
    let long = rise.duration_until(set);
    // Where it is light past midnight.
    let long = if long.is_negative() { long + SignedDuration::from_hours(24) } else { long };
    let gone = rise.duration_until(now);
    let gone = if gone.is_negative() { gone + SignedDuration::from_hours(24) } else { gone };
    let minutes = long.as_mins();
    let share = (gone <= long && minutes > 0).then(|| gone.as_secs_f32() / long.as_secs_f32());
    (share, format!("{}h {:02}m", minutes / 60, minutes % 60))
}

// ---- pieces ----

fn town(desk: &Desk, name: &str, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let key = row()
        .id("the town")
        .max_w_full()
        .gap(em(0.45))
        .px(em(0.5))
        .py(em(0.25))
        .ml(em(-0.45))
        .rounded(small_corners(MIDDLE))
        .cursor_pointer()
        .hover(|key| key.bg(colours.tint))
        .child(icon("pin", 1.0, colours.ink))
        .child(one_line(figure(name.to_owned(), 1.3)))
        .child(icon("down", 0.85, colours.ink))
        .on_click(listens(cx, Desk::find_town));
    column().flex_none().w_full().items_start().child(key).children(desk.town_within().map(|within| one_line(soft(within, 0.9)).max_w_full()))
}

fn sky(shown: &Shown, size: f32) -> Div {
    let now = &shown.weather.now;
    row()
        .flex_none()
        .gap(em(0.9))
        .child(icon(sign_now(shown.weather), size * 0.75, sheet().ink))
        .child(figure(warm(now.degrees), size))
        .child(column().min_w_0().gap(em(0.1)).child(figure(name_of(now.sky), 1.3).line_height(relative(1.25))).children(shown.high_and_low().map(|both| strong(both, 1.0).text_color(sheet().soft))))
}

// Where the wind goes, not where it comes from.
fn arrow(from: f64, size: f32) -> impl IntoElement {
    icon("arrowup", size, sheet().ink).with_transformation(Transformation::rotate(radians((from as f32 + 180.0).to_radians())))
}

fn stats(shown: &Shown) -> Div {
    let now = &shown.weather.now;
    let stat = |sign: &'static str, name: &'static str, is: String| {
        card()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(em(0.15))
            .px(em(0.5))
            .py(em(0.5))
            .child(row().gap(em(0.35)).child(icon(sign, 0.85, sheet().soft)).child(one_line(strong(name, 0.82).text_color(sheet().soft))))
            .child(row().gap(em(0.2)).when(sign == "wind", |line| line.child(arrow(now.wind_from, 0.75))).child(one_line(strong(is, 1.0).font_family(display()))))
    };
    row()
        .flex_none()
        .w_full()
        .gap(em(0.45))
        .child(stat("feels", "Feels", warm(now.feels)))
        .child(stat("wind", "Wind", region().speed(now.wind)))
        .child(stat("drop", "Humidity", format!("{}%", now.humidity.round())))
        .child(stat("rain", "Rain", format!("{}%", shown.days.first().map_or(0.0, |day| day.wet).round())))
}

// So many of them beside each other, and the line of how warm it gets between their names and their numbers.
fn hours(shown: &Shown, many: usize) -> Div {
    let colours = sheet();
    let all = shown.every(24 / many.max(1), many);
    let each = |inside: Vec<Div>| div().flex().w_full().children(inside.into_iter().map(|one| one.flex_1().min_w_0()));
    let degrees: Vec<_> = all.iter().map(|(_, hour)| Some(hour.degrees)).collect();
    let reach = charts::reaches(degrees.iter().flatten().copied(), false);
    let aside = relative(0.5 / all.len().max(1) as f32);
    let top = all.iter().enumerate().map(|(nth, (name, hour))| {
        let ink = if nth == 0 { colours.ink } else { colours.soft };
        column().items_center().gap(em(0.35)).child(strong(name.clone(), 0.76).text_color(ink).whitespace_nowrap()).child(icon(sign(hour.sky, hour.is_day), 1.2, colours.ink))
    });
    let foot = all.iter().map(|(_, hour)| {
        let wet = div().w_full().h(relative((hour.wet / 100.0).clamp(0.0, 1.0) as f32)).rounded_full().bg(colours.blue);
        column()
            .items_center()
            .gap(em(0.3))
            .child(strong(warm(hour.degrees), 0.95))
            .child(div().flex().flex_col().justify_end().overflow_hidden().w(em(0.5)).h(em(2.2)).rounded_full().bg(colours.tint_on).child(wet))
            .child(soft(chance(hour.wet), 0.72).h(em(1.0)))
    });
    let (top, foot): (Vec<_>, Vec<_>) = (top.collect(), foot.collect());
    column()
        .flex_none()
        .w_full()
        .child(each(top))
        .child(div().relative().w_full().h(em(2.7)).my(em(0.3)).child(div().absolute().top_0().bottom_0().left(aside).right(aside).child(charts::thread(degrees, reach, colours.orange, 2.0))))
        .child(each(foot))
}

fn hours_named() -> Div {
    row().flex_none().gap(em(0.5)).ml(em(0.1)).child(icon("time", 0.9, sheet().soft)).child(strong("The next 24 hours", 0.86).text_color(sheet().soft))
}

fn daylight(shown: &Shown) -> Option<Div> {
    let colours = sheet();
    let day = shown.days.first()?;
    let (rise, set) = (day.sunrise?, day.sunset?);
    let (share, long) = light(shown.now.time(), rise, set);
    let end = |sign: &'static str, at: Time| column().flex_none().items_center().gap(em(0.15)).child(icon(sign, 1.05, colours.soft)).child(strong(region().time(at), 0.86));
    let within = column().absolute().left_0().right_0().bottom(em(0.4)).items_center().child(strong(long, 0.9)).child(soft("of daylight", 0.76));
    let arc = div().relative().flex_1().min_w_0().h(em(4.6)).child(div().absolute().inset_0().child(charts::daylight(share, colours.yellow, colours.soft, colours.edge))).child(within);
    Some(card().flex_none().w_full().flex().items_end().gap(em(0.8)).px(em(0.9)).pt(em(0.7)).pb(em(0.6)).child(end("sunrise", rise)).child(arc).child(end("sunset", set)))
}

pub fn credit(id: &'static str, size: f32, ink: Rgba) -> Stateful<Div> {
    row()
        .id(id)
        .flex_none()
        .cursor_pointer()
        .text_color(ink)
        .hover(|says| says.opacity(0.8))
        .child(words("Weather data by", size).whitespace_nowrap())
        .child(words("Open-Meteo.com", size).ml(em(0.3 * size)).underline().text_decoration_1().text_decoration_color(faint(ink, 0.5)))
        .on_click(|_, _, cx| {
            cx.stop_propagation();
            cx.open_url("https://open-meteo.com/");
        })
}

fn under(shown: &Shown) -> Div {
    row()
        .flex_none()
        .w_full()
        .justify_end()
        .gap(em(0.8))
        .children(from_when(shown.weather).map(|when| strong(when, 0.8).text_color(sheet().soft)))
        .child(credit("who made the weather", 0.8, sheet().soft))
}

// ---- the map ----

fn inks() -> Inks {
    let colours = sheet();
    Inks {
        land: blend(colours.top, colours.ink, 0.09),
        water: blend(colours.top, colours.blue, 0.24),
        none: blend(colours.top, colours.ink, 0.04),
        lines: colours.ink,
        light: colours.blue,
        heavy: colours.magenta,
        town: colours.ink,
        under: colours.top,
    }
}

// What lies on the map: never see-through, so it can be read over any rain.
fn plate() -> Div {
    row().absolute().rounded(small_corners(MIDDLE)).bg(sheet().top)
}

fn scrub(desk: &Desk, weather: &Weather, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let (rain, along) = (&desk.rain, desk.rain.along());
    let spot = rain.spot.clone();
    let marks = rain.marks(weather).into_iter().map(|(at, name)| {
        // As wide as nothing, so its middle is where it belongs.
        div().absolute().top(em(1.1)).left(relative(at)).w(px(0.0)).flex().justify_center().child(strong(name, 0.72).flex_none().whitespace_nowrap().text_color(colours.soft))
    });
    let line = div()
        .id("the hours of the rain")
        .relative()
        .flex_1()
        .min_w_0()
        .h(em(2.0))
        .cursor_pointer()
        .child(measured(move |at| spot.set(at)))
        .child(div().absolute().left_0().right_0().top(em(0.55)).h(em(0.24)).rounded_full().bg(colours.tint_on).child(div().h_full().w(relative(along)).rounded_full().bg(colours.mark)))
        .children(marks)
        .child(div().absolute().left(relative(along)).top(em(0.25)).ml(em(-0.42)).size(em(0.84)).rounded_full().bg(colours.top).border(em(0.17)).border_color(colours.mark))
        .on_mouse_down(MouseButton::Left, cx.listener(|desk, press: &MouseDownEvent, _, cx| desk.take_rain(inside(press.position), cx)));
    let on = crate::theme::ink_on(colours.mark);
    let play = row()
        .id("play the rain")
        .flex_none()
        .justify_center()
        .size(em(2.0))
        .rounded(small_corners(SMALL))
        .cursor_pointer()
        .bg(colours.mark)
        .hover(|key| key.bg(blend(colours.mark, colours.ink, 0.14)))
        .child(icon(if rain.is_playing() { "pause" } else { "play" }, 0.85, on))
        .on_click(listens(cx, Desk::play_rain));
    plate()
        .occlude()
        .left(em(0.7))
        .right(em(0.7))
        .bottom(em(0.7))
        .gap(em(0.8))
        .py(em(0.4))
        .pl(em(0.4))
        .pr(em(0.8))
        .child(play)
        .child(line)
        .child(strong(rain.time(rain.at(), weather), 1.0).flex_none().min_w(em(2.9)).text_right().whitespace_nowrap())
}

fn map(shown: &Shown, high: f32, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let inks = inks();
    let round = small_corners(CARD);
    let frame = div().relative().flex_none().w_full().h(em(high)).rounded(round);
    let note = |says: String| {
        plate().right(em(0.7)).top(em(0.7)).max_w(em(20.0)).gap(em(0.45)).px(em(0.7)).py(em(0.35)).child(icon("globe", 0.95, colours.soft)).child(one_line(strong(says, 0.86).text_color(colours.soft)))
    };
    let border = div().absolute().inset_0().rounded(round).border(px(border().min(1.0))).border_color(line_colour(0.55));
    let Some(rain) = desk.rain.map.clone() else {
        // Nothing yet, or why there is none.
        return frame.bg(inks.none).children(desk.no_rain().map(|why| note(why.to_owned()))).child(border);
    };
    let (has_land, no_land) = (rain.borrow().has_land(), rain.borrow().no_land().map(str::to_owned));
    let scale = div().w(em(4.6)).h(em(0.4)).rounded_full().bg(linear_gradient(90.0, linear_color_stop(faint(colours.blue, 0.3), 0.0), linear_color_stop(colours.magenta, 1.0)));
    // Its name lies beside it, on a plate of its own.
    let name = div()
        .absolute()
        .left(relative(0.5))
        .top(relative(0.5))
        .ml(em(0.75))
        .mt(em(-0.72))
        .px(em(0.4))
        .rounded(small_corners(SMALL))
        .bg(colours.top)
        .child(strong(shown.weather.place.clone(), 1.0).line_height(relative(1.45)).whitespace_nowrap());
    frame
        .child(div().absolute().inset_0().child(rain::map(rain, desk.rain.at(), inks, round)))
        .child(name)
        .child(plate().left(em(0.7)).top(em(0.7)).gap(em(0.55)).px(em(0.7)).py(em(0.35)).child(strong("Rain", 0.9)).child(scale).child(soft("mm", 0.82)))
        .children((!has_land).then(|| note(no_land.unwrap_or_else(|| "Getting the land".into()))))
        .child(border)
        .when(desk.rain.has_hours(), |frame| frame.child(scrub(desk, shown.weather, cx)))
}

// ---- the days ----

fn days(shown: &Shown) -> Div {
    let colours = sheet();
    let (least, most) = shown.reach();
    let share = |degrees: f64| ((degrees - least) / (most - least)) as f32;
    let days = shown.days.iter().enumerate().map(|(nth, day)| {
        let ink = if nth == 0 { colours.ink } else { colours.soft };
        let warmth = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(relative(share(day.low)))
            .top(relative(1.0 - share(day.high)))
            .min_h(em(0.42))
            .rounded_full()
            .bg(linear_gradient(180.0, linear_color_stop(colours.orange, 0.0), linear_color_stop(colours.blue, 1.0)));
        column()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(em(0.25))
            .pt(em(0.55))
            .pb(em(0.5))
            .rounded(small_corners(CARD))
            .when(nth == 0, |one| one.bg(colours.tint))
            .child(strong(shown.day_name(day), 0.86).text_color(ink).whitespace_nowrap())
            .child(icon(sign(day.sky, true), 1.3, colours.ink))
            .child(strong(chance(day.wet), 0.72).h(em(1.0)).text_color(colours.blue))
            .child(strong(warm(day.high), 1.0))
            .child(div().relative().w(em(0.42)).h(em(3.2)).rounded_full().bg(colours.tint_on).child(warmth))
            .child(soft(warm(day.low), 0.93))
    });
    row().flex_none().w_full().gap(em(0.35)).children(days.collect::<Vec<_>>())
}

// One day on a line of its own, where there is less room.
fn day_line(shown: &Shown, day: &Day, is_wide: bool) -> Div {
    let colours = sheet();
    let (least, most) = shown.reach();
    let share = |degrees: f64| ((degrees - least) / (most - least)) as f32;
    let warmth = div()
        .absolute()
        .top_0()
        .bottom_0()
        .left(relative(share(day.low)))
        .right(relative(1.0 - share(day.high)))
        .min_w(em(0.3))
        .rounded_full()
        .bg(linear_gradient(90.0, linear_color_stop(colours.blue, 0.0), linear_color_stop(colours.orange, 1.0)));
    let bar = div().relative().flex_1().min_w_0().h(em(0.3)).rounded_full().bg(colours.tint_on).child(warmth);
    let name = shown.day_name(day);
    let name = if is_wide && name != "Today" { format!("{name} {}", day.day.day()) } else { name.to_owned() };
    let line = row().flex_none().w_full().gap(em(0.55)).h(em(if is_wide { 2.1 } else { 1.85 })).child(strong(name, 0.95).flex_none().w(em(if is_wide { 4.2 } else { 2.9 }))).child(icon(sign(day.sky, true), 1.05, colours.ink));
    if is_wide {
        return line.child(soft(warm(day.low), 0.95).flex_none().w(em(2.2)).text_right()).child(bar).child(strong(warm(day.high), 0.95).flex_none().w(em(2.2)));
    }
    line.child(bar).child(row().flex_none().gap(em(0.3)).child(words(warm(day.high), 0.9)).child(soft(warm(day.low), 0.9)))
}

// ---- finding a town ----

fn finder(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let search = box_to_type(true).w_full().h(em(2.5)).gap(em(0.55)).cursor_text().child(icon("search", 1.0, sheet().ink)).child(typed_line(&desk.towns.search, HINT, 1.05, true, cx));
    let says = |text: String| words(text, 1.0).px(em(0.6)).py(em(0.5)).into_any_element();
    let found = match desk.found_towns() {
        None => Vec::new(),
        Some(Err(why)) => vec![says(why.to_owned())],
        Some(Ok([])) => vec![says("No town goes by that".into())],
        Some(Ok(towns)) => {
            let line = |(nth, town): (usize, &bombers_shared::see::Town)| {
                let is_on = nth == desk.towns.nth;
                row()
                    .id(("a town", nth))
                    .flex_none()
                    .w_full()
                    .gap(em(0.6))
                    .px(em(0.6))
                    .py(em(0.45))
                    .rounded(small_corners(MIDDLE))
                    .cursor_pointer()
                    .when(is_on, |line| line.bg(sheet().tint))
                    .hover(|line| line.bg(sheet().tint))
                    .child(icon("pin", 1.0, if is_on { sheet().mark } else { sheet().ink }))
                    .child(strong(town.name.clone(), 1.0).flex_none())
                    .child(one_line(soft(town.within.clone(), 0.9)))
                    .on_click(listens(cx, move |desk, cx| desk.pick_town(nth, cx)))
                    .into_any_element()
            };
            towns.iter().enumerate().map(line).collect()
        }
    };
    let list = (!found.is_empty()).then(|| over_page().id("towns").flex().flex_col().gap(em(0.1)).p(em(0.35)).w_full().max_h(em(26.0)).overflow_y_scroll().children(found));
    div()
        .flex()
        .flex_col()
        .gap(em(0.3))
        .occlude()
        .on_mouse_down_out(cx.listener(|desk, _: &MouseDownEvent, _, cx| desk.choose_town(false, cx)))
        .child(search)
        .children(list)
}

// The first time, or there is no forecast to show.
fn first(desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let field = if desk.is_choosing_town() {
        // What was found hangs under it, and moves nothing.
        div().relative().w(em(25.0)).max_w_full().h(em(2.5)).child(finder(desk, cx).absolute().top_0().left_0().right_0()).into_any_element()
    } else {
        box_to_type(false)
            .id("find a town")
            .w(em(25.0))
            .max_w_full()
            .h(em(2.5))
            .gap(em(0.55))
            .cursor_text()
            .child(icon("search", 1.0, colours.soft))
            .child(words(HINT, 1.05).text_color(colours.soft))
            .on_click(listens(cx, Desk::find_town))
            .into_any_element()
    };
    let page = column().size_full().items_center().justify_center().gap(em(0.9)).p(em(1.2)).text_color(colours.ink);
    page.child(icon("partly", 3.2, colours.soft))
        .children(desk.no_forecast().map(|why| words(why.to_owned(), 1.05).text_center()))
        // Drawn last, so what was found lies over the line under it.
        .child(gpui::deferred(field))
        .child(credit("who will make the weather", 0.8, sheet().soft))
        .into_any_element()
}

// ---- the whole of it ----

pub fn full((w, h): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let page = div().relative().w_full().h(px(h)).text_color(sheet().ink);
    let Some(weather) = desk.forecast() else {
        return match (desk.waits_for_town(), desk.no_forecast()) {
            // It is on its way.
            (Some(name), None) => page.px(em(1.4)).pt(em(0.7)).child(town(desk, name, cx)).into_any_element(),
            (None, None) => page.into_any_element(),
            _ => page.child(first(desk, cx)).into_any_element(),
        };
    };
    let shown = Shown::of(weather);
    let is_wide = w >= NARROW;
    let unit = f32::from(em(1.0));
    let high = h / unit;
    let finds = desk.is_choosing_town().then(|| finder(desk, cx).absolute().top(em(0.7)).left(em(1.3)).when_else(is_wide, |list| list.w(em(SIDE - 2.4)), |list| list.right(em(1.1))));
    let page = if is_wide { page.child(wide(&shown, high, desk, cx)) } else { page.child(narrow(&shown, (w / unit, high), desk, cx)) };
    page.children(finds).into_any_element()
}

fn wide(shown: &Shown, high: f32, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let left = div()
        .id("now")
        .flex_none()
        .w(em(SIDE))
        .h_full()
        .overflow_y_scroll()
        .child(
            column()
                .w_full()
                .pt(em(0.7))
                .pr(em(1.1))
                .pb(em(1.0))
                .pl(em(1.4))
                .gap(em(1.0))
                .child(town(desk, &shown.weather.place, cx))
                .child(sky(shown, 5.6))
                .child(stats(shown))
                .child(column().w_full().gap(em(0.6)).child(hours_named()).child(hours(shown, 12)))
                .children(daylight(shown)),
        );
    // The map has what the days and the line under it leave.
    let map_high = (high - 17.6).max(15.0);
    let right = div()
        .id("around it")
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .child(column().w_full().pt(em(0.75)).pr(em(1.3)).pb(em(1.0)).pl(em(0.4)).gap(em(0.5)).child(map(shown, map_high, desk, cx)).child(under(shown)).child(days(shown)));
    div().size_full().flex().child(left).child(right)
}

fn narrow(shown: &Shown, (w, high): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    // As many hours as can be read beside each other.
    let many = [12, 8, 6, 4].into_iter().find(|many| (w - 2.4) / *many as f32 >= 2.9).unwrap_or(4);
    let has_columns = w >= 34.0;
    let lines: Vec<_> = if has_columns { Vec::new() } else { shown.days.iter().map(|day| day_line(shown, day, true)).collect() };
    let has_stats = w >= 25.0;
    column()
        .id("weather")
        .size_full()
        .overflow_y_scroll()
        .gap(em(0.8))
        .pt(em(0.5))
        .px(em(1.1))
        .pb(em(1.0))
        .child(town(desk, &shown.weather.place, cx))
        .child(sky(shown, if has_stats { 4.4 } else { 3.6 }))
        .when_else(has_stats, |page| page.child(stats(shown)), |page| page.child(in_short(shown)))
        .child(map(shown, (high - 17.8).clamp(15.0, w * 0.75), desk, cx))
        .child(under(shown))
        .child(hours_named())
        .child(hours(shown, many))
        .children(daylight(shown))
        .when(has_columns, |page| page.child(days(shown)))
        .children(lines)
}

// ---- on Home, and from the top bar ----

fn in_short(shown: &Shown) -> Div {
    let now = &shown.weather.now;
    let one = |sign: &'static str, is: String| row().gap(em(0.35)).child(icon(sign, 0.9, sheet().ink)).when(sign == "wind", |line| line.child(arrow(now.wind_from, 0.85))).child(strong(is, 0.93).whitespace_nowrap());
    row()
        .flex_none()
        .flex_wrap()
        .gap(em(1.1))
        .child(one("feels", warm(now.feels)))
        .child(one("wind", region().speed(now.wind)))
        .child(one("drop", format!("{}%", now.humidity.round())))
}

fn few_hours(shown: &Shown, many: usize) -> Div {
    let hours = shown.every(2, many).into_iter().map(|(name, hour)| {
        column()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(em(0.2))
            .child(strong(name, 0.76).text_color(sheet().soft).whitespace_nowrap())
            .child(icon(sign(hour.sky, hour.is_day), 1.1, sheet().ink))
            .child(strong(warm(hour.degrees), 0.9))
    });
    div().flex().flex_none().w_full().children(hours.collect::<Vec<_>>())
}

fn hair() -> Div {
    div().flex_none().w_full().h(px(border().max(1.0))).mt(em(0.7)).mb(em(0.5)).bg(line_colour(1.0))
}

pub fn face(desk: &Desk, (w, h): (f32, f32), cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let unit = f32::from(em(1.0));
    let (wide, high) = (w / unit, h / unit);
    let face = column().size_full().px(em(0.8)).pt(em(0.25)).pb(em(0.5)).text_color(colours.ink);
    let Some(weather) = desk.forecast() else {
        if let (Some(name), None) = (desk.waits_for_town(), desk.no_forecast()) {
            return face.child(strong(name.to_owned(), 1.0)).into_any_element();
        }
        if desk.no_forecast().is_none() {
            return face.into_any_element();
        }
        let find = key("find a town", Some("search"), HINT, Weighs::Plain).on_click(listens(cx, Desk::find_town));
        return face.child(icon("partly", 2.1, colours.ink)).child(div().flex_1()).child(row().child(find)).pb(em(0.8)).into_any_element();
    };
    let shown = Shown::of(weather);
    let sky_is = name_of(weather.now.sky);
    if high < 11.0 || wide < 14.0 {
        let under = shown.high_and_low().map_or_else(|| sky_is.to_owned(), |both| format!("{sky_is} · {both}"));
        return face
            .child(row().flex_none().gap(em(0.55)).child(icon(sign_now(weather), 2.3, colours.ink)).child(figure(warm(weather.now.degrees), 2.7)))
            .child(div().flex_1())
            .child(one_line(strong(weather.place.clone(), 1.0)))
            .child(one_line(soft(under, 0.9)))
            .child(credit("who made it", 0.66, sheet().soft))
            .into_any_element();
    }
    let top = row()
        .flex_none()
        .gap(em(0.55))
        .child(icon(sign_now(weather), 2.1, colours.ink))
        .child(figure(warm(weather.now.degrees), 2.7))
        .child(column().flex_1().min_w_0().ml(em(0.3)).child(one_line(strong(weather.place.clone(), 1.0))).child(one_line(soft(sky_is, 0.9))));
    let many = (wide / 3.6).floor().clamp(4.0, 8.0) as usize;
    let fits = ((high - 9.6) / 1.85).clamp(0.0, 9.0) as usize;
    let days: Vec<_> = shown.days.iter().skip(1).take(fits).map(|day| day_line(&shown, day, false)).collect();
    face.child(top).child(few_hours(&shown, many).mt(em(0.6))).child(div().flex_1()).children(days).child(row().flex_none().justify_end().mt(em(0.1)).child(credit("who made it", 0.66, sheet().soft))).into_any_element()
}

pub fn small(desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let Some(weather) = desk.forecast() else {
        let find = key("find a town", Some("search"), HINT, Weighs::Plain).on_click(listens(cx, Desk::find_town));
        let says = desk.waits_for_town().or(desk.no_forecast()).map(|says| words(says.to_owned(), 1.0).pr(em(2.4)));
        return column().w_full().min_h(em(2.2)).gap(em(0.8)).children(says).child(row().child(find)).into_any_element();
    };
    let shown = Shown::of(weather);
    let days: Vec<_> = shown.days.iter().skip(1).take(3).map(|day| day_line(&shown, day, true)).collect();
    column()
        .w_full()
        .child(town(desk, &weather.place, cx).pr(em(2.4)))
        .child(sky(&shown, 4.6).mt(em(0.25)))
        .child(in_short(&shown).mt(em(0.7)))
        .child(hair())
        .child(few_hours(&shown, 6))
        .child(hair())
        .children(days)
        .child(under(&shown).mt(em(0.4)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use bombers_shared::see::{Moon, Now};
    use jiff::civil::{date, time};

    use super::*;

    #[test]
    fn the_light_goes_by_from_sunrise_to_sunset() {
        let (rise, set) = (time(8, 0, 0, 0), time(16, 0, 0, 0));
        assert_eq!(light(time(12, 0, 0, 0), rise, set), (Some(0.5), "8h 00m".into()));
        assert_eq!((light(time(7, 59, 0, 0), rise, set).0, light(time(20, 0, 0, 0), rise, set).0), (None, None));
        // Far in the north, where it sets after midnight.
        let late = light(time(0, 10, 0, 0), time(2, 0, 0, 0), time(0, 30, 0, 0));
        assert!(late.0.is_some_and(|share| share > 0.9) && late.1 == "22h 30m");
    }

    #[test]
    fn a_day_that_is_over_isnt_shown() {
        let day = |nth: i8| Day { day: date(2026, 12, nth), sky: Sky::Rain, high: f64::from(nth), low: 0.0, wet: 0.0, wind: 0.0, sunrise: None, sunset: None, moon: Moon { phase: 0.0, rise: None, set: None } };
        let now = Now { sky: Sky::Rain, is_day: true, degrees: 1.0, feels: 1.0, humidity: 1.0, wind: 1.0, wind_from: 1.0 };
        let weather = Weather { place: "Somewhere".into(), zone: "UTC".into(), at: Timestamp::UNIX_EPOCH, now, hours: Vec::new(), today: Vec::new(), days: (1..=10).map(day).collect() };
        let now = date(2026, 12, 3).at(9, 0, 0, 0);
        let shown = Shown { weather: &weather, now, hours: Vec::new(), days: weather.days.iter().filter(|day| day.day >= now.date()).collect() };
        assert_eq!((shown.days.len(), shown.day_name(shown.days[0]), shown.day_name(shown.days[1])), (8, "Today", "Fri"));
        assert_eq!(shown.reach(), (0.0, 10.0));
        assert_eq!((chance(19.0), chance(20.4)), (String::new(), "20%".into()));
    }
}
