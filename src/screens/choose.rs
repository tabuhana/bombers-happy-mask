// What a fresh half shows until the user picks something for it.

use gpui::{AnyElement, Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, px, rgb};

use super::Screen;
use crate::desk::Desk;
use crate::look::*;

pub const PAPER: u32 = 0x201C24;
pub const INK: u32 = 0xEEE8F3;
const KEY: u32 = 0x2C2732;
const KEY_HOVER: u32 = 0x3A3342;

pub fn full(pane: u32, h: f32, cx: &mut Context<Desk>) -> AnyElement {
    let keys = Screen::ALL.map(|screen| {
        column()
            .id((screen.name(), pane))
            .items_center()
            .w(em(7.4))
            .px(em(0.5))
            .pt(em(0.7))
            .pb(em(0.6))
            .gap(em(0.4))
            .rounded(px(FRAME_ROUND))
            .bg(rgb(KEY))
            .hover(|key| key.bg(rgb(KEY_HOVER)))
            .child(icon(screen.icon(), 1.4, ink(INK)))
            .child(words(screen.short_name(), 0.86).w_full().text_center())
            .on_click(cx.listener(move |desk, _, _, cx| desk.choose(pane, screen, cx)))
    });
    column()
        .min_h(px(h))
        .items_center()
        .justify_center()
        .p(em(0.8))
        .child(row().flex_wrap().items_start().justify_center().gap(em(0.6)).children(keys))
        .into_any_element()
}
