// What is offered while something is typed: `/` for a block to add, and `[[` for a page to link. And the icons a page can have.

use bombers_shared::parts::{Note, Order, Spot, Write};
use gpui::Context;
use jiff::Zoned;

use super::shelf::{Shelf, fits};
use super::{For, Notebook, Tells, Then, Types};
use crate::writing::{Kind, Table, Written, asks_behind};

const MOST: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Add {
    Table,
    Task,
    Tags,
    Today,
    Heading,
    Small,
    Dots,
    Numbers,
    Callout,
    Quote,
    Code,
    Line,
    Picture,
    Page,
    Drawing,
}

// With more words it is found by.
const ADDS: [(Add, &str, &str, &str); 15] = [
    (Add::Heading, "heading", "Heading", "title big h1"),
    (Add::Small, "heading", "Small heading", "h2 title"),
    (Add::Table, "table", "Table", "grid rows columns"),
    (Add::Task, "todo", "Task", "todo tick check box"),
    (Add::Dots, "list", "List", "dots bullet points"),
    (Add::Numbers, "list", "Numbers", "list ordered steps"),
    (Add::Tags, "tag", "Tags", "label topic"),
    (Add::Today, "calendar", "Today's date", "day now"),
    (Add::Page, "page", "Page in this one", "sub new"),
    (Add::Picture, "picture", "Picture", "image photo"),
    (Add::Drawing, "pen", "Drawing", "pen ink sketch"),
    (Add::Callout, "callout", "Callout", "note tip notice"),
    (Add::Quote, "feather", "Quote", "said"),
    (Add::Code, "terminal", "Code", "program"),
    (Add::Line, "minus", "Line", "rule divider"),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Offer {
    Add(Add),
    Page(String),
    NewPage(String),
}

pub struct Offered {
    pub offer: Offer,
    // One of ours, or an emoji.
    pub sign: Result<&'static str, String>,
    pub name: String,
}

pub struct List {
    // Where its sign is in the words, and how long all of it is.
    pub begins: usize,
    pub ends: usize,
    pub all: Vec<Offered>,
}

fn adds(typed: &str) -> Vec<Offered> {
    let typed = typed.trim().to_lowercase();
    let mut found: Vec<(u8, usize)> = Vec::new();
    for (nth, (_, _, name, words)) in ADDS.iter().enumerate() {
        // Its name counts more than what else it could be called.
        let how = fits(&name.to_lowercase(), &typed);
        let other = words.split(' ').any(|word| word.starts_with(&typed)).then_some(1);
        if let Some(how) = how.into_iter().chain(other).min() {
            found.push((how, nth));
        }
    }
    found.sort_by_key(|(how, nth)| (*how, *nth));
    found.into_iter().take(MOST).map(|(_, nth)| Offered { offer: Offer::Add(ADDS[nth].0), sign: Ok(ADDS[nth].1), name: ADDS[nth].2.into() }).collect()
}

fn pages(shelf: &Shelf, typed: &str) -> Vec<Offered> {
    let mut all: Vec<Offered> = (shelf.named(typed, MOST).into_iter())
        .map(|line| Offered { offer: Offer::Page(line.id.clone()), sign: line.icon.clone().map_or(Ok("page"), Err), name: Shelf::name(line) })
        .collect();
    let typed = super::page_name(typed);
    let is_there = all.iter().any(|one| one.name.to_lowercase() == typed.to_lowercase());
    if !typed.is_empty() && !is_there {
        all.push(Offered { name: format!("New page \u{201C}{typed}\u{201D}"), offer: Offer::NewPage(typed), sign: Ok("plus") });
    }
    all
}

impl Notebook {
    pub(super) fn look_for_lists(&mut self, cx: &mut Context<Self>) {
        let (text, caret) = {
            let field = self.field.read(cx);
            (field.text().to_owned(), field.caret())
        };
        let is_code = matches!(self.here.kind, Kind::Code(_));
        let asks = |sign: &'static str| (!is_code).then(|| asks_behind(&text, caret, sign)).flatten();
        let new = match (asks("[["), asks("/")) {
            (Some((begins, typed)), _) => Some(List { begins, ends: caret, all: pages(&self.shelf, typed) }),
            // A slash with a space behind the word is only a slash.
            (None, Some((begins, typed))) if !typed.contains("  ") => Some(List { begins, ends: caret, all: adds(typed) }),
            _ => None,
        };
        if new.is_none() {
            self.hushed = None;
        }
        let new = new.filter(|list| !list.all.is_empty() && self.hushed != Some(list.begins));
        let is_same = matches!((&self.list, &new), (Some(old), Some(new)) if old.begins == new.begins && old.all.iter().map(|one| &one.offer).eq(new.all.iter().map(|one| &one.offer)));
        if !is_same {
            self.list_nth = 0;
        }
        self.list = new;
    }

    pub(super) fn press_in_list(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let many = self.list.as_ref().map_or(0, |list| list.all.len());
        match key {
            "down" => self.list_nth = (self.list_nth + 1) % many.max(1),
            "up" => self.list_nth = (self.list_nth + many.max(1) - 1) % many.max(1),
            "enter" | "tab" => self.take_offer(self.list_nth, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn take_offer(&mut self, nth: usize, cx: &mut Context<Self>) {
        let (Some(mut list), Types::Block(key)) = (self.list.take(), self.types) else { return };
        if nth >= list.all.len() {
            return;
        }
        let range = list.begins..list.ends;
        let instead = |book: &mut Notebook, words: String, cx: &mut Context<Self>| book.field.update(cx, |field, cx| field.say(range.clone(), &words, cx));
        match list.all.swap_remove(nth).offer {
            Offer::Page(id) => {
                let Some(line) = self.shelf.page(&id) else { return };
                let own = line.path.last().cloned().unwrap_or_default();
                // Where two are called the same, the names above it say which.
                let is_it = self.shelf.find(&own).is_some_and(|found| found.id == id);
                let link = if is_it { own } else { line.path.join("/") };
                instead(self, format!("[[{link}]]"), cx);
            }
            Offer::NewPage(name) => {
                instead(self, format!("[[{name}]]"), cx);
                // Beside this one.
                let above = self.paper.as_ref().and_then(|paper| {
                    let path = &paper.page.path;
                    let line = self.shelf.lines.iter().find(|line| path.len() > 1 && line.path == path[..path.len() - 1])?;
                    Some(line.id.clone())
                });
                let at = Spot { page: above, order: Order::Last };
                cx.emit(Tells::Write(vec![Write::Note(Note::NewPage { at, name })], Then::Nothing));
            }
            Offer::Add(add) => {
                instead(self, String::new(), cx);
                // The field says so only after this, and here it is needed at once.
                self.here.words = self.field.read(cx).text().to_owned();
                self.say_here();
                self.add(key, add, cx);
            }
        }
        cx.notify();
    }

    fn add(&mut self, key: u32, add: Add, cx: &mut Context<Self>) {
        let caret = self.field.read(cx).caret();
        let words = self.here.words.clone();
        let turns = |kind: Kind| Written::new(kind, words.clone());
        match add {
            Add::Heading => self.turn(turns(Kind::Title(1)), caret, cx),
            Add::Small => self.turn(turns(Kind::Title(2)), caret, cx),
            Add::Task => self.turn(turns(Kind::Task(false)), caret, cx),
            Add::Dots => self.turn(turns(Kind::Dot), caret, cx),
            Add::Numbers => self.turn(turns(Kind::Number(1)), caret, cx),
            Add::Callout => self.turn(turns(Kind::Callout("note".into())), caret, cx),
            Add::Quote => self.turn(turns(Kind::Quote), caret, cx),
            Add::Code => self.turn(turns(Kind::Code(String::new())), caret, cx),
            Add::Tags => self.add_tag(cx),
            Add::Today => {
                let day = super::shelf::says_day(Zoned::now().date());
                self.field.update(cx, |field, cx| {
                    let at = field.caret();
                    field.say(at..at, &day, cx);
                });
            }
            Add::Drawing => self.start_drawing(cx),
            Add::Picture => {
                self.stop_typing(cx);
                cx.emit(Tells::Picture(For::Page(Some(key))));
            }
            Add::Page => {
                let inside = self.paper.as_ref().map(|paper| paper.id.clone());
                self.stop_typing(cx);
                self.keep(cx);
                self.new_page(inside.as_deref(), "", true, cx);
            }
            Add::Line | Add::Table => {
                let text = if add == Add::Line { "---".to_owned() } else { Table::empty(3, 3).text() };
                let Some(paper) = &mut self.paper else { return };
                self.types = Types::Nothing;
                if words.is_empty() {
                    paper.say(key, text);
                } else {
                    let (at, piece) = (paper.at(key).map_or(usize::MAX, |at| at + 1), paper.fresh(text));
                    paper.put(at, piece);
                }
                // With a line to go on with under it.
                let at = paper.at(key).unwrap_or(0) + if words.is_empty() { 1 } else { 2 };
                if at >= paper.pieces.len() {
                    let piece = paper.fresh("");
                    paper.put(at, piece);
                }
                if add == Add::Line
                    && let Some(next) = paper.pieces.get(at).map(|piece| piece.key)
                {
                    self.type_in(next, super::Caret::At(0), cx);
                }
                self.changed(cx);
            }
        }
    }
}

// What a page can have beside its name.
pub const ICONS: [&str; 80] = [
    "📄", "📝", "📚", "📖", "🗓️", "📌", "⭐", "❤️", "🔥", "✨", "🌿", "🌱", "🌻", "🌸", "🍀", "🌲", "🍁", "🌊", "⛰️", "🌙", "☀️", "⛅", "❄️", "🌈", "🏡", "🧱", "🛋️", "🛏️", "🔑", "🧹",
    "🍲", "🥕", "🍎", "🍞", "🍰", "☕", "🍵", "🧂", "👥", "🙂", "🐈", "🐕", "🐦", "🐟", "🦊", "🐻", "🎁", "🎂", "🎉", "🎮", "🎲", "🧩", "🎨", "🖍️", "📷", "🎬", "🎵", "🎸", "🎧", "💡", "🔧", "🧵", "💻",
    "🚲", "🚗", "🚆", "✈️", "🧳", "🗺️", "🏕️", "💪", "🏃", "⚽", "🩺", "💊", "💰", "🧾", "🛒", "✅", "🎯",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_behind_a_slash_finds_the_block() {
        let first = |typed: &str| adds(typed).into_iter().map(|one| one.name).collect::<Vec<_>>();
        assert_eq!(first("ta")[..2], ["Table", "Task"]);
        assert!(first("ta").contains(&"Tags".into()) && first("ta").contains(&"Today's date".into()));
        assert_eq!(first("todo")[0], "Task");
        assert_eq!(first("").len(), MOST);
        assert!(first("qqq").is_empty());
    }
}
