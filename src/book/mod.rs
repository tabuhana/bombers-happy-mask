// The Notebook: pages of blocks that are typed in, dragged, linked and drawn on. Each pane has one of its own. Bombers keeps the pages, and
// the window (desk/books.rs) is what talks to it.

mod draw;
mod graph;
mod lists;
mod page;
mod paper;
pub mod pens;
pub mod pin;
pub mod shelf;
mod sync;

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use bombers_shared::parts::{BlockIs, Line, Note, Order, Page, Spot, Write};
use bombers_shared::see::See;
use gpui::prelude::*;
use gpui::{Context, Entity, EventEmitter, FocusHandle, KeyDownEvent, MouseButton, Pixels, Point, ScrollHandle, Task, Window, px};
use serde::{Deserialize, Serialize};

use crate::area::Told;
use crate::field::{Field, Wants};
use crate::grid::{Grid, Said};
use crate::look::{Fade, ease, mix, share};
use crate::tree::Rect;
use crate::writing::{self, Kind, Leads, Plain, Table, Written};

use graph::{Graph, View};
use lists::List;
use paper::Paper;
use pens::Pens;
use shelf::{Shelf, page_name};
use sync::Piece;

const LONGEST: usize = 20_000;
const LONGEST_NAME: usize = 200;
// What is typed is kept once the typing rests this long.
const RESTS: Duration = Duration::from_millis(600);
const SEARCHES: Duration = Duration::from_millis(220);
const LANDS: Duration = Duration::from_millis(160);
// The list coming out over the page, and going to a heading.
const COMES: Duration = Duration::from_millis(220);
const DRAGS: f32 = 4.0;

pub const UNTITLED: &str = "Untitled";

// What the user left open, for the next time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Left {
    pub page: Option<String>,
    pub unfolded: BTreeSet<String>,
    pub hides_links: bool,
}

// What is done once something was written.
#[derive(Clone, Debug, PartialEq)]
pub enum Then {
    Nothing,
    // Of that page, which waits for it.
    Paper(String),
    // The nth one that was made is a page to open, with its title typed in.
    Open { nth: usize, titled: bool },
}

pub enum Tells {
    Write(Vec<Write>, Then),
    TakeBack(bool),
    Open { page: String, beside: bool },
    Web(String),
    // A picture is wanted from this PC.
    Picture(For),
    Pin(String, bool),
    // What is left open changed.
    Left,
    Say(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum For {
    Cover,
    // Under that block.
    Page(Option<u32>),
}

#[derive(Clone, Copy, PartialEq)]
enum Types {
    Nothing,
    Title,
    Search,
    Detail,
    Block(u32),
}

// One value of a page's details, or a new one.
#[derive(Clone, Debug, PartialEq)]
struct Detail {
    block: Option<String>,
    name: String,
    nth: Option<usize>,
}

struct Drag {
    key: u32,
    // What lies deeper under it in a list goes along.
    many: usize,
    pressed: (f32, f32),
    at: (f32, f32),
    since: Option<Instant>,
}

struct GraphPage {
    graph: Graph,
    is_near: bool,
    view: Option<View>,
    // The window's own units, from its top left.
    at: Rc<RefCell<Rect>>,
    under: Option<usize>,
    // Where the mouse took hold of it, and what it looked like then.
    pulls: Option<((f32, f32), View)>,
    moved: bool,
    works: Option<Task<()>>,
}

pub struct Notebook {
    pub focus: FocusHandle,
    pub shelf: Rc<Shelf>,
    // Nothing was heard of any page yet.
    is_early: bool,
    pub paper: Option<Paper>,
    // Left while something of them was still on its way.
    leaving: Vec<Paper>,
    pub left: Left,
    pub pins: Rc<Vec<String>>,
    types: Types,
    // The block that is typed in, with its words in the field.
    here: Written,
    field: Entity<Field>,
    title: Entity<Field>,
    search: Entity<Field>,
    detail: Entity<Field>,
    details: Option<Detail>,
    searches: Option<Task<()>>,
    asked: String,
    pub found: Rc<Vec<Line>>,
    grids: HashMap<u32, (Entity<Grid>, String)>,
    rests: Option<Task<()>>,
    list: Option<List>,
    list_nth: usize,
    // Escape put the list away that begins there.
    hushed: Option<usize>,
    // Where things were drawn last, in the window.
    ground: Rc<RefCell<Rect>>,
    seen: Rc<RefCell<Rect>>,
    places: Rc<RefCell<HashMap<u32, Rect>>>,
    told: RefCell<HashMap<u32, Told>>,
    over_link: Option<u32>,
    pub scroll: ScrollHandle,
    side_scroll: ScrollHandle,
    follows: bool,
    drag: Option<Drag>,
    landed: Option<(u32, f32, Instant)>,
    icons_out: bool,
    // Its list lies over the page, where there is no room beside it.
    side_out: Fade,
    // The page that was pressed with the other button.
    asked_about: Option<String>,
    asked_block: Option<u32>,
    // How high the picture at the top is now.
    cover_high: f32,
    // Scrolling from there to there.
    goes_to: Option<(f32, f32, Instant)>,
    // What is linked with this page, for the small graph beside it.
    near: Option<(String, Rc<Shelf>, Rc<Graph>)>,
    graph: Option<GraphPage>,
    pub pens: Pens,
}

impl EventEmitter<Tells> for Notebook {}

pub fn at_window(at: Point<Pixels>) -> (f32, f32) {
    (f32::from(at.x), f32::from(at.y))
}

impl Notebook {
    pub fn new(left: Left, shelf: Rc<Shelf>, pins: Rc<Vec<String>>, cx: &mut Context<Notebook>) -> Notebook {
        let field = cx.new(|cx| {
            let mut field = Field::block(LONGEST, cx);
            field.splits = true;
            field
        });
        let title = cx.new(|cx| Field::block(LONGEST_NAME, cx));
        let search = cx.new(|cx| Field::new(LONGEST_NAME, cx));
        let detail = cx.new(|cx| Field::new(LONGEST_NAME, cx));
        cx.observe(&detail, |_, _, cx| cx.notify()).detach();
        cx.observe(&field, |book, _, cx| book.typed(cx)).detach();
        cx.subscribe(&field, |book, _, wants, cx| book.wanted(wants, cx)).detach();
        cx.observe(&title, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&title, |book, _, wants, cx| match wants {
            Wants::Break | Wants::Below(_) => book.leave_title(matches!(wants, Wants::Break), cx),
            _ => {}
        })
        .detach();
        cx.observe(&search, |book, search, cx| book.search_changed(search.read(cx).text().trim().to_owned(), cx)).detach();
        Notebook {
            focus: cx.focus_handle(),
            is_early: shelf.lines.is_empty(),
            shelf,
            paper: None,
            leaving: Vec::new(),
            left,
            pins,
            types: Types::Nothing,
            here: Written::new(Kind::Words, ""),
            field,
            title,
            search,
            detail,
            details: None,
            searches: None,
            asked: String::new(),
            found: Rc::default(),
            grids: HashMap::new(),
            rests: None,
            list: None,
            list_nth: 0,
            hushed: None,
            ground: Rc::default(),
            seen: Rc::default(),
            places: Rc::default(),
            told: RefCell::default(),
            over_link: None,
            scroll: ScrollHandle::new(),
            side_scroll: ScrollHandle::new(),
            follows: false,
            drag: None,
            landed: None,
            icons_out: false,
            side_out: Fade::still(false, COMES),
            asked_about: None,
            asked_block: None,
            cover_high: 0.0,
            goes_to: None,
            near: None,
            graph: None,
            pens: Pens::default(),
        }
    }

    // ---- what it needs from Bombers, and what comes back ----

    pub fn sees(&self) -> Vec<See> {
        let mut sees = vec![See::Pages];
        sees.extend(self.paper.as_ref().map(|paper| See::Page { id: paper.id.clone() }));
        sees.extend((!self.asked.is_empty()).then(|| See::Found { words: self.asked.clone() }));
        sees
    }

    pub fn asked(&self) -> &str {
        &self.asked
    }

    pub fn hear_pages(&mut self, shelf: Rc<Shelf>, cx: &mut Context<Self>) {
        self.shelf = shelf;
        if self.paper.is_none() {
            // The one that was open, or the first there is.
            let last = self.left.page.as_deref().and_then(|id| self.shelf.page(id));
            let first = last.or_else(|| self.pins.iter().find_map(|id| self.shelf.page(id))).or(self.shelf.lines.first());
            if let Some(id) = first.map(|line| line.id.clone()) {
                self.open(&id, false, cx);
            } else if self.is_early && self.types == Types::Nothing {
                self.type_title("", cx);
            }
        }
        self.is_early = false;
        if self.graph.is_some() {
            self.work_out_graph(cx);
        }
        cx.notify();
    }

    pub fn hear_page(&mut self, id: &str, page: Option<Page>, cx: &mut Context<Self>) {
        let Some(paper) = self.paper.as_mut().filter(|paper| paper.id == id) else { return };
        let Some(page) = page else {
            // It was taken away, here or somewhere else.
            self.paper = None;
            (self.types, self.list) = (Types::Nothing, None);
            self.left.page = None;
            let shelf = self.shelf.clone();
            return self.hear_pages(shelf, cx);
        };
        let is_first = !paper.is_heard;
        paper.hear(page);
        self.settle(cx);
        if is_first && self.types == Types::Title {
            let name = self.name_of_page();
            self.title.update(cx, |title, _| title.start_on(if name.starts_with(UNTITLED) { "" } else { &name }));
        }
        cx.notify();
    }

    // What Bombers has may have changed under the caret.
    fn settle(&mut self, cx: &mut Context<Self>) {
        let Some(paper) = &self.paper else { return };
        self.grids.retain(|key, _| paper.at(*key).is_some());
        if let Types::Block(key) = self.types {
            match paper.text(key) {
                Some(text) if text != self.here.text() => {
                    self.here = Written::read(text);
                    let words = self.here.words.clone();
                    self.field.update(cx, |field, _| {
                        let caret = field.caret().min(words.len());
                        let caret = (0..=caret).rev().find(|at| words.is_char_boundary(*at)).unwrap_or(0);
                        field.start_on(&words);
                        field.set_caret(caret);
                    });
                }
                Some(_) => {}
                None => self.types = Types::Nothing,
            }
        }
        if !self.paper.as_ref().is_some_and(Paper::is_kept) {
            self.rest(cx);
        }
    }

    pub fn wrote(&mut self, then: &Then, ids: Option<Vec<Option<String>>>, cx: &mut Context<Self>) {
        match then {
            Then::Nothing => {}
            Then::Paper(id) => {
                let is_refused = ids.is_none();
                let papers = self.paper.iter_mut().chain(&mut self.leaving);
                for paper in papers.filter(|paper| paper.id == *id) {
                    paper.wrote(ids.clone());
                }
                self.leaving.retain(|paper| !paper.is_kept() && !is_refused);
                self.settle_kept(is_refused, cx);
            }
            Then::Open { nth, titled } => {
                if let Some(id) = ids.and_then(|ids| ids.get(*nth).cloned().flatten()) {
                    self.open(&id, *titled, cx);
                }
            }
        }
        cx.notify();
    }

    // What couldn't be kept isn't sent again before something changes, or it would never end.
    fn settle_kept(&mut self, is_refused: bool, cx: &mut Context<Self>) {
        if is_refused {
            return;
        }
        self.settle(cx);
        let more: Vec<_> = self.leaving.iter_mut().filter_map(|paper| Some((paper.sends()?, paper.id.clone()))).collect();
        for (writes, id) in more {
            cx.emit(Tells::Write(writes, Then::Paper(id)));
        }
    }

    // ---- keeping ----

    fn rest(&mut self, cx: &mut Context<Self>) {
        self.rests = Some(cx.spawn(async move |book, cx| {
            cx.background_executor().timer(RESTS).await;
            let _ = book.update(cx, |book, cx| book.keep(cx));
        }));
    }

    pub fn keep(&mut self, cx: &mut Context<Self>) {
        self.rests = None;
        if let Some(paper) = &mut self.paper
            && let Some(writes) = paper.sends()
        {
            cx.emit(Tells::Write(writes, Then::Paper(paper.id.clone())));
        }
    }

    pub fn is_kept(&self) -> bool {
        self.leaving.is_empty() && self.paper.as_ref().is_none_or(Paper::is_kept)
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.rest(cx);
        cx.notify();
    }

    // ---- which page ----

    pub fn name_of_page(&self) -> String {
        self.paper.as_ref().and_then(|paper| paper.page.path.last().cloned().or_else(|| Some(self.shelf.page(&paper.id)?.path.last()?.clone()))).unwrap_or_default()
    }

    // For the bar of its pane.
    pub fn called(&self) -> (Option<&str>, String) {
        if self.graph.is_some() {
            return (None, "Graph".into());
        }
        let icon = self.paper.as_ref().and_then(|paper| paper.page.icon.as_deref());
        match self.name_of_page() {
            name if name.is_empty() => (None, "Notebook".into()),
            name => (icon, shelf::shown(&name)),
        }
    }

    pub fn open(&mut self, id: &str, titled: bool, cx: &mut Context<Self>) {
        self.stop_typing(cx);
        self.keep(cx);
        self.put_lists_away();
        self.graph = None;
        self.side_out.go(false);
        self.pens.stop();
        if self.paper.as_ref().is_none_or(|paper| paper.id != id) {
            if let Some(paper) = self.paper.take().filter(|paper| !paper.is_kept()) {
                self.leaving.push(paper);
            }
            // It comes back to a page that is still on its way as it was left.
            let still = self.leaving.iter().position(|paper| paper.id == id).map(|at| self.leaving.remove(at));
            self.paper = Some(still.unwrap_or_else(|| Paper::new(id)));
            self.grids.clear();
            self.places.borrow_mut().clear();
            self.told.borrow_mut().clear();
            self.pens.begin();
            self.scroll.set_offset(Point::default());
            self.left.page = Some(id.into());
            // Its place in the list is seen.
            let path = self.shelf.page(id).map(|line| line.path.clone()).unwrap_or_default();
            for line in self.shelf.lines.iter().filter(|line| line.path.len() < path.len() && path.starts_with(&line.path)) {
                self.left.unfolded.insert(line.id.clone());
            }
            cx.emit(Tells::Left);
        }
        if titled {
            let name = self.name_of_page();
            self.type_title(if name.starts_with(UNTITLED) { "" } else { &name }, cx);
        }
        cx.notify();
    }

    // Inside the one that is given, or at the top.
    pub fn new_page(&mut self, inside: Option<&str>, name: &str, titled: bool, cx: &mut Context<Self>) {
        let above = inside.and_then(|id| self.shelf.page(id)).map(|line| line.path.clone()).unwrap_or_default();
        let name = self.shelf.free_name(if name.is_empty() { UNTITLED } else { name }, &above);
        let at = Spot { page: inside.map(Into::into), order: Order::Last };
        cx.emit(Tells::Write(vec![Write::Note(Note::NewPage { at, name })], Then::Open { nth: 0, titled }));
    }

    pub fn press_link(&mut self, leads: &Leads, beside: bool, cx: &mut Context<Self>) {
        match leads {
            Leads::Web(address) => cx.emit(Tells::Web(address.clone())),
            Leads::Tag(tag) => self.look_for(&format!("#{tag}"), cx),
            Leads::Page(name) => match self.shelf.find(name).map(|line| line.id.clone()) {
                Some(id) => self.go(&id, beside, cx),
                // A link to a page that isn't there yet makes it.
                None => {
                    let name = page_name(name.split('#').next().unwrap_or(name));
                    self.new_page(None, &name, false, cx);
                }
            },
        }
    }

    pub fn go(&mut self, id: &str, beside: bool, cx: &mut Context<Self>) {
        if beside {
            cx.emit(Tells::Open { page: id.into(), beside });
        } else {
            self.open(id, false, cx);
        }
    }

    fn remove_page(&mut self, id: &str, cx: &mut Context<Self>) {
        self.asked_about = None;
        cx.emit(Tells::Write(vec![Write::Remove { id: id.into() }], Then::Nothing));
        cx.emit(Tells::Say(format!("{} is gone. Ctrl+Z brings it back", self.shelf.page(id).map(Shelf::name).unwrap_or_default())));
        cx.notify();
    }

    fn dress(&mut self, icon: Option<Option<String>>, picture: Option<Option<String>>, cx: &mut Context<Self>) {
        let Some(paper) = &mut self.paper else { return };
        // Both are said each time.
        paper.page.icon = icon.unwrap_or(paper.page.icon.take());
        paper.page.picture = picture.unwrap_or(paper.page.picture.take());
        let (page, icon, picture) = (paper.id.clone(), paper.page.icon.clone(), paper.page.picture.clone());
        cx.emit(Tells::Write(vec![Write::Note(Note::Dress { page, icon, picture })], Then::Nothing));
        cx.notify();
    }

    // Before the first page is there, whatever is pressed makes it.
    fn dress_with(&mut self, ask: For, cx: &mut Context<Self>) {
        if self.paper.is_some() {
            cx.emit(Tells::Picture(ask));
        } else {
            self.new_page(None, "", false, cx);
        }
    }

    pub fn take_pictures(&mut self, files: Vec<PathBuf>, goes: For, cx: &mut Context<Self>) {
        match goes {
            For::Cover => {
                if let Some(file) = files.first() {
                    self.dress(None, Some(Some(file.to_string_lossy().into_owned())), cx);
                }
            }
            For::Page(under) => {
                let Some(paper) = &mut self.paper else { return };
                let mut at = under.and_then(|key| paper.at(key)).map_or(paper.pieces.len(), |at| at + 1);
                for file in files {
                    // Forward slashes are the same place, and Markdown takes the others for something else.
                    let file = file.to_string_lossy().replace('\\', "/");
                    let piece = paper.fresh(Written::new(Kind::Picture { file }, "").text());
                    paper.put(at, piece);
                    at += 1;
                }
                self.changed(cx);
            }
        }
    }

    // Under what is typed in, or at the end.
    pub fn goes_here(&self) -> For {
        For::Page(if let Types::Block(key) = self.types { Some(key) } else { None })
    }

    // Dropped there, in the window: on the picture at the top, or between two blocks.
    pub fn dropped_at(&self, at: (f32, f32)) -> For {
        let ground = *self.ground.borrow();
        if at.1 - ground.y < self.cover_high {
            return For::Cover;
        }
        let places = self.places.borrow();
        let above = |key: &u32| places.get(key).is_some_and(|place| place.y + place.h / 2.0 < at.1);
        For::Page(self.paper.iter().flat_map(|paper| &paper.pieces).map(|piece| piece.key).filter(above).last())
    }

    // ---- the title ----

    fn type_title(&mut self, words: &str, cx: &mut Context<Self>) {
        self.stop_typing(cx);
        self.types = Types::Title;
        self.title.update(cx, |title, _| title.start_on(words));
        cx.notify();
    }

    // Enter begins a line under it.
    fn leave_title(&mut self, breaks: bool, cx: &mut Context<Self>) {
        let is_first = self.paper.is_none();
        self.keep_title(cx);
        if is_first {
            return;
        }
        let Some(paper) = &mut self.paper else { return };
        let is_text = |piece: &&Piece| matches!(piece.is, BlockIs::Text(_));
        match paper.pieces.iter().find(is_text).map(|piece| piece.key).filter(|_| !breaks) {
            Some(key) => self.type_in(key, Caret::At(0), cx),
            None => {
                let at = paper.pieces.iter().take_while(|piece| matches!(piece.is, BlockIs::Details(_))).count();
                let piece = paper.fresh("");
                let key = piece.key;
                paper.put(at, piece);
                self.type_in(key, Caret::At(0), cx);
            }
        }
    }

    fn keep_title(&mut self, cx: &mut Context<Self>) {
        if self.types != Types::Title {
            return;
        }
        self.types = Types::Nothing;
        let name = page_name(self.title.read(cx).text());
        match &mut self.paper {
            Some(paper) if !name.is_empty() && paper.page.path.last() != Some(&name) => {
                let page = paper.id.clone();
                // As it will be, so it doesn't jump back until that is said.
                if let Some(last) = paper.page.path.last_mut() {
                    last.clone_from(&name);
                }
                cx.emit(Tells::Write(vec![Write::Note(Note::Rename { page, name })], Then::Nothing));
            }
            Some(_) => {}
            None if !name.is_empty() => self.new_page(None, &name, false, cx),
            None => {}
        }
        cx.notify();
    }

    // ---- typing ----

    pub fn wants(&self, cx: &gpui::App) -> FocusHandle {
        match self.types {
            Types::Title => self.title.read(cx).focus.clone(),
            Types::Search => self.search.read(cx).focus.clone(),
            Types::Detail => self.detail.read(cx).focus.clone(),
            Types::Block(_) => self.field.read(cx).focus.clone(),
            Types::Nothing => self.grids.values().find_map(|(grid, _)| grid.read(cx).wants(cx)).unwrap_or_else(|| self.focus.clone()),
        }
    }

    fn type_in(&mut self, key: u32, caret: Caret, cx: &mut Context<Self>) {
        if self.types != Types::Block(key) {
            self.stop_typing(cx);
        }
        let Some(text) = self.paper.as_ref().and_then(|paper| paper.text(key)).map(ToOwned::to_owned) else { return };
        let here = Written::read(&text);
        if matches!(here.kind, Kind::Table(_) | Kind::Rule) {
            return cx.notify();
        }
        let words = here.words.clone();
        let is_new = self.types != Types::Block(key);
        (self.types, self.here) = (Types::Block(key), here);
        let at = match caret {
            Caret::At(at) => at.min(words.len()),
            Caret::End => words.len(),
            Caret::Across(x, below) => self.across(key, x, below).unwrap_or(if below { 0 } else { words.len() }),
        };
        self.field.update(cx, |field, _| {
            if is_new {
                field.start_on(&words);
            }
            field.set_caret(at.min(words.len()));
        });
        self.follows = true;
        cx.notify();
    }

    // The letter of a block that is only read, on its first line or on its last.
    fn across(&self, key: u32, x: f32, below: bool) -> Option<usize> {
        let words = Written::read(self.paper.as_ref()?.text(key)?).words;
        let told = self.told.borrow().get(&key)?.borrow().clone()?;
        let y = if below { told.high * 0.5 } else { told.tall() - told.high * 0.5 };
        Some(Plain::of(&words).in_written(told.nearest(x, y)))
    }

    // Everything that is typed in is left, and an empty line that nobody needs goes.
    pub fn stop_typing(&mut self, cx: &mut Context<Self>) {
        self.keep_title(cx);
        self.keep_detail(cx);
        self.list = None;
        self.grids.values().filter(|(grid, _)| grid.read(cx).is_typed_in()).map(|(grid, _)| grid.clone()).collect::<Vec<_>>().into_iter().for_each(|grid| grid.update(cx, Grid::leave));
        if let Types::Block(_) | Types::Search = self.types {
            self.types = Types::Nothing;
        }
        cx.notify();
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Types::Block(key) = self.types else { return };
        let (text, caret) = {
            let field = self.field.read(cx);
            (field.text().to_owned(), field.caret())
        };
        if text != self.here.words {
            self.here.words = text;
            match self.here.turned() {
                Some(turned) if turned.kind == Kind::Rule => {
                    self.say_piece(key, turned.text());
                    self.types = Types::Nothing;
                    self.line_under(key, "", cx);
                    return;
                }
                Some(turned) => self.turn(turned, caret, cx),
                None => self.say_here(),
            }
            self.follows = true;
            self.changed(cx);
        }
        self.look_for_lists(cx);
    }

    fn say_piece(&mut self, key: u32, text: String) {
        if let Some(paper) = &mut self.paper {
            paper.say(key, text);
        }
    }

    fn say_here(&mut self) {
        if let Types::Block(key) = self.types {
            // Without words it is only a mark, which is kept: an empty task is one.
            self.say_piece(key, self.here.text());
        }
    }

    // The block becomes something else, with the caret where it was among its words.
    fn turn(&mut self, to: Written, caret: usize, cx: &mut Context<Self>) {
        let gone = self.here.words.len().saturating_sub(to.words.len());
        self.here = to;
        let words = self.here.words.clone();
        self.field.update(cx, |field, _| {
            field.start_on(&words);
            field.set_caret(caret.saturating_sub(gone).min(words.len()));
        });
        self.say_here();
        self.changed(cx);
    }

    fn line_under(&mut self, key: u32, text: &str, cx: &mut Context<Self>) {
        let Some(paper) = &mut self.paper else { return };
        let at = paper.at(key).map_or(paper.pieces.len(), |at| at + 1);
        let piece = paper.fresh(text);
        let new = piece.key;
        paper.put(at, piece);
        self.type_in(new, Caret::At(0), cx);
        self.changed(cx);
    }

    // Pressed under everything: the last line goes on, or there is a new one.
    fn type_at_end(&mut self, cx: &mut Context<Self>) {
        let Some(paper) = &mut self.paper else {
            return self.type_title("", cx);
        };
        let last = paper.pieces.last().filter(|piece| matches!(&piece.is, BlockIs::Text(text) if text.trim().is_empty())).map(|piece| piece.key);
        match last {
            Some(key) => self.type_in(key, Caret::End, cx),
            None => {
                let piece = paper.fresh("");
                let key = piece.key;
                paper.put(usize::MAX, piece);
                self.type_in(key, Caret::At(0), cx);
            }
        }
    }

    fn wanted(&mut self, wants: &Wants, cx: &mut Context<Self>) {
        let Types::Block(key) = self.types else { return };
        let caret = self.field.read(cx).caret();
        match wants {
            Wants::Break => self.break_at(key, caret, cx),
            Wants::JoinBefore => self.join_before(key, cx),
            Wants::JoinAfter => self.join_after(key, cx),
            Wants::Above(x) => self.go_beside(key, false, *x, cx),
            Wants::Below(x) => self.go_beside(key, true, *x, cx),
            Wants::Many(text) => self.paste_many(key, caret, text, cx),
        }
    }

    fn break_at(&mut self, key: u32, caret: usize, cx: &mut Context<Self>) {
        let (before, after) = self.here.words.split_at(caret);
        let (before, after) = (before.to_owned(), after.to_owned());
        // These have lines of their own. An empty one at the end leads out.
        if matches!(self.here.kind, Kind::Code(_) | Kind::Quote | Kind::Callout(_)) {
            if !(after.is_empty() && before.ends_with('\n')) {
                return self.field.update(cx, |field, cx| field.say(caret..caret, "\n", cx));
            }
            self.here.words = before.trim_end_matches('\n').into();
            self.say_here();
            self.types = Types::Nothing;
            return self.line_under(key, "", cx);
        }
        // Enter in an empty one of a list goes a step out, and then out of it.
        if self.here.is_in_a_list() && self.here.words.trim().is_empty() {
            let mut out = self.here.clone();
            if out.depth > 0 { out.deeper(-1) } else { out = Written::new(Kind::Words, "") }
            return self.turn(out, 0, cx);
        }
        let next = self.here.next(&after);
        self.here.words = before;
        self.say_here();
        self.types = Types::Nothing;
        self.line_under(key, &next.text(), cx);
    }

    fn join_before(&mut self, key: u32, cx: &mut Context<Self>) {
        // First it becomes plain words, and then it goes on to the one above.
        if self.here.kind != Kind::Words {
            let mut plain = self.here.clone();
            if plain.is_in_a_list() && plain.depth > 0 { plain.deeper(-1) } else { plain = Written::new(Kind::Words, plain.words) }
            return self.turn(plain, 0, cx);
        }
        let words = self.here.words.clone();
        let Some(paper) = &mut self.paper else { return };
        let Some(above) = paper.at(key).and_then(|at| at.checked_sub(1)) else {
            // Nothing is above it but the title.
            if words.is_empty() && paper.pieces.len() > 1 {
                paper.pieces.retain(|piece| piece.key != key);
            }
            let name = self.name_of_page();
            self.types = Types::Nothing;
            return self.type_title(&name, cx);
        };
        let above = paper.pieces[above].clone();
        let BlockIs::Text(text) = &above.is else { return };
        let before = Written::read(text);
        match before.kind {
            Kind::Rule | Kind::Picture { .. } if !words.is_empty() || before.kind == Kind::Rule => {
                paper.pieces.retain(|piece| piece.key != above.key);
                self.changed(cx);
            }
            Kind::Table(_) if !words.is_empty() => {}
            Kind::Table(_) => {
                paper.pieces.retain(|piece| piece.key != key);
                self.types = Types::Nothing;
                self.changed(cx);
            }
            _ => {
                let joined = Written { words: format!("{}{words}", before.words), ..before.clone() };
                paper.say(above.key, joined.text());
                paper.pieces.retain(|piece| piece.key != key);
                self.types = Types::Nothing;
                self.type_in(above.key, Caret::At(before.words.len()), cx);
                self.changed(cx);
            }
        }
    }

    fn join_after(&mut self, key: u32, cx: &mut Context<Self>) {
        let Some(paper) = &mut self.paper else { return };
        let Some(next) = paper.at(key).and_then(|at| paper.pieces.get(at + 1)).cloned() else { return };
        let BlockIs::Text(text) = &next.is else { return };
        let after = Written::read(text);
        if matches!(after.kind, Kind::Table(_) | Kind::Picture { .. }) {
            return;
        }
        paper.pieces.retain(|piece| piece.key != next.key);
        let caret = self.here.words.len();
        self.here.words.push_str(&after.words);
        self.say_here();
        let words = self.here.words.clone();
        self.field.update(cx, |field, _| {
            field.start_on(&words);
            field.set_caret(caret);
        });
        self.changed(cx);
    }

    fn go_beside(&mut self, key: u32, down: bool, x: f32, cx: &mut Context<Self>) {
        let Some(paper) = &self.paper else { return };
        let Some(at) = paper.at(key) else { return };
        let is_typed = |piece: &&Piece| matches!(&piece.is, BlockIs::Text(text) if !matches!(Written::read(text).kind, Kind::Rule | Kind::Table(_)));
        let next = if down { paper.pieces[at + 1..].iter().find(is_typed) } else { paper.pieces[..at].iter().rev().find(is_typed) };
        match next.map(|piece| piece.key) {
            Some(next) => self.type_in(next, Caret::Across(x, down), cx),
            None if down => {
                if !self.here.words.is_empty() || self.here.kind != Kind::Words {
                    self.type_at_end(cx);
                }
            }
            None => {
                let name = self.name_of_page();
                self.type_title(&name, cx);
            }
        }
    }

    fn paste_many(&mut self, key: u32, caret: usize, text: &str, cx: &mut Context<Self>) {
        // In code all of it is code.
        if matches!(self.here.kind, Kind::Code(_)) {
            let text = text.to_owned();
            return self.field.update(cx, |field, cx| {
                let range = field.selected();
                field.say(range, &text, cx);
            });
        }
        let mut blocks = writing::blocks(text);
        if blocks.is_empty() {
            return;
        }
        let selected = self.field.read(cx).selected();
        let before = self.here.words[..selected.start.min(caret)].to_owned();
        let after = self.here.words[selected.end..].to_owned();
        if !after.is_empty() {
            blocks.push(after);
        }
        let first = if before.is_empty() && self.here.kind == Kind::Words { blocks.remove(0) } else { Written { words: before, ..self.here.clone() }.text() };
        let Some(paper) = &mut self.paper else { return };
        paper.say(key, first);
        let (mut at, mut last) = (paper.at(key).map_or(0, |at| at + 1), key);
        for block in blocks {
            let piece = paper.fresh(block);
            last = piece.key;
            paper.put(at, piece);
            at += 1;
        }
        self.types = Types::Nothing;
        self.type_in(last, Caret::End, cx);
        self.changed(cx);
    }

    fn tick(&mut self, key: u32, cx: &mut Context<Self>) {
        let Some(mut written) = self.paper.as_ref().and_then(|paper| paper.text(key)).map(Written::read) else { return };
        let Kind::Task(done) = &mut written.kind else { return };
        *done = !*done;
        if self.types == Types::Block(key) {
            self.here.kind = written.kind.clone();
        }
        self.say_piece(key, written.text());
        // A tick is a whole step of its own.
        self.keep(cx);
        cx.notify();
    }

    // Round what is picked, or taken away again where it already is.
    fn mark(&mut self, sign: &str, cx: &mut Context<Self>) {
        self.field.update(cx, |field, cx| {
            let (picked, text) = (field.selected(), field.text().to_owned());
            let (from, to) = (picked.start.checked_sub(sign.len()), picked.end + sign.len());
            let is_marked = from.is_some_and(|from| text.get(from..picked.start) == Some(sign)) && text.get(picked.end..to) == Some(sign);
            let words = text[picked.clone()].to_owned();
            if let (true, Some(from)) = (is_marked, from) {
                field.say(from..to, &words, cx);
                field.pick(from..from + words.len(), cx);
            } else {
                field.say(picked.clone(), &format!("{sign}{words}{sign}"), cx);
                field.pick(picked.start + sign.len()..picked.end + sign.len(), cx);
            }
        });
    }

    // Before the field and before Bombers' own keys. Whether it was for this.
    pub fn press_key(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        if self.list.is_some() && !keys.modified() && self.press_in_list(key, cx) {
            return true;
        }
        let is_plain = keys == gpui::Modifiers::default();
        match (&self.types, key) {
            (Types::Detail, "enter") if is_plain => {
                // One tag after another.
                let goes_on = self.details.clone().filter(|detail| detail.nth.is_none() && !self.detail.read(cx).text().trim().is_empty());
                self.keep_detail(cx);
                if let Some(detail) = goes_on {
                    self.type_detail(detail, "", cx);
                }
            }
            (Types::Search, "enter") if is_plain => self.open_first_found(cx),
            (Types::Search, "down" | "up") if is_plain => {
                let many = self.found_many();
                self.list_nth = if key == "down" { (self.list_nth + 1).min(many.saturating_sub(1)) } else { self.list_nth.saturating_sub(1) };
            }
            (Types::Block(_), "tab") if is_plain || keys == gpui::Modifiers::shift() => {
                if !self.here.is_in_a_list() {
                    return true;
                }
                self.here.deeper(if keys.shift { -1 } else { 1 });
                self.say_here();
                self.changed(cx);
            }
            (Types::Block(_), "b" | "i") if keys == gpui::Modifiers::control() => self.mark(if key == "b" { "**" } else { "*" }, cx),
            (Types::Nothing, "z" | "y") if keys.control && !keys.alt && !self.wants_table(cx) => self.take_back(key == "y" || keys.shift, cx),
            (_, "f") if keys == gpui::Modifiers::control() => self.look_for("", cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    fn wants_table(&self, cx: &gpui::App) -> bool {
        self.grids.values().any(|(grid, _)| grid.read(cx).is_typed_in())
    }

    // What isn't kept yet is, so there is something to take back.
    pub fn take_back(&mut self, again: bool, cx: &mut Context<Self>) {
        if !again {
            self.keep(cx);
        }
        self.pens.steps_back(again);
        cx.emit(Tells::TakeBack(again));
        cx.notify();
    }

    // For the self-check: what that block says, and where it was drawn last.
    pub fn block(&self, nth: usize) -> Option<(String, Rect)> {
        let piece = self.paper.as_ref()?.pieces.get(nth)?;
        let BlockIs::Text(text) = &piece.is else { return None };
        Some((text.clone(), *self.places.borrow().get(&piece.key)?))
    }

    // Escape. Whether there was something to let go of.
    pub fn let_go(&mut self, cx: &mut Context<Self>) -> bool {
        let had = if let Some(list) = &self.list {
            self.hushed = Some(list.begins);
            self.list = None;
            true
        } else if self.drag.take().is_some() || std::mem::take(&mut self.icons_out) || self.asked_about.take().is_some() || self.asked_block.take().is_some() {
            true
        } else if self.types == Types::Search {
            self.search.update(cx, |search, _| search.start_on(""));
            self.search_changed(String::new(), cx);
            self.types = Types::Nothing;
            true
        } else if self.types == Types::Detail {
            (self.types, self.details) = (Types::Nothing, None);
            true
        } else if self.pens.is_out() {
            self.stop_drawing(cx);
            true
        } else if self.types != Types::Nothing || self.wants_table(cx) {
            self.stop_typing(cx);
            self.keep(cx);
            true
        } else if self.side_out.on {
            self.side_out.go(false);
            true
        } else {
            self.graph.take().is_some()
        };
        cx.notify();
        had
    }

    fn put_lists_away(&mut self) {
        (self.list, self.icons_out, self.asked_about, self.asked_block, self.hushed) = (None, false, None, None, None);
    }

    // ---- searching ----

    pub fn look_for(&mut self, words: &str, cx: &mut Context<Self>) {
        self.stop_typing(cx);
        self.types = Types::Search;
        self.search.update(cx, |search, _| search.start_on(words));
        self.search_changed(words.into(), cx);
        cx.notify();
    }

    fn search_changed(&mut self, words: String, cx: &mut Context<Self>) {
        cx.notify();
        if self.asked == words && self.searches.is_none() {
            return;
        }
        self.list_nth = 0;
        self.searches = Some(cx.spawn(async move |book, cx| {
            cx.background_executor().timer(SEARCHES).await;
            let _ = book.update(cx, |book, cx| {
                if words.is_empty() {
                    book.found = Rc::default();
                }
                (book.asked, book.searches) = (words, None);
                cx.notify();
            });
        }));
    }

    // Pages by their names, and then the lines they were found in.
    fn found_pages(&self, cx: &gpui::App) -> Vec<String> {
        self.shelf.named(self.search.read(cx).text(), 8).into_iter().map(|line| line.id.clone()).collect()
    }

    fn found_many(&self) -> usize {
        self.found.len() + 8
    }

    fn open_first_found(&mut self, cx: &mut Context<Self>) {
        let pages = self.found_pages(cx);
        let found = pages.get(self.list_nth).cloned().or_else(|| self.found.get(self.list_nth.saturating_sub(pages.len())).and_then(|line| line.page.clone()));
        if let Some(id) = found {
            self.open(&id, false, cx);
        }
    }

    // ---- the graph ----

    fn show_graph(&mut self, on: bool, cx: &mut Context<Self>) {
        self.stop_typing(cx);
        self.keep(cx);
        self.pens.stop();
        self.side_out.go(false);
        self.graph = on.then(|| GraphPage {
            graph: Graph::default(),
            is_near: false,
            view: None,
            at: Rc::default(),
            under: None,
            pulls: None,
            moved: false,
            works: None,
        });
        self.work_out_graph(cx);
        cx.notify();
    }

    fn work_out_graph(&mut self, cx: &mut Context<Self>) {
        let me = self.paper.as_ref().map(|paper| paper.id.clone());
        let Some(shown) = &mut self.graph else { return };
        let near = me.filter(|_| shown.is_near);
        // The list of pages itself stays here.
        let pages = bombers_shared::parts::Pages { pages: self.shelf.lines.clone() };
        shown.works = Some(cx.spawn(async move |book, cx| {
            let new = cx.background_spawn(async move { Graph::of(&Shelf::new(&pages), near.as_deref()) }).await;
            let _ = book.update(cx, |book, cx| {
                if let Some(shown) = &mut book.graph {
                    let before = std::mem::take(&mut shown.graph);
                    shown.graph = new;
                    if before.dots.is_empty() {
                        shown.graph.settles();
                    } else {
                        shown.graph = std::mem::take(&mut shown.graph).instead_of(&before);
                    }
                    (shown.view, shown.under) = (None, None);
                }
                cx.notify();
            });
        }));
    }

    // ---- the mouse ----

    fn press_words(&mut self, key: u32, at: Point<Pixels>, button: MouseButton, cx: &mut Context<Self>) {
        let Some(words) = self.paper.as_ref().and_then(|paper| paper.text(key)).map(|text| Written::read(text).words) else { return };
        let plain = Plain::of(&words);
        let laid = self.told.borrow().get(&key).and_then(|told| told.borrow().clone());
        let link = laid.as_ref().and_then(|laid| plain.leads.iter().find(|(range, _)| laid.is_on(range, at)));
        match (link, button) {
            (Some((_, leads)), _) => self.press_link(leads, button == MouseButton::Middle, cx),
            (None, MouseButton::Left) => {
                let caret = laid.map_or(words.len(), |laid| plain.in_written(laid.from_window(at)));
                self.type_in(key, Caret::At(caret), cx);
                // The button is still down, and picks letters from here on.
                self.field.update(cx, |field, _| field.held = true);
            }
            _ => {}
        }
    }

    fn hover_words(&mut self, key: u32, at: Point<Pixels>, cx: &mut Context<Self>) {
        let is_on = self.paper.as_ref().and_then(|paper| paper.text(key)).is_some_and(|text| {
            let plain = Plain::of(&Written::read(text).words);
            let told = self.told.borrow();
            told.get(&key).and_then(|told| told.borrow().clone()).is_some_and(|laid| plain.leads.iter().any(|(range, _)| laid.is_on(range, at)))
        });
        let over = is_on.then_some(key);
        if self.over_link != over {
            self.over_link = over;
            cx.notify();
        }
    }

    // A block by its handle.
    fn take_block(&mut self, key: u32, at: (f32, f32), cx: &mut Context<Self>) {
        self.stop_typing(cx);
        let Some(paper) = &self.paper else { return };
        let Some(nth) = paper.at(key) else { return };
        let deep = |piece: &Piece| if let BlockIs::Text(text) = &piece.is { Some(Written::read(text)).filter(Written::is_in_a_list).map(|written| written.depth) } else { None };
        let many = deep(&paper.pieces[nth]).map_or(0, |own| paper.pieces[nth + 1..].iter().take_while(|piece| deep(piece).is_some_and(|depth| depth > own)).count());
        self.drag = Some(Drag { key, many: many + 1, pressed: at, at, since: None });
        cx.notify();
    }

    fn drag_to(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        let Some(drag) = &mut self.drag else { return };
        drag.at = at;
        if drag.since.is_none() && (at.0 - drag.pressed.0).hypot(at.1 - drag.pressed.1) >= DRAGS {
            drag.since = Some(Instant::now());
        }
        cx.notify();
    }

    // Before which of them it would land, and how far down that is in the window.
    fn lands(&self) -> Option<(usize, f32)> {
        let drag = self.drag.as_ref().filter(|drag| drag.since.is_some())?;
        let paper = self.paper.as_ref()?;
        let places = self.places.borrow();
        let first = paper.pieces.iter().take_while(|piece| matches!(piece.is, BlockIs::Details(_))).count();
        let before = |piece: &Piece| places.get(&piece.key).is_some_and(|place| place.y + place.h / 2.0 < drag.at.1);
        let at = paper.pieces.iter().skip(first).take_while(|piece| before(piece)).count() + first;
        let place = paper.pieces.get(at).and_then(|piece| places.get(&piece.key)).map(|place| place.y);
        let end = || at.checked_sub(1).and_then(|last| places.get(&paper.pieces[last].key)).map(|place| place.y + place.h);
        Some((at, place.or_else(end)?))
    }

    fn drop_block(&mut self, cx: &mut Context<Self>) {
        let lands = self.lands();
        let Some(drag) = self.drag.take() else { return };
        // Only pressed, the handle offers what can be done with the block.
        if drag.since.is_none() {
            // A page that lies in this one is removed where all pages are, which asks first.
            let is_text = self.paper.as_ref().is_some_and(|paper| paper.text(drag.key).is_some());
            self.asked_block = Some(drag.key).filter(|_| is_text && self.asked_block != Some(drag.key));
        }
        if let (Some((to, down)), Some(paper)) = (lands, &mut self.paper)
            && let Some(from) = paper.at(drag.key)
        {
            let was = self.places.borrow().get(&drag.key).map_or(0.0, |place| place.y) + drag.at.1 - drag.pressed.1;
            let end = from + drag.many;
            if to < from || to > end {
                let moved: Vec<Piece> = paper.pieces.drain(from..end).collect();
                let to = if to > from { to - drag.many } else { to };
                paper.pieces.splice(to..to, moved);
            }
            self.landed = Some((drag.key, was - down, Instant::now()));
            self.keep(cx);
        }
        cx.notify();
    }

    fn remove_block(&mut self, key: u32, cx: &mut Context<Self>) {
        self.stop_typing(cx);
        self.asked_block = None;
        if let Some(paper) = &mut self.paper {
            paper.pieces.retain(|piece| piece.key != key);
            self.keep(cx);
        }
        cx.notify();
    }

    fn copy_block(&mut self, key: u32, cx: &mut Context<Self>) {
        self.asked_block = None;
        if let Some(text) = self.paper.as_ref().and_then(|paper| paper.text(key)) {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.into()));
        }
        cx.notify();
    }

    // ---- the details ----

    fn type_detail(&mut self, detail: Detail, words: &str, cx: &mut Context<Self>) {
        self.stop_typing(cx);
        (self.types, self.details) = (Types::Detail, Some(detail));
        self.detail.update(cx, |field, _| field.start_on(words));
        cx.notify();
    }

    fn names_of(&self, block: &str) -> Option<Vec<(String, Vec<String>)>> {
        let piece = self.paper.as_ref()?.pieces.iter().find(|piece| piece.id.as_deref() == Some(block))?;
        if let BlockIs::Details(names) = &piece.is { Some(names.clone()) } else { None }
    }

    fn add_tag(&mut self, cx: &mut Context<Self>) {
        let has_tags = |piece: &&Piece| matches!(&piece.is, BlockIs::Details(names) if names.iter().any(|(name, _)| name.eq_ignore_ascii_case("tags")));
        let block = self.paper.iter().flat_map(|paper| &paper.pieces).find(has_tags).and_then(|piece| piece.id.clone());
        self.type_detail(Detail { block, name: "tags".into(), nth: None }, "", cx);
    }

    fn keep_detail(&mut self, cx: &mut Context<Self>) {
        let Some(detail) = self.details.take() else { return };
        self.types = Types::Nothing;
        let typed = self.detail.read(cx).text().trim().trim_start_matches('#').trim().to_owned();
        self.say_detail(&detail, &typed, cx);
    }

    // With nothing in its place it is gone.
    fn say_detail(&mut self, detail: &Detail, to: &str, cx: &mut Context<Self>) {
        let Some(page) = self.paper.as_ref().map(|paper| paper.id.clone()) else { return };
        let before = detail.block.as_deref().and_then(|block| Some((block.to_owned(), self.names_of(block)?)));
        let note = match before {
            Some((block, before)) => {
                let mut names = before.clone();
                let Some((_, values)) = names.iter_mut().find(|(name, _)| name.eq_ignore_ascii_case(&detail.name)) else { return };
                match detail.nth {
                    Some(nth) if nth < values.len() && to.is_empty() => drop(values.remove(nth)),
                    Some(nth) if nth < values.len() => values[nth] = to.into(),
                    None if !to.is_empty() && !values.iter().any(|value| value.eq_ignore_ascii_case(to)) => values.push(to.into()),
                    _ => return,
                }
                names.retain(|(_, values)| !values.is_empty());
                if names == before {
                    return;
                }
                // Seen at once, before Bombers says so.
                if let Some(piece) = self.paper.iter_mut().flat_map(|paper| &mut paper.pieces).find(|piece| piece.id.as_deref() == Some(&block)) {
                    piece.is = BlockIs::Details(names.clone());
                }
                Note::SayDetails { block, names }
            }
            None if !to.is_empty() => {
                let at = Spot { page: Some(page), order: Order::First };
                Note::Details { at, names: vec![(detail.name.clone(), vec![to.into()])] }
            }
            None => return,
        };
        cx.emit(Tells::Write(vec![Write::Note(note)], Then::Nothing));
        cx.notify();
    }

    // ---- before each frame ----

    pub fn before_frame(&mut self, scale: f32, window: &mut Window, cx: &mut Context<Self>) {
        // Tables are typed in one of their own each.
        let tables: Vec<(u32, String)> = self.paper.iter().flat_map(|paper| &paper.pieces).filter_map(|piece| match &piece.is {
            BlockIs::Text(text) if text.trim_start().starts_with('|') => Some((piece.key, text.clone())),
            _ => None,
        }).collect();
        for (key, text) in tables {
            let Some(table) = Table::read(&text) else { continue };
            match self.grids.get_mut(&key) {
                Some((grid, last)) if *last != text => {
                    *last = text;
                    grid.update(cx, |grid, cx| grid.say(table, cx));
                }
                Some(_) => {}
                None => {
                    let grid = cx.new(|cx| Grid::new(table, window, cx));
                    cx.subscribe(&grid, move |book, _, said: &Said, cx| {
                        if let Some((_, last)) = book.grids.get_mut(&key) {
                            last.clone_from(&said.0);
                        }
                        book.say_piece(key, said.0.clone());
                        book.changed(cx);
                    })
                    .detach();
                    cx.observe(&grid, |book, grid, cx| {
                        if grid.read(cx).is_typed_in() && book.types != Types::Nothing {
                            let types = std::mem::replace(&mut book.types, Types::Nothing);
                            if types == Types::Title {
                                book.types = types;
                                book.keep_title(cx);
                            }
                        }
                        cx.notify();
                    })
                    .detach();
                    self.grids.insert(key, (grid, text));
                }
            }
        }
        if let Some((from, to, since)) = self.goes_to {
            let along = ease(share(since, COMES));
            // A page can't go further than its end.
            let least = -f32::from(self.scroll.max_offset().y);
            self.scroll.set_offset(Point { x: px(0.0), y: px(mix(from, to.max(least).min(0.0), along)) });
            if since.elapsed() >= COMES {
                self.goes_to = None;
            }
        }
        self.keep_near();
        self.follow_drag();
        if std::mem::take(&mut self.follows) {
            self.follow_caret(cx);
        }
        self.keep_ink(scale, cx);
    }

    fn keep_near(&mut self) {
        let Some(id) = self.paper.as_ref().map(|paper| &paper.id) else { return };
        if self.near.as_ref().is_some_and(|(of, shelf, _)| of == id && Rc::ptr_eq(shelf, &self.shelf)) {
            return;
        }
        if self.shelf.page(id).is_some() {
            self.near = Some((id.clone(), self.shelf.clone(), Rc::new(Graph::round(&self.shelf, id, 6))));
        }
    }

    // A block that is held near the top or the bottom takes the page along.
    fn follow_drag(&mut self) {
        let Some(drag) = self.drag.as_ref().filter(|drag| drag.since.is_some()) else { return };
        let seen = *self.seen.borrow();
        let (above, below) = (seen.y + 60.0 - drag.at.1, drag.at.1 - (seen.y + seen.h - 50.0));
        let by = if above > 0.0 { above.min(60.0) * 0.2 } else if below > 0.0 { -below.min(60.0) * 0.2 } else { return };
        let least = -f32::from(self.scroll.max_offset().y);
        let y = (f32::from(self.scroll.offset().y) + by).clamp(least, 0.0);
        self.scroll.set_offset(Point { x: px(0.0), y: px(y) });
    }

    // The line that is typed in stays in sight.
    fn follow_caret(&mut self, cx: &mut Context<Self>) {
        let Types::Block(key) = self.types else { return };
        let seen = *self.seen.borrow();
        let Some(place) = self.places.borrow().get(&key).copied() else {
            // It isn't drawn yet.
            self.follows = true;
            return cx.notify();
        };
        let caret = {
            let field = self.field.read(cx);
            field.laid.as_ref().and_then(|laid| Some((laid.in_window(field.caret())?.1, laid.high)))
        };
        let (top, high) = caret.filter(|(top, _)| *top >= place.y - 1.0 && *top <= place.y + place.h).unwrap_or((place.y, place.h));
        let (above, below) = (seen.y + 60.0, seen.y + seen.h - 40.0);
        let off = if top < above { above - top } else if top + high > below { below - top - high } else { 0.0 };
        if off != 0.0 && seen.h > 0.0 {
            let now = self.scroll.offset();
            self.scroll.set_offset(Point { x: now.x, y: (now.y + px(off)).min(px(0.0)) });
        }
    }

    pub fn is_moving(&self, cx: &gpui::App) -> bool {
        self.grids.values().any(|(grid, _)| grid.read(cx).is_moving())
            || self.graph.as_ref().is_some_and(|shown| shown.graph.is_moving())
            || self.side_out.is_moving()
            || self.goes_to.is_some()
            || self.drag.as_ref().is_some_and(|drag| drag.since.is_some())
            || self.landed.is_some_and(|(.., since)| since.elapsed() < LANDS)
    }
}

#[derive(Clone, Copy, Debug)]
enum Caret {
    At(usize),
    End,
    // On the first line, coming from above, or on the last.
    Across(f32, bool),
}
