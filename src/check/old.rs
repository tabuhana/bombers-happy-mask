// Whether a game starts from what it had saved in the Bombers from before, and no other game hears of it.

use super::*;

const HAD: &str = "candy-stack";
const BEST: u32 = 43_210;
const HAD_NOTHING: &str = "pinball";

// In the folder where the brain of a check looks for the Bombers from before.
pub(super) fn lay_out(home: &std::path::Path) -> anyhow::Result<()> {
    let game = home.join("old/games").join(HAD);
    std::fs::create_dir_all(&game)?;
    std::fs::write(game.join("records.json"), serde_json::json!({ "best": BEST }).to_string())?;
    Ok(())
}

impl Check<'_> {
    pub(super) async fn old_saves(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.until("it says that something came over from the old Bombers", 9000, |desk| desk.notices().len() == 1).await?;
        self.wait(600).await;
        self.picture("s5-a-game-came-over")?;
        self.ask(|desk, cx| desk.notices().first().map(|one| one.nth).into_iter().for_each(|nth| desk.done_with(nth, cx)))?;

        // Bombers' own games keep what they save side by side, so what this one saved in an earlier check can go from here.
        self.plays(HAD_NOTHING).await?;
        let kept = format!("Object.keys(localStorage).filter((key) => key.startsWith('fuse:{HAD}:'))");
        let had = self.page_says(&format!("{kept}.forEach((key) => localStorage.removeItem(key)); String(window.__FUSE_OLD__)")).await?;
        self.tell(&format!("a game that had nothing there is given nothing: {had}"), had == "\"undefined\"");
        self.ends().await?;

        self.plays(HAD).await?;
        let had = self.page_says("window.__FUSE_OLD__").await?;
        self.tell(&format!("one that had something is given it: {had}"), had == format!(r#"{{"records":{{"best":{BEST}}}}}"#));
        self.wait(1500).await;
        play::order(Order::Picture(shots().join("s6-with-its-old-best.png")));
        self.wait(700).await;
        let best = self.page_says(&format!("localStorage.getItem('fuse:{HAD}:best')")).await?;
        let knows = std::fs::read_to_string(crate::here().join("../games").join(HAD).join("assets/lib.js"))?.contains("FuseCarry");
        let reads = std::fs::read_to_string(crate::here().join("../games/engines/3d/assets/fuse.js"))?.contains("__FUSE_OLD__");
        if knows && reads {
            self.tell(&format!("and goes on from its old best: {best}"), best == format!("\"{BEST}\""));
        } else {
            self.tell("NOT CHECKED: this Fuse doesn't read it yet", false);
        }
        self.ends().await?;

        self.plays(HAD_NOTHING).await?;
        let had = self.page_says("String(window.__FUSE_OLD__)").await?;
        self.tell(&format!("the next one is given nothing of it: {had}"), had == "\"undefined\"");
        self.ends().await
    }

    async fn plays(&mut self, id: &str) -> anyhow::Result<()> {
        self.ask(|desk, cx| desk.play(id, cx))?;
        self.until(&format!("{id} opens"), 12000, Desk::is_in_game).await?;
        self.wait(600).await;
        Ok(())
    }

    async fn ends(&mut self) -> anyhow::Result<()> {
        self.ask(|desk, cx| desk.press_mark(cx))?;
        self.until("and ends", 3000, |desk| desk.is_home() && !desk.has_game()).await
    }

    pub(super) async fn page_says(&mut self, script: &str) -> anyhow::Result<String> {
        self.ask(|desk, _| desk.page_said = None)?;
        play::order(Order::Ask(script.into()));
        for _ in 0..100 {
            if let Some(said) = self.ask(|desk, _| desk.page_said.take())? {
                return Ok(said);
            }
            self.wait(20).await;
        }
        anyhow::bail!("the page doesn't answer")
    }
}
