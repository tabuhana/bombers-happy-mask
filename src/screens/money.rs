// The bank book, as it was drawn: what is left this month, every payment by day, and the accounts, what is coming and what is saved for.

use bombers_shared::Colour;
use bombers_shared::parts::{Balance, Bill, Every, Goal, Kept, Money, Paid, Piece, Spent, Write};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, MouseDownEvent, Rgba, SharedString, Stateful, div, px, relative};
use jiff::civil::Date;

use super::calendar::{mini, often, small_day};
use super::{id_of, listens};
use crate::coins::Coin;
use crate::days;
use crate::desk::Desk;
use crate::desk::money::{Form, Types, What, big_first, called, is_of, sum};
use crate::desk::moods::{same, today};
use crate::kit::*;
use crate::look::*;
use crate::region::region;
use crate::theme::faint;

const NARROW: f32 = 860.0;
const MONTH: f32 = 20.0;
const SIDE: f32 = 19.5;

const EVERY: [(Every, &str); 6] =
    [(Every::Week, "Week"), (Every::TwoWeeks, "2 weeks"), (Every::Month, "Month"), (Every::Year, "Year"), (Every::Weekday, "Weekday"), (Every::Day, "Day")];

// A budget without a colour is soft.
fn hue_is(colour: Option<Colour>) -> Rgba {
    colour.map_or(sheet().soft, |colour| hue(Some(colour), ""))
}

// A picture that goes with what it is called.
fn sign_for(name: &str) -> &'static str {
    const ALL: [(&str, &[&str]); 9] = [
        ("bowl", &["food", "grocer", "eating", "lunch", "dinner", "coffee", "supermarket", "restaurant"]),
        ("car", &["transport", "travel", "petrol", "gas", "fuel", "car", "train", "bus", "taxi"]),
        ("tag", &["gift", "present", "clothes", "shopping"]),
        ("smile", &["fun", "going out", "hobb", "treat"]),
        ("house", &["home", "rent", "house", "mortgage", "bills"]),
        ("dumbbell", &["gym", "sport", "fitness"]),
        ("heart", &["health", "doctor", "pharmacy", "medic"]),
        ("music", &["music", "concert"]),
        ("pad", &["game"]),
    ];
    let name = name.to_lowercase();
    // A short one is only meant when it is the whole word.
    let is_it = |part: &str, word: &str| if word.len() > 3 { part.starts_with(word) } else { part.trim_end_matches('s') == word.trim_end_matches('s') };
    let is_in = |words: &&(&str, &[&str])| words.1.iter().any(|word| name.split_whitespace().any(|part| is_it(part, word)) || (word.contains(' ') && name.contains(word)));
    ALL.iter().find(is_in).map_or("receipt", |(sign, _)| sign)
}

fn sign_of_account(name: &str) -> &'static str {
    let name = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    match () {
        () if has(&["saving", "rainy", "isa", "invest"]) => "piggy",
        () if has(&["credit", "card"]) => "card",
        () if has(&["cash", "wallet", "purse", "coin"]) => "coins",
        () => "bank",
    }
}

// ---- small pieces ----

fn bar(share: f32, high: f32, ink: Rgba) -> Div {
    div().w_full().flex_none().h(em(high)).rounded_full().bg(sheet().tint_on).child(div().h_full().w(relative(share.clamp(0.0, 1.0))).rounded_full().bg(ink))
}

fn share_of(some: i64, all: i64) -> f32 {
    if all > 0 { (some as f64 / all as f64).clamp(0.0, 1.0) as f32 } else { 0.0 }
}

fn all_of(budgets: &[Spent]) -> i64 {
    budgets.iter().map(|one| one.budget.is.a_month).sum()
}

fn left_of(budgets: &[Spent]) -> i64 {
    budgets.iter().map(|one| one.budget.is.a_month - one.spent).sum()
}

// How much of all the budgets each of them took.
fn stack(budgets: &[Spent], high: f32) -> Div {
    let all = all_of(budgets);
    row().flex_none().w_full().h(em(high)).rounded_full().overflow_hidden().bg(sheet().tint_on).children(budgets.iter().filter(|one| one.spent > 0).map(|one| {
        let share = share_of(one.spent.min(one.budget.is.a_month), all);
        // The gap is part of it, so together they are never too wide.
        div().flex_none().h_full().w(relative(share)).pr(em(0.12)).child(div().size_full().bg(hue_is(one.budget.is.colour)))
    }))
}

fn days_to_go() -> String {
    match days::between(today(), today().last_of_month()) {
        0 => "the last day".into(),
        1 => "1 day to go".into(),
        many => format!("{many} days to go"),
    }
}

fn left_block(budgets: &[Spent], size: f32, has_days: bool, desk: &Desk) -> Div {
    let (colours, coin) = (sheet(), desk.coin());
    let left = left_of(budgets);
    let is_now = desk.money.is_this_month();
    let name = if is_now { "Left this month".into() } else { format!("Left in {}", days::month_name(desk.money.shown_month())) };
    let days = if has_days && is_now { format!(" · {}", days_to_go()) } else { String::new() };
    column()
        .flex_none()
        .child(strong(name, 0.9).text_color(colours.soft))
        .child(figure(coin.all(left), size).line_height(relative(1.15)).when(left < 0, |left| left.text_color(colours.red)))
        .child(words(format!("of {}{days}", coin.short(all_of(budgets))), 0.93).mt(em(0.1)).text_color(colours.soft))
}

fn budget_row(one: &Spent, air: f32, coin: &Coin, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let is = &one.budget.is;
    let over = one.spent - is.a_month;
    let hue = if over > 0 { colours.red } else { hue_is(is.colour) };
    let says = if over > 0 {
        row().gap(em(0.25)).text_color(colours.red).child(strong(coin.short(over), 0.9)).child(words("over", 0.9))
    } else {
        row().gap(em(0.25)).child(strong(coin.short(one.spent), 0.9)).child(words(format!("of {}", coin.short(is.a_month)), 0.9).text_color(colours.soft))
    };
    let opens = one.budget.clone();
    column()
        .id(id_of("budget", &one.budget.id))
        .flex_none()
        .w_full()
        .gap(em(0.25))
        .py(em(air))
        .px(em(0.3))
        .rounded(small_corners(SMALL))
        .cursor_pointer()
        .hover(|row| row.bg(colours.tint))
        .child(
            row()
                .w_full()
                .gap(em(0.5))
                .child(dot(0.6, hue_is(is.colour)))
                .child(one_line(strong(is.what_for.clone(), 1.0)).flex_1())
                .child(says.flex_none().whitespace_nowrap()),
        )
        .child(bar(share_of(one.spent, is.a_month), 0.28, hue))
        .on_click(listens(cx, move |desk, cx| {
            desk.show_money(cx);
            desk.open_budget(&opens, cx);
        }))
}

fn heading(sign: &'static str, name: &'static str, many: usize, beside: Option<AnyElement>, adds: What, cx: &mut Context<Desk>) -> Div {
    let soft = sheet().soft;
    row()
        .flex_none()
        .h(em(1.9))
        .mt(em(0.7))
        .gap(em(0.45))
        .pl(em(0.1))
        .child(icon(sign, 0.82, soft))
        .child(strong(name, 0.86).text_color(soft).flex_1())
        .children(beside)
        .when(many > 0, |heading| {
            heading
                .child(strong(many.to_string(), 0.86).text_color(soft))
                .child(sign_key(name, "plus", 1.7, 0.8, false).on_click(listens(cx, move |desk, cx| desk.new_form(adds, cx))))
        })
}

fn outline(what: What, name: &'static str, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    row()
        .id(name)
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
        .on_click(listens(cx, move |desk, cx| desk.new_form(what, cx)))
}

// ---- making and changing ----

fn typed(of: Types, hint: &'static str, wide: Option<f32>, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let is_typed = desk.money.types == Some(of);
    box_to_type(is_typed)
        .id(("field", of as usize))
        .h(em(2.2))
        .min_w_0()
        .overflow_hidden()
        .cursor_text()
        .when_some(wide, |field, wide| field.w(em(wide)))
        .capture_any_mouse_down(cx.listener(move |desk, _: &MouseDownEvent, _, cx| desk.type_in_money(of, cx)))
        .child(typed_line(desk.money.field(of), hint, 1.0, is_typed, cx))
}

fn pick(id: SharedString, name: String, hue: Option<Rgba>, is_on: bool) -> Stateful<Div> {
    let colours = sheet();
    row()
        .id(id)
        .flex_none()
        .max_w_full()
        .h(em(1.75))
        .gap(em(0.4))
        .px(em(0.6))
        .rounded(small_corners(SMALL))
        .cursor_pointer()
        .bg(if is_on { colours.tint_on } else { colours.tint })
        .border(px(border().max(1.0)))
        .border_color(faint(colours.ink, if is_on { 1.0 } else { 0.0 }))
        .hover(|key| key.bg(colours.tint_on))
        .children(hue.map(|hue| dot(0.55, hue)))
        .child(one_line(strong(name, 0.9)))
}

fn label(name: &'static str) -> Div {
    strong(name, 0.86).flex_none().text_color(sheet().soft).mr(em(0.1))
}

// All budgets to pick from, or none of them.
fn for_which(id: &str, picked: Option<&String>, money: &Money, pick_it: impl Fn(&mut Desk, Option<String>, &mut Context<Desk>) + Clone + 'static, cx: &mut Context<Desk>) -> Vec<AnyElement> {
    let is_known = picked.is_some_and(|picked| money.budgets.iter().any(|one| same(&one.budget.is.what_for, picked)));
    let mut all: Vec<(String, Option<Rgba>, bool)> = money
        .budgets
        .iter()
        .map(|one| (one.budget.is.what_for.clone(), Some(hue_is(one.budget.is.colour)), picked.is_some_and(|picked| same(picked, &one.budget.is.what_for))))
        .collect();
    // What it was for before, without a budget.
    all.extend(picked.filter(|_| !is_known).map(|picked| (picked.clone(), None, true)));
    let picks = all.into_iter().map(|(name, hue, is_on)| {
        let (to, pick_it) = ((!is_on).then(|| name.clone()), pick_it.clone());
        pick(id_of(id, &name), name, hue, is_on).on_click(listens(cx, move |desk, cx| pick_it(desk, to.clone(), cx))).into_any_element()
    });
    picks.collect()
}

fn from_which(id: &str, picked: Option<&String>, money: &Money, pick_it: impl Fn(&mut Desk, String, &mut Context<Desk>) + Clone + 'static, cx: &mut Context<Desk>) -> Vec<AnyElement> {
    let picks = money.accounts.iter().map(|one| {
        let (name, pick_it) = (one.account.is.name.clone(), pick_it.clone());
        let is_on = picked.is_some_and(|picked| same(picked, &name));
        let to = name.clone();
        pick(id_of(id, &name), name, None, is_on).on_click(listens(cx, move |desk, cx| pick_it(desk, to.clone(), cx))).into_any_element()
    });
    picks.collect()
}

fn line_of(name: &'static str, picks: Vec<AnyElement>) -> Option<Div> {
    (!picks.is_empty()).then(|| row().w_full().flex_wrap().gap(em(0.35)).child(label(name)).children(picks))
}

// The day it is on. Pressed, the month comes out under it.
fn day_line(name: &'static str, form: &Form, only_past: bool, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let says = if form.day == today() { "Today".to_owned() } else { region().day(form.day, true) };
    let month = form.month.map(|month| {
        let steps = |id: &'static str, is_on: bool, cx: &mut Context<Desk>| {
            step(id, is_on, true).on_click(listens(cx, move |desk, cx| {
                desk.say_form(|form| form.month = form.month.map(|month| days::months_after(month, if is_on { 1 } else { -1 })), cx);
            }))
        };
        let picked = form.day;
        let days = mini(month, 1.7, false, |day| {
            let is_on = picked == day;
            let can = !only_past || day <= today();
            small_day(day, 1.7)
                .id(("day", day.day() as usize))
                .when(!can, |cell| cell.text_color(faint(colours.soft, 0.6)))
                .when(is_on, |cell| cell.bg(colours.mark).text_color(ink_on(colours.mark)))
                .when(can && !is_on, |cell| cell.hover(|cell| cell.bg(colours.tint_on)))
                .when(can, |cell| cell.cursor_pointer().on_click(listens(cx, move |desk, cx| desk.say_form(|form| (form.day, form.month) = (day, None), cx))))
                .into_any_element()
        });
        column()
            .w(em(15.0))
            .max_w_full()
            .gap(em(0.3))
            .child(
                row()
                    .w_full()
                    .child(strong(format!("{} {}", days::month_name(month), month.year()), 0.93).flex_1())
                    .child(steps("day month before", false, cx))
                    .child(steps("day month after", true, cx)),
            )
            .child(days)
    });
    column().w_full().gap(em(0.4)).child(
        row().gap(em(0.35)).child(label(name)).child(pick("the day".into(), says, None, form.month.is_some()).on_click(listens(cx, |desk, cx| {
            desk.say_form(|form| form.month = if form.month.is_some() { None } else { Some(days::first_of(form.day)) }, cx);
        }))),
    ).children(month)
}

fn maker(form: &Form, money: &Money, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let can = desk.money_made(cx).is_some();
    let is_new = form.id.is_none();
    let name = |hint: &'static str, cx: &mut Context<Desk>| typed(Types::Name, hint, None, desk, cx).w_full().font_weight(FontWeight::SEMIBOLD);
    let amount = |hint: &'static str, says: &'static str, cx: &mut Context<Desk>| row().gap(em(0.55)).child(typed(Types::Amount, hint, Some(7.0), desk, cx)).child(words(says, 1.0).text_color(colours.soft));
    let account = |says: &'static str, cx: &mut Context<Desk>| {
        let picks = from_which("from", form.account.as_ref(), money, |desk, to, cx| desk.say_form(|form| form.account = Some(to), cx), cx);
        line_of(says, picks)
    };
    let what_for = |cx: &mut Context<Desk>| {
        let picks = for_which("for", form.what_for.as_ref(), money, |desk, to, cx| desk.say_form(|form| form.what_for = to, cx), cx);
        line_of("For", picks)
    };
    let inside = column().w_full().gap(em(0.6));
    let inside = match form.what {
        What::Budget => inside
            .child(name("What for", cx))
            .child(amount("250", "a month", cx))
            .child(pick_hue("hue", hue_is(form.colour), 1.4, |colour: Colour| Box::new(listens(cx, move |desk, cx| desk.say_form(|form| form.colour = Some(colour), cx))))),
        What::Account => inside.child(name("Its name", cx)).child(amount("0", "in it now", cx)),
        What::Goal => inside.child(name("What for", cx)).child(amount("600", "in all", cx)).child(
            row().gap(em(0.55)).child(typed(Types::Saved, "0", Some(7.0), desk, cx)).child(words("saved by now", 1.0).text_color(colours.soft)),
        ),
        What::Bill => {
            let every = EVERY.iter().map(|(every, name)| {
                let every = *every;
                pick(id_of("every", name), (*name).into(), None, form.every == every).on_click(listens(cx, move |desk, cx| desk.say_form(|form| form.every = every, cx))).into_any_element()
            });
            let every: Vec<_> = every.collect();
            inside
                .child(row().child(one_of("in or out", &[(false, "Bill"), (true, "Payday")], form.is_in, |is| {
                    Box::new(listens(cx, move |desk, cx| desk.say_form(|form| form.is_in = is, cx)))
                })))
                .child(name(if form.is_in { "Wages" } else { "Rent" }, cx))
                .child(amount("850", "each time", cx))
                .children(line_of("Every", every))
                .child(day_line("Next", form, false, cx))
                .children(account(if form.is_in { "To" } else { "From" }, cx))
                .when(!form.is_in, |inside| inside.children(what_for(cx)))
        }
        What::Paid => {
            let is_move = form.to.is_some();
            let now = if is_move { 2 } else { u8::from(form.is_in) };
            let other = money.accounts.iter().map(|one| &one.account.is.name).find(|name| form.account.as_ref().is_none_or(|account| !same(account, name))).cloned();
            let kinds: &[(u8, &'static str)] = if other.is_some() { &[(0, "Out"), (1, "In"), (2, "Moved")] } else { &[(0, "Out"), (1, "In")] };
            let to = is_move.then(|| {
                let picks = from_which("to", form.to.as_ref(), money, |desk, to, cx| desk.say_form(|form| form.to = Some(to), cx), cx);
                line_of("To", picks)
            });
            inside
                .child(
                    row()
                        .w_full()
                        .flex_wrap()
                        .gap(em(0.5))
                        .child(typed(Types::Name, "What it was", None, desk, cx).flex_1().min_w(em(9.0)).font_weight(FontWeight::SEMIBOLD))
                        .child(typed(Types::Amount, "3.50", Some(6.5), desk, cx))
                        .child(one_of("which way", kinds, now, |is| {
                            let other = other.clone();
                            Box::new(listens(cx, move |desk, cx| {
                                let other = other.clone();
                                desk.say_form(|form| (form.is_in, form.to) = (is == 1, other.filter(|_| is == 2)), cx);
                            }))
                        })),
                )
                .when(!is_move, |inside| inside.children(what_for(cx)))
                .children(account(if form.is_in { "To" } else { "From" }, cx))
                .children(to.flatten())
                .child(day_line("On", form, false, cx))
        }
    };
    let end = if form.asks {
        let says = match form.what {
            What::Budget => "Remove the budget? What was paid stays.",
            What::Account => "Remove the account? What was paid stays.",
            _ => "Remove it?",
        };
        row()
            .w_full()
            .flex_wrap()
            .justify_end()
            .gap(em(0.4))
            .child(strong(says, 0.93).flex_1().min_w(em(9.0)))
            .child(key("keep it", None, "Keep", Weighs::Plain).on_click(listens(cx, |desk, cx| desk.remove_money(false, cx))))
            .child(key("really", None, "Remove", Weighs::Little).text_color(colours.red).on_click(listens(cx, |desk, cx| desk.remove_money(true, cx))))
    } else {
        let bill = form.id.clone().filter(|_| form.what == What::Bill);
        row()
            .w_full()
            .flex_wrap()
            .gap(em(0.4))
            .when(!is_new, |end| {
                end.child(key("remove", None, "Remove", Weighs::Little).ml(em(-0.5)).text_color(colours.red).on_click(listens(cx, |desk, cx| desk.remove_money(false, cx))))
            })
            .child(div().flex_1())
            .children(bill.map(|id| key("paid", None, if form.is_in { "It’s in" } else { "It’s paid" }, Weighs::Plain).on_click(listens(cx, move |desk, cx| desk.pay_bill(&id, cx)))))
            .when(is_new, |end| end.child(key("cancel", None, "Cancel", Weighs::Little).on_click(listens(cx, |desk, cx| desk.close_form(cx)))))
            .child(
                key("keep", None, if is_new { "Add" } else { "Done" }, if can { Weighs::Most } else { Weighs::Plain })
                    .when(!can, |key| key.text_color(colours.soft))
                    .on_click(listens(cx, |desk, cx| desk.keep_money(cx))),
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
        .children(desk.money.follows.iter().map(Follows::sees))
        .child(inside)
        .child(end)
}

// The one that is being changed in its place in a list, or a new one at the end of it.
fn is_made<'a>(what: What, id: Option<&str>, desk: &'a Desk) -> Option<&'a Form> {
    desk.money.form.as_ref().filter(|form| form.what == what && form.id.as_deref() == id)
}

// ---- the month ----

fn month_head(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let month = desk.money.shown_month();
    row()
        .flex_none()
        .w_full()
        .child(strong(format!("{} {}", days::month_name(month), month.year()), 1.0).flex_1())
        .child(step("month before", false, true).on_click(listens(cx, |desk, cx| desk.step_money(-1, cx))))
        .child(step("month after", true, !desk.money.is_this_month()).on_click(listens(cx, |desk, cx| desk.step_money(1, cx))))
}

fn budgets(all: &[Spent], money: &Money, desk: &Desk, cx: &mut Context<Desk>) -> Vec<AnyElement> {
    let coin = desk.coin();
    let mut rows: Vec<AnyElement> = Vec::new();
    for one in all {
        rows.push(match is_made(What::Budget, Some(&one.budget.id), desk) {
            Some(form) => maker(form, money, desk, cx).into_any_element(),
            None => budget_row(one, 0.45, &coin, cx).into_any_element(),
        });
    }
    match is_made(What::Budget, None, desk) {
        Some(form) => rows.push(maker(form, money, desk, cx).into_any_element()),
        None if all.is_empty() => rows.push(outline(What::Budget, "Make a budget", cx).mt(em(0.2)).into_any_element()),
        None => {}
    }
    rows
}

fn month_side(money: &Money, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let all = desk.budgets_shown();
    column()
        .id("the month")
        .flex_none()
        .w(em(MONTH))
        .h_full()
        .overflow_y_scroll()
        .track_scroll(&desk.money.follows[0].column)
        .pt(em(0.6))
        .pr(em(1.0))
        .pb(em(1.0))
        .pl(em(1.3))
        .child(month_head(desk, cx))
        .when(!all.is_empty(), |side| side.child(left_block(&all, 3.1, true, desk).mt(em(0.7))).child(stack(&all, 0.55).mt(em(0.85))))
        .child(heading("target", "Budgets", all.len(), None, What::Budget, cx))
        .children(budgets(&all, money, desk, cx))
}

// ---- the book ----

fn day_named(day: Date) -> String {
    match days::between(day, today()) {
        0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => region().day(day, true),
    }
}

fn pay_row(paid: &Paid, is_ghost: bool, money: &Money, coin: &Coin) -> Div {
    let colours = sheet();
    let budget = paid.what_for.as_ref().and_then(|name| money.budgets.iter().find(|one| same(&one.budget.is.what_for, name)));
    let (sign, hue) = match paid {
        Paid { to: Some(_), .. } => ("swap", colours.soft),
        Paid { amount, .. } if *amount > 0 => ("arrowdown", colours.green),
        Paid { what_for: Some(name), .. } => (sign_for(name), budget.map_or(colours.soft, |one| hue_is(one.budget.is.colour))),
        _ => ("receipt", colours.soft),
    };
    let under = match (&paid.to, &paid.what_for) {
        (Some(to), _) => format!("{} to {to}", paid.account),
        (None, Some(what_for)) => format!("{what_for} · {}", paid.account),
        (None, None) => paid.account.clone(),
    };
    let (amount, ink) = match paid.to {
        Some(_) => (coin.all(paid.amount.abs()), colours.soft),
        None if paid.amount > 0 => (coin.signed(paid.amount), colours.green),
        None => (coin.all(paid.amount), colours.ink),
    };
    let marks = |ink: Rgba| if is_ghost { colours.mark } else { ink };
    row()
        .flex_none()
        .w_full()
        .gap(em(0.7))
        .min_h(em(2.7))
        .py(em(0.25))
        .pl(em(0.35))
        .pr(em(0.45))
        .rounded(small_corners(MIDDLE))
        .when(is_ghost, |row| row.bg(colours.top).border(px(border().max(1.0))).border_color(colours.mark))
        .child(row().flex_none().justify_center().size(em(2.1)).rounded(small_corners(MIDDLE)).bg(faint(hue, 0.2)).child(icon(sign, 1.0, colours.ink)))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(one_line(strong(called(paid), 1.0).text_color(marks(colours.ink))))
                .child(one_line(words(under, 0.86).text_color(colours.soft))),
        )
        .child(strong(amount, 1.0).flex_none().whitespace_nowrap().text_color(marks(ink)))
}

fn by_day(money: &Money, ghost: Option<&Paid>, desk: &Desk, cx: &mut Context<Desk>) -> Vec<AnyElement> {
    let (colours, coin) = (sheet(), desk.coin());
    let tab = desk.money.tab.as_ref().filter(|tab| money.accounts.iter().any(|one| same(&one.account.is.name, tab)));
    let shown = |paid: &Paid| tab.is_none_or(|tab| is_of(paid, tab));
    let mut all: Vec<&Kept<Paid>> = money.paid.iter().filter(|one| shown(&one.is)).collect();
    // The newest first, also within a day.
    all.reverse();
    all.sort_by_key(|one| std::cmp::Reverse(one.is.day));
    let month = desk.money.shown_month();
    let ghost = ghost.filter(|ghost| shown(ghost) && days::first_of(ghost.day) == month);
    let mut on: Vec<Date> = all.iter().map(|one| one.is.day).chain(ghost.map(|ghost| ghost.day)).collect();
    on.sort_by(|one, other| other.cmp(one));
    on.dedup();
    let mut rows = Vec::new();
    for day in on {
        let here = || all.iter().filter(move |one| one.is.day == day);
        let ghost = ghost.filter(|ghost| ghost.day == day);
        let total = sum(here().map(|one| &one.is).chain(ghost));
        rows.push(
            row()
                .flex_none()
                .w_full()
                .justify_between()
                .mt(em(0.7))
                .mb(em(0.15))
                .pl(em(0.3))
                .pr(em(0.45))
                .text_color(colours.soft)
                .child(strong(day_named(day), 0.86))
                .child(strong(coin.signed(total), 0.86))
                .into_any_element(),
        );
        rows.extend(ghost.map(|ghost| pay_row(ghost, true, money, &coin).into_any_element()));
        for one in here() {
            if let Some(form) = is_made(What::Paid, Some(&one.id), desk) {
                rows.push(maker(form, money, desk, cx).into_any_element());
                continue;
            }
            let opens = (*one).clone();
            rows.push(
                pay_row(&one.is, false, money, &coin)
                    .id(id_of("paid", &one.id))
                    .cursor_pointer()
                    .hover(|row| row.bg(colours.tint))
                    .on_click(listens(cx, move |desk, cx| desk.open_payment(&opens, cx)))
                    .into_any_element(),
            );
        }
    }
    rows
}

fn add_line(desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let is_typed = desk.money.types == Some(Types::Add);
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
        .capture_any_mouse_down(cx.listener(|desk, _: &MouseDownEvent, _, cx| desk.type_in_money(Types::Add, cx)))
        .child(icon("plus", 1.0, colours.ink))
        .child(div().flex_1().min_w_0().h_full().flex().font_weight(FontWeight::SEMIBOLD).child(typed_line(desk.money.field(Types::Add), "Add a payment", 1.0, is_typed, cx)))
}

// What it will be, before it is added.
fn will_be(paid: &Paid, money: &Money, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let (colours, coin) = (sheet(), desk.coin());
    let amount = if paid.to.is_some() { coin.all(paid.amount.abs()) } else { coin.signed(paid.amount) };
    let what = paid.note.as_ref().map_or_else(String::new, |note| if paid.amount < 0 { format!(" on {note}") } else { format!(" · {note}") });
    let day = if paid.day == today() { String::new() } else { format!(", {}", day_named(paid.day)) };
    let what_for = for_which("line for", paid.what_for.as_ref(), money, |desk, to, cx| desk.pick_for_line(|picked| picked.what_for = Some(to), cx), cx);
    let from = from_which("line from", Some(&paid.account), money, |desk, to, cx| desk.pick_for_line(|picked| picked.account = Some(to), cx), cx);
    column()
        .flex_none()
        .w_full()
        .mt(em(0.5))
        .gap(em(0.55))
        .py(em(0.75))
        .px(em(0.85))
        .rounded(small_corners(CARD))
        .bg(colours.top)
        .border(px(border().max(1.0)))
        .border_color(colours.edge)
        .child(
            row()
                .w_full()
                .gap(em(0.6))
                .child(icon(if paid.amount > 0 { "arrowdown" } else { "receipt" }, 1.05, colours.ink))
                .child(one_line(figure(format!("{amount}{what}{day}"), 1.15)).flex_1())
                .child(key("add", None, "Add", Weighs::Most).on_click(listens(cx, |desk, cx| desk.add_payment(cx)))),
        )
        .when(paid.to.is_none() && paid.amount < 0, |will| will.children(line_of("For", what_for)))
        .children(line_of(if paid.amount > 0 { "To" } else { "From" }, from).filter(|_| money.accounts.len() > 1))
}

// The other thing it could mean, in the part that is for.
fn means_too(desk: &Desk, cx: &mut Context<Desk>) -> Option<Stateful<Div>> {
    let meant = desk.means_too(cx)?;
    let colours = sheet();
    let (sign, part) = match meant.writes.first()? {
        Write::New(Piece::Eaten(_)) => ("bowl", "Fitness"),
        Write::New(Piece::Lifted(_)) => ("dumbbell", "Fitness"),
        Write::New(Piece::Weight(_)) => ("scale", "Fitness"),
        Write::New(Piece::Felt(_)) => ("smile", "Moods"),
        Write::New(Piece::Reminder(_)) => ("bell", "Clock"),
        _ => ("flame", "Habits"),
    };
    Some(
        row()
            .id("something else")
            .flex_none()
            .w_full()
            .mt(em(0.3))
            .gap(em(0.6))
            .py(em(0.4))
            .px(em(0.85))
            .rounded(small_corners(MIDDLE))
            .cursor_pointer()
            .hover(|row| row.bg(colours.tint))
            .child(icon(sign, 0.95, colours.soft))
            .child(one_line(strong(format!("{}, in {part}", meant.says), 0.93).text_color(colours.soft)))
            .on_click(listens(cx, |desk, cx| desk.add_other(cx))),
    )
}

fn tabs(money: &Money, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let all = std::iter::once(None).chain(money.accounts.iter().map(|one| Some(one.account.is.name.clone())));
    row().flex_none().w_full().flex_wrap().gap(em(0.15)).mt(em(0.6)).children(all.map(|tab| {
        let is_on = desk.money.tab == tab;
        let name = tab.clone().unwrap_or_else(|| "All".into());
        row()
            .id(id_of("tab", &name))
            .flex_none()
            .h(em(1.75))
            .px(em(0.7))
            .rounded(small_corners(SMALL))
            .cursor_pointer()
            .when(is_on, |tab| tab.bg(colours.tint_on))
            .text_color(if is_on { colours.ink } else { colours.soft })
            .hover(|tab| tab.text_color(colours.ink))
            .child(strong(name, 0.9).whitespace_nowrap())
            .on_click(listens(cx, move |desk, cx| desk.show_account(tab.clone(), cx)))
    }))
}

fn unread(money: &Money, cx: &mut Context<Desk>) -> Option<Div> {
    let many = money.unread;
    let says = if many == 1 { "1 line without an amount".to_owned() } else { format!("{many} lines without an amount") };
    (many > 0).then(|| {
        row()
            .flex_none()
            .w_full()
            .gap(em(0.6))
            .mt(em(0.5))
            .py(em(0.35))
            .pl(em(0.8))
            .pr(em(0.45))
            .rounded(small_corners(MIDDLE))
            .bg(sheet().tint)
            .child(icon("page", 0.95, sheet().ink))
            .child(one_line(strong(says, 1.0)).flex_1())
            .child(key("show them", None, "Show", Weighs::Little).on_click(listens(cx, |desk, cx| desk.show_unread(cx))))
    })
}

// The line and what comes of it, and the payments: apart, since only those are scrolled.
fn book(money: &Money, desk: &Desk, cx: &mut Context<Desk>) -> (Div, Vec<AnyElement>, Option<Div>) {
    let paid = desk.payment(cx);
    let is_typing = !desk.money.typed(Types::Add, cx).is_empty();
    let head = column()
        .flex_none()
        .w_full()
        .child(add_line(desk, cx))
        .children(paid.as_ref().map(|paid| will_be(paid, money, desk, cx)))
        .children(means_too(desk, cx))
        .when(!is_typing && !money.paid.is_empty() && money.accounts.len() > 1, |head| head.child(tabs(money, desk, cx)));
    let rows = by_day(money, paid.as_ref(), desk, cx);
    (head, rows, unread(money, cx).filter(|_| !is_typing))
}

// ---- the side ----

fn net(money: &Money, coin: &Coin) -> Div {
    let all: i64 = money.accounts.iter().map(|one| one.now).sum();
    row().flex_none().w_full().items_baseline().justify_between().px(em(0.3)).child(strong("All accounts", 0.9).text_color(sheet().soft)).child(figure(coin.all(all), 1.5))
}

fn account_row(one: &Balance, coin: &Coin, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let opens = one.clone();
    row()
        .id(id_of("account", &one.account.id))
        .flex_none()
        .w_full()
        .gap(em(0.6))
        .min_h(em(2.35))
        .py(em(0.15))
        .px(em(0.3))
        .rounded(small_corners(MIDDLE))
        .cursor_pointer()
        .hover(|row| row.bg(colours.tint))
        .child(row().flex_none().justify_center().w(em(1.9)).child(icon(sign_of_account(&one.account.is.name), 1.0, colours.soft)))
        .child(one_line(strong(one.account.is.name.clone(), 1.0)).flex_1())
        .child(strong(coin.all(one.now), 1.0).flex_none().whitespace_nowrap())
        .on_click(listens(cx, move |desk, cx| desk.open_account(&opens, cx)))
}

fn bill_row(one: &Kept<Bill>, high: f32, coin: &Coin, cx: &mut Context<Desk>) -> Stateful<Div> {
    let (colours, is) = (sheet(), &one.is);
    let is_due = is.next <= today();
    let (opens, pays) = (one.clone(), one.id.clone());
    let month: String = days::month_name(is.next).chars().take(3).collect();
    row()
        .id(id_of("bill", &one.id))
        .flex_none()
        .w_full()
        .gap(em(0.6))
        .min_h(em(high))
        .py(em(0.15))
        .px(em(0.3))
        .rounded(small_corners(MIDDLE))
        .cursor_pointer()
        .hover(|row| row.bg(colours.tint))
        .child(
            column()
                .flex_none()
                .items_center()
                .w(em(2.5))
                .py(em(if high < 2.4 { 0.1 } else { 0.2 }))
                .rounded(small_corners(SMALL))
                .bg(if is_due { colours.mark } else { colours.tint })
                .text_color(if is_due { ink_on(colours.mark) } else { colours.ink })
                .child(figure(is.next.day().to_string(), 1.05))
                .child(strong(month, 0.72).line_height(relative(1.1)).when(!is_due, |month| month.text_color(colours.soft))),
        )
        .child(
            column()
                .flex_1()
                .min_w_0()
                .child(one_line(strong(is.name.clone(), 1.0)))
                .child(row().w_full().min_w_0().gap(em(0.3)).child(icon("repeat", 0.75, colours.soft)).child(one_line(words(format!("{} · {}", often(is.every), is.account), 0.86).text_color(colours.soft)))),
        )
        .child(
            column()
                .flex_none()
                .items_end()
                .gap(em(0.1))
                .child(strong(coin.signed(is.amount), 1.0).whitespace_nowrap().when(is.amount > 0, |amount| amount.text_color(colours.green)))
                .when(is_due, |end| {
                    let name = if is.amount > 0 { "It’s in" } else { "It’s paid" };
                    end.child(key(id_of("pay", &pays), None, name, Weighs::Plain).h(em(1.55)).on_click(listens(cx, move |desk, cx| desk.pay_bill(&pays, cx))))
                }),
        )
        .on_click(listens(cx, move |desk, cx| {
            desk.show_money(cx);
            desk.open_bill(&opens, cx);
        }))
}

fn goal_row(one: &Kept<Goal>, coin: &Coin, cx: &mut Context<Desk>) -> Stateful<Div> {
    let (colours, is) = (sheet(), &one.is);
    let is_met = is.saved >= is.amount;
    let opens = one.clone();
    column()
        .id(id_of("goal", &one.id))
        .flex_none()
        .w_full()
        .gap(em(0.3))
        .py(em(0.4))
        .px(em(0.3))
        .rounded(small_corners(SMALL))
        .cursor_pointer()
        .hover(|row| row.bg(colours.tint))
        .child(
            row()
                .w_full()
                .gap(em(0.4))
                .child(one_line(strong(is.name.clone(), 1.0)))
                .when(is_met, |name| name.child(icon("tick", 0.85, colours.green)))
                .child(div().flex_1())
                .child(strong(coin.short(is.saved), 0.9).flex_none())
                .child(words(format!("of {}", coin.short(is.amount)), 0.9).flex_none().whitespace_nowrap().text_color(colours.soft)),
        )
        .child(bar(share_of(is.saved, is.amount), 0.28, if is_met { colours.green } else { colours.mark }))
        .on_click(listens(cx, move |desk, cx| desk.open_goal(&opens, cx)))
}

// Those that are next come first.
fn coming(money: &Money) -> Vec<&Kept<Bill>> {
    let mut all: Vec<_> = money.bills.iter().collect();
    all.sort_by_key(|one| one.is.next);
    all
}

fn coins(money: &Money, desk: &Desk, cx: &mut Context<Desk>) -> Option<Div> {
    if desk.money.types != Some(Types::Coin) {
        return None;
    }
    let colours = sheet();
    let found = desk.found_coins(cx);
    let nth = desk.money.nth.min(found.len().saturating_sub(1));
    let list = found.into_iter().enumerate().map(|(at, (code, name))| {
        row()
            .id(("currency", at))
            .h(em(2.0))
            .px(em(0.6))
            .gap(em(0.5))
            .rounded(small_corners(SMALL))
            .cursor_pointer()
            .when(at == nth, |row| row.bg(colours.tint_on))
            .hover(|row| row.bg(colours.tint))
            .child(one_line(strong(name, 1.0)).flex_1())
            .when(money.coin.as_deref() == Some(code), |row| row.child(icon("tick", 0.8, colours.ink)))
            .child(words(code, 0.88).text_color(colours.soft))
            .on_click(listens(cx, move |desk, cx| desk.pick_coin(code, cx)))
    });
    let list: Vec<_> = list.collect();
    Some(column().flex_none().w_full().mb(em(0.3)).child(typed(Types::Coin, "A currency", None, desk, cx).w_full()).child(column().w_full().p(em(0.2)).children(list)))
}

fn sides(money: &Money, desk: &Desk, cx: &mut Context<Desk>) -> [Div; 3] {
    let coin = desk.coin();
    let made = |what: What, id: Option<&str>, cx: &mut Context<Desk>| is_made(what, id, desk).map(|form| maker(form, money, desk, cx).into_any_element());
    // Before there is an amount it is the one Windows has.
    let currency = money.coin.clone().unwrap_or_else(|| "Currency".into());
    let currency = key("the currency", None, currency, Weighs::Little).h(em(1.6)).px(em(0.5)).on_click(listens(cx, |desk, cx| desk.choose_coin(cx)));
    let head = heading("bank", "Accounts", money.accounts.len(), Some(currency.into_any_element()), What::Account, cx);
    let mut accounts = column().w_full().flex_none().child(head).children(coins(money, desk, cx));
    for one in &money.accounts {
        let row = made(What::Account, Some(&one.account.id), cx).unwrap_or_else(|| account_row(one, &coin, cx).into_any_element());
        accounts = accounts.child(row);
    }
    let new = made(What::Account, None, cx).or_else(|| money.accounts.is_empty().then(|| outline(What::Account, "Add an account", cx).into_any_element()));
    let accounts = accounts.children(new);

    let mut bills = column().w_full().flex_none().child(heading("calendar", "Coming up", money.bills.len(), None, What::Bill, cx));
    for one in coming(money) {
        let row = made(What::Bill, Some(&one.id), cx).unwrap_or_else(|| bill_row(one, 2.6, &coin, cx).into_any_element());
        bills = bills.child(row);
    }
    let new = made(What::Bill, None, cx).or_else(|| money.bills.is_empty().then(|| outline(What::Bill, "Add a bill or payday", cx).into_any_element()));
    let bills = bills.children(new);

    let mut goals = column().w_full().flex_none().child(heading("piggy", "Saving for", money.goals.len(), None, What::Goal, cx));
    for one in &money.goals {
        let row = made(What::Goal, Some(&one.id), cx).unwrap_or_else(|| goal_row(one, &coin, cx).into_any_element());
        goals = goals.child(row);
    }
    let new = made(What::Goal, None, cx).or_else(|| money.goals.is_empty().then(|| outline(What::Goal, "Add a goal", cx).into_any_element()));
    [accounts, bills, goals.children(new)]
}

// ---- all of it ----

pub fn full((w, h): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let page = div().w_full().h(px(h)).text_color(colours.ink);
    let Some(money) = desk.money_shown() else { return page.into_any_element() };
    // The accounts, bills and budgets are what they are now, whatever month is looked at.
    let now = desk.money_now().unwrap_or(money);
    if w < NARROW {
        return page.child(narrow(money, now, w, desk, cx)).into_any_element();
    }
    let (head, rows, unread) = book(money, desk, cx);
    let book = column()
        .flex_1()
        .min_w_0()
        .h_full()
        .pt(em(0.75))
        .px(em(1.2))
        .pb(em(0.9))
        .bg(colours.card)
        .child(head)
        .child(column().id("payments").flex_1().min_h_0().w_full().overflow_y_scroll().children(rows))
        .children(unread);
    let coin = desk.coin();
    let side = column()
        .id("the side")
        .flex_none()
        .w(em(SIDE))
        .h_full()
        .overflow_y_scroll()
        .track_scroll(&desk.money.follows[1].column)
        .pt(em(0.75))
        .pr(em(1.3))
        .pb(em(1.0))
        .pl(em(1.1))
        .when(!now.accounts.is_empty(), |side| side.child(net(now, &coin)))
        .children(sides(now, desk, cx));
    page.flex().child(month_side(now, desk, cx)).child(book).child(side).into_any_element()
}

fn narrow(money: &Money, now: &Money, w: f32, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let (colours, coin) = (sheet(), desk.coin());
    let all = desk.budgets_shown();
    let has_two = w / f32::from(em(1.0)) > 33.0;
    let is_made_here = desk.money.form.as_ref().is_some_and(|form| form.what == What::Budget);
    let left = column().flex_1().min_w_0().when(!all.is_empty(), |left| left.child(left_block(&all, 2.5, false, desk).mt(em(0.2))).child(stack(&all, 0.55).mt(em(0.7))));
    // The first three beside it, and the rest under both.
    let few: Vec<_> = all.iter().take(3).map(|one| budget_row(one, 0.25, &coin, cx)).collect();
    let more: Vec<_> = all.iter().skip(3).map(|one| budget_row(one, 0.3, &coin, cx)).collect();
    let top = if all.is_empty() || is_made_here {
        column().w_full().when(is_made_here, |top| top.child(left)).children(budgets(&all, now, desk, cx))
    } else if has_two {
        let half = more.len().div_ceil(2);
        let mut more = more.into_iter();
        let one: Vec<_> = more.by_ref().take(half).collect();
        column()
            .w_full()
            .child(row().w_full().items_start().gap(em(1.2)).child(left).child(column().flex_1().min_w_0().children(few)))
            .child(row().w_full().items_start().gap(em(1.2)).child(column().flex_1().min_w_0().children(one)).child(column().flex_1().min_w_0().children(more)))
    } else {
        column().w_full().child(left.flex_none().mb(em(0.5))).children(few).children(more)
    };
    let (head, rows, unread) = book(money, desk, cx);
    column()
        .id("money")
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&desk.money.follows[1].column)
        .child(
            column()
                .flex_none()
                .w_full()
                .pt(em(0.4))
                .pb(em(0.7))
                .px(em(1.15))
                .child(
                    row().w_full().child(month_head(desk, cx).flex_1()).when(!all.is_empty(), |head| {
                        head.child(sign_key("make a budget", "plus", 1.9, 0.9, false).on_click(listens(cx, |desk, cx| desk.new_form(What::Budget, cx))))
                    }),
                )
                .child(top),
        )
        .child(column().flex_none().w_full().pt(em(0.7)).px(em(1.15)).pb(em(0.9)).bg(colours.card).child(head).children(rows).children(unread))
        .child(
            column().flex_none().w_full().pt(em(0.7)).px(em(1.15)).pb(em(1.0)).when(!now.accounts.is_empty(), |side| side.child(net(now, &coin))).children(sides(now, desk, cx)),
        )
        .into_any_element()
}

// ---- on Home, and from the top bar ----

pub fn face(desk: &Desk, (w, h): (f32, f32), cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let Some(money) = desk.money_now() else { return div().into_any_element() };
    let (unit, coin) = (f32::from(em(1.0)), desk.coin());
    let face = column().size_full().px(em(0.85)).pt(em(0.25)).pb(em(0.7)).text_color(colours.ink);
    let Some(left) = money.left else {
        return face
            .items_start()
            .child(strong(days::month_name(today()), 0.86).text_color(colours.soft))
            .child(div().flex_1())
            .child(key("make a budget", Some("plus"), "Make a budget", Weighs::Plain).on_click(listens(cx, |desk, cx| desk.open_money_to_make(cx))))
            .into_any_element();
    };
    let said = coin.all(left);
    // A long amount is a little smaller.
    let size = (2.25_f32).min((w / unit - 1.7) / (said.chars().count() as f32 * 0.56));
    let face = face
        .child(strong("Left this month", 0.86).text_color(colours.soft))
        .child(figure(said, size).when(left < 0, |left| left.text_color(colours.red)))
        .child(stack(&money.budgets, 0.45).mt(em(0.4)));
    let room = h / unit - 5.25;
    if room < 5.2 {
        return face.child(div().flex_1()).child(words(big_first(&days_to_go()), 0.86).text_color(colours.soft)).into_any_element();
    }
    let next = coming(money).first().map(|one| bill_row(one, 2.3, &coin, cx).px(em(0.0)));
    let fits = ((room - if next.is_some() { 2.7 } else { 0.0 }) / 2.2).max(1.0) as usize;
    let rows: Vec<_> = money.budgets.iter().take(fits).map(|one| budget_row(one, 0.28, &coin, cx).px(em(0.1))).collect();
    face.child(column().w_full().mt(em(0.35)).children(rows)).child(div().flex_1()).children(next).into_any_element()
}

fn hair() -> Div {
    div().flex_none().w_full().h(px(border().max(1.0))).mt(em(0.6)).mb(em(0.45)).bg(line_colour(1.0))
}

pub fn small(desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let Some(money) = desk.money_now() else { return div().h(em(3.0)).into_any_element() };
    let (colours, coin) = (sheet(), desk.coin());
    let panel = column().w_full();
    let panel = match money.left {
        Some(left) => panel
            .child(strong("Left this month", 0.9).text_color(colours.soft))
            .child(figure(coin.all(left), 3.2).when(left < 0, |left| left.text_color(colours.red)))
            .child(words(format!("of {} · {}", coin.short(all_of(&money.budgets)), days_to_go()), 0.93).mt(em(0.1)).text_color(colours.soft))
            .child(stack(&money.budgets, 0.55).mt(em(0.75)).mb(em(0.3)))
            .children(money.budgets.iter().map(|one| budget_row(one, 0.3, &coin, cx).px(em(0.15))).collect::<Vec<_>>()),
        None => panel
            .items_start()
            .child(figure(days::month_name(today()), 1.3).mb(em(0.7)))
            .child(key("make a budget", Some("plus"), "Make a budget", Weighs::Plain).on_click(listens(cx, |desk, cx| desk.open_money_to_make(cx)))),
    };
    let next: Vec<_> = coming(money).into_iter().take(2).map(|one| bill_row(one, 2.5, &coin, cx).px(em(0.0))).collect();
    panel
        .when(!next.is_empty(), |panel| panel.child(hair()).children(next))
        .when(!money.accounts.is_empty(), |panel| panel.child(hair()).child(net(money, &coin).px(em(0.0))))
        .into_any_element()
}

// What the top bar says: without what is behind the point.
pub fn chip_says(desk: &Desk) -> Option<String> {
    desk.money_now()?.left.map(|left| desk.coin().whole(left))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_has_its_picture() {
        assert_eq!([sign_for("Eating out"), sign_for("Groceries"), sign_for("Transport"), sign_for("Going out"), sign_for("Rent"), sign_for("Odds")], ["bowl", "bowl", "car", "smile", "house", "receipt"]);
        // A word is only meant from its beginning.
        assert_eq!([sign_for("Cards"), sign_for("Theatre"), sign_for("Buses")], ["receipt", "receipt", "receipt"]);
        assert_eq!([sign_for("Car"), sign_for("Bus"), sign_for("Gas")], ["car"; 3]);
        assert_eq!([sign_of_account("Current account"), sign_of_account("Savings"), sign_of_account("Credit card"), sign_of_account("Cash")], ["bank", "piggy", "card", "coins"]);
    }

    #[test]
    fn a_share_is_never_more_than_all_of_it() {
        assert_eq!([share_of(5, 10), share_of(30, 10), share_of(-5, 10), share_of(5, 0)], [0.5, 1.0, 0.0, 0.0]);
    }
}
