// A page on Home: its first lines, and where there is room its picture and its icon too. A task can be ticked there, and a press
// anywhere else opens the page.

use std::path::PathBuf;

use bombers_shared::parts::{Block, BlockIs, Page};
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, FontWeight, ObjectFit, Window, div, img, px};

use super::page::{letters_of, page_line, say_words};
use super::shelf::{Shelf, shown};
use crate::area::{Face, Letters};
use crate::kit::*;
use crate::look::*;
use crate::theme::blend;
use crate::writing::{Kind, Written};

// From here on it has its picture and its name.
const LARGE: f32 = 200.0;
const COVER: f32 = 5.4;
// More never fit.
const LINES: usize = 40;

type Pressed = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

// The words of one line.
pub fn line(shelf: &Shelf, words: &str, letters: Letters, is_done: bool) -> impl IntoElement + use<> {
    say_words(shelf, words, letters, is_done).0
}

// `ticks` is told a block, and what it says from then on.
pub fn face(page: &Page, shelf: &Shelf, (h, above): (f32, f32), ticks: impl Fn(String, String) -> Pressed) -> AnyElement {
    let colours = sheet();
    let has_cover = page.picture.is_some() && h + above >= LARGE;
    // A page that lies in this one has no words to read.
    let lines: Vec<(&Block, Option<Written>)> = page
        .blocks
        .iter()
        .filter_map(|block| match &block.is {
            BlockIs::Text(text) => Some((block, Some(Written::read(text)))),
            BlockIs::Page { .. } => Some((block, None)),
            BlockIs::Details(_) => None,
        })
        .filter(|(_, written)| written.as_ref().is_none_or(|written| !matches!(written.kind, Kind::Rule | Kind::Table(_)) && (!written.words.trim().is_empty() || matches!(written.kind, Kind::Picture { .. }))))
        .take(LINES)
        .collect();
    let has_name = has_cover || lines.is_empty();
    let name = page.path.last().map(|name| shown(name)).unwrap_or_default();
    let head = has_name.then(|| {
        column()
            .w_full()
            .flex_none()
            .children(page.icon.clone().map(|sign| emoji(sign, 1.9).when(has_cover, |sign| sign.mt(em(-0.95)))))
            .child(one_line(div().font_family(serif()).font_weight(FontWeight::SEMIBOLD).text_size(em(1.2)).line_height(em(1.45)).child(name)).mt(em(0.25)).mb(em(0.35)))
    });
    let says = lines.into_iter().enumerate().map(|(nth, (block, written))| {
        let written = match (written, &block.is) {
            (Some(written), _) => written,
            (None, BlockIs::Page { name, icon }) => return page_line(name, icon.as_deref()).flex_none(),
            _ => return div(),
        };
        let letters = match written.kind {
            Kind::Words => Letters { face: Face::Serif, high: 21.0, ..letters_of(&written.kind) },
            _ => letters_of(&written.kind),
        };
        let is_done = written.kind == Kind::Task(true);
        let high = letters.high;
        let said = div().flex_1().min_w_0().child(say_words(shelf, &written.words, letters, is_done).0);
        let sign = |sign: AnyElement| row().flex_none().justify_center().h(px(high)).child(sign);
        let line = div().flex().w_full().flex_none().items_start().gap(em(0.55)).pl(em(1.1 * written.depth as f32));
        match &written.kind {
            Kind::Task(is) => {
                let again = Written { kind: Kind::Task(!is), ..written.clone() }.text();
                let tick = tick(*is, 0.95).id(("tick", nth)).cursor_pointer().on_click(ticks(block.id.clone(), again));
                line.min_h(em(1.75)).child(sign(tick.into_any_element())).child(said)
            }
            Kind::Dot => line.child(sign(dot(0.36, colours.ink).into_any_element())).child(said),
            Kind::Number(at) => line.child(sign(words(format!("{at}."), 1.0).text_color(colours.soft).into_any_element())).child(said),
            Kind::Picture { file } => line.mb(em(0.5)).child(
                div().w_full().h(em(6.5)).overflow_hidden().rounded(small_corners(SMALL)).child(img(PathBuf::from(file)).size_full().object_fit(ObjectFit::Cover)),
            ),
            Kind::Quote => line.mb(em(0.5)).child(div().w_full().pl(em(0.7)).border_l(em(0.17)).border_color(colours.edge).child(said)),
            _ => line.mb(em(0.5)).child(said),
        }
    });
    column()
        .mt(px(-above))
        .w_full()
        .h(px(h + above))
        .overflow_hidden()
        .text_color(colours.ink)
        .when(!has_cover, |face| face.pt(px(above) + em(0.3)))
        .children(page.picture.clone().filter(|_| has_cover).map(|file| {
            let shows = img(PathBuf::from(file)).size_full().object_fit(ObjectFit::Cover);
            div().w_full().flex_none().h(em(COVER)).overflow_hidden().bg(blend(colours.top, colours.mark, 0.14)).child(shows)
        }))
        .child(column().w_full().flex_1().min_h_0().overflow_hidden().px(em(1.0)).pb(em(0.8)).children(head).children(says))
        .into_any_element()
}
