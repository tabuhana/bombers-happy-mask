// Every game once, the way somebody plays them one after the other: from the desk into the menu, on to the next one, into it, a few
// seconds of playing, back to the menu, into the same one again, and back.

use super::*;

// The title, playing, or what lies over the game. The kit's own games keep it to themselves, but not which screen is up.
const AT: &str = "typeof state === 'string' ? state : document.querySelector('.screen.show')?.id ?? 'playing'";
const LISTENS: &str = "window.__wrong = []; addEventListener('error', (event) => __wrong.push(event.message)); \
    addEventListener('unhandledrejection', (event) => __wrong.push(String(event.reason?.message ?? event.reason)));";
// The key that is chosen in its menu, or the first one of the next.
const RETURN: &str = "for (const kind of ['keydown', 'keyup']) (document.activeElement ?? document.body).dispatchEvent(\
    new KeyboardEvent(kind, { key: 'Enter', code: 'Enter', bubbles: true, cancelable: true }));";
const FIRST: &str = "document.querySelector('#title .menu button').click();";
// One clip and one cover, the way Songless fetches them. Nothing is played.
const FETCHES: &str = "window.__got = []; Fuse.read('songs.json').then(JSON.parse).then(([song]) => { \
    for (const [what, url] of [['a clip', song.preview], ['a cover', song.art]]) { const began = performance.now(); \
    Fuse.download(url).then((bytes) => __got.push(`${what}: ${bytes.byteLength > 1000 ? 'ok' : 'empty'}, ${Math.round(performance.now() - began)} ms`), \
    (error) => __got.push(`${what}: ${error}`)); } });";

impl Check<'_> {
    pub(super) async fn every_game(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        let chosen = |desk: &Desk| {
            let (games, nth) = desk.menu_games();
            games.get(nth).cloned().unwrap_or_default()
        };
        self.press("f10").await?;
        self.at_desk("f10 brings the desk", 9000).await?;
        self.press("enter").await?;
        self.until("return goes into the computer", 5000, |desk| desk.menu_is_out() && desk.faces_are_drawn()).await?;
        self.press("home").await?;
        let (games, _) = self.ask(|desk, _| desk.menu_games())?;
        self.tell(&format!("{} games", games.len()), games.len() == 23);
        // `--only=chess --times=30` goes in and out of one of them, again and again.
        let word = |name: &str| std::env::args().find_map(|word| Some(word.strip_prefix(name)?.to_owned()));
        let (only, times) = (word("--only="), word("--times=").and_then(|times| times.parse().ok()).unwrap_or(1));
        for (nth, id) in games.iter().enumerate() {
            if only.as_ref().is_some_and(|only| only != id) {
                if nth > 0 {
                    self.press("right").await?;
                }
                continue;
            }
            if nth > 0 {
                self.press("right").await?;
            }
            self.until(&format!("{id} is chosen"), 1500, |desk| desk.menu_is_out() && chosen(desk) == *id).await?;
            self.wait(300).await;
            self.ask(|desk, _| desk.paces.clear())?;
            self.press("enter").await?;
            self.until(&format!("{id} opens"), 12000, |desk| desk.is_in_game() && desk.game_now() == Some(id.as_str())).await?;
            // What is seen first is the game, not the page it is still built on.
            play::order(Order::Picture(shots().join(format!("every-{nth:02}-{id}-0.png"))));
            play::order(Order::Run(LISTENS.into()));
            self.wait(1500).await;
            play::order(Order::Picture(shots().join(format!("every-{nth:02}-{id}-a.png"))));
            self.wait(500).await;
            let mut now = String::new();
            for press in [RETURN, RETURN, RETURN, FIRST] {
                if press == FIRST {
                    eprintln!("[test] {id}: return doesn't play it, its first key does");
                }
                play::order(Order::Run(press.into()));
                self.wait(700).await;
                now = self.page_says(AT).await.unwrap_or_else(|error| error.to_string());
                if now == "\"playing\"" {
                    break;
                }
            }
            self.tell(&format!("{id} is played: {now}"), now == "\"playing\"");
            self.wait(2500).await;
            play::order(Order::Picture(shots().join(format!("every-{nth:02}-{id}-b.png"))));
            self.wait(500).await;
            if id == "songless" {
                play::order(Order::Run(FETCHES.into()));
                let mut got = String::new();
                for _ in 0..40 {
                    self.wait(500).await;
                    got = self.page_says("__got.join(' and ')").await.unwrap_or_else(|error| error.to_string());
                    if got.matches(':').count() == 2 {
                        break;
                    }
                }
                self.tell(&format!("a clip and a cover come from the internet: {got}"), got.matches(": ok").count() == 2);
            }
            let wrong = self.page_says("__wrong.join(' | ')").await.unwrap_or_else(|error| error.to_string());
            self.tell(&format!("{id} has no trouble: {wrong}"), wrong == "\"\"");
            play::order(Order::PressBack);
            self.until(&format!("f10 inside {id} brings the menu"), 3000, |desk| desk.menu_is_out() && desk.is_home()).await?;
            self.now("on the same game, which waits", |desk| chosen(desk) == *id && desk.game_now() == Some(id.as_str()))?;
            for _ in 0..times {
                self.press("f10").await?;
                self.until(&format!("and {id} goes on"), 3000, Desk::is_in_game).await?;
                if !self.ask(|desk, _| desk.is_in_game())? {
                    eprintln!("[test] nobody typed for {} s, {}, {}", play::idle().as_secs(), self.ask(|desk, _| desk.why_no_game())?, play::keyboard_is());
                    // Into a page that is hidden it would come late, and undo the next one.
                    continue;
                }
                self.wait(300).await;
                play::order(Order::PressBack);
                self.until("and back once more", 3000, |desk| desk.menu_is_out() && desk.is_home()).await?;
            }
        }
        self.press("escape").await?;
        self.at_desk("escape leads to the desk", 3000).await?;
        self.press("escape").await?;
        self.until("and to Home", 4000, |desk| desk.table_is_away() && desk.is_at_home()).await?;
        play::leave_keyboard();
        Ok(())
    }
}
