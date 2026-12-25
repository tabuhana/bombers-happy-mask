// Between the window and Bombers' brain: following what is chosen there, and doing what is the window's to do, whether a key was
// pressed for it here or another program asked.

use bombers_shared::{By, Do, Heard, Wrong};
use gpui::AnyWindowHandle;

use super::home::Tab;
use super::*;
use crate::brain::News as Said;
use crate::theme::Theme;

// Its answer goes out first.
const LEAVES_AFTER: Duration = Duration::from_millis(120);

fn leave(cx: &mut Context<Desk>) {
    cx.spawn(async move |_, cx| {
        cx.background_executor().timer(LEAVES_AFTER).await;
        cx.update(|cx| cx.quit());
    })
    .detach();
}

impl Desk {
    pub(super) fn hear_brain(&mut self, heard: Heard, cx: &mut Context<Self>) {
        let was_here = self.brain.is_here;
        match self.brain.hear(heard) {
            Said::Changed => {}
            Said::Do(n, what) => return self.answer(n, &what, cx),
            Said::Mixed => {
                self.tell_level();
                self.brain.keep_copy(cx.background_executor());
                return cx.notify();
            }
            Said::Press(id, press) => return self.press_sound(&id, press),
            Said::Show => return self.with_window(cx, |window| window.activate_window()),
            Said::Quit => return leave(cx),
            Said::Done(trouble) => {
                if let Some(trouble) = trouble {
                    self.say(trouble);
                }
            }
            Said::Lost(why) if was_here => {
                eprintln!("{why}");
                self.say("Bombers stopped, and is being started again");
            }
            // It says so every second.
            Said::Lost(_) => return,
        }
        self.tell_level();
        self.follow(cx);
        cx.notify();
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        if !self.brain.is_settled() {
            return;
        }
        let state = &self.brain.state;
        let (settings, themes) = (Settings::of(&state.chosen), Theme::all(&state.themes));
        let new = state.chosen.troubles.iter().find(|trouble| !self.troubles.contains(trouble)).cloned();
        self.troubles = state.chosen.troubles.clone();
        play::order(Order::GameKey(self.game_key()));
        self.brain.keep_copy(cx.background_executor());
        if let Some(trouble) = new {
            self.say(trouble);
        }
        let is_done_trying = self.is_done_trying();
        let themes_changed = self.dress.themes != themes;
        if themes_changed || self.settings != settings || is_done_trying {
            let was_3d = self.settings.in_3d;
            (self.dress.themes, self.settings) = (themes, settings);
            if self.settings.in_3d != was_3d {
                self.home_is_seen(cx);
            }
            if themes_changed {
                self.draw_theme_cards();
            }
            self.dress_up(cx, false);
        }
    }

    // It works in a game too, where the keys are the game's.
    pub(super) fn game_key(&self) -> Option<play::Key> {
        let key = self.brain.state.chosen.key_of(&Do::new("game"))?;
        play::Key::read(&key.to_string())
    }

    pub(super) fn choose_it(&mut self, what: Do, cx: &mut Context<Self>) {
        self.brain.choose(what);
        if !self.brain.is_here {
            self.say("Bombers isn’t on. This waits until it is");
        }
        cx.notify();
    }

    pub(super) fn answer(&mut self, n: u64, what: &Do, cx: &mut Context<Self>) {
        let trouble = self.does(what, cx);
        self.brain.answer(n, trouble);
    }

    // A key was pressed for it.
    pub(super) fn press_for(&mut self, what: Do, cx: &mut Context<Self>) {
        let trouble = match what.check(&self.brain.state.list).map(|thing| thing.by) {
            Ok(By::Bombers) => return self.choose_it(what, cx),
            // Not told which one, it shows what there is.
            Ok(By::Look) | Err(Wrong::Unfinished(_)) => self.does(&what, cx),
            Err(why) => Some(why.to_string()),
        };
        if let Some(trouble) = trouble {
            self.say(trouble);
        }
    }

    // What comes back is why it couldn't be done.
    fn does(&mut self, what: &Do, cx: &mut Context<Self>) -> Option<String> {
        cx.notify();
        // What is asked for has to be seen.
        if self.saver.has_window() && what.id != "screensaver" {
            self.show_saver(false, cx);
        }
        let in_panes = self.stage == Stage::Bombers && self.view == View::Panes;
        let pane = self.in_use.filter(|_| in_panes);
        let no = |why: &str| Some(why.to_owned());
        match what.id.as_str() {
            "home" => {
                self.look_at(View::Home);
                self.back(false, cx);
            }
            "open" => {
                self.back(false, cx);
                match what.with.as_deref().map(Screen::of) {
                    Some(Some(screen)) => self.open(screen, None, cx),
                    Some(None) => return no("That can’t be opened here"),
                    None => self.open_nothing_yet(cx),
                }
            }
            "play" => self.to_game(cx),
            "game" => self.swap(cx),
            "panes" if self.tree.is_none() => return no("Nothing is open"),
            "panes" => self.press_panes(cx),
            "close" if !self.is_home() => self.back(true, cx),
            "close" => match pane {
                Some(pane) => self.close(pane, cx),
                None => return no("Nothing is open"),
            },
            "split" => match pane {
                Some(pane) => self.split(pane, cx),
                None => return no("Open something first"),
            },
            "expand" => match pane {
                Some(pane) if self.expand_key.on => self.expand(pane, cx),
                Some(_) => return no("It has all the room already"),
                None => return no("Open something first"),
            },
            "arrange" if self.is_arranging() => self.arrange_home(false, cx),
            "arrange" => self.to_board(self.in_3d(), cx),
            "widgets" => self.show_tab(Tab::Widgets, cx),
            "pictures" => self.show_tab(Tab::Pictures, cx),
            "wallpaper" => self.show_tab(Tab::Wallpaper, cx),
            "volume" | "mute" | "speakers" => {
                self.back(false, cx);
                self.show_volume(true, cx);
            }
            "undo" | "redo" if !self.is_arranging() => return no("Arrange Home first"),
            "undo" | "redo" => {
                if !self.step_back(what.id == "redo", cx) {
                    return no(if what.id == "redo" { "There is nothing to redo" } else { "There is nothing to undo" });
                }
            }
            "keys" if self.stage != Stage::Bombers => return no("The keys are the game’s now"),
            "keys" => {
                self.show_picker(false, cx);
                self.show_keys(!self.keys.out.on, cx);
            }
            "theme" if self.stage != Stage::Bombers => return no("Leave the game first"),
            "theme" => self.show_picker(!self.picker.out.on, cx),
            "screensaver" if self.stage != Stage::Bombers => return no("Leave the game first"),
            "screensaver" => self.show_saver(true, cx),
            "bottom-bar" if !self.has_dock() => return no("There is no bar at the bottom here"),
            "bottom-bar" => self.call_dock(!self.dock_is_called(), cx),
            "minimize" => self.with_window(cx, |window| {
                let done = crate::handle_of(window).map(play::put_away);
                done.unwrap_or_else(|error| eprintln!("{error}"));
            }),
            "maximize" => self.with_window(cx, |window| {
                let done = crate::handle_of(window).map(play::fill_screen);
                done.unwrap_or_else(|error| eprintln!("{error}"));
            }),
            "close-window" => leave(cx),
            // One of the settings, not told what to be.
            _ => self.show_tab(Tab::Theme, cx),
        }
        None
    }

    fn with_window(&self, cx: &mut Context<Self>, does: impl FnOnce(&mut Window) + 'static) {
        let window: AnyWindowHandle = self.window;
        cx.defer(move |cx| {
            if let Err(error) = window.update(cx, |_, window, _| does(window)) {
                eprintln!("the window can't be reached: {error}");
            }
        });
    }

    // A pane that asks what to open in it.
    fn open_nothing_yet(&mut self, cx: &mut Context<Self>) {
        self.look_at(View::Panes);
        match self.in_use {
            Some(id) => self.split(id, cx),
            None => {
                self.add(None, None, None, cx);
                self.arrange(false);
            }
        }
    }

    // Home, unlocked: the flat one, unless it is said to stay in 3D.
    pub(super) fn to_board(&mut self, stays: bool, cx: &mut Context<Self>) {
        self.look_at(View::Home);
        self.back(false, cx);
        if self.in_3d() && !stays {
            self.see_home(false, cx);
        }
        self.arrange_home(true, cx);
    }

    // ---- for the self-check ----

    // The brain has it just as it is worn.
    pub fn is_kept(&self) -> bool {
        self.brain.is_here && self.brain.is_settled() && Settings::of(&self.brain.state.chosen) == self.settings
    }

    pub fn brain(&self) -> &Brain {
        &self.brain
    }

    pub fn themes(&self) -> &[Theme] {
        &self.dress.themes
    }
}
