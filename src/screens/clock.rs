// The clock, as it was drawn: Focus in one big dial, and beside it the timers, the reminders and the time in other places.

use bombers_shared::parts::{Clock, Every, Kept, Place, Reminder, Runs, Timer, Timing};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseDownEvent, Rgba, SharedString, Stateful, div, px, relative, rgb};
use jiff::civil::Date;
use jiff::{Timestamp, Zoned};

use super::calendar::{mini, often, small_day};
use super::{id_of, listens};
use crate::charts::{self, DialInks};
use crate::days;
use crate::desk::Desk;
use crate::desk::clock::{
    Asking, BREAK_LONG, FOCUS_LONG, LONG_BREAK, MINUTES, NOTICE_MOVES, Rang, Rings, TILL_LONG, Types, Will, ends_at, found, left, seconds, there, time_of, to_come,
};
use crate::desk::moods::today;
use crate::kit::*;
use crate::look::*;
use crate::region::region;
use crate::theme::{blend, faint};

const NARROW: f32 = 860.0;
const SIDE: f32 = 31.0;
const DIAL: f32 = 20.5;
// What is round the dial, from the top of its side to the foot.
const ROUND_DIAL: f32 = 10.4;
const PLACES: usize = 4;

const EVERY: [(Option<Every>, &str); 7] = [
    (None, "Once"),
    (Some(Every::Day), "Day"),
    (Some(Every::Weekday), "Weekdays"),
    (Some(Every::Week), "Week"),
    (Some(Every::TwoWeeks), "2 weeks"),
    (Some(Every::Month), "Month"),
    (Some(Every::Year), "Year"),
];

// A bigger key, for under the dial.
fn wide_key(id: &'static str, sign: &'static str, name: &'static str, weighs: Weighs, does: Timing, cx: &mut Context<Desk>) -> Stateful<Div> {
    key(id, Some(sign), name, weighs).h(em(2.35)).px(em(1.05)).on_click(listens(cx, move |desk, cx| desk.time_it(does.clone(), cx)))
}

fn square(id: SharedString, sign: &'static str, wide: f32) -> Stateful<Div> {
    let colours = sheet();
    row()
        .id(id)
        .flex_none()
        .justify_center()
        .size(em(wide))
        .rounded(small_corners(SMALL))
        .cursor_pointer()
        .bg(colours.tint)
        .hover(|key| key.bg(colours.tint_on))
        .child(icon(sign, 0.85, colours.ink))
}

// ---- focus ----

fn dots(desk: &Desk, size: f32, gap: f32) -> Div {
    let (colours, dial) = (sheet(), desk.dial_now());
    let hue = if dial.is_break { colours.green } else { colours.mark };
    let full = dial.dots();
    let is_long = dial.is_break && full == TILL_LONG;
    let dot = |wide: f32, is_done: bool, is_now: bool| {
        div()
            .flex_none()
            .w(em(wide))
            .h(em(size))
            .rounded_full()
            .when(is_now, |dot| dot.border(em(0.14)).border_color(hue))
            .when(!is_now, |dot| dot.bg(if is_done { hue } else { colours.tint_on }))
    };
    row()
        .flex_none()
        .gap(em(gap))
        .children((0..TILL_LONG).map(|nth| dot(size, nth < full, nth == full && dial.is_on && !dial.is_break)))
        .child(dot(size * 2.25, false, is_long))
}

// `size` is how big it is, with its words in it as big as they fit.
fn dial(size: f32, thick: f32, has_marks: bool, desk: &Desk) -> Div {
    let (colours, now) = (sheet(), desk.dial_now());
    let hue = if now.is_break { colours.green } else { colours.mark };
    let inks = DialInks { arc: hue, rest: colours.tint_on, fifth: colours.soft, minute: colours.edge, under: colours.top };
    let minutes = has_marks.then(|| (now.long / 60).max(1) as u32);
    div().relative().flex_none().size(em(size)).child(div().absolute().inset_0().child(charts::dial(now.share(), minutes, thick, inks)))
}

fn within(inside: Div) -> Div {
    column().absolute().inset_0().items_center().justify_center().child(inside)
}

fn what_it_is(size: f32, desk: &Desk) -> Div {
    let colours = sheet();
    let (name, ink) = if desk.dial_now().is_break { ("Break", colours.green) } else { ("Focus", colours.soft) };
    row().gap(em(0.4)).child(icon("tomato", 0.95 * size, ink)).child(strong(name, size).text_color(ink))
}

fn big_dial(size: f32, desk: &Desk) -> Div {
    let now = desk.dial_now();
    // An hour and more needs more room.
    let time = if now.left >= 3600 { 0.165 } else { 0.215 } * size;
    let inside = column()
        .items_center()
        .gap(em(0.1))
        .child(what_it_is(1.0, desk))
        .child(figure(seconds(now.left), time))
        .children(now.ends.clone().map(|ends| words(format!("ends {ends}"), 0.93).text_color(sheet().soft)))
        .child(dots(desk, 0.55, 0.45).mt(em(0.55)));
    dial(size, 7.0, true, desk).child(within(inside))
}

fn keys(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let now = desk.dial_now();
    let keys = row().flex_none().gap(em(0.5));
    if !now.is_on {
        return keys.child(wide_key("focus", "play", "Start", Weighs::Most, Timing::Focus, cx));
    }
    let stop = |cx: &mut Context<Desk>| wide_key("stop focus", "stop", "Stop", Weighs::Little, Timing::StopFocus, cx);
    if now.is_break && now.runs {
        return keys.child(wide_key("skip", "skip", "Focus now", Weighs::Most, Timing::SkipFocus, cx)).child(stop(cx));
    }
    let first = match (now.runs, now.waits()) {
        (true, _) => wide_key("pause", "pause", "Pause", Weighs::Most, Timing::PauseFocus, cx),
        (false, true) => wide_key("focus", "play", "Start", Weighs::Most, Timing::Focus, cx),
        (false, false) => wide_key("focus", "play", "Go on", Weighs::Most, Timing::Focus, cx),
    };
    keys.child(first).child(wide_key("skip", "skip", "Skip", Weighs::Plain, Timing::SkipFocus, cx)).child(stop(cx))
}

// How long each of them is. A press on one lets it be changed right there.
fn lengths(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let one = |id: &'static str, name: &'static str, cx: &mut Context<Desk>| {
        let is_open = desk.clock.length == Some(id);
        let step = |sign: &'static str, is_more: bool, cx: &mut Context<Desk>| {
            row()
                .id(id_of(sign, id))
                .flex_none()
                .justify_center()
                .size(em(1.5))
                .rounded(small_corners(SMALL))
                .cursor_pointer()
                .hover(|key| key.bg(colours.tint_on))
                .child(icon(sign, 0.75, colours.ink))
                .on_click(listens(cx, move |desk, cx| desk.step_length(id, is_more, cx)))
        };
        let long = || strong(number(desk.length(id)), 0.9).text_color(colours.ink);
        row()
            .id(id)
            .flex_none()
            .h(em(1.75))
            .gap(em(0.3))
            .px(em(0.55))
            .rounded(small_corners(SMALL))
            .cursor_pointer()
            .when(is_open, |one| one.bg(colours.top))
            .hover(|one| one.bg(if is_open { colours.top } else { colours.tint_on }))
            .child(words(name, 0.9).text_color(colours.soft).whitespace_nowrap())
            .when(!is_open, |one| one.child(long()))
            .when(is_open, |one| one.child(step("minus", false, cx)).child(long()).child(step("plus", true, cx)))
            .on_click(listens(cx, move |desk, cx| desk.change_length(id, cx)))
    };
    row()
        .flex_none()
        .gap(em(0.2))
        .p(em(0.25))
        .rounded(small_corners(MIDDLE))
        .bg(colours.tint)
        .child(one(FOCUS_LONG, "Focus", cx))
        .child(one(BREAK_LONG, "Break", cx))
        .child(one(LONG_BREAK, "Long break", cx))
        .child(
            row()
                .id("bell")
                .relative()
                .flex_none()
                .justify_center()
                .w(em(2.0))
                .h(em(1.75))
                .rounded(small_corners(SMALL))
                .cursor_pointer()
                .hover(|key| key.bg(colours.tint_on))
                .child(icon(if desk.has_bell() { "bell" } else { "bell-off" }, 0.95, if desk.has_bell() { colours.ink } else { colours.soft }))
                .on_click(listens(cx, |desk, cx| desk.ring_or_not(cx))),
        )
}

fn focus_side(h: f32, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let size = (h / f32::from(em(1.0)) - ROUND_DIAL).clamp(9.0, DIAL);
    let line = div().absolute().right_0().top(em(1.2)).bottom(em(1.2)).w(px(border().max(1.0))).bg(line_colour(1.0));
    column()
        .relative()
        .flex_none()
        .w(em(SIDE))
        .h_full()
        .items_center()
        .pt(em(1.5))
        .px(em(1.4))
        .pb(em(1.3))
        .child(line)
        .child(big_dial(size, desk))
        .child(keys(desk, cx).mt(em(1.3)))
        .child(div().flex_1())
        .child(lengths(desk, cx))
}

// ---- timers ----

fn bar(share: f32, high: f32, ink: Rgba) -> Div {
    div().w_full().flex_none().h(em(high)).rounded_full().bg(sheet().tint_on).child(div().h_full().w(relative(share.clamp(0.0, 1.0))).rounded_full().bg(ink))
}

pub(super) fn name_of(timer: &Timer) -> String {
    if timer.name.is_empty() { "Timer".into() } else { timer.name.clone() }
}

fn runs_key(timer: &Timer, wide: f32, cx: &mut Context<Desk>) -> Stateful<Div> {
    let is_paused = matches!(timer.runs, Runs::Left(_));
    let id = timer.id.clone();
    square(id_of("pause", &timer.id), if is_paused { "play" } else { "pause" }, wide).on_click(listens(cx, move |desk, cx| {
        let id = id.clone();
        desk.time_it(if is_paused { Timing::Resume { id } } else { Timing::Pause { id } }, cx);
    }))
}

fn timer_card(timer: &Timer, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let is_paused = matches!(timer.runs, Runs::Left(_));
    let is_left = left(timer.runs, Timestamp::now());
    let (ink, hue) = if is_paused { (colours.soft, colours.soft) } else { (colours.ink, colours.mark) };
    let ends = ends_at(timer.runs).map_or_else(String::new, |ends| format!(" · ends {ends}"));
    let id = timer.id.clone();
    card()
        .flex()
        .flex_col()
        .flex_none()
        .gap(em(0.45))
        .pt(em(0.6))
        .px(em(0.85))
        .pb(em(0.6))
        .child(row().items_baseline().gap(em(0.6)).child(one_line(strong(name_of(timer), 1.0)).flex_1()).child(figure(seconds(is_left), 1.55).text_color(ink)))
        .child(bar(is_left as f32 / timer.long.max(1) as f32, 0.26, hue))
        .child(
            row()
                .gap(em(0.3))
                .child(one_line(words(format!("{}{ends}", seconds(timer.long)), 0.9).text_color(colours.soft)).flex_1())
                .child(runs_key(timer, 1.8, cx))
                .child(square(id_of("stop", &timer.id), "stop", 1.8).on_click(listens(cx, move |desk, cx| desk.time_it(Timing::Stop { id: id.clone() }, cx)))),
        )
}

fn rang_at(rang: &Rang) -> String {
    let day = rang.at.to_zoned(jiff::tz::TimeZone::system()).date();
    let at = time_of(rang.at);
    if day == today() { format!("Rang at {at}") } else { format!("Rang on {} at {at}", region().day(day, true)) }
}

fn rung_card(rang: &Rang, cx: &mut Context<Desk>) -> Div {
    let (colours, nth) = (sheet(), rang.nth);
    column()
        .flex_none()
        .gap(em(0.45))
        .pt(em(0.6))
        .px(em(0.85))
        .pb(em(0.6))
        .rounded(small_corners(CARD))
        .bg(colours.top)
        .border(px(border().min(1.0) + 1.0))
        .border_color(colours.mark)
        .child(
            row().gap(em(0.6)).child(icon("bell", 1.0, colours.ink)).child(one_line(strong(rang.name.clone(), 1.0)).flex_1()).child(figure("0:00", 1.55).text_color(colours.mark)),
        )
        .child(
            row()
                .gap(em(0.35))
                .child(one_line(words(rang_at(rang), 0.9)).flex_1())
                .child(key(("again", nth as usize), Some("repeat"), "Again", Weighs::Plain).on_click(listens(cx, move |desk, cx| desk.again(nth, cx))))
                .child(key(("done", nth as usize), None, "Done", Weighs::Most).on_click(listens(cx, move |desk, cx| desk.done_with(nth, cx)))),
        )
}

fn heading(sign: &'static str, name: &'static str, many: usize) -> Div {
    let soft = sheet().soft;
    row()
        .flex_none()
        .gap(em(0.45))
        .px(em(0.1))
        .child(icon(sign, 0.82, soft))
        .child(strong(name, 0.86).text_color(soft).flex_1())
        .when(many > 0, |heading| heading.child(strong(many.to_string(), 0.86).text_color(soft)))
}

fn outline(id: &'static str, name: &'static str) -> Stateful<Div> {
    let colours = sheet();
    row()
        .id(id)
        .flex_none()
        .gap(em(0.5))
        .py(em(0.7))
        .px(em(0.85))
        .rounded(small_corners(CARD))
        .border(px(border().max(1.0)))
        .border_color(colours.edge)
        .cursor_pointer()
        .hover(|key| key.bg(colours.tint))
        .child(icon("plus", 0.95, colours.ink))
        .child(strong(name, 1.0))
}

fn timers(all: &Clock, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let rung: Vec<_> = desk.clock.rung().cloned().collect();
    let many = all.timers.len() + rung.len();
    let mut running: Vec<&Timer> = all.timers.iter().collect();
    // Those that ring first come first, and the paused ones last.
    running.sort_by_key(|timer| (matches!(timer.runs, Runs::Left(_)), left(timer.runs, Timestamp::now())));
    let cards: Vec<_> = rung.iter().map(|rang| rung_card(rang, cx)).collect();
    let cards: Vec<_> = cards.into_iter().chain(running.into_iter().map(|timer| timer_card(timer, cx))).collect();
    column().gap(em(0.5)).child(heading("timer", "Timers", many)).children(cards).when(many == 0, |list| {
        list.child(outline("new timer", "New timer").on_click(listens(cx, |desk, cx| desk.type_in_clock(Types::Add, cx))))
    })
}

// ---- reminders ----

fn day_named(day: Date) -> String {
    match days::between(today(), day) {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        _ => region().day(day, true),
    }
}

fn reminder_row(nth: usize, day: Date, one: &Kept<Reminder>, is_next: bool, high: f32, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let wide = if region().is_twelve { 4.6 } else { 3.2 };
    let opens = one.clone();
    row()
        .id(("reminder", nth))
        .flex_none()
        .w_full()
        .gap(em(0.6))
        .min_h(em(high))
        .py(em(0.2))
        .pl(em(0.4))
        .pr(em(0.5))
        .rounded(small_corners(MIDDLE))
        .cursor_pointer()
        .when(is_next, |row| row.bg(colours.tint))
        .hover(|row| row.bg(colours.tint))
        .child(strong(region().time(one.is.time), 0.9).flex_none().w(em(wide)).whitespace_nowrap().text_color(if is_next { colours.mark } else { colours.ink }))
        .child(
            column().flex_1().min_w_0().child(one_line(strong(one.is.name.clone(), 1.0))).children(one.is.every.filter(|_| high > 2.2).map(|every| {
                row().gap(em(0.3)).child(icon("repeat", 0.75, colours.soft)).child(words(often(every), 0.86).text_color(colours.soft))
            })),
        )
        .child(icon("bell", 0.9, colours.soft))
        .on_click(listens(cx, move |desk, cx| desk.open_reminder(day, &opens, cx)))
}

fn reminders(all: &Clock, cx: &mut Context<Desk>) -> Div {
    let coming = to_come(all);
    let mut list = column().gap(em(0.2)).child(heading("bell", "Reminders", coming.len()).mb(em(0.1)));
    if coming.is_empty() {
        return list.child(outline("new reminder", "New reminder").mt(em(0.2)).on_click(listens(cx, |desk, cx| desk.type_in_clock(Types::Add, cx))));
    }
    let mut last = None;
    for (nth, (day, one)) in coming.into_iter().enumerate() {
        if last != Some(day) {
            list = list.child(strong(day_named(day), 0.86).flex_none().mt(em(if nth == 0 { 0.1 } else { 0.45 })).ml(em(0.1)).mb(em(0.1)).text_color(sheet().soft));
            last = Some(day);
        }
        list = list.child(reminder_row(nth, day, one, nth == 0, 2.45, cx));
    }
    list
}

// ---- the line ----

fn typed(of: Types, hint: &'static str, wide: Option<f32>, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let is_typed = desk.clock.types == Some(of);
    box_to_type(is_typed)
        .id(("field", of as usize))
        .h(em(2.2))
        .min_w_0()
        .overflow_hidden()
        .cursor_text()
        .when_some(wide, |field, wide| field.w(em(wide)))
        .capture_any_mouse_down(cx.listener(move |desk, _: &MouseDownEvent, _, cx| desk.type_in_clock(of, cx)))
        .child(typed_line(desk.clock.field(of), hint, 1.0, is_typed, cx))
}

// What it will be, at the end of the line while it is typed.
fn says(will: &Will) -> (&'static str, String) {
    match will {
        Will::Timer { seconds: all, .. } => {
            let ends = Timestamp::now().saturating_add(jiff::SignedDuration::from_secs(*all as i64)).map(time_of).unwrap_or_default();
            ("timer", format!("{}, ends {ends}", seconds(*all)))
        }
        Will::Reminder(one) => {
            let every = one.every.map_or_else(String::new, |every| format!(", {}", often(every).to_lowercase()));
            ("bell", format!("{} at {}{every}", day_named(one.day), region().time(one.time)))
        }
        Will::Asks { .. } => ("bell", "When?".into()),
    }
}

fn line(desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    if let Some(ask) = &desk.clock.ask {
        return ask_box(ask, desk, cx).into_any_element();
    }
    let is_typed = desk.clock.types == Some(Types::Add);
    let will = desk.clock.will(cx);
    row()
        .id("the line")
        .flex_none()
        .w_full()
        .gap(em(0.55))
        .h(em(2.6))
        .pl(em(0.8))
        .pr(em(0.4))
        .rounded(small_corners(MIDDLE))
        .overflow_hidden()
        .cursor_text()
        .bg(if is_typed { colours.top } else { colours.tint })
        .border(px(border().min(1.0) + 1.0))
        .border_color(if is_typed { colours.mark } else { faint(colours.mark, 0.0) })
        .capture_any_mouse_down(cx.listener(|desk, _: &MouseDownEvent, _, cx| desk.type_in_clock(Types::Add, cx)))
        .child(icon("plus", 1.0, colours.ink))
        .child(div().flex_1().min_w_0().h_full().flex().font_weight(FontWeight::SEMIBOLD).child(typed_line(desk.clock.field(Types::Add), "Add a timer or a reminder", 1.0, is_typed, cx)))
        .children(will.map(|will| {
            let (sign, says) = says(&will);
            row()
                .flex_none()
                .gap(em(0.4))
                .child(icon(sign, 0.9, colours.soft))
                .child(words(says, 0.93).whitespace_nowrap().text_color(colours.soft))
                .child(key("add", None, if matches!(will, Will::Asks { .. }) { "Next" } else { "Add" }, Weighs::Most).ml(em(0.3)).on_click(listens(cx, |desk, cx| desk.add_to_clock(cx))))
        }))
        .into_any_element()
}

fn pick(id: usize, name: String, under: String, is_on: bool) -> Stateful<Div> {
    let colours = sheet();
    let ink = if is_on { ink_on(colours.mark) } else { colours.ink };
    column()
        .id(("pick", id))
        .flex_1()
        .min_w_0()
        .gap(em(0.1))
        .py(em(0.5))
        .px(em(0.7))
        .rounded(small_corners(MIDDLE))
        .cursor_pointer()
        .bg(if is_on { colours.mark } else { colours.tint })
        .when(!is_on, |pick| pick.hover(|pick| pick.bg(colours.tint_on)))
        .child(one_line(strong(name, 1.0).text_color(ink)))
        .child(words(under, 0.88).text_color(if is_on { faint(ink, 0.8) } else { colours.soft }))
}

fn ask_box(ask: &Asking, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let is_new = ask.id.is_none();
    let sign = if ask.is_timer { "timer" } else { "bell" };
    let said = row().w_full().gap(em(0.55)).child(icon(sign, 1.0, colours.mark));
    let said = if is_new {
        said.child(one_line(strong(ask.name.clone(), 1.0)).flex_1())
            .child(one_of("a timer", &[(false, "Reminder"), (true, "Timer")], ask.is_timer, |is| Box::new(listens(cx, move |desk, cx| desk.ask_for_timer(is, cx)))))
            .child(strong("2 of 2", 0.86).flex_none().text_color(colours.soft))
    } else {
        said.child(typed(Types::Name, "Its name", None, desk, cx).flex_1().font_weight(FontWeight::SEMIBOLD))
    };
    let picks: Vec<_> = if ask.is_timer {
        let is_typed = !desk.clock.typed(Types::Long, cx).is_empty();
        let ends = |minutes: u64| Timestamp::now().saturating_add(jiff::SignedDuration::from_mins(minutes as i64)).map(time_of).unwrap_or_default();
        MINUTES
            .iter()
            .enumerate()
            .map(|(nth, minutes)| {
                let minutes = *minutes;
                pick(nth, format!("{minutes} minutes"), format!("ends {}", ends(minutes)), ask.minutes == Some(minutes) && !is_typed)
                    .on_click(listens(cx, move |desk, cx| {
                        desk.ask_for_timer(true, cx);
                        desk.say_ask(|ask| ask.minutes = Some(minutes), cx);
                    }))
            })
            .collect()
    } else {
        ask.picks
            .iter()
            .enumerate()
            .map(|(nth, one)| {
                let far = days::between(today(), one.day);
                let time = region().time(one.time);
                let under = if far > 1 { format!("{}, {time}", region().day(one.day, true)) } else { time };
                pick(nth, one.name.clone(), under, ask.nth == Some(nth)).on_click(listens(cx, move |desk, cx| desk.pick_usual(nth, cx)))
            })
            .collect()
    };
    let another = ask.month.filter(|_| !ask.is_timer).map(|month| {
        let steps = |id: &'static str, is_on: bool, cx: &mut Context<Desk>| {
            step(id, is_on, true).on_click(listens(cx, move |desk, cx| desk.say_ask(|ask| ask.month = ask.month.map(|month| days::months_after(month, if is_on { 1 } else { -1 })), cx)))
        };
        let picked = ask.nth.is_none().then_some(ask.day);
        let days = mini(month, 1.75, false, |day| {
            let is_on = picked == Some(day);
            let can = day >= today();
            small_day(day, 1.75)
                .id(("day", day.day() as usize))
                .when(!can, |cell| cell.text_color(faint(colours.soft, 0.6)))
                .when(is_on, |cell| cell.bg(colours.mark).text_color(ink_on(colours.mark)))
                .when(can && !is_on, |cell| cell.hover(|cell| cell.bg(colours.tint_on)).when(day == today(), |cell| cell.border(em(0.1)).border_color(colours.mark)))
                .when(can, |cell| cell.cursor_pointer().on_click(listens(cx, move |desk, cx| desk.say_ask(|ask| (ask.nth, ask.day) = (None, day), cx))))
                .into_any_element()
        });
        row()
            .w_full()
            .items_start()
            .gap(em(1.2))
            .child(
                column()
                    .w(em(17.0))
                    .flex_none()
                    .gap(em(0.3))
                    .p(em(0.5))
                    .rounded(small_corners(MIDDLE))
                    .bg(colours.tint)
                    .child(
                        row()
                            .w_full()
                            .child(strong(format!("{} {}", days::month_name(month), month.year()), 0.93).flex_1())
                            .child(steps("month before", false, cx))
                            .child(steps("month after", true, cx)),
                    )
                    .child(days),
            )
            .child(column().gap(em(0.5)).pt(em(0.4)).child(figure(region().day(ask.day, false), 1.25)).child(typed(Types::Time, "9:00", Some(7.0), desk, cx)))
    });
    let is_open = another.is_some();
    let end = row()
        .w_full()
        .flex_wrap()
        .gap(em(0.6))
        .when(!is_new, |end| end.child(key("remove", None, "Remove", Weighs::Little).ml(em(-0.5)).text_color(colours.red).on_click(listens(cx, |desk, cx| desk.remove_reminder(cx)))))
        .when(!ask.is_timer, |end| end.child(one_of("every", &EVERY, ask.every, |every| Box::new(listens(cx, move |desk, cx| desk.say_ask(|ask| ask.every = every, cx))))))
        .when(ask.is_timer, |end| end.child(typed(Types::Long, "Or 1h 20", Some(9.0), desk, cx)))
        .child(div().flex_1())
        .when(!ask.is_timer, |end| {
            end.child(
                key("another day", Some("calendar"), if is_open { "The usual times" } else { "Another day" }, Weighs::Little)
                    .border(px(border().max(1.0)))
                    .border_color(colours.edge)
                    .on_click(listens(cx, |desk, cx| desk.pick_another_day(cx))),
            )
        })
        .child(key("keep", None, if is_new { "Add" } else { "Done" }, Weighs::Most).on_click(listens(cx, |desk, cx| desk.keep_ask(cx))));
    column()
        .flex_none()
        .w_full()
        .gap(em(0.7))
        .pt(em(0.8))
        .px(em(0.95))
        .pb(em(0.85))
        .rounded(small_corners(CARD))
        .bg(colours.top)
        .border(px(border().min(1.0) + 1.0))
        .border_color(colours.mark)
        .child(said)
        .child(figure(if ask.is_timer { "How long?" } else { "When?" }, 1.25))
        .when_else(is_open, |ask| ask.children(another), |ask| ask.child(row().w_full().gap(em(0.45)).children(picks)))
        .child(end)
}

// ---- other places ----

// Dark while it is night there.
fn face_of(place: &Place, now: &Zoned, size: f32) -> Option<(Div, String, String)> {
    let colours = sheet();
    let there = there(place, now)?;
    let hour = there.time.hour();
    let is_night = !(6..18).contains(&hour);
    let (under, ink) = if is_night { (blend(rgb(0x000000), colours.blue, 0.22), rgb(0xF4F2F7)) } else { (blend(rgb(0xFFFFFF), colours.yellow, 0.1), rgb(0x1B1A1E)) };
    let face = div().flex_none().size(em(size)).child(charts::face(days::minutes(there.time), under, ink, colours.edge, colours.mark));
    Some((face, region().time(there.time), there.off))
}

fn place_card(one: &Kept<Place>, now: &Zoned, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let id = one.id.clone();
    let is_open = desk.clock.place.as_ref() == Some(&one.id);
    let card = card().flex().flex_1().min_w_0().items_center().gap(em(0.7)).py(em(0.6)).px(em(0.8));
    if is_open {
        let gone = id.clone();
        return card
            .justify_between()
            .child(one_line(strong(one.is.name.clone(), 1.0)))
            .child(key("remove place", None, "Remove", Weighs::Little).text_color(colours.red).on_click(listens(cx, move |desk, cx| desk.remove_place(&gone, cx))))
            .on_mouse_down_out(cx.listener(move |desk, _: &MouseDownEvent, _, cx| {
                if desk.clock.place.as_ref() == Some(&id) {
                    desk.press_place(&id, cx);
                }
            }))
            .into_any_element();
    }
    let Some((face, time, off)) = face_of(&one.is, now, 3.1) else { return div().into_any_element() };
    card.id(id_of("place", &one.id))
        .cursor_pointer()
        .hover(|card| card.border_color(colours.edge))
        .child(face)
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(one_line(strong(one.is.name.clone(), 1.0)))
                .child(figure(time, if region().is_twelve { 1.15 } else { 1.35 }))
                .child(one_line(words(off, 0.86).text_color(colours.soft))),
        )
        .on_click(listens(cx, move |desk, cx| desk.press_place(&id, cx)))
        .into_any_element()
}

// The line for a town, with what there is by that name over it.
fn place_line(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let found = found(&desk.clock.typed(Types::Where, cx));
    let nth = desk.clock.nth.min(found.len().saturating_sub(1));
    let list = (!found.is_empty()).then(|| {
        over_page().absolute().bottom(em(2.6)).left_0().right_0().flex().flex_col().p(em(0.3)).children(found.into_iter().enumerate().map(|(at, (name, zone))| {
            let within = zone.split('/').next().unwrap_or_default().to_owned();
            row()
                .id(("town", at))
                .h(em(2.1))
                .px(em(0.6))
                .gap(em(0.5))
                .rounded(small_corners(SMALL))
                .cursor_pointer()
                .when(at == nth, |row| row.bg(colours.tint_on))
                .hover(|row| row.bg(colours.tint))
                .child(one_line(strong(name, 1.0)).flex_1())
                .child(words(within, 0.88).text_color(colours.soft))
                .on_click(listens(cx, move |desk, cx| desk.add_place(at, cx)))
        }))
    });
    div().relative().flex_1().min_w(em(12.0)).child(typed(Types::Where, "A town", None, desk, cx).w_full()).children(list)
}

fn places(all: &Clock, across: usize, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let now = Zoned::now();
    let is_typed = desk.clock.types == Some(Types::Where);
    let mut cards: Vec<AnyElement> = all.places.iter().map(|one| place_card(one, &now, desk, cx)).collect();
    let many = cards.len();
    // Where four of them fill the foot, the key for another is a small one beside them.
    let is_small = many > 0 && many % across == 0;
    let adds = |cx: &mut Context<Desk>| listens(cx, |desk, cx| desk.type_in_clock(Types::Where, cx));
    if is_typed {
        cards.push(place_line(desk, cx).into_any_element());
    } else if !is_small {
        cards.push(outline("add a place", "Add a place").flex_1().justify_center().min_h(em(if many == 0 { 3.0 } else { 4.6 })).on_click(adds(cx)).into_any_element());
    }
    let mut cards = cards.into_iter().peekable();
    let mut rows = Vec::new();
    while cards.peek().is_some() {
        let some: Vec<_> = cards.by_ref().take(across).collect();
        let empty = if rows.is_empty() && some.len() == 1 { 0 } else { across - some.len() };
        rows.push(row().w_full().items_stretch().gap(em(0.7)).children(some).children((0..empty).map(|_| div().flex_1())));
    }
    row()
        .flex_none()
        .w_full()
        .gap(em(0.4))
        .child(column().flex_1().min_w_0().gap(em(0.6)).children(rows))
        .when(is_small && !is_typed, |foot| foot.child(sign_key("add a place", "plus", 1.9, 0.9, false).on_click(adds(cx))))
}

// ---- all of it ----

pub fn full((w, h): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let page = div().w_full().h(px(h)).text_color(sheet().ink);
    let Some(all) = desk.clock_seen() else { return page.into_any_element() };
    if w < NARROW {
        return page.child(narrow(all, (w, h), desk, cx)).into_any_element();
    }
    let list = |id: &'static str, inside: Div| div().id(id).flex_1().min_w_0().h_full().overflow_y_scroll().child(inside.pb(em(0.4)));
    let side = column()
        .flex_1()
        .min_w_0()
        .h_full()
        .gap(em(0.9))
        .pt(em(0.9))
        .pr(em(1.3))
        .pb(em(1.2))
        .pl(em(1.5))
        .child(line(desk, cx))
        .child(row().w_full().flex_1().min_h_0().items_start().gap(em(1.5)).child(list("timers", timers(all, desk, cx))).child(list("reminders", reminders(all, cx))))
        .child(places(all, PLACES, desk, cx));
    page.flex().child(focus_side(h, desk, cx)).child(side).into_any_element()
}

fn narrow(all: &Clock, (w, h): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let unit = f32::from(em(1.0));
    let now = desk.dial_now();
    let size = (h / unit * 0.45).clamp(7.5, 12.5);
    let inside = column()
        .items_center()
        .gap(em(0.1))
        .child(what_it_is(0.9, desk))
        .child(figure(seconds(now.left), if now.left >= 3600 { 0.17 } else { 0.215 } * size))
        .child(dots(desk, 0.5, 0.35).mt(em(0.4)));
    let stretches = match now.done {
        0 => None,
        1 => Some("1 stretch done".to_owned()),
        done => Some(format!("{done} stretches done")),
    };
    let under = stretches.or_else(|| now.ends.clone().map(|ends| format!("ends {ends}")));
    let fold = row()
        .flex_none()
        .gap(em(1.2))
        .p(em(0.3))
        .child(dial(size, 7.0, true, desk).child(within(inside)))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .gap(em(0.15))
                .child(figure(if now.is_break { "Break" } else { "Focus" }, 1.35))
                .children(under.map(|under| words(under, 1.0).text_color(colours.soft)))
                .child(keys(desk, cx).mt(em(0.8)).flex_wrap()),
        );
    let has_two = w / unit > 34.0;
    let lists = if has_two {
        row().w_full().flex_none().items_start().gap(em(1.0)).child(timers(all, desk, cx).flex_1().min_w_0()).child(reminders(all, cx).flex_1().min_w_0())
    } else {
        column().w_full().flex_none().gap(em(1.0)).child(timers(all, desk, cx)).child(reminders(all, cx))
    };
    column()
        .id("clock")
        .size_full()
        .overflow_y_scroll()
        .gap(em(0.8))
        .pt(em(0.3))
        .px(em(1.1))
        .pb(em(1.0))
        .child(fold)
        .child(line(desk, cx))
        .child(lists)
        .child(row().flex_none().w_full().flex_wrap().child(lengths(desk, cx)))
        .child(places(all, if has_two { 3 } else { 2 }, desk, cx))
        .into_any_element()
}

// ---- on Home, and from the top bar ----

// The time without its AM or PM, and that beside it.
pub(super) fn time_apart() -> (String, Option<&'static str>) {
    let now = Zoned::now().time();
    let said = region().time(now);
    match said.split_once(' ') {
        Some((time, half)) => (time.to_owned(), Some(if half == "AM" { "AM" } else { "PM" })),
        None => (said, None),
    }
}

fn small_key(desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let now = desk.dial_now();
    let (sign, name, does) = match (now.runs, now.is_break, now.is_on && !now.waits()) {
        (true, true, _) => ("skip", "Focus now", Timing::SkipFocus),
        (true, false, _) => ("pause", "Pause", Timing::PauseFocus),
        (false, _, true) => ("play", "Go on", Timing::Focus),
        (false, _, false) => ("play", "Start", Timing::Focus),
    };
    key("focus", Some(sign), name, if now.runs { Weighs::Plain } else { Weighs::Most }).on_click(listens(cx, move |desk, cx| desk.time_it(does.clone(), cx)))
}

fn small_focus(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let now = desk.dial_now();
    let time = figure(seconds(now.left), if now.left >= 3600 { 0.95 } else { 1.15 });
    row()
        .w_full()
        .gap(em(0.75))
        .child(dial(5.6, 11.0, false, desk).child(within(div().child(time))))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .items_start()
                .gap(em(0.2))
                .child(strong(if now.is_break { "Break" } else { "Focus" }, 1.0))
                .when(now.is_on, |info| info.child(dots(desk, 0.45, 0.3)))
                .child(small_key(desk, cx).mt(em(0.3))),
        )
}

pub fn face(desk: &Desk, (w, h): (f32, f32), cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let Some(all) = desk.clock_seen() else { return div().into_any_element() };
    let unit = f32::from(em(1.0));
    let is_big = h / unit > 11.0 && w / unit > 14.0;
    let face = column().size_full().px(em(0.8)).pb(em(0.7)).text_color(colours.ink);
    if !is_big {
        return face.justify_center().child(small_focus(desk, cx)).into_any_element();
    }
    let (time, half) = time_apart();
    let date = region().day(today(), true);
    let now = Timestamp::now();
    let mut running: Vec<&Timer> = all.timers.iter().collect();
    running.sort_by_key(|timer| (matches!(timer.runs, Runs::Left(_)), left(timer.runs, now)));
    let coming = to_come(all);
    let fits = ((h / unit - 6.6) / 2.75).max(1.0) as usize;
    let rows: Vec<_> = running
        .iter()
        .take(fits)
        .map(|timer| {
            let is_paused = matches!(timer.runs, Runs::Left(_));
            let is_left = left(timer.runs, now);
            column()
                .flex_none()
                .w_full()
                .gap(em(0.2))
                .mt(em(0.65))
                .child(row().items_baseline().gap(em(0.5)).child(one_line(strong(name_of(timer), 1.0)).flex_1()).child(figure(seconds(is_left), 1.2).text_color(if is_paused { colours.soft } else { colours.ink })))
                .child(bar(is_left as f32 / timer.long.max(1) as f32, 0.24, if is_paused { colours.soft } else { colours.mark }))
        })
        .collect();
    let next = coming.first().map(|(day, one)| reminder_row(0, *day, one, true, 2.0, cx));
    face.pt(em(0.3))
        .child(
            row()
                .flex_none()
                .items_baseline()
                .gap(em(0.5))
                .child(figure(time, 2.6))
                .child(one_line(strong(half.map_or_else(|| date.clone(), |half| format!("{half} · {date}")), 1.0).text_color(colours.soft))),
        )
        .when_else(rows.is_empty(), |face| face.child(div().mt(em(0.8)).child(small_focus(desk, cx))), |face| face.children(rows))
        .child(div().flex_1())
        .children(next)
        .into_any_element()
}

fn hair() -> Div {
    div().flex_none().w_full().h(px(border().max(1.0))).mt(em(0.65)).mb(em(0.55)).bg(line_colour(1.0))
}

pub fn small(desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let (time, half) = time_apart();
    let panel = column()
        .w_full()
        .child(row().items_baseline().gap(em(0.3)).child(figure(time, 4.2).line_height(relative(1.0))).children(half.map(|half| strong(half, 1.5).text_color(colours.soft))))
        .child(strong(region().day(today(), false), 1.0).mt(em(0.2)).text_color(colours.soft));
    let Some(all) = desk.clock_seen() else { return panel.into_any_element() };
    let (dial_now, now) = (desk.dial_now(), Timestamp::now());
    let does = if dial_now.runs { Timing::PauseFocus } else { Timing::Focus };
    let focus = row()
        .flex_none()
        .w_full()
        .gap(em(0.75))
        .child(dial(3.4, 13.0, false, desk))
        .child(column().flex_1().min_w_0().child(strong(if dial_now.is_break { "Break" } else { "Focus" }, 1.0)).child(figure(seconds(dial_now.left), 1.35)))
        .when(dial_now.is_on, |line| line.child(dots(desk, 0.55, 0.45)))
        .child(square("focus".into(), if dial_now.runs { "pause" } else { "play" }, 1.95).on_click(listens(cx, move |desk, cx| desk.time_it(does.clone(), cx))));
    let mut running: Vec<&Timer> = all.timers.iter().collect();
    running.sort_by_key(|timer| (matches!(timer.runs, Runs::Left(_)), left(timer.runs, now)));
    let running: Vec<_> = running
        .into_iter()
        .take(5)
        .map(|timer| {
            let is_paused = matches!(timer.runs, Runs::Left(_));
            let is_left = left(timer.runs, now);
            let ink = if is_paused { colours.soft } else { colours.ink };
            column()
                .flex_none()
                .w_full()
                .pb(em(0.3))
                .child(
                    row()
                        .min_h(em(2.2))
                        .gap(em(0.6))
                        .child(one_line(strong(name_of(timer), 1.0)).flex_1())
                        .child(figure(seconds(is_left), 1.05).text_color(ink))
                        .child(runs_key(timer, 1.7, cx)),
                )
                .child(bar(is_left as f32 / timer.long.max(1) as f32, 0.22, if is_paused { colours.soft } else { colours.mark }))
        })
        .collect();
    let coming: Vec<_> = to_come(all);
    let mut last = None;
    let mut next = Vec::new();
    for (nth, (day, one)) in coming.into_iter().take(2).enumerate() {
        if last != Some(day) {
            next.push(strong(day_named(day), 0.86).flex_none().mt(em(0.2)).mb(em(0.1)).ml(em(0.1)).text_color(colours.soft).into_any_element());
            last = Some(day);
        }
        next.push(reminder_row(nth, day, one, nth == 0, 2.3, cx).into_any_element());
    }
    let here = Zoned::now();
    let places: Vec<_> = all
        .places
        .iter()
        .take(PLACES)
        .filter_map(|one| {
            let there = there(&one.is, &here)?;
            Some(
                column()
                    .flex_1()
                    .min_w_0()
                    .child(one_line(strong(one.is.name.clone(), 0.9)))
                    .child(strong(region().time(there.time), if region().is_twelve { 0.95 } else { 1.05 }).whitespace_nowrap())
                    .child(one_line(words(there.off, 0.82).text_color(colours.soft))),
            )
        })
        .collect();
    panel
        .child(hair())
        .child(focus)
        .when(!running.is_empty(), |panel| panel.child(hair()).children(running))
        .when(!next.is_empty(), |panel| panel.child(hair()).children(next))
        .when(!places.is_empty(), |panel| panel.child(hair()).child(row().w_full().items_start().gap(em(0.4)).children(places)))
        .into_any_element()
}

// ---- what rang ----

// In the corner under the bar, whatever else is open.
pub fn notices(wide: f32, desk: &Desk, cx: &mut Context<Desk>) -> Option<Div> {
    let can = desk.can_press_notices();
    let cards: Vec<_> = desk
        .notices()
        .into_iter()
        .map(|rang| {
            let colours = sheet();
            let nth = rang.nth;
            let came = ease(share(rang.came, NOTICE_MOVES));
            let shows = came * (1.0 - rang.left.map_or(0.0, |left| ease(share(left, NOTICE_MOVES))));
            let (sign, again) = match rang.is {
                Rings::Timer(_) => ("timer", Some("Again")),
                Rings::Reminder => ("bell", Some("In 10 minutes")),
                Rings::Focus => ("tomato", None),
                Rings::Came => ("book", None),
            };
            let is_long = rang.is == Rings::Came;
            let (says, more) = match rang.name.split_once(": ") {
                Some((says, more)) if is_long => (says.to_owned(), more.to_owned()),
                _ => (rang.name.clone(), time_of(rang.at)),
            };
            let says = figure(says, if is_long { 1.0 } else { 1.15 }).line_height(relative(1.4));
            let keys = row()
                .justify_end()
                .gap(em(0.4))
                .children(again.map(|again| key(("ring again", nth as usize), Some("repeat"), again, Weighs::Plain).on_click(listens(cx, move |desk, cx| desk.again(nth, cx)))))
                .child(key(("put away", nth as usize), None, "Done", Weighs::Most).on_click(listens(cx, move |desk, cx| desk.done_with(nth, cx))));
            panel().relative().w(px(wide)).left(px(30.0 * (1.0 - shows))).opacity(shows).occlude().shadow(shadow()).text_color(colours.ink).child(
                column()
                    .w_full()
                    .gap(em(0.6))
                    .py(em(0.8))
                    .px(em(0.95))
                    .child(
                        row()
                            .gap(em(0.7))
                            .when(is_long, |row| row.items_start())
                            .child(icon(sign, 1.3, colours.mark))
                            .child(column().flex_1().min_w_0().child(if is_long { says } else { one_line(says) }).child(words(more, 0.9).text_color(colours.soft))),
                    )
                    .when(can, |card| card.child(keys)),
            )
        })
        .collect();
    (!cards.is_empty()).then(|| column().gap(em(0.6)).children(cards))
}
