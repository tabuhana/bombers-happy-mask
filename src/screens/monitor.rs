// How this PC is doing, after btop: what works, in the colours of the theme, with the last minutes of it.

use bombers_shared::see::{Graphics, Monitor, Program, Room};
use gpui::{
    AnyElement, Div, IntoElement, ParentElement, Rgba, SharedString, Styled, canvas, div, fill, point, prelude::FluentBuilder, px, relative, size,
};

use crate::desk::{Desk, Watched};
use crate::look::{column, corners, em, icon, one_line, row, sheet, strong, words};
use crate::theme::blend;

const WIDE: f32 = 700.0;
// One second in a graph, and what is between two.
const SECOND: (f32, f32) = (4.0, 2.0);
// What a graph of the network is full at, until more goes through.
const LEAST_FLOW: u64 = 128 * 1024;
const HOT: (f32, f32) = (45.0, 90.0);
const LINE: f32 = 1.75;

pub fn bytes(many: u64) -> String {
    let mut many = many as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if many < 1000.0 {
            return if many < 10.0 && unit != "B" { format!("{many:.1} {unit}") } else { format!("{many:.0} {unit}") };
        }
        many /= 1024.0;
    }
    format!("{many:.1} TB")
}

fn on_for(seconds: u64) -> String {
    let (days, hours, minutes) = (seconds / 86400, seconds / 3600 % 24, seconds / 60 % 60);
    match (days, hours) {
        (0, 0) => format!("{minutes} min"),
        (0, _) => format!("{hours} h {minutes} min"),
        (1, _) => format!("1 day {hours} h"),
        _ => format!("{days} days {hours} h"),
    }
}

fn part_of(room: Room) -> f32 {
    if room.all == 0 { 0.0 } else { (room.used as f64 / room.all as f64) as f32 }
}

// Green while there is plenty left, and red when it is nearly all in use.
fn load(share: f32) -> Rgba {
    let sheet = sheet();
    if share < 0.5 { blend(sheet.green, sheet.yellow, share * 2.0) } else { blend(sheet.yellow, sheet.red, (share * 2.0 - 1.0).min(1.0)) }
}

fn percent(used: f32) -> String {
    format!("{}%", used.round())
}

fn bar(share: f32, colour: Rgba) -> Div {
    let full = div().h_full().w(relative(share.clamp(0.0, 1.0))).rounded_full().bg(colour);
    div().flex_1().min_w_0().h(em(0.42)).rounded_full().bg(sheet().tint).child(full)
}

// The newest on the right, one for every second.
fn graph(shares: Vec<f32>, colour: impl Fn(f32) -> Rgba + 'static) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let (right, low, high) = (f32::from(bounds.right()), f32::from(bounds.bottom()), f32::from(bounds.size.height));
            let step = SECOND.0 + SECOND.1;
            let fits = (f32::from(bounds.size.width) / step) as usize;
            for (nth, share) in shares.iter().rev().take(fits).enumerate() {
                let tall = (share.clamp(0.0, 1.0) * high).max(2.0);
                let at = gpui::Bounds::new(point(px(right - step * nth as f32 - SECOND.0), px(low - tall)), size(px(SECOND.0), px(tall)));
                window.paint_quad(fill(at, colour(*share)).corner_radii(px(1.5)));
            }
        },
    )
    .size_full()
}

fn part(name: impl Into<SharedString>, says: impl Into<SharedString>) -> Div {
    column()
        .flex_none()
        .gap(em(0.6))
        .px(em(1.0))
        .pt(em(0.7))
        .pb(em(0.9))
        .border_1()
        .border_color(sheet().edge)
        .rounded(corners(6.0))
        .child(row().gap(em(0.7)).child(one_line(strong(name, 1.0)).flex_1()).child(strong(says, 1.0).flex_none()))
}

fn line(name: impl Into<SharedString>, share: f32, colour: Rgba, says: impl Into<SharedString>) -> Div {
    row()
        .h(em(LINE))
        .gap(em(0.7))
        .child(one_line(words(name, 0.92)).w(em(5.6)).flex_none())
        .child(bar(share, colour))
        .child(words(says, 0.92).flex_none().min_w(em(3.2)).text_right())
}

fn heat(degrees: Option<f32>) -> Option<Div> {
    let degrees = degrees?;
    let share = ((degrees - HOT.0) / (HOT.1 - HOT.0)).clamp(0.0, 1.0);
    Some(line("Heat", share, load(share), format!("{}°", degrees.round())))
}

fn past(watched: &[Watched], of: impl Fn(&Watched) -> f32) -> Vec<f32> {
    watched.iter().map(of).collect()
}

fn processor(is: &Monitor, watched: &[Watched], tall: f32) -> Div {
    let processor = &is.processor;
    let cores = processor.cores.iter().map(|used| {
        let share = used / 100.0;
        // Each fills from below, like a glass.
        div().relative().flex_1().min_w(em(0.4)).h(em(2.2)).rounded(px(2.0)).overflow_hidden().bg(sheet().tint).child(
            div().absolute().bottom_0().left_0().right_0().h(relative(share.clamp(0.0, 1.0))).bg(load(share)),
        )
    });
    part("Processor", percent(processor.used))
        .child(one_line(words(processor.name.clone(), 0.92)))
        .child(div().h(em(tall)).child(graph(past(watched, |was| was.processor), load_of())))
        .child(row().gap(px(3.0)).children(cores))
        .children(heat(processor.heat))
}

// Its colours are the ones of now, also for when the canvas paints.
fn load_of() -> impl Fn(f32) -> Rgba + 'static {
    let steps: Vec<Rgba> = (0..=20).map(|step| load(step as f32 / 20.0)).collect();
    move |share| steps[(share.clamp(0.0, 1.0) * 20.0).round() as usize]
}

fn graphics(card: &Graphics, watched: &[Watched], is_first: bool) -> Div {
    let has_memory = card.memory.all > 0;
    let colour = sheet().yellow;
    part("Graphics", percent(card.used))
        .child(one_line(words(card.name.clone(), 0.92)))
        .when(is_first, |part| part.child(div().h(em(3.4)).child(graph(past(watched, |was| was.graphics), move |_| colour))))
        .when(has_memory, |part| part.child(line("Memory", part_of(card.memory), colour, format!("{} of {}", bytes(card.memory.used), bytes(card.memory.all)))))
        .children(heat(card.heat))
}

fn memory(is: &Monitor, watched: &[Watched]) -> Div {
    let colour = sheet().magenta;
    part("Memory", percent(part_of(is.memory) * 100.0))
        .child(words(format!("{} of {}", bytes(is.memory.used), bytes(is.memory.all)), 0.92))
        .child(div().h(em(3.4)).child(graph(past(watched, |was| was.memory), move |_| colour)))
}

fn network(is: &Monitor, watched: &[Watched]) -> Div {
    let most = watched.iter().flat_map(|was| [was.down, was.up]).max().unwrap_or(0).max(LEAST_FLOW) as f32;
    let one = |name: &'static str, now: u64, colour: Rgba, of: fn(&Watched) -> u64| {
        column()
            .flex_1()
            .min_w_0()
            .gap(em(0.4))
            .child(row().gap(em(0.5)).child(words(name, 0.92).flex_1()).child(strong(format!("{}/s", bytes(now)), 0.92)))
            .child(div().h(em(3.4)).child(graph(past(watched, |was| of(was) as f32 / most), move |_| colour)))
    };
    part("Network", "").child(
        div()
            .flex()
            .gap(em(1.2))
            .child(one("Down", is.down, sheet().blue, |was| was.down))
            .child(one("Up", is.up, sheet().orange, |was| was.up)),
    )
}

fn disks(is: &Monitor) -> Div {
    part("Disks", "").gap(em(0.1)).children(is.disks.iter().map(|disk| {
        let share = part_of(disk.room);
        line(disk.name.clone(), share, load(share), format!("{} free", bytes(disk.room.all.saturating_sub(disk.room.used))))
    }))
}

fn programs(all: &[Program], how_many: usize) -> Div {
    let most = all.iter().map(|one| one.used).fold(1.0, f32::max);
    part("Programs", "").gap(em(0.1)).children(all.iter().take(how_many).map(|one| {
        let name = if one.count > 1 { format!("{} ×{}", one.name, one.count) } else { one.name.clone() };
        row()
            .h(em(LINE))
            .gap(em(0.7))
            .child(one_line(words(name, 0.92)).flex_1())
            .child(div().w(em(4.0)).flex_none().flex().child(bar(one.used / most, sheet().green)))
            .child(words(format!("{:.1}%", one.used), 0.92).w(em(3.6)).flex_none().text_right())
            .child(words(bytes(one.memory), 0.92).w(em(4.6)).flex_none().text_right())
    }))
}

pub fn full(w: f32, h: f32, desk: &Desk) -> AnyElement {
    let page = column().w_full().min_h_full().px(em(1.2)).pt(em(0.9)).pb(em(1.2)).gap(em(0.9));
    let Some(is) = desk.monitor() else {
        return page.child(words(desk.no_monitor().unwrap_or_default().to_owned(), 1.0)).into_any_element();
    };
    let watched = desk.watched();
    let head = row().flex_none().gap(em(0.6)).child(icon("monitor", 1.1, sheet().ink)).child(strong("This PC", 1.05).flex_1()).child(words(format!("On for {}", on_for(is.on_for)), 0.95));
    let cards = is.graphics.iter().enumerate().map(|(nth, card)| graphics(card, watched, nth == 0));
    if w < WIDE {
        return page
            .child(head)
            .child(processor(is, watched, 4.2))
            .child(memory(is, watched))
            .children(cards)
            .child(network(is, watched))
            .when(!is.disks.is_empty(), |page| page.child(disks(is)))
            .child(programs(&is.programs, 12))
            .into_any_element();
    }
    // As many programs as reach the bottom, and never fewer than a few.
    let left = h - f32::from(em(22.0));
    let fits = ((left / f32::from(em(LINE))) as usize).clamp(6, 30);
    let side = || column().flex_1().min_w_0().gap(em(0.9));
    page.child(head)
        .child(
            div()
                .flex()
                .items_start()
                .gap(em(0.9))
                .child(side().child(processor(is, watched, 6.0)).child(programs(&is.programs, fits)))
                .child(side().children(cards).child(memory(is, watched)).child(network(is, watched)).when(!is.disks.is_empty(), |side| side.child(disks(is)))),
        )
        .into_any_element()
}

pub fn face(desk: &Desk, h: f32) -> AnyElement {
    let page = column().size_full().px(em(1.0)).py(em(0.8)).justify_between();
    let Some(is) = desk.monitor() else {
        return page.child(words(desk.no_monitor().unwrap_or_default().to_owned(), 0.95)).into_any_element();
    };
    let card = is.graphics.iter().max_by(|a, b| a.used.total_cmp(&b.used));
    let one = |name: &'static str, used: f32, colour: Rgba| {
        row()
            .gap(em(0.6))
            .child(one_line(words(name, 0.85)).w(em(4.6)).flex_none())
            .child(bar(used / 100.0, colour))
            .child(words(percent(used), 0.85).w(em(2.6)).flex_none().text_right())
    };
    page.when(h >= 150.0, |page| page.child(div().h(em(3.4)).child(graph(past(desk.watched(), |was| was.processor), load_of()))))
        .child(one("Processor", is.processor.used, load(is.processor.used / 100.0)))
        .children(card.map(|card| one("Graphics", card.used, sheet().yellow)))
        .child(one("Memory", part_of(is.memory) * 100.0, sheet().magenta))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_short() {
        let gb = 1024 * 1024 * 1024;
        assert_eq!([0, 999, 1536, 300 * 1024, 32 * gb, 2048 * gb].map(bytes), ["0 B", "999 B", "1.5 KB", "300 KB", "32 GB", "2.0 TB"]);
        assert_eq!([59, 3700, 90000, 200000].map(on_for), ["0 min", "1 h 1 min", "1 day 1 h", "2 days 7 h"]);
    }

    #[test]
    fn nothing_there_is_nothing_used() {
        assert_eq!(part_of(Room::default()), 0.0);
        assert_eq!(part_of(Room { used: 3, all: 4 }), 0.75);
    }
}
