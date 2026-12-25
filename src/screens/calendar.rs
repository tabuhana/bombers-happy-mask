// The calendar, as it was drawn: the day in big letters with today under it, and the month, the week, the day or the year beside it.

use std::collections::HashMap;

use bombers_shared::parts::{Calendar, Event, Every, HABITS, Kept, MOODS, OnDay, Other, Piece, Todo};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Rgba, Stateful, Window, div, point, px, relative,
};
use jiff::civil::Date;

use crate::days;
use crate::desk::Desk;
use crate::desk::calendar::{Edit, EditTodo, Kind, Picks, Spot, Types, View, at_minute, began, is_on_now, lasts, of_day, to_do};
use crate::desk::moods::{time_now, today};
use crate::kit::*;
use crate::look::*;
use crate::region::region;
use crate::theme::{blend, faint};

const NARROW: f32 = 640.0;
const LOW: f32 = 400.0;
const RAIL: f32 = 18.5;
const HEAD: f32 = 3.2;
// The numbers of the weeks.
const WEEKS: f32 = 1.9;
const VIEWS: [(View, &str); 4] = [(View::Day, "Day"), (View::Week, "Week"), (View::Month, "Month"), (View::Year, "Year")];
const EVERY: [(Option<Every>, &str); 7] = [
    (None, "Once"),
    (Some(Every::Day), "Day"),
    (Some(Every::Weekday), "Weekdays"),
    (Some(Every::Week), "Week"),
    (Some(Every::TwoWeeks), "2 weeks"),
    (Some(Every::Month), "Month"),
    (Some(Every::Year), "Year"),
];
// The hours that show at first, if there is room for them.
const FROM: u32 = 8;
const HOURS_SHOWN: f32 = 14.0;
const LEAST_HOUR: f32 = 2.42;
// Shorter than this it is one line.
const SHORT: u32 = 60;

fn listens(cx: &Context<Desk>, does: impl Fn(&mut Desk, &mut Context<Desk>) + 'static) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |desk, _: &ClickEvent, _, cx| {
        cx.stop_propagation();
        does(desk, cx);
    })
}

fn big(text: impl Into<gpui::SharedString>, size: f32) -> Div {
    strong(text, size).font_family(display())
}

fn event_hue(event: &Event) -> Rgba {
    hue(event.colour, &event.name)
}

fn other_hue(other: &Other) -> Rgba {
    hue(other.colour, &other.name)
}

fn sign_of(section: &str) -> &'static str {
    match section {
        HABITS => "flame",
        MOODS => "smile",
        "clock" => "bell",
        "money" => "wallet",
        _ => "target",
    }
}

// A week or a month begins under a thin line.
fn hair(much: f32) -> Rgba {
    line_colour(much)
}

pub fn full(pane: u32, (w, h): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let page = &desk.calendar;
    let colours = sheet();
    let whole = div().w_full().h(px(h)).text_color(colours.ink);
    let Some(now) = desk.calendar_of(today().year()) else { return whole.into_any_element() };
    let shown = desk.calendar_of(page.at().year());
    let is_narrow = w < NARROW;
    if is_narrow || h < LOW {
        if let Some(edit) = &page.edit {
            return whole.child(div().id("the event").size_full().overflow_y_scroll().px(em(1.1)).pt(em(0.4)).pb(em(0.9)).child(editor_of(edit, desk, cx))).into_any_element();
        }
    }
    if h < LOW {
        return whole.child(low(now, w, desk, cx)).into_any_element();
    }
    let unit = f32::from(em(1.0));
    let main = |shown: &Calendar, w: f32, h: f32, cx: &mut Context<Desk>| match page.view {
        View::Month => month(shown, w, h, desk, cx),
        View::Week | View::Day => hours(pane, shown, w, h, desk, cx),
        View::Year => year(pane, shown, w, h, desk, cx),
    };
    if is_narrow {
        let room = (w - unit * 2.2, h - unit * (HEAD + 0.9));
        let is_month = page.view == View::Month;
        let inner = shown.map(|shown| if is_month { small_month(shown, desk, cx) } else { main(shown, room.0, room.1, cx) });
        return whole
            .child(
                column()
                    .id("calendar")
                    .size_full()
                    .overflow_y_scroll()
                    .px(em(1.1))
                    .pb(em(0.9))
                    .child(head(true, desk, cx))
                    .children(inner)
                    .when(is_month, |page| page.child(column().flex_none().mt(em(0.6)).child(line(desk, cx)).children(todays(now, false, desk, cx)))),
            )
            .into_any_element();
    }
    let has_rail = page.view == View::Month;
    let rail_wide = if has_rail { RAIL * unit } else { 0.0 };
    let left = if has_rail { 0.4 } else { 1.3 };
    let room = (w - rail_wide - unit * (left + 1.3), h - unit * (HEAD + 1.0));
    let editor = page.edit.as_ref().filter(|_| page.view == View::Day);
    let beside = if editor.is_some() { unit * 22.1 } else { 0.0 };
    let inner = shown.map(|shown| main(shown, room.0 - beside, room.1, cx));
    let editor = editor.map(|edit| div().id("the event").flex_none().w(em(21.0)).ml(em(1.1)).mt(em(0.2)).max_h_full().overflow_y_scroll().child(editor_of(edit, desk, cx)));
    whole
        .flex()
        .when(has_rail, |page| page.child(rail(now, desk, cx)))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .h_full()
                .pl(em(left))
                .pr(em(1.3))
                .pb(em(1.0))
                .child(head(false, desk, cx))
                .child(row().items_start().w_full().h(px(room.1)).child(div().flex_1().min_w_0().h_full().children(inner)).children(editor)),
        )
        .into_any_element()
}

// ---- the side ----

fn big_date(size: f32, has_year: bool) -> Div {
    let (now, colours) = (today(), sheet());
    let under = if has_year { format!("{} {}", days::month_name(now), now.year()) } else { days::month_name(now).into() };
    let small = size / 4.3;
    row()
        .flex_none()
        .gap(em(0.6))
        .child(big(now.day().to_string(), size).line_height(relative(0.95)))
        .child(
            column()
                .min_w_0()
                .gap(em(0.1))
                .child(big(days::WEEKDAYS[now.weekday().to_monday_zero_offset() as usize], 1.25 * small.clamp(0.84, 1.0)).line_height(relative(1.1)))
                .child(one_line(strong(under, small.clamp(0.9, 1.0)).text_color(colours.soft))),
        )
}

// How much of the year is gone.
fn gone() -> Div {
    let (now, colours) = (today(), sheet());
    let (nth, all) = (now.day_of_year(), now.days_in_year());
    row()
        .flex_none()
        .w_full()
        .gap(em(0.5))
        .child(div().flex_1().h(em(0.3)).rounded_full().bg(colours.tint_on).child(div().h_full().w(relative(f32::from(nth) / f32::from(all))).rounded_full().bg(colours.mark)))
        .child(words(format!("{nth} of {all}"), 0.86).whitespace_nowrap().text_color(colours.soft))
}

fn part(name: &'static str) -> Div {
    strong(name, 0.86).flex_none().mt(em(1.0)).mb(em(0.3)).ml(em(0.1)).text_color(sheet().soft)
}

fn rail(all: &Calendar, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    column()
        .id("today")
        .flex_none()
        .w(em(RAIL))
        .h_full()
        .overflow_y_scroll()
        .pt(em(0.7))
        .pr(em(0.9))
        .pb(em(1.0))
        .pl(em(1.3))
        .child(big_date(4.3, true))
        .child(gone().mt(em(0.7)).mb(em(0.8)))
        .child(line(desk, cx))
        .children(todays(all, true, desk, cx))
}

fn typed(of: Types, hint: &'static str, size: f32, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let is_typed = desk.calendar.types == Some(of);
    box_to_type(is_typed)
        .id(("field", of as usize))
        .h(em(2.3))
        .min_w_0()
        .overflow_hidden()
        .cursor_text()
        .capture_any_mouse_down(cx.listener(move |desk, _: &MouseDownEvent, _, cx| desk.type_in_calendar(of, cx)))
        .child(typed_line(desk.calendar.field(of), hint, size, is_typed, cx))
}

// The line that reads anything, and under it what it will be.
fn line(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let is_typed = desk.calendar.types == Some(Types::Add);
    let line = row()
        .id("the line")
        .flex_none()
        .w_full()
        .gap(em(0.5))
        .h(em(2.4))
        .px(em(0.7))
        .rounded(small_corners(MIDDLE))
        .overflow_hidden()
        .cursor_text()
        .bg(if is_typed { colours.top } else { colours.tint })
        .border(px(border().min(1.0) + 1.0))
        .border_color(if is_typed { colours.mark } else { faint(colours.mark, 0.0) })
        .capture_any_mouse_down(cx.listener(|desk, _: &MouseDownEvent, _, cx| desk.type_in_calendar(Types::Add, cx)))
        .child(icon("plus", 1.0, colours.ink))
        .child(div().flex_1().min_w_0().font_weight(FontWeight::SEMIBOLD).child(typed_line(desk.calendar.field(Types::Add), "Add", 1.0, is_typed, cx)));
    column().w_full().flex_none().child(line).children(desk.calendar.will(cx).map(|(all, kind, piece)| will(&all, kind, &piece, cx)))
}

fn will(all: &[Kind], kind: Kind, piece: &Piece, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let line = |sign: &'static str, says: String| row().gap(em(0.55)).child(icon(sign, 0.95, colours.soft)).child(one_line(words(says, 1.0)));
    let every = |every: Option<Every>| every.map(|every| line("repeat", often(every).into()));
    let (name, lines) = match piece {
        Piece::Event(event) => {
            let time = event.time.map(|time| event.until.map_or_else(|| region().time(time), |until| region().times(time, until)));
            let lines = [Some(line("calendar", region().day(event.day, false))), time.map(|time| line("time", time)), event.place.clone().map(|place| line("pin", place)), every(event.every)];
            (&event.name, lines)
        }
        Piece::Todo(todo) => (&todo.name, [todo.by.map(|by| line("calendar", format!("By {}", region().day(by, false)))), None, None, None]),
        Piece::Reminder(reminder) => {
            let lines = [Some(line("calendar", region().day(reminder.day, false))), Some(line("bell", region().time(reminder.time))), None, every(reminder.every)];
            (&reminder.name, lines)
        }
        _ => return div(),
    };
    let kinds: Vec<(Kind, &'static str)> =
        [(Kind::Event, "Event"), (Kind::Todo, "To-do"), (Kind::Reminder, "Reminder")].into_iter().filter(|(kind, _)| all.contains(kind)).collect();
    card()
        .flex()
        .flex_col()
        .gap(em(0.45))
        .mt(em(0.45))
        .py(em(0.75))
        .px(em(0.8))
        .child(row().child(one_of("kind", &kinds, kind, |kind| Box::new(listens(cx, move |desk, cx| desk.say_kind(kind, cx))))))
        .child(row().gap(em(0.5)).child(div().w(em(0.22)).h(em(1.3)).flex_none().rounded_full().bg(colours.mark)).child(one_line(big(name.clone(), 1.1))))
        .children(lines.into_iter().flatten())
        .child(
            row()
                .gap(em(0.4))
                .mt(em(0.2))
                .child(key("change", None, "Change", Weighs::Little).ml(em(-0.79)).on_click(listens(cx, |desk, cx| desk.change_line(cx))))
                .child(div().flex_1())
                .child(key("add", None, "Add", Weighs::Most).on_click(listens(cx, |desk, cx| desk.add_line(cx)))),
        )
}

fn often(every: Every) -> &'static str {
    match every {
        Every::Day => "Every day",
        Every::Weekday => "Every weekday",
        Every::Week => "Every week",
        Every::TwoWeeks => "Every two weeks",
        Every::Month => "Every month",
        Every::Year => "Every year",
    }
}

// How wide the times are at the left of a row.
fn times_wide() -> f32 {
    if region().is_twelve { 4.15 } else { 3.1 }
}

fn event_row(event: &OnDay<Event>, nth: usize, high: f32, is_short: bool, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let is_now = is_on_now(event);
    let ink = if is_now { colours.mark } else { colours.ink };
    let size = if region().is_twelve { 0.84 } else { 0.9 };
    let of = &event.is;
    let opens = event.clone();
    let time = column()
        .flex_none()
        .w(em(if is_short { times_wide() - 0.4 } else { times_wide() }))
        .child(strong(of.time.map_or_else(|| "All day".into(), |time| region().time(time)), size).text_color(ink).whitespace_nowrap())
        .children(of.until.filter(|_| of.time.is_some() && !is_short).map(|until| words(region().time(until), size).text_color(if is_now { ink } else { colours.soft }).whitespace_nowrap()));
    row()
        .id(("event", nth))
        .flex_none()
        .w_full()
        .gap(em(0.5))
        .min_h(em(high))
        .py(em(if is_short { 0.1 } else { 0.3 }))
        .pl(em(0.35))
        .pr(em(0.45))
        .rounded(small_corners(MIDDLE))
        .cursor_pointer()
        .when(is_now, |row| row.bg(colours.tint))
        .hover(|row| row.bg(colours.tint))
        .child(time)
        .child(named(of.name.clone(), of.place.clone().filter(|_| !is_short), event_hue(of)))
        .when(of.every.is_some() && !is_short, |row| row.child(icon("repeat", 0.9, colours.soft)))
        .on_click(listens(cx, move |desk, cx| {
            desk.show_calendar(cx);
            desk.open_event(&opens, cx);
        }))
}

fn named(name: String, under: Option<String>, hue: Rgba) -> Div {
    column()
        .relative()
        .flex_1()
        .min_w_0()
        .pl(em(0.7))
        .child(div().absolute().left_0().top(em(0.15)).bottom(em(0.15)).w(em(0.22)).rounded_full().bg(hue))
        .child(one_line(strong(name, 1.0)))
        .children(under.map(|under| one_line(words(under, 0.86).text_color(sheet().soft))))
}

fn other_row(other: &Other) -> Div {
    let (colours, hue) = (sheet(), other_hue(other));
    let is_done = other.time.is_none() && other.section == HABITS;
    let time = match other.time {
        Some(time) => strong(region().time(time), 0.9).whitespace_nowrap(),
        None => row().justify_end().pr(em(0.15)).child(icon(sign_of(&other.section), 0.95, hue)),
    };
    row()
        .flex_none()
        .w_full()
        .gap(em(0.5))
        .min_h(em(2.2))
        .pl(em(0.35))
        .pr(em(0.45))
        .child(time.flex_none().w(em(times_wide())))
        .child(named(other.name.clone(), None, hue))
        .when(is_done, |row| row.child(icon("tick", 0.95, hue)))
        .when(other.time.is_some(), |row| row.child(icon(sign_of(&other.section), 0.95, colours.soft)))
}

fn by_when(by: Date) -> String {
    let now = today();
    match days::between(now, by) {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        -30..=30 => region().day(by, true),
        _ => region().day_and_month(by, true),
    }
}

fn todo_box(todo: &Kept<Todo>, id: impl Into<gpui::ElementId>, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let is_done = todo.is.done.is_some();
    let ticks = todo.clone();
    row()
        .id(id)
        .flex_none()
        .justify_center()
        .size(em(1.3))
        .rounded_full()
        .cursor_pointer()
        .when_else(is_done, |tick| tick.bg(colours.mark).child(icon("tick", 0.8, ink_on(colours.mark))), |tick| {
            tick.border(em(0.13)).border_color(colours.edge).hover(|tick| tick.border_color(colours.mark))
        })
        .on_click(listens(cx, move |desk, cx| desk.tick_todo(&ticks, cx)))
}

fn todo_row(todo: &Kept<Todo>, nth: usize, has_by: bool, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    if let Some(edit) = desk.calendar.todo.as_ref().filter(|edit| edit.id.as_ref() == Some(&todo.id)) {
        return todo_editor(edit, desk, cx).into_any_element();
    }
    let is_done = todo.is.done.is_some();
    let is_late = !is_done && todo.is.by.is_some_and(|by| by < today());
    let opens = todo.clone();
    let by = todo.is.by.filter(|_| !is_done).map(by_when).or_else(|| todo.is.list.clone().filter(|_| !is_done));
    row()
        .id(("todo", nth))
        .flex_none()
        .w_full()
        .gap(em(0.55))
        .min_h(em(2.2))
        .py(em(0.2))
        .pl(em(0.55))
        .pr(em(0.45))
        .rounded(small_corners(MIDDLE))
        .cursor_pointer()
        .hover(|row| row.bg(colours.tint))
        .child(todo_box(todo, ("tick", nth), cx))
        .child(one_line(if is_done { words(todo.is.name.clone(), 1.0).line_through().text_color(colours.soft) } else { strong(todo.is.name.clone(), 1.0) }).flex_1())
        .when(has_by, |row| {
            row.children(by.map(|by| {
                words(by, 0.86).whitespace_nowrap().text_color(if is_late { colours.red } else { colours.soft }).when(is_late, |by| by.font_weight(FontWeight::SEMIBOLD))
            }))
        })
        .on_click(listens(cx, move |desk, cx| {
            desk.show_calendar(cx);
            desk.edit_todo(Some(opens.id.clone()), opens.is.clone(), cx);
        }))
        .into_any_element()
}

fn todays(all: &Calendar, has_others: bool, desk: &Desk, cx: &mut Context<Desk>) -> Vec<AnyElement> {
    let now = today();
    let mut rows = vec![part("Today").into_any_element()];
    let events: Vec<_> = of_day(all, now).collect();
    if events.is_empty() {
        rows.push(words("Nothing on today", 1.0).px(em(0.5)).py(em(0.4)).text_color(sheet().soft).into_any_element());
    }
    rows.extend(events.into_iter().enumerate().map(|(nth, event)| event_row(event, nth, 2.55, false, cx).into_any_element()));
    let others: Vec<_> = all.others.iter().filter(|other| other.day == now && has_others).collect();
    if !others.is_empty() {
        rows.push(part("From the other parts").into_any_element());
        rows.extend(others.into_iter().map(|other| other_row(other).into_any_element()));
    }
    let todos = to_do(all);
    let new = desk.calendar.todo.as_ref().filter(|todo| todo.id.is_none());
    if !todos.is_empty() || new.is_some() {
        rows.push(part("To do").into_any_element());
        rows.extend(new.map(|new| todo_editor(new, desk, cx).into_any_element()));
        rows.extend(todos.into_iter().enumerate().map(|(nth, todo)| todo_row(todo, nth, true, desk, cx)));
    }
    rows
}

fn todo_editor(edit: &EditTodo, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let by = edit.is.by.map_or_else(|| "Any day".into(), |by| region().day(by, false));
    card()
        .flex_none()
        .flex()
        .flex_col()
        .gap(em(0.6))
        .p(em(0.8))
        .my(em(0.3))
        .child(typed(Types::Todo, "What to do", 1.0, desk, cx).w_full())
        .child(line_of("calendar", picks_key("by", by, Picks::By, desk, cx)))
        .children(picker(Picks::By, edit.is.by, Some("Any day"), desk, cx))
        .child(line_of("list", typed(Types::List, "A list", 1.0, desk, cx).flex_1()))
        .child(
            row()
                .gap(em(0.4))
                .when(edit.id.is_some(), |keys| {
                    keys.child(key("remove", None, "Remove", Weighs::Little).ml(em(-0.79)).text_color(colours.red).on_click(listens(cx, |desk, cx| desk.remove_todo(cx))))
                })
                .child(div().flex_1())
                .when(edit.id.is_none(), |keys| keys.child(key("cancel", None, "Cancel", Weighs::Little).on_click(listens(cx, |desk, cx| desk.close_edit(cx)))))
                .child(key("keep", None, if edit.id.is_some() { "Done" } else { "Add" }, Weighs::Most).on_click(listens(cx, |desk, cx| desk.keep_todo(cx)))),
        )
}

fn line_of(sign: &'static str, is: impl IntoElement) -> Div {
    row().w_full().gap(em(0.5)).child(icon(sign, 1.0, sheet().soft)).child(is)
}

// ---- the head of the big side ----

fn head(is_narrow: bool, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let (page, colours) = (&desk.calendar, sheet());
    let at = page.at();
    let views = VIEWS.map(|(view, name)| {
        let is_on = page.view == view;
        row()
            .id(name)
            .h(em(2.0))
            .px(em(if is_narrow { 0.6 } else { 0.8 }))
            .rounded(small_corners(SMALL))
            .cursor_pointer()
            .text_color(if is_on { colours.ink } else { colours.soft })
            .when(is_on, |key| key.bg(colours.tint_on))
            .when(!is_on, |key| key.hover(|key| key.bg(colours.tint)))
            .child(strong(name, 0.93))
            .on_click(listens(cx, move |desk, cx| desk.look_at_days(view, cx)))
    });
    let week = days::week_of(at);
    let when = match page.view {
        View::Day => region().day(at, is_narrow),
        View::Week => region().days(week, days::after(week, 6)),
        View::Month if is_narrow && at.year() == today().year() => days::month_name(at).into(),
        View::Month => format!("{} {}", days::month_name(at), at.year()),
        View::Year => at.year().to_string(),
    };
    row()
        .flex_none()
        .w_full()
        .h(em(HEAD))
        .gap(em(0.6))
        .child(row().gap(em(0.15)).children(views))
        .child(div().flex_1())
        .when(page.view == View::Week && !is_narrow, |head| head.child(strong(format!("Week {}", days::week_number(week)), 0.93).text_color(colours.soft)))
        .child(
            row()
                .flex_none()
                .gap(em(0.3))
                .child(step("before", false, true).on_click(listens(cx, |desk, cx| desk.step_days(-1, cx))))
                .child(strong(when, 1.0).whitespace_nowrap())
                .child(step("after", true, true).on_click(listens(cx, |desk, cx| desk.step_days(1, cx)))),
        )
        .when(!desk.shows_today(), |head| head.child(key("to today", None, "Today", Weighs::Plain).on_click(listens(cx, |desk, cx| desk.go_to_today(cx)))))
}

// ---- the month ----

// The weeks it needs, five or six of them.
fn weeks_of(month: Date) -> Vec<Vec<Date>> {
    days::month(month).chunks(7).filter(|week| week.iter().any(|day| day.month() == month.month())).map(<[Date]>::to_vec).collect()
}

fn is_long(event: &OnDay<Event>) -> bool {
    event.is.last_day.is_some_and(|last| last > event.is.day)
}

fn dots(hues: impl IntoIterator<Item = Rgba>, size: f32) -> Div {
    row().flex_none().gap(em(0.2)).children(hues.into_iter().map(|hue| dot(size, hue)))
}

// A short line of an event in a small place.
fn pill(time: Option<String>, name: String, hue: Rgba) -> Div {
    let colours = sheet();
    let is_whole_day = time.is_none();
    row()
        .flex_none()
        .w_full()
        .h(em(1.24))
        .gap(em(0.3))
        .px(em(0.3))
        .rounded(small_corners(SMALL * 0.7))
        .overflow_hidden()
        .when(is_whole_day, |pill| pill.bg(blend(colours.top, hue, 0.24)))
        .when(!is_whole_day, |pill| pill.child(dot(0.35, hue)))
        .children(time.map(|time| words(time, 0.8).whitespace_nowrap().text_color(colours.soft)))
        .child(one_line(strong(name, 0.82)))
}

struct Bar {
    from: usize,
    to: usize,
    line: usize,
    event: OnDay<Event>,
}

// What goes over several days of that week, each on a line of its own.
fn bars_of(all: &Calendar, week: &[Date]) -> Vec<Bar> {
    let mut stretches: Vec<(usize, usize, &OnDay<Event>)> = Vec::new();
    for (nth, day) in week.iter().enumerate() {
        for event in of_day(all, *day).filter(|event| is_long(event)) {
            match stretches.iter_mut().find(|(_, to, known)| known.id == event.id && *to + 1 == nth) {
                Some((_, to, _)) => *to = nth,
                None => stretches.push((nth, nth, event)),
            }
        }
    }
    let lines = days::lines(&stretches.iter().map(|(from, to, _)| (week[*from], week[*to])).collect::<Vec<_>>());
    stretches.into_iter().zip(lines).map(|((from, to, event), line)| Bar { from, to, line, event: event.clone() }).collect()
}

fn day_number(day: Date, is_in: bool, size: f32) -> Div {
    let colours = sheet();
    let is_today = day == today();
    row()
        .flex_none()
        .justify_center()
        .size(em(1.6 * size))
        .rounded_full()
        .when(is_today, |number| number.bg(colours.mark).text_color(ink_on(colours.mark)))
        .when(!is_in && !is_today, |number| number.text_color(colours.soft))
        .child(if is_in { strong(day.day().to_string(), 0.9 * size) } else { words(day.day().to_string(), 0.9 * size) })
}

fn month(all: &Calendar, w: f32, h: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let (page, colours) = (&desk.calendar, sheet());
    let of = days::first_of(page.at());
    let weeks = weeks_of(of);
    let unit = f32::from(em(1.0));
    let names_high = 1.4;
    let high = (h - unit * names_high) / weeks.len() as f32;
    let wide = (w - unit * WEEKS) / 7.0;
    // Under the number of the day and over the dots.
    let fits = (((high / unit) - 1.75 - 0.75) / 1.36).floor().max(0.0) as usize;
    let ghost = page.will(cx).and_then(|(_, _, piece)| match piece {
        Piece::Event(event) => Some((event.day, event.time, event.name)),
        Piece::Todo(todo) => todo.by.map(|by| (by, None, todo.name)),
        Piece::Reminder(reminder) => Some((reminder.day, Some(reminder.time), reminder.name)),
        _ => None,
    });
    let names = row().flex_none().h(em(names_high)).items_start().child(div().flex_none().w(em(WEEKS))).children(
        days::in_order(days::NAMES).map(|name| strong(name, 0.8).flex_1().min_w_0().pl(em(0.45)).text_color(colours.soft)),
    );
    let mut rows = Vec::new();
    for week in weeks {
        let bars = bars_of(all, &week);
        let mut cells = Vec::new();
        for (nth, day) in week.iter().enumerate() {
            let day = *day;
            let taken = bars.iter().filter(|bar| (bar.from..=bar.to).contains(&nth)).map(|bar| bar.line + 1).max().unwrap_or(0);
            let events: Vec<_> = of_day(all, day).filter(|event| !is_long(event)).collect();
            let new = ghost.as_ref().filter(|(on, ..)| *on == day);
            let room = fits.saturating_sub(taken + usize::from(new.is_some()));
            let shown = if events.len() > room { room.saturating_sub(1) } else { events.len() };
            let more = events.len() - shown;
            let pills = events.iter().take(shown).enumerate().map(|(nth, event)| {
                let opens = (*event).clone();
                pill(event.is.time.map(|time| region().time_short(time)), event.is.name.clone(), event_hue(&event.is))
                    .id(("event", nth))
                    .cursor_pointer()
                    .hover(|pill| pill.bg(blend(colours.top, event_hue(&event.is), 0.34)))
                    .on_click(listens(cx, move |desk, cx| desk.open_event(&opens, cx)))
                    .into_any_element()
            });
            let mut pills: Vec<_> = pills.collect();
            // What it will be stands where it will stand.
            if let Some((_, time, name)) = new {
                let at = events.iter().take(shown).take_while(|event| event.is.time <= *time).count();
                let new = pill(time.map(|time| region().time_short(time)), name.clone(), colours.mark)
                    .bg(blend(colours.top, colours.mark, 0.12))
                    .border(px(border().min(1.0)))
                    .border_color(colours.mark);
                pills.insert(at, new.into_any_element());
            }
            let others: Vec<Rgba> = all.others.iter().filter(|other| other.day == day).map(other_hue).take(8).collect();
            let is_on = page.on == Some(day);
            cells.push(
                column()
                    .id(("day", day.day_of_year() as usize))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .p(em(0.3))
                    .gap(em(0.12))
                    .overflow_hidden()
                    .cursor_pointer()
                    .when(nth > 0, |cell| cell.border_l(px(border().min(1.0))).border_color(hair(0.45)))
                    .when(days::is_weekend(day), |cell| cell.bg(faint(colours.tint, 0.45 * colours.tint.a)))
                    .when(is_on, |cell| cell.bg(colours.tint))
                    .child(day_number(day, day.month() == of.month(), 1.0))
                    .child(div().flex_none().h(em(1.36 * taken as f32)))
                    .children(pills)
                    .when(more > 0, |cell| cell.child(strong(format!("{more} more"), 0.82).flex_none().px(em(0.3)).text_color(colours.soft)))
                    .when(!others.is_empty(), |cell| cell.child(div().flex_1()).child(dots(others, 0.38).pl(em(0.3)).pb(em(0.1))))
                    .when(is_on, |cell| {
                        cell.child(
                            sign_key("add here", "plus", 1.6, 0.85, true)
                                .absolute()
                                .right(em(0.3))
                                .top(em(0.3))
                                .on_click(listens(cx, move |desk, cx| desk.new_on(day, None, cx))),
                        )
                    })
                    .on_hover(cx.listener(move |desk, is_on: &bool, _, cx| {
                        if *is_on {
                            desk.point_at_day(Some(day), cx);
                        } else if desk.calendar.on == Some(day) {
                            desk.point_at_day(None, cx);
                        }
                    }))
                    .on_click(listens(cx, move |desk, cx| desk.open_day(day, cx))),
            );
        }
        let bars = bars.into_iter().filter(|bar| bar.line < fits.max(1)).enumerate().map(|(nth, bar)| {
            let hue = event_hue(&bar.event.is);
            row()
                .id(("long", nth))
                .absolute()
                .left(px(unit * (WEEKS + 0.25) + wide * bar.from as f32))
                .w(px(wide * (bar.to - bar.from + 1) as f32 - unit * 0.5))
                .top(em(2.02 + 1.36 * bar.line as f32))
                .h(em(1.24))
                .px(em(0.4))
                .rounded(small_corners(SMALL * 0.7))
                .overflow_hidden()
                .cursor_pointer()
                .bg(blend(colours.top, hue, 0.32))
                .hover(|bar| bar.bg(blend(colours.top, hue, 0.42)))
                .child(one_line(strong(bar.event.is.name.clone(), 0.82)))
                .on_click(listens(cx, move |desk, cx| desk.open_event(&bar.event, cx)))
        });
        let bars: Vec<_> = bars.collect();
        rows.push(
            row()
                .relative()
                .flex_none()
                .w_full()
                .h(px(high))
                .items_stretch()
                .border_t(px(border().min(1.0)))
                .border_color(hair(0.7))
                .child(strong(days::week_number(week[0]).to_string(), 0.78).flex_none().w(em(WEEKS)).pt(em(0.42)).text_color(colours.soft))
                .children(cells)
                .children(bars),
        );
    }
    column().size_full().child(names).children(rows).into_any_element()
}

// Where there is little room the events are only dots.
fn small_month(all: &Calendar, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let of = days::first_of(desk.calendar.at());
    let names = row().flex_none().h(em(1.4)).child(div().flex_none().w(em(WEEKS))).children(
        days::in_order(days::LETTERS).map(|name| strong(name, 0.8).flex_1().pl(em(0.5)).text_color(colours.soft)),
    );
    let weeks = weeks_of(of).into_iter().map(|week| {
        let number = strong(days::week_number(week[0]).to_string(), 0.78).flex_none().w(em(WEEKS)).pt(em(0.42)).text_color(colours.soft);
        let cells = week.into_iter().map(|day| {
            let hues: Vec<Rgba> = of_day(all, day).map(|event| event_hue(&event.is)).take(6).collect();
            column()
                .id(("day", day.day_of_year() as usize))
                .flex_1()
                .min_w_0()
                .p(em(0.25))
                .gap(em(0.2))
                .cursor_pointer()
                .when(days::is_weekend(day), |cell| cell.bg(faint(colours.tint, 0.45 * colours.tint.a)))
                .hover(|cell| cell.bg(colours.tint))
                .child(day_number(day, day.month() == of.month(), 0.95))
                .child(dots(hues, 0.42).flex_wrap().pl(em(0.35)))
                .on_click(listens(cx, move |desk, cx| desk.open_day(day, cx)))
        });
        let cells: Vec<_> = cells.collect();
        row().w_full().flex_none().h(em(3.5)).items_stretch().border_t(px(border().min(1.0))).border_color(hair(0.7)).child(number).children(cells)
    });
    let weeks: Vec<_> = weeks.collect();
    column().w_full().flex_none().child(names).children(weeks).into_any_element()
}

// ---- the hours ----

struct Block<'a> {
    event: &'a OnDay<Event>,
    from: u32,
    to: u32,
}

// With what goes on from the evening before.
fn blocks_of(all: &Calendar, day: Date) -> Vec<Block<'_>> {
    let before = of_day(all, days::after(day, -1)).filter_map(|event| {
        let until = days::minutes(event.is.until?);
        let goes_on = days::minutes(event.is.time?) >= until && until > 0;
        goes_on.then_some(Block { event, from: 0, to: until })
    });
    let on = of_day(all, day).filter_map(|event| lasts(&event.is).map(|(from, to)| Block { event, from, to }));
    before.chain(on).collect()
}

fn hours(pane: u32, all: &Calendar, w: f32, h: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let (page, colours) = (&desk.calendar, sheet());
    let is_week = page.view == View::Week;
    let shown: Vec<Date> = if is_week { (0..7).map(|nth| days::after(days::week_of(page.at()), nth)).collect() } else { vec![page.at()] };
    let unit = f32::from(em(1.0));
    let now = today();
    let gutter = unit * if region().is_twelve { 3.7 } else { 3.2 };
    let many = shown.len() as f32;
    let wide = (w - gutter) / many;
    let edit = page.edit.as_ref();

    let names = is_week.then(|| {
        row().flex_none().w_full().h(em(2.6)).child(div().flex_none().w(px(gutter))).children(shown.iter().map(|day| {
            let day = *day;
            let is_today = day == now;
            row()
                .id(("name", day.day() as usize))
                .flex_1()
                .min_w_0()
                .gap(em(0.4))
                .pl(em(0.4))
                .cursor_pointer()
                .child(strong(days::NAMES[day.weekday().to_monday_zero_offset() as usize], 0.86).text_color(if is_today { colours.mark } else { colours.soft }))
                .child(day_number(day, true, 1.1))
                .on_click(listens(cx, move |desk, cx| desk.open_day(day, cx)))
        }))
    });

    // What has no time: whole days, what is due, and in the day also what the other parts have on it.
    let mut most = 0;
    let strips: Vec<Div> = shown
        .iter()
        .map(|day| {
            let mut chips: Vec<AnyElement> = Vec::new();
            for (nth, event) in of_day(all, *day).filter(|event| event.is.time.is_none()).enumerate() {
                let opens = event.clone();
                chips.push(
                    pill(None, event.is.name.clone(), event_hue(&event.is))
                        .when(!is_week, |chip| chip.w_auto())
                        .id(("whole", nth))
                        .cursor_pointer()
                        .on_click(listens(cx, move |desk, cx| desk.open_event(&opens, cx)))
                        .into_any_element(),
                );
            }
            for (nth, todo) in all.todos.iter().filter(|todo| todo.is.done.map_or(todo.is.by == Some(*day), |done| done == *day)).enumerate() {
                let is_done = todo.is.done.is_some();
                let is_late = !is_done && todo.is.by.is_some_and(|by| by < now);
                let ink = if is_late { colours.red } else if is_done { colours.soft } else { colours.ink };
                let ticks = todo.clone();
                chips.push(
                    chip_line("todo", todo.is.name.clone(), if is_late { colours.red } else { colours.mark }, ink)
                        .when(is_done, |chip| chip.line_through())
                        .id(("due", nth))
                        .cursor_pointer()
                        .on_click(listens(cx, move |desk, cx| desk.tick_todo(&ticks, cx)))
                        .into_any_element(),
                );
            }
            if !is_week {
                chips.extend(all.others.iter().filter(|other| other.day == *day && other.time.is_none()).map(|other| {
                    let sign = if other.section == HABITS { "tick" } else { sign_of(&other.section) };
                    chip_line(sign, other.name.clone(), other_hue(other), colours.ink).into_any_element()
                }));
            }
            most = most.max(chips.len());
            let strip = div().flex().flex_1().min_w_0().p(em(0.25)).children(chips);
            if is_week { strip.flex_col().gap(em(0.15)) } else { strip.flex_wrap().gap(em(0.35)) }
        })
        .collect();
    let strip = (most > 0).then(|| {
        row()
            .flex_none()
            .w_full()
            .items_start()
            .min_h(em(2.15))
            .max_h(em(6.5))
            .overflow_hidden()
            .border_t(px(border().min(1.0)))
            .border_color(hair(0.7))
            .child(row().flex_none().w(px(gutter)).h(em(2.15)).justify_end().pr(em(0.55)).child(icon("todo", 0.9, colours.soft)))
            .children(strips)
    });

    // An hour is as high as fourteen of them fit, and never too low to read.
    let above = unit * (if is_week { 2.6 } else { 0.0 } + if most > 0 { 2.15_f32.max(1.4 * if is_week { most as f32 } else { 1.0 }).min(6.5) } else { 0.0 });
    let hour = ((h - above) / HOURS_SHOWN).max(LEAST_HOUR * unit);
    let y = |minute: u32| minute as f32 / 60.0 * hour;
    if page.goes_to_now.take() {
        let first = blocks_of(all, page.at()).iter().map(|block| block.from / 60).filter(|_| !is_week).min().unwrap_or(FROM);
        page.hours.set_offset(point(px(0.0), px((unit * 0.7 - y(first.min(FROM) * 60)).min(0.0))));
    }
    let lines = (1..24).map(|nth| div().absolute().left(px(gutter)).right_0().top(px(y(nth * 60))).h(px(border().clamp(0.6, 1.0))).bg(hair(0.4)));
    let gutter_names = (1..24_i8).map(|nth| {
        let name = words(region().hour(nth), 0.78).whitespace_nowrap().text_color(colours.soft).line_height(relative(1.0));
        div().absolute().left_0().w(px(gutter - unit * 0.55)).top(px(y(nth as u32 * 60) - unit * 0.4)).flex().justify_end().child(name)
    });
    let columns = shown.iter().enumerate().map(|(nth, day)| {
        let day = *day;
        let blocks = blocks_of(all, day);
        let lanes = days::lanes(&blocks.iter().map(|block| (block.from, block.to)).collect::<Vec<_>>());
        let drawn = blocks.iter().zip(lanes).enumerate().map(|(at, (block, lane))| {
            let event = &block.event.is;
            let hue = event_hue(event);
            let is_open = edit.is_some_and(|edit| edit.id.as_ref() == Some(&block.event.id) && edit.on == block.event.day);
            let is_short = block.to - block.from < SHORT;
            let time = event.time.unwrap_or_default();
            let title = if is_short { format!("{} {}", region().time_short(time), event.name) } else { event.name.clone() };
            let mut says = event.until.map_or_else(|| region().time(time), |until| region().times(time, until));
            if let Some(place) = &event.place {
                says = format!("{says}, {place}");
            }
            let opens = block.event.clone();
            let share = 1.0 / lane.of as f32;
            div()
                .id(("block", at))
                .absolute()
                .top(px(y(block.from) + 1.0))
                .h(px((y(block.to) - y(block.from) - 2.0).max(unit * 0.9)))
                .left(relative(share * lane.nth as f32))
                .w(relative(share))
                .pl(em(0.2))
                .pr(em(0.25))
                .child(
                    column()
                        .relative()
                        .size_full()
                        .rounded(small_corners(SMALL))
                        .overflow_hidden()
                        .cursor_pointer()
                        .bg(blend(colours.top, hue, 0.24))
                        .hover(|block| block.bg(blend(colours.top, hue, 0.34)))
                        .when(is_open, |block| block.border(em(0.13)).border_color(colours.ink))
                        .when(is_short, |block| block.justify_center())
                        .pl(em(0.52))
                        .pr(em(0.39))
                        .when(!is_short, |block| block.pt(em(0.22)))
                        .child(div().absolute().left_0().top_0().bottom_0().w(em(0.2)).bg(hue))
                        .child(one_line(strong(title, 0.86)).line_height(relative(1.27)).flex_none())
                        .when(!is_short, |block| block.child(one_line(words(says, 0.86).text_color(colours.soft)).line_height(relative(1.27)).flex_none())),
                )
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(listens(cx, move |desk, cx| desk.open_event(&opens, cx)))
                .into_any_element()
        });
        let drawn: Vec<AnyElement> = drawn.collect();
        // One that is being made: while it is pulled, and while it still has no name of its own.
        let new = page.pull.filter(|pull| pull.day == day).map(|pull| pull.times()).or_else(|| {
            let edit = edit.filter(|edit| edit.id.is_none() && edit.on == day)?;
            lasts(&desk.event_made(cx).unwrap_or_else(|_| edit.is.clone()))
        });
        let new = new.map(|(from, to)| {
            column()
                .absolute()
                .left(em(0.2))
                .right(em(0.25))
                .top(px(y(from) + 1.0))
                .h(px(y(to) - y(from) - 2.0))
                .rounded(small_corners(SMALL))
                .overflow_hidden()
                .bg(blend(colours.top, colours.mark, 0.16))
                .border(px(border().max(1.0)))
                .border_color(colours.mark)
                .pl(em(0.52))
                .pt(em(0.15))
                .child(one_line(strong("New event", 0.86).text_color(colours.mark)).line_height(relative(1.27)).flex_none())
                .child(one_line(words(region().times(at_minute(from), at_minute(to)), 0.86).text_color(colours.soft)).line_height(relative(1.27)).flex_none())
                .child(div().flex_1())
                .child(row().flex_none().justify_center().pb(em(0.2)).child(div().w(em(1.4)).h(em(0.2)).rounded_full().bg(colours.mark)))
        });
        let reminders = all.others.iter().filter(|other| other.day == day && other.section == "clock").filter_map(|other| Some((other, other.time?))).map(|(other, time)| {
            let hue = other_hue(other);
            div().absolute().left(em(0.2)).right(em(0.25)).top(px(y(days::minutes(time)))).h_0().border_t(px(1.5)).border_dashed().border_color(hue).child(
                row()
                    .absolute()
                    .right(em(0.3))
                    .top(em(-0.75))
                    .gap(em(0.3))
                    .px(em(0.35))
                    .py(em(0.05))
                    .rounded(small_corners(SMALL * 0.7))
                    .bg(colours.top)
                    .child(icon("bell", 0.7, hue))
                    .child(strong(format!("{} {}", region().time_short(time), other.name), 0.82).whitespace_nowrap()),
            )
        });
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .when(nth > 0 || is_week, |column| column.border_l(px(border().min(1.0))).border_color(hair(0.45)))
            .when(is_week && days::is_weekend(day), |column| column.bg(faint(colours.tint, 0.45 * colours.tint.a)))
            .children(drawn)
            .children(new)
            .children(reminders)
    });
    let columns: Vec<_> = columns.collect();
    let at_now = y(days::minutes(time_now()));
    let line = 0.13 * unit;
    let nows = shown.iter().any(|day| (days::between(*day, now)).abs() <= 7).then(|| {
        let strong_at = shown.iter().position(|day| *day == now);
        let faint_one = div().absolute().left(px(gutter)).right_0().top(px(at_now - line / 2.0)).h(px(line)).bg(faint(colours.mark, 0.35));
        let strong_one = strong_at.map(|nth| {
            let left = gutter + wide * nth as f32;
            div().absolute().left(px(left)).w(px(wide)).top(px(at_now - line / 2.0)).h(px(line)).bg(colours.mark).child(
                div().absolute().left(em(-0.35)).top(px(line / 2.0 - unit * 0.35)).size(em(0.7)).rounded_full().bg(colours.mark),
            )
        });
        div().child(faint_one).children(strong_one)
    });

    let spots = page.spots.clone();
    let tells = page.spots.clone();
    let of_pull = page.pull;
    let minute = move |mouse: gpui::Point<gpui::Pixels>| {
        let at = spots.borrow().get(&(pane, Spot::Hours)).copied()?;
        let minute = ((f32::from(mouse.y) - at.y) / hour * 60.0).max(0.0) as u32;
        let nth = ((f32::from(mouse.x) - at.x - gutter) / wide).floor();
        Some((nth, minute))
    };
    let (begins, goes) = (minute.clone(), minute);
    let grid = div()
        .id("the hours")
        .relative()
        .flex()
        .w_full()
        .h(px(hour * 24.0))
        .child(measured(move |at| _ = tells.borrow_mut().insert((pane, Spot::Hours), at)))
        .children(lines)
        .child(div().relative().flex_none().w(px(gutter)).h_full().children(gutter_names))
        .children(columns)
        .children(nows)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |desk, press: &MouseDownEvent, _, cx| {
                let Some((nth, minute)) = begins(press.position).filter(|(nth, _)| *nth >= 0.0) else { return };
                if let Some(day) = shown.get(nth as usize) {
                    desk.begin_pull(*day, minute, cx);
                }
            }),
        )
        .on_mouse_move(cx.listener(move |desk, mouse: &MouseMoveEvent, _, cx| {
            if mouse.pressed_button == Some(MouseButton::Left)
                && desk.calendar.pull.is_some()
                && let Some((_, minute)) = goes(mouse.position)
            {
                desk.pull_to(minute, cx);
            }
        }))
        .on_mouse_up(MouseButton::Left, cx.listener(|desk, _: &MouseUpEvent, _, cx| desk.end_pull(cx)))
        .when(of_pull.is_some(), |grid| grid.on_mouse_up_out(MouseButton::Left, cx.listener(|desk, _: &MouseUpEvent, _, cx| desk.end_pull(cx))));
    column()
        .size_full()
        .children(names)
        .children(strip)
        .child(
            div()
                .id("hours")
                .flex_1()
                .min_h_0()
                .w_full()
                .border_t(px(border().min(1.0)))
                .border_color(hair(0.7))
                .overflow_y_scroll()
                .track_scroll(&page.hours)
                .child(grid),
        )
        .into_any_element()
}

fn chip_line(sign: &'static str, name: String, hue: Rgba, ink: Rgba) -> Div {
    row()
        .flex_none()
        .max_w_full()
        .h(em(1.4))
        .gap(em(0.3))
        .px(em(0.33))
        .rounded(small_corners(SMALL * 0.7))
        .overflow_hidden()
        .bg(sheet().tint)
        .text_color(ink)
        .child(icon(sign, 0.72, hue))
        .child(one_line(strong(name, 0.82)))
}

// ---- an event, open ----

fn picks_key(id: &'static str, says: String, picks: Picks, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    box_to_type(desk.calendar.picks == Some(picks))
        .id(id)
        .flex_1()
        .min_w_0()
        .h(em(2.3))
        .cursor_pointer()
        .hover(|key| key.border_color(sheet().mark))
        .child(one_line(strong(says, 1.0)))
        .on_click(listens(cx, move |desk, cx| desk.pick_from(picks, cx)))
}

// A small month to pick a day from, under what it is for. `none` is what it is called to pick no day.
fn picker(picks: Picks, picked: Option<Date>, none: Option<&'static str>, desk: &Desk, cx: &mut Context<Desk>) -> Option<Div> {
    if desk.calendar.picks != Some(picks) {
        return None;
    }
    let colours = sheet();
    let of = desk.calendar.picks_in;
    let head = row()
        .w_full()
        .child(strong(format!("{} {}", days::month_name(of), of.year()), 0.93).flex_1())
        .child(step("month before", false, true).on_click(listens(cx, |desk, cx| desk.step_picks(-1, cx))))
        .child(step("month after", true, true).on_click(listens(cx, |desk, cx| desk.step_picks(1, cx))));
    let days = mini(of, 1.75, false, |day| {
        let is_on = picked == Some(day);
        small_day(day, 1.75)
            .id(("pick", day.day() as usize))
            .cursor_pointer()
            .when_else(is_on, |cell| cell.bg(colours.mark).text_color(ink_on(colours.mark)), |cell| {
                cell.hover(|cell| cell.bg(colours.tint_on)).when(day == today(), |cell| cell.border(em(0.1)).border_color(colours.mark))
            })
            .on_click(listens(cx, move |desk, cx| desk.pick_day(picks, Some(day), cx)))
            .into_any_element()
    });
    let none = none.map(|none| row().justify_end().child(key("no day", None, none, Weighs::Plain).on_click(listens(cx, move |desk, cx| desk.pick_day(picks, None, cx)))));
    Some(column().w_full().gap(em(0.4)).p(em(0.5)).rounded(small_corners(MIDDLE)).bg(colours.tint).child(head).child(days).children(none))
}

fn editor_of(edit: &Edit, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let is = &edit.is;
    let name = desk.calendar.typed(Types::Name, cx);
    let can = desk.event_made(cx).is_ok();
    let first = began(is, edit.on);
    let last = is.last_day.map(|last| days::after(first, days::between(is.day, last)));
    let ends = is.ends.map_or_else(|| "Never ends".into(), |ends| format!("Ends on {}", region().day(ends, true)));
    let end = match (&edit.id, edit.asks) {
        (Some(_), true) => row()
            .flex_wrap()
            .gap(em(0.3))
            .child(key("only this", None, "Only this day", Weighs::Little).text_color(colours.red).ml(em(-0.79)).on_click(listens(cx, |desk, cx| desk.remove_event(Some(true), cx))))
            .child(key("all of them", None, "All of them", Weighs::Little).text_color(colours.red).on_click(listens(cx, |desk, cx| desk.remove_event(Some(false), cx))))
            .child(div().flex_1())
            .child(key("keep it", None, "Keep", Weighs::Plain).on_click(listens(cx, |desk, cx| desk.remove_event(None, cx)))),
        _ => row()
            .gap(em(0.4))
            .when(edit.id.is_some(), |end| {
                end.child(key("delete", None, "Delete", Weighs::Little).text_color(colours.red).ml(em(-0.79)).on_click(listens(cx, |desk, cx| desk.remove_event(None, cx))))
            })
            .child(div().flex_1())
            .child(key("cancel", None, "Cancel", Weighs::Little).on_click(listens(cx, |desk, cx| desk.close_edit(cx))))
            .child(
                key("done", None, if edit.id.is_some() { "Done" } else { "Add" }, if can { Weighs::Most } else { Weighs::Plain })
                    .when(!can, |key| key.text_color(colours.soft).cursor_default())
                    .on_click(listens(cx, |desk, cx| desk.keep_event(cx))),
            ),
    };
    let last_day = match last {
        Some(last) => picks_key("last day", region().day(last, true), Picks::LastDay, desk, cx).into_any_element(),
        None => sign_key("more days", "plus", 2.3, 0.9, false).on_click(listens(cx, |desk, cx| desk.pick_from(Picks::LastDay, cx))).into_any_element(),
    };
    let day = region().day(first, last.is_some());
    card()
        .flex_none()
        .flex()
        .flex_col()
        .gap(em(0.7))
        .p(em(0.9))
        .child(typed(Types::Name, "What it is", 1.15, desk, cx).h(em(2.5)).w_full().font_family(display()).font_weight(FontWeight::SEMIBOLD))
        .child(line_of("calendar", row().flex_1().min_w_0().gap(em(0.35)).child(picks_key("day", day, Picks::Day, desk, cx)).when(last.is_some(), |line| line.child("–")).child(last_day)))
        .children(picker(Picks::Day, Some(edit.on), None, desk, cx))
        .children(picker(Picks::LastDay, last, Some("One day"), desk, cx))
        .child(line_of(
            "time",
            row().flex_1().min_w_0().gap(em(0.35)).child(typed(Types::From, "All day", 1.0, desk, cx).w(em(6.0))).child("–").child(typed(Types::Until, "", 1.0, desk, cx).w(em(6.0))),
        ))
        .child(line_of("pin", typed(Types::Place, "Where", 1.0, desk, cx).flex_1()))
        .child(pick_hue("hue", hue(is.colour, &name), 1.4, |colour| Box::new(listens(cx, move |desk, cx| desk.say_colour(colour, cx)))))
        .child(row().items_start().w_full().gap(em(0.5)).child(div().pt(em(0.5)).child(icon("repeat", 1.0, colours.soft))).child(repeats(is.every, cx)))
        .when(is.every.is_some(), |card| card.child(line_of("calendar", picks_key("ends", ends, Picks::Ends, desk, cx))).children(picker(Picks::Ends, is.ends, Some("Never ends"), desk, cx)))
        .child(end)
}

// More of them than fit on a line.
fn repeats(picked: Option<Every>, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    div().flex().flex_wrap().flex_1().min_w_0().p(em(0.18)).rounded(small_corners(MIDDLE)).bg(colours.tint).children(EVERY.map(|(every, name)| {
        let is_on = every == picked;
        row()
            .id(name)
            .h(em(1.72))
            .px(em(0.6))
            .rounded(small_corners(SMALL))
            .cursor_pointer()
            .text_color(if is_on { colours.ink } else { colours.soft })
            .when(is_on, |key| key.bg(colours.card))
            .hover(|key| key.text_color(colours.ink))
            .child(strong(name, 0.9).whitespace_nowrap())
            .on_click(listens(cx, move |desk, cx| desk.say_every(every, cx)))
    }))
}

// ---- the year ----

fn small_day(day: Date, high: f32) -> Div {
    row().justify_center().size(em(high)).rounded_full().child(words(day.day().to_string(), high * 0.48).line_height(relative(1.0)))
}

// A month in little: only the days that are in it, under their letters.
fn mini(of: Date, high: f32, has_weeks: bool, mut draw: impl FnMut(Date) -> AnyElement) -> Div {
    let colours = sheet();
    let side = |says: String| row().flex_none().justify_center().w(em(1.7)).h(em(high)).child(strong(says, high * 0.42).text_color(colours.soft));
    let names = row().w_full().when(has_weeks, |row| row.child(side(String::new()))).children(
        days::in_order(days::LETTERS).map(|name| row().flex_1().justify_center().h(em(high * 0.8)).child(strong(name, high * 0.43).text_color(colours.soft))),
    );
    let mut weeks = Vec::new();
    for week in weeks_of(of) {
        let number = days::week_number(week[0]).to_string();
        let mut cells = Vec::new();
        for day in week {
            let cell = (day.month() == of.month()).then(|| draw(day));
            cells.push(row().flex_1().justify_center().h(em(high)).children(cell));
        }
        weeks.push(row().w_full().when(has_weeks, |row| row.child(side(number))).children(cells));
    }
    column().w_full().gap(em(high * 0.09)).child(names).children(weeks)
}

fn how_full(all: &Calendar) -> HashMap<Date, usize> {
    let mut full = HashMap::new();
    all.events.iter().for_each(|event| *full.entry(event.day).or_default() += 1);
    full
}

// As strong as it is full.
fn strong_day(day: Date, many: usize, high: f32) -> Div {
    let (colours, now) = (sheet(), today());
    let shows = match many {
        0 => 0.0,
        1 => 0.22,
        2 => 0.45,
        _ => 0.72,
    };
    let on = blend(colours.top, colours.mark, shows);
    small_day(day, high)
        .when(day == now, |cell| cell.bg(colours.mark).text_color(ink_on(colours.mark)).font_weight(FontWeight::BOLD))
        .when(day != now && many > 0, |cell| cell.bg(on).text_color(if many > 2 { ink_on(on) } else { colours.ink }))
        .when(day < now && many == 0, |cell| cell.text_color(colours.soft))
}

fn year(pane: u32, all: &Calendar, w: f32, h: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let (page, colours) = (&desk.calendar, sheet());
    let of = page.at().year();
    let now = today();
    let unit = f32::from(em(1.0));
    let across = if w < 520.0 { 2 } else if w < 760.0 { 3 } else { 4 };
    let gap = if across == 4 { 1.8 } else { 1.2 };
    let high = 1.62 * 0.78;
    let full = how_full(all);
    let mut months = Vec::new();
    for nth in 1..=12_i8 {
        let first = jiff::civil::date(of, nth, 1);
        let days = mini(first, high, false, |day| {
            strong_day(day, full.get(&day).copied().unwrap_or(0), high)
                .id(("day", day.day_of_year() as usize))
                .cursor_pointer()
                .when(page.on == Some(day), |cell| cell.border(em(0.13)).border_color(colours.ink))
                .on_hover(cx.listener(move |desk, is_on: &bool, _, cx| {
                    if *is_on {
                        desk.point_at_day(Some(day), cx);
                    } else if desk.calendar.on == Some(day) {
                        desk.point_at_day(None, cx);
                    }
                }))
                .on_click(listens(cx, move |desk, cx| desk.open_day(day, cx)))
                .into_any_element()
        });
        let is_now = (of, nth) == (now.year(), now.month());
        let spots = page.spots.clone();
        months.push(
            column()
                .flex_1()
                .min_w_0()
                .child(strong(days::month_name(first), 0.93).mb(em(0.35)).ml(em(0.15)).when(is_now, |name| name.text_color(colours.mark)))
                .child(div().relative().child(measured(move |at| _ = spots.borrow_mut().insert((pane, Spot::Month(nth)), at))).child(days)),
        );
    }
    let mut months = months.into_iter();
    let mut rows = Vec::new();
    for _ in 0..12 / across {
        rows.push(row().w_full().flex_none().items_start().gap(em(gap)).children(months.by_ref().take(across)));
    }
    // What is on under the mouse. It lies over all of the months.
    let spots = page.spots.borrow();
    let said = page.on.filter(|on| on.year() == of).and_then(|on| {
        let (all_of_it, month) = (spots.get(&(pane, Spot::Year))?, spots.get(&(pane, Spot::Month(on.month())))?);
        let nth = days::between(days::week_of(days::first_of(on)), on) as f32;
        let (column_nth, week) = (nth % 7.0, (nth / 7.0).floor());
        let x = month.x - all_of_it.x + month.w * (column_nth + 0.5) / 7.0;
        let top = month.y - all_of_it.y + unit * high * (0.8 + 0.09 + week * 1.09);
        let events = of_day(all, on).map(|event| {
            row()
                .gap(em(0.45))
                .child(dot(0.45, event_hue(&event.is)))
                .child(words(event.is.name.clone(), 0.93).whitespace_nowrap())
                .children(event.is.time.map(|time| words(region().time(time), 0.93).text_color(colours.soft)))
        });
        Some(peek((x, top), all_of_it.w, column().gap(em(0.1)).child(strong(region().day(on, false), 0.93)).children(events)))
    });
    drop(spots);
    let tells = page.spots.clone();
    div()
        .id("the year")
        .w_full()
        .h(px(h))
        .overflow_y_scroll()
        .child(
            column()
                .relative()
                .w_full()
                .child(measured(move |at| _ = tells.borrow_mut().insert((pane, Spot::Year), at)))
                .when(of == now.year(), |year| year.child(gone().mb(em(0.9))))
                .child(column().w_full().gap(em(1.1)).children(rows))
                .children(said),
        )
        .into_any_element()
}

// ---- where there is little height ----

fn low(all: &Calendar, w: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let now = today();
    // With no room beside each other, what is to do comes under the days.
    let is_narrow = w < f32::from(em(30.0));
    let todos: Vec<_> = to_do(all).into_iter().take(3).enumerate().map(|(nth, todo)| todo_row(todo, nth, false, desk, cx)).collect();
    let to_do = (!todos.is_empty()).then(|| column().flex_none().w_full().child(part("To do")).children(todos));
    let today_rows: Vec<_> = of_day(all, now).enumerate().map(|(nth, event)| event_row(event, nth, 2.25, false, cx)).collect();
    let tomorrow: Vec<_> = of_day(all, days::after(now, 1)).enumerate().map(|(nth, event)| event_row(event, 100 + nth, 2.25, false, cx)).collect();
    let nothing = |rows: &[Stateful<Div>], says: &'static str| rows.is_empty().then(|| words(says, 1.0).px(em(0.5)).py(em(0.3)).text_color(sheet().soft));
    let (no_today, no_tomorrow) = (nothing(&today_rows, "Nothing on today"), nothing(&tomorrow, "Nothing on tomorrow"));
    let right = column()
        .id("the days")
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_y_scroll()
        .child(part("Today").mt(px(0.0)))
        .children(no_today)
        .children(today_rows)
        .child(part("Tomorrow"))
        .children(no_tomorrow)
        .children(tomorrow);
    if is_narrow {
        return column().size_full().pt(em(0.4)).px(em(1.2)).child(big_date(2.9, false).mb(em(0.6))).child(right.children(to_do).pb(em(0.9))).into_any_element();
    }
    let left = column().flex_none().w(em(12.5)).child(big_date(4.3, false)).child(gone().mt(em(0.7))).children(to_do);
    row().items_stretch().size_full().gap(em(1.2)).pt(em(0.4)).pr(em(1.2)).pb(em(0.9)).pl(em(1.3)).child(left).child(right).into_any_element()
}

// ---- on Home, and from the top bar ----

// Those of today that are still to come, or else the next ones after it.
fn next(all: &Calendar, many: usize) -> Vec<&OnDay<Event>> {
    let (now, minute) = (today(), days::minutes(time_now()));
    let is_left = |event: &&OnDay<Event>| event.day == now && lasts(&event.is).is_none_or(|(_, until)| until > minute);
    all.events.iter().filter(is_left).take(many).collect()
}

pub fn face(desk: &Desk, (w, h): (f32, f32), cx: &mut Context<Desk>) -> AnyElement {
    let Some(all) = desk.calendar_of(today().year()) else { return div().into_any_element() };
    let unit = f32::from(em(1.0));
    let (w, h) = (w / unit, h / unit);
    let is_big = h > 11.0 && w > 13.0;
    let above = if is_big { 9.6 } else { 3.2 };
    let rows: Vec<_> = next(all, ((h - above) / 2.0).max(1.0) as usize).into_iter().enumerate().map(|(nth, event)| event_row(event, nth, 1.9, true, cx)).collect();
    let is_empty = rows.is_empty();
    let face = column().size_full().px(em(0.8)).pb(em(0.6)).text_color(sheet().ink);
    let face = if is_big {
        let full = how_full(all);
        let high = ((w - 3.3) / 7.0).min((h - 4.4) / 7.0).clamp(1.3, 2.1);
        face.child(mini(days::first_of(today()), high, true, |day| strong_day(day, full.get(&day).copied().unwrap_or(0), high).into_any_element()))
    } else {
        face.child(big_date(2.9, false))
    };
    face.child(div().flex_1())
        .children(rows)
        .when(is_empty && !is_big, |face| {
            let adds = cx.listener(|desk, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                desk.show_calendar(cx);
                desk.type_in_calendar(Types::Add, cx);
            });
            face.child(row().justify_end().child(key("add", Some("plus"), "Add", Weighs::Plain).on_click(adds)))
        })
        .into_any_element()
}

pub fn small(desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let now = today();
    let Some(all) = desk.calendar_of(now.year()) else { return div().h(em(20.0)).into_any_element() };
    let colours = sheet();
    let full = how_full(all);
    let days = mini(days::first_of(now), 1.75, true, |day| {
        let is_busy = full.contains_key(&day);
        let cell = if day == now { strong_day(day, 0, 1.75) } else { small_day(day, 1.75).when(day < now, |cell| cell.text_color(colours.soft)) };
        cell.relative()
            .id(("day", day.day() as usize))
            .cursor_pointer()
            .when(day != now, |cell| cell.hover(|cell| cell.bg(colours.tint_on)))
            .when(is_busy && day != now, |cell| cell.child(div().absolute().bottom(em(0.05)).left_0().right_0().flex().justify_center().child(dot(0.27, colours.mark))))
            .on_click(listens(cx, move |desk, cx| {
                desk.show_calendar(cx);
                desk.open_day(day, cx);
            }))
            .into_any_element()
    });
    let rows: Vec<_> = of_day(all, now).enumerate().map(|(nth, event)| event_row(event, nth, 2.3, false, cx)).collect();
    column()
        .w_full()
        .child(big_date(4.8, true))
        .child(gone().mt(em(0.65)).mb(em(0.7)))
        .child(days)
        .when(!rows.is_empty(), |panel| {
            panel.child(div().w_full().h(px(border().clamp(0.6, 1.0))).mt(em(0.7)).mb(em(0.35)).bg(colours.edge)).child(
                column().id("today").max_h(em(14.0)).overflow_y_scroll().children(rows),
            )
        })
        .into_any_element()
}
