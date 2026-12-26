// What the built-in parts write in the user's notes. Bombers keeps them, and says what changed to all who look (see sees.rs).

use std::collections::{BTreeMap, BTreeSet};

use bombers_shared::Ask;
use bombers_shared::parts::{Timing, Write};
use bombers_shared::see::See;
use gpui::KeyDownEvent;

use super::*;

pub(super) const NOT_HERE: &str = "Bombers isn’t on, so this can’t be kept";

// The ids are in the order of what was written, with none for a change that made nothing. Without any it couldn't be written.
type Then = Box<dyn FnOnce(&mut Desk, Option<Vec<Option<String>>>, &mut Context<Desk>)>;

// What goes on once that is known, by the number it was asked with.
#[derive(Default)]
pub(super) struct Written(BTreeMap<u64, Then>);

impl Desk {
    // Together or not at all, and one undo takes it back. Whether it was heard: without that, what was typed has to stay.
    pub fn write(&mut self, all: Vec<Write>) -> bool {
        self.ask_brain(|n| Ask::Write { n, all }).is_some()
    }

    pub fn write_then(&mut self, all: Vec<Write>, then: impl FnOnce(&mut Desk, Option<Vec<Option<String>>>, &mut Context<Desk>) + 'static, cx: &mut Context<Self>) {
        match self.ask_brain(|n| Ask::Write { n, all }) {
            Some(n) => drop(self.written.0.insert(n, Box::new(then))),
            None => then(self, None, cx),
        }
    }

    pub fn take_back(&mut self, again: bool) -> bool {
        self.ask_brain(|n| Ask::TakeBack { n, again }).is_some()
    }

    pub fn time(&mut self, to: Timing) -> bool {
        self.ask_brain(|n| Ask::Time { n, to }).is_some()
    }

    fn ask_brain(&mut self, ask: impl FnOnce(u64) -> Ask) -> Option<u64> {
        let n = self.brain.ask_for(ask);
        if n.is_none() {
            self.say(NOT_HERE);
        }
        n
    }

    pub(super) fn hear_wrote(&mut self, n: u64, ids: Vec<Option<String>>, cx: &mut Context<Self>) {
        if let Some(then) = self.written.0.remove(&n) {
            then(self, Some(ids), cx);
        }
    }

    // It is over, also when it couldn't be done.
    pub(super) fn forget_written(&mut self, n: u64, cx: &mut Context<Self>) {
        if let Some(then) = self.written.0.remove(&n) {
            then(self, None, cx);
        }
    }

    pub(super) fn forget_all_written(&mut self, cx: &mut Context<Self>) {
        for (_, then) in std::mem::take(&mut self.written.0) {
            then(self, None, cx);
        }
    }
}

// Which of the built-in parts has the keys, and whether it is the small one from the bar. Each of them keeps what is picked and typed
// once, however many panes show it.
impl Desk {
    pub(super) fn part_in_use(&self) -> Option<(Screen, bool)> {
        if let Some(screen) = self.flap.is_of() {
            return Some((screen, true));
        }
        let pane = self.panes.iter().find(|pane| Some(pane.id) == self.in_use && pane.closed.is_none())?;
        let screen = pane.screen.filter(|screen| self.is_in_panes() && self.shows_screen(*screen))?;
        Some((screen, false))
    }

    pub fn is_part_in_use(&self, screen: Screen) -> bool {
        self.part_in_use() == Some((screen, false))
    }

    pub(super) fn parts_see(&self, screens: &BTreeSet<Screen>, cx: &App) -> Vec<See> {
        let is_whole = self.view == View::Panes;
        let mut sees = self.flaps_see(cx);
        for screen in screens {
            sees.extend(match screen {
                Screen::Moods => self.moods_see(is_whole),
                Screen::Habits => self.habits_see(is_whole),
                Screen::Calendar => self.calendar_see(is_whole, cx),
                Screen::Clock => self.clock_see(is_whole, cx),
                Screen::Money => self.money_see(is_whole, cx),
                Screen::Fitness => self.fitness_see(is_whole),
                Screen::Weather => self.weather_sees(is_whole),
                _ => Vec::new(),
            });
        }
        sees
    }

    pub(super) fn press_in_parts(&mut self, press: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        if self.press_in_flap(press, cx) {
            return true;
        }
        let (key, keys) = (press.keystroke.key.as_str(), press.keystroke.modifiers);
        // While letters are typed it is theirs.
        if keys.control && !keys.alt && matches!(key, "z" | "y") && self.parts_want(cx).is_none() {
            return self.step_in_parts(key == "y" || keys.shift, cx);
        }
        match self.part_in_use() {
            Some((Screen::Moods, is_small)) => self.press_in_moods(press, is_small, cx),
            Some((Screen::Habits, _)) => self.press_in_habits(press, cx),
            Some((Screen::Calendar, false)) => self.press_in_calendar(press, cx),
            Some((Screen::Clock, is_small)) => self.press_in_clock(press, is_small, cx),
            Some((Screen::Money, false)) => self.press_in_money(press, cx),
            Some((Screen::Fitness, false)) => self.press_in_fitness(press, cx),
            Some((Screen::Weather, false)) => self.press_in_weather(press, cx),
            _ => false,
        }
    }

    // What is typed goes there.
    pub(super) fn parts_want(&self, cx: &App) -> Option<FocusHandle> {
        match self.part_in_use()? {
            (Screen::Moods, _) => self.moods_want(cx),
            (Screen::Habits, _) => self.habits_want(cx),
            (Screen::Calendar, false) => self.calendar_wants(cx),
            (Screen::Clock, false) => self.clock_wants(cx),
            (Screen::Money, false) => self.money_wants(cx),
            (Screen::Fitness, false) => self.fitness_wants(cx),
            _ => None,
        }
    }

    pub(super) fn let_go_in_parts(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((screen, is_small)) = self.part_in_use() else { return false };
        let let_go = match screen {
            Screen::Moods => self.let_go_in_moods(cx),
            Screen::Habits => self.let_go_in_habits(cx),
            Screen::Calendar if !is_small => self.let_go_in_calendar(cx),
            Screen::Clock if !is_small => self.let_go_in_clock(cx),
            Screen::Money if !is_small => self.let_go_in_money(cx),
            Screen::Fitness if !is_small => self.let_go_in_fitness(cx),
            _ => false,
        };
        if !let_go && is_small {
            self.show_flap(None, cx);
        }
        let_go || is_small
    }

    // The last thing that was written anywhere in the parts goes back.
    pub(super) fn step_in_parts(&mut self, again: bool, cx: &mut Context<Self>) -> bool {
        let is_part = matches!(self.part_in_use(), Some((Screen::Moods | Screen::Habits | Screen::Calendar | Screen::Clock | Screen::Money | Screen::Fitness, _)));
        if is_part {
            self.take_back(again);
            cx.notify();
        }
        is_part
    }
}
