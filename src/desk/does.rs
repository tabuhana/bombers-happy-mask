// Between the window and Bombers' brain: following what is chosen there, and doing what is the window's to do, whether a key was
// pressed for it here or another program asked.

use bombers_shared::{By, Do, Heard, Wrong};
use gpui::AnyWindowHandle;

use super::home::Tab;
use super::*;
use crate::brain::News as Said;
use crate::theme::Theme;

// Its answer goes out first, and what was typed last is kept.
const LEAVES_AFTER: Duration = Duration::from_millis(120);

impl Desk {
    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.keep_all_books(cx);
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(LEAVES_AFTER).await;
            cx.update(|cx| cx.quit());
        })
        .detach();
    }

    pub(super) fn hear_brain(&mut self, heard: Heard, cx: &mut Context<Self>) {
        let was_here = self.brain.is_here;
        match self.brain.hear(heard) {
            Said::Changed => {}
            Said::Nothing => return,
            Said::Wrote(n, ids) => {
                self.hear_wrote(n, ids, cx);
                return cx.notify();
            }
            Said::Notice(notice) => {
                return self.hear_notice(notice, cx);
            }
            Said::OldSaves(n, saves) => return self.old_saves_came(n, saves),
            Said::Do(n, what) => return self.answer(n, &what, cx),
            Said::Mixed => {
                self.tell_level();
                self.brain.keep_copy(cx.background_executor());
                return cx.notify();
            }
            Said::Seen(see) => {
                self.hear_seen(&see, cx);
                return cx.notify();
            }
            Said::Press(id, press) => return self.press_sound(&id, press),
            Said::Show => return self.with_window(cx, |window| window.activate_window()),
            Said::Quit => return self.leave(cx),
            Said::Done(n, trouble) => {
                self.forget_written(n, cx);
                self.old_saves_answered(n, cx);
                if !self.lock_answered(n, trouble.as_deref(), cx)
                    && let Some(trouble) = trouble
                {
                    self.say(trouble);
                }
            }
            Said::Lost(why) if was_here => {
                self.forget_all_written(cx);
                self.lock_unanswered();
                self.old_saves_unanswered(cx);
                eprintln!("{why}");
                self.say("Bombers stopped, and is being started again");
            }
            // It says so every second.
            Said::Lost(_) => return,
        }
        if self.brain.is_here {
            self.ask_for_old_saves(cx);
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
        crate::region::follow(crate::region::Region::of(&state.chosen));
        self.tell_own_keys();
        self.read_app_pictures(cx);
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

    // These two work in a game too, where the keys are the game's.
    pub(super) fn tell_own_keys(&mut self) {
        let key = |id| play::Key::read(&self.brain.state.chosen.key_of(&Do::new(id))?.to_string());
        play::order(Order::OwnKeys { back: key("game"), lock: key("lock") });
        self.tell_page_keys();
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
            Ok(By::Bombers) if self.opens_added(&what, cx) => return,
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
        if !self.brain.state.lock.shows_anything() && !matches!(what.id.as_str(), "screensaver" | "minimize" | "maximize" | "close-window") {
            return Some("Bombers is locked".into());
        }
        // What is asked for has to be seen.
        if self.saver.has_window() && what.id != "screensaver" {
            self.show_saver(false, cx);
        }
        let pane = self.in_use.filter(|_| self.is_in_panes());
        let no = |why: &str| Some(why.to_owned());
        match what.id.as_str() {
            "home" if self.stage == Stage::Bombers && self.is_at_games() => {
                self.look_at(View::Home);
                self.leave_games(cx);
            }
            "home" => {
                self.leave_menu(cx);
                self.look_at(View::Home);
                self.back(false, cx);
            }
            "open" => {
                self.leave_menu(cx);
                self.back(false, cx);
                match what.with.as_deref().map(Screen::of) {
                    Some(Some(screen)) => self.open(screen, None, cx),
                    Some(None) => return no("That can’t be opened here"),
                    None => self.open_nothing_yet(cx),
                }
            }
            "start" if !self.opens_added(what, cx) => return no("That app isn’t on this PC any more"),
            "start" => {}
            "play" => match what.with.as_deref() {
                None if self.stage != Stage::Bombers => return no("Leave the game first"),
                None => self.show_games(true, cx),
                Some(id) => match self.menu.game(id).cloned() {
                    None => return no("That game isn’t on this PC"),
                    Some(game) if self.stage != Stage::Bombers && game != self.game => return no("Leave the game first"),
                    Some(game) => self.to_game(game, cx),
                },
            },
            "game" => self.swap(cx),
            "panes" if self.tree.is_none() => return no("Nothing is open"),
            "panes" => self.press_panes(cx),
            "close" if !self.is_home() => self.back(true, cx),
            "close" if self.is_at_games() => self.step_out_of_games(cx),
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
            "wallpaper" if self.stage != Stage::Bombers => return no("Leave the game first"),
            "wallpaper" => {
                self.leave_menu(cx);
                self.show_walls(!self.walls.round.out.on, cx);
            }
            "volume" | "mute" | "speakers" => {
                self.back(false, cx);
                self.put_panels_away(cx);
                self.show_volume(true, cx);
            }
            "undo" | "redo" if self.step_in_books(what.id == "redo", cx) || self.step_in_parts(what.id == "redo", cx) => {}
            "undo" | "redo" if !self.is_arranging() => return no("Arrange Home first"),
            "undo" | "redo" => {
                if !self.step_back(what.id == "redo", cx) {
                    return no(if what.id == "redo" { "There is nothing to redo" } else { "There is nothing to undo" });
                }
            }
            "apps" if self.stage != Stage::Bombers => return no("Leave the game first"),
            "apps" => self.show_apps(!self.apps.out.on, cx),
            "keys" if self.stage != Stage::Bombers => return no("The keys are the game’s now"),
            "keys" => {
                let on = !self.keys.out.on;
                self.put_panels_away(cx);
                self.show_keys(on, cx);
            }
            "theme" if self.stage != Stage::Bombers => return no("Leave the game first"),
            "theme" => self.show_picker(!self.picker.round.out.on, cx),
            "locks" if self.stage != Stage::Bombers => return no("Leave the game first"),
            "locks" => {
                let on = !self.locks.out.on;
                self.put_panels_away(cx);
                self.show_locks(on, cx);
            }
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
            "close-window" => self.leave(cx),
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
        self.leave_menu(cx);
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

    pub fn press_for_check(&mut self, id: &str, cx: &mut Context<Self>) {
        self.press_for(Do::new(id), cx);
    }

    pub fn is_at_the_games(&self) -> bool {
        self.is_at_games()
    }

    pub fn brain(&self) -> &Brain {
        &self.brain
    }

    pub fn themes(&self) -> &[Theme] {
        &self.dress.themes
    }
}
