use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px, rgb,
};

use super::{Said, notes};
use crate::desk::Desk;
use crate::look::{DISPLAY, PAPER_ROUND, column, em, icon, ink, one_line, strong, words};

const SOFT: u32 = 0x85776C;
const SIDE: f32 = 200.0;

const NOTES: [(&str, &str); 2] = [("Gift ideas", "Lists"), ("Piranesi, reading notes", "Reading")];

pub fn full(pane: u32, w: f32, h: f32, said: &Said, cx: &mut Context<Desk>) -> AnyElement {
    let beside = w >= 560.0;
    let list = column()
        .flex_none()
        .p(em(0.8))
        .gap(em(0.2))
        .bg(rgb(0xF3ECE1))
        .map(|list| if beside { list.w(px(SIDE)).min_h(px(h)) } else { list.w_full() })
        .child(strong("Notebook", 1.15).font_family(DISPLAY).px(em(0.5)).pt(em(0.4)).pb(em(0.6)))
        .children(NOTES.iter().enumerate().map(|(at, (name, folder))| {
            div()
                .id(("note", (pane as usize) << 8 | at))
                .flex()
                .gap(em(0.5))
                .px(em(0.5))
                .py(em(0.45))
                .rounded(px(PAPER_ROUND))
                .cursor_pointer()
                .when(at == said.note, |line| line.bg(rgb(0xE5D9C8)))
                .hover(|line| line.bg(rgb(0xEBE1D3)))
                .child(icon("note", 0.95, ink(SOFT)).mt(em(0.2)))
                .child(column().min_w_0().child(one_line(words(*name, 0.9))).child(words(*folder, 0.76).text_color(ink(SOFT))))
                .on_click(cx.listener(move |desk, _, _, cx| {
                    desk.said.note = at;
                    cx.notify();
                }))
        }));
    let room = if beside { w - SIDE } else { w };
    let note = if said.note == 0 { notes::gifts(pane, room, said, cx) } else { notes::piranesi(room) };
    div().flex().when(!beside, |page| page.flex_col()).child(list).child(div().flex_1().min_w_0().child(note)).into_any_element()
}
