// The list of keys: what each one does, doing it right from there, and giving it another key. It comes down from under the bar.
// Which keys there are, and which can't be had, only the brain knows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use bombers_shared::{Ask, Do, Key, Wrong, find};
use gpui::KeyDownEvent;

use super::*;
use crate::brain::written;
use crate::field::Field;

const WIDE: f32 = 520.0;
const HEAD: f32 = 50.0;
const FOOT: f32 = 50.0;
const LINE: f32 = 38.0;
const AIR: f32 = 8.0;
const CAP: f32 = 24.0;
const SLIDES: Duration = Duration::from_millis(340);
const LONGEST: usize = 60;
// Of what has no key.
const MOST_FOUND: usize = 12;
const NOT_ON: &str = "Bombers isn’t on, so the keys stay as they are";

// What can be pressed, for the self-check. The number is the line's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Spot {
    Line(usize),
    Key(usize),
    Back(usize),
    AllBack,
    Take,
    Leave,
}

struct Line {
    what: Do,
    name: String,
    key: Option<Key>,
    first: Option<Key>,
}

enum Change {
    // Until the new key is pressed. The last one that was can't be had, and why.
    Waits { what: Do, trouble: Option<String> },
    // Something else has it. The user says whether it goes.
    Taken { what: Do, key: Key, has: Do, is_first: bool },
}

impl Change {
    fn of(&self) -> &Do {
        match self {
            Change::Waits { what, .. } | Change::Taken { what, .. } => what,
        }
    }
}

pub(super) struct Keys {
    pub(super) out: Fade,
    search: Entity<Field>,
    typed: String,
    nth: usize,
    change: Option<Change>,
    scroll: ScrollHandle,
    spots: Rc<RefCell<HashMap<Spot, Rect>>>,
}

impl Keys {
    pub(super) fn new(cx: &mut Context<Desk>) -> Keys {
        let search = cx.new(|cx| Field::new(LONGEST, cx));
        cx.observe(&search, |desk, search, cx| {
            let typed = search.read(cx).text();
            if desk.keys.typed != typed {
                desk.keys.typed = typed.into();
                desk.pick_line(0);
            }
            cx.notify();
        })
        .detach();
        Keys {
            out: Fade::still(false, SLIDES),
            search,
            typed: String::new(),
            nth: 0,
            change: None,
            scroll: ScrollHandle::new(),
            spots: Rc::default(),
        }
    }

    // While it waits for a key, or an answer, nothing is typed in the search.
    pub(super) fn focus(&self, cx: &App) -> Option<FocusHandle> {
        (self.out.on && self.change.is_none()).then(|| self.search.read(cx).focus.clone())
    }

    fn mark(&self, spot: Spot) -> impl IntoElement + use<> {
        let spots = self.spots.clone();
        canvas(
            move |bounds, _, _| {
                let ((x, y), size) = (inside(bounds.origin), bounds.size);
                spots.borrow_mut().insert(spot, Rect { x, y, w: size.width.into(), h: size.height.into() });
            },
            |_, _, _, _| (),
        )
        .absolute()
        .inset_0()
    }
}

// Alt, Shift and Left, each on a cap of its own.
fn caps(key: &Key) -> Vec<String> {
    let shown = key.shown();
    let (mut caps, mut rest) = (Vec::new(), shown.as_str());
    for held in ["Ctrl", "Alt", "Shift"] {
        if let Some(after) = rest.strip_prefix(held).and_then(|after| after.strip_prefix('+')) {
            caps.push(held.into());
            rest = after;
        }
    }
    caps.push(rest.into());
    caps
}

fn cap(says: String) -> Div {
    row()
        .justify_center()
        .h(px(CAP))
        .min_w(px(CAP))
        .px(px(7.0))
        .rounded(corners(border() + 6.0))
        .border_1()
        .border_color(edge(false))
        .bg(colours().well)
        .child(strong(says, 0.8))
}

fn button(id: &'static str, says: &'static str) -> Stateful<Div> {
    row()
        .id(id)
        .relative()
        .justify_center()
        .h(px(30.0))
        .px(px(12.0))
        .flex_none()
        .rounded(corners(border() + 4.0))
        .border_1()
        .border_color(edge(false))
        .bg(colours().well)
        .hover(|key| key.border_color(edge(true)))
        .child(strong(says, 0.86))
}

impl Desk {
    pub(super) fn show_keys(&mut self, on: bool, cx: &mut Context<Self>) {
        if on && !self.keys.out.on {
            self.keys.search.update(cx, |search, cx| {
                search.start_on("");
                cx.notify();
            });
            self.keys.typed.clear();
            self.pick_line(0);
        }
        self.keys.change = None;
        self.keys.out.go(on);
        cx.notify();
    }

    fn pick_line(&mut self, nth: usize) {
        self.keys.nth = nth;
        self.keys.scroll.scroll_to_item(nth);
    }

    // Every key, and what came with a key and has none now, in the order of the brain's list.
    fn all_lines(&self) -> Vec<Line> {
        let state = &self.brain.state;
        let (now, first) = (&state.chosen.keys, &state.chosen.first_keys);
        let lost = first.values().filter(|what| !now.values().any(|has| has == *what)).map(|what| (None, what));
        let lines = now.iter().map(|(key, what)| (Some(key), what)).chain(lost).map(|(key, what)| Line {
            what: what.clone(),
            name: what.shown(&state.list),
            key: key.cloned(),
            first: first.iter().find(|(_, does)| *does == what).map(|(key, _)| key.clone()),
        });
        let mut lines: Vec<Line> = lines.collect();
        let place = |line: &Line| state.list.iter().position(|thing| thing.id == line.what.id).unwrap_or(usize::MAX);
        lines.sort_by(|a, b| (place(a), &a.name, &a.key).cmp(&(place(b), &b.name, &b.key)));
        lines
    }

    // Those with every word that was typed, in the name, the key, or what else it can be found by.
    fn lines(&self) -> Vec<Line> {
        let typed = self.keys.typed.to_lowercase();
        let list = &self.brain.state.list;
        let mut lines = self.all_lines();
        lines.retain(|line| {
            let more = list.iter().find(|thing| thing.id == line.what.id).map_or("", |thing| thing.words.as_str());
            let key = line.key.as_ref().map(Key::shown).unwrap_or_default();
            let all = format!("{} {key} {} {more}", line.name, key.replace('+', " ")).to_lowercase();
            typed.split_whitespace().all(|word| all.contains(word))
        });
        // What has no key can be done from here too, and be given one.
        if !typed.trim().is_empty() {
            let mut found: Vec<Do> = Vec::new();
            for one in find(list, &typed) {
                let what = one.does();
                let is_there = |what: &Do| found.contains(what) || lines.iter().any(|line| line.what == *what);
                if is_there(&what) {
                    continue;
                }
                match what.check(list) {
                    Ok(_) => found.push(what),
                    // It can't be done without saying which, so each of them is there.
                    Err(Wrong::Unfinished(_)) => {
                        let each = one.thing.choices().iter().map(|choice| what.clone().with(&choice.id));
                        let each: Vec<Do> = each.filter(|what| !is_there(what)).collect();
                        found.extend(each);
                    }
                    Err(_) => {}
                }
            }
            lines.extend(found.into_iter().take(MOST_FOUND).map(|what| Line { name: what.shown(list), what, key: None, first: None }));
        }
        lines
    }

    fn is_changed(&self, line: &Line) -> bool {
        // An older copy doesn't know the first ones.
        !self.brain.state.chosen.first_keys.is_empty() && line.key != line.first
    }

    // It has every key while it is out. What isn't taken here is typed in the search.
    pub(super) fn press_in_keys(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = press.keystroke.key.as_str();
        let is_bare = !press.keystroke.modifiers.modified();
        match self.keys.change.take() {
            Some(Change::Waits { what, trouble }) => {
                cx.stop_propagation();
                cx.notify();
                if press.is_held {
                    self.keys.change = Some(Change::Waits { what, trouble });
                } else if !(is_bare && key == "escape") {
                    let new = written(&press.keystroke).ok_or_else(|| "The Windows key belongs to Windows".into()).and_then(|key| key.parse());
                    match new {
                        Ok(key) => self.give(what, key, false, cx),
                        Err(why) => self.keys.change = Some(Change::Waits { what, trouble: Some(why) }),
                    }
                }
            }
            Some(taken) => {
                cx.stop_propagation();
                cx.notify();
                match key {
                    "enter" if is_bare && !press.is_held => self.take_it(taken),
                    "escape" => {}
                    _ => self.keys.change = Some(taken),
                }
            }
            None => self.press_in_list(press, is_bare, cx),
        }
    }

    fn press_in_list(&mut self, press: &KeyDownEvent, is_bare: bool, cx: &mut Context<Self>) {
        if let Some(what) = self.brain.does(&press.keystroke).cloned() {
            cx.stop_propagation();
            if !press.is_held {
                self.do_from_keys(what, cx);
            }
            return;
        }
        if !is_bare {
            return;
        }
        let many = self.lines().len();
        match press.keystroke.key.as_str() {
            "up" => self.pick_line((self.keys.nth + many.max(1) - 1) % many.max(1)),
            "down" => self.pick_line((self.keys.nth + 1) % many.max(1)),
            "enter" if press.is_held => {}
            "enter" => {
                if let Some(line) = self.lines().into_iter().nth(self.keys.nth) {
                    self.do_from_keys(line.what, cx);
                }
            }
            "tab" => self.wait_for_key(self.keys.nth, cx),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    // Its own key only puts the list away.
    fn do_from_keys(&mut self, what: Do, cx: &mut Context<Self>) {
        self.show_keys(false, cx);
        if what.id != "keys" {
            self.press_for(what, cx);
        }
    }

    fn wait_for_key(&mut self, nth: usize, cx: &mut Context<Self>) {
        if !self.brain.is_here {
            self.say(NOT_ON);
        } else if let Some(line) = self.lines().into_iter().nth(nth) {
            self.pick_line(nth);
            self.keys.change = Some(Change::Waits { what: line.what, trouble: None });
        }
        cx.notify();
    }

    // Nothing changes yet when something else has it.
    fn give(&mut self, what: Do, key: Key, is_first: bool, cx: &mut Context<Self>) {
        cx.notify();
        match self.brain.state.chosen.keys.get(&key).cloned() {
            Some(has) if has == what => {}
            Some(has) => self.keys.change = Some(Change::Taken { what, key, has, is_first }),
            None => self.ask_for(what, key, is_first, None),
        }
    }

    fn take_it(&mut self, taken: Change) {
        if let Change::Taken { what, key, has, is_first } = taken {
            self.ask_for(what, key, is_first, Some(has));
        }
    }

    fn ask_for(&mut self, what: Do, key: Key, is_first: bool, from: Option<Do>) {
        self.ask_brain(|n| if is_first { Ask::FirstKey { n, what, from } } else { Ask::Key { n, what, key: Some(key), from } });
    }

    fn ask_brain(&mut self, ask: impl FnOnce(u64) -> Ask) {
        if !self.brain.ask(ask) {
            self.say(NOT_ON);
        }
    }

    fn put_back(&mut self, nth: usize, cx: &mut Context<Self>) {
        let Some(line) = self.lines().into_iter().nth(nth) else { return };
        self.pick_line(nth);
        self.keys.change = None;
        match line.first {
            Some(key) => self.give(line.what, key, true, cx),
            // It came without one.
            None => self.ask_brain(|n| Ask::FirstKey { n, what: line.what, from: None }),
        }
        cx.notify();
    }

    fn put_all_back(&mut self, cx: &mut Context<Self>) {
        self.keys.change = None;
        self.ask_brain(|n| Ask::FirstKeys { n });
        cx.notify();
    }

    // Escape stops what is being changed, and then puts the list away.
    pub(super) fn let_go_of_keys(&mut self, cx: &mut Context<Self>) {
        if self.keys.change.take().is_none() {
            self.show_keys(false, cx);
        }
        cx.notify();
    }

    // ---- drawing ----

    // As high as all of them need, so it stays that high while a search leaves fewer.
    fn keys_at(&self) -> Rect {
        let lines = self.all_lines();
        let foot = if lines.iter().any(|line| self.is_changed(line)) { FOOT } else { 0.0 };
        let (w, h) = self.space;
        let wide = WIDE.min(w - INSET * 2.0);
        let high = HEAD + LINE * lines.len() as f32 + AIR + foot + border() * 2.0;
        Rect { x: (w - wide) / 2.0, y: UNDER_BAR + INSET, w: wide, h: high.min(h - UNDER_BAR - INSET * 2.0) }
    }

    pub(super) fn draw_keys(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.keys.out.now();
        if out == 0.0 {
            return None;
        }
        self.keys.spots.borrow_mut().clear();
        let at = self.keys_at();
        let at = Rect { y: at.y - (at.y + at.h + SHADOW_REACHES) * (1.0 - out), ..at };
        let lines = self.lines();
        let is_any_changed = self.all_lines().iter().any(|line| self.is_changed(line));
        let list = column()
            .id("keys")
            .flex_1()
            .min_h_0()
            .px(px(AIR))
            .pb(px(AIR))
            .overflow_y_scroll()
            .track_scroll(&self.keys.scroll)
            .children(lines.iter().enumerate().map(|(nth, line)| self.draw_line(nth, line, cx)).collect::<Vec<_>>());
        let foot = is_any_changed.then(|| {
            row().h(px(FOOT)).flex_none().justify_end().px(px(AIR + 4.0)).border_t_1().border_color(edge(false)).child(
                button("all back", "Put all back")
                    .gap(px(7.0))
                    .child(icon("undo", 1.0, colours().ink))
                    .child(self.keys.mark(Spot::AllBack))
                    .on_click(cx.listener(|desk, _, _, cx| desk.put_all_back(cx))),
            )
        });
        let panel = at_rect(panel(), at)
            .occlude()
            .shadow(shadow())
            .text_color(colours().ink)
            .flex()
            .flex_col()
            .on_mouse_down_out(cx.listener(|desk, _, _, cx| desk.show_keys(false, cx)))
            .child(self.draw_search(cx))
            .child(list)
            .children(foot);
        // A press beside it only puts it away.
        let beside = div().id("beside the keys").absolute().inset_0().when(self.keys.out.on, |beside| beside.occlude());
        Some(div().absolute().inset_0().child(beside).child(panel).into_any_element())
    }

    fn draw_search(&self, cx: &App) -> Div {
        let search = self.keys.search.read(cx);
        let (text, chosen) = (search.text().to_owned(), search.selected());
        let part = |range: std::ops::Range<usize>| words(text[range].to_owned(), 1.0).flex_none().whitespace_nowrap();
        let caret = div().w(px(1.5)).h(px(19.0)).flex_none().when(self.keys.change.is_none(), |caret| caret.bg(colours().accent));
        let line = row()
            .relative()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .child(part(0..chosen.start))
            .when(!chosen.is_empty(), |line| line.child(part(chosen.clone()).bg(colours().selected)))
            .child(caret)
            .child(part(chosen.end..text.len()))
            .when(text.is_empty(), |line| line.child(words("Search the keys", 1.0).text_color(colours().ink_soft)))
            .child(div().absolute().inset_0().child(self.keys.search.clone()));
        row().h(px(HEAD)).flex_none().px(px(AIR + 10.0)).gap(px(11.0)).child(icon("search", 1.2, colours().ink)).child(line)
    }

    fn draw_line(&self, nth: usize, line: &Line, cx: &mut Context<Self>) -> AnyElement {
        let change = self.keys.change.as_ref().filter(|change| *change.of() == line.what);
        let does = line.what.clone();
        let first = row().h(px(LINE)).w_full().flex_none().gap(px(8.0)).pl(px(10.0)).pr(px(6.0)).child(one_line(words(line.name.clone(), 0.98)).flex_1());
        let first = match change {
            Some(Change::Waits { trouble, .. }) => {
                let says = trouble.clone().unwrap_or_else(|| "Press the new key".into());
                first.child(cap(says).flex_none().border_color(colours().accent))
            }
            _ => first.children(self.is_changed(line).then(|| self.draw_put_back(nth, cx))).child(self.draw_caps(nth, line, cx)),
        };
        let taken = match change {
            Some(Change::Taken { key, has, .. }) => Some(self.draw_taken(key, has, cx)),
            _ => None,
        };
        column()
            .id(("key line", nth))
            .relative()
            .flex_none()
            .rounded(corners(border() + 4.0))
            .when(nth == self.keys.nth, |line| line.bg(colours().on))
            .child(self.keys.mark(Spot::Line(nth)))
            .child(first)
            .children(taken)
            .on_mouse_move(cx.listener(move |desk, _, _, cx| {
                if desk.keys.nth != nth && desk.keys.change.is_none() {
                    desk.keys.nth = nth;
                    cx.notify();
                }
            }))
            // While another key is asked for, a press is no longer meant for what the line does.
            .on_click(cx.listener(move |desk, _, _, cx| match desk.keys.change {
                Some(_) => {}
                None => desk.do_from_keys(does.clone(), cx),
            }))
            .into_any_element()
    }

    fn draw_caps(&self, nth: usize, line: &Line, cx: &mut Context<Self>) -> AnyElement {
        let caps: Vec<Div> = match &line.key {
            Some(key) => caps(key).into_iter().map(cap).collect(),
            None => vec![cap(String::new()).child(icon("plus", 0.9, colours().ink))],
        };
        row()
            .id(("key of", nth))
            .relative()
            .flex_none()
            .gap(px(4.0))
            .p(px(4.0))
            .rounded(corners(border() + 4.0))
            .hover(|caps| caps.bg(colours().hover))
            .child(self.keys.mark(Spot::Key(nth)))
            .children(caps)
            .on_click(cx.listener(move |desk, _, _, cx| {
                cx.stop_propagation();
                desk.wait_for_key(nth, cx);
            }))
            .into_any_element()
    }

    fn draw_put_back(&self, nth: usize, cx: &mut Context<Self>) -> AnyElement {
        row()
            .id(("key back", nth))
            .relative()
            .justify_center()
            .size(px(28.0))
            .flex_none()
            .rounded(corners(border() + 4.0))
            .hover(|key| key.bg(colours().hover))
            .child(self.keys.mark(Spot::Back(nth)))
            .child(icon("undo", 1.1, colours().ink))
            .on_click(cx.listener(move |desk, _, _, cx| {
                cx.stop_propagation();
                desk.put_back(nth, cx);
            }))
            .into_any_element()
    }

    fn draw_taken(&self, key: &Key, has: &Do, cx: &mut Context<Self>) -> Div {
        let says = format!("{} is the key for {}", key.shown(), has.shown(&self.brain.state.list));
        let take = button("take the key", "Take it").child(self.keys.mark(Spot::Take)).on_click(cx.listener(|desk, _, _, cx| {
            cx.stop_propagation();
            if let Some(taken) = desk.keys.change.take() {
                desk.take_it(taken);
            }
            cx.notify();
        }));
        let leave = button("leave the key", "Leave it").child(self.keys.mark(Spot::Leave)).on_click(cx.listener(|desk, _, _, cx| {
            cx.stop_propagation();
            desk.keys.change = None;
            cx.notify();
        }));
        row().h(px(LINE + 4.0)).w_full().flex_none().gap(px(6.0)).pl(px(10.0)).pr(px(8.0)).child(one_line(words(says, 0.92)).flex_1()).child(take).child(leave)
    }

    // ---- for the self-check ----

    pub fn keys_are_out(&self) -> bool {
        self.keys.out.on && !self.keys.out.is_moving()
    }

    pub fn keys_are_away(&self) -> bool {
        !self.keys.out.on && !self.keys.out.is_moving()
    }

    // As if a key was pressed for it.
    pub fn do_line(&mut self, line: &str, cx: &mut Context<Self>) {
        if let Some(what) = Do::read(line) {
            self.press_for(what, cx);
        }
    }

    // The name and the key of every line.
    pub fn key_lines(&self) -> Vec<(String, String)> {
        self.lines().into_iter().map(|line| (line.name, line.key.map(|key| key.to_string()).unwrap_or_default())).collect()
    }

    // What the line that is being changed says.
    pub fn key_change(&self) -> Option<String> {
        match self.keys.change.as_ref()? {
            Change::Waits { trouble, .. } => Some(trouble.clone().unwrap_or_default()),
            Change::Taken { has, .. } => Some(has.to_string()),
        }
    }

    // The middle of it, in the window.
    pub fn key_spot(&self, spot: Spot) -> Option<(f32, f32)> {
        self.keys.spots.borrow().get(&spot).map(|at| (at.x + at.w / 2.0 + RIM, at.y + at.h / 2.0 + RIM))
    }
}

#[cfg(test)]
mod tests {
    use super::caps;

    #[test]
    fn a_key_has_a_cap_for_each_part() {
        let of = |said: &str| caps(&said.parse().unwrap()).join(" ");
        assert_eq!(of("alt-shift-left"), "Alt Shift Left");
        assert_eq!(of("f10"), "F10");
        assert_eq!(of("alt-+"), "Alt +");
        assert_eq!(of("ctrl--"), "Ctrl -");
    }
}
