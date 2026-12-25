// How the Notebook looks: the list of pages at the left, the page, and at the right what links to it. The graph takes the page's place.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollEvent, SharedString, Stateful, div, px, relative};

use bombers_shared::parts::{BlockIs, LinkedFrom, PageLine};

use super::graph::{self, HUES, Paint};
use super::shelf::{Shelf, shown};
use super::{Notebook, Tells, Types, at_window};
use crate::area::{Face, Letters, Looks, reads};
use crate::kit::*;
use crate::look::*;
use crate::theme::blend;
use crate::tree::Rect;
use crate::writing::{Kind, Leads, Plain, Written};

const LIST: f32 = 14.5;
const RAIL: f32 = 17.0;
const SLIM: f32 = 3.1;
// Narrower than this there is no room for the list, and then for what links here.
const LISTED: f32 = 720.0;
const RAILED: f32 = 1000.0;
// Without room even for the thin strip.
const BARE: f32 = 340.0;
const LOW: f32 = 400.0;
const NEAR: (f32, f32) = (220.0, 160.0);

// The room a page has, and how it is laid out in it.
#[derive(Clone, Copy)]
pub(super) struct Room {
    pub w: f32,
    pub h: f32,
    // Under the bar of the pane.
    pub above: f32,
    pub is_low: bool,
    // What links here is at its foot, for want of room beside it.
    pub has_foot: bool,
    pub offers_rail: bool,
}

pub(super) fn ground_of_list() -> gpui::Rgba {
    blend(sheet().top, sheet().tint, 0.7)
}

pub(super) fn sign_of(line: &PageLine, size: f32) -> AnyElement {
    match &line.icon {
        Some(sign) => emoji(sign.clone(), size).w(em(1.25)).text_center().into_any_element(),
        None => row().justify_center().w(em(1.25)).flex_none().child(icon("page", size, sheet().ink)).into_any_element(),
    }
}

fn list_row(id: impl Into<gpui::ElementId>, is_on: bool) -> Stateful<Div> {
    let colours = sheet();
    row()
        .id(id)
        .group("row")
        .flex_none()
        .w_full()
        .gap(em(0.48))
        .h(em(1.85))
        .px(em(0.48))
        .rounded(small_corners(SMALL))
        .cursor_pointer()
        .when(is_on, |line| line.bg(colours.tint_on))
        .when(!is_on, |line| line.hover(|line| line.bg(colours.tint)))
}

impl Notebook {
    pub fn draw(&mut self, (w, h, above): (f32, f32, f32), in_use: bool, cx: &mut Context<Self>) -> AnyElement {
        let has_page = self.graph.is_none();
        let has_list = w >= LISTED;
        let has_strip = !has_list && w >= BARE && h >= LOW;
        let could_rail = w >= RAILED && h >= LOW;
        let has_rail = could_rail && has_page && !self.left.hides_links && self.paper.as_ref().is_some_and(|paper| paper.is_heard);
        if has_list {
            self.side_out.go(false);
        }
        let beside = if has_list { LIST } else if has_strip { SLIM } else { 0.0 } + if has_rail { RAIL } else { 0.0 };
        let room = Room { w: w - f32::from(em(beside)), h, above, is_low: h < LOW, has_foot: !could_rail, offers_rail: could_rail };
        let middle = if has_page { self.draw_page(room, in_use, cx) } else { self.draw_graph(room, in_use, cx) };
        let over = self.side_out.now();
        div()
            .relative()
            // Without it no key would arrive while nothing is typed, not even Bombers' own.
            .track_focus(&self.focus)
            .flex()
            .w_full()
            .mt(px(-above))
            .h(px(h + above))
            .text_color(sheet().ink)
            .when(has_list, |all| all.child(self.draw_list(room, in_use, cx)))
            .when(has_strip, |all| all.child(self.draw_strip(room, cx)))
            .child(middle)
            .when(has_rail, |all| all.child(self.draw_rail(room, cx)))
            // Pressed beside it, the list goes away.
            .when(over > 0.0, |all| {
                let away = cx.listener(|book, _: &MouseDownEvent, _, cx| {
                    book.side_out.go(false);
                    cx.notify();
                    cx.stop_propagation();
                });
                all.child(div().absolute().inset_0().occlude().on_mouse_down(MouseButton::Left, away))
                    .child(div().absolute().top_0().bottom_0().left(em(-LIST * (1.0 - over))).flex().shadow(shadow()).child(self.draw_list(room, in_use, cx)))
            })
            .into_any_element()
    }

    // ---- the list ----

    fn draw_strip(&self, room: Room, cx: &mut Context<Self>) -> Div {
        let is_graph = self.graph.is_some();
        column()
            .flex_none()
            .items_center()
            .gap(em(0.35))
            .w(em(SLIM))
            .h_full()
            .pt(px(room.above) + em(0.6))
            .bg(ground_of_list())
            .rounded_l(paper_corners(0.0))
            .child(sign_key("the list", "sidebar", 2.15, 1.05, false).on_click(cx.listener(|book, _, _, cx| {
                book.stop_typing(cx);
                book.side_out.go(true);
                cx.notify();
            })))
            .child(sign_key("look for it", "search", 2.15, 1.0, false).on_click(cx.listener(|book, _, _, cx| {
                book.side_out.go(true);
                book.look_for("", cx);
            })))
            .child(sign_key("the page", "page", 2.15, 1.0, !is_graph).on_click(cx.listener(|book, _, _, cx| book.show_graph(false, cx))))
            .child(sign_key("the graph", "graph", 2.15, 1.0, is_graph).on_click(cx.listener(|book, _, _, cx| book.show_graph(true, cx))))
    }

    fn draw_search(&self, in_use: bool, on: gpui::Rgba, hint: &'static str, cx: &mut Context<Self>) -> Stateful<Div> {
        let is_typed = self.types == Types::Search && in_use;
        let has_words = !self.search.read(cx).text().is_empty();
        box_to_type(is_typed)
            .id("search")
            .w_full()
            .gap(em(0.48))
            .bg(on)
            .cursor_text()
            .child(icon("search", 0.95, sheet().soft))
            .child(typed_line(&self.search, hint, 0.95, is_typed, cx))
            .when(has_words, |line| {
                line.child(sign_key("no search", "x", 1.5, 0.8, false).on_click(cx.listener(|book, _, _, cx| {
                    book.search.update(cx, |search, _| search.start_on(""));
                    book.search_changed(String::new(), cx);
                    book.types = Types::Nothing;
                    cx.stop_propagation();
                })))
            })
            .on_click(cx.listener(|book, _, _, cx| {
                if book.types != Types::Search {
                    let words = book.search.read(cx).text().to_owned();
                    book.look_for(&words, cx);
                }
            }))
    }

    fn draw_list(&self, room: Room, in_use: bool, cx: &mut Context<Self>) -> Div {
        let colours = sheet();
        let says = |text: &'static str| strong(text, 0.86).text_color(colours.soft).px(em(0.48)).pt(em(0.8)).pb(em(0.25));
        let is_searching = !self.search.read(cx).text().trim().is_empty();
        let mut lines: Vec<AnyElement> = Vec::new();
        if is_searching {
            lines = self.draw_found(cx);
        } else {
            let pinned: Vec<&PageLine> = self.pins.iter().filter_map(|id| self.shelf.page(id)).collect();
            if !pinned.is_empty() {
                lines.push(says("Pinned").into_any_element());
                lines.extend(pinned.into_iter().map(|line| self.draw_row(line, 0, None, "pinned", cx)));
            }
            lines.push(says("Pages").into_any_element());
            for row in self.shelf.rows(&self.left.unfolded) {
                lines.push(self.draw_row(row.line, row.depth, Some(row.folds), "page", cx));
                if self.asked_about.as_ref() == Some(&row.line.id) {
                    lines.push(self.draw_asked(row.line, cx));
                }
            }
            if self.paper.is_none() {
                lines.push(list_row("not yet", true).child(icon("page", 0.95, colours.ink)).child(one_line(strong(super::UNTITLED, 0.95))).into_any_element());
            }
        }
        let is_graph = self.graph.is_some();
        column()
            .flex_none()
            .w(em(LIST))
            .h_full()
            .pt(px(room.above) + em(0.75))
            .px(em(0.52))
            .pb(em(0.6))
            .bg(ground_of_list())
            .rounded_l(paper_corners(0.0))
            .child(self.draw_search(in_use, colours.top, "Search", cx))
            .child(
                list_row("new page", false)
                    .mt(em(0.33))
                    .child(row().justify_center().w(em(1.25)).child(icon("plus", 0.95, colours.ink)))
                    .child(words("New page", 0.95))
                    .on_click(cx.listener(|book, _, _, cx| book.new_page(None, "", true, cx))),
            )
            .child(column().id("pages").flex_1().min_h_0().w_full().gap(px(1.0)).overflow_y_scroll().track_scroll(&self.side_scroll).children(lines))
            .child(
                div().flex_none().w_full().pt(em(0.4)).border_t_1().border_color(line_colour(0.6)).child(
                    list_row("the whole graph", is_graph)
                        .child(row().justify_center().w(em(1.25)).child(icon("graph", 0.95, colours.ink)))
                        .child(words("Graph", 0.95))
                        .on_click(cx.listener(move |book, _, _, cx| book.show_graph(!is_graph, cx))),
                ),
            )
    }

    // `folds` is None where nothing is unfolded, as among the pinned ones.
    fn draw_row(&self, line: &PageLine, depth: usize, folds: Option<Option<bool>>, of: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let is_on = self.graph.is_none() && self.paper.as_ref().is_some_and(|paper| paper.id == line.id);
        let name = Shelf::name(line);
        let (opens, beside, asks, unfolds) = (line.id.clone(), line.id.clone(), line.id.clone(), line.id.clone());
        let arrow = folds.map(|is_open| {
            let has_more = is_open.is_some();
            row()
                .id("fold")
                .justify_center()
                .flex_none()
                .size(em(1.25))
                .rounded(small_corners(SMALL))
                .children(is_open.map(|is_open| icon(if is_open { "down" } else { "chevron" }, 0.8, colours.ink)))
                .when(has_more, |arrow| {
                    arrow.hover(|arrow| arrow.bg(colours.tint_on)).on_click(cx.listener(move |book, _, _, cx| {
                        if !book.left.unfolded.remove(&unfolds) {
                            book.left.unfolded.insert(unfolds.clone());
                        }
                        cx.emit(Tells::Left);
                        cx.stop_propagation();
                        cx.notify();
                    }))
                })
        });
        list_row(SharedString::from(format!("{of} {}", line.id)), is_on)
            .pl(em(0.48 + 0.95 * depth as f32))
            .children(arrow)
            .child(sign_of(line, 0.95))
            .child(one_line(if is_on { strong(name, 0.95) } else { words(name, 0.95) }).flex_1())
            .on_click(cx.listener(move |book, _, _, cx| {
                book.side_out.go(false);
                book.open(&opens, false, cx);
            }))
            .on_mouse_down(MouseButton::Middle, cx.listener(move |book, _, _, cx| book.go(&beside, true, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |book, _, _, cx| {
                    book.asked_about = Some(asks.clone()).filter(|id| book.asked_about.as_ref() != Some(id));
                    // Its list comes out where it is among all of them.
                    let path = book.shelf.page(&asks).map(|line| line.path.clone()).unwrap_or_default();
                    for line in book.shelf.lines.iter().filter(|line| line.path.len() < path.len() && path.starts_with(&line.path)) {
                        book.left.unfolded.insert(line.id.clone());
                    }
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            .into_any_element()
    }

    // What can be done with a page, under its line.
    fn draw_asked(&self, line: &PageLine, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let is_pinned = self.pins.contains(&line.id);
        let does = |id: &'static str, sign: &'static str, name: &'static str| {
            list_row(id, false).child(row().justify_center().w(em(1.25)).child(icon(sign, 0.9, colours.ink))).child(words(name, 0.93))
        };
        let ids = [(); 5].map(|()| line.id.clone());
        let [pins, inside, renames, beside, removes] = ids;
        card()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .p(em(0.25))
            .my(em(0.2))
            .child(does("pin it", "pin", if is_pinned { "Take off Home" } else { "Pin on Home" }).on_click(cx.listener(move |book, _, _, cx| {
                book.asked_about = None;
                cx.emit(Tells::Pin(pins.clone(), !is_pinned));
                cx.notify();
            })))
            .child(does("a page in it", "plus", "New page inside").on_click(cx.listener(move |book, _, _, cx| {
                book.left.unfolded.insert(inside.clone());
                book.asked_about = None;
                book.new_page(Some(&inside), "", true, cx);
            })))
            .child(does("rename it", "type", "Rename").on_click(cx.listener(move |book, _, _, cx| book.open(&renames, true, cx))))
            .child(does("beside", "split", "Open beside").on_click(cx.listener(move |book, _, _, cx| {
                book.asked_about = None;
                book.go(&beside, true, cx);
            })))
            .child(does("remove it", "trash", "Remove").on_click(cx.listener(move |book, _, _, cx| book.remove_page(&removes, cx))))
            .into_any_element()
    }

    fn draw_found(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let colours = sheet();
        let pages = self.found_pages(cx);
        let many = pages.len();
        let mut lines: Vec<AnyElement> = Vec::new();
        for (nth, line) in pages.iter().filter_map(|id| self.shelf.page(id)).enumerate() {
            let id = line.id.clone();
            let above = line.path[..line.path.len() - 1].join(" / ");
            lines.push(
                list_row(("found", nth), nth == self.list_nth)
                    .when(nth == 0, |line| line.mt(em(0.6)))
                    .child(sign_of(line, 0.95))
                    .child(one_line(words(Shelf::name(line), 0.95)))
                    .child(one_line(words(above, 0.82).text_color(colours.soft)))
                    .on_click(cx.listener(move |book, _, _, cx| book.open(&id, false, cx)))
                    .into_any_element(),
            );
        }
        for (nth, found) in self.found.iter().enumerate() {
            let is_on = many + nth == self.list_nth;
            let (Some(page), text) = (found.page.clone(), Plain::of(&Written::read(&found.text).words).text) else { continue };
            let name = found.path.last().map(|name| shown(name)).unwrap_or_default();
            lines.push(
                column()
                    .id(("line", nth))
                    .flex_none()
                    .w_full()
                    .px(em(0.48))
                    .py(em(0.35))
                    .rounded(small_corners(SMALL))
                    .cursor_pointer()
                    .when(is_on, |line| line.bg(colours.tint_on))
                    .when(!is_on, |line| line.hover(|line| line.bg(colours.tint)))
                    .child(one_line(strong(name, 0.86)))
                    .child(words(text, 0.86).text_color(colours.soft).line_clamp(2).line_height(relative(1.4)))
                    .on_click(cx.listener(move |book, _, _, cx| book.open(&page, false, cx)))
                    .into_any_element(),
            );
        }
        if lines.is_empty() && self.searches.is_none() {
            lines.push(words("Nothing has that in it", 0.93).text_color(colours.soft).px(em(0.48)).pt(em(0.9)).into_any_element());
        }
        lines
    }

    // ---- what links here ----

    pub(super) fn draw_linked(&self, nth: usize, from: &LinkedFrom, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let me = self.paper.as_ref().map(|paper| paper.id.clone());
        let plain = Plain::of(&Written::read(&from.text).words);
        // Only what leads here is lit.
        let leads_here = |leads: &Leads| matches!(leads, Leads::Page(name) if self.shelf.find(name).map(|line| &line.id) == me.as_ref());
        let looks = plain.leads.iter().filter(|(_, leads)| leads_here(leads)).map(|(range, _)| (range.clone(), Looks { is_lit: true, ..Looks::default() })).collect();
        let letters = Letters { size: 13.0, high: 19.0, weight: gpui::FontWeight::NORMAL, face: Face::Text, ink: colours.soft, soft: colours.soft, accent: colours.mark };
        let (opens, beside) = (from.page.clone(), from.page.clone());
        card()
            .id(("linked", nth))
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .px(em(0.72))
            .py(em(0.58))
            .cursor_pointer()
            .hover(|card| card.bg(colours.tint).border_color(colours.edge))
            .child(one_line(strong(from.path.last().map(|name| shown(name)).unwrap_or_default(), 0.95)))
            .child(div().w_full().max_h(px(19.0 * 4.0)).overflow_hidden().child(reads(plain.text, letters, looks)))
            .on_click(cx.listener(move |book, _, _, cx| book.go(&opens, false, cx)))
            .on_mouse_down(MouseButton::Middle, cx.listener(move |book, _, _, cx| book.go(&beside, true, cx)))
            .into_any_element()
    }

    pub(super) fn says_linked(&self, many: usize) -> Div {
        row().w_full().gap(em(0.43)).child(icon("link", 0.9, sheet().ink)).child(strong("Linked here", 0.9).flex_1()).child(words(many.to_string(), 0.9).text_color(sheet().soft))
    }

    fn draw_rail(&self, room: Room, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let Some(paper) = &self.paper else { return div().into_any_element() };
        let linked: Vec<AnyElement> = paper.page.linked.iter().enumerate().map(|(nth, from)| self.draw_linked(nth, from, cx)).collect();
        let says = |sign: &'static str, name: &'static str| row().flex_none().mt(em(0.35)).gap(em(0.43)).child(icon(sign, 0.9, colours.ink)).child(strong(name, 0.9));
        let heads = self.headings();
        let here = self.heading_seen(&heads);
        let heads: Vec<AnyElement> = heads
            .into_iter()
            .enumerate()
            .map(|(nth, (key, deep, name))| {
                let is_on = here == Some(key);
                row()
                    .id(("heading", nth))
                    .w_full()
                    .min_w_0()
                    .h(em(1.6))
                    .pl(em(0.48 + 0.7 * deep.saturating_sub(1) as f32))
                    .border_l(em(0.14))
                    .border_color(if is_on { colours.mark } else { line_colour(0.7) })
                    .cursor_pointer()
                    .text_color(if is_on { colours.ink } else { colours.soft })
                    .hover(|line| line.text_color(colours.ink))
                    .child(one_line(if is_on { strong(name, 0.95) } else { words(name, 0.95) }))
                    .on_click(cx.listener(move |book, _, _, cx| book.go_to(key, cx)))
                    .into_any_element()
            })
            .collect();
        let near = self.near.as_ref().filter(|(.., near)| near.dots.len() > 1).map(|(.., near)| self.draw_near(near, cx));
        column()
            .id("beside")
            .flex_none()
            .w(em(RAIL))
            .h_full()
            .gap(em(0.48))
            .pt(px(room.above) + em(0.85))
            .px(em(0.9))
            .pb(em(0.85))
            .border_l_1()
            .border_color(line_colour(0.6))
            .overflow_y_scroll()
            .child(self.says_linked(linked.len()).flex_none())
            .children(linked)
            .when(!heads.is_empty(), |rail| rail.child(says("list", "On this page")).child(column().w_full().flex_none().children(heads)))
            .when_some(near, |rail, near| rail.child(says("graph", "Near it")).child(near))
            .into_any_element()
    }

    fn draw_near(&self, near: &Rc<graph::Graph>, cx: &mut Context<Self>) -> AnyElement {
        let view = graph::View { zoom: 1.0, x: NEAR.0 / 2.0 + 5.0, y: NEAR.1 / 2.0 - 6.0 };
        let names = near.dots.iter().enumerate().skip(1).map(|(nth, dot)| {
            let (x, y) = view.on(dot.at);
            let id = dot.id.clone();
            div()
                .id(("near", nth))
                .absolute()
                .left(px(x - 42.0))
                .top(px(y - 12.0))
                .w(px(84.0))
                .h(px(34.0))
                .pt(px(20.0))
                .cursor_pointer()
                .text_color(sheet().soft)
                .hover(|name| name.text_color(sheet().ink))
                .child(one_line(words(dot.name.clone(), 0.72)).text_center())
                .on_click(cx.listener(move |book, _, _, cx| book.go(&id, false, cx)))
        });
        let names: Vec<_> = names.collect();
        let paint = Paint { view, me: Some(0), under: None, hues: graph_hues(), soft: sheet().soft, edge: sheet().edge, mark: sheet().mark };
        card().relative().flex_none().w_full().h(px(NEAR.1)).overflow_hidden().child(graph::draw(near, paint)).children(names).into_any_element()
    }

    // Every heading: its block, how deep it is and what it says.
    fn headings(&self) -> Vec<(u32, u8, String)> {
        let pieces = self.paper.iter().flat_map(|paper| &paper.pieces);
        pieces
            .filter_map(|piece| match &piece.is {
                BlockIs::Text(text) if text.starts_with('#') => match Written::read(text) {
                    Written { kind: Kind::Title(deep), words, .. } => Some((piece.key, deep, Plain::of(&words).text)),
                    _ => None,
                },
                _ => None,
            })
            .filter(|(.., name)| !name.is_empty())
            .collect()
    }

    fn heading_seen(&self, heads: &[(u32, u8, String)]) -> Option<u32> {
        let (places, seen) = (self.places.borrow(), self.seen.borrow());
        let is_past = |key: &u32| places.get(key).is_some_and(|place| place.y < seen.y + seen.h * 0.35);
        heads.iter().map(|(key, ..)| *key).filter(is_past).last()
    }

    fn go_to(&mut self, key: u32, cx: &mut Context<Self>) {
        let Some(place) = self.places.borrow().get(&key).copied() else { return };
        let now = self.scroll.offset();
        let by = place.y - self.seen.borrow().y - f32::from(em(4.5));
        self.goes_to = Some((f32::from(now.y), f32::from(now.y) - by, std::time::Instant::now()));
        cx.notify();
    }

    // ---- the graph ----

    fn draw_graph(&mut self, room: Room, in_use: bool, cx: &mut Context<Self>) -> AnyElement {
        let colours = sheet();
        let me = self.paper.as_ref().map(|paper| paper.id.clone());
        let Some(shown) = &mut self.graph else { return div().into_any_element() };
        let (wide, high) = (room.w, room.h + room.above);
        if shown.view.is_none() && !shown.graph.dots.is_empty() {
            shown.view = Some(shown.graph.view(wide, high, 2.0));
        }
        let view = shown.view.unwrap_or_default();
        let me = me.and_then(|me| shown.graph.dots.iter().position(|dot| dot.id == me));
        let lit = me.map(|me| shown.graph.beside(me)).unwrap_or_default();
        let hues = graph_hues();
        let names: Vec<AnyElement> = shown
            .graph
            .dots
            .iter()
            .enumerate()
            .filter(|(nth, dot)| dot.is_named() || Some(*nth) == me || Some(*nth) == shown.under)
            .map(|(nth, dot)| {
                let (x, y) = view.on(shown.graph.now(nth).unwrap_or_default());
                let is_lit = Some(nth) == me || Some(nth) == shown.under || lit.contains(&nth);
                let size = if Some(nth) == me { 0.96 } else { 0.82 };
                let name = if is_lit { strong(dot.name.clone(), size) } else { words(dot.name.clone(), size).text_color(colours.soft) };
                div().absolute().left(px(x - 90.0)).top(px(y + view.half(dot) + 3.0)).w(px(180.0)).child(one_line(name).text_center()).into_any_element()
            })
            .collect();
        let folders: Vec<AnyElement> = shown
            .graph
            .folders
            .iter()
            .enumerate()
            .map(|(nth, name)| (hues[nth.min(HUES - 1)], shown_folder(name)))
            .chain([(colours.soft, "All others".into())])
            .map(|(hue, name)| row().h(em(1.55)).gap(em(0.52)).child(dot(0.66, hue)).child(words(name, 0.95)).into_any_element())
            .collect();
        let paint = Paint { view, me, under: shown.under, hues, soft: colours.soft, edge: colours.edge, mark: colours.mark };
        let (at, is_near, is_empty) = (shown.at.clone(), shown.is_near, shown.graph.dots.is_empty() && shown.works.is_none());
        let is_over = shown.under.is_some();
        let drawn = graph::draw(&shown.graph, paint);
        let is_searching = !self.search.read(cx).text().trim().is_empty();
        let found = is_searching.then(|| over_page().flex().flex_col().p(em(0.35)).w_full().max_h(em(22.0)).overflow_hidden().children(self.draw_found(cx)));
        div()
            .id("graph")
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .cursor(if is_over { gpui::CursorStyle::PointingHand } else { gpui::CursorStyle::OpenHand })
            .child(measured(move |here| *at.borrow_mut() = here))
            .child(drawn)
            .children(names)
            .on_mouse_down(MouseButton::Left, cx.listener(|book, press: &MouseDownEvent, _, cx| book.press_graph(at_window(press.position), cx)))
            .on_mouse_move(cx.listener(|book, mouse: &MouseMoveEvent, _, cx| book.move_on_graph(at_window(mouse.position), mouse.dragging(), cx)))
            .on_mouse_up(MouseButton::Left, cx.listener(|book, _: &MouseUpEvent, _, cx| book.let_graph_go(cx)))
            .on_scroll(cx.listener(|book, wheel: &ScrollEvent, _, cx| {
                let by = f32::from(wheel.delta.pixel_delta(px(40.0)).y);
                book.zoom_graph(by, at_window(wheel.position), cx);
                cx.stop_propagation();
            }))
            .child(
                column()
                    .absolute()
                    .top(px(room.above) + em(0.85))
                    .left(em(0.9))
                    .w(em(14.0))
                    .gap(em(0.48))
                    .occlude()
                    .child(self.draw_search(in_use, colours.card, "Find a page", cx))
                    .children(found)
                    .when(!is_searching && !is_empty, |floats| floats.child(card().flex().flex_col().px(em(0.72)).py(em(0.52)).children(folders))),
            )
            .when(is_empty, |all| all.child(row().absolute().inset_0().justify_center().child(words("Pages that link to each other are drawn here", 1.0).text_color(colours.soft))))
            .when(me.is_some(), |all| {
                let near = one_of("how much of it", &[(true, "Near this page"), (false, "Everything")], is_near, |near| {
                    Box::new(cx.listener(move |book: &mut Notebook, _: &gpui::ClickEvent, _, cx| {
                        if let Some(shown) = &mut book.graph {
                            shown.is_near = near;
                        }
                        book.work_out_graph(cx);
                    }))
                });
                all.child(div().absolute().right(em(0.9)).bottom(em(0.9)).occlude().child(near))
            })
            .into_any_element()
    }

    fn on_graph(&self, at: (f32, f32)) -> (f32, f32) {
        let ground: Rect = self.graph.as_ref().map(|shown| *shown.at.borrow()).unwrap_or_default();
        (at.0 - ground.x, at.1 - ground.y)
    }

    fn press_graph(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        self.stop_typing(cx);
        if let Some(shown) = &mut self.graph {
            (shown.pulls, shown.moved) = (shown.view.map(|view| (at, view)), false);
        }
        cx.notify();
    }

    fn move_on_graph(&mut self, at: (f32, f32), is_held: bool, cx: &mut Context<Self>) {
        let here = self.on_graph(at);
        let Some(shown) = &mut self.graph else { return };
        if !is_held {
            shown.pulls = None;
        }
        if let Some((from, was)) = shown.pulls {
            let (x, y) = (at.0 - from.0, at.1 - from.1);
            shown.moved |= x.hypot(y) > super::DRAGS;
            if shown.moved {
                shown.view = Some(graph::View { x: was.x + x, y: was.y + y, ..was });
                cx.notify();
            }
            return;
        }
        let under = shown.view.and_then(|view| shown.graph.at(view, here));
        if shown.under != under {
            shown.under = under;
            cx.notify();
        }
    }

    fn let_graph_go(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = &mut self.graph else { return };
        shown.pulls = None;
        let opens = shown.under.filter(|_| !shown.moved).and_then(|nth| shown.graph.dots.get(nth)).map(|dot| dot.id.clone());
        if let Some(id) = opens {
            self.open(&id, false, cx);
        }
        cx.notify();
    }

    fn zoom_graph(&mut self, by: f32, at: (f32, f32), cx: &mut Context<Self>) {
        let here = self.on_graph(at);
        if let Some(shown) = &mut self.graph
            && let Some(view) = shown.view
        {
            shown.view = Some(view.zoomed((by / 300.0).exp(), here));
            cx.notify();
        }
    }
}

fn shown_folder(name: &str) -> SharedString {
    name.to_owned().into()
}

fn graph_hues() -> [gpui::Rgba; HUES] {
    let colours = sheet();
    [colours.green, colours.magenta, colours.blue, colours.orange]
}

// A place that is said each time it is drawn.
pub(super) fn told_to(place: &Rc<RefCell<Rect>>) -> impl IntoElement + use<> {
    let place = place.clone();
    measured(move |at| *place.borrow_mut() = at)
}
