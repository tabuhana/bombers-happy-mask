// A line to type in. The shape of it follows GPUI's own example, examples/input.rs (Apache-2.0).

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler, Entity, EntityInputHandler, FocusHandle,
    GlobalElementId, InspectorElementId, InteractiveElement, IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    PaintQuad, ParentElement, Pixels, Point, Render, ShapedLine, SharedString, Style, Styled, TextAlign, TextRun, UTF16Selection,
    UnderlineStyle, Window, actions, div, fill, point, px, relative, rgb, rgba, size,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::look::{ACCENT, BAR_INK_SOFT, FRAME_INK, FRAME_ROUND, em, ink};

actions!(field, [Backspace, Delete, Left, Right, SelectLeft, SelectRight, SelectAll, Start, End, SelectStart, SelectEnd, Paste, Cut, Copy]);

const GROUND: u32 = 0x100E13;
const SELECTED: u32 = 0xF2B36F55;
const HIGH: f32 = 26.0;

pub struct Field {
    pub focus: FocusHandle,
    text: SharedString,
    says: SharedString,
    longest: usize,
    selected: Range<usize>,
    backwards: bool,
    // What an input method is still putting together.
    marked: Option<Range<usize>>,
    line: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    selecting: bool,
    // How far a long line has moved along to keep the caret in sight.
    along: Pixels,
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
    pub fn new(says: &'static str, longest: usize, cx: &mut Context<Field>) -> Field {
        Field {
            focus: cx.focus_handle(),
            text: SharedString::default(),
            says: says.into(),
            longest,
            selected: 0..0,
            backwards: false,
            marked: None,
            line: None,
            bounds: None,
            selecting: false,
            along: px(0.0),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.text.as_ref() != text {
            self.text = SharedString::from(text.to_string());
            self.selected = self.text.len()..self.text.len();
            self.backwards = false;
            self.marked = None;
            self.along = px(0.0);
            cx.notify();
        }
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

    fn select_to(&mut self, at: usize, window: &Window, cx: &mut Context<Self>) {
        let anchor = if self.backwards { self.selected.end } else { self.selected.start };
        self.backwards = at < anchor;
        self.selected = at.min(anchor)..at.max(anchor);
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

    fn at_mouse(&self, at: Point<Pixels>) -> usize {
        match (&self.bounds, &self.line) {
            (Some(bounds), Some(line)) if !self.text.is_empty() => line.closest_index_for_x(at.x - bounds.left() + self.along),
            _ => 0,
        }
    }

    fn press(&mut self, press: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.clone().focus(window, cx);
        self.selecting = true;
        let at = self.at_mouse(press.position);
        if press.click_count == 2 {
            self.select_all(&SelectAll, window, cx);
        } else if press.modifiers.shift {
            self.select_to(at, window, cx);
        } else {
            self.move_to(at, window, cx);
        }
        cx.stop_propagation();
    }

    fn drag(&mut self, mouse: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.selecting && mouse.pressed_button == Some(MouseButton::Left) {
            self.select_to(self.at_mouse(mouse.position), window, cx);
        } else {
            self.selecting = false;
        }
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
        self.text = format!("{left}{text}{right}").into();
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

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from(&range);
        let line = self.line.as_ref()?;
        let x = |at| bounds.left() + line.x_for_index(at) - self.along;
        Some(Bounds::from_corners(point(x(range.start), bounds.top()), point(x(range.end), bounds.bottom())))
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

    fn character_index_for_point(&mut self, at: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.to_theirs(self.at_mouse(at)))
    }
}

struct Line(Entity<Field>);

struct Laid {
    line: ShapedLine,
    mark: PaintQuad,
    along: Pixels,
}

impl Element for Line {
    type RequestLayoutState = ();
    type PrepaintState = Laid;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Laid {
        let field = self.0.read(cx);
        let style = window.text_style();
        let (text, colour) =
            if field.text.is_empty() { (field.says.clone(), ink(BAR_INK_SOFT)) } else { (field.text.clone(), style.color) };
        let run = |len, underlined: bool| TextRun {
            len,
            font: style.font(),
            color: colour,
            background_color: None,
            underline: underlined.then_some(UnderlineStyle { color: Some(colour), thickness: px(1.0), wavy: false }),
            strikethrough: None,
        };
        let runs: Vec<TextRun> = match &field.marked {
            Some(marked) => {
                [run(marked.start, false), run(marked.len(), true), run(text.len() - marked.end, false)].into_iter().filter(|run| run.len > 0).collect()
            }
            None => vec![run(text.len(), false)],
        };
        let line = window.text_system().shape_line(text, style.font_size.to_pixels(window.rem_size()), &runs, None);
        let caret = line.x_for_index(field.caret());
        let along = field.along.min(caret).max(caret + px(2.0) - bounds.size.width).max(px(0.0));
        let x = |at: Pixels| bounds.left() + at - along;
        let mark = if field.selected.is_empty() {
            fill(Bounds::new(point(x(caret), bounds.top()), size(px(1.5), bounds.size.height)), rgb(ACCENT))
        } else {
            let (from, to) = (line.x_for_index(field.selected.start), line.x_for_index(field.selected.end));
            fill(Bounds::from_corners(point(x(from), bounds.top()), point(x(to), bounds.bottom())), rgba(SELECTED))
        };
        Laid { line, mark, along }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        laid: &mut Laid,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.0.read(cx).focus.clone();
        window.handle_input(&focus, ElementInputHandler::new(bounds, self.0.clone()), cx);
        let from = point(bounds.left() - laid.along, bounds.top());
        let is_in_use = focus.is_focused(window);
        if is_in_use {
            window.paint_quad(laid.mark.clone());
        }
        let _ = laid.line.paint(from, window.line_height(), TextAlign::Left, None, window, cx);
        let (line, along) = (laid.line.clone(), laid.along);
        self.0.update(cx, |field, _| {
            field.line = Some(line);
            field.bounds = Some(bounds);
            field.along = along;
        });
    }
}

impl Render for Field {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let in_use = self.focus.is_focused(window);
        div()
            .flex()
            .items_center()
            .key_context("Field")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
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
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_move(cx.listener(Self::drag))
            .w_full()
            .h(px(HIGH))
            .px(em(0.55))
            .rounded(px(FRAME_ROUND - 3.0))
            .border_1()
            .border_color(if in_use { rgb(ACCENT) } else { rgb(GROUND) })
            .bg(rgb(GROUND))
            .text_color(ink(FRAME_INK))
            .text_size(em(0.86))
            .line_height(px(17.0))
            .child(div().flex_1().min_w_0().overflow_hidden().child(Line(cx.entity())))
    }
}
