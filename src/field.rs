// Takes the keys for a line of words. Whoever has it draws the words, so they can be typed right on a turned picture.
// The shape of it follows GPUI's own example, examples/input.rs (Apache-2.0).

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, ElementInputHandler, EntityInputHandler, FocusHandle, InteractiveElement, IntoElement, KeyBinding,
    ParentElement, Pixels, Point, Render, Styled, UTF16Selection, Window, actions, canvas, div,
};
use unicode_segmentation::UnicodeSegmentation;

actions!(field, [Backspace, Delete, Left, Right, SelectLeft, SelectRight, SelectAll, Start, End, SelectStart, SelectEnd, Paste, Cut, Copy]);

pub struct Field {
    pub focus: FocusHandle,
    text: String,
    longest: usize,
    selected: Range<usize>,
    backwards: bool,
    // What an input method is still putting together.
    marked: Option<Range<usize>>,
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
    ]);
}

impl Field {
    pub fn new(longest: usize, cx: &mut Context<Field>) -> Field {
        Field { focus: cx.focus_handle(), text: String::new(), longest, selected: 0..0, backwards: false, marked: None }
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

    pub fn drag(&mut self, at: usize, cx: &mut Context<Self>) {
        self.reach(at);
        cx.notify();
    }

    fn caret(&self) -> usize {
        if self.backwards { self.selected.start } else { self.selected.end }
    }

    fn move_to(&mut self, at: usize, window: &Window, cx: &mut Context<Self>) {
        self.selected = at..at;
        self.backwards = false;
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
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn before(&self, at: usize) -> usize {
        self.text.grapheme_indices(true).rev().find_map(|(start, _)| (start < at).then_some(start)).unwrap_or(0)
    }

    fn after(&self, at: usize) -> usize {
        self.text.grapheme_indices(true).find_map(|(start, _)| (start > at).then_some(start)).unwrap_or(self.text.len())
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
        self.move_to(0, window, cx);
    }

    fn end(&mut self, _: &End, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.text.len(), window, cx);
    }

    fn select_start(&mut self, _: &SelectStart, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(0, window, cx);
    }

    fn select_end(&mut self, _: &SelectEnd, window: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.text.len(), window, cx);
    }

    fn select_all(&mut self, _: &SelectAll, window: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, window, cx);
        self.select_to(self.text.len(), window, cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.before(self.caret()), window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(self.after(self.caret()), window, cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.text[self.selected.clone()].to_string()));
        }
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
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
        let text: String = text.replace(['\r', '\n', '\t'], " ").chars().take(room).collect();
        let now = range.start..range.start + text.len();
        self.text = format!("{left}{text}{right}");
        self.selected = now.end..now.end;
        self.backwards = false;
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

    // The whole line will do: it tells an input method where to put its list.
    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(bounds)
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
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| window.handle_input(&focus, ElementInputHandler::new(bounds, field), cx),
                )
                .size_full(),
            )
    }
}
