// What the window and each app wear: a theme, and what things are made of. The rail's Theme page changes it.

use gpui::FontWeight;

use super::home::{Dial, TILE};
use super::*;
use crate::settings::{GAPS, ROUNDEST, THICKEST};
use crate::theme::{Font, Made, Theme, Worn};

const CHANGES: Duration = Duration::from_millis(360);
const WIDE: f32 = TILE * 2.0 + 8.0;

pub(super) struct Dress {
    themes: Vec<Theme>,
    // For the window first, and then for every app.
    was: Vec<Worn>,
    is: Vec<Worn>,
    since: Instant,
    // Whose theme the rail is changing. Nobody's in particular is everything's.
    whose: Option<Screen>,
}

fn put_on(themes: &[Theme], settings: &Settings) -> Vec<Worn> {
    let find = |id: &String| themes.iter().find(|theme| theme.id == *id).unwrap_or(&themes[0]);
    let shape = settings.shape();
    let dress = |screen: Option<Screen>| {
        let own = screen.and_then(|screen| settings.own_themes.get(&screen));
        let theme = find(own.unwrap_or(&settings.theme));
        // An app's own theme can say what its frame is made of, and then the rest of the window doesn't.
        let says = own.and(theme.says);
        let made = says.map_or(settings.made, |says| says.made);
        let (glass, frost) = says.map_or((shape.glass, shape.frost), |says| (says.glass(), says.frost()));
        let is_glass = made == Made::Glass;
        Worn {
            colours: theme.palette.colours(made),
            sheet: match screen {
                Some(screen) if theme.has_own_sheets() => screen.sheet(),
                _ => theme.palette.sheet(made),
            },
            round: shape.round,
            border: shape.border,
            gap: shape.gap,
            casts: if made == Made::Terminal { 0.0 } else { 1.0 },
            glass: if is_glass { glass } else { 0.0 },
            frost: if is_glass { frost } else { 0.0 },
            reads: theme.palette.reads(),
            font: shape.font,
        }
    };
    [None].into_iter().chain(Screen::ALL.map(Some)).map(dress).collect()
}

impl Dress {
    pub fn new(settings: &Settings) -> Dress {
        let themes = Theme::all(&crate::saves().join("themes"));
        let is = put_on(&themes, settings);
        Dress { themes, was: is.clone(), is, since: Instant::now() - CHANGES, whose: None }
    }

    pub fn is_changing(&self) -> bool {
        self.since.elapsed() < CHANGES
    }

    fn now(&self, nth: usize) -> Worn {
        if self.is_changing() { self.was[nth].toward(self.is[nth], ease(share(self.since, CHANGES))) } else { self.is[nth] }
    }
}

impl Desk {
    pub(super) fn worn(&self, screen: Option<Screen>) -> Worn {
        self.dress.now(screen.and_then(|screen| Screen::ALL.iter().position(|known| *known == screen)).map_or(0, |nth| nth + 1))
    }

    pub(super) fn gap(&self) -> f32 {
        self.settings.shape().gap
    }

    // Everything fades to it at once. A slider has it follow the hand instead, and is saved when it is let go.
    fn change_dress(&mut self, cx: &mut Context<Self>, by_hand: bool, does: impl FnOnce(&mut Settings)) {
        let worn: Vec<Worn> = (0..self.dress.is.len()).map(|nth| self.dress.now(nth)).collect();
        does(&mut self.settings);
        self.dress.is = put_on(&self.dress.themes, &self.settings);
        if by_hand {
            self.dress.since = Instant::now() - CHANGES;
        } else {
            (self.dress.was, self.dress.since) = (worn, Instant::now());
            self.settings.save();
        }
        self.arrange(by_hand);
        cx.notify();
    }

    // No theme is the same one as the rest.
    pub fn choose_theme(&mut self, whose: Option<Screen>, id: Option<String>, cx: &mut Context<Self>) {
        let theme = id.as_ref().and_then(|id| self.dress.themes.iter().find(|theme| theme.id == *id)).unwrap_or(&self.dress.themes[0]).clone();
        self.change_dress(cx, false, |settings| match (whose, id) {
            (Some(screen), Some(id)) => {
                settings.own_themes.insert(screen, id);
            }
            (Some(screen), None) => {
                settings.own_themes.remove(&screen);
            }
            (None, _) => settings.wear_theme(&theme),
        });
    }

    pub fn make_of(&mut self, made: Made, cx: &mut Context<Self>) {
        self.change_dress(cx, false, |settings| settings.make_of(made));
    }

    pub(super) fn turn_shape(&mut self, dial: Dial, along: f32, cx: &mut Context<Self>) {
        self.change_dress(cx, true, |settings| {
            let shape = settings.shape_mut();
            match dial {
                Dial::Round => shape.round = (along * ROUNDEST).round(),
                Dial::Thick => shape.border = (along * THICKEST * 2.0).round() / 2.0,
                Dial::Gap => shape.gap = mix(GAPS.0, GAPS.1, along).round(),
                Dial::Glass => shape.glass = (along * 100.0).round() / 100.0,
                Dial::Frost => shape.frost = (along * 100.0).round() / 100.0,
                _ => {}
            }
        });
    }

    pub fn is_dressed(&self) -> bool {
        !self.dress.is_changing()
    }

    // ---- the Theme page on the rail ----

    pub(super) fn shelf_themes(&self, cx: &mut Context<Self>) -> Div {
        let whose = self.dress.whose;
        let people = [None].into_iter().chain(Screen::ALL.map(Some)).enumerate().map(|(nth, who)| {
            row()
                .id(("whose theme", nth))
                .justify_center()
                .size(px(26.0))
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
            let name = one_line(strong(theme.name(), 0.76)).text_color(palette.foreground);
            let card = card(("theme", nth), chosen == Some(&theme.id));
            let card = match theme.says.filter(|says| says.made == Made::Glass) {
                // One that is glass is shown as glass.
                Some(says) => {
                    let glassy = Worn { colours: palette.colours(Made::Glass), glass: says.glass(), frost: says.frost(), reads: palette.reads(), ..worn() };
                    let pane = wearing(glassy, || glass(palette.background, corners(6.0)).fill());
                    card.p(px(4.0)).child(self.wall_behind()).child(
                        column().relative().size_full().justify_between().p(px(3.0)).child(div().absolute().inset_0().bg(pane)).child(bar).child(name),
                    )
                }
                None => card.justify_between().p(px(7.0)).bg(palette.background).child(bar.bg(palette.colours(Made::Solid).item)).child(name),
            };
            cards.push(
                card
                    .on_click(cx.listener(move |desk, _, _, cx| desk.choose_theme(whose, Some(id.clone()), cx)))
                    .into_any_element(),
            );
        }
        page.child(div().flex().flex_wrap().gap(px(8.0)).mt(px(2.0)).children(cards))
    }

    fn shape_keys(&self, page: Div, cx: &mut Context<Self>) -> Div {
        let shape = self.settings.shape();
        let made = [("Solid", Made::Solid), ("Glass", Made::Glass), ("Terminal", Made::Terminal)].map(|(name, made)| {
            half(name, self.settings.made == made).w(px((WIDE - 12.0) / 3.0)).child(strong(name, 0.86)).on_click(cx.listener(move |desk, _, _, cx| desk.make_of(made, cx)))
        });
        let fonts = [("Plain", Font::Plain, "Segoe UI Variable Text", 0.86), ("Mono", Font::Mono, "Cascadia Mono", 0.86)].map(|(name, font, face, size)| {
            half(name, shape.font == font)
                .child(div().font_family(face).font_weight(FontWeight::SEMIBOLD).text_size(em(size)).child(name))
                .on_click(cx.listener(move |desk, _, _, cx| desk.change_dress(cx, false, |settings| settings.shape_mut().font = font)))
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
        let mut dials = Vec::new();
        if self.settings.made == Made::Glass {
            dials.push(self.dial("Glass", Dial::Glass, shape.glass, cx));
            dials.push(self.dial("Frost", Dial::Frost, shape.frost, cx));
        }
        dials.extend([
            self.dial("Corners", Dial::Round, shape.round / ROUNDEST, cx),
            self.dial("Border", Dial::Thick, shape.border / THICKEST, cx),
            self.dial("Gaps", Dial::Gap, (shape.gap - GAPS.0) / (GAPS.1 - GAPS.0), cx),
        ]);
        page.child(row().w(px(WIDE)).justify_between().children(made))
            .child(panes)
            .children(dials.into_iter().map(|dial| dial.w(px(WIDE)).justify_between()))
            .child(row().w(px(WIDE)).justify_between().children(fonts))
    }

    // The wallpaper once more, for glass on the page to show something.
    fn wall_behind(&self) -> gpui::Img {
        img(self.home.ready.wall.clone()).absolute().top_0().left_0().size_full().rounded(corners(2.0)).object_fit(ObjectFit::Cover)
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
