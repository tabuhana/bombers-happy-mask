// The row at the bottom, with what is opened most. It lies on Home, and with something open it waits under the edge for the mouse.

use bombers_shared::OPEN;
use gpui::svg;

use super::*;
use crate::theme::light;

const COMES: Duration = Duration::from_millis(180);
const LEAVES: Duration = Duration::from_millis(156);
const STAYS: Duration = Duration::from_millis(150);
const GROWS: Duration = Duration::from_millis(120);
const GROWN: f32 = 0.15;
const ICON: f32 = 36.0;
const APART: f32 = 12.0;
const AIR: f32 = 8.0;

#[derive(Clone, Copy, PartialEq)]
enum Item {
    Apps,
    Notebook,
    Terminal,
    Games,
}

const ITEMS: [Item; 4] = [Item::Apps, Item::Notebook, Item::Terminal, Item::Games];

impl Item {
    // From the back to the front. Every piece has one of the theme's own colours.
    fn drawing(self) -> Vec<(&'static str, Rgba)> {
        let (colours, hues) = (colours(), sheet());
        let (pale, dark) = if light(colours.ink) > light(colours.plate) { (colours.ink, colours.plate) } else { (colours.plate, colours.ink) };
        match self {
            Item::Apps => vec![("dock-apps", pale), ("dock-apps-one", colours.accent)],
            Item::Notebook => {
                vec![("dock-book", hues.red), ("dock-book-page", pale), ("dock-book-lines", dark), ("dock-book-rings", hues.yellow)]
            }
            Item::Terminal => {
                vec![("dock-shell-frame", colours.ink_soft), ("dock-shell", dark), ("dock-shell-sign", hues.green), ("dock-shell-line", pale)]
            }
            Item::Games => vec![("dock-pad", hues.magenta), ("dock-pad-cross", pale), ("dock-pad-one", hues.yellow), ("dock-pad-two", hues.red)],
        }
    }
}

pub(super) struct Dock {
    out: Fade,
    // What is behind it, over anything but Home.
    shelf: Fade,
    grows: [Fade; 4],
    is_near: bool,
    lingers: Option<Task<()>>,
}

impl Default for Dock {
    fn default() -> Dock {
        Dock {
            out: Fade::still(true, COMES),
            shelf: Fade::still(false, COMES),
            grows: ITEMS.map(|_| Fade::still(false, GROWS)),
            is_near: false,
            lingers: None,
        }
    }
}

impl Dock {
    pub(super) fn is_moving(&self) -> bool {
        self.out.is_moving() || self.shelf.is_moving() || self.grows.iter().any(Fade::is_moving)
    }

    pub(super) fn takes(&self) -> f32 {
        self.out.now()
    }
}

impl Desk {
    // A game has all of the window but the bar. While Home is arranged, its tools are where the row is.
    pub(super) fn keep_dock(&mut self) {
        let is_here = !matches!(self.stage, Stage::Leaving(_) | Stage::Game);
        let on_home = self.view == View::Home;
        let on = is_here && if on_home { !self.is_arranging() } else { self.dock.is_near };
        let dock = &mut self.dock;
        if on_home {
            dock.shelf.go(false);
        } else if on {
            dock.shelf.go(true);
        }
        if dock.out.on != on {
            // Turning back halfway starts from where it is.
            dock.out = Fade { on, from: dock.out.now(), since: Instant::now(), takes: if on { COMES } else { LEAVES } };
        }
        if !on {
            dock.grows.iter_mut().for_each(|grows| grows.go(false));
        }
    }

    pub(super) fn mouse_near_dock(&mut self, (x, y): (f32, f32), cx: &mut Context<Self>) {
        let touches = y >= self.space.1 + RIM - TOUCH;
        if touches || (self.dock.out.on && self.dock_at().has(x, y)) {
            self.dock.lingers = None;
            if !self.dock.is_near {
                self.dock.is_near = true;
                cx.notify();
            }
        } else {
            self.leave_dock(cx);
        }
    }

    pub(super) fn leave_dock(&mut self, cx: &mut Context<Self>) {
        if !self.dock.is_near || self.dock.lingers.is_some() {
            return;
        }
        self.dock.lingers = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(STAYS).await;
            let _ = desk.update(cx, |desk, cx| {
                (desk.dock.is_near, desk.dock.lingers) = (false, None);
                cx.notify();
            });
        }));
    }

    // Inside the window's rim, once it is out.
    fn dock_at(&self) -> Rect {
        let many = ITEMS.len() as f32;
        let (w, h) = (ICON * many + APART * (many - 1.0) + AIR * 2.0, ICON + AIR * 2.0);
        Rect { x: (self.space.0 - w) / 2.0, y: self.space.1 - BAR_LIES - h, w, h }
    }

    // What it keeps of the bottom while it lies on Home.
    pub(super) fn dock_takes(&self) -> f32 {
        if self.view == View::Home && !self.is_arranging() { self.space.1 - self.dock_at().y } else { 0.0 }
    }

    fn press_dock(&mut self, item: Item, cx: &mut Context<Self>) {
        match item {
            // What there is to open, in a pane. The apps menu takes its place.
            Item::Apps => self.go_to(None, cx),
            Item::Notebook => self.go_to(Some(Screen::Notebook), cx),
            Item::Terminal => self.go_to(Some(Screen::Terminal), cx),
            Item::Games => self.press_for(Do::new("game"), cx),
        }
    }

    // The pane that has it already, or else a new one.
    fn go_to(&mut self, screen: Option<Screen>, cx: &mut Context<Self>) {
        let there = self.panes.iter().find(|pane| pane.closed.is_none() && pane.screen == screen).map(|pane| pane.id);
        let Some(id) = there else {
            let what = Do::new(OPEN);
            return self.press_for(if let Some(screen) = screen { what.with(screen.id()) } else { what }, cx);
        };
        if self.expanded.is_some_and(|expanded| expanded != id) {
            self.expanded = None;
            self.arrange(false);
        }
        self.use_pane(id, cx);
        self.look_at(View::Panes);
    }

    fn is_open(&self, item: Item) -> bool {
        let screen = match item {
            Item::Apps => return false,
            Item::Notebook => Screen::Notebook,
            Item::Terminal => Screen::Terminal,
            Item::Games => return self.game_is_open,
        };
        self.panes.iter().any(|pane| pane.closed.is_none() && pane.screen == Some(screen))
    }

    pub(super) fn draw_dock(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (out, shelf) = (self.dock.out.now(), self.dock.shelf.now());
        if out == 0.0 {
            return None;
        }
        let at = self.dock_at();
        let at = Rect { y: at.y + (at.h + BAR_LIES + 8.0) * (1.0 - out), ..at };
        let icons = ITEMS.into_iter().enumerate().map(|(nth, item)| {
            let size = ICON * (1.0 + GROWN * self.dock.grows[nth].now());
            // From the edge, and to both sides.
            let left = AIR + (ICON + APART) * nth as f32 - (size - ICON) / 2.0;
            let pieces = item.drawing().into_iter().map(|(name, colour)| svg().path(name).absolute().inset_0().size_full().text_color(colour));
            div()
                .id(("dock", nth))
                .absolute()
                .left(px(left))
                .bottom(px(AIR))
                .size(px(size))
                .occlude()
                .cursor_pointer()
                .children(pieces)
                .when(self.is_open(item), |icon| {
                    icon.child(row().absolute().left_0().right_0().bottom(px(-6.0)).justify_center().child(dot(0.28, colours().accent)))
                })
                .on_hover(cx.listener(move |desk, is_over: &bool, _, cx| {
                    desk.dock.grows[nth].go(*is_over);
                    cx.notify();
                }))
                .on_click(cx.listener(move |desk, _, _, cx| desk.press_dock(item, cx)))
        });
        let dock = at_rect(div(), at)
            .when(shelf > 0.0, |dock| dock.occlude().child(surface(false).absolute().inset_0().shadow(shadow()).opacity(shelf)))
            .children(icons);
        Some(dock.into_any_element())
    }

    // ---- for the self-check ----

    pub fn dock_is_out(&self) -> bool {
        self.dock.out.now() == 1.0
    }

    pub fn dock_is_away(&self) -> bool {
        self.dock.out.now() == 0.0
    }

    // The middle of one of them, in the window.
    pub fn dock_spot(&self, nth: usize) -> (f32, f32) {
        let at = self.dock_at();
        (at.x + RIM + AIR + (ICON + APART) * nth as f32 + ICON / 2.0, at.y + RIM + at.h / 2.0)
    }
}
