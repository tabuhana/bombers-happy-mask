use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};

use super::{Said, notes};
use crate::desk::Desk;
use crate::look::{column, corners, display, em, frame_rim, icon, one_line, sheet, strong, words};
use crate::theme::blend;

const SIDE: f32 = 200.0;

const NOTES: [(&str, &str); 2] = [("Gift ideas", "Lists"), ("Piranesi, reading notes", "Reading")];

// `above` is what the pane keeps free over it, which its list goes under.
pub fn full(pane: u32, (w, h, above): (f32, f32, f32), said: &Said, cx: &mut Context<Desk>) -> AnyElement {
    let sheet = sheet();
    let beside = w >= 560.0;
    let list = column()
        .flex_none()
        .p(em(0.8))
        .mt(px(-above))
        .pt(em(0.8) + px(above))
        .gap(em(0.2))
        .bg(sheet.tint)
        .rounded_tl(corners(frame_rim()))
        .map(|list| {
            if beside {
                list.w(px(SIDE)).min_h(px(h + above)).rounded_bl(corners(frame_rim()))
            } else {
                list.w_full().rounded_tr(corners(frame_rim()))
            }
        })
        .child(strong("Notebook", 1.15).font_family(display()).px(em(0.5)).pt(em(0.4)).pb(em(0.6)))
        .children(NOTES.iter().enumerate().map(|(at, (name, folder))| {
            div()
                .id(("note", (pane as usize) << 8 | at))
                .flex()
                .gap(em(0.5))
                .px(em(0.5))
                .py(em(0.45))
                .rounded(corners(4.0))
                .cursor_pointer()
                .when(at == said.note, |line| line.bg(sheet.tint_on))
                .hover(|line| line.bg(if at == said.note { sheet.tint_on } else { blend(sheet.tint, sheet.tint_on, 0.5) }))
                .child(icon("note", 0.95, sheet.soft).mt(em(0.2)))
                .child(column().min_w_0().child(one_line(words(*name, 0.9))).child(words(*folder, 0.76).text_color(sheet.soft)))
                .on_click(cx.listener(move |desk, _, _, cx| {
                    desk.said.note = at;
                    cx.notify();
                }))
        }));
    let room = if beside { w - SIDE } else { w };
    let note = if said.note == 0 { notes::gifts(pane, room, said, cx) } else { notes::piranesi(room) };
    div().flex().when(!beside, |page| page.flex_col()).child(list).child(div().flex_1().min_w_0().child(note)).into_any_element()
}
