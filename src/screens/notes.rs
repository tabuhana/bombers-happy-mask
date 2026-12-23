use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div,
    prelude::FluentBuilder, px, relative, rgb,
};

use super::Said;
use crate::desk::Desk;
use crate::look::{SERIF, column, em, icon, ink, row, strong, words};

const SOFT: u32 = 0x85776C;
const DONE: u32 = 0x9A8D82;
const RUST: u32 = 0xB5643C;
const BOX_EDGE: u32 = 0xB5A89C;
const PAPER: u32 = 0xFBF8F2;

const GIFTS: [&str; 6] = [
    "Wool socks for Dad, the grey ones",
    "Film camera strap for Lin",
    "Hot sauce sampler for Sam",
    "A good bread knife for Mum",
    "Puzzle, 1000 pieces, something with birds",
    "Cards and brown paper",
];
const GIFTS_SHORT: [&str; 5] =
    ["Wool socks for Dad", "Camera strap for Lin", "Hot sauce for Sam", "Bread knife for Mum", "Bird puzzle"];

fn page(w: f32, folder: &'static str, title: &'static str) -> Div {
    let narrow = w < 420.0;
    let page = column()
        .max_w(em(44.0))
        .text_size(em(1.0))
        .line_height(relative(1.6))
        .child(row().gap(em(0.45)).mb(em(0.75)).text_color(ink(SOFT)).child(icon("folder", 0.82, ink(SOFT))).child(words(folder, 0.82)))
        .child(strong(title, if narrow { 1.5 } else { 1.85 }).font_family(SERIF).mb(em(1.0)));
    if narrow { page.px(em(1.2)).pt(em(1.1)).pb(em(1.4)) } else { page.px(em(2.0)).pt(em(1.6)).pb(em(2.0)) }
}

fn say(text: &'static str) -> Div {
    div().mb(em(0.75)).child(text)
}

fn head(text: &'static str) -> Div {
    strong(text, 1.05).mt(em(0.6)).mb(em(0.5))
}

fn points(lines: &[&'static str]) -> Div {
    column().mb(em(0.8)).children(
        lines.iter().map(|line| div().flex().gap(em(0.6)).child("•").child(div().flex_1().min_w_0().child(*line))),
    )
}

fn tags(names: &[&'static str]) -> Div {
    row().flex_wrap().gap(em(0.4)).mt(em(0.6)).children(names.iter().map(|name| {
        words(*name, 0.8).px(em(0.55)).py(em(0.25)).rounded_full().bg(rgb(0xF0E8DC)).text_color(ink(0x6E5B4C))
    }))
}

fn tick_box(done: bool, size: f32) -> Div {
    row()
        .justify_center()
        .size(em(size))
        .flex_none()
        .rounded(em(size * 0.28))
        .border(px(1.5))
        .border_color(rgb(if done { RUST } else { BOX_EDGE }))
        .when(done, |square| square.bg(rgb(RUST)).child(icon("tick", size * 0.7, ink(PAPER))))
}

pub fn gifts(pane: u32, w: f32, said: &Said, cx: &mut Context<Desk>) -> AnyElement {
    let ticks = GIFTS.iter().zip(said.ticked).enumerate().map(|(at, (gift, done))| {
        row()
            .id(("gift", (pane as usize) << 8 | at))
            .gap(em(0.6))
            .cursor_pointer()
            .child(tick_box(done, 1.05))
            .child(
                div().flex_1().min_w_0().when(done, |line| line.text_color(ink(DONE)).line_through()).child(*gift),
            )
            .on_click(cx.listener(move |desk, _, _, cx| {
                desk.said.ticked[at] = !desk.said.ticked[at];
                cx.notify();
            }))
    });
    page(w, "Lists", "Gift ideas")
        .child(say("Keep it under forty each this year. Wrap everything on the 23rd, not the night before."))
        .child(head("Still to get"))
        .child(column().gap(em(0.35)).mb(em(0.8)).children(ticks))
        .child(head("For next year"))
        .child(points(&["Lin mentioned a pottery class in March", "Sam wants the second Piranesi edition"]))
        .child(tags(&["december", "family"]))
        .into_any_element()
}

pub fn piranesi(w: f32) -> AnyElement {
    page(w, "Reading", "Piranesi, reading notes")
        .child(say("Finished it on the train home. The House is the whole world to him, and he is happy there, which is what makes the second half hurt."))
        .child(
            div()
                .my(em(0.4))
                .mb(em(0.9))
                .pl(em(1.0))
                .border_l(em(0.2))
                .border_color(rgb(0xD9A27C))
                .font_family(SERIF)
                .italic()
                .text_size(em(1.05))
                .child("The Beauty of the House is immeasurable; its Kindness infinite."),
        )
        .child(say("He keeps a journal with an index, and the index is how he finds out who he was. I like that the clue is a notebook."))
        .child(head("To think about"))
        .child(points(&[
            "Why the statues and not people?",
            "The Other never once asks him a question back.",
            "Lend it to Sam after Christmas.",
        ]))
        .child(tags(&["books", "2026"]))
        .into_any_element()
}

fn small(title: &'static str) -> Div {
    column().size_full().px(em(1.05)).py(em(0.9)).child(strong(title, 1.15).font_family(SERIF).mb(em(0.55)))
}

pub fn gifts_face(said: &Said) -> AnyElement {
    small("Gift ideas")
        .children(GIFTS_SHORT.iter().zip(said.ticked).map(|(gift, done)| {
            row()
                .gap(em(0.45))
                .mb(em(0.36))
                .child(div().size(em(0.68)).flex_none().rounded(em(0.18)).border(px(1.5)).map(|square| {
                    let colour = rgb(if done { RUST } else { BOX_EDGE });
                    square.border_color(colour).when(done, |square| square.bg(colour))
                }))
                .child(words(*gift, 0.84).when(done, |line| line.text_color(ink(DONE)).line_through()))
        }))
        .into_any_element()
}

pub fn piranesi_face() -> AnyElement {
    let say = |text| words(text, 0.84).line_height(relative(1.5)).text_color(ink(0x4D433D)).mb(em(0.4));
    small("Piranesi")
        .child(say("Finished it on the train home. The House is the whole world to him, and he is happy there."))
        .child(say("He keeps a journal with an index, and the index is how he finds out who he was."))
        .into_any_element()
}
