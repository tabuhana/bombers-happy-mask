// Habits, as it was drawn: today's to tick beside the year of all of them, a square for each day.

use std::collections::HashMap;

use bombers_shared::Colour;
use bombers_shared::parts::{HabitDay, HabitDays, Habits};
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, Div, FontWeight, MouseDownEvent, MouseMoveEvent, Rgba, ScrollEvent, Stateful, Window, div, px, relative};
use jiff::civil::{Date, date};

use crate::charts::{self, Heat, Squares};
use crate::days::{self, Year};
use crate::desk::Desk;
use crate::desk::habits::{COMES, Making, Types, aim_is, aim_on, amount_on, is_counted};
use crate::desk::moods::today;
use crate::kit::*;
use crate::look::*;
use crate::region::region;
use crate::theme::{blend, faint};

const NARROW: f32 = 640.0;
const LOW: f32 = 400.0;
// The side of today, and so many weeks where there isn't room for the whole year.
const SIDE: f32 = 21.0;
const NINE_MONTHS: i64 = 39;
const BIGGEST: f32 = 16.0;
// The names of the days beside the squares, and of the months over them.
const NAMES: f32 = 2.05;
const MONTHS: f32 = 1.25;

fn listens(cx: &Context<Desk>, does: impl Fn(&mut Desk, &mut Context<Desk>) + 'static) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |desk, _: &ClickEvent, _, cx| {
        cx.stop_propagation();
        does(desk, cx);
    })
}

fn big(text: impl Into<gpui::SharedString>, size: f32) -> Div {
    strong(text, size).font_family(display())
}

fn hue_is(habit: &HabitDays) -> Rgba {
    hue(habit.habit.is.colour, &habit.habit.is.name)
}

// How many of them are met today.
fn met(all: &Habits, desk: &Desk) -> usize {
    all.habits.iter().filter(|habit| desk.is_met_today(habit)).count()
}

fn sum(all: &Habits, desk: &Desk) -> String {
    format!("{} of {} done", met(all, desk), all.habits.len())
}

pub fn full(pane: u32, (w, h): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let page = div().w_full().h(px(h)).text_color(sheet().ink);
    let Some(all) = desk.habits_of(today().year()) else { return page.into_any_element() };
    if h < LOW {
        return page.child(low(all, w, desk, cx)).into_any_element();
    }
    if w < NARROW {
        let map = column().w_full().flex_none().pt(em(0.4)).px(em(1.3)).pb(em(1.0)).child(map(pane, w - f32::from(em(2.6)), true, desk, cx));
        return page.child(column().id("habits").size_full().overflow_y_scroll().child(todays(all, true, desk, cx)).child(map)).into_any_element();
    }
    let side = f32::from(em(SIDE));
    let map = map(pane, w - side - f32::from(em(2.2)), false, desk, cx);
    page.flex()
        .child(div().id("today").w(px(side)).h_full().flex_none().overflow_y_scroll().child(todays(all, false, desk, cx)))
        .child(div().id("the year").flex_1().min_w_0().h_full().overflow_y_scroll().pt(em(0.9)).pr(em(1.6)).pb(em(1.0)).pl(em(0.6)).child(map))
        .into_any_element()
}

// ---- today ----

fn todays(all: &Habits, is_narrow: bool, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let many = all.habits.len();
    let done = met(all, desk);
    let make = desk.habits.make.as_ref();
    let is_new = make.is_some_and(|make| make.id.is_none());
    let head = column()
        .flex_none()
        .child(big(region().day(today(), true), 1.75).line_height(relative(1.2)).mb(em(0.4)))
        .when(many > 0, |head| {
            let share = done as f32 / many.max(1) as f32;
            head.child(
                row()
                    .gap(em(0.5))
                    .mb(em(0.7))
                    .child(div().flex_none().size(em(1.3)).child(charts::ring(share, f32::from(em(0.23)), colours.mark, colours.tint_on)))
                    .child(strong(sum(all, desk), 1.0)),
            )
        });
    let rows = all.habits.iter().map(|habit| match make {
        Some(make) if make.id.as_ref() == Some(&habit.habit.id) => maker(make, desk, cx).into_any_element(),
        _ => habit_row(habit, Size::Page, desk, cx).into_any_element(),
    });
    let rows: Vec<_> = rows.collect();
    let end = match make {
        Some(make) if is_new => maker(make, desk, cx).into_any_element(),
        _ if many == 0 => column()
            .gap(em(0.6))
            .child(words("Nothing to do each day yet", 1.0).text_color(colours.soft))
            .child(add(cx))
            .into_any_element(),
        _ => add(cx).into_any_element(),
    };
    column()
        .w_full()
        .flex_none()
        .gap(em(0.2))
        .pt(em(0.9))
        .pl(em(1.3))
        .pr(em(1.0))
        .pb(em(if is_narrow { 0.4 } else { 1.0 }))
        .child(head)
        .children(rows)
        .child(end)
}

fn add(cx: &mut Context<Desk>) -> Stateful<Div> {
    row()
        .id("add a habit")
        .flex_none()
        .gap(em(0.55))
        .h(em(2.4))
        .px(em(0.85))
        .mt(em(0.3))
        .rounded(small_corners(MIDDLE))
        .cursor_pointer()
        .hover(|key| key.bg(sheet().tint))
        .child(icon("plus", 1.0, sheet().ink))
        .child(strong("Add a habit", 1.0))
        .on_click(listens(cx, |desk, cx| desk.make_habit(None, cx)))
}

#[derive(Clone, Copy, PartialEq)]
enum Size {
    Page,
    // From the top bar.
    Panel,
    Home,
    HomeBig,
}

fn streak(days: u32) -> Div {
    let colours = sheet();
    let (sign, ink) = if days == 0 { (colours.soft, colours.soft) } else { (colours.orange, colours.ink) };
    row().flex_none().gap(em(0.2)).child(icon("flame", 0.8, sign)).child(strong(days.to_string(), 0.86).text_color(ink))
}

// What it is ticked with: a ring, or minus and plus with how many there are between them.
fn control(habit: &HabitDays, key: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let (id, hue) = (&habit.habit.id, hue_is(habit));
    let now = today();
    if !is_counted(habit, now) {
        let is_on = desk.is_met_today(habit);
        let ticks = habit.clone();
        let size = key * 2.1 / 1.85;
        return row()
            .id(gpui::SharedString::from(format!("tick {id}")))
            .flex_none()
            .justify_center()
            .size(em(size))
            .rounded_full()
            .cursor_pointer()
            .when_else(is_on, |tick| tick.bg(hue).child(icon("tick", size * 0.5, ink_on(hue))), |tick| {
                tick.border(em(0.13)).border_color(colours.edge).hover(|tick| tick.border_color(hue).bg(faint(hue, 0.16)))
            })
            .on_click(listens(cx, move |desk, cx| desk.tick_habit(&ticks, cx)))
            .into_any_element();
    }
    let step = |is_more: bool| {
        let steps = habit.clone();
        let sign = if is_more { "plus" } else { "minus" };
        let small = desk.habits.pressed(id, is_more);
        row().flex_none().justify_center().size(em(key)).child(
            row()
                .id(gpui::SharedString::from(format!("{sign} {id}")))
                .justify_center()
                .size(em(key * small))
                .rounded(small_corners(SMALL))
                .cursor_pointer()
                .bg(if small < 1.0 { colours.tint_on } else { colours.tint })
                .hover(|key| key.bg(colours.tint_on))
                .child(icon(sign, 0.5 * key * small, colours.ink))
                .on_click(listens(cx, move |desk, cx| desk.count_habit(&steps, is_more, cx))),
        )
    };
    let count = desk.done_today(habit).unwrap_or(0.0);
    let rolls = desk.habits.rolls(id);
    let of = aim_on(habit, now).map(|aim| format!("/{}", number(amount_on(&aim.is, now))));
    let size = if key < 1.7 { 0.93 } else { 1.0 };
    row()
        .flex_none()
        .gap(em(0.15))
        .child(step(false))
        .child(
            div().overflow_hidden().h(em(1.4 * size)).min_w(em(1.3)).flex().justify_end().items_center().child(
                strong(number(count), size).relative().top(em(0.8 * rolls)).opacity(1.0 - 0.7 * rolls.abs()),
            ),
        )
        .children(of.map(|of| words(of, size).min_w(em(1.6)).text_color(colours.soft)))
        .child(step(true))
        .into_any_element()
}

fn habit_row(habit: &HabitDays, size: Size, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let (now, hue) = (today(), hue_is(habit));
    let is_page = size == Size::Page;
    let (high, key, air) = match size {
        Size::Page => (3.3, 1.85, 0.75),
        Size::Panel => (2.6, 1.7, 0.6),
        Size::Home | Size::HomeBig => (1.85, 1.5, 0.5),
    };
    let aim = aim_is(habit, now).filter(|_| is_page || size == Size::Panel);
    let changes = habit.clone();
    // How much of it there is by now. Past the most there may be, it is red.
    let bar = aim_on(habit, now).filter(|_| is_page && is_counted(habit, now)).map(|aim| {
        let (count, amount) = (desk.done_today(habit).unwrap_or(0.0), amount_on(&aim.is, now));
        let share = if amount > 0.0 { (count / amount).min(1.0) } else { f64::from(u8::from(count > 0.0)) };
        let is_over = aim.is.is_most && count > amount;
        div()
            .w_full()
            .h(em(0.3))
            .rounded_full()
            .bg(colours.tint_on)
            .child(div().h_full().w(relative(share as f32)).rounded_full().bg(if is_over { colours.red } else { hue }))
    });
    row()
        .id(gpui::SharedString::from(format!("habit {}", habit.habit.id)))
        .relative()
        .flex_none()
        .w_full()
        .gap(em(if is_page { 0.7 } else { 0.5 }))
        .min_h(em(high))
        .py(em(if is_page { 0.4 } else { 0.15 }))
        .pl(em(0.85))
        .pr(em(if is_page { 0.55 } else { 0.3 }))
        .rounded(small_corners(MIDDLE))
        .when(is_page, |row| row.cursor_pointer().hover(|row| row.bg(colours.tint)).on_click(listens(cx, move |desk, cx| desk.make_habit(Some(&changes), cx))))
        .child(div().absolute().left(em(0.3)).top(em(air)).bottom(em(air)).w(em(0.22)).rounded_full().bg(hue))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .gap(em(0.25))
                .child(
                    row()
                        .w_full()
                        .gap(em(0.6))
                        .child(one_line(strong(habit.habit.is.name.clone(), 1.0)))
                        .when(size == Size::Panel, |name| name.children(aim.clone().map(|aim| one_line(words(aim, 0.86).text_color(colours.soft))))),
                )
                .when(is_page, |name| name.children(aim.map(|aim| one_line(words(aim, 0.86).text_color(colours.soft)))))
                .children(bar),
        )
        .when(size != Size::Home, |row| row.child(streak(habit.streak)))
        .child(control(habit, key, desk, cx))
}

// ---- making one ----

fn typed(of: Types, hint: &'static str, wide: Option<f32>, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let is_typed = desk.habits.types == Some(of);
    box_to_type(is_typed)
        .id(("field", of as usize))
        .h(em(2.3))
        .min_w_0()
        .overflow_hidden()
        .cursor_text()
        .when_some(wide, |field, wide| field.w(em(wide)))
        .capture_any_mouse_down(cx.listener(move |desk, _: &MouseDownEvent, _, cx| desk.type_habit(of, cx)))
        .child(typed_line(desk.habits.field(of), hint, 1.0, is_typed, cx))
}

fn maker(make: &Making, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let name = desk.habits.field(Types::Name).read(cx).text().trim().to_owned();
    let can = desk.habit_made(cx).is_some();
    let line = || row().flex_wrap().gap(em(0.5));
    let end = match (&make.id, make.asks) {
        (Some(_), true) => row()
            .gap(em(0.4))
            .child(strong("Remove it, with all its days?", 0.93).flex_1())
            .child(key("keep it", None, "Keep", Weighs::Plain).on_click(listens(cx, |desk, cx| desk.remove_habit(false, cx))))
            .child(key("really", None, "Remove", Weighs::Little).text_color(colours.red).on_click(listens(cx, |desk, cx| desk.remove_habit(true, cx)))),
        _ => row()
            .gap(em(0.4))
            .when(make.id.is_some(), |end| {
                end.child(key("remove", None, "Remove", Weighs::Little).ml(em(-0.79)).text_color(colours.red).on_click(listens(cx, |desk, cx| desk.remove_habit(false, cx))))
            })
            .child(div().flex_1())
            .child(key("cancel", None, "Cancel", Weighs::Little).on_click(listens(cx, |desk, cx| desk.stop_making_habit(cx))))
            .child(
                key("keep", None, if make.id.is_some() { "Done" } else { "Add" }, if can { Weighs::Most } else { Weighs::Plain })
                    .when(!can, |key| key.text_color(colours.soft).cursor_default())
                    .on_click(listens(cx, |desk, cx| desk.keep_habit(cx))),
            ),
    };
    card()
        .flex_none()
        .flex()
        .flex_col()
        .gap(em(0.7))
        .p(em(0.85))
        .mt(em(0.3))
        .child(typed(Types::Name, "Its name", None, desk, cx).w_full().font_weight(FontWeight::SEMIBOLD))
        .child(pick_hue("hue", hue(make.colour, &name), 1.5, |colour: Colour| Box::new(listens(cx, move |desk, cx| desk.say_habit(|make| make.colour = Some(colour), cx)))))
        .child(line().child(one_of("counted", &[(false, "Ticked"), (true, "Counted")], make.is_counted, |is| {
            Box::new(listens(cx, move |desk, cx| desk.say_habit(|make| make.is_counted = is, cx)))
        })))
        .when(make.is_counted, |card| {
            card.child(line().child(one_of("most", &[(false, "At least"), (true, "At most")], make.is_most, |is| {
                Box::new(listens(cx, move |desk, cx| desk.say_habit(|make| make.is_most = is, cx)))
            })))
            .child(line().child(typed(Types::Amount, "8", Some(4.2), desk, cx)).child(typed(Types::Unit, "glasses", Some(7.0), desk, cx)).child(words("each day", 1.0)))
            .child(
                row()
                    .id("grows")
                    .gap(em(0.5))
                    .cursor_pointer()
                    .child(tick(make.grows, 1.0))
                    .child(words("Little by little to another amount", 1.0))
                    .on_click(listens(cx, |desk, cx| desk.say_habit(|make| make.grows = !make.grows, cx))),
            )
            .when(make.grows, |card| {
                card.child(line().child(words("To", 1.0)).child(typed(Types::To, "40", Some(4.2), desk, cx)).child(words("by", 1.0)).child(typed(Types::By, "1", Some(3.6), desk, cx)))
                    .child(line().child(words("every", 1.0)).child(typed(Types::Every, "7", Some(3.6), desk, cx)).child(words("days", 1.0)))
            })
        })
        .child(end)
}

// ---- the year ----

fn empty_square() -> Rgba {
    faint(sheet().tint_on, 0.6 * sheet().tint_on.a)
}

// A day that was met has the whole colour. One that wasn't has as much of it as there was done.
fn squares_of(habit: &HabitDays) -> HashMap<Date, Rgba> {
    let (hue, on) = (hue_is(habit), sheet().tint_on);
    let of = |day: &HabitDay| if day.is_met { hue } else { blend(on, hue, 0.22 + 0.5 * day.share as f32) };
    habit.days.iter().filter(|day| day.is_met || day.count > 0.0).map(|day| (day.day, of(day))).collect()
}

fn squares_of_all(all: &Habits) -> HashMap<Date, Rgba> {
    let colours = sheet();
    let of = |day: &HabitDay| blend(colours.tint_on, colours.mark, 0.12 + 0.88 * (day.share * day.share) as f32);
    all.total.iter().filter(|day| day.share > 0.0).map(|day| (day.day, of(day))).collect()
}

fn heat_of(days: HashMap<Date, Rgba>, on: Option<Date>) -> Heat {
    let colours = sheet();
    Heat { days, none: empty_square(), ahead: faint(colours.edge, 0.6 * colours.edge.a), ring: colours.ink, today: today(), on }
}

// What there was on the day under the mouse.
fn said(all: &Habits, of: Option<&HabitDays>, day: Date) -> String {
    let nothing = || "Nothing said".to_owned();
    match of {
        None => all.total.iter().find(|one| one.day == day).map_or_else(nothing, |one| format!("{} of {} done", number(one.count), all.habits.len())),
        Some(habit) => {
            let Some(one) = habit.days.iter().find(|one| one.day == day) else { return nothing() };
            let unit = habit.habit.is.unit.as_ref().map(|unit| format!(" {unit}")).unwrap_or_default();
            match aim_on(habit, day).filter(|_| is_counted(habit, day)) {
                None if habit.habit.is.unit.is_none() => if one.is_met { "Done".into() } else { "Not done".into() },
                None => format!("{}{unit}", number(one.count)),
                Some(aim) if aim.is.is_most => format!("{}{unit}, at most {}", number(one.count), number(amount_on(&aim.is, day))),
                Some(aim) => format!("{} of {}{unit}", number(one.count), number(amount_on(&aim.is, day))),
            }
        }
    }
}

// Which weeks are shown, in the room there is for the squares.
fn weeks(is_narrow: bool, desk: &Desk) -> Year {
    let year = desk.habits.shown_year();
    let last = date(year, 12, 31);
    if !is_narrow {
        return Year::of(date(year, 1, 1), last);
    }
    let to = days::after(last.min(today()), -7 * desk.habits.slid.round() as i64);
    Year::of(days::after(days::week_of(to), -7 * (NINE_MONTHS - 1)), to)
}

#[allow(clippy::too_many_arguments)]
fn grid(pane: u32, all: &Habits, of: Option<&HabitDays>, room: f32, is_narrow: bool, has_months: bool, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let page = &desk.habits;
    let names = if is_narrow { 0.0 } else { f32::from(em(NAMES)) };
    let year = weeks(is_narrow, desk);
    let squares = Squares::that_fit(&year, room - names, BIGGEST);
    let months = has_months.then(|| {
        let names = year.months().into_iter().map(|(week, name)| words(name, 0.78).absolute().top_0().left(px(week as f32 * squares.step())).text_color(colours.soft));
        div().relative().w_full().h(em(MONTHS)).children(names)
    });
    let days = (!is_narrow).then(|| {
        let names = days::in_order(days::NAMES).into_iter().enumerate().filter(|(nth, _)| nth % 2 == 0);
        let names = names.map(|(nth, name)| {
            row().absolute().left_0().top(px(nth as f32 * squares.step())).h(px(squares.side)).child(words(name, 0.72).text_color(colours.soft).line_height(relative(1.0)))
        });
        div().relative().flex_none().w(em(NAMES)).h(px(squares.high())).children(names)
    });
    let id = of.map(|habit| habit.habit.id.clone());
    let on = page.on.as_ref().filter(|(on, _)| *on == id).map(|(_, day)| *day);
    let card = on.and_then(|day| Some((day, year.spot(day)?))).map(|(day, (across, down))| {
        let at = ((across as f32 + 0.4) * squares.step(), down as f32 * squares.step());
        peek(at, squares.wide(&year), column().child(strong(region().day(day, false), 0.93)).child(words(said(all, of, day), 0.93)))
    });
    let heat = charts::heat(
        weeks(is_narrow, desk),
        squares,
        heat_of(of.map_or_else(|| squares_of_all(all), squares_of), on),
        share(page.came, COMES),
    );
    let (spots, spot) = (page.spots.clone(), (pane, id.clone()));
    let points = id.clone();
    let grid = div()
        .id(gpui::SharedString::from(format!("squares {}", id.as_deref().unwrap_or("all"))))
        .relative()
        .flex_none()
        .child(measured(move |at| _ = spots.borrow_mut().insert(spot.clone(), at)))
        .child(heat)
        .children(card)
        .on_mouse_move(cx.listener(move |desk, mouse: &MouseMoveEvent, _, cx| {
            let Some(at) = desk.habits.spots.borrow().get(&(pane, points.clone())).copied() else { return };
            let day = squares.day_at(&year, f32::from(mouse.position.x) - at.x, f32::from(mouse.position.y) - at.y);
            desk.point_at_habit(day.filter(|day| *day <= today()).map(|day| (points.clone(), day)), cx);
        }))
        .on_hover(cx.listener(move |desk, is_on: &bool, _, cx| {
            if !is_on && desk.habits.on.as_ref().is_some_and(|(on, _)| *on == id) {
                desk.point_at_habit(None, cx);
            }
        }));
    column()
        .w_full()
        .children(months.map(|months| div().pl(px(names)).child(months)))
        .child(row().items_start().children(days).child(grid))
}

fn map(pane: u32, room: f32, is_narrow: bool, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let page = &desk.habits;
    let year = page.shown_year();
    let can = year < today().year();
    let left = if is_narrow { 0.0 } else { NAMES };
    let head = row()
        .flex_none()
        .w_full()
        .mb(em(0.4))
        .child(big(year.to_string(), 1.25).flex_1())
        .child(step("year before", false, true).on_click(listens(cx, |desk, cx| desk.step_habits(-1, cx))))
        .child(step("year after", true, can).when(can, |key| key.on_click(listens(cx, |desk, cx| desk.step_habits(1, cx)))));
    let label = |name: String, habit: Option<&HabitDays>| {
        let label = row().gap(em(0.8)).ml(em(left)).mb(em(0.3)).child(strong(name, 1.0));
        match habit {
            None => label,
            Some(habit) => {
                let many = |days: u32| if days == 1 { "1 day".to_owned() } else { format!("{days} days") };
                label
                    .when(habit.streak > 0, |label| {
                        label.child(row().gap(em(0.25)).child(icon("flame", 0.8, sheet().orange)).child(words(many(habit.streak), 0.86)))
                    })
                    .when(habit.best_streak > 0, |label| label.child(words(format!("best {}", habit.best_streak), 0.86).text_color(sheet().soft)))
            }
        }
    };
    let blocks: Vec<AnyElement> = desk.habits_of(year).map_or_else(Vec::new, |all| {
        let mut blocks = vec![column().w_full().child(label("All habits".into(), None)).child(grid(pane, all, None, room, is_narrow, true, desk, cx)).into_any_element()];
        blocks.extend(all.habits.iter().map(|habit| {
            column().w_full().child(label(habit.habit.is.name.clone(), Some(habit))).child(grid(pane, all, Some(habit), room, is_narrow, false, desk, cx)).into_any_element()
        }));
        blocks
    });
    // Nine months are shown, and the rest of the year is before them.
    let most = (53 - NINE_MONTHS) as f32;
    let slides = is_narrow.then(|| {
        cx.listener(move |desk, wheel: &ScrollEvent, _, cx| {
            let far = wheel.delta.pixel_delta(px(16.0));
            let across = f32::from(far.x);
            if across.abs() > f32::from(far.y).abs() {
                desk.slide_habits(across / 16.0, most, cx);
                cx.stop_propagation();
            }
        })
    });
    let blocks = column().w_full().gap(em(0.85)).children(blocks);
    column().w_full().child(head).child(match slides {
        Some(slides) => blocks.on_scroll(slides),
        None => blocks,
    })
}

// The last weeks of all of them, for where there is little room.
fn last_weeks(all: &Habits, wide: f32, weeks: i64, has_months: bool) -> Div {
    let now = today();
    let year = Year::of(days::after(days::week_of(now), -7 * (weeks - 1)), now);
    let squares = Squares::that_fit(&year, wide, BIGGEST);
    let months = has_months.then(|| {
        let names = year.months().into_iter().map(|(week, name)| words(name, 0.78).absolute().top_0().left(px(week as f32 * squares.step())).text_color(sheet().soft));
        div().relative().w_full().h(em(MONTHS)).children(names)
    });
    column().w_full().flex_none().children(months).child(charts::heat(year, squares, heat_of(squares_of_all(all), None), 1.0))
}

fn low(all: &Habits, w: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    if let Some(make) = &desk.habits.make {
        return div().id("making").size_full().overflow_y_scroll().px(em(1.2)).pb(em(0.9)).child(maker(make, desk, cx)).into_any_element();
    }
    let chips: Vec<_> = all
        .habits
        .iter()
        .map(|habit| {
            let hue = hue_is(habit);
            card()
                .relative()
                .flex()
                .flex_1()
                .items_center()
                .min_w_0()
                .gap(em(0.5))
                .py(em(0.4))
                .pl(em(0.7))
                .pr(em(0.45))
                .child(div().absolute().left(em(0.25)).top(em(0.6)).bottom(em(0.6)).w(em(0.2)).rounded_full().bg(hue))
                .child(one_line(strong(habit.habit.is.name.clone(), 1.0)).flex_1())
                .child(control(habit, 1.6, desk, cx))
        })
        .collect();
    let mut chips = chips.into_iter().peekable();
    let mut rows = Vec::new();
    while chips.peek().is_some() {
        let some: Vec<_> = chips.by_ref().take(3).collect();
        let empty = (some.len()..3).map(|_| div().flex_1());
        rows.push(row().w_full().flex_none().gap(em(0.4)).children(some).children(empty));
    }
    let wide = w - f32::from(em(2.4));
    column()
        .id("habits")
        .size_full()
        .overflow_y_scroll()
        .px(em(1.2))
        .pt(em(0.5))
        .pb(em(0.9))
        .gap(em(0.6))
        .child(
            row()
                .flex_none()
                .items_baseline()
                .gap(em(0.7))
                .child(big(region().day(today(), true), 1.4))
                .when(!all.habits.is_empty(), |top| top.child(strong(sum(all, desk), 1.0)))
                .when(all.habits.is_empty(), |top| top.child(div().flex_1()).child(add(cx))),
        )
        .child(column().w_full().flex_none().gap(em(0.4)).children(rows))
        .child(strong("All", 0.86).text_color(colours.soft).flex_none())
        .child(last_weeks(all, wide, 40, false))
        .into_any_element()
}

// ---- on Home, and from the top bar ----

pub fn face(desk: &Desk, (w, h): (f32, f32), cx: &mut Context<Desk>) -> AnyElement {
    let Some(all) = desk.habits_of(today().year()) else { return div().into_any_element() };
    let unit = f32::from(em(1.0));
    let is_big = h / unit > 11.0 && w / unit > 14.0;
    let face = column().size_full().px(em(0.7)).pb(em(0.6)).gap(em(0.1)).text_color(sheet().ink);
    if all.habits.is_empty() {
        let add = key("add a habit", Some("plus"), "Add a habit", Weighs::Plain).on_click(cx.listener(|desk, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            desk.open_habits_to_make(cx);
        }));
        return face.items_center().justify_center().child(add).into_any_element();
    }
    let wide = w - unit * 1.4;
    let strip = if is_big { wide / 53.0 * 7.0 + unit * 0.6 } else { 0.0 };
    let head = if is_big { unit * 2.4 } else { 0.0 };
    let fits = ((h - strip - head - unit * 0.6) / (unit * 1.95)).max(1.0) as usize;
    let rows: Vec<_> = all.habits.iter().take(fits).map(|habit| habit_row(habit, if is_big { Size::HomeBig } else { Size::Home }, desk, cx)).collect();
    face.when(is_big, |face| {
        let done = big(met(all, desk).to_string(), 1.45).line_height(relative(1.0));
        face.child(row().flex_none().items_baseline().gap(em(0.5)).px(em(0.3)).pt(em(0.4)).pb(em(0.2)).child(done).child(strong(format!("of {} done", all.habits.len()), 1.0)))
    })
    .children(rows)
    .when(is_big, |face| face.child(div().flex_1()).child(last_weeks(all, wide, 53, false)))
    .into_any_element()
}

pub fn small(wide: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let Some(all) = desk.habits_of(today().year()) else { return div().h(em(8.0)).into_any_element() };
    if all.habits.is_empty() {
        return match &desk.habits.make {
            Some(make) => maker(make, desk, cx).into_any_element(),
            None => add(cx).into_any_element(),
        };
    }
    let rows: Vec<_> = all.habits.iter().map(|habit| habit_row(habit, Size::Panel, desk, cx)).collect();
    column()
        .w_full()
        .gap(em(0.15))
        .child(column().id("the habits").max_h(em(22.0)).overflow_y_scroll().gap(em(0.15)).children(rows))
        .child(div().mt(em(0.5)).child(last_weeks(all, wide, 22, true)))
        .into_any_element()
}

pub fn small_sum(desk: &Desk) -> Option<String> {
    let all = desk.habits_of(today().year()).filter(|all| !all.habits.is_empty())?;
    Some(format!("{} of {}", met(all, desk), all.habits.len()))
}
