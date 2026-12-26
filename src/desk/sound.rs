// What can be heard from here. The brain is told of it and says how loud each should be, and the page sets that itself.

use bombers_shared::sound::{press_in_page, tell_page};
use bombers_shared::{GAMES, Press, Sound, SoundKind};

use super::*;

impl Desk {
    // A console's games are counted apart from those that are pages.
    fn sound_id(&self) -> String {
        if self.is_on_console() { format!("console:{}", self.game.id) } else { self.game.id.clone() }
    }

    // Said again whenever it changes.
    pub(super) fn say_sounds(&mut self) {
        let game = self.game_is_open.then(|| Sound {
            id: self.sound_id(),
            name: self.game.name.clone(),
            kind: SoundKind::Game,
            section: Some(GAMES.into()),
            is_playing: self.game_plays,
            has_music: false,
            song: None,
            can: if self.is_on_console() { vec![Press::Play, Press::Pause] } else { Vec::new() },
        });
        self.brain.say_sounds(game.into_iter().chain(self.table.sound()).chain(self.sounds_of_added()).collect());
        self.tell_level();
    }

    // A page is silent until it is told, and only told again when it has changed.
    pub(super) fn tell_level(&mut self) {
        self.tell_table_level();
        let Some(level) = self.brain.level(&self.sound_id()).filter(|_| self.game_is_open) else { return };
        if self.is_on_console() {
            return self.tell_console_level(level);
        }
        if !self.game_hears {
            return;
        }
        let told = tell_page(level, self.brain.state.mixer.speakers.as_deref());
        if self.game_told.as_ref() != Some(&told) {
            play::order(Order::Run(told.clone()));
            self.game_told = Some(told);
        }
    }

    // Its page has loaded, or loaded again.
    pub(super) fn game_wants_level(&mut self) {
        (self.game_hears, self.game_told) = (true, None);
        self.tell_level();
    }

    pub(super) fn game_plays(&mut self, plays: bool) {
        self.game_plays = plays;
        self.say_sounds();
    }

    pub(super) fn game_opens(&mut self, on: bool) {
        self.game_is_open = on;
        if !on {
            (self.game_hears, self.game_plays, self.game_told) = (false, false, None);
            (self.old_saves, self.opening) = (None, None);
        }
        self.say_sounds();
    }

    pub(super) fn press_sound(&self, id: &str, press: Press) {
        if !self.game_is_open || id != self.sound_id() {
            return;
        }
        match press {
            _ if !self.is_on_console() => play::order(Order::Run(press_in_page(press))),
            // Behind Bombers it waits anyway, and going back to it lets it go on.
            Press::Play | Press::Pause if self.stage == Stage::Game => self.pause_console(press == Press::Pause),
            _ => {}
        }
    }

    // ---- for the self-check ----

    // What the game was last told, and whether anything of it can be heard.
    pub fn game_sound(&self) -> (Option<&str>, bool) {
        (self.game_told.as_deref(), self.game_plays)
    }
}
