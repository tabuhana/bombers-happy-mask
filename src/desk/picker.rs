// The theme picker: a card for every theme, Bombers in its colours. The one in the middle is wide, the others are slices of
// theirs, and everything behind tries on the one in the middle. Return keeps it, Escape puts the old one back.

use std::rc::Rc;

use gpui::{Bounds, KeyDownEvent, Pixels};

use super::cards::{PICTURE, Round, Shown, leaning};
use super::*;
use crate::theme::{Sheet, Worn, blend, faint};

// Going past many of them, they aren't all tried on.
const TRIED_AFTER: Duration = Duration::from_millis(130);
// What is typed later starts a new name.
const TYPING: Duration = Duration::from_millis(1100);
// A slice shows the picture around here, where most of the colours are.
const SLICE_SHOWS: f32 = 108.0;
const VEIL: f32 = 0.6;

#[derive(Clone, Copy)]
struct Shape {
    at: Rect,
    round: f32,
    fill: Rgba,
}

struct Card {
    name: String,
    id: String,
    edge: Rgba,
    accent: Rgba,
    round: f32,
    shapes: Vec<Shape>,
}

pub(super) struct Picker {
    pub(super) round: Round,
    cards: Rc<Vec<Card>>,
    tries: Option<Task<()>>,
    typed: String,
    typed_at: Instant,
}

impl Default for Picker {
    fn default() -> Picker {
        let now = Instant::now();
        let long_ago = now.checked_sub(TYPING).unwrap_or(now);
        Picker { round: Round::default(), cards: Rc::default(), tries: None, typed: String::new(), typed_at: long_ago }
    }
}

impl Picker {
    fn card(&self) -> Option<&Card> {
        self.cards.get(self.round.which(self.round.nth))
    }

    // The nearest one to go to that has that name, or begins with it, or has a word that does.
    fn named(&self, typed: &str) -> Option<i32> {
        let name = |card: &Card| card.name.to_lowercase();
        let ways: [&dyn Fn(&Card) -> bool; 3] = [
            &|card| name(card).starts_with(typed),
            &|card| name(card).split_whitespace().any(|word| word.starts_with(typed)),
            &|card| name(card).contains(typed),
        ];
        ways.iter().find_map(|fits| self.cards.iter().position(fits)).map(|found| self.round.nearest(found))
    }
}

// Bombers with a notebook, a terminal and a calendar open.
fn picture_of(worn: &Worn, book: &Sheet, days: &Sheet) -> Vec<Shape> {
    let Worn { colours, sheet, lines, .. } = *worn;
    let wall = blend(sheet.top, colours.accent, 0.2);
    let round = worn.round / 12.0;
    let over = |on: Rgba| if worn.glass > 0.0 { blend(faint(colours.item, 1.0), wall, 0.5 * worn.glass) } else { on };
    let item = over(colours.item);
    // What is a patch of glass on glass is a solid colour here, since shapes that lie over each other fade in together.
    let on = blend(item, faint(colours.ink, 1.0), 0.14);
    let edge = blend(item, faint(colours.edge, 1.0), colours.edge.a);
    let mut shapes = Vec::new();
    let mut put = |x: f32, y: f32, w: f32, h: f32, corner: f32, fill: Rgba| {
        shapes.push(Shape { at: Rect { x, y, w, h }, round: corner.min(w / 2.0).min(h / 2.0), fill });
    };
    put(0.0, 0.0, PICTURE.0, PICTURE.1, 0.0, wall);
    put(0.0, 58.0, PICTURE.0, 34.0, 0.0, blend(wall, sheet.magenta, 0.16));
    // The bar, with the plate where the user is, and the window's keys.
    put(4.0, 4.0, 152.0, 9.0, 3.0 * round, edge);
    put(4.4, 4.4, 151.2, 8.2, 2.6 * round, item);
    put(68.0, 5.4, 12.0, 6.2, 2.0 * round, on);
    put(72.5, 7.0, 3.0, 3.0, 1.5, colours.accent);
    for (nth, x) in [83.0, 89.0].into_iter().enumerate() {
        put(x, 7.3, 2.4, 2.4, if nth == 0 { 0.4 } else { 1.2 }, colours.ink);
    }
    for x in [140.0, 145.0, 150.0] {
        put(x, 7.6, 1.8, 1.8, 0.9, colours.ink_soft);
    }
    let mut frame = |x: f32, y: f32, w: f32, h: f32, paper: Rgba, in_use: bool| {
        let edge = if in_use { colours.accent } else { edge };
        put(x, y, w, h, 3.6 * round, edge);
        put(x + 0.6, y + 0.6, w - 1.2, h - 1.2, 3.2 * round, item);
        put(x + 1.8, y + 1.8, w - 3.6, h - 3.6, 2.4 * round, paper);
    };
    frame(4.0, 16.0, 82.0, 72.0, book.top, false);
    frame(89.0, 16.0, 67.0, 38.0, lines.paper, true);
    frame(89.0, 57.0, 67.0, 31.0, days.top, false);
    // The notebook.
    put(12.0, 25.0, 34.0, 4.2, 0.8, book.ink);
    for (nth, w) in [62.0, 56.0, 60.0, 38.0].into_iter().enumerate() {
        put(12.0, 34.0 + 5.0 * nth as f32, w, 1.8, 0.6, book.soft);
    }
    for (nth, (colour, w)) in [(book.red, 30.0), (book.green, 41.0), (book.blue, 24.0)].into_iter().enumerate() {
        let y = 58.0 + 7.2 * nth as f32;
        put(12.0, y, 4.0, 4.0, 1.0 * round, colour);
        put(19.0, y + 1.1, w, 1.8, 0.6, book.ink);
    }
    // The terminal.
    let said = [
        (lines.green, 6.0, lines.blue, 14.0, lines.ink, 19.0),
        (lines.yellow, 11.0, lines.ink, 22.0, lines.magenta, 9.0),
        (lines.cyan, 9.0, lines.ink, 13.0, lines.red, 12.0),
        (lines.green, 6.0, lines.blue, 14.0, lines.ink, 3.0),
    ];
    for (nth, (first, a, second, b, third, c)) in said.into_iter().enumerate() {
        let (mut x, y) = (95.0, 23.0 + 6.6 * nth as f32);
        for (colour, w) in [(first, a), (second, b), (third, c)] {
            put(x, y, w, 2.0, 0.5, colour);
            x += w + 2.4;
        }
    }
    // The calendar, with today in it.
    for nth in 0..15 {
        let (x, y) = (95.0 + 11.4 * (nth % 5) as f32, 63.0 + 6.8 * (nth / 5) as f32);
        put(x, y, 9.2, 4.8, 1.2 * round, if nth == 7 { days.mark } else { days.tint_on });
    }
    shapes
}

// A leaning piece of a card, no wider than the card is now.
fn slab(window: &mut Window, from: gpui::Point<Pixels>, card: Rect, (scale, shows): (f32, f32), shape: Shape) {
    let (half_w, half_h) = (card.w / 2.0, card.h / 2.0);
    let Rect { x, y, w, h } = shape.at;
    let (left, right) = (((x - shows) * scale).max(-half_w), ((x + w - shows) * scale).min(half_w));
    let (top, bottom) = (((y - PICTURE.1 / 2.0) * scale).max(-half_h), ((y + h - PICTURE.1 / 2.0) * scale).min(half_h));
    if right <= left || bottom <= top {
        return;
    }
    leaning(window, from, card, (left, top, right, bottom), shape.round * scale, shape.fill);
}

fn draw_cards(window: &mut Window, bounds: Bounds<Pixels>, cards: &[Card], shown: &[Shown], line: f32) {
    let many = cards.len() as i32;
    for Shown { nth, away, at } in shown {
        let card = &cards[nth.rem_euclid(many) as usize];
        let near = (1.0 - away.abs()).max(0.0);
        let (w, h, grown) = (at.w / 2.0, at.h / 2.0, line * mix(0.6, 1.0, near));
        let seen = (at.h / PICTURE.1, mix(SLICE_SHOWS, PICTURE.0 / 2.0, near));
        let round = card.round * mix(0.6, 1.0, near);
        let edge = blend(card.edge, card.accent, near);
        leaning(window, bounds.origin, *at, (-w - grown, -h - grown, w + grown, h + grown), round + grown, edge);
        for (nth, shape) in card.shapes.iter().enumerate() {
            if nth == 0 {
                leaning(window, bounds.origin, *at, (-w, -h, w, h), round, shape.fill);
            } else {
                slab(window, bounds.origin, *at, seen, *shape);
            }
        }
    }
}

impl Desk {
    // Escape and its own key put the old one back.
    pub(super) fn show_picker(&mut self, on: bool, cx: &mut Context<Self>) {
        if on == self.picker.round.out.on {
            return;
        }
        if on {
            self.put_panels_away(cx);
            self.draw_theme_cards();
            let nth = self.dress.themes.iter().position(|theme| theme.id == self.settings.theme).unwrap_or(0);
            self.picker.round.begin_at(nth);
            self.picker.typed.clear();
        } else {
            self.picker.tries = None;
            self.try_on(None, cx);
        }
        self.picker.round.out.go(on);
        cx.notify();
    }

    pub(super) fn draw_theme_cards(&mut self) {
        let cards = self.dress.themes.iter().map(|theme| {
            let worn = self.dress.worn_in(&theme.id, &self.settings);
            let own = |screen: Screen| screen.sheet().filter(|_| theme.has_own_sheets()).unwrap_or(worn.sheet);
            let edge = Rgba { a: 1.0, ..blend(worn.colours.plate, worn.colours.ink, 0.3) };
            Card {
                name: theme.name.clone(),
                id: theme.id.clone(),
                edge,
                accent: worn.colours.accent,
                round: if worn.round > 0.0 { 3.0 + worn.round * 0.4 } else { 0.0 },
                shapes: picture_of(&worn, &own(Screen::Notebook), &own(Screen::Calendar)),
            }
        });
        self.picker.cards = Rc::new(cards.collect());
        self.picker.round.many = self.picker.cards.len();
    }

    // The whole window in that theme, without having chosen it.
    fn try_on(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        let id = id.filter(|id| *id != self.settings.theme);
        if self.dress.tries != id {
            self.dress.tries = id;
            self.dress_up(cx, false);
        }
    }

    fn turn_to(&mut self, nth: i32, cx: &mut Context<Self>) {
        cx.notify();
        if !self.picker.round.turn_to(nth) {
            return;
        }
        self.picker.tries = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(TRIED_AFTER).await;
            let _ = desk.update(cx, |desk, cx| {
                let id = desk.picker.card().map(|card| card.id.clone());
                desk.try_on(id, cx);
            });
        }));
    }

    // It stays on while the brain is told.
    fn keep_theme(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.picker.card().map(|card| card.id.clone()) else { return };
        if id == self.settings.theme || !self.brain.is_here {
            self.show_picker(false, cx);
        } else {
            self.picker.tries = None;
            self.try_on(Some(id.clone()), cx);
            self.picker.round.out.go(false);
        }
        if id != self.settings.theme {
            self.choose_theme(None, Some(&id), cx);
        }
        cx.notify();
    }

    // The brain has said what is chosen now, so nothing is only tried on any more.
    pub(super) fn is_done_trying(&mut self) -> bool {
        !self.picker.round.out.on && self.brain.is_settled() && self.dress.tries.take().is_some()
    }

    pub(super) fn press_in_picker(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if let Some(what) = self.brain.does(&press.keystroke).cloned() {
            if !press.is_held {
                self.show_picker(false, cx);
                if what != Do::new("theme") {
                    self.press_for(what, cx);
                }
            }
            return;
        }
        let nth = self.picker.round.nth;
        match press.keystroke.key.as_str() {
            "escape" => self.show_picker(false, cx),
            "enter" if press.is_held => {}
            "enter" => self.keep_theme(cx),
            "left" | "up" => self.turn_to(nth - 1, cx),
            "right" | "down" => self.turn_to(nth + 1, cx),
            _ => {
                let held = press.keystroke.modifiers;
                let letter = press.keystroke.key_char.clone().filter(|_| !(held.control || held.alt || held.platform));
                if let Some(letter) = letter {
                    self.type_name(&letter.to_lowercase(), cx);
                }
            }
        }
    }

    fn type_name(&mut self, letter: &str, cx: &mut Context<Self>) {
        let picker = &mut self.picker;
        if picker.typed_at.elapsed() > TYPING {
            picker.typed.clear();
        }
        picker.typed_at = Instant::now();
        picker.typed += letter;
        // A letter too many starts a new name.
        let found = picker.named(&picker.typed).or_else(|| {
            picker.typed = letter.into();
            picker.named(letter)
        });
        if let Some(nth) = found {
            self.turn_to(nth, cx);
        }
    }

    fn press_card(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        match self.picker.round.hit(self.space, at) {
            Some(nth) if nth == self.picker.round.nth => self.keep_theme(cx),
            Some(nth) => self.turn_to(nth, cx),
            None => self.show_picker(false, cx),
        }
    }

    pub(super) fn draw_picker(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let out = self.picker.round.out.now();
        if out == 0.0 || self.picker.cards.is_empty() {
            return None;
        }
        let shown = self.picker.round.shown(self.space);
        let middle = shown.last()?.at;
        let name = self.picker.card().map_or("", |card| &card.name).to_owned();
        let cards = self.picker.cards.clone();
        let line = border().max(2.0);
        let name = row().absolute().left_0().right_0().top(px(middle.y + middle.h + 24.0)).justify_center().child(
            panel().relative().px(px(16.0)).py(px(8.0)).text_color(colours().ink).child(strong(name, 1.2).relative()),
        );
        let veil = Rgba { a: VEIL, ..colours().plate };
        let picker = div()
            .id("themes")
            .absolute()
            .inset_0()
            .opacity(out)
            .bg(veil)
            .when(self.picker.round.out.on, |picker| {
                picker
                    .occlude()
                    .on_scroll(cx.listener(|desk, wheel, _, cx| {
                        let nth = desk.picker.round.wheel(wheel);
                        desk.turn_to(nth, cx);
                    }))
                    .on_mouse_down(MouseButton::Left, cx.listener(|desk, press: &MouseDownEvent, _, cx| desk.press_card(inside(press.position), cx)))
            })
            .child(canvas(|_, _, _| (), move |bounds, _, window, _| draw_cards(window, bounds, &cards, &shown, line)).absolute().size_full())
            .child(name);
        Some(picker.into_any_element())
    }

    // ---- for the self-check ----

    pub fn picker_is_out(&self) -> bool {
        self.picker.round.out.on && !self.picker.round.is_moving()
    }

    pub fn picker_is_away(&self) -> bool {
        !self.picker.round.out.on && !self.picker.round.out.is_moving()
    }

    // The theme in the middle, and the one the window wears now.
    pub fn picked_theme(&self) -> (String, String) {
        let middle = self.picker.card().map_or(String::new(), |card| card.id.clone());
        (middle, self.dress.tries.as_ref().unwrap_or(&self.settings.theme).clone())
    }

    // The middle of the card that many further, in the window.
    pub fn card_spot(&self, further: i32) -> Option<(f32, f32)> {
        self.picker.round.spot(self.space, further)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picker(names: &[&str], nth: usize) -> Picker {
        let card = |name: &&str| Card { name: name.to_string(), id: name.to_lowercase(), edge: rgb(0), accent: rgb(0), round: 0.0, shapes: Vec::new() };
        let mut picker = Picker { cards: Rc::new(names.iter().map(card).collect()), ..Picker::default() };
        picker.round.many = names.len();
        picker.round.begin_at(nth);
        picker
    }

    #[test]
    fn a_name_is_found_by_its_beginning_first_and_the_short_way_round() {
        let picker = picker(&["Nord", "Rose Pine", "Osaka Jade", "Matte Black", "Everforest"], 0);
        assert_eq!(picker.named("ros"), Some(1));
        assert_eq!(picker.named("jade"), Some(2));
        assert_eq!(picker.named("rest"), Some(-1));
        assert_eq!(picker.named("nord"), Some(0));
        assert_eq!(picker.named("zz"), None);
    }
}
