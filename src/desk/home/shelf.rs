// The shelf's pages of the 2D Home: widgets as they really look, words, and wallpapers. And the keys for the look of what is picked.

use std::cell::RefCell;

use super::*;
use crate::board::{Face, Hue};
use crate::theme::Sheet;

pub(super) type Samples = Rc<RefCell<HashMap<(Screen, Face, Size), Rect>>>;

const GAP: f32 = 8.0;
// No thing on Home has a number this high. The widgets on the shelf do.
const SAMPLES: u32 = u32::MAX - 1000;
// For words that shouldn't have what goes with the wallpaper.
const COLOURS: [u32; 8] = [0xFCFAFF, 0x1C1924, 0xF2A7B5, 0xF0B183, 0xF3DE9B, 0xB7D3A0, 0xA9C9E8, 0xCDB4E3];

fn named(letters: Letters) -> (&'static str, &'static str, &'static str) {
    match letters {
        Letters::Hand => ("hand", "By hand", "Segoe Print"),
        Letters::Plain => ("plain letters", "Plain", "Segoe UI"),
        Letters::Book => ("book", "From a book", "Georgia"),
        Letters::Typed => ("typed", "Typed", "Consolas"),
    }
}

fn in_letters(letters: Letters, text: &'static str, size: f32) -> Div {
    let weight = if letters == Letters::Plain { gpui::FontWeight::SEMIBOLD } else { gpui::FontWeight::NORMAL };
    words(text, size).font_family(named(letters).2).font_weight(weight)
}

impl Desk {
    // How wide it is: as wide as the sizes of a widget need while they are on it, if the window has that much room.
    pub(super) fn shelf_is(&self) -> f32 {
        let widest = (self.space.0 - RAIL - INSET * 2.0).max(SHELF);
        mix(SHELF, SHELF_OPEN.min(widest), self.home.widens.now())
    }

    // ---- widgets ----

    pub(super) fn look_at_sizes(&mut self, screen: Screen, cx: &mut Context<Self>) {
        let is_open = self.home.looks_at.is_some_and(|(open, _)| open == screen);
        self.home.looks_at = (!is_open).then(|| (screen, Instant::now()));
        self.home.widens.go(!is_open);
        self.home.follows.opened();
        cx.notify();
    }

    // They show what is true now, so what they show is asked for while they are out.
    pub(in crate::desk) fn shelf_has_widgets(&self) -> bool {
        self.home.shelf.on && self.home.tab == Tab::Widgets && !self.in_3d()
    }

    // As big as it is on Home, with everything real in it. A press goes to what lies over it.
    fn draw_sample(&self, nth: u32, widget: Widget, leads_on: bool, cx: &mut Context<Self>) -> AnyElement {
        let (w, h) = widget.size.is();
        let is_on = self.home.ready.board.widget(widget.screen).is_some_and(|(_, on)| (on.face, on.size) == (widget.face, widget.size));
        let (samples, which) = (self.home.samples.clone(), (widget.screen, widget.face, widget.size));
        let mark = canvas(
            move |bounds, _, _| {
                let (at, size) = (bounds.origin, bounds.size);
                samples.borrow_mut().insert(which, Rect { x: at.x.into(), y: at.y.into(), w: size.width.into(), h: size.height.into() });
            },
            |_, _, _, _| (),
        );
        let over = div()
            .id(("sample", nth))
            .absolute()
            .inset_0()
            .block_mouse_except_scroll()
            .cursor_pointer()
            .rounded(corners(0.0))
            .border(px(2.0))
            .border_color(if is_on && !leads_on { colours().accent } else { rgba(0) })
            .hover(|over| over.border_color(colours().accent))
            .on_mouse_down(MouseButton::Left, Self::fresh(What::Widget(widget), leads_on, cx));
        div()
            .relative()
            .flex_none()
            .w(px(w))
            .h(px(h))
            .child(self.widget(SAMPLES + nth, widget, Rect { x: 0.0, y: 0.0, w, h }, false, cx))
            .child(mark.absolute().inset_0())
            .child(over)
            .into_any_element()
    }

    pub(super) fn shelf_widgets(&self, cx: &mut Context<Self>) -> Div {
        let mut shelf = column().gap(px(GAP + 2.0));
        for (nth, screen) in Screen::ALL.into_iter().filter(|screen| screen.has_widget()).enumerate() {
            let nth = nth as u32 * 16;
            let first = Widget::new(screen, screen.sizes(Face::Plain)[0]);
            let Some((_, since)) = self.home.looks_at.filter(|(open, _)| *open == screen) else {
                shelf = shelf.child(self.draw_sample(nth, first, true, cx));
                continue;
            };
            let comes = ease(share(since, SLIDES));
            let mut open = column().relative().gap(px(GAP)).child(self.home.follows.sees()).child(
                row()
                    .id("this widget")
                    .w_full()
                    .h(px(30.0))
                    .gap(em(0.55))
                    .cursor_pointer()
                    .child(icon(screen.icon(), 1.15, colours().ink))
                    .child(strong(screen.name(), 1.0))
                    .on_click(cx.listener(move |desk, _, _, cx| desk.look_at_sizes(screen, cx))),
            );
            let faces = screen.faces();
            for (which, face) in faces.iter().enumerate() {
                let sizes = screen.sizes(*face).iter().enumerate().map(|(size_nth, size)| {
                    let widget = Widget { face: *face, size: *size, ..first };
                    self.draw_sample(nth + 1 + which as u32 * 3 + size_nth as u32, widget, false, cx)
                });
                let sizes: Vec<_> = sizes.collect();
                open = open
                    .when(faces.len() > 1, |open| open.child(strong(face.name(), 0.86)))
                    .child(div().flex().flex_wrap().items_start().gap(px(GAP)).children(sizes).opacity(comes));
            }
            shelf = shelf.child(open);
        }
        shelf
    }

    // The styles, sizes and colours of a widget that is picked.
    pub(super) fn widget_keys(&self, id: u32, widget: Widget, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut keys: Vec<AnyElement> = Vec::new();
        let becomes = |to: Widget, cx: &mut Context<Self>| {
            crate::screens::listens(cx, move |desk, cx| desk.change(cx, |board, page| board.set_widget(id, to, None, page)))
        };
        let faces = widget.screen.faces();
        for face in faces.iter().filter(|_| faces.len() > 1) {
            let key = bare_tool(face.name()).w_auto().px(em(0.7)).when(*face == widget.face, |key| key.bg(colours().on)).child(strong(face.name(), 0.86));
            keys.push(key.on_click(becomes(widget.looking(*face), cx)).into_any_element());
        }
        if faces.len() > 1 {
            keys.push(line().into_any_element());
        }
        for size in widget.screen.sizes(widget.face) {
            let (w, h) = size.is();
            let sign = div().w(px(w / 17.0)).h(px(h / 17.0)).rounded(px(2.0)).border(px(1.8)).border_color(colours().ink);
            let key = bare_tool(size.name()).when(*size == widget.size, |key| key.bg(colours().on)).child(sign);
            keys.push(key.on_click(becomes(Widget { size: *size, ..widget }, cx)).into_any_element());
        }
        keys.push(line().into_any_element());
        let sheet = self.worn(Some(widget.screen)).sheet;
        for (nth, hue) in [None].into_iter().chain(Hue::ALL.map(Some)).enumerate() {
            let sign = match hue {
                Some(hue) => div().size(px(15.0)).rounded_full().border_1().border_color(edge(false)).bg(sheet.hue(hue)).into_any_element(),
                None => icon("x", 0.86, colours().ink).into_any_element(),
            };
            let key = ring(("hue", nth), widget.hue == hue).child(sign);
            keys.push(key.on_click(becomes(Widget { hue, ..widget }, cx)).into_any_element());
        }
        keys.push(line().into_any_element());
        keys
    }

    // ---- words ----

    // They say where to write until something is written.
    fn new_words(&self, letters: Letters) -> What {
        let source = Source::Words(Words { letters, ..Words::default() });
        let mut look = Look { writing: Some(Side::Inside), ..Look::new(source, 1.0, Style::bare()) };
        self.home.ready.studio.fit_words(&mut look);
        What::Picture(look)
    }

    pub(super) fn shelf_words(&self, cx: &mut Context<Self>) -> Div {
        let kinds = Letters::ALL.into_iter().enumerate().map(|(nth, letters)| {
            let (_, name, _) = named(letters);
            tile(("words", nth), 72.0)
                .w(px(TILE * 2.0 + GAP))
                .child(one_line(in_letters(letters, name, 1.7)).text_color(colours().ink))
                .on_mouse_down(MouseButton::Left, Self::fresh(self.new_words(letters), false, cx))
        });
        let kinds: Vec<_> = kinds.collect();
        column().gap(px(GAP)).children(kinds)
    }

    fn dress_words(&mut self, cx: &mut Context<Self>, does: impl Fn(&mut Words)) {
        self.stop_writing(cx);
        let was = self.home.ready.board.clone();
        for id in self.home.picked.clone() {
            self.look_again(id, |look| if let Source::Words(words) = &mut look.source { does(words) });
        }
        self.home.commit(was);
        self.follow_picks();
        cx.notify();
    }

    pub(super) fn words_keys(&self, is: &Words, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut keys: Vec<AnyElement> = Vec::new();
        for letters in Letters::ALL {
            let (id, ..) = named(letters);
            let key = bare_tool(id).when(is.letters == letters, |key| key.bg(colours().on)).child(in_letters(letters, "Aa", 1.0));
            keys.push(key.on_click(cx.listener(move |desk, _, _, cx| desk.dress_words(cx, |words| words.letters = letters))).into_any_element());
        }
        keys.push(line().into_any_element());
        for (nth, colour) in [None].into_iter().chain(COLOURS.map(Some)).enumerate() {
            let sign = colour.map_or_else(|| strong("A", 0.86).into_any_element(), swatch);
            let key = ring(("words colour", nth), is.colour == colour).child(sign);
            keys.push(key.on_click(cx.listener(move |desk, _, _, cx| desk.dress_words(cx, |words| words.colour = colour))).into_any_element());
        }
        keys.push(line().into_any_element());
        keys
    }

    // ---- wallpapers ----

    pub(super) fn read_thumb(&mut self, wall: Source, cx: &mut Context<Self>) {
        let studio = self.home.ready.studio.clone();
        cx.spawn(async move |desk, cx| {
            let from = wall.clone();
            let read = cx.background_spawn(async move { studio.thumb(&from) }).await;
            let _ = desk.update(cx, |desk, cx| {
                match read {
                    Ok(thumb) => drop(desk.home.ready.walls.insert(wall, thumb)),
                    Err(error) => eprintln!("a wallpaper can't be shown small: {error:#}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn shelf_wallpapers(&self, cx: &mut Context<Self>) -> Div {
        let (chosen, studio) = (&self.home.ready.board.wallpaper, &self.home.ready.studio);
        let mut any_moves = false;
        let mut walls: Vec<AnyElement> = Vec::new();
        for (nth, source) in self.all_walls().into_iter().enumerate() {
            let (wanted, gone) = (source.clone(), source.clone());
            let is_own = matches!(source, Source::File(_));
            let moves = studio.moves(&source);
            any_moves |= moves;
            // One that moves says so.
            let sign = moves.then(|| {
                row().absolute().bottom(px(3.0)).left(px(3.0)).size(px(20.0)).justify_center().rounded_full().bg(colours().plate).child(icon("play", 0.66, colours().ink))
            });
            let off = is_own.then(|| {
                row()
                    .id(("off the list", nth))
                    .absolute()
                    .top(px(3.0))
                    .right(px(3.0))
                    .size(px(20.0))
                    .justify_center()
                    .rounded_full()
                    .bg(colours().plate)
                    .invisible()
                    .group_hover("wall", |off| off.visible())
                    .hover(|off| off.bg(colours().accent))
                    .child(icon("x", 0.72, colours().ink))
                    .on_click(cx.listener(move |desk, _, _, cx| {
                        cx.stop_propagation();
                        desk.drop_own_wall(&gone, cx);
                    }))
            });
            walls.push(
                tile(("wall", nth), 66.0)
                    .group("wall")
                    .relative()
                    .when(source == *chosen, |tile| tile.border_color(colours().accent))
                    .children(self.home.ready.walls.get(&source).map(|thumb| img(thumb.clone()).size_full().rounded(corners(6.0)).object_fit(ObjectFit::Cover)))
                    .children(sign)
                    .children(off)
                    .on_click(cx.listener(move |desk, _, _, cx| desk.choose_wall(wanted.clone(), cx)))
                    .into_any_element(),
            );
        }
        walls.push(
            tile(("wall", walls.len()), 66.0)
                .gap(em(0.35))
                .child(icon("plus", 1.2, colours().ink))
                .child(strong("Add", 0.78))
                .on_click(cx.listener(|desk, _, _, cx| desk.choose_picture(Goes::Wall, cx)))
                .into_any_element(),
        );
        let still = self.films_are_still();
        let keeps_still = any_moves.then(|| {
            row()
                .id("still pictures only")
                .w_full()
                .h(px(38.0))
                .px(em(0.7))
                .gap(em(0.6))
                .rounded(corners(2.0))
                .cursor_pointer()
                .bg(if still { colours().on } else { colours().well })
                .hover(|key| key.bg(colours().on))
                .child(strong("Still pictures only", 0.88))
                .child(div().flex_1())
                .when(still, |key| key.child(icon("tick", 1.0, colours().ink)))
                .on_click(cx.listener(move |desk, _, _, cx| desk.set_still(Some(!still), cx)))
        });
        column()
            .gap(px(GAP))
            .child(div().flex().flex_wrap().gap(px(GAP)).children(walls))
            .children(keeps_still)
            .children(self.shelf_engine(cx))
    }

    // What the user has from Wallpaper Engine. A press makes a copy of it and puts that up.
    fn shelf_engine(&self, cx: &mut Context<Self>) -> Option<Div> {
        let engine = self.films.engine.as_ref()?;
        let papers = engine.found.papers.iter().enumerate().map(|(nth, paper)| {
            let taken = paper.clone();
            let picture = engine.previews.get(&paper.folder).map(|picture| img(picture.clone()).size_full().rounded(corners(6.0)).object_fit(ObjectFit::Cover));
            column().w(px(TILE)).gap(px(3.0)).child(
                tile(("from the engine", nth), 66.0)
                    .children(picture)
                    .on_click(cx.listener(move |desk, _, _, cx| desk.take_paper(&taken, cx))),
            ).child(one_line(words(paper.name.clone(), 0.76)).w_full())
        });
        let papers: Vec<_> = papers.collect();
        let others = match engine.found.others {
            0 => None,
            1 => Some("One more there can’t be shown here yet".to_owned()),
            many => Some(format!("{many} more there can’t be shown here yet")),
        };
        Some(
            column()
                .gap(px(GAP))
                .child(strong("Wallpaper Engine", 0.9).mt(px(6.0)))
                .child(div().flex().flex_wrap().gap(px(GAP)).children(papers))
                .children(others.map(|others| words(others, 0.82).w(px(TILE * 2.0 + GAP)))),
        )
    }

    // ---- for the self-check ----

    pub fn show_sizes_of(&mut self, screen: Screen, cx: &mut Context<Self>) {
        if self.looks_at() != Some(screen) {
            self.look_at_sizes(screen, cx);
        }
    }

    // The middle of what the shelf shows of it, in the window.
    pub fn sample_spot(&self, screen: Screen, size: Size) -> Option<(f32, f32)> {
        self.home.samples.borrow().get(&(screen, Face::Plain, size)).map(|at| (at.x + at.w / 2.0, at.y + at.h / 2.0))
    }

    pub fn is_resting(&self) -> bool {
        !self.home.is_settling()
    }

    pub fn colour_widget(&mut self, id: u32, hue: Option<Hue>, cx: &mut Context<Self>) {
        self.change(cx, |board, page| {
            if let Some(What::Widget(is)) = board.thing(id).map(|thing| thing.what.clone()) {
                board.set_widget(id, Widget { hue, ..is }, None, page);
            }
        });
    }

    pub fn set_letters(&mut self, letters: Letters, colour: Option<u32>, cx: &mut Context<Self>) {
        self.dress_words(cx, |words| (words.letters, words.colour) = (letters, colour));
    }

    pub fn add_wallpaper(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        self.take_in(vec![Given::Path(file)], Goes::Wall, cx);
    }

    // The user's own, as they are on the list.
    pub fn wall_names(&self) -> Vec<String> {
        self.home.ready.board.walls.iter().filter_map(|wall| self.home.name_of(wall)).collect()
    }

    // Only these are on Home from then on.
    pub fn lay_widgets(&mut self, all: Vec<(Widget, (f32, f32))>, cx: &mut Context<Self>) {
        self.change(cx, |board, page| {
            board.things.clear();
            for (widget, at) in all {
                board.put_new(What::Widget(widget), at, page);
            }
        });
        self.pick(Vec::new(), cx);
    }

    // The lines of the first page there, as they are written.
    pub fn note_on_home(&self) -> Option<Vec<String>> {
        let (id, _) = self.home.ready.board.widget(Screen::Notebook)?;
        Some(self.note_says(id)?.1?.iter().map(|(_, written)| written.text()).collect())
    }

    pub fn widget_on_home(&self, screen: Screen) -> Option<Widget> {
        self.home.ready.board.widget(screen).map(|(_, widget)| widget)
    }

    pub fn looks_at(&self) -> Option<Screen> {
        self.home.looks_at.map(|(screen, _)| screen)
    }

    pub fn own_walls(&self) -> usize {
        self.home.ready.board.walls.len()
    }
}

impl Sheet {
    pub fn hue(&self, hue: Hue) -> Rgba {
        match hue {
            Hue::Red => self.red,
            Hue::Orange => self.orange,
            Hue::Yellow => self.yellow,
            Hue::Green => self.green,
            Hue::Blue => self.blue,
            Hue::Magenta => self.magenta,
        }
    }
}
