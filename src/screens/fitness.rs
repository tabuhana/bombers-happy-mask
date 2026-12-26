// Food and workouts, as they were drawn: two sides of one part, each for the day that is shown.

use bombers_shared::parts::{Amounts, Eaten, Exercise, Food, Heavy, Kept, Lifted, Meal, Planned, Unit, Weekday, Workouts};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseDownEvent, Rgba, SharedString, Stateful, div, px, relative};
use jiff::civil::Date;

use super::{id_of, listens};
use crate::charts;
use crate::days;
use crate::desk::Desk;
use crate::desk::fitness::{DayOfPlan, Form, MEALS, Offer, Said, Side, TWELVE_WEEKS, Types, WEEKDAYS, What, added_up, on_day, reps_said, sets_of, times, weekday};
use crate::desk::moods::{same, today};
use crate::kit::*;
use crate::look::*;
use crate::region::region;
use crate::theme::{blend, faint};

const NARROW: f32 = 860.0;
const LEFT: f32 = 21.0;
const RIGHT: f32 = 19.5;

// A whole one, with its thousands apart.
pub(super) fn whole(is: f64) -> String {
    let digits = (is.abs().round() as u64).to_string();
    let mut said = String::new();
    for (nth, digit) in digits.chars().enumerate() {
        if nth > 0 && (digits.len() - nth).is_multiple_of(3) {
            said.push(',');
        }
        said.push(digit);
    }
    if is.round() < 0.0 { format!("−{said}") } else { said }
}

fn share_of(some: f64, all: f64) -> f32 {
    if all > 0.0 { (some / all).clamp(0.0, 1.0) as f32 } else { 0.0 }
}

fn bar(share: f32, high: f32, ink: Rgba) -> Div {
    div().w_full().flex_none().h(em(high)).rounded_full().bg(sheet().tint_on).child(div().h_full().w(relative(share.clamp(0.0, 1.0))).rounded_full().bg(ink))
}

fn heading(sign: &'static str, name: impl Into<SharedString>, many: usize, adds: Option<What>, cx: &mut Context<Desk>) -> Div {
    let soft = sheet().soft;
    row()
        .flex_none()
        .h(em(1.9))
        .mt(em(0.6))
        .gap(em(0.45))
        .pl(em(0.1))
        .child(icon(sign, 0.82, soft))
        .child(one_line(strong(name, 0.86).text_color(soft)).flex_1())
        .when(many > 0, |heading| heading.child(strong(many.to_string(), 0.86).text_color(soft)))
        .children(adds.map(|what| sign_key(("add", what as usize), "plus", 1.7, 0.8, false).on_click(listens(cx, move |desk, cx| desk.new_fitness_form(what, cx)))))
}

fn outline(id: &'static str, name: &'static str) -> Stateful<Div> {
    let colours = sheet();
    row()
        .id(id)
        .flex_none()
        .gap(em(0.5))
        .py(em(0.6))
        .px(em(0.8))
        .rounded(small_corners(CARD))
        .border(px(border().max(1.0)))
        .border_color(colours.edge)
        .cursor_pointer()
        .hover(|key| key.bg(colours.tint))
        .child(icon("plus", 0.95, colours.ink))
        .child(strong(name, 1.0))
}

fn typed(of: Types, hint: &'static str, wide: Option<f32>, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let is_typed = desk.fitness.types == Some(of);
    box_to_type(is_typed)
        .id(("field", of as usize))
        .h(em(2.1))
        .min_w_0()
        .overflow_hidden()
        .cursor_text()
        .when_some(wide, |field, wide| field.w(em(wide)))
        .capture_any_mouse_down(cx.listener(move |desk, _: &MouseDownEvent, _, cx| desk.type_in_fitness(of, cx)))
        .child(typed_line(desk.fitness.field(of), hint, 1.0, is_typed, cx))
}

fn pick(id: SharedString, name: &str, is_on: bool) -> Stateful<Div> {
    let colours = sheet();
    row()
        .id(id)
        .flex_none()
        .h(em(1.75))
        .px(em(0.6))
        .rounded(small_corners(SMALL))
        .cursor_pointer()
        .bg(if is_on { colours.tint_on } else { colours.tint })
        .border(px(border().max(1.0)))
        .border_color(faint(colours.ink, if is_on { 1.0 } else { 0.0 }))
        .hover(|key| key.bg(colours.tint_on))
        .child(strong(name.to_owned(), 0.9).whitespace_nowrap())
}

fn meals(id: &'static str, picked: Meal, pick_it: impl Fn(&mut Desk, Meal, &mut Context<Desk>) + Copy + 'static, cx: &mut Context<Desk>) -> Div {
    let picks = MEALS.map(|(meal, name)| pick(id_of(id, name), name, meal == picked).on_click(listens(cx, move |desk, cx| pick_it(desk, meal, cx))));
    row().flex_wrap().gap(em(0.35)).children(picks)
}

fn short_name(on: Weekday) -> &'static str {
    days::NAMES[WEEKDAYS.iter().position(|day| *day == on).unwrap_or(0)]
}

// ---- making and changing ----

fn maker(form: &Form, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let can = desk.fitness_made(cx).is_some();
    let is_new = form.id.is_none();
    let soft = |says: &'static str| words(says, 0.93).flex_none().text_color(colours.soft);
    let one = |of: Types, says: &'static str, unit: &'static str, cx: &mut Context<Desk>| {
        column().flex_1().min_w(em(5.4)).gap(em(0.2)).child(soft(says)).child(row().gap(em(0.35)).child(typed(of, "0", None, desk, cx).flex_1()).child(soft(unit)))
    };
    let amounts = |cx: &mut Context<Desk>| {
        column()
            .w_full()
            .gap(em(0.5))
            .child(row().w_full().gap(em(0.6)).child(one(Types::Calories, "Calories", "kcal", cx)).child(one(Types::Protein, "Protein", "g", cx)))
            .child(row().w_full().gap(em(0.6)).child(one(Types::Carbs, "Carbs", "g", cx)).child(one(Types::Fat, "Fat", "g", cx)))
    };
    let name = |hint: &'static str, cx: &mut Context<Desk>| typed(Types::Name, hint, None, desk, cx).w_full().font_weight(FontWeight::SEMIBOLD);
    let inside = column().w_full().gap(em(0.6));
    let inside = match form.what {
        What::Goal => inside.child(strong("Goal for a day", 1.0)).child(amounts(cx)),
        What::Kind => inside
            .child(name("Its name", cx))
            .child(row().gap(em(0.5)).child(soft("One serving is")).child(typed(Types::Serving, "100 g", None, desk, cx).flex_1()))
            .child(amounts(cx)),
        What::Eaten => inside
            .child(row().w_full().gap(em(0.5)).child(name("What it was", cx).flex_1()).child(typed(Types::Servings, "1", Some(4.0), desk, cx)).child(soft("servings")))
            .child(amounts(cx))
            .child(meals("eaten at", form.meal, |desk, meal, cx| desk.say_fitness(|form| form.meal = meal, cx), cx)),
        What::Planned => inside.child(name("What it will be", cx)).child(meals("planned for", form.meal, |desk, meal, cx| desk.say_fitness(|form| form.meal = meal, cx), cx)),
        What::Exercise => {
            let on: Vec<_> = days::in_order(WEEKDAYS)
                .map(Some)
                .into_iter()
                .chain([None])
                .map(|on| {
                    let name = on.map_or("Any day", short_name);
                    pick(id_of("on", name), name, form.on == on).on_click(listens(cx, move |desk, cx| desk.say_fitness(|form| form.on = on, cx)))
                })
                .collect();
            inside
                .child(
                    row()
                        .w_full()
                        .gap(em(0.5))
                        .child(name("Squat", cx).flex_1())
                        .child(typed(Types::Routine, "Routine, such as Legs", Some(11.5), desk, cx)),
                )
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(em(0.5))
                        .child(typed(Types::Sets, "3", Some(3.2), desk, cx))
                        .child(soft("sets of"))
                        .child(typed(Types::Reps, "8-10", Some(4.4), desk, cx))
                        .child(soft("with"))
                        .child(typed(Types::Weight, "0", Some(4.4), desk, cx))
                        .child(soft(unit())),
                )
                .child(row().flex_wrap().gap(em(0.35)).children(on))
        }
        What::Set => inside.child(
            row().gap(em(0.5)).child(typed(Types::Reps, "5", Some(3.6), desk, cx)).child(soft("reps with")).child(typed(Types::Weight, "0", Some(4.6), desk, cx)).child(soft(unit())),
        ),
        What::Weight => inside.child(row().gap(em(0.5)).child(typed(Types::Weight, if region().weight == Unit::Kg { "70" } else { "155" }, Some(6.0), desk, cx)).child(soft(unit())).child(div().flex_1()).child(soft(if form.day == today() { "today" } else { "that day" }))),
    };
    let end = if form.asks {
        row()
            .w_full()
            .gap(em(0.4))
            .child(strong("Remove it? What was done stays.", 0.93).flex_1())
            .child(key("keep it", None, "Keep", Weighs::Plain).on_click(listens(cx, |desk, cx| desk.remove_fitness(false, cx))))
            .child(key("really", None, "Remove", Weighs::Little).text_color(colours.red).on_click(listens(cx, |desk, cx| desk.remove_fitness(true, cx))))
    } else {
        row()
            .w_full()
            .gap(em(0.4))
            .when(!is_new, |end| {
                end.child(key("remove", None, "Remove", Weighs::Little).ml(em(-0.5)).text_color(colours.red).on_click(listens(cx, |desk, cx| desk.remove_fitness(false, cx))))
            })
            .child(div().flex_1())
            .when(is_new, |end| end.child(key("cancel", None, "Cancel", Weighs::Little).on_click(listens(cx, |desk, cx| desk.close_fitness_form(cx)))))
            .child(
                key("keep", None, if is_new && form.what != What::Goal { "Add" } else { "Done" }, if can { Weighs::Most } else { Weighs::Plain })
                    .when(!can, |key| key.text_color(colours.soft))
                    .on_click(listens(cx, |desk, cx| desk.keep_fitness(cx))),
            )
    };
    column()
        .flex_none()
        .w_full()
        .gap(em(0.75))
        .my(em(0.25))
        .p(em(0.8))
        .rounded(small_corners(CARD))
        .bg(colours.top)
        .border(px(border().min(1.0) + 1.0))
        .border_color(colours.mark)
        .relative()
        .children(desk.fitness.follows.iter().map(Follows::sees))
        .child(inside)
        .child(end)
}

fn is_made<'a>(what: What, id: Option<&str>, desk: &'a Desk) -> Option<&'a Form> {
    desk.fitness.form.as_ref().filter(|form| form.what == what && form.id.as_deref() == id)
}

// ---- over both sides ----

fn day_named(day: Date) -> String {
    match days::between(today(), day) {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 => "Yesterday".into(),
        _ => region().day(day, true),
    }
}

fn head(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let (colours, day) = (sheet(), desk.fitness.shown_day());
    let side = |side: Side, sign: &'static str, name: &'static str, cx: &mut Context<Desk>| {
        let is_on = desk.fitness.side == side;
        let ink = if is_on { colours.ink } else { colours.soft };
        row()
            .id(name)
            .h(em(1.9))
            .px(em(0.85))
            .gap(em(0.45))
            .rounded(small_corners(SMALL))
            .cursor_pointer()
            .when(is_on, |key| key.bg(colours.top))
            .child(icon(sign, 0.95, ink))
            .child(strong(name, 1.0).text_color(ink))
            .on_click(listens(cx, move |desk, cx| desk.turn_fitness(side, cx)))
    };
    row()
        .flex_none()
        .w_full()
        .gap(em(0.2))
        .child(
            row().flex_none().gap(em(0.15)).p(em(0.2)).rounded(small_corners(MIDDLE)).bg(colours.tint).child(side(Side::Food, "bowl", "Food", cx)).child(side(Side::Workouts, "dumbbell", "Workouts", cx)),
        )
        .child(div().flex_1())
        .child(step("day before", false, true).on_click(listens(cx, move |desk, cx| desk.show_day_of_fitness(days::after(day, -1), cx))))
        .child(
            row()
                .id("to today")
                .flex_none()
                .justify_center()
                .h(em(1.9))
                .min_w(em(5.5))
                .px(em(0.4))
                .rounded(small_corners(SMALL))
                .when(day != today(), |name| name.cursor_pointer().hover(|name| name.bg(colours.tint)))
                .child(strong(day_named(day), 1.0).whitespace_nowrap())
                .on_click(listens(cx, |desk, cx| desk.show_day_of_fitness(today(), cx))),
        )
        .child(step("day after", true, true).on_click(listens(cx, move |desk, cx| desk.show_day_of_fitness(days::after(day, 1), cx))))
}

fn add_line(hint: &'static str, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let is_typed = desk.fitness.types == Some(Types::Add);
    row()
        .id("the line")
        .flex_none()
        .w_full()
        .gap(em(0.55))
        .h(em(2.6))
        .px(em(0.8))
        .rounded(small_corners(MIDDLE))
        .overflow_hidden()
        .cursor_text()
        .bg(if is_typed { colours.top } else { colours.tint })
        .border(px(border().min(1.0) + 1.0))
        .border_color(faint(colours.mark, if is_typed { 1.0 } else { 0.0 }))
        .capture_any_mouse_down(cx.listener(|desk, _: &MouseDownEvent, _, cx| desk.type_in_fitness(Types::Add, cx)))
        .child(icon("plus", 1.0, colours.ink))
        .child(div().flex_1().min_w_0().h_full().flex().font_weight(FontWeight::SEMIBOLD).child(typed_line(desk.fitness.field(Types::Add), hint, 1.0, is_typed, cx)))
}

fn under_line() -> Div {
    let colours = sheet();
    column().flex_none().w_full().gap(em(0.5)).p(em(0.6)).rounded(small_corners(CARD)).bg(colours.top).border(px(border().max(1.0))).border_color(colours.edge)
}

// ---- food ----

pub(super) fn eaten_on(food: &Food, day: Date) -> Amounts {
    food.days.iter().find(|one| one.day == day).map_or(Amounts::default(), |one| one.amounts)
}

pub(super) fn goal_of(food: &Food) -> Option<Amounts> {
    food.goal.as_ref().map(|goal| goal.is.amounts).filter(|goal| goal.calories > 0.0)
}

pub(super) fn three(is: &Amounts) -> [(&'static str, f64, Rgba); 3] {
    let colours = sheet();
    [("Protein", is.protein, colours.blue), ("Carbs", is.carbs, colours.yellow), ("Fat", is.fat, colours.orange)]
}

// `small` is for Home, where only what is left fits in it.
fn ring(food: &Food, day: Date, size: f32, is_small: bool) -> Div {
    let colours = sheet();
    let now = eaten_on(food, day);
    let goal = goal_of(food);
    let left = goal.map_or(now.calories, |goal| goal.calories - now.calories);
    let is_over = goal.is_some() && left.round() < 0.0;
    let says = match goal {
        None => "kcal",
        Some(_) if is_over => "kcal over",
        Some(_) => "kcal left",
    };
    let share = goal.map_or(0.0, |goal| share_of(now.calories, goal.calories));
    let thick = f32::from(em(size)) * 9.0 / 200.0;
    div()
        .relative()
        .flex_none()
        .size(em(size))
        .child(div().absolute().inset_0().child(charts::ring(share, thick, if is_over { colours.orange } else { colours.mark }, colours.tint_on)))
        .child(
            column()
                .absolute()
                .inset_0()
                .items_center()
                .justify_center()
                .child(figure(whole(left.abs()), size * if is_small { 0.235 } else { 0.214 }))
                .child(strong(says, if is_small { 0.8 } else { 1.0 }).text_color(colours.soft))
                .children(goal.filter(|_| !is_small).map(|goal| words(format!("{} of {}", whole(now.calories), whole(goal.calories)), 0.86).mt(em(0.25)).text_color(colours.soft))),
        )
}

fn three_rows(food: &Food, day: Date, size: f32, air: f32) -> Vec<Div> {
    let colours = sheet();
    let now = eaten_on(food, day);
    let goal = goal_of(food).map(|goal| three(&goal));
    let rows = three(&now).into_iter().enumerate().map(|(nth, (name, is, hue))| {
        let of = goal.map(|goal| goal[nth].1).filter(|of| *of > 0.0);
        let says = of.map_or("g".to_owned(), |of| format!("of {} g", whole(of)));
        column()
            .w_full()
            .flex_none()
            .gap(em(0.25))
            .py(em(air))
            .child(
                row()
                    .w_full()
                    .gap(em(0.45))
                    .child(dot(0.6 * size, hue))
                    .child(one_line(strong(name, size)).flex_1())
                    .child(row().flex_none().gap(em(0.25)).child(strong(whole(is), 0.9 * size)).child(words(says, 0.9 * size).whitespace_nowrap().text_color(colours.soft))),
            )
            .children(of.map(|of| bar(share_of(is, of), 0.3, hue)))
    });
    rows.collect()
}

fn today_side(food: &Food, day: Date, is_narrow: bool, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let has_goal = goal_of(food).is_some();
    let form = desk.fitness.form.as_ref().filter(|form| form.what == What::Goal);
    let ring = ring(food, day, if is_narrow { 10.5 } else { 14.0 }, false)
        .id("the goal")
        .rounded_full()
        .cursor_pointer()
        .hover(|ring| ring.bg(faint(sheet().tint, 0.5)))
        .on_click(listens(cx, |desk, cx| desk.open_goal_of_food(cx)));
    let under = match form {
        Some(form) => maker(form, desk, cx).into_any_element(),
        None => column()
            .w_full()
            .when(!has_goal, |under| {
                under.items_center().child(key("set a goal", Some("target"), "Set a goal", Weighs::Most).mb(em(0.5)).on_click(listens(cx, |desk, cx| desk.open_goal_of_food(cx))))
            })
            .when(has_goal || eaten_on(food, day).calories > 0.0, |under| under.children(three_rows(food, day, 1.0, 0.45)))
            .into_any_element(),
    };
    if is_narrow {
        return row().w_full().flex_none().gap(em(1.2)).py(em(0.5)).child(ring).child(div().flex_1().min_w_0().child(under));
    }
    column().w_full().items_center().gap(em(0.8)).pt(em(0.4)).child(ring).child(under)
}

fn eaten_row(one: &Kept<Eaten>, food: &Food, cx: &mut Context<Desk>) -> Stateful<Div> {
    let (colours, is, opens) = (sheet(), &one.is, one.clone());
    let kind = food.kinds.iter().find(|kind| same(&kind.is.name, &is.food));
    let much = match kind {
        Some(kind) if kind.is.serving != "1" => Some(format!("{} × {}", number(is.servings), kind.is.serving)),
        _ => (is.servings != 1.0).then(|| format!("× {}", number(is.servings))),
    };
    row()
        .id(id_of("eaten", &one.id))
        .flex_none()
        .w_full()
        .gap(em(0.8))
        .min_h(em(2.3))
        .px(em(0.4))
        .rounded(small_corners(MIDDLE))
        .cursor_pointer()
        .hover(|row| row.bg(colours.tint))
        .child(one_line(strong(is.food.clone(), 1.0)).flex_1())
        .children(much.map(|much| words(much, 0.9).flex_none().whitespace_nowrap().text_color(colours.soft)))
        // Nobody said what was in it.
        .child(strong(if is.amounts == Amounts::default() { "–".into() } else { whole(is.amounts.calories) }, 1.0).flex_none().min_w(em(3.0)).text_right())
        .on_click(listens(cx, move |desk, cx| desk.open_eaten(&opens, cx)))
}

fn planned_row(one: &Kept<Planned>, can_eat: bool, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let (opens, eats) = (one.clone(), one.clone());
    row()
        .id(id_of("planned", &one.id))
        .flex_none()
        .w_full()
        .gap(em(0.5))
        .min_h(em(2.35))
        .my(em(0.1))
        .pl(em(0.4))
        .pr(em(0.3))
        .rounded(small_corners(MIDDLE))
        .border(px(border().max(1.0)))
        .border_color(colours.edge)
        .cursor_pointer()
        .hover(|row| row.bg(colours.tint))
        .child(icon("calendar", 0.9, colours.soft))
        .child(one_line(strong(one.is.what.clone(), 1.0).text_color(colours.soft)).flex_1())
        .when(can_eat, |row| row.child(key(id_of("eat", &one.id), Some("tick"), "Eaten", Weighs::Plain).h(em(1.75)).px(em(0.7)).on_click(listens(cx, move |desk, cx| desk.eat_planned(&eats, cx)))))
        .on_click(listens(cx, move |desk, cx| desk.open_planned(&opens, cx)))
}

fn meal_block(meal: Meal, name: &'static str, food: &Food, day: Date, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let eaten: Vec<_> = food.eaten.iter().filter(|one| one.is.day == day && one.is.meal == meal).collect();
    let planned: Vec<_> = food.planned.iter().filter(|one| one.is.day == day && one.is.meal == meal).collect();
    let all = added_up(eaten.iter().map(|one| &one.is.amounts)).calories;
    let is_empty = eaten.is_empty() && planned.is_empty();
    let mut rows: Vec<AnyElement> = Vec::new();
    for one in eaten {
        rows.push(match is_made(What::Eaten, Some(&one.id), desk) {
            Some(form) => maker(form, desk, cx).into_any_element(),
            None => eaten_row(one, food, cx).into_any_element(),
        });
    }
    for one in planned {
        rows.push(match is_made(What::Planned, Some(&one.id), desk) {
            Some(form) => maker(form, desk, cx).into_any_element(),
            None => planned_row(one, day <= today(), cx).into_any_element(),
        });
    }
    let add = |cx: &mut Context<Desk>| listens(cx, move |desk, cx| desk.add_to_meal(meal, cx));
    column()
        .flex_none()
        .w_full()
        .child(
            row()
                .w_full()
                .gap(em(0.4))
                .pl(em(0.3))
                .pr(em(0.4))
                .h(em(1.8))
                .child(strong(name, 1.0).flex_1())
                .when(!is_empty, |head| head.child(sign_key(id_of("add to", name), "plus", 1.6, 0.75, false).on_click(add(cx))))
                .when(all > 0.0, |head| head.child(strong(format!("{} kcal", whole(all)), 0.9).text_color(colours.soft))),
        )
        .children(rows)
        .when(is_empty, |block| {
            block.child(
                row()
                    .id(id_of("add to", name))
                    .self_start()
                    .gap(em(0.4))
                    .h(em(2.0))
                    .px(em(0.4))
                    .rounded(small_corners(SMALL))
                    .cursor_pointer()
                    .hover(|key| key.bg(colours.tint))
                    .child(icon("plus", 0.85, colours.soft))
                    .child(strong("Add", 0.93).text_color(colours.soft))
                    .on_click(add(cx)),
            )
        })
}

fn offered(desk: &Desk, cx: &mut Context<Desk>) -> Option<Div> {
    if desk.fitness.types != Some(Types::Add) {
        return None;
    }
    let colours = sheet();
    let offers = desk.offers(cx);
    let nth = desk.fitness.nth.min(offers.len().saturating_sub(1));
    let rows: Vec<_> = offers
        .into_iter()
        .enumerate()
        .map(|(at, offer)| {
            let (sign, name, much, calories) = match &offer {
                Offer::Kept { food, servings } => {
                    let much = if food.serving == "1" { format!("× {}", number(*servings)) } else { format!("{} × {}", number(*servings), food.serving) };
                    ("bowl", food.name.clone(), Some(much), Some(times(food.amounts, *servings).calories))
                }
                Offer::Once { name, calories } => ("bowl", name.clone(), None, Some(*calories)),
                Offer::New(name) => ("plus", format!("Keep “{name}” as a food"), None, None),
                Offer::Plan(what) => ("calendar", what.clone(), Some("Planned".into()), None),
            };
            row()
                .id(("offer", at))
                .w_full()
                .gap(em(0.6))
                .h(em(2.2))
                .px(em(0.6))
                .rounded(small_corners(SMALL))
                .cursor_pointer()
                .when(at == nth, |row| row.bg(colours.tint_on))
                .hover(|row| row.bg(colours.tint))
                .child(icon(sign, 0.95, colours.soft))
                .child(one_line(strong(name, 1.0)).flex_1())
                .children(much.map(|much| words(much, 0.9).flex_none().text_color(colours.soft)))
                .children(calories.map(|calories| strong(format!("{} kcal", whole(calories)), 1.0).flex_none()))
                .on_click(listens(cx, move |desk, cx| desk.take_offer(offer.clone(), cx)))
        })
        .collect();
    let can_eat = desk.fitness.shown_day() <= today();
    let ways = can_eat.then(|| {
        one_of("eaten or planned", &[(false, "Eaten"), (true, "Planned")], desk.fitness.is_planning(), |plans| Box::new(listens(cx, move |desk, cx| desk.plan_or_eat(plans, cx))))
    });
    let picks = meals("the meal", desk.fitness.meal(), |desk, meal, cx| desk.add_to_meal(meal, cx), cx);
    Some(under_line().child(row().w_full().flex_wrap().justify_between().gap(em(0.5)).child(picks).children(ways)).when(!rows.is_empty(), |under| under.child(column().w_full().children(rows))))
}

fn week_bars(food: &Food, day: Date, cx: &mut Context<Desk>) -> Div {
    const HIGH: f32 = 7.3;
    let colours = sheet();
    let goal = goal_of(food).map(|goal| goal.calories);
    let week: Vec<(Date, f64)> = (0..7).map(|nth| days::after(day, nth - 6)).map(|day| (day, eaten_on(food, day).calories)).collect();
    let most = week.iter().map(|(_, is)| *is).fold(goal.unwrap_or(0.0), f64::max) * 1.06;
    let before: Vec<f64> = week[..6].iter().map(|(_, is)| *is).filter(|is| *is > 0.0).collect();
    let bars = week.iter().map(|(on, is)| {
        let on = *on;
        let is_now = on == day;
        let is_over = goal.is_some_and(|goal| *is > goal * 1.1);
        let hue = match () {
            () if is_now => colours.mark,
            () if is_over => blend(colours.tint_on, colours.orange, 0.7),
            () => colours.tint_on,
        };
        let letter = days::LETTERS[on.weekday().to_monday_zero_offset() as usize];
        column()
            .id(("day bar", on.day() as usize))
            .flex_1()
            .items_center()
            .gap(em(0.3))
            .cursor_pointer()
            .child(
                column()
                    .w_full()
                    .h(em(HIGH))
                    .justify_end()
                    .child(div().w_full().flex_none().h(em(HIGH * share_of(*is, most))).rounded(small_corners(0.3)).bg(hue).hover(|bar| bar.opacity(0.85))),
            )
            .child(strong(letter, 0.78).text_color(if is_now { colours.ink } else { colours.soft }))
            .on_click(listens(cx, move |desk, cx| desk.show_day_of_fitness(on, cx)))
    });
    let bars: Vec<_> = bars.collect();
    let line = goal.map(|goal| div().absolute().left(em(-0.2)).right(em(-0.2)).top(em(HIGH * (1.0 - share_of(goal, most)))).h(px(1.0)).border_t(px(1.5)).border_dashed().border_color(colours.soft));
    let average = (!before.is_empty()).then(|| before.iter().sum::<f64>() / before.len() as f64);
    let says = |name: &'static str, is: f64| row().gap(em(0.3)).child(words(name, 0.9).text_color(colours.soft)).child(strong(whole(is), 0.9));
    column()
        .w_full()
        .flex_none()
        .gap(em(0.5))
        .mt(em(0.2))
        .child(div().relative().w_full().child(row().w_full().items_end().gap(em(0.45)).children(bars)).children(line))
        .child(row().w_full().justify_between().children(average.map(|is| says("Average", is))).child(div().flex_1()).children(goal.map(|is| says("Goal", is))))
}

fn foods(food: &Food, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let many = food.kinds.len();
    let mut list = column().w_full().flex_none().child(heading("bowl", "Foods", many, (many > 0).then_some(What::Kind), cx));
    if let Some(form) = is_made(What::Kind, None, desk) {
        list = list.child(maker(form, desk, cx));
    } else if many == 0 {
        list = list.child(outline("add a food", "Add a food").on_click(listens(cx, |desk, cx| desk.new_fitness_form(What::Kind, cx))));
    }
    for one in &food.kinds {
        if let Some(form) = is_made(What::Kind, Some(&one.id), desk) {
            list = list.child(maker(form, desk, cx));
            continue;
        }
        let (opens, eats) = (one.clone(), one.is.clone());
        list = list.child(
            row()
                .id(id_of("food", &one.id))
                .flex_none()
                .w_full()
                .gap(em(0.6))
                .min_h(em(2.45))
                .pl(em(0.4))
                .pr(em(0.3))
                .rounded(small_corners(MIDDLE))
                .cursor_pointer()
                .hover(|row| row.bg(colours.tint))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .child(one_line(strong(one.is.name.clone(), 1.0)))
                        .when(one.is.serving != "1", |name| name.child(one_line(words(one.is.serving.clone(), 0.86).text_color(colours.soft)))),
                )
                .child(words(format!("{} kcal", whole(one.is.amounts.calories)), 0.9).flex_none().text_color(colours.soft))
                .child(sign_key(id_of("eat one", &one.id), "plus", 1.85, 0.85, false).bg(colours.tint).on_click(listens(cx, move |desk, cx| desk.eat(&eats, cx))))
                .on_click(listens(cx, move |desk, cx| desk.open_kind(&opens, cx))),
        );
    }
    list
}

// ---- workouts ----

fn sets_say(day: &DayOfPlan) -> String {
    format!("{} of {}", day.done, day.sets)
}

fn week_of_plan(all: &Workouts, day: Date, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let first = days::week_of(day);
    let rows = (0..7).map(|nth| {
        let on = days::after(first, nth);
        let is_on = on == day;
        let planned = on_day(all, on);
        let end = planned.as_ref().map(|one| match () {
            () if one.done > 0 && one.done >= one.sets => icon("tick", 0.95, colours.green).into_any_element(),
            () if is_on || one.done > 0 => words(sets_say(one), 0.86).text_color(colours.soft).into_any_element(),
            () => words(if one.exercises == 1 { "1 exercise".into() } else { format!("{} exercises", one.exercises) }, 0.86).text_color(colours.soft).into_any_element(),
        });
        // On another day than was planned it was still done.
        let has_some = planned.is_none() && all.lifted.iter().any(|one| one.is.day == on);
        let name = match planned {
            Some(one) => strong(one.name, 1.0),
            None => words(if has_some { "Something else" } else { "Rest" }, 1.0).text_color(colours.soft),
        };
        row()
            .id(("week day", nth as usize))
            .flex_none()
            .w_full()
            .gap(em(0.5))
            .min_h(em(2.15))
            .px(em(0.5))
            .rounded(small_corners(MIDDLE))
            .cursor_pointer()
            .when(is_on, |row| row.bg(colours.tint))
            .hover(|row| row.bg(colours.tint))
            .child(strong(days::NAMES[on.weekday().to_monday_zero_offset() as usize], 0.9).flex_none().w(em(2.6)).text_color(if is_on { colours.mark } else { colours.soft }))
            .child(one_line(name).flex_1())
            .children(end)
            .on_click(listens(cx, move |desk, cx| desk.show_day_of_fitness(on, cx)))
    });
    let rows: Vec<_> = rows.collect();
    column().w_full().flex_none().gap(em(0.15)).children(rows)
}

// A value for each day from the first there is one of.
fn by_day(all: &[(Date, f64)], to: Date) -> Vec<Option<f64>> {
    let Some(first) = all.iter().map(|(day, _)| *day).min() else { return Vec::new() };
    let mut values = vec![None; (days::between(first, to).max(0) + 1) as usize];
    for (day, value) in all {
        if let Some(spot) = values.get_mut(days::between(first, *day).max(0) as usize) {
            *spot = Some(spot.map_or(*value, |old: f64| old.max(*value)));
        }
    }
    values
}

fn over_time(all: &[(Date, f64)], high: f32, has_dots: bool) -> Div {
    let colours = sheet();
    let last = all.iter().map(|(day, _)| *day).max().unwrap_or_else(today);
    let values = by_day(all, last);
    let reach = charts::reaches(all.iter().map(|(_, value)| *value), false);
    // Room for the ring at its end.
    div()
        .relative()
        .flex_none()
        .w_full()
        .h(em(high))
        .mt(em(0.4))
        .child(div().absolute().inset_0().right(em(0.3)).child(charts::line(values.clone(), reach, colours.mark, 2.0, 1.0)))
        .child(div().absolute().inset_0().right(em(0.3)).child(charts::spots(values, reach, colours.mark, colours.top, has_dots)))
}

fn weight(all: &Workouts, day: Date, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let from = days::after(day, -TWELVE_WEEKS);
    let mut weights: Vec<(Date, f64)> = all.weights.iter().map(|one| (one.is.day, region().heavy(one.is.weight))).filter(|(on, _)| (from..=day).contains(on)).collect();
    weights.sort_by_key(|(day, _)| *day);
    let form = desk.fitness.form.as_ref().filter(|form| form.what == What::Weight);
    let open = |cx: &mut Context<Desk>| listens(cx, |desk, cx| desk.open_weight(cx));
    let side = column().w_full().flex_none();
    let head = heading("scale", "Weight", 0, None, cx).when(!weights.is_empty(), |head| head.child(sign_key("weigh", "plus", 1.7, 0.8, false).on_click(open(cx))));
    let side = side.child(head).children(form.map(|form| maker(form, desk, cx)));
    let (Some(first), Some(last)) = (weights.first().copied(), weights.last().copied()) else {
        return side.when(form.is_none(), |side| side.child(outline("add your weight", "Add your weight").on_click(open(cx))));
    };
    let change = last.1 - first.1;
    let sign = if change < 0.0 { "−" } else { "+" };
    let change = (weights.len() > 1).then(|| format!("{sign}{} since {}", number(change.abs()), region().day_and_month(first.0, true)));
    side.child(
        row()
            .w_full()
            .items_baseline()
            .gap(em(0.4))
            .child(figure(number(last.1), 2.2))
            .child(strong(unit(), 1.0).text_color(colours.soft))
            .child(div().flex_1())
            .children(change.map(|change| strong(change, 0.9).whitespace_nowrap().text_color(colours.green))),
    )
    .when(weights.len() > 1, |side| side.child(over_time(&weights, 4.6, false)))
}

// What the user has for a weight, and one of them in it.
fn unit() -> &'static str {
    region().weight.word()
}

fn heavy(weight: Heavy) -> String {
    format!("{} {}", number(region().heavy(weight)), unit())
}

fn with_weight(weight: Option<Heavy>) -> String {
    weight.map(|weight| format!(" · {}", heavy(weight))).unwrap_or_default()
}

#[derive(Clone, Copy, PartialEq)]
enum Set {
    Done,
    Next,
    Rest,
}

fn pill(id: SharedString, reps: String, weight: Option<Heavy>, is: Set) -> Stateful<Div> {
    let colours = sheet();
    let (on, ink) = match is {
        Set::Done => (colours.mark, ink_on(colours.mark)),
        Set::Next => (colours.top, colours.ink),
        Set::Rest => (colours.tint, colours.soft),
    };
    row()
        .id(id)
        .flex_none()
        .gap(em(0.25))
        .h(em(2.0))
        .px(em(0.75))
        .rounded(small_corners(SMALL))
        .bg(on)
        .text_color(ink)
        .border(px(border().min(1.0) + 1.0))
        .border_color(if is == Set::Next { colours.mark } else { faint(colours.mark, 0.0) })
        .when(is != Set::Rest, |pill| pill.cursor_pointer().hover(|pill| pill.opacity(0.85)))
        .child(strong(reps, 1.0))
        .children(weight.map(|weight| words(format!("× {}", number(region().heavy(weight))), 0.88)))
}

fn exercise(one: Option<&Kept<Exercise>>, name: &str, all: &Workouts, day: Date, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    if let Some(form) = one.and_then(|one| is_made(What::Exercise, Some(&one.id), desk)) {
        return maker(form, desk, cx).into_any_element();
    }
    let done: Vec<&Kept<Lifted>> = sets_of(all, day, name).collect();
    let mut pills: Vec<AnyElement> = Vec::new();
    for set in &done {
        let opens = (*set).clone();
        pills.push(pill(id_of("set", &set.id), set.is.reps.to_string(), set.is.weight, Set::Done).on_click(listens(cx, move |desk, cx| desk.open_set(&opens, cx))).into_any_element());
    }
    if let Some(one) = one {
        for nth in done.len()..one.is.sets as usize {
            let is_next = nth == done.len() && day <= today();
            let set = pill(id_of("to do", &format!("{} {nth}", one.id)), reps_said(&one.is), one.is.weight, if is_next { Set::Next } else { Set::Rest });
            let lifts = one.is.clone();
            pills.push(if is_next { set.on_click(listens(cx, move |desk, cx| desk.lift(&lifts, cx))).into_any_element() } else { set.into_any_element() });
        }
    }
    let form = desk.fitness.form.as_ref().filter(|form| form.what == What::Set && done.iter().any(|set| form.id.as_ref() == Some(&set.id)));
    let form = form.map(|form| maker(form, desk, cx));
    let opens = one.cloned();
    let head = row()
        .id(id_of("exercise", one.map_or(name, |one| &one.id)))
        .w_full()
        .items_baseline()
        .gap(em(0.6))
        .child(one_line(strong(name.to_owned(), 1.0)))
        .children(one.map(|one| words(format!("{} × {}{}", one.is.sets, reps_said(&one.is), with_weight(one.is.weight)), 0.9).flex_none().whitespace_nowrap().text_color(colours.soft)))
        .child(div().flex_1())
        .children(one.map(|one| words(format!("{} of {}", done.len().min(one.is.sets as usize), one.is.sets), 0.86).flex_none().text_color(colours.soft)))
        .when_some(opens, |head, opens| head.cursor_pointer().on_click(listens(cx, move |desk, cx| desk.open_exercise(&opens, cx))));
    column()
        .flex_none()
        .w_full()
        .gap(em(0.5))
        .pt(em(0.6))
        .px(em(0.8))
        .pb(em(0.7))
        .rounded(small_corners(CARD))
        .bg(colours.top)
        .child(head)
        .child(row().w_full().flex_wrap().gap(em(0.4)).children(pills))
        .children(form)
        .into_any_element()
}

fn said_card(desk: &Desk, cx: &mut Context<Desk>) -> Option<Div> {
    let said = desk.said_set(cx)?;
    let (sign, says) = match said {
        Said::Weight(weight) => ("scale", format!("Weight: {}", heavy(weight))),
        Said::Sets { name, sets, reps, weight } => {
            let of = weight.map_or_else(|| format!("{reps} reps"), |weight| format!("{reps} × {}", heavy(weight)));
            ("dumbbell", if sets > 1 { format!("{name}: {sets} sets of {of}") } else { format!("{name}: {of}") })
        }
    };
    Some(
        under_line().child(
            row()
                .w_full()
                .gap(em(0.6))
                .pl(em(0.2))
                .child(icon(sign, 1.05, sheet().ink))
                .child(one_line(figure(says, 1.15)).flex_1())
                .child(key("add", None, "Add", Weighs::Most).on_click(listens(cx, |desk, cx| desk.add_fitness(cx)))),
        ),
    )
}

fn routine(all: &Workouts, day: Date, desk: &Desk, cx: &mut Context<Desk>) -> Vec<AnyElement> {
    let colours = sheet();
    let on = weekday(day);
    let planned = on_day(all, day);
    let mut rows: Vec<AnyElement> = Vec::new();
    let (name, says) = match &planned {
        Some(one) => (one.name.clone(), Some(format!("{} sets", sets_say(one)))),
        None if all.plan.is_empty() => ("Your plan".into(), None),
        None => ("Rest".into(), None),
    };
    rows.push(
        row()
            .flex_none()
            .w_full()
            .items_baseline()
            .gap(em(0.6))
            .mt(em(0.3))
            .px(em(0.3))
            .child(one_line(figure(name, 1.45).line_height(relative(1.4))))
            .children(says.map(|says| strong(says, 1.0).flex_none().text_color(colours.soft)))
            .into_any_element(),
    );
    for one in all.plan.iter().filter(|one| one.is.on == Some(on)) {
        rows.push(exercise(Some(one), &one.is.name, all, day, desk, cx));
    }
    let routine = all.plan.iter().find(|one| one.is.on == Some(on)).and_then(|one| one.is.routine.clone());
    rows.push(match is_made(What::Exercise, None, desk) {
        Some(form) => maker(form, desk, cx).into_any_element(),
        None if all.plan.is_empty() => outline("add an exercise", "Add an exercise").on_click(listens(cx, move |desk, cx| desk.new_exercise(Some(on), None, cx))).into_any_element(),
        None => key("add an exercise", Some("plus"), "Add an exercise", Weighs::Little)
            .self_start()
            .text_color(colours.soft)
            .on_click(listens(cx, move |desk, cx| desk.new_exercise(Some(on), routine.clone(), cx)))
            .into_any_element(),
    });
    // What was done that isn't in the plan for that day.
    let mut others: Vec<&str> = Vec::new();
    for one in all.lifted.iter().filter(|one| one.is.day == day) {
        let name = one.is.name.as_str();
        let is_planned = all.plan.iter().any(|plan| plan.is.on.is_none_or(|plan| plan == on) && same(&plan.is.name, name));
        if !is_planned && !others.iter().any(|other| same(other, name)) {
            others.push(name);
        }
    }
    let label = |says: &'static str| strong(says, 0.86).flex_none().mt(em(0.3)).ml(em(0.3)).text_color(colours.soft).into_any_element();
    if !others.is_empty() {
        rows.push(label("Also done"));
        rows.extend(others.into_iter().map(|name| exercise(None, name, all, day, desk, cx)).collect::<Vec<_>>());
    }
    let any: Vec<_> = all.plan.iter().filter(|one| one.is.on.is_none()).collect();
    if !any.is_empty() {
        rows.push(label("Any day"));
        rows.extend(any.into_iter().map(|one| exercise(Some(one), &one.is.name, all, day, desk, cx)).collect::<Vec<_>>());
    }
    rows
}

fn bests(all: &Workouts, day: Date, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let kilos = |one: &Lifted| one.weight.map_or(0.0, Heavy::kilos);
    let mut best: Vec<&Lifted> = all.best.iter().collect();
    best.sort_by(|one, other| kilos(other).total_cmp(&kilos(one)));
    let side = column().w_full().flex_none().child(heading("trophy", "Bests", 0, None, cx));
    if best.is_empty() {
        return side.child(words("The heaviest set of each exercise comes here", 1.0).px(em(0.3)).text_color(colours.soft));
    }
    let rows = best.into_iter().map(|one| {
        let (is, unit) = one.weight.map_or_else(|| (one.reps.to_string(), "reps"), |weight| (number(region().heavy(weight)), unit()));
        row()
            .flex_none()
            .w_full()
            .gap(em(0.6))
            .min_h(em(2.2))
            .px(em(0.3))
            .child(one_line(strong(one.name.clone(), 1.0)).flex_1())
            .child(row().flex_none().items_baseline().gap(em(0.25)).child(strong(is, 1.0)).child(words(unit, 0.9).text_color(colours.soft)))
    });
    let side = side.children(rows);
    // The first exercise of the day that has weights to show.
    let on = weekday(day);
    let heaviest = |name: &str| -> Vec<(Date, f64)> {
        let mut sets: Vec<(Date, f64)> = all.lifted.iter().filter(|one| one.is.day <= day && same(&one.is.name, name)).filter_map(|one| Some((one.is.day, region().heavy(one.is.weight?)))).collect();
        sets.sort_by(|one, other| one.0.cmp(&other.0).then(other.1.total_cmp(&one.1)));
        sets.dedup_by_key(|(day, _)| *day);
        sets
    };
    let planned = all.plan.iter().filter(|one| one.is.on == Some(on)).map(|one| one.is.name.as_str());
    let done = all.lifted.iter().filter(|one| one.is.day == day).map(|one| one.is.name.as_str());
    let Some((name, sets)) = planned.chain(done).map(|name| (name, heaviest(name))).find(|(_, sets)| sets.len() > 1) else { return side };
    let (Some(first), Some(last)) = (sets.first().copied(), sets.last().copied()) else { return side };
    let when = if last.0 == today() { "today".to_owned() } else { region().day_and_month(last.0, true) };
    side.child(heading("dumbbell", format!("{name}, heaviest each time"), 0, None, cx)).child(over_time(&sets, 7.0, true)).child(
        row()
            .w_full()
            .justify_between()
            .mt(em(0.5))
            .child(words(region().day_and_month(first.0, true), 0.9).text_color(colours.soft))
            .child(row().gap(em(0.3)).child(strong(format!("{} {}", number(last.1), unit()), 0.9)).child(words(when, 0.9).text_color(colours.soft))),
    )
}

// ---- all of it ----

pub fn full((w, h): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let page = div().w_full().h(px(h)).text_color(colours.ink);
    let day = desk.fitness.shown_day();
    let is_narrow = w < NARROW;
    let (left, line, under, middle, right) = match desk.fitness.side {
        Side::Food => {
            let Some(food) = desk.food_shown() else { return page.into_any_element() };
            let meals: Vec<AnyElement> = MEALS.map(|(meal, name)| meal_block(meal, name, food, day, desk, cx).into_any_element()).into();
            let hint = if day > today() { "Plan a meal" } else { "Add what you ate" };
            let left = column().w_full().child(today_side(food, day, is_narrow, desk, cx));
            let right = column().w_full().child(heading("calendar", "The last seven days", 0, None, cx).mt(em(0.1))).child(week_bars(food, day, cx)).child(foods(food, desk, cx));
            (left, add_line(hint, desk, cx), offered(desk, cx), meals, right)
        }
        Side::Workouts => {
            let Some(all) = desk.workouts_shown() else { return page.into_any_element() };
            let left = column().w_full().child(heading("calendar", "This week", 0, None, cx).mt(em(0.1))).child(week_of_plan(all, day, cx)).child(weight(all, day, desk, cx));
            (left, add_line("Add a set", desk, cx), said_card(desk, cx), routine(all, day, desk, cx), bests(all, day, cx))
        }
    };
    if is_narrow {
        let line = column().w_full().gap(em(0.5)).child(line).children(under);
        let middle = column().flex_none().w_full().gap(em(0.6)).py(em(0.7)).px(em(1.15)).bg(colours.card).child(line).children(middle);
        let is_food = desk.fitness.side == Side::Food;
        let side = |side: Div| div().flex_none().w_full().px(em(1.15)).pb(em(0.8)).child(side);
        // Today's numbers over the meals, but the sets of the day before the week.
        let all = column().id("fitness").flex_1().min_h_0().w_full().overflow_y_scroll().track_scroll(&desk.fitness.follows[1].column);
        let all = if is_food { all.child(side(left)).child(middle).child(side(right).pt(em(0.6))) } else { all.child(middle).child(side(left).pt(em(0.6))).child(side(right)) };
        return page.flex().flex_col().child(head(desk, cx).px(em(1.1)).pt(em(0.5)).pb(em(0.4))).child(all).into_any_element();
    }
    let side = |id: &'static str, nth: usize, wide: f32, inside: Div| div().id(id).flex_none().w(em(wide)).h_full().overflow_y_scroll().track_scroll(&desk.fitness.follows[nth].column).pt(em(0.6)).pb(em(1.0)).child(inside);
    page.flex()
        .flex_col()
        .child(head(desk, cx).px(em(1.3)).pt(em(0.5)).pb(em(0.3)))
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(side("the left", 0, LEFT, left).pl(em(1.3)).pr(em(1.0)))
                .child(
                    column()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .pt(em(0.6))
                        .px(em(1.2))
                        .bg(colours.card)
                        .child(column().flex_none().w_full().gap(em(0.5)).pb(em(0.5)).child(line).children(under))
                        .child(column().id("the middle").flex_1().min_h_0().w_full().overflow_y_scroll().track_scroll(&desk.fitness.follows[1].column).gap(em(0.55)).pb(em(1.0)).children(middle)),
                )
                .child(side("the right", 2, RIGHT, right).pl(em(1.1)).pr(em(1.3))),
        )
        .into_any_element()
}

// ---- on Home ----

pub fn face(desk: &Desk, (w, h): (f32, f32), cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let Some(food) = desk.food_on(today()) else { return div().into_any_element() };
    let unit = f32::from(em(1.0));
    let now = eaten_on(food, today());
    let face = column().size_full().px(em(0.85)).pb(em(0.7)).text_color(colours.ink);
    let is_big = h / unit > 11.0 && w / unit > 14.0;
    let plan = desk.workouts_on(today()).and_then(|all| on_day(all, today()));
    let line = plan.map(|one| {
        row()
            .id("the workout")
            .flex_none()
            .w_full()
            .gap(em(0.55))
            .h(em(2.2))
            .px(em(0.6))
            .rounded(small_corners(MIDDLE))
            .bg(colours.tint)
            .cursor_pointer()
            .hover(|line| line.bg(colours.tint_on))
            .child(icon("dumbbell", 0.95, colours.ink))
            .child(one_line(strong(one.name.clone(), 1.0)).flex_1())
            .child(words(format!("{} sets", sets_say(&one)), 0.9).flex_none().text_color(colours.soft))
            .on_click(listens(cx, |desk, cx| desk.show_fitness(Side::Workouts, cx)))
    });
    let Some(goal) = goal_of(food) else {
        return face
            .child(row().items_baseline().gap(em(0.4)).child(figure(whole(now.calories), 2.3)).child(strong("kcal", 0.9).text_color(colours.soft)))
            .child(div().flex_1())
            .child(key("set a goal", Some("target"), "Set a goal", Weighs::Plain).self_start().on_click(listens(cx, |desk, cx| desk.open_goal_of_food(cx))))
            .children(line.filter(|_| is_big).map(|line| line.mt(em(0.5))))
            .into_any_element();
    };
    if is_big {
        return face
            .child(row().w_full().gap(em(0.8)).pt(em(0.2)).child(ring(food, today(), 6.4, true)).child(column().flex_1().min_w_0().children(three_rows(food, today(), 0.86, 0.22))))
            .child(div().flex_1())
            .children(line)
            .into_any_element();
    }
    let left = goal.calories - now.calories;
    let aims = three(&goal);
    let three = three(&now).into_iter().zip(aims).map(|((_, is, hue), (_, of, _))| {
        column().flex_1().min_w_0().gap(em(0.2)).child(strong(format!("{} g", whole(is)), 0.8).text_color(colours.soft)).child(bar(share_of(is, of), 0.32, hue))
    });
    face.child(
        row().items_baseline().gap(em(0.4)).child(figure(whole(left.abs()), 2.3)).child(strong(if left.round() < 0.0 { "kcal over" } else { "kcal left" }, 0.9).text_color(colours.soft)),
    )
    .child(div().flex_1())
    .child(row().w_full().gap(em(0.5)).children(three))
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::date;

    #[test]
    fn a_big_number_has_its_thousands_apart() {
        assert_eq!([whole(690.4), whole(2300.0), whole(1_234_567.0), whole(-40.0), whole(-0.2)], ["690", "2,300", "1,234,567", "−40", "0"]);
    }

    #[test]
    fn a_day_without_a_value_leaves_a_gap() {
        let day = |day| date(2026, 12, day);
        assert_eq!(by_day(&[(day(1), 80.0), (day(4), 79.0), (day(4), 79.5)], day(5)), [Some(80.0), None, None, Some(79.5), None]);
        assert!(by_day(&[], day(5)).is_empty());
    }
}
