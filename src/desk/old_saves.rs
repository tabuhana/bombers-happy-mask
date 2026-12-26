// What a game had saved in the Bombers from before. It is asked for before the game opens, because the game starts from it only as
// long as it has saved nothing here. The kit's games have kept theirs all along, so they aren't asked about.

use std::collections::BTreeMap;

use bombers_shared::Ask;
use serde_json::Value;

use super::*;

#[derive(Default)]
pub(super) struct OldSaves {
    // What the brain was asked as. None while it isn't there to be asked.
    asked: Option<u64>,
    found: BTreeMap<String, Value>,
}

impl Desk {
    pub(super) fn open_game(&mut self, cx: &mut Context<Self>) {
        if self.game.is_ours() {
            self.old_saves = Some(OldSaves::default());
            self.ask_for_old_saves(cx);
        } else {
            self.load_game(None, cx);
        }
    }

    // It always answers, so only its being away has an end.
    pub(super) fn ask_for_old_saves(&mut self, cx: &mut Context<Self>) {
        let Some(old) = self.old_saves.as_mut().filter(|old| old.asked.is_none()) else { return };
        let game = self.game.id.clone();
        old.asked = self.brain.ask_for(|n| Ask::OldSaves { n, game });
        self.opening = old.asked.is_none().then(|| {
            cx.spawn(async move |desk, cx| {
                cx.background_executor().timer(LONGEST_WAIT).await;
                let _ = desk.update(cx, |desk, cx| desk.load_with_old_saves(cx));
            })
        });
    }

    pub(super) fn old_saves_came(&mut self, n: u64, saves: BTreeMap<String, Value>) {
        if let Some(old) = self.old_saves.as_mut().filter(|old| old.asked == Some(n)) {
            old.found = saves;
        }
    }

    // It has said all there is.
    pub(super) fn old_saves_answered(&mut self, n: u64, cx: &mut Context<Self>) {
        if self.old_saves.as_ref().is_some_and(|old| old.asked == Some(n)) {
            self.load_with_old_saves(cx);
        }
    }

    // Whoever comes back in its place is asked again.
    pub(super) fn old_saves_unanswered(&mut self, cx: &mut Context<Self>) {
        if let Some(old) = &mut self.old_saves {
            old.asked = None;
            self.ask_for_old_saves(cx);
        }
    }

    fn load_with_old_saves(&mut self, cx: &mut Context<Self>) {
        let found = self.old_saves.take().map(|old| old.found).filter(|found| !found.is_empty());
        self.load_game(found.and_then(|found| serde_json::to_string(&found).ok()), cx);
    }

    // It is shown when it has drawn, or when that takes too long.
    fn load_game(&mut self, old: Option<String>, cx: &mut Context<Self>) {
        self.run_game(Runner::Open(old));
        self.opening = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(LONGEST_WAIT).await;
            let _ = desk.update(cx, |desk, cx| {
                desk.game_drew |= desk.stage == Stage::Waiting;
                cx.notify();
            });
        }));
    }
}
