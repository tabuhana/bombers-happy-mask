// The page itself: its picture, icon, title and details, its blocks, and the pens that draw on it.

use std::path::PathBuf;
use std::rc::Rc;

use bombers_shared::parts::BlockIs;
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, CursorStyle, DispatchPhase, Div, Entity, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, SharedString, Stateful,
    canvas, div, img, px, relative,
};
use jiff::civil::Date;

use super::draw::{Room, told_to};
use super::lists::ICONS;
use super::pens::{self, TOOLS, Tool};
use super::shelf::{says_day, shown};
use super::sync::Piece;
use super::{Caret, Detail, For, LANDS, Notebook, Tells, Types, at_window};
use crate::area::{Face, Letters, Looks, Told, area, reads};
use crate::grid::{Grid, HANDLE as HANDLE_OF_TABLE, Inks, grid};
use crate::kit::*;
use crate::look::*;
use crate::screens::Screen;
use crate::theme::{blend, faint};
use crate::writing::{self, Kind, Leads, Lies, Plain, Written};

// With its picture, and where there is little room.
pub const COVER: f32 = 178.0;
const LOW_COVER: f32 = 52.0;
const COLUMN: f32 = 40.0;
const LINE: f32 = 1.62;
// Room at the left of a block for its handle.
const HANDLE: f32 = 2.8;
const SMALL_HANDLE: f32 = 1.5;
// Everything under the last block can be pressed too.
const FOOT: f32 = 9.0;

pub(super) fn letters_of(kind: &Kind) -> Letters {
    let colours = sheet();
    let mut is = Letters { size: 14.0, high: 14.0 * LINE, weight: FontWeight::NORMAL, face: Face::Text, ink: colours.ink, soft: colours.soft, accent: colours.mark };
    match kind {
        Kind::Title(deep) => {
            let size = match deep {
                1 => 1.4,
                2 => 1.2,
                _ => 1.05,
            };
            (is.size, is.high, is.weight, is.face) = (14.0 * size, 14.0 * size * 1.3, FontWeight::SEMIBOLD, Face::Display);
        }
        Kind::Quote => is.ink = blend(colours.ink, colours.soft, 0.5),
        Kind::Code(_) => (is.size, is.high, is.face) = (12.5, 19.0, Face::Mono),
        Kind::Task(true) => is.ink = colours.soft,
        Kind::Picture { .. } => (is.size, is.high, is.ink) = (13.0, 19.0, colours.soft),
        _ => {}
    }
    is
}

// The name of a page that lies in another, behind its sign.
pub(super) fn page_line(name: &str, sign: Option<&str>) -> Div {
    let sign = sign.map_or_else(|| icon(Screen::Notebook.icon(), 1.0, sheet().ink).into_any_element(), |sign| emoji(sign.to_owned(), 1.0).into_any_element());
    let name = one_line(div().flex_1().min_w_0().font_weight(FontWeight::MEDIUM).text_color(sheet().ink).child(shown(name)));
    row().w_full().min_h(em(1.62)).items_center().gap(em(0.6)).child(sign).child(name)
}

// What can be done with the row or the column of a table that is picked, under it. Only a column has words that lie somehow.
fn draw_picked(table: &Entity<Grid>, lies: Option<Lies>) -> impl IntoElement {
    let ways = [("lies-left", Lies::Left), ("lies-middle", Lies::Middle), ("lies-right", Lies::Right)];
    let ways = ways.into_iter().filter(|_| lies.is_some()).map(|(sign, way)| {
        let table = table.clone();
        sign_key(sign, sign, 1.86, 1.0, lies == Some(way)).on_click(move |_, _, cx| table.update(cx, |table, cx| table.lay_picked(way, cx)))
    });
    let removes = table.clone();
    over_page()
        .flex()
        .flex_none()
        .self_start()
        .ml(px(HANDLE_OF_TABLE))
        .mt(em(0.2))
        .p(em(0.25))
        .gap(em(0.2))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .children(ways)
        .child(crate::kit::key("remove picked", Some("trash"), "Remove", Weighs::Little).on_click(move |_, _, cx| removes.update(cx, |table, cx| table.remove_picked(cx))))
}

fn title_letters(size: f32) -> Letters {
    let colours = sheet();
    Letters { size: 14.0 * size, high: 14.0 * size * 1.15, weight: FontWeight::SEMIBOLD, face: Face::Serif, ink: colours.ink, soft: faint(colours.soft, 0.8), accent: colours.mark }
}

// Words with their marks away, and with people on plates of their own.
pub(super) fn say_words(shelf: &super::Shelf, words: &str, letters: Letters, is_struck: bool) -> (crate::area::Lines, Plain) {
    let mut plain = Plain::of(words);
    for (range, leads) in &plain.leads {
        if let Leads::Page(name) = leads
            && shelf.find(name).is_some_and(super::Shelf::is_person)
            && let Some((_, looks)) = plain.looks.iter_mut().find(|(is, looks)| is == range && looks.is_link)
        {
            looks.is_chip = true;
        }
    }
    // A day in a link reads as a day.
    let mut looks = plain.looks.clone();
    if is_struck && !plain.text.is_empty() {
        looks.push((0..plain.text.len(), Looks { struck: true, ..Looks::default() }));
    }
    (reads(plain.text.clone(), letters, looks), plain)
}

// Between a block and the one above it, and under it.
fn air(kind: &Kind) -> (f32, f32) {
    match kind {
        Kind::Title(1) => (1.33, 0.49),
        Kind::Title(_) => (1.0, 0.35),
        Kind::Words => (0.0, 0.7),
        Kind::Dot | Kind::Number(_) | Kind::Task(_) => (0.0, 0.18),
        Kind::Callout(_) | Kind::Quote | Kind::Code(_) => (0.2, 0.7),
        Kind::Picture { .. } | Kind::Table(_) => (0.3, 0.8),
        Kind::Rule => (0.5, 0.5),
    }
}

// As wide as the pens are in one line, with some room beside them.
const PENS_WIDE: f32 = 50.0;

impl Notebook {
    pub(super) fn draw_page(&mut self, room: Room, in_use: bool, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let wide = f32::from(em(COLUMN)).min(room.w - f32::from(em(if room.is_low { 3.0 } else { 4.0 })));
        let is_heard = self.paper.as_ref().is_none_or(|paper| paper.is_heard);
        let picture = self.paper.as_ref().and_then(|paper| paper.page.picture.clone());
        self.cover_high = picture.as_ref().map_or(0.0, |_| if room.is_low { LOW_COVER } else { COVER });
        let head = self.draw_head(room, picture.is_some(), in_use, cx);
        let details = self.draw_details(room.is_low, in_use, cx);
        let blocks = self.draw_blocks(room, in_use, cx);
        let foot = (room.has_foot && !room.is_low).then(|| self.draw_foot(cx)).flatten();
        let column = column()
            .w(px(wide))
            .flex_none()
            .child(head)
            .children(details)
            .child(crate::look::column().w_full().pt(em(if room.is_low { 0.55 } else { 0.9 })).children(blocks))
            .child(
                div()
                    .id("under it all")
                    .w_full()
                    .h(em(if foot.is_some() { 2.0 } else { FOOT }))
                    .cursor_text()
                    .on_mouse_down(MouseButton::Left, cx.listener(|book, _: &MouseDownEvent, _, cx| {
                        book.type_at_end(cx);
                        cx.stop_propagation();
                    })),
            )
            .children(foot);
        let draws = self.takes_pen();
        let paper = crate::look::column()
            .relative()
            .w_full()
            .min_h_full()
            .items_center()
            .child(told_to(&self.ground))
            .children(picture.map(|file| self.draw_cover(file, cx)))
            .child(column)
            .child(crate::ink::sheet(self.pens.sheet.clone()))
            .when(draws, |paper| paper.child(self.draw_under_pen(cx)));
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .child(told_to(&self.seen))
            .child(
                div()
                    .id("paper")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    // Pressed beside the words, nothing is typed in any more.
                    .on_mouse_down(MouseButton::Left, cx.listener(|book, _: &MouseDownEvent, _, cx| {
                        book.put_lists_away();
                        book.stop_typing(cx);
                        book.keep(cx);
                    }))
                    .when(is_heard, |all| all.child(paper)),
            )
            .children((is_heard && !room.is_low).then(|| self.draw_keys(room, cx)))
            .children(self.draw_lifted(wide))
            .children(self.draw_offers(cx))
            .when(self.pens.is_out(), |all| all.child(self.draw_pens(cx)))
            .when(self.drag.is_some(), |all| all.child(self.follow_block(cx)))
            .text_color(colours.ink)
            .into_any_element()
    }

    // ---- the top of it ----

    fn draw_cover(&self, file: String, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        div()
            .id("picture")
            .group("picture")
            .relative()
            .w_full()
            .flex_none()
            .h(px(self.cover_high))
            .overflow_hidden()
            .bg(blend(colours.top, colours.mark, 0.14))
            .child(img(PathBuf::from(file)).size_full().object_fit(ObjectFit::Cover))
            .child(
                row()
                    .absolute()
                    .left(em(0.8))
                    .bottom(em(0.7))
                    .gap(em(0.3))
                    .opacity(0.0)
                    .group_hover("picture", |keys| keys.opacity(1.0))
                    .child(over_key("another picture", "picture", "Change", false).on_click(cx.listener(|_, _, _, cx| cx.emit(Tells::Picture(For::Cover)))))
                    .child(over_key("no picture", "x", "Remove", false).on_click(cx.listener(|book, _, _, cx| book.dress(None, Some(None), cx)))),
            )
            .into_any_element()
    }

    // Drawing, what links here, and being on Home. They stay while the page scrolls.
    fn draw_keys(&self, room: Room, cx: &mut Context<Self>) -> AnyElement {
        let Some(paper) = &self.paper else { return div().into_any_element() };
        let (is_out, hides) = (self.pens.is_out(), self.left.hides_links);
        let (id, is_pinned) = (paper.id.clone(), self.pins.contains(&paper.id));
        // On the picture, and under the bar once that has scrolled away.
        let scrolled = -f32::from(self.scroll.offset().y);
        let lies = (self.cover_high - f32::from(em(2.55)) - scrolled).max(room.above + f32::from(em(0.7)));
        row()
            .absolute()
            .top(px(lies))
            .right(em(0.8))
            .gap(em(0.3))
            .child(over_key("on home", "pin", if is_pinned { "On Home" } else { "Pin" }, is_pinned).on_click(cx.listener(move |_, _, _, cx| cx.emit(Tells::Pin(id.clone(), !is_pinned)))))
            .child(over_key("draw", "pen", "Draw", is_out).on_click(cx.listener(move |book, _, _, cx| if is_out { book.stop_drawing(cx) } else { book.start_drawing(cx) })))
            .when(room.offers_rail, |keys| {
                keys.child(over_key("links", "rail", "Links", false).on_click(cx.listener(move |book, _, _, cx| {
                    book.left.hides_links = !hides;
                    cx.emit(Tells::Left);
                    cx.notify();
                })))
            })
            .into_any_element()
    }

    fn draw_title(&self, size: f32, in_use: bool, cx: &mut Context<Self>) -> AnyElement {
        let letters = title_letters(size);
        if self.types == Types::Title && in_use {
            return area("title", &self.title, Some(super::UNTITLED), letters, None, cx);
        }
        let name = self.name_of_page();
        let says = if name.is_empty() { super::UNTITLED.to_owned() } else { shown(&name) };
        div()
            .id("title")
            .w_full()
            .cursor_text()
            .child(reads(says, letters, Vec::new()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |book, _: &MouseDownEvent, _, cx| {
                    let is_new = name.starts_with(super::UNTITLED);
                    book.type_title(if is_new { "" } else { &name }, cx);
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    fn draw_head(&self, room: Room, has_cover: bool, in_use: bool, cx: &mut Context<Self>) -> AnyElement {
        let sign = self.paper.as_ref().and_then(|paper| paper.page.icon.clone());
        let is_new = self.paper.as_ref().is_none_or(|paper| paper.pieces.is_empty());
        let icon_key = |size: f32, cx: &mut Context<Self>| {
            sign.clone().map(|sign| {
                emoji(sign, size).id("its icon").cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|book, _: &MouseDownEvent, _, cx| {
                        let is_out = book.icons_out;
                        book.stop_typing(cx);
                        book.put_lists_away();
                        book.icons_out = !is_out;
                        cx.stop_propagation();
                        cx.notify();
                    }),
                )
            })
        };
        if room.is_low {
            let top = if has_cover { em(0.5) } else { px(room.above) + em(0.4) };
            return row().w_full().mt(top).mb(em(0.3)).gap(em(0.5)).children(icon_key(1.6, cx)).child(div().flex_1().min_w_0().child(self.draw_title(1.65, in_use, cx))).into_any_element();
        }
        let adds = |id: &'static str, sign: &'static str, name: &'static str| {
            let colours = sheet();
            row()
                .id(id)
                .h(em(1.85))
                .px(em(0.55))
                .gap(em(0.4))
                .rounded(small_corners(SMALL))
                .cursor_pointer()
                .text_color(colours.soft)
                .hover(|key| key.bg(colours.tint).text_color(colours.ink))
                .child(icon(sign, 0.95, colours.soft))
                .child(strong(name, 0.93))
        };
        let (has_sign, has_both) = (sign.is_some(), sign.is_some() && has_cover);
        // Where there is no picture, the words begin under the keys.
        let top = match (has_cover, has_sign) {
            (true, true) => em(-2.1),
            (true, false) => em(0.7),
            (false, _) => px(room.above) + em(3.4),
        };
        column()
            .group("head")
            .relative()
            .w_full()
            .mt(top)
            .children(icon_key(3.4, cx))
            .when(!has_both, |head| {
                head.child(
                    row()
                        .ml(em(-0.5))
                        .h(em(1.85))
                        .gap(em(0.3))
                        .when(!is_new, |keys| keys.opacity(0.0).group_hover("head", |keys| keys.opacity(1.0)))
                        .when(!has_sign, |keys| {
                            keys.child(adds("add an icon", "smileadd", "Add an icon").on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|book, _: &MouseDownEvent, _, cx| {
                                    book.stop_typing(cx);
                                    book.icons_out = book.paper.is_some();
                                    if book.paper.is_none() {
                                        book.new_page(None, "", false, cx);
                                    }
                                    cx.stop_propagation();
                                    cx.notify();
                                }),
                            ))
                        })
                        .when(!has_cover, |keys| {
                            keys.child(adds("add a picture", "picture", "Add a picture").on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|book, _: &MouseDownEvent, _, cx| {
                                    book.stop_typing(cx);
                                    book.dress_with(For::Cover, cx);
                                    cx.stop_propagation();
                                }),
                            ))
                        }),
                )
            })
            .when(self.icons_out, |head| head.child(self.draw_icons(has_sign, cx)))
            .child(div().w_full().mt(em(0.5)).mb(em(0.8)).child(self.draw_title(2.55, in_use, cx)))
            .into_any_element()
    }

    fn draw_icons(&self, has_one: bool, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let all = ICONS.iter().enumerate().map(|(nth, sign)| {
            row()
                .id(("icon", nth))
                .justify_center()
                .size(em(2.1))
                .rounded(small_corners(SMALL))
                .cursor_pointer()
                .hover(|key| key.bg(colours.tint))
                .child(emoji(*sign, 1.25))
                .on_click(cx.listener(move |book, _, _, cx| {
                    book.icons_out = false;
                    book.dress(Some(Some(ICONS[nth].into())), None, cx);
                }))
        });
        let all: Vec<_> = all.collect();
        over_page()
            .w(em(22.6))
            .mt(em(0.4))
            .p(em(0.4))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(row().flex_wrap().children(all))
            .when(has_one, |list| {
                list.child(key("no icon", Some("x"), "No icon", Weighs::Little).mt(em(0.3)).on_click(cx.listener(|book, _, _, cx| {
                    book.icons_out = false;
                    book.dress(Some(None), None, cx);
                })))
            })
            .into_any_element()
    }

    // ---- the details ----

    fn draw_details(&self, is_low: bool, in_use: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let paper = self.paper.as_ref()?;
        let blocks = paper.pieces.iter().filter_map(|piece| match &piece.is {
            BlockIs::Details(names) => Some((piece.id.clone(), names)),
            _ => None,
        });
        let mut all: Vec<(Option<String>, String, Vec<String>)> = blocks.flat_map(|(id, names)| names.iter().map(move |(name, values)| (id.clone(), name.clone(), values.clone()))).collect();
        // The first tag that is typed has no line of its own yet.
        if let Some(Detail { block: None, name, .. }) = &self.details {
            all.push((None, name.clone(), Vec::new()));
        }
        if all.is_empty() {
            return None;
        }
        let colours = sheet();
        let line = div().w_full().border_b_1().border_color(line_colour(0.7));
        if is_low {
            let values = all.iter().enumerate().flat_map(|(nth, (block, name, values))| {
                let dot = (nth > 0).then(|| words("·", 0.95).text_color(colours.soft).into_any_element());
                dot.into_iter().chain(values.iter().enumerate().map(move |(at, value)| (block, name, at, value)).map(|(block, name, at, value)| self.draw_value(block, name, at, value, cx)).collect::<Vec<_>>())
            });
            let values: Vec<_> = values.collect();
            return Some(line.flex().items_center().gap(em(0.35)).pb(em(0.45)).overflow_hidden().children(values).into_any_element());
        }
        let rows = all.into_iter().enumerate().map(|(nth, (block, name, values))| {
            let is_tags = name.eq_ignore_ascii_case("tags");
            let sign = if is_tags {
                "tag"
            } else if values.iter().any(|value| value.contains("[[") || value.starts_with("http")) {
                "link"
            } else if values.iter().any(|value| value.parse::<Date>().is_ok()) {
                "calendar"
            } else {
                "list"
            };
            let mut label: Vec<char> = name.chars().collect();
            if let Some(first) = label.first_mut() {
                *first = first.to_uppercase().next().unwrap_or(*first);
            }
            let says: Vec<AnyElement> = values.iter().enumerate().map(|(at, value)| self.draw_value(&block, &name, at, value, cx)).collect();
            let new = Detail { block: block.clone(), name: name.clone(), nth: None };
            let is_typed = in_use && self.types == Types::Detail && self.details.as_ref() == Some(&new);
            row()
                .id(("detail", nth))
                .group("detail")
                .items_start()
                .w_full()
                .min_h(em(1.85))
                .child(
                    row().flex_none().w(em(6.65)).h(em(1.85)).gap(em(0.43)).text_color(colours.soft).child(icon(sign, 0.86, colours.soft)).child(one_line(words(label.into_iter().collect::<String>(), 0.95))),
                )
                .child(
                    row()
                        .flex_1()
                        .min_w_0()
                        .min_h(em(1.85))
                        .flex_wrap()
                        .gap(em(0.35))
                        .children(says)
                        .when(is_typed, |values| values.child(box_to_type(true).h(em(1.6)).min_w(em(8.0)).child(typed_line(&self.detail, if is_tags { "New tag" } else { "New" }, 0.93, true, cx))))
                        .when(!is_typed, |values| {
                            values.child(
                                sign_key("one more", "plus", 1.5, 0.75, false)
                                    .opacity(0.0)
                                    .group_hover("detail", |key| key.opacity(1.0))
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .on_click(cx.listener(move |book, _, _, cx| book.type_detail(new.clone(), "", cx))),
                            )
                        }),
                )
        });
        let rows: Vec<_> = rows.collect();
        Some(line.flex().flex_col().gap(em(0.19)).pb(em(0.76)).children(rows).into_any_element())
    }

    fn draw_value(&self, block: &Option<String>, name: &str, at: usize, value: &str, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let detail = Detail { block: block.clone(), name: name.to_owned(), nth: Some(at) };
        if self.types == Types::Detail && self.details.as_ref() == Some(&detail) {
            return box_to_type(true).h(em(1.6)).min_w(em(8.0)).child(typed_line(&self.detail, "", 0.93, true, cx)).into_any_element();
        }
        let id = SharedString::from(format!("{name} {at}"));
        if name.eq_ignore_ascii_case("tags") {
            let tag = value.trim_start_matches('#').to_owned();
            let looks_for = Leads::Tag(tag.clone());
            return chip(tag, hue_of(value))
                .id(id)
                .group("tag")
                .relative()
                .cursor_pointer()
                .child(
                    sign_key("no tag", "x", 1.05, 0.7, false)
                        .absolute()
                        .right(px(1.0))
                        .bg(colours.tint_on)
                        .opacity(0.0)
                        .group_hover("tag", |key| key.opacity(1.0))
                        .on_click(cx.listener(move |book, _, _, cx| {
                            book.say_detail(&detail, "", cx);
                            cx.stop_propagation();
                        })),
                )
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |book, _, _, cx| book.press_link(&looks_for, false, cx)))
                .into_any_element();
        }
        let plain = Plain::of(value);
        let leads = plain.leads.first().map(|(_, leads)| leads.clone());
        let says = value.parse::<Date>().ok().filter(|_| value.len() == 10).map_or(plain.text, says_day);
        let is_link = leads.is_some();
        let raw = value.to_owned();
        words(says, 0.95)
            .id(id)
            .cursor(if is_link { CursorStyle::PointingHand } else { CursorStyle::IBeam })
            .when(is_link, |value| value.text_color(colours.mark).underline().text_decoration_1().text_decoration_color(faint(colours.mark, 0.45)))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |book, press: &gpui::ClickEvent, _, cx| match &leads {
                Some(leads) if press.click_count() < 2 => book.press_link(leads, false, cx),
                _ => book.type_detail(detail.clone(), &raw, cx),
            }))
            .into_any_element()
    }

    // ---- the blocks ----

    fn draw_words(&self, words: &str, letters: Letters, is_struck: bool) -> (crate::area::Lines, Plain) {
        say_words(&self.shelf, words, letters, is_struck)
    }

    fn draw_blocks(&self, room: Room, in_use: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(paper) = &self.paper else { return Vec::new() };
        let drop = self.lands();
        let lifted = self.drag.as_ref().filter(|drag| drag.since.is_some()).and_then(|drag| Some((paper.at(drag.key)?, drag.many)));
        let mut all: Vec<AnyElement> = Vec::new();
        let first = paper.pieces.iter().position(|piece| matches!(piece.is, BlockIs::Text(_)));
        for (nth, piece) in paper.pieces.iter().enumerate() {
            let text = match &piece.is {
                BlockIs::Text(text) => text,
                BlockIs::Page { .. } => "",
                BlockIs::Details(_) => continue,
            };
            if drop.is_some_and(|(at, _)| at == nth) {
                all.push(drop_line());
            }
            let is_lifted = lifted.is_some_and(|(from, many)| (from..from + many).contains(&nth));
            all.push(self.draw_block(piece, text, Some(nth) == first, is_lifted, room, in_use, cx));
            if self.asked_block == Some(piece.key) {
                all.push(self.draw_block_asked(piece.key, cx));
            }
        }
        if drop.is_some_and(|(at, _)| at == paper.pieces.len()) {
            all.push(drop_line());
        }
        // A page without a word says where to begin.
        if first.is_none() && self.types != Types::Title {
            let begins = words("Write, or type / for more", 1.0).id("begin").w_full().line_height(relative(LINE)).text_color(sheet().soft).cursor_text().on_mouse_down(
                MouseButton::Left,
                cx.listener(|book, _: &MouseDownEvent, _, cx| {
                    book.type_at_end(cx);
                    cx.stop_propagation();
                }),
            );
            all.push(begins.into_any_element());
        }
        all
    }

    fn draw_block(&self, piece: &Piece, text: &str, is_first: bool, is_lifted: bool, room: Room, in_use: bool, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let key = piece.key;
        let is_typed = self.types == Types::Block(key);
        let written = if is_typed { self.here.clone() } else { Written::read(text) };
        let (over, under) = air(&written.kind);
        let has_room = room.w > f32::from(em(COLUMN + HANDLE * 2.0));
        let side = if has_room { HANDLE } else { SMALL_HANDLE };
        let glides = self.landed.filter(|(landed, ..)| *landed == key).map_or(0.0, |(_, off, since)| off * (1.0 - ease(share(since, LANDS))));
        let places = self.places.clone();
        let what = match &piece.is {
            BlockIs::Page { name, icon } => self.draw_page_in_it(piece, name, icon.as_deref(), cx),
            _ => self.draw_kind(key, &written, is_typed && in_use, cx),
        };
        let is_table = matches!(written.kind, Kind::Table(_));
        let hovers = !is_typed && !is_table && self.drag.is_none();
        let handle = row()
            .absolute()
            .left_0()
            .top(px((letters_of(&written.kind).high - f32::from(em(1.5))) / 2.0 + if is_table { 14.0 } else { 0.0 }))
            .gap(em(0.1))
            .opacity(if self.asked_block == Some(key) { 1.0 } else { 0.0 })
            .group_hover("block", |keys| keys.opacity(1.0))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(has_room, |keys| {
                keys.child(
                    row().id("add under it").justify_center().w(em(1.3)).h(em(1.5)).rounded(small_corners(SMALL)).cursor_pointer().hover(|key| key.bg(colours.tint)).child(icon("plus", 0.85, colours.soft)).on_click(
                        cx.listener(move |book, _, _, cx| {
                            book.stop_typing(cx);
                            book.line_under(key, "", cx);
                            book.field.update(cx, |field, cx| field.say(0..0, "/", cx));
                        }),
                    ),
                )
            })
            .child(
                row()
                    .id("handle")
                    .justify_center()
                    .w(em(1.3))
                    .h(em(1.5))
                    .rounded(small_corners(SMALL))
                    .bg(colours.tint)
                    .cursor(CursorStyle::OpenHand)
                    .child(icon("grip", 0.85, colours.ink))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |book, press: &MouseDownEvent, _, cx| {
                            book.take_block(key, at_window(press.position), cx);
                            cx.stop_propagation();
                        }),
                    ),
            );
        div()
            .id(("block", key as usize))
            .group("block")
            .relative()
            .flex_none()
            .ml(em(-side))
            .pl(em(side))
            .mt(em(if is_first { 0.0 } else { over }))
            .mb(em(under))
            .when(glides != 0.0, |block| block.top(px(glides)))
            .when(is_lifted, |block| block.opacity(0.0))
            .child(
                div()
                    .relative()
                    .w_full()
                    .pl(em(1.35 * written.depth as f32))
                    // Where it is, for whatever is dropped, drawn or typed on it.
                    .child(measured(move |at| _ = places.borrow_mut().insert(key, at)))
                    .when(hovers, |what| {
                        let lit = div().absolute().top(px(-1.0)).bottom(px(-1.0)).left(em(-0.4)).right(em(-0.4)).rounded(small_corners(SMALL));
                        what.child(lit.group_hover("block", |lit| lit.bg(faint(colours.tint, 0.6))))
                    })
                    .child(what),
            )
            .child(handle)
            .into_any_element()
    }

    // A page that lies in this one.
    fn draw_page_in_it(&self, piece: &Piece, name: &str, sign: Option<&str>, cx: &mut Context<Self>) -> AnyElement {
        let id = piece.id.clone();
        page_line(name, sign)
            .id("page in it")
            .cursor_pointer()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |book, _, _, cx| {
                if let Some(id) = &id {
                    book.open(id, false, cx);
                }
            }))
            .into_any_element()
    }

    // The words of a block, to read or to type in.
    fn draw_said(&self, key: u32, written: &Written, is_typed: bool, hint: Option<&'static str>, cx: &mut Context<Self>) -> AnyElement {
        let letters = letters_of(&written.kind);
        let is_code = matches!(written.kind, Kind::Code(_));
        if is_typed {
            let dress: Option<crate::area::Dress> = (!is_code).then(|| Rc::new(writing::dress) as _);
            return div().w_full().child(area("typed", &self.field, hint, letters, dress, cx)).into_any_element();
        }
        let high = letters.high;
        let told: Told = self.told.borrow_mut().entry(key).or_default().clone();
        let lines = if is_code { reads(written.words.clone(), letters, Vec::new()) } else { self.draw_words(&written.words, letters, matches!(written.kind, Kind::Task(true))).0 };
        div()
            .id("words")
            .w_full()
            .min_h(px(high))
            .cursor(if self.over_link == Some(key) { CursorStyle::PointingHand } else { CursorStyle::IBeam })
            .child(lines.tells(told))
            .on_mouse_move(cx.listener(move |book, mouse: &MouseMoveEvent, _, cx| book.hover_words(key, mouse.position, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |book, press: &MouseDownEvent, _, cx| {
                    book.press_words(key, press.position, MouseButton::Left, cx);
                    cx.stop_propagation();
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |book, press: &MouseDownEvent, _, cx| {
                    book.press_words(key, press.position, MouseButton::Middle, cx);
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    fn draw_kind(&self, key: u32, written: &Written, is_typed: bool, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let high = letters_of(&written.kind).high;
        let hint = match written.kind {
            Kind::Words => Some("Write, or type / for more"),
            Kind::Title(_) => Some("Heading"),
            Kind::Task(_) => Some("Something to do"),
            Kind::Picture { .. } => Some("What it shows"),
            _ => None,
        };
        let says = |cx: &mut Context<Self>| self.draw_said(key, written, is_typed, hint, cx);
        let beside = |sign: AnyElement, says: AnyElement| row().w_full().items_start().gap(em(0.6)).child(row().flex_none().justify_center().h(px(high)).child(sign)).child(div().flex_1().min_w_0().child(says)).into_any_element();
        match &written.kind {
            Kind::Words | Kind::Title(_) => says(cx),
            Kind::Dot => beside(row().justify_center().w(em(1.0)).child(dot(0.36, colours.ink)).into_any_element(), says(cx)),
            Kind::Number(nth) => beside(words(format!("{nth}."), 1.0).min_w(em(1.0)).text_right().text_color(colours.soft).into_any_element(), says(cx)),
            Kind::Task(is_done) => {
                let tick = tick(*is_done, 1.0).id("tick").cursor_pointer().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |book, _: &MouseDownEvent, _, cx| {
                        book.tick(key, cx);
                        cx.stop_propagation();
                    }),
                );
                beside(tick.into_any_element(), says(cx))
            }
            Kind::Quote => div().w_full().pl(em(0.9)).border_l(em(0.17)).border_color(colours.edge).child(says(cx)).into_any_element(),
            Kind::Callout(_) => row()
                .w_full()
                .items_start()
                .gap(em(0.7))
                .px(em(0.95))
                .py(em(0.68))
                .rounded(small_corners(CARD))
                .bg(blend(colours.top, colours.mark, 0.1))
                .child(row().flex_none().h(px(high)).child(icon("callout", 1.05, colours.ink)))
                .child(div().flex_1().min_w_0().child(says(cx)))
                .into_any_element(),
            Kind::Code(_) => div().w_full().px(em(0.95)).py(em(0.7)).rounded(small_corners(CARD)).bg(blend(colours.top, colours.tint, 0.75)).child(says(cx)).into_any_element(),
            Kind::Rule => row().w_full().h(em(1.2)).child(div().w_full().h(px(1.0)).bg(colours.edge)).into_any_element(),
            Kind::Picture { file } => {
                let (missing, soft) = (file.clone(), colours.soft);
                let has_words = is_typed || !written.words.is_empty();
                column()
                    .w_full()
                    .gap(em(0.3))
                    .child(
                        div()
                            .id("its picture")
                            .w_full()
                            .cursor_text()
                            .child(img(PathBuf::from(file)).max_w_full().max_h(em(34.0)).rounded(small_corners(CARD)).object_fit(ObjectFit::Contain).with_fallback(move || {
                                let name = missing.rsplit(['/', '\\']).next().unwrap_or_default().to_owned();
                                row().gap(em(0.6)).p(em(0.8)).child(icon("picture", 1.1, soft)).child(words(format!("{name} isn’t there any more"), 0.95)).into_any_element()
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |book, _: &MouseDownEvent, _, cx| {
                                    book.type_in(key, Caret::End, cx);
                                    cx.stop_propagation();
                                }),
                            ),
                    )
                    .when(has_words, |all| all.child(says(cx)))
                    .into_any_element()
            }
            Kind::Table(_) => match self.grids.get(&key) {
                Some((table, _)) => {
                    let letters = Letters { size: 13.3, high: 20.0, ..letters_of(&Kind::Words) };
                    let inks = Inks { letters, lines: line_colour(0.6), on: colours.tint };
                    let table = table.clone();
                    let picked = table.read(cx).picked().map(|(_, lies)| draw_picked(&table, lies));
                    column().w_full().child(grid(("table", key as usize), &table, inks, cx)).children(picked).into_any_element()
                }
                None => div().into_any_element(),
            },
        }
    }

    // What the handle offers, under its block.
    fn draw_block_asked(&self, key: u32, cx: &mut Context<Self>) -> AnyElement {
        over_page()
            .flex()
            .flex_none()
            .p(em(0.25))
            .mb(em(0.5))
            .gap(em(0.2))
            .self_start()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(crate::kit::key("copy it", Some("copy"), "Copy", Weighs::Little).on_click(cx.listener(move |book, _, _, cx| book.copy_block(key, cx))))
            .child(crate::kit::key("remove it", Some("trash"), "Remove", Weighs::Little).on_click(cx.listener(move |book, _, _, cx| book.remove_block(key, cx))))
            .into_any_element()
    }

    // The block in the hand, a little to the right of where it was taken.
    fn draw_lifted(&self, wide: f32) -> Option<AnyElement> {
        let drag = self.drag.as_ref()?;
        let along = ease(share(drag.since?, LANDS));
        let (paper, seen) = (self.paper.as_ref()?, *self.seen.borrow());
        let place = self.places.borrow().get(&drag.key).copied()?;
        let from = paper.at(drag.key)?;
        let colours = sheet();
        let lines = paper.pieces[from..].iter().take(drag.many.min(6)).map(|piece| {
            let written = match &piece.is {
                BlockIs::Text(text) => Written::read(text),
                BlockIs::Page { name, icon } => return page_line(name, icon.as_deref()),
                BlockIs::Details(_) => return div(),
            };
            let letters = letters_of(&written.kind);
            let sign = match written.kind {
                Kind::Task(is_done) => Some(tick(is_done, 1.0).into_any_element()),
                Kind::Dot => Some(dot(0.36, colours.ink).into_any_element()),
                Kind::Table(_) => Some(icon("table", 1.0, colours.ink).into_any_element()),
                Kind::Picture { .. } => Some(icon("picture", 1.0, colours.ink).into_any_element()),
                _ => None,
            };
            row().w_full().items_center().gap(em(0.6)).pl(em(1.35 * written.depth as f32)).children(sign).child(div().flex_1().min_w_0().child(self.draw_words(&written.words, letters, false).0))
        });
        let lines: Vec<_> = lines.collect();
        let (x, y) = (place.x - seen.x + f32::from(em(0.9)) * along, place.y - seen.y + drag.at.1 - drag.pressed.1);
        Some(
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(wide))
                .max_h(em(22.0))
                .overflow_hidden()
                .flex()
                .gap(em(0.5))
                .px(em(0.5))
                .rounded(small_corners(SMALL))
                .bg(colours.card)
                .border_1()
                .border_color(line_colour(0.7))
                .shadow(shadow())
                .child(row().flex_none().h(em(1.62)).child(icon("grip", 0.9, colours.ink)))
                .child(column().flex_1().min_w_0().children(lines))
                .into_any_element(),
        )
    }

    // While a block is held the mouse may go anywhere, and near an edge the page comes along.
    fn follow_block(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let book = cx.entity();
        let within = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let drags = book.clone();
                window.on_mouse_event(move |mouse: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        drags.update(cx, |book, cx| if mouse.dragging() { book.drag_to(at_window(mouse.position), cx) } else { book.drop_block(cx) });
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        book.update(cx, |book, cx| book.drop_block(cx));
                    }
                });
            },
        );
        within.absolute().size_0()
    }

    // ---- what is offered while typing ----

    fn draw_offers(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let colours = sheet();
        let list = self.list.as_ref()?;
        let seen = *self.seen.borrow();
        let (x, y, high) = {
            let laid = self.field.read(cx).laid.clone()?;
            let (x, y) = laid.in_window(list.begins)?;
            (x - seen.x, y - seen.y, laid.high)
        };
        let row_high = f32::from(em(2.25));
        let tall = row_high * list.all.len() as f32 + f32::from(em(0.7));
        // Over the line where there is no room under it.
        let top = if y + high + tall + 8.0 > seen.h && y - tall - 6.0 > 0.0 { y - tall - 6.0 } else { y + high + 6.0 };
        let wide = f32::from(em(16.0));
        let lines = list.all.iter().enumerate().map(|(nth, offered)| {
            let is_on = nth == self.list_nth;
            let sign = match &offered.sign {
                Ok(sign) => icon(sign, 1.0, colours.ink).into_any_element(),
                Err(sign) => emoji(sign.clone(), 0.95).into_any_element(),
            };
            row()
                .id(("offer", nth))
                .w_full()
                .h(px(row_high))
                .gap(em(0.7))
                .px(em(0.35))
                .rounded(small_corners(SMALL))
                .cursor_pointer()
                .when(is_on, |line| line.bg(colours.tint_on))
                .child(row().justify_center().flex_none().size(em(1.75)).rounded(small_corners(SMALL)).bg(colours.tint).child(sign))
                .child(one_line(if is_on { strong(offered.name.clone(), 0.95) } else { words(offered.name.clone(), 0.95) }).flex_1())
                .when(is_on, |line| line.child(strong("↵", 0.9).text_color(colours.soft).pr(em(0.3))))
                .on_mouse_move(cx.listener(move |book, _: &MouseMoveEvent, _, cx| {
                    if book.list_nth != nth {
                        book.list_nth = nth;
                        cx.notify();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |book, _: &MouseDownEvent, _, cx| {
                        book.take_offer(nth, cx);
                        cx.stop_propagation();
                    }),
                )
        });
        let lines: Vec<_> = lines.collect();
        Some(over_page().absolute().left(px(x.min(seen.w - wide - 8.0).max(4.0))).top(px(top)).w(px(wide)).p(em(0.35)).children(lines).into_any_element())
    }

    // ---- at its foot ----

    fn draw_foot(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let linked = &self.paper.as_ref()?.page.linked;
        if linked.is_empty() {
            return None;
        }
        let cards: Vec<AnyElement> = linked.iter().enumerate().map(|(nth, from)| self.draw_linked(nth, from, cx)).collect();
        Some(column().w_full().gap(em(0.4)).pt(em(0.8)).pb(em(3.0)).border_t_1().border_color(line_colour(0.7)).child(self.says_linked(cards.len())).children(cards).into_any_element())
    }

    // ---- the pens ----

    fn draw_under_pen(&self, cx: &mut Context<Self>) -> AnyElement {
        let book = cx.entity();
        let is_down = self.pens.is_down();
        let follows = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                if !is_down {
                    return;
                }
                let goes = book.clone();
                window.on_mouse_event(move |mouse: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        let (at, is_straight) = (mouse.position, mouse.modifiers.shift);
                        goes.update(cx, |book, cx| if mouse.dragging() { book.pen_goes(Some(at), is_straight, cx) } else { book.pen_up(cx) });
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        book.update(cx, |book, cx| book.pen_up(cx));
                    }
                });
            },
        );
        div()
            .id("under the pen")
            .absolute()
            .inset_0()
            .block_mouse_except_scroll()
            .cursor(CursorStyle::Crosshair)
            .child(follows.absolute().size_0())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|book, press: &MouseDownEvent, _, cx| {
                    book.pen_down(press.position, cx);
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    fn draw_pens(&self, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let between = || div().flex_none().w(px(1.0)).h(em(1.5)).mx(em(0.3)).bg(colours.edge);
        let tool = |(is, sign): (Tool, &'static str), cx: &mut Context<Self>| {
            let is_on = self.pens.tool == is;
            let is_filled = self.pens.fills && matches!(is, Tool::Box | Tool::Oval);
            let has_more = is == Tool::Eraser;
            sign_key(sign, sign, 2.15, 1.08, is_on)
                .relative()
                .when(is_filled, |key| key.child(div().absolute().w(em(0.62)).h(em(0.36)).rounded(em(if is == Tool::Oval { 0.18 } else { 0.08 })).bg(colours.ink)))
                .when(has_more, |key| {
                    key.child(div().absolute().right(em(0.26)).bottom(em(0.26)).size(em(0.26)).rounded(em(0.06)).bg(if self.pens.is_soft { colours.mark } else { colours.soft }))
                        .on_mouse_down(MouseButton::Right, cx.listener(|book, _: &MouseDownEvent, _, cx| {
                            book.pick_tool(Tool::Eraser, cx);
                            book.pens.offers = true;
                            cx.stop_propagation();
                        }))
                        .on_mouse_down(MouseButton::Left, cx.listener(|book, _: &MouseDownEvent, _, cx| book.hold_eraser(cx)))
                        .on_mouse_up(MouseButton::Left, cx.listener(|book, _: &MouseUpEvent, _, _| book.let_eraser_go()))
                })
                .when(!has_more, |key| key.on_click(cx.listener(move |book, _, _, cx| book.pick_tool(is, cx))))
        };
        // In a narrow pane they are in more than one line, with nothing between them at the end of one.
        let is_wide = self.seen.borrow().w >= f32::from(em(PENS_WIDE));
        let group = |keys: Vec<AnyElement>| row().flex_none().gap(em(0.2)).children(keys);
        let mut keys: Vec<AnyElement> = TOOLS[..TOOLS.len() - 1].iter().map(|one| tool(*one, cx).into_any_element()).collect();
        keys.push(between().into_any_element());
        keys.push(tool(TOOLS[TOOLS.len() - 1], cx).into_any_element());
        let tools = group(std::mem::take(&mut keys));
        let hues = [(None, colours.ink)].into_iter().chain(pens::hues(&colours).into_iter().enumerate().map(|(nth, hue)| (Some(nth), hue)));
        for (nth, hue) in hues {
            let is_on = self.pens.hue == nth;
            let id = nth.map_or(0, |nth| nth + 1);
            // Picked, it has a ring round it.
            let ring = row().id(("hue", id)).justify_center().flex_none().size(em(1.78)).rounded_full().cursor_pointer().border(em(0.13)).border_color(if is_on { colours.ink } else { faint(colours.ink, 0.0) });
            keys.push(ring.child(div().size(em(1.25)).rounded_full().bg(hue)).on_click(cx.listener(move |book, _, _, cx| {
                book.pens.hue = nth;
                cx.notify();
            })).into_any_element());
        }
        let colouring = group(std::mem::take(&mut keys));
        for (nth, big) in [0.28, 0.45, 0.68].into_iter().enumerate() {
            let is_on = self.pens.width == nth;
            keys.push(
                row()
                    .id(("width", nth))
                    .justify_center()
                    .flex_none()
                    .size(em(1.6))
                    .rounded_full()
                    .cursor_pointer()
                    .when(is_on, |key| key.bg(colours.tint_on))
                    .when(!is_on, |key| key.hover(|key| key.bg(colours.tint)))
                    .child(dot(big, colours.ink))
                    .on_click(cx.listener(move |book, _, _, cx| {
                        book.pens.width = nth;
                        cx.notify();
                    }))
                    .into_any_element(),
            );
        }
        keys.push(between().into_any_element());
        keys.push(sign_key("one step back", "undo", 2.15, 1.05, false).when(self.pens.steps == 0, |key| key.opacity(0.35)).on_click(cx.listener(|book, _, _, cx| book.undo_drawing(cx))).into_any_element());
        keys.push(key("done", None, "Done", Weighs::Most).ml(em(0.2)).on_click(cx.listener(|book, _, _, cx| book.stop_drawing(cx))).into_any_element());
        let groups = [tools, colouring, group(keys)];
        let offers = self.pens.offers.then(|| {
            let choice = |id: &'static str, name: &'static str, is_soft: bool, cx: &mut Context<Self>| {
                key(id, None, name, if self.pens.is_soft == is_soft { Weighs::Plain } else { Weighs::Little }).on_click(cx.listener(move |book, _, _, cx| {
                    (book.pens.is_soft, book.pens.offers) = (is_soft, false);
                    cx.notify();
                }))
            };
            over_page().flex().p(em(0.3)).mb(em(0.4)).gap(em(0.2)).child(choice("whole lines", "Whole lines", false, cx)).child(choice("rub out", "Rub out", true, cx))
        });
        // As many lines as they need where the pane is narrow.
        column()
            .absolute()
            .bottom(em(1.1))
            .left(em(0.6))
            .right(em(0.6))
            .items_center()
            .children(offers)
            .child(over_page().max_w_full().flex().flex_wrap().justify_center().items_center().gap(em(0.2)).px(em(0.45)).py(em(0.35)).children(groups.into_iter().enumerate().flat_map(|(nth, group)| {
                [(nth > 0 && is_wide).then(|| between().into_any_element()), Some(group.into_any_element())].into_iter().flatten()
            })))
            .into_any_element()
    }
}

// A key that lies on the picture.
fn over_key(id: &'static str, sign: &'static str, name: &'static str, is_on: bool) -> Stateful<Div> {
    let colours = sheet();
    let (on, ink) = if is_on { (colours.mark, ink_on(colours.mark)) } else { (colours.card, colours.ink) };
    row()
        .id(id)
        .flex_none()
        .h(em(1.76))
        .px(em(0.63))
        .gap(em(0.36))
        .rounded(small_corners(SMALL))
        .bg(on)
        .border_1()
        .border_color(if is_on { on } else { line_colour(0.5) })
        .text_color(ink)
        .cursor_pointer()
        .hover(|key| key.bg(if is_on { blend(on, colours.ink, 0.14) } else { colours.tint }))
        .child(icon(sign, 0.86, ink))
        .child(strong(name, 0.9))
}

fn drop_line() -> AnyElement {
    let mark = sheet().mark;
    div()
        .relative()
        .flex_none()
        .w_full()
        .h(px(0.0))
        .child(div().absolute().left(em(-0.4)).right_0().top(em(-0.2)).h(em(0.17)).rounded_full().bg(mark).child(div().absolute().left(em(-0.35)).top(em(-0.24)).size(em(0.65)).rounded_full().bg(mark)))
        .into_any_element()
}
