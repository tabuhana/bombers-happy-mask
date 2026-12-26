// What the window and each app wear: a theme, and what things are made of. The rail's Theme page changes it.

use bombers_shared::{Do, SAME, State};
use gpui::FontWeight;

use super::home::{Dial, TILE};
use super::*;
use crate::theme::{Font, Made, Theme, Worn};

const CHANGES: Duration = Duration::from_millis(360);
const WIDE: f32 = TILE * 2.0 + 8.0;

pub(super) struct Dress {
    pub(super) themes: Vec<Theme>,
    // For the window first, and then for every app.
    was: Vec<Worn>,
    is: Vec<Worn>,
    since: Instant,
    // One that is only tried on, everywhere it would go.
    pub(super) tries: Option<String>,
    // Whose theme the rail is changing. Nobody's in particular is everything's.
    whose: Option<Screen>,
}

fn put_on(themes: &[Theme], settings: &Settings) -> Vec<Worn> {
    let find = |id: &String| themes.iter().find(|theme| theme.id == *id).unwrap_or(&themes[0]);
    let shape = settings.shape;
    let dress = |screen: Option<Screen>| {
        let own = screen.and_then(|screen| settings.own_themes.get(&screen));
        let theme = find(own.unwrap_or(&settings.theme));
        // An app's own theme can say what its frame is made of, and then the rest of the window doesn't.
        let says = own.and(theme.says);
        let made = says.map_or(settings.made, |says| says.made);
        let (glass, frost) = says.map_or((shape.glass, shape.frost), |says| (says.glass, says.frost));
        let is_glass = made == Made::Glass;
        Worn {
            colours: theme.palette.colours(made),
            sheet: screen.filter(|_| theme.has_own_sheets()).and_then(Screen::sheet).unwrap_or_else(|| theme.palette.sheet(made)),
            lines: theme.palette.lines(),
            round: shape.corners,
            border: shape.border,
            gap: shape.gaps,
            casts: if made == Made::Terminal { 0.0 } else { 1.0 },
            glass: if is_glass { glass / 100.0 } else { 0.0 },
            frost: if is_glass { frost / 100.0 } else { 0.0 },
            reads: theme.palette.reads(),
            scenery: theme.palette.scenery,
            font: shape.font,
        }
    };
    [None].into_iter().chain(Screen::ALL.map(Some)).map(dress).collect()
}

// The window's own, by what the brain says.
pub fn worn_by(state: &State) -> Worn {
    put_on(&Theme::all(&state.themes), &Settings::of(&state.chosen))[0]
}

impl Dress {
    pub fn new(themes: Vec<Theme>, settings: &Settings) -> Dress {
        let is = put_on(&themes, settings);
        Dress { themes, was: is.clone(), is, since: Instant::now() - CHANGES, tries: None, whose: None }
    }

    pub fn is_changing(&self) -> bool {
        self.since.elapsed() < CHANGES
    }

    // The settings as they would be with that theme.
    fn with(&self, id: &str, settings: &Settings) -> Settings {
        let mut with = settings.clone();
        let says = |id: &str| self.themes.iter().find(|theme| theme.id == id).and_then(|theme| theme.says);
        if id != settings.theme {
            with.theme = id.into();
            if let Some(says) = says(id) {
                (with.made, with.shape.glass, with.shape.frost) = (says.made, says.glass, says.frost);
            } else if says(&settings.theme).is_some() {
                // What things are made of goes with the theme that said it.
                with.made = Made::Solid;
            }
        }
        with
    }

    // The window's own, in that theme.
    pub(super) fn worn_in(&self, id: &str, settings: &Settings) -> Worn {
        put_on(&self.themes, &self.with(id, settings))[0]
    }

    fn now(&self, nth: usize) -> Worn {
        if self.is_changing() { self.was[nth].toward(self.is[nth], ease(share(self.since, CHANGES))) } else { self.is[nth] }
    }
}

impl Desk {
    pub fn worn_by(&self, screen: Screen) -> Worn {
        self.worn(Some(screen))
    }

    pub(super) fn worn(&self, screen: Option<Screen>) -> Worn {
        self.dress.now(screen.and_then(|screen| Screen::ALL.iter().position(|known| *known == screen)).map_or(0, |nth| nth + 1))
    }

    pub(super) fn gap(&self) -> f32 {
        self.settings.shape.gaps
    }

    // Everything fades to what is chosen now. For a slider it is there at once, to follow the hand.
    pub(super) fn dress_up(&mut self, cx: &mut Context<Self>, by_hand: bool) {
        let worn: Vec<Worn> = (0..self.dress.is.len()).map(|nth| self.dress.now(nth)).collect();
        let tried = self.dress.tries.as_ref().map(|id| self.dress.with(id, &self.settings));
        self.dress.is = put_on(&self.dress.themes, tried.as_ref().unwrap_or(&self.settings));
        if by_hand {
            self.dress.since = Instant::now() - CHANGES;
        } else {
            (self.dress.was, self.dress.since) = (worn, Instant::now());
        }
        self.arrange(by_hand);
        cx.notify();
    }

    // No theme is the same one as the rest, which only an app can have.
    pub fn choose_theme(&mut self, whose: Option<Screen>, id: Option<&str>, cx: &mut Context<Self>) {
        let what = Do::new("theme").with(id.unwrap_or(SAME));
        self.choose_it(whose.map_or(what.clone(), |screen| what.for_app(screen.id())), cx);
    }

    pub fn make_of(&mut self, made: Made, cx: &mut Context<Self>) {
        self.choose_it(Do::new("items").with(made.id()), cx);
    }

    // It is worn before the brain has heard of it.
    pub(super) fn turn_shape(&mut self, id: &'static str, along: f32, cx: &mut Context<Self>) {
        let Some((least, most)) = self.brain.range(id) else { return };
        let step = if id == "border" { 0.5 } else { 1.0 };
        let to = (mix(least, most, along) / step).round() * step;
        match self.settings.shape.number(id) {
            Some(number) if *number != to => *number = to,
            _ => return,
        }
        self.dress_up(cx, true);
        self.choose_it(Do::new(id).with(&to.to_string()), cx);
    }

    pub fn is_dressed(&self) -> bool {
        self.brain.is_settled() && !self.dress.is_changing()
    }

    // ---- the Theme page on the rail ----

    pub(super) fn shelf_themes(&self, cx: &mut Context<Self>) -> Div {
        let whose = self.dress.whose;
        let people = [None].into_iter().chain(Screen::ALL.map(Some)).enumerate().map(|(nth, who)| {
            row()
                .id(("whose theme", nth))
                .justify_center()
                .size(px(24.0))
                .rounded(corners(5.0))
                .when(who == whose, |key| key.bg(colours().on))
                .when(who != whose, |key| key.hover(|key| key.bg(colours().hover)))
                .child(icon(who.map_or("bomb", Screen::icon), 1.08, colours().ink))
                .on_click(cx.listener(move |desk, _, _, cx| {
                    desk.dress.whose = who;
                    cx.notify();
                }))
        });
        let people: Vec<_> = people.collect();
        let page = column()
            .gap(px(8.0))
            .child(row().w(px(WIDE)).justify_between().children(people))
            .child(strong(whose.map_or("Everything", Screen::name), 0.9).mt(px(4.0)));
        let page = if whose.is_none() { self.shape_keys(page, cx) } else { page };
        let chosen = match whose {
            Some(screen) => self.settings.own_themes.get(&screen),
            None => Some(&self.settings.theme),
        };
        let mut cards: Vec<AnyElement> = Vec::new();
        if whose.is_some() {
            cards.push(
                card(("theme", self.dress.themes.len()), chosen.is_none())
                    .items_center()
                    .justify_center()
                    .bg(colours().well)
                    .child(strong("Same as the rest", 0.78))
                    .on_click(cx.listener(move |desk, _, _, cx| desk.choose_theme(whose, None, cx)))
                    .into_any_element(),
            );
        }
        for (nth, theme) in self.dress.themes.iter().enumerate() {
            let (id, palette) = (theme.id.clone(), &theme.palette);
            let dots = [palette.red, palette.yellow, palette.green, palette.blue, palette.magenta].map(|colour| dot(0.5, colour));
            let bar = row()
                .h(px(13.0))
                .px(px(4.0))
                .justify_between()
                .rounded(corners(7.0))
                .child(div().w(px(20.0)).h(px(4.0)).rounded_full().bg(palette.accent))
                .child(row().gap(px(3.0)).children(dots));
            let name = one_line(strong(theme.name.clone(), 0.76)).text_color(palette.foreground);
            let card = card(("theme", nth), chosen == Some(&theme.id));
            let card = match theme.says.filter(|says| says.made == Made::Glass) {
                // One that is glass is shown as glass.
                Some(says) => {
                    let glassy = Worn { colours: palette.colours(Made::Glass), glass: says.glass / 100.0, frost: says.frost / 100.0, reads: palette.reads(), ..worn() };
                    let pane = wearing(glassy, || glass(palette.background, corners(6.0)).fill());
                    card.p(px(4.0)).child(self.wall_behind()).child(
                        column().relative().size_full().justify_between().p(px(3.0)).child(div().absolute().inset_0().bg(pane)).child(bar).child(name),
                    )
                }
                None => card.justify_between().p(px(7.0)).bg(palette.background).child(bar.bg(palette.colours(Made::Solid).item)).child(name),
            };
            cards.push(
                card
                    .on_click(cx.listener(move |desk, _, _, cx| desk.choose_theme(whose, Some(&id), cx)))
                    .into_any_element(),
            );
        }
        page.child(div().flex().flex_wrap().gap(px(8.0)).mt(px(2.0)).children(cards))
    }

    fn shape_keys(&self, page: Div, cx: &mut Context<Self>) -> Div {
        let shape = self.settings.shape;
        let made = [("Solid", Made::Solid), ("Glass", Made::Glass), ("Terminal", Made::Terminal)].map(|(name, made)| {
            half(name, self.settings.made == made).w(px((WIDE - 12.0) / 3.0)).child(strong(name, 0.86)).on_click(cx.listener(move |desk, _, _, cx| desk.make_of(made, cx)))
        });
        let fonts = [("Plain", "plain", Font::Plain, "Segoe UI Variable Text"), ("Mono", "mono", Font::Mono, "Cascadia Mono")].map(|(name, id, font, face)| {
            half(name, shape.font == font)
                .child(div().font_family(face).font_weight(FontWeight::SEMIBOLD).text_size(em(0.86)).child(name))
                .on_click(cx.listener(move |desk, _, _, cx| desk.choose_it(Do::new("font").with(id), cx)))
        });
        // A little of the panes as they will be, at their real size.
        let pane = |in_use| surface(in_use).p(px(frame_rim())).child(paper().size_full());
        let gap = worn().gap;
        let panes = row()
            .w(px(WIDE))
            .h(px(104.0))
            .items_stretch()
            .p(px(gap.min(20.0)))
            .gap(px(gap))
            .rounded(corners(2.0))
            .relative()
            .overflow_hidden()
            .map(|behind| if is_glass() { behind.child(self.wall_behind()) } else { behind.bg(colours().plate) })
            .child(pane(true).flex_1())
            .child(column().flex_1().gap(px(gap)).child(pane(false).flex_1()).child(pane(false).flex_1()));
        let is_glass = self.settings.made == Made::Glass;
        let dials = [
            ("Glass", Dial::Glass, shape.glass),
            ("Frost", Dial::Frost, shape.frost),
            ("Corners", Dial::Round, shape.corners),
            ("Border", Dial::Thick, shape.border),
            ("Gaps", Dial::Gap, shape.gaps),
        ];
        let dials = dials.into_iter().skip(if is_glass { 0 } else { 2 });
        let dials: Vec<_> = dials
            .filter_map(|(name, dial, is)| {
                let (least, most) = self.brain.range(dial.id()?)?;
                Some(self.dial(name, dial, (is - least) / (most - least), cx))
            })
            .collect();
        page.child(row().w(px(WIDE)).justify_between().children(made))
            .child(panes)
            .children(dials.into_iter().map(|dial| dial.w(px(WIDE)).justify_between()))
            .child(row().w(px(WIDE)).justify_between().children(fonts))
    }

    // The wallpaper once more, for glass on the page to show something.
    fn wall_behind(&self) -> gpui::Img {
        img(self.home.ready.wall.image.clone()).absolute().top_0().left_0().size_full().rounded(corners(2.0)).object_fit(ObjectFit::Cover)
    }
}

fn half(id: &'static str, on: bool) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .w(px((WIDE - 6.0) / 2.0))
        .h(px(32.0))
        .rounded(corners(4.0))
        .border(px(1.5))
        .border_color(if on { colours().accent } else { rgba(0) })
        .bg(if on { colours().on } else { colours().well })
        .when(!on, |key| key.hover(|key| key.bg(colours().hover)))
}

fn card(id: (&'static str, usize), chosen: bool) -> Stateful<Div> {
    column()
        .id(id)
        .w(px(TILE))
        .h(px(56.0))
        .rounded(corners(2.0))
        .border(px(2.0))
        .border_color(if chosen { colours().accent } else { edge(false) })
        .cursor_pointer()
        .when(!chosen, |card| card.hover(|card| card.border_color(colours().grip)))
}
