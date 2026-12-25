// Moods, as it was drawn: this month's jar on its shelf beside the day, the year in twelve jars, the journal, and the user's own moods.

use bombers_shared::parts::{Feel, Felt, Kept, Mood, Moods};
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, Div, FontWeight, MouseDownEvent, Rgba, Stateful, Window, div, px, relative, rgb};
use jiff::civil::{Date, date};

use crate::area::{Face, Letters, area};
use crate::days;
use crate::desk::Desk;
use crate::desk::moods::{COLOURS, FACES, GONE, Types, View, colour_of, felt, mood, most, same, today};
use crate::jar::{Marble, SHAPE};
use crate::kit::*;
use crate::look::*;
use crate::region::region;
use crate::theme::{blend, faint};

const NARROW: f32 = 640.0;
const LOW: f32 = 400.0;
const HEAD: f32 = 3.2;
const VIEWS: [(View, &str, &str); 4] = [(View::Today, "feather", "Today"), (View::Year, "jar", "Year"), (View::Journal, "journal", "Journal"), (View::Mine, "sliders", "Your moods")];
const FEELS: [(Feel, &str); 3] = [(Feel::Good, "Good"), (Feel::Neither, "Neither"), (Feel::Bad, "Bad")];
const HINT: &str = "A few words about today";
// A day has room for so many marbles in the month.
const IN_A_DAY: usize = 4;
const SHORT: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

// How much room there is, in letters.
#[derive(Clone, Copy)]
struct Room {
    w: f32,
    h: f32,
    is_narrow: bool,
    is_low: bool,
}

fn big(text: impl Into<gpui::SharedString>, size: f32) -> Div {
    strong(text, size).font_family(display())
}

fn many(marbles: usize) -> String {
    match marbles {
        0 => "No marbles yet".into(),
        1 => "1 marble".into(),
        _ => format!("{marbles} marbles"),
    }
}

fn last_of(month: Date) -> Date {
    month.last_of_month()
}

fn marbles_of(desk: &Desk, all: &Moods, month: Date) -> Vec<Marble> {
    let felt = felt(all, days::first_of(month), last_of(month));
    let of = |felt: &Kept<Felt>| felt.is.moods.iter().enumerate().map(|(nth, name)| Marble { colour: colour_of(all, name), falls: desk.moods.falls(&felt.id, nth) }).collect::<Vec<_>>();
    felt.into_iter().flat_map(of).collect()
}

fn listens(cx: &Context<Desk>, does: impl Fn(&mut Desk, &mut Context<Desk>) + 'static) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    cx.listener(move |desk, _: &ClickEvent, _, cx| {
        // What it lies on may take presses too.
        cx.stop_propagation();
        does(desk, cx);
    })
}

pub fn full((w, h): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let page = &desk.moods;
    let unit = f32::from(em(1.0));
    let room = Room { w: w / unit, h: h / unit, is_narrow: w < NARROW, is_low: h < LOW };
    let year = match page.view {
        View::Today => page.day().year(),
        View::Year => page.shown_year(),
        View::Journal => page.shown_month().year(),
        View::Mine => today().year(),
    };
    let shown = desk.moods_of(year).map(|all| match page.view {
        View::Today if room.is_low => today_low(all, room, desk, cx),
        View::Today if room.is_narrow => today_narrow(all, desk, cx),
        View::Today => today_wide(all, room, desk, cx),
        View::Year => whole_year(all, year, room, desk, cx),
        View::Journal => journal(all, room, desk, cx),
        View::Mine => mine(all, room, desk, cx),
    });
    column().w_full().min_h(px(h)).text_color(sheet().ink).child(head(room, desk, cx)).children(shown).into_any_element()
}

fn head(room: Room, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let (page, colours) = (&desk.moods, sheet());
    let views = VIEWS.map(|(view, sign, name)| {
        let is_on = page.view == view;
        row()
            .id(name)
            .justify_center()
            .gap(em(0.45))
            .h(em(2.0))
            .when_else(room.is_narrow, |key| key.w(em(2.1)), |key| key.px(em(0.8)))
            .rounded(small_corners(SMALL))
            .cursor_pointer()
            .text_color(if is_on { colours.ink } else { colours.soft })
            .when(is_on, |key| key.bg(colours.tint_on))
            .when(!is_on, |key| key.hover(|key| key.bg(colours.tint)))
            .child(icon(sign, 0.95, colours.ink))
            .when(!room.is_narrow, |key| key.child(strong(name, 0.93).whitespace_nowrap()))
            .on_click(listens(cx, move |desk, cx| desk.look_at_moods(view, cx)))
    });
    let when = match page.view {
        View::Today => Some(region().day(page.day(), room.is_narrow)),
        View::Year => Some(page.shown_year().to_string()),
        View::Journal => Some(format!("{} {}", days::month_name(page.shown_month()), page.shown_month().year())),
        View::Mine => None,
    };
    let steps = when.filter(|_| page.changes.is_none() || page.view != View::Today).map(|when| {
        let can = desk.can_step_moods();
        row()
            .flex_none()
            .gap(em(0.3))
            .child(step("before", false, true).on_click(listens(cx, |desk, cx| desk.step_moods(-1, cx))))
            .child(strong(when, 1.0).whitespace_nowrap())
            .child(step("after", true, can).when(can, |key| key.on_click(listens(cx, |desk, cx| desk.step_moods(1, cx)))))
    });
    row().flex_none().h(em(HEAD)).px(em(1.3)).gap(em(0.15)).children(views).child(div().flex_1()).children(steps)
}

// ---- today ----

fn asks(desk: &Desk) -> String {
    let day = desk.moods.day();
    match days::between(day, today()) {
        0 => "How was today?".into(),
        1 => "How was yesterday?".into(),
        2..7 => format!("How was {}?", days::WEEKDAYS[day.weekday().to_monday_zero_offset() as usize]),
        _ => format!("How was {}?", region().day_and_month(day, false)),
    }
}

// A jar on its plank.
fn plank() -> Div {
    let colours = sheet();
    let round = small_corners(SMALL);
    column()
        .w_full()
        .flex_none()
        .child(div().w_full().h(em(0.5)).rounded_t(round).bg(blend(colours.tint, colours.orange, 0.26)))
        .child(div().w_full().h(em(0.9)).rounded_b(round).bg(blend(colours.edge, colours.orange, 0.38)))
}

fn today_wide(all: &Moods, room: Room, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let day = desk.moods.day();
    let marbles = marbles_of(desk, all, day);
    let stand = 34.0_f32.min(room.w * 0.39);
    // The jar, the plank, how many there are, and the air under them.
    let jar = 16.0_f32.min((room.h - HEAD - 8.0) / SHAPE).min(stand - 6.0).max(6.0);
    let left = column()
        .flex_none()
        .w(em(stand))
        .items_center()
        .justify_end()
        .pb(em(2.6))
        .child(desk.jars.draw(jar, day, &marbles, Some(days::month_name(day))))
        .child(div().w(em((jar * 1.56).min(stand - 2.0))).mt(em(-0.35)).child(plank()))
        .child(big(many(marbles.len()), 1.65).mt(em(1.0)));
    let kinds: Vec<_> = all.moods.iter().collect();
    let right = column()
        .flex_1()
        .min_w_0()
        .pt(em(0.6))
        .pr(em(2.4))
        .pb(em(1.4))
        .pl(em(0.6))
        .child(big(asks(desk), 1.95).mt(em(0.2)).mb(em(0.8)))
        .child(feels(&kinds, 6, (2.3, 0.86), desk, cx))
        .child(typed(5.8, desk, cx).mt(em(1.0)))
        .child(act(all, desk, cx))
        .child(div().flex_1().min_h(em(1.1)))
        .child(month(all, day, cx));
    row().items_stretch().w_full().flex_1().child(left).child(right).into_any_element()
}

fn today_narrow(all: &Moods, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let day = desk.moods.day();
    let marbles = marbles_of(desk, all, day);
    let says = match marbles.len() {
        0 => format!("No marbles in {}", days::month_name(day)),
        some => format!("{} in {}", many(some), days::month_name(day)),
    };
    let kinds: Vec<_> = all.moods.iter().collect();
    column()
        .w_full()
        .flex_1()
        .px(em(1.4))
        .pt(em(0.2))
        .pb(em(1.2))
        .child(
            row()
                .items_end()
                .gap(em(1.1))
                .mb(em(0.9))
                .child(desk.jars.draw(8.2, day, &marbles, None))
                .child(column().gap(em(0.15)).min_w_0().child(big(asks(desk), 1.7)).child(strong(says, 1.0))),
        )
        .child(feels(&kinds, 6, (2.1, 0.8), desk, cx))
        .child(typed(5.8, desk, cx).mt(em(1.0)))
        .child(act(all, desk, cx))
        .child(div().flex_1().min_h(em(1.1)))
        .child(month(all, day, cx))
        .into_any_element()
}

fn today_low(all: &Moods, room: Room, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let day = desk.moods.day();
    let jar = 7.6_f32.min((room.h - HEAD - 1.2) / SHAPE).max(3.0);
    // As many as have room for their names. Where the jar would leave too little of it, it makes way.
    let beside = room.w - 2.4 - jar - 1.0;
    let has_jar = beside >= 18.0;
    let across = ((if has_jar { beside } else { room.w - 2.4 }) / 4.5).clamp(3.0, 12.0) as usize;
    let rows = if room.h - HEAD < 14.0 { 1 } else { 2 };
    row()
        .items_stretch()
        .w_full()
        .flex_1()
        .gap(em(1.0))
        .px(em(1.2))
        .pt(em(0.3))
        .pb(em(0.9))
        .when(has_jar, |page| page.child(column().flex_none().justify_end().child(desk.jars.draw(jar, day, &marbles_of(desk, all, day), None))))
        .child(
            column()
                .flex_1()
                .min_w_0()
                .justify_center()
                .child(feels(&most(all, (across * rows).min(12)), across, (1.7, 0.78), desk, cx))
                .child(row().mt(em(0.55)).gap(em(0.5)).child(typed(2.4, desk, cx).flex_1().min_w_0().h(em(2.4)).overflow_hidden()).child(drops(desk, cx))),
        )
        .into_any_element()
}

// The moods to pick from. `sizes` is of the marbles and of their names.
fn feels(kinds: &[&Kept<Mood>], across: usize, (size, name): (f32, f32), desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let colours = sheet();
    let cell = |kind: &Kept<Mood>| {
        let is_on = desk.moods.picked.iter().any(|picked| same(picked, &kind.is.name));
        let picks = kind.is.name.clone();
        column()
            .id(gpui::SharedString::from(kind.id.clone()))
            .group("mood")
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(em(0.26))
            .pt(em(0.39))
            .pb(em(0.34))
            .rounded(small_corners(MIDDLE))
            .cursor_pointer()
            .when(is_on, |cell| cell.bg(colours.tint_on))
            .when(!is_on, |cell| cell.hover(|cell| cell.bg(colours.tint)))
            .child(div().relative().group_hover("mood", |marble| marble.top(em(-0.12))).child(desk.jars.marble(kind.is.colour.0, size, is_on)))
            .child(one_line(words(kind.is.name.clone(), name).when(is_on, |name| name.font_weight(FontWeight::SEMIBOLD))).max_w_full().px(em(0.1)))
            .on_click(listens(cx, move |desk, cx| desk.pick_mood(&picks, cx)))
    };
    let rows = kinds.chunks(across).map(|some| {
        let empty = (some.len()..across).map(|_| div().flex_1().min_w_0());
        row().w_full().items_stretch().gap(em(0.3)).children(some.iter().map(|kind| cell(kind))).children(empty)
    });
    column().w_full().flex_none().gap(em(0.4)).children(rows)
}

fn reading(size: f32, high: f32) -> Letters {
    let colours = sheet();
    Letters { size: 14.0 * size, high: 14.0 * size * high, weight: FontWeight::NORMAL, face: Face::Serif, ink: colours.ink, soft: colours.soft, accent: colours.mark }
}

fn typed(high: f32, desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let colours = sheet();
    let is_typed = desk.moods.types == Types::Words;
    let air = if high < 3.0 { 0.42 } else { 0.8 };
    div()
        .id("the words")
        .w_full()
        .flex_none()
        .min_h(em(high))
        .py(em(air))
        .px(em(1.0))
        .rounded(small_corners(CARD))
        .bg(colours.card)
        .border(px(if is_typed { border() + 1.0 } else { border().min(1.0) }))
        .border_color(if is_typed { colours.mark } else { line_colour(0.8) })
        .capture_any_mouse_down(cx.listener(|desk, _: &MouseDownEvent, _, cx| desk.type_mood(Types::Words, cx)))
        .child(area("words", &desk.moods.words, Some(HINT), reading(1.04, 1.55), None, cx))
}

fn drops(desk: &Desk, cx: &mut Context<Desk>) -> Stateful<Div> {
    let can = !desk.moods.picked.is_empty();
    let name = if desk.moods.changes.is_some() { "Keep" } else { "Drop in" };
    key("drop in", Some(if desk.moods.changes.is_some() { "tick" } else { "jar" }), name, if can { Weighs::Most } else { Weighs::Plain })
        .h(em(2.4))
        .px(em(1.2))
        .when(!can, |key| key.text_color(sheet().soft).cursor_default())
        .on_click(listens(cx, |desk, cx| desk.drop_in(cx)))
}

fn act(all: &Moods, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let picked = desk.moods.picked.iter().take(16).map(|name| desk.jars.marble(colour_of(all, name), 1.2, false));
    row()
        .flex_none()
        .w_full()
        .gap(em(0.25))
        .mt(em(0.85))
        .children(picked)
        .child(div().flex_1())
        .when(desk.moods.changes.is_some(), |act| {
            act.child(key("remove felt", Some("trash"), "Remove", Weighs::Little).h(em(2.4)).mr(em(0.35)).on_click(listens(cx, |desk, cx| desk.remove_felt(cx))))
        })
        .child(drops(desk, cx))
}

// The month a day at a time, each with its marbles.
fn month(all: &Moods, day: Date, cx: &mut Context<Desk>) -> Div {
    let (colours, now) = (sheet(), today());
    let first = days::first_of(day);
    let felt = felt(all, first, last_of(day));
    let dates: Vec<Date> = (0..i64::from(day.days_in_month())).map(|nth| days::after(first, nth)).collect();
    let cells = dates.iter().map(|date| {
        let date = *date;
        let is_later = date > now;
        let dots = felt.iter().filter(|felt| felt.is.day == date).flat_map(|felt| &felt.is.moods).take(IN_A_DAY);
        // The border of some must not make them wider than the others.
        let cell = div()
            .id(("day", date.day() as usize))
            .flex()
            .flex_col_reverse()
            .w_full()
            .h(em(3.3))
            .items_center()
            .gap(em(0.12))
            .pb(em(0.25))
            .pt(em(0.2))
            .rounded(small_corners(SMALL))
            .when(is_later, |cell| cell.border(px(border().min(1.0))).border_color(line_colour(0.5)))
            .when(!is_later, |cell| {
                cell.bg(faint(colours.tint, 0.7 * colours.tint.a)).cursor_pointer().hover(|cell| cell.bg(colours.tint_on)).on_click(listens(cx, move |desk, cx| desk.show_mood_day(date, cx)))
            })
            .when(date == day, |cell| cell.border(em(0.12)).border_color(colours.ink))
            .when(date == now && date != day, |cell| cell.border(em(0.12)).border_color(colours.mark))
            .children(dots.map(|name| dot(0.62, rgb(colour_of(all, name)))));
        div().flex_1().min_w_0().child(cell)
    });
    let names = dates.iter().map(|date| {
        let nth = date.day();
        words(if nth == 1 || nth % 5 == 0 { nth.to_string() } else { String::new() }, 0.72).flex_1().min_w_0().text_center().text_color(colours.soft)
    });
    column()
        .w_full()
        .flex_none()
        .child(strong(days::month_name(day), 0.93).mb(em(0.5)))
        .child(row().w_full().gap(em(0.2)).children(cells))
        .child(row().w_full().gap(em(0.2)).mt(em(0.25)).children(names))
}

// ---- the year ----

fn whole_year(all: &Moods, year: i16, room: Room, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let now = today();
    let across = match room {
        Room { is_low: true, .. } => 12,
        Room { is_narrow: true, .. } => 4,
        _ => 6,
    };
    let shelves = 12 / across;
    // Under a shelf are the names, and under all of them what the year was made of.
    let (names, sums) = (4.3, 4.5);
    let by_height = ((room.h - HEAD - if room.is_low { 0.0 } else { sums }) / if room.is_narrow && !room.is_low { 2.0 } else { shelves as f32 } - names) / SHAPE;
    let by_width = if room.is_low { f32::MAX } else { (room.w - 7.2 - 1.2 * (across - 1) as f32) / across as f32 };
    let wide = by_height.min(by_width).clamp(3.6, 9.5);
    let months: Vec<Date> = (1..=12).map(|month| date(year, month, 1)).collect();
    let mut all_marbles: Vec<u32> = Vec::new();
    let mut shelf = |some: &[Date]| {
        let mut counts = Vec::new();
        let jars: Vec<_> = some
            .iter()
            .map(|month| {
                let marbles = marbles_of(desk, all, *month);
                counts.push(marbles.len());
                all_marbles.extend(marbles.iter().map(|marble| marble.colour));
                let opens = *month;
                column()
                    .id(("jar", month.month() as usize))
                    .group("jar")
                    .flex_1()
                    .min_w(em(wide))
                    .items_center()
                    .cursor_pointer()
                    .child(div().relative().group_hover("jar", |jar| jar.top(em(-0.3))).child(desk.jars.draw(wide, *month, &marbles, None)))
                    .on_click(listens(cx, move |desk, cx| desk.show_mood_month(opens, cx)))
            })
            .collect();
        let says = some.iter().zip(counts).map(|(month, count)| {
            let is_now = (month.year(), month.month()) == (now.year(), now.month());
            let name = if across == 6 { days::month_name(*month) } else { SHORT[month.month() as usize - 1] };
            column()
                .flex_1()
                .min_w(em(wide))
                .items_center()
                .child(strong(name, 1.0).when(is_now, |name| name.text_color(sheet().mark)))
                .child(words(count.to_string(), 0.86))
        });
        let says: Vec<_> = says.collect();
        column()
            .flex_none()
            .when(!room.is_low, Styled::w_full)
            .child(row().items_end().gap(em(1.2)).px(em(1.4)).children(jars))
            .child(div().w_full().mt(em(-0.02 * wide)).child(plank()))
            .child(row().items_start().gap(em(1.2)).px(em(1.4)).pt(em(0.35)).pb(em(1.0)).children(says))
    };
    let shelves: Vec<_> = months.chunks(across).map(&mut shelf).collect();
    if room.is_low {
        return div().id("the shelf").w_full().flex_1().px(em(1.2)).overflow_x_scroll().child(row().flex_none().children(shelves)).into_any_element();
    }
    column().w_full().flex_1().pt(em(0.4)).px(em(if room.is_narrow { 1.2 } else { 2.2 })).pb(em(1.3)).children(shelves).child(div().flex_1()).children(sums_of(all, year)).into_any_element()
}

// Every marble of the year by its mood, the most felt first.
fn sums_of(all: &Moods, year: i16) -> Option<Div> {
    let mut sums: Vec<(&str, u32, usize)> = Vec::new();
    for name in felt(all, date(year, 1, 1), date(year, 12, 31)).into_iter().flat_map(|felt| &felt.is.moods) {
        match sums.iter_mut().find(|(known, ..)| same(known, name)) {
            Some((.., many)) => *many += 1,
            None => sums.push((mood(all, name).map_or(name, |mood| &mood.is.name), colour_of(all, name), 1)),
        }
    }
    sums.sort_by_key(|(.., many)| std::cmp::Reverse(*many));
    let whole: usize = sums.iter().map(|(.., many)| many).sum();
    if whole == 0 {
        return None;
    }
    let bar = row().w_full().h(em(0.85)).gap(em(0.12)).overflow_hidden().rounded(small_corners(SMALL));
    let bar = bar.children(sums.iter().map(|(_, colour, many)| div().h_full().min_w(px(2.0)).w(relative(*many as f32 / whole as f32)).bg(rgb(*colour))));
    let names = sums.iter().take(24).map(|(name, colour, many)| {
        row().gap(em(0.4)).child(dot(0.6, rgb(*colour))).child(words((*name).to_owned(), 0.86)).child(strong(many.to_string(), 0.86))
    });
    Some(column().w_full().flex_none().gap(em(0.5)).child(bar).child(row().flex_wrap().max_h(em(2.5)).overflow_hidden().gap_x(em(1.05)).gap_y(em(0.25)).children(names)))
}

// ---- the journal ----

fn journal(all: &Moods, room: Room, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let (page, colours) = (&desk.moods, sheet());
    let month = page.shown_month();
    let felt = felt(all, month, last_of(month));
    let mut dates: Vec<Date> = felt.iter().map(|felt| felt.is.day).collect();
    dates.dedup();
    dates.reverse();
    if dates.is_empty() {
        let says = format!("Nothing in {} yet", days::month_name(month));
        return row().flex_1().w_full().justify_center().pb(em(4.0)).child(big(says, 1.3)).into_any_element();
    }
    let is_one = room.is_narrow;
    let open = page.open.filter(|open| dates.contains(open)).or_else(|| dates.first().copied().filter(|_| !is_one));
    let rows = dates.iter().map(|day| {
        let day = *day;
        let of_day = felt.iter().filter(|felt| felt.is.day == day);
        let moods = of_day.clone().flat_map(|felt| &felt.is.moods).take(12);
        let says = of_day.clone().filter_map(|felt| felt.is.note.as_deref()).next().unwrap_or_default().replace('\n', " ");
        row()
            .id(("day", day.day() as usize))
            .flex_none()
            .w_full()
            .gap(em(0.7))
            .px(em(0.6))
            .py(em(0.55))
            .rounded(small_corners(MIDDLE))
            .cursor_pointer()
            .when(open == Some(day), |row| row.bg(colours.tint_on))
            .when(open != Some(day), |row| row.hover(|row| row.bg(colours.tint)))
            .child(
                column()
                    .flex_none()
                    .w(em(2.6))
                    .items_center()
                    .child(big(day.day().to_string(), 1.45).line_height(relative(1.05)))
                    .child(strong(days::NAMES[day.weekday().to_monday_zero_offset() as usize], 0.78)),
            )
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .gap(em(0.1))
                    .child(row().gap(em(0.2)).min_h(em(1.05)).children(moods.map(|name| desk.jars.marble(colour_of(all, name), 1.05, false))))
                    .when(!says.is_empty(), |row| row.child(one_line(words(says, 0.93).text_color(colours.soft)))),
            )
            .on_click(listens(cx, move |desk, cx| desk.open_mood_day(Some(day), cx)))
    });
    let list = column().id("the days").flex_none().h(em(room.h - HEAD)).px(em(0.7)).pt(em(0.2)).gap(em(0.15)).overflow_y_scroll().children(rows);
    let day = open.map(|day| {
        let times: Vec<_> = felt.iter().filter(|felt| felt.is.day == day).copied().collect();
        a_day(all, day, &times, is_one, room, desk, cx)
    });
    match day {
        Some(day) if is_one => day,
        None => list.w_full().into_any_element(),
        Some(day) => row()
            .items_stretch()
            .w_full()
            .flex_1()
            .child(list.w(em(24.0_f32.min(room.w * 0.36))).border_r(px(border().min(1.0))).border_color(line_colour(0.6)))
            .child(day)
            .into_any_element(),
    }
}

fn a_day(all: &Moods, day: Date, times: &[&Kept<Felt>], can_close: bool, room: Room, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let colours = sheet();
    let said = times.iter().enumerate().map(|(nth, felt)| {
        let changes = (*felt).clone();
        let moods = felt.is.moods.iter().map(|name| {
            let name_now = mood(all, name).map_or(name.as_str(), |mood| &mood.is.name);
            row().gap(em(0.45)).child(desk.jars.marble(colour_of(all, name), 1.5, false)).child(strong(name_now.to_owned(), 1.0))
        });
        let text = felt.is.note.iter().flat_map(|note| note.split("\n\n")).map(|part| {
            div().font_family(serif()).text_size(em(1.15)).line_height(relative(1.7)).mb(em(0.8)).child(part.to_owned())
        });
        column()
            .w_full()
            .flex_none()
            .when(nth > 0, |said| said.mt(em(1.0)).pt(em(1.2)).border_t(px(border().min(1.0))).border_color(line_colour(0.6)))
            .child(row().flex_wrap().gap_x(em(1.1)).gap_y(em(0.4)).mb(em(1.0)).children(moods))
            .child(column().max_w(em(39.0)).children(text))
            .child(
                row()
                    .gap(em(0.5))
                    .children(felt.is.time.map(|time| row().gap(em(0.45)).child(icon("time", 0.88, colours.ink)).child(words(region().time(time), 0.93))))
                    .child(div().flex_1())
                    .child(key(("change", nth), Some("pen"), "Change", Weighs::Little).on_click(listens(cx, move |desk, cx| desk.change_felt(changes.clone(), cx)))),
            )
    });
    let (air_l, air_r) = if can_close { (1.4, 1.4) } else { (2.6, 3.0) };
    column()
        .id("a day")
        .flex_1()
        .min_w_0()
        .h(em(room.h - HEAD))
        .overflow_y_scroll()
        .pt(em(0.8))
        .pb(em(1.4))
        .pl(em(air_l))
        .pr(em(air_r))
        .child(
            row()
                .items_start()
                .mt(em(0.2))
                .mb(em(0.7))
                .child(big(region().day(day, false), if can_close { 1.6 } else { 1.95 }).flex_1())
                .when(can_close, |head| head.child(sign_key("close the day", "x", 2.0, 0.95, false).on_click(listens(cx, |desk, cx| desk.open_mood_day(None, cx))))),
        )
        .children(said)
        .into_any_element()
}

// ---- the user's own ----

fn mine(all: &Moods, room: Room, desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let (page, colours) = (&desk.moods, sheet());
    let edited = page.edit.as_ref();
    let is_one = room.is_narrow;
    let mut rows: Vec<AnyElement> = Vec::new();
    for (nth, kind) in all.moods.iter().enumerate() {
        let is_on = edited.is_some_and(|edit| edit.id.as_ref() == Some(&kind.id));
        let count = all.most.iter().find(|(id, _)| *id == kind.id).map_or(0, |(_, many)| *many);
        let (edits, feels) = (kind.clone(), kind.clone());
        rows.push(
            row()
                .id(("mood", nth))
                .flex_none()
                .w_full()
                .h(em(2.45))
                .px(em(0.6))
                .gap(em(0.7))
                .rounded(small_corners(MIDDLE))
                .cursor_pointer()
                .when(is_on, |row| row.bg(colours.tint_on))
                .when(!is_on, |row| row.hover(|row| row.bg(colours.tint)))
                .child(row().flex_none().w(em(2.0)).justify_center().child(desk.jars.marble(kind.is.colour.0, 1.6, false)))
                .child(emoji(kind.is.face.clone(), 1.0))
                .child(one_line(words(kind.is.name.clone(), 1.0).when(is_on, |name| name.font_weight(FontWeight::SEMIBOLD))).flex_1())
                .child(one_of("feel", &FEELS, kind.is.feel, |feel| {
                    let kind = feels.clone();
                    Box::new(listens(cx, move |desk, cx| desk.say_feel(&kind, feel, cx)))
                }))
                .child(words(count.to_string(), 1.0).flex_none().w(em(3.0)).text_right())
                .on_click(listens(cx, move |desk, cx| desk.edit_mood(Some(&edits), cx)))
                .into_any_element(),
        );
        if is_on && is_one {
            rows.push(div().w_full().flex_none().my(em(0.5)).child(editor(desk, cx)).into_any_element());
        }
    }
    let is_new = edited.is_some_and(|edit| edit.id.is_none());
    rows.push(
        row()
            .id("add a mood")
            .flex_none()
            .w_full()
            .h(em(2.45))
            .px(em(0.6))
            .gap(em(0.7))
            .rounded(small_corners(MIDDLE))
            .cursor_pointer()
            .when(is_new, |row| row.bg(colours.tint_on))
            .hover(|row| row.bg(colours.tint))
            .child(row().flex_none().w(em(2.0)).justify_center().child(icon("plus", 1.0, colours.ink)))
            .child(words("Add a mood", 1.0))
            .on_click(listens(cx, |desk, cx| desk.edit_mood(None, cx)))
            .into_any_element(),
    );
    if is_new && is_one {
        rows.push(div().w_full().flex_none().my(em(0.5)).child(editor(desk, cx)).into_any_element());
    }
    let list = column().id("the moods").flex_1().min_w_0().h(em(room.h - HEAD)).pb(em(1.4)).overflow_y_scroll().children(rows);
    row()
        .items_start()
        .w_full()
        .flex_1()
        .gap(em(2.0))
        .px(em(if is_one { 0.8 } else { 2.0 }))
        .pt(em(0.4))
        .child(list)
        .when(edited.is_some() && !is_one, |all| all.child(div().flex_none().w(em(20.0)).child(editor(desk, cx))))
        .into_any_element()
}

fn editor(desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let (page, colours) = (&desk.moods, sheet());
    let Some(edit) = &page.edit else { return div() };
    let is_typed = page.types == Types::Name;
    let swatches = COLOURS.iter().enumerate().map(|(nth, colour)| {
        let colour = *colour;
        let is_on = edit.is.colour.0 == colour;
        row()
            .id(("colour", nth))
            .justify_center()
            .size(em(2.3))
            .rounded_full()
            .cursor_pointer()
            .border(em(0.13))
            .border_color(if is_on { colours.ink } else { faint(colours.ink, 0.0) })
            .hover(|ring| ring.border_color(if is_on { colours.ink } else { colours.edge }))
            .child(div().size(em(1.78)).rounded_full().bg(rgb(colour)))
            .on_click(listens(cx, move |desk, cx| desk.say_mood(|mood| mood.colour.0 = colour, cx)))
    });
    let own = Some(edit.is.face.as_str()).filter(|face| !face.is_empty() && !FACES.contains(face)).map(ToOwned::to_owned);
    let faces = own.into_iter().chain(FACES.map(ToOwned::to_owned)).take(18).enumerate().map(|(nth, face)| {
        let (is_on, says) = (edit.is.face == face, face.clone());
        row()
            .id(("face", nth))
            .justify_center()
            .size(em(2.12))
            .rounded(small_corners(SMALL))
            .cursor_pointer()
            .when(is_on, |key| key.bg(colours.tint_on))
            .when(!is_on, |key| key.hover(|key| key.bg(colours.tint)))
            .child(emoji(face, 1.15))
            .on_click(listens(cx, move |desk, cx| desk.say_mood(|mood| mood.face.clone_from(&says), cx)))
    });
    let quiet = |id: &'static str, name: String, ink: Rgba| key(id, None, name, Weighs::Little).text_color(ink);
    let end = match (&edit.id, edit.asks) {
        (None, _) => row()
            .justify_end()
            .gap(em(0.4))
            .child(key("no new mood", None, "Cancel", Weighs::Little).on_click(listens(cx, |desk, cx| desk.put_mood_away(cx))))
            .child(key("add it", Some("plus"), "Add", Weighs::Most).on_click(listens(cx, |desk, cx| desk.add_mood(cx)))),
        (Some(_), false) => row()
            .child(quiet("remove", format!("Remove {}", edit.is.name), colours.red).ml(em(-0.79)).on_click(listens(cx, |desk, cx| desk.remove_mood(false, cx))))
            .child(div().flex_1())
            .child(key("done", None, "Done", Weighs::Plain).on_click(listens(cx, |desk, cx| desk.put_mood_away(cx)))),
        (Some(_), true) => row()
            .gap(em(0.4))
            .child(strong(format!("Remove {}?", edit.is.name), 0.93).flex_1())
            .child(key("keep it", None, "Keep", Weighs::Plain).on_click(listens(cx, |desk, cx| desk.remove_mood(false, cx))))
            .child(quiet("really", "Remove".into(), colours.red).on_click(listens(cx, |desk, cx| desk.remove_mood(true, cx)))),
    };
    card()
        .flex()
        .flex_col()
        .gap(em(0.85))
        .p(em(1.1))
        .child(
            row().gap(em(0.7)).child(desk.jars.marble(edit.is.colour.0, 2.4, false)).child(
                box_to_type(is_typed)
                    .id("the name")
                    .flex_1()
                    .min_w_0()
                    .h(em(2.6))
                    .font_family(display())
                    .capture_any_mouse_down(cx.listener(|desk, _: &MouseDownEvent, _, cx| desk.type_mood(Types::Name, cx)))
                    .child(typed_line(&page.name, "What it is called", 1.2, is_typed, cx)),
            ),
        )
        .child(row().flex_wrap().gap(em(0.4)).children(swatches))
        .child(row().flex_wrap().gap(em(0.12)).children(faces))
        .child(row().child(one_of("this feel", &FEELS, edit.is.feel, |feel| Box::new(listens(cx, move |desk, cx| desk.say_mood(|mood| mood.feel = feel, cx))))))
        .child(end)
}

// ---- on Home ----

fn quick(all: &Moods, many: usize, size: f32, desk: &Desk, cx: &mut Context<Desk>) -> Div {
    let marbles = most(all, many).into_iter().enumerate().map(|(nth, kind)| {
        let name = kind.is.name.clone();
        row()
            .id(("drop", nth))
            .flex_none()
            .justify_center()
            .size(em(size + 0.2))
            .rounded_full()
            .cursor_pointer()
            .hover(|marble| marble.bg(sheet().tint_on))
            .child(desk.jars.marble(kind.is.colour.0, size, false))
            .on_click(listens(cx, move |desk, cx| desk.drop_one(&name, cx)))
    });
    row().gap(em(0.1)).children(marbles)
}

pub fn face(desk: &Desk, (w, h): (f32, f32), cx: &mut Context<Desk>) -> AnyElement {
    let now = today();
    let Some(all) = desk.moods_of(now.year()) else { return div().into_any_element() };
    let marbles = marbles_of(desk, all, now);
    let unit = f32::from(em(1.0));
    let (w, h) = (w / unit, h / unit);
    let count = marbles.len().to_string();
    if h < 11.0 {
        let jar = ((h - 0.8) / SHAPE).clamp(2.0, 4.8);
        return row()
            .size_full()
            .gap(em(0.9))
            .pl(em(1.0))
            .pr(em(0.8))
            .text_color(sheet().ink)
            .child(desk.jars.draw(jar, now, &marbles, None))
            .child(column().min_w_0().gap(em(0.35)).child(big(count, 1.85).line_height(relative(1.0))).child(words(days::month_name(now), 0.86)).child(quick(all, 3, 1.45, desk, cx)))
            .into_any_element();
    }
    let of_today: Vec<&String> = felt(all, now, now).into_iter().flat_map(|felt| &felt.is.moods).collect();
    let got = of_today.iter().take(if w > 24.0 { 4 } else { 2 }).map(|name| {
        row().gap(em(0.3)).child(desk.jars.marble(colour_of(all, name), 1.3, false)).child(strong((*name).clone(), 0.93).whitespace_nowrap())
    });
    let more = of_today.len().saturating_sub(if w > 24.0 { 4 } else { 2 });
    let jar = ((h - if of_today.is_empty() { 4.2 } else { 5.8 }) / SHAPE).clamp(3.0, 12.0);
    column()
        .size_full()
        .items_center()
        .justify_center()
        .gap(em(0.55))
        .pb(em(0.5))
        .text_color(sheet().ink)
        .child(desk.jars.draw(jar, now, &marbles, Some(SHORT[now.month() as usize - 1])))
        .when(!of_today.is_empty(), |face| face.child(row().gap(em(0.6)).children(got).when(more > 0, |got| got.child(strong(format!("+{more}"), 0.93)))))
        .child(quick(all, ((w - 1.0) / 2.1).clamp(3.0, 9.0) as usize, 1.9, desk, cx))
        .into_any_element()
}

// ---- from the top bar ----

pub fn small(desk: &Desk, cx: &mut Context<Desk>) -> AnyElement {
    let now = today();
    let Some(all) = desk.moods_of(now.year()) else { return div().h(em(12.0)).into_any_element() };
    let marbles = marbles_of(desk, all, now);
    let is_typed = desk.moods.types == Types::Words;
    column()
        .w_full()
        .gap(em(0.75))
        .child(feels(&most(all, 8), 4, (2.0, 0.82), desk, cx))
        .child(
            div()
                .id("a word or two")
                .min_h(em(2.3))
                .max_h(em(9.0))
                .overflow_hidden()
                .py(em(0.4))
                .px(em(0.8))
                .rounded(small_corners(SMALL))
                .bg(sheet().card)
                .when(is_typed, |words| words.border(px(1.5)).border_color(sheet().mark))
                .capture_any_mouse_down(cx.listener(|desk, _: &MouseDownEvent, _, cx| desk.type_mood(Types::Words, cx)))
                .child(area("small words", &desk.moods.words, Some("A word or two"), Letters { face: Face::Text, ..reading(0.93, 1.5) }, None, cx)),
        )
        .child(
            row()
                .gap(em(0.7))
                .child(desk.jars.draw(2.8, now, &marbles, None))
                .child(column().child(strong(marbles.len().to_string(), 1.02)).child(words(days::month_name(now), 0.93)))
                .child(div().flex_1())
                .child(drops(desk, cx).h(em(2.0)).px(em(0.85))),
        )
        .into_any_element()
}

// For its key there: the last marble that was dropped, or the one that is dropped the most.
pub fn last_marble(desk: &Desk) -> u32 {
    let Some(all) = desk.moods_of(today().year()) else { return GONE };
    let last = felt(all, date(today().year(), 1, 1), today()).last().and_then(|felt| felt.is.moods.last());
    last.map(|name| colour_of(all, name)).or_else(|| most(all, 1).first().map(|kind| kind.is.colour.0)).unwrap_or(GONE)
}
