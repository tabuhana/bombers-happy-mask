// What can be heard from here. The brain is told of it and says how loud each should be, and the page sets that itself.

use bombers_shared::sound::{press_in_page, tell_page};
use bombers_shared::{Press, Sound, SoundKind};

use super::*;

impl Desk {
    // Said again whenever it changes.
    pub(super) fn say_sounds(&mut self) {
        let game = self.game_is_open.then(|| Sound {
            id: GAME.into(),
            name: GAME_NAME.into(),
            kind: SoundKind::Game,
            is_playing: self.game_plays,
            has_music: false,
            song: None,
            can: Vec::new(),
        });
        self.brain.say_sounds(game.into_iter().collect());
        self.tell_level();
    }

    // A page is silent until it is told, and only told again when it has changed.
    pub(super) fn tell_level(&mut self) {
        let Some(level) = self.brain.level(GAME).filter(|_| self.game_hears) else { return };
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
        }
        self.say_sounds();
    }

    pub(super) fn press_sound(&self, id: &str, press: Press) {
        if id == GAME && self.game_is_open {
            play::order(Order::Run(press_in_page(press)));
        }
    }

    // ---- for the self-check ----

    // What the game was last told, and whether anything of it can be heard.
    pub fn game_sound(&self) -> (Option<&str>, bool) {
        (self.game_told.as_deref(), self.game_plays)
    }
}
