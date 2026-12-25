// The Notebook in the window: one in each pane that has it, what Bombers says of its pages, and the pages that are on Home.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use bombers_shared::parts::{Note, Page, PageLine, Write};
use bombers_shared::see::{See, Seen};
use gpui::{ClipboardEntry, KeyDownEvent, PathPromptOptions};

use super::*;
use crate::board::{Thing, What};
use crate::book::shelf::Shelf;
use crate::book::{For, Left, Notebook, Tells, pin};
use crate::drops::Given;
use crate::kit::{Weighs, emoji, key};

pub(super) struct Books {
    file: PathBuf,
    // What was open last, which a new one begins with.
    left: Left,
    // Nothing until Bombers has said it.
    shelf: Option<Rc<Shelf>>,
    pins: Rc<Vec<String>>,
    // Of panes that are closed, until all of it is kept.
    closed: Vec<Entity<Notebook>>,
    is_moving: bool,
}

impl Books {
    pub(super) fn new() -> Books {
        let file = crate::saves().join("notebook.json");
        let left = std::fs::read(&file).ok().and_then(|saved| serde_json::from_slice(&saved).ok()).unwrap_or_default();
        Books { file, left, shelf: None, pins: Rc::default(), closed: Vec::new(), is_moving: false }
    }

    pub(super) fn is_moving(&self) -> bool {
        self.is_moving
    }
}

fn is_picture(file: &Path) -> bool {
    file.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("svg")) || image::image_dimensions(file).is_ok()
}

impl Desk {
    pub(super) fn book_for(&mut self, screen: Option<Screen>, cx: &mut Context<Self>) -> Option<Entity<Notebook>> {
        screen.filter(|screen| *screen == Screen::Notebook)?;
        let Books { left, shelf, pins, .. } = &self.books;
        let (left, shelf, pins) = (left.clone(), shelf.clone(), pins.clone());
        let book = cx.new(|cx| {
            let mut book = Notebook::new(left, shelf.clone().unwrap_or_default(), pins, cx);
            if let Some(shelf) = shelf {
                book.hear_pages(shelf, cx);
            }
            book
        });
        cx.subscribe(&book, |desk, book, tells, cx| desk.hear_book(&book, tells, cx)).detach();
        cx.observe(&book, |_, _, cx| cx.notify()).detach();
        Some(book)
    }

    fn hear_book(&mut self, book: &Entity<Notebook>, tells: &Tells, cx: &mut Context<Self>) {
        match tells {
            Tells::Write(all, then) => {
                let (book, then) = (book.clone(), then.clone());
                self.write_then(all.clone(), move |_, ids, cx| book.update(cx, |book, cx| book.wrote(&then, ids, cx)), cx);
            }
            Tells::TakeBack(again) => _ = self.take_back(*again),
            Tells::Open { page, beside } => self.open_page(page, *beside, None, cx),
            Tells::Web(address) => cx.open_url(address),
            Tells::Picture(goes) => self.choose_for_book(book.clone(), *goes, cx),
            Tells::Pin(page, on) => self.pin_page(page, *on, cx),
            Tells::Left => {
                self.books.left = book.read(cx).left.clone();
                if let Err(error) = crate::settings::write(&self.books.file, &self.books.left) {
                    eprintln!("which page was open could not be kept: {error}");
                }
            }
            Tells::Say(what) => self.say(what.clone()),
        }
        cx.notify();
    }

    // ---- which there are ----

    fn all_books(&self) -> impl Iterator<Item = &Entity<Notebook>> {
        self.panes.iter().filter_map(|pane| pane.book.as_ref()).chain(&self.books.closed)
    }

    // Those that can be seen, and where.
    pub(super) fn books_seen(&self) -> impl Iterator<Item = (u32, &Entity<Notebook>, Rect)> {
        let shows = self.is_in_panes() && self.shows_screen(Screen::Notebook);
        let seen = move |pane: &&Pane| shows && pane.closed.is_none() && self.expanded.is_none_or(|expanded| expanded == pane.id);
        self.panes.iter().filter(seen).filter_map(|pane| Some((pane.id, pane.book.as_ref()?, pane.glide.to)))
    }

    pub fn book_in_use(&self) -> Option<&Entity<Notebook>> {
        self.books_seen().find(|(id, ..)| Some(*id) == self.in_use).map(|(_, book, _)| book)
    }

    // Its pane closes, or gets something else in it.
    pub(super) fn leave_book(&mut self, pane: u32, cx: &mut Context<Self>) {
        if let Some(book) = self.pane(pane).and_then(|pane| pane.book.clone()) {
            book.update(cx, |book, cx| {
                book.stop_typing(cx);
                book.keep(cx);
            });
            self.books.closed.push(book);
        }
    }

    // Before the window goes.
    pub(super) fn keep_all_books(&mut self, cx: &mut Context<Self>) {
        for book in self.all_books().cloned().collect::<Vec<_>>() {
            book.update(cx, |book, cx| {
                book.stop_typing(cx);
                book.keep(cx);
            });
        }
    }

    // ---- what Bombers knows ----

    pub(super) fn books_see(&self, is_home: bool, cx: &gpui::App) -> Vec<See> {
        let mut sees = Vec::new();
        if is_home {
            let pins = self.home.ready.board.things.iter().filter(|thing| thing.what == What::Widget(Screen::Notebook));
            let pages: Vec<_> = pins.filter_map(|thing| self.page_of(thing)).map(|id| See::Page { id: id.into() }).collect();
            if self.home.widgets().any(|screen| screen == Screen::Notebook) {
                sees.push(See::Pages);
            }
            sees.extend(pages);
        } else {
            let open = self.panes.iter().filter(|pane| pane.closed.is_none()).filter_map(|pane| pane.book.as_ref());
            sees.extend(open.flat_map(|book| book.read(cx).sees()));
        }
        sees.extend(self.books.closed.iter().flat_map(|book| book.read(cx).sees()));
        sees.dedup();
        sees
    }

    pub(super) fn hear_book_seen(&mut self, see: &See, cx: &mut Context<Self>) {
        let Some(seen) = self.brain.seen(see) else { return };
        match (see, seen) {
            (See::Pages, Seen::Pages(pages)) => {
                let shelf = Rc::new(Shelf::new(pages));
                self.books.shelf = Some(shelf.clone());
                for book in self.all_books().cloned().collect::<Vec<_>>() {
                    book.update(cx, |book, cx| book.hear_pages(shelf.clone(), cx));
                }
            }
            (See::Page { id }, Seen::Page(page)) => {
                let (id, page) = (id.clone(), page.clone());
                for book in self.all_books().cloned().collect::<Vec<_>>() {
                    book.update(cx, |book, cx| book.hear_page(&id, page.clone(), cx));
                }
            }
            (See::Found { words }, Seen::Found(lines)) => {
                let (words, lines) = (words.clone(), Rc::new(lines.clone()));
                for book in self.all_books().filter(|book| book.read(cx).asked() == words).cloned().collect::<Vec<_>>() {
                    book.update(cx, |book, cx| {
                        book.found = lines.clone();
                        cx.notify();
                    });
                }
            }
            _ => {}
        }
    }

    // Before each frame.
    pub(super) fn keep_books(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let pins: Vec<String> = self.home.ready.board.things.iter().filter_map(|thing| thing.page.clone()).collect();
        if *self.books.pins != pins {
            self.books.pins = Rc::new(pins);
        }
        for book in self.all_books().cloned().collect::<Vec<_>>() {
            // One that is open somewhere already isn't said again.
            let early = book.read(cx).paper.as_ref().filter(|paper| !paper.is_heard).map(|paper| paper.id.clone());
            let page = early.and_then(|id| match self.brain.seen(&See::Page { id: id.clone() })? {
                Seen::Page(page) => Some((id, page.clone())),
                _ => None,
            });
            let pins = &self.books.pins;
            if page.is_some() || !Rc::ptr_eq(&book.read(cx).pins, pins) {
                book.update(cx, |book, cx| {
                    book.pins = pins.clone();
                    if let Some((id, page)) = page {
                        book.hear_page(&id, page, cx);
                    }
                });
            }
        }
        self.books.closed.retain(|book| !book.read(cx).is_kept());
        let (scale, worn) = (window.scale_factor(), self.worn(Some(Screen::Notebook)));
        self.books.is_moving = false;
        for book in self.books_seen().map(|(_, book, _)| book.clone()).collect::<Vec<_>>() {
            wearing(worn, || book.update(cx, |book, cx| book.before_frame(scale, window, cx)));
            self.books.is_moving |= book.read(cx).is_moving(cx);
        }
    }

    // ---- opening ----

    pub fn open_page(&mut self, page: &str, beside: bool, from: Option<Rect>, cx: &mut Context<Self>) {
        let has_it = |pane: &&Pane| pane.closed.is_none() && pane.book.as_ref().is_some_and(|book| book.read(cx).paper.as_ref().is_some_and(|paper| paper.id == page));
        if let Some(id) = self.panes.iter().find(has_it).map(|pane| pane.id).filter(|_| !beside) {
            if self.expanded.is_some_and(|expanded| expanded != id) {
                self.expanded = None;
            }
            self.in_use = Some(id);
            self.arrange(false);
            self.look_at(View::Panes);
            return cx.notify();
        }
        self.open(Screen::Notebook, from, cx);
        if let Some(book) = self.in_use.and_then(|id| self.pane(id)?.book.clone()) {
            book.update(cx, |book, cx| book.open(page, false, cx));
        }
    }

    // ---- the pages on Home ----

    // One that was put there without saying which has the page that was open last, and the next of them the first of the others.
    fn page_of<'a>(&'a self, thing: &'a Thing) -> Option<&'a str> {
        if thing.page.is_some() {
            return thing.page.as_deref();
        }
        let things = &self.home.ready.board.things;
        let nth = things.iter().filter(|other| other.page.is_none() && other.what == thing.what).position(|other| other.id == thing.id)?;
        let shelf = self.books.shelf.as_ref()?;
        let last = self.books.left.page.as_deref().and_then(|id| shelf.page(id));
        let rest = shelf.lines.iter().filter(|line| last.is_none_or(|last| last.id != line.id));
        let free = |line: &&PageLine| !things.iter().any(|thing| thing.page.as_deref() == Some(&line.id));
        last.into_iter().chain(rest).filter(free).nth(nth).map(|line| line.id.as_str())
    }

    fn pinned(&self, thing: u32) -> (Option<&PageLine>, Option<&Page>) {
        let id = self.home.ready.board.thing(thing).and_then(|thing| self.page_of(thing));
        let line = id.and_then(|id| self.books.shelf.as_ref()?.page(id));
        let page = id.and_then(|id| match self.brain.seen(&See::Page { id: id.into() })? {
            Seen::Page(page) => page.as_ref(),
            _ => None,
        });
        (line, page)
    }

    // For the bar of its widget.
    pub(super) fn pin_is_called(&self, thing: u32) -> (AnyElement, SharedString) {
        let (line, _) = self.pinned(thing);
        let sign = line.and_then(|line| line.icon.clone()).map(|sign| emoji(sign, 0.95).into_any_element());
        let sign = sign.unwrap_or_else(|| icon(Screen::Notebook.icon(), 1.12, colours().ink).into_any_element());
        (sign, line.map_or(Screen::Notebook.name().into(), |line| Shelf::name(line).into()))
    }

    pub(super) fn draw_pinned(&self, thing: u32, (h, above): (f32, f32), cx: &mut Context<Self>) -> AnyElement {
        let middle = |what: AnyElement| row().size_full().justify_center().pb(px(above / 2.0)).child(what).into_any_element();
        let is_gone = self.home.ready.board.thing(thing).is_some_and(|thing| thing.page.is_some());
        match (self.pinned(thing), &self.books.shelf) {
            ((_, Some(page)), Some(shelf)) => pin::face(page, shelf, (h, above), |block, text| {
                Box::new(cx.listener(move |desk, _: &gpui::ClickEvent, _, cx| {
                    // The widget itself would open the page.
                    cx.stop_propagation();
                    desk.write(vec![Write::Note(Note::Say { block: block.clone(), text: text.clone() })]);
                }))
            }),
            ((None, _), Some(_)) if is_gone => middle(strong("This page is gone", 0.95).text_color(sheet().ink).into_any_element()),
            // There is no page yet.
            ((None, _), Some(_)) => middle(key(("first page", thing), Some("plus"), "New page", Weighs::Plain).into_any_element()),
            _ => div().into_any_element(),
        }
    }

    pub(super) fn open_pin(&mut self, thing: u32, from: Rect, cx: &mut Context<Self>) {
        match self.pinned(thing).0.map(|line| line.id.clone()) {
            Some(page) => self.open_page(&page, false, Some(from), cx),
            None => self.open(Screen::Notebook, Some(from), cx),
        }
    }

    fn pin_page(&mut self, page: &str, on: bool, cx: &mut Context<Self>) {
        let page = page.to_owned();
        self.change(cx, |board, at| {
            if on {
                let step = (board.things.len() % 6) as f32 * 20.0 - 50.0;
                board.put_page(page, (at.w / 2.0 + step, at.h / 2.0 + step), at);
            } else {
                board.things.retain(|thing| thing.page.as_ref() != Some(&page));
            }
        });
        self.say(match on {
            true if self.in_3d() => "It is on the flat Home",
            true => "It is on Home",
            false => "It is off Home",
        });
    }

    // ---- keys ----

    pub(super) fn press_in_books(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(book) = self.book_in_use().cloned() else { return false };
        // A picture that was copied goes on the page.
        if press.keystroke.modifiers == gpui::Modifiers::control() && press.keystroke.key == "v" {
            let entries = cx.read_from_clipboard().map(|item| item.into_entries().collect::<Vec<_>>()).unwrap_or_default();
            let has_words = entries.iter().any(|entry| matches!(entry, ClipboardEntry::String(_)));
            let given: Vec<Given> = entries.into_iter().flat_map(|entry| match entry {
                ClipboardEntry::Image(image) => vec![Given::Bytes { name: "pasted".into(), bytes: image.bytes }],
                ClipboardEntry::ExternalPaths(paths) => paths.paths().iter().cloned().map(Given::Path).collect(),
                ClipboardEntry::String(_) => Vec::new(),
            }).collect();
            if !has_words && !given.is_empty() {
                let goes = book.read(cx).goes_here();
                self.give_book(book, goes, given, cx);
                return true;
            }
        }
        book.update(cx, |book, cx| book.press_key(press, cx))
    }

    pub(super) fn let_go_in_books(&mut self, cx: &mut Context<Self>) -> bool {
        self.book_in_use().cloned().is_some_and(|book| book.update(cx, |book, cx| book.let_go(cx)))
    }

    // Whether there was a page to do it on.
    pub(super) fn step_in_books(&mut self, again: bool, cx: &mut Context<Self>) -> bool {
        let book = self.book_in_use().cloned();
        if let Some(book) = &book {
            book.update(cx, |book, cx| book.take_back(again, cx));
        }
        book.is_some()
    }

    // ---- pictures ----

    fn choose_for_book(&mut self, book: Entity<Notebook>, goes: For, cx: &mut Context<Self>) {
        let multiple = goes != For::Cover;
        let chosen = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple, prompt: None });
        cx.spawn(async move |desk, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                let given = paths.into_iter().map(Given::Path).collect();
                let _ = desk.update(cx, |desk, cx| desk.give_book(book, goes, given, cx));
            }
        })
        .detach();
    }

    pub(super) fn drop_in_book(&mut self, book: Entity<Notebook>, at: (f32, f32), given: Vec<Given>, cx: &mut Context<Self>) {
        let goes = book.read(cx).dropped_at(at);
        self.give_book(book, goes, given, cx);
    }

    fn give_book(&mut self, book: Entity<Notebook>, goes: For, given: Vec<Given>, cx: &mut Context<Self>) {
        cx.spawn(async move |desk, cx| {
            let many = given.len();
            let files = cx.background_spawn(async move { given.into_iter().filter_map(|given| drops::keep(given).ok()).filter(|file| is_picture(file)).collect::<Vec<_>>() }).await;
            let _ = desk.update(cx, |desk, cx| {
                if files.len() < many.max(1) {
                    desk.say("Only pictures can be put on a page");
                }
                book.update(cx, |book, cx| book.take_pictures(files, goes, cx));
                cx.notify();
            });
        })
        .detach();
    }
}
