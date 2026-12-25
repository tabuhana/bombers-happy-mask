// Takes the keys for a line of words, or for many. Whoever has it draws the words, so they can be typed right on a turned picture.
// Many lines are drawn in area.rs.
// The shape of it follows GPUI's own example, examples/input.rs (Apache-2.0).

use std::ops::Range;
use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, ClipboardItem, Context, Div, ElementInputHandler, Entity, EntityInputHandler, EventEmitter, FocusHandle, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, Pixels, Point, Render, Rgba, Styled, UTF16Selection, Window, actions, canvas, div, prelude::FluentBuilder, px,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::area::Laid;
use crate::look::{colours, row, words};

actions!(field, [Backspace, Delete, Left, Right, SelectLeft, SelectRight, SelectAll, Start, End, SelectStart, SelectEnd, Paste, Cut, Copy, WordLeft, WordRight, SelectWordLeft,
    SelectWordRight, BackspaceWord, DeleteWord, Up, Down, SelectUp, SelectDown, Enter, NewLine, Undo, Redo]);

// Letters typed closer together than this are taken back together.
const IN_ONE_GO: Duration = Duration::from_millis(900);
const MOST_UNDOS: usize = 200;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Line,
    Many,
    // One piece of a page. What goes past its ends is for the page to do.
    Block,
}

// What a block asks of its page.
#[derive(Clone, Debug, PartialEq)]
pub enum Wants {
    // Enter: what is behind the caret goes on in a block of its own.
    Break,
    // Backspace at its beginning, delete at its end.
    JoinBefore,
    JoinAfter,
    // The caret goes on to the one above or below, that far across.
    Above(f32),
    Below(f32),
    // Many lines from the clipboard, which a page makes blocks of.
    Many(String),
}

struct Was {
    text: String,
    selected: Range<usize>,
}

pub struct Field {
    pub focus: FocusHandle,
    pub(crate) text: String,
    longest: usize,
    kind: Kind,
    // Whoever has it makes blocks of many lines.
    pub splits: bool,
    // Never on the clipboard.
    is_secret: bool,
    selected: Range<usize>,
    backwards: bool,
    // What an input method is still putting together.
    marked: Option<Range<usize>>,
    before: Vec<Was>,
    after: Vec<Was>,
    typed: Option<Instant>,
    // Where its lines were drawn, for many of them.
    pub(crate) laid: Option<Laid>,
    // How far across the caret wants to be, while it goes up and down.
    across: Option<f32>,
    // The mouse is still picking letters.
    pub(crate) held: bool,
}

impl EventEmitter<Wants> for Field {}

// One line of it, as wide as there is room for. The hint is there until something is typed.
pub fn line(field: &Entity<Field>, hint: Option<&'static str>, size: f32, soft: Rgba, caret: Option<Rgba>, cx: &App) -> Div {
    let search = field.read(cx);
    let (text, chosen) = (search.text().to_owned(), search.selected());
    let part = |range: Range<usize>| words(text[range].to_owned(), size).flex_none().whitespace_nowrap();
    row()
        .relative()
        .flex_1()
        .h_full()
        .overflow_hidden()
        .child(part(0..chosen.start))
        .when(!chosen.is_empty(), |line| line.child(part(chosen.clone()).bg(colours().selected)))
        .child(div().w(px(1.5)).h(px(19.0 * size)).flex_none().when_some(caret, |line, caret| line.bg(caret)))
        .child(part(chosen.end..text.len()))
        .children(hint.filter(|_| text.is_empty()).map(|hint| words(hint, size).text_color(soft)))
        .child(div().absolute().inset_0().child(field.clone()))
}

pub fn bind(cx: &mut App) {
    let on = Some("Field");
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, on),
        KeyBinding::new("delete", Delete, on),
        KeyBinding::new("left", Left, on),
        KeyBinding::new("right", Right, on),
        KeyBinding::new("shift-left", SelectLeft, on),
        KeyBinding::new("shift-right", SelectRight, on),
        KeyBinding::new("home", Start, on),
        KeyBinding::new("end", End, on),
        KeyBinding::new("shift-home", SelectStart, on),
        KeyBinding::new("shift-end", SelectEnd, on),
        KeyBinding::new("ctrl-a", SelectAll, on),
        KeyBinding::new("ctrl-v", Paste, on),
        KeyBinding::new("ctrl-c", Copy, on),
        KeyBinding::new("ctrl-x", Cut, on),
        KeyBinding::new("ctrl-left", WordLeft, on),
        KeyBinding::new("ctrl-right", WordRight, on),
        KeyBinding::new("ctrl-shift-left", SelectWordLeft, on),
        KeyBinding::new("ctrl-shift-right", SelectWordRight, on),
        KeyBinding::new("ctrl-backspace", BackspaceWord, on),
        KeyBinding::new("ctrl-delete", DeleteWord, on),
        KeyBinding::new("up", Up, on),
        KeyBinding::new("down", Down, on),
        KeyBinding::new("shift-up", SelectUp, on),
        KeyBinding::new("shift-down", SelectDown, on),
        KeyBinding::new("enter", Enter, on),
        KeyBinding::new("shift-enter", NewLine, on),
        KeyBinding::new("ctrl-z", Undo, on),
        KeyBinding::new("ctrl-y", Redo, on),
        KeyBinding::new("ctrl-shift-z", Redo, on),
    ]);
}

impl Field {
    pub fn new(longest: usize, cx: &mut Context<Field>) -> Field {
        Field {
            focus: cx.focus_handle(),
            text: String::new(),
            longest,
            kind: Kind::Line,
            splits: false,
            is_secret: false,
            selected: 0..0,
            backwards: false,
            marked: None,
            before: Vec::new(),
            after: Vec::new(),
            typed: None,
            laid: None,
            across: None,
            held: false,
        }
    }

    // Enter begins a new line in it.
    pub fn many(longest: usize, cx: &mut Context<Field>) -> Field {
        Field { kind: Kind::Many, ..Field::new(longest, cx) }
    }

    pub fn block(longest: usize, cx: &mut Context<Field>) -> Field {
        Field { kind: Kind::Block, ..Field::new(longest, cx) }
    }

    pub fn secret(longest: usize, cx: &mut Context<Field>) -> Field {
        Field { is_secret: true, ..Field::new(longest, cx) }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    // Starts on other words, with the caret behind them.
    pub fn start_on(&mut self, text: &str) {
        self.text = text.into();
        self.selected = self.text.len()..self.text.len();
        self.backwards = false;
        self.marked = None;
        self.before.clear();
        self.after.clear();
        self.typed = None;
        self.across = None;
    }

    // Other words in place of a part of it, as if they were typed.
    pub fn say(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        self.remember(false);
        self.selected = range;
        self.marked = None;
        self.put(None, text);
        cx.notify();
    }

    // Without a word to anybody: whoever starts it on other words draws it anew anyway.
    pub fn set_caret(&mut self, at: usize) {
        (self.selected, self.backwards, self.across) = (at..at, false, None);
    }

    pub fn pick(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        (self.selected, self.backwards, self.across) = (range, false, None);
        cx.notify();
    }

    pub fn selected(&self) -> Range<usize> {
        self.selected.clone()
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    // Every place the caret can be.
    pub fn stops(&self) -> impl Iterator<Item = usize> {
        self.text.grapheme_indices(true).map(|(at, _)| at).chain([self.text.len()])
    }

    // The mouse pressed there.
    pub fn press(&mut self, at: usize, further: bool, twice: bool, window: &mut Window, cx: &mut Context<Self>) {
        if twice {
            self.select_all(&SelectAll, window, cx);
        } else if further {
            self.select_to(at, window, cx);
        } else {
            self.move_to(at, window, cx);
        }
    }

    // Twice picks the word, three times the line.
    pub(crate) fn press_in_many(&mut self, at: usize, further: bool, times: usize, window: &mut Window, cx: &mut Context<Self>) {
        let range = match times {
            2 => {
                let word = self.text.split_word_bound_indices().find(|(start, word)| (*start..=start + word.len()).contains(&at));
                word.map_or(at..at, |(start, word)| start..start + word.len())
            }
            3.. => self.line_at(at),
            _ if further => return self.select_to(at, window, cx),
            _ => return self.move_to(at, window, cx),
        };
        self.move_to(range.start, window, cx);
        self.select_to(range.end, window, cx);
    }

    pub fn drag(&mut self, at: usize, cx: &mut Context<Self>) {
        self.reach(at);
        cx.notify();
    }

    pub fn caret(&self) -> usize {
        if self.backwards { self.selected.start } else { self.selected.end }
    }

    fn move_to(&mut self, at: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected = at..at;
        self.backwards = false;
        self.across = None;
        self.typed = None;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn reach(&mut self, at: usize) {
        let anchor = if self.backwards { self.selected.end } else { self.selected.start };
        self.backwards = at < anchor;
        self.selected = at.min(anchor)..at.max(anchor);
    }

    fn select_to(&mut self, at: usize, window: &Window, cx: &mut Context<Self>) {
        self.reach(at);
        self.across = None;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn before(&self, at: usize) -> usize {
        self.text.grapheme_indices(true).rev().find_map(|(start, _)| (start < at).then_some(start)).unwrap_or(0)
    }

    fn after(&self, at: usize) -> usize {
        self.text.grapheme_indices(true).find_map(|(start, _)| (start > at).then_some(start)).unwrap_or(self.text.len())
    }

    // The beginning of the word before, or of the next one.
    fn word_before(&self, at: usize) -> usize {
        self.text.unicode_word_indices().rev().find_map(|(start, _)| (start < at).then_some(start)).unwrap_or(0)
    }

    fn word_after(&self, at: usize) -> usize {
        self.text.unicode_word_indices().find_map(|(start, _)| (start > at).then_some(start)).unwrap_or(self.text.len())
    }

    // The beginning and the end of the line it is on, as it is drawn.
    fn line_at(&self, at: usize) -> Range<usize> {
        if self.kind == Kind::Line {
            return 0..self.text.len();
        }
        if let Some(line) = self.laid.as_ref().and_then(|laid| laid.line_of(at)) {
            return line;
        }
        let start = self.text[..at].rfind('\n').map_or(0, |end| end + 1);
        start..self.text[at..].find('\n').map_or(self.text.len(), |end| at + end)
    }

    // A line up or down. None when there is none.
    fn beside(&mut self, down: bool) -> Option<usize> {
        let at = self.caret();
        let laid = self.laid.as_ref()?;
        let (x, y) = laid.spot(at)?;
        let across = *self.across.get_or_insert(x);
        let y = if down { y + laid.high * 1.5 } else { y - laid.high * 0.5 };
        (y > 0.0 && y < laid.tall()).then(|| laid.nearest(across, y))
    }

    fn go_beside(&mut self, down: bool, further: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind == Kind::Line {
            return cx.propagate();
        }
        match self.beside(down) {
            Some(to) => {
                let across = self.across;
                if further { self.select_to(to, window, cx) } else { self.move_to(to, window, cx) }
                self.across = across;
            }
            None if self.kind == Kind::Block && !further => {
                let across = self.across.unwrap_or(0.0);
                cx.emit(if down { Wants::Below(across) } else { Wants::Above(across) });
            }
            None => {
                let to = if down { self.text.len() } else { 0 };
                if further { self.select_to(to, window, cx) } else { self.move_to(to, window, cx) }
            }
        }
    }

    fn up(&mut self, _: &Up, window: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(false, false, window, cx);
    }

    fn down(&mut self, _: &Down, window: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(true, false, window, cx);
    }

    fn select_up(&mut self, _: &SelectUp, window: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(false, true, window, cx);
    }

    fn select_down(&mut self, _: &SelectDown, window: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(true, true, window, cx);
    }

    fn word_left(&mut self, _: &WordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.word_before(self.caret()), window, cx);
    }

    fn word_right(&mut self, _: &WordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.word_after(self.caret()), window, cx);
    }

    fn select_word_left(&mut self, _: &SelectWordLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.word_before(self.caret()), window, cx);
    }

    fn select_word_right(&mut self, _: &SelectWordRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.word_after(self.caret()), window, cx);
    }

    fn backspace_word(&mut self, _: &BackspaceWord, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.word_before(self.caret()), window, cx);
        }
        self.backspace(&Backspace, window, cx);
    }

    fn delete_word(&mut self, _: &DeleteWord, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.word_after(self.caret()), window, cx);
        }
        self.delete(&Delete, window, cx);
    }

    fn enter(&mut self, _: &Enter, window: &mut Window, cx: &mut Context<Self>) {
        match self.kind {
            Kind::Line => cx.propagate(),
            Kind::Many => self.new_line(&NewLine, window, cx),
            Kind::Block => cx.emit(Wants::Break),
        }
    }

    fn new_line(&mut self, _: &NewLine, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind == Kind::Line {
            return cx.propagate();
        }
        self.typed = None;
        self.replace_text_in_range(None, "\n", window, cx);
    }

    // Before the words change. What is typed in one go is one step.
    fn remember(&mut self, typed: bool) {
        if self.kind == Kind::Line {
            return;
        }
        let goes_on = typed && self.selected.is_empty() && self.typed.is_some_and(|last| last.elapsed() < IN_ONE_GO);
        self.typed = typed.then(Instant::now);
        self.after.clear();
        if !goes_on {
            self.before.push(Was { text: self.text.clone(), selected: self.selected.clone() });
            if self.before.len() > MOST_UNDOS {
                self.before.remove(0);
            }
        }
    }

    // Once there is nothing left to take back here, it is for whoever has it.
    fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(was) = (if forward { self.after.pop() } else { self.before.pop() }) else { return cx.propagate() };
        let now = Was { text: std::mem::replace(&mut self.text, was.text), selected: std::mem::replace(&mut self.selected, was.selected) };
        if forward { self.before.push(now) } else { self.after.push(now) }
        (self.backwards, self.marked, self.typed, self.across) = (false, None, None, None);
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn undo(&mut self, _: &Undo, window: &mut Window, cx: &mut Context<Self>) {
        self.step(false, window, cx);
    }

    fn redo(&mut self, _: &Redo, window: &mut Window, cx: &mut Context<Self>) {
        self.step(true, window, cx);
    }

    fn left(&mut self, _: &Left, window: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() { self.before(self.caret()) } else { self.selected.start };
        self.move_to(to, window, cx);
    }

    fn right(&mut self, _: &Right, window: &mut Window, cx: &mut Context<Self>) {
        let to = if self.selected.is_empty() { self.after(self.caret()) } else { self.selected.end };
        self.move_to(to, window, cx);
    }

    fn select_left(&mut self, _: &SelectLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.before(self.caret()), window, cx);
    }

    fn select_right(&mut self, _: &SelectRight, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.after(self.caret()), window, cx);
    }

    fn start(&mut self, _: &Start, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.line_at(self.caret()).start, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.line_at(self.caret()).end, window, cx);
    }

    fn select_start(&mut self, _: &SelectStart, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.line_at(self.caret()).start, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.line_at(self.caret()).end, window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.text.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind == Kind::Block && self.selected == (0..0) {
            return cx.emit(Wants::JoinBefore);
        }
        if self.selected.is_empty() {
            self.select_to(self.before(self.caret()), window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.kind == Kind::Block && self.selected == (self.text.len()..self.text.len()) {
            return cx.emit(Wants::JoinAfter);
        }
        if self.selected.is_empty() {
            self.select_to(self.after(self.caret()), window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let text = text.replace("\r\n", "\n");
            if self.splits && text.trim_end().contains('\n') {
                return cx.emit(Wants::Many(text));
            }
            self.typed = None;
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() && !self.is_secret {
            cx.write_to_clipboard(ClipboardItem::new_string(self.text[self.selected.clone()].to_string()));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_secret {
            return;
        }
        self.copy(&Copy, window, cx);
        self.replace_text_in_range(None, "", window, cx);
    }

    // Windows counts in its own letters.
    fn from_theirs(&self, at: usize) -> usize {
        let mut theirs = 0;
        for (start, letter) in self.text.char_indices() {
            if theirs >= at {
                return start;
            }
            theirs += letter.len_utf16();
        }
        self.text.len()
    }

    fn to_theirs(&self, at: usize) -> usize {
        self.text[..at].encode_utf16().count()
    }

    fn range_from(&self, range: &Range<usize>) -> Range<usize> {
        self.from_theirs(range.start)..self.from_theirs(range.end)
    }

    fn range_to(&self, range: &Range<usize>) -> Range<usize> {
        self.to_theirs(range.start)..self.to_theirs(range.end)
    }

    // Puts text in place of a range, as much of it as fits, and says where it is now.
    fn put(&mut self, range: Option<Range<usize>>, text: &str) -> Range<usize> {
        let range = range.map(|range| self.range_from(&range)).or(self.marked.take()).unwrap_or(self.selected.clone());
        let (left, right) = (&self.text[..range.start], &self.text[range.end..]);
        let room = self.longest.saturating_sub(left.chars().count() + right.chars().count());
        let text = text.replace("\r\n", "\n").replace(['\r', '\t'], " ");
        let text = if self.kind == Kind::Line { text.replace('\n', " ") } else { text };
        let text: String = text.chars().take(room).collect();
        let now = range.start..range.start + text.len();
        self.text = format!("{left}{text}{right}");
        self.selected = now.end..now.end;
        self.backwards = false;
        self.across = None;
        now
    }
}

impl EntityInputHandler for Field {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        real: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from(&range);
        real.replace(self.range_to(&range));
        Some(self.text[range].to_string())
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.range_to(&self.selected), reversed: self.backwards })
    }

    fn set_selected_text_range(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        self.selected = self.range_from(&range);
        self.backwards = false;
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.to_theirs(self.text.len()))
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to(range))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A word that is done, or something in place of what was picked, is a step of its own.
        let is_typed = text.chars().count() == 1 && !text.starts_with(char::is_whitespace);
        self.remember(is_typed);
        self.put(range, text);
        self.marked = None;
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.marked.is_none() {
            self.remember(false);
        }
        let now = self.put(range, text);
        if let Some(selected) = selected {
            let from = self.to_theirs(now.start);
            let within = self.range_from(&(from + selected.start..from + selected.end));
            self.selected = within.start.min(now.end)..within.end.min(now.end);
        }
        self.marked = (!now.is_empty()).then_some(now);
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    // It tells an input method where to put its list. For one line all of it will do.
    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let at = self.from_theirs(range.start);
        let spot = self.laid.as_ref().and_then(|laid| Some((laid.spot(at)?, laid.high)));
        Some(spot.map_or(bounds, |((x, y), high)| {
            Bounds::new(bounds.origin + gpui::point(px(x), px(y)), gpui::size(px(2.0), px(high)))
        }))
    }

    fn selection_bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range, bounds, window, cx).into_iter().collect()
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

impl Render for Field {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (field, focus) = (cx.entity(), self.focus.clone());
        div()
            .size_full()
            .key_context("Field")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::start))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_start))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::backspace_word))
            .on_action(cx.listener(Self::delete_word))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::new_line))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| window.handle_input(&focus, ElementInputHandler::new(bounds, field), cx),
                )
                .size_full(),
            )
    }
}
