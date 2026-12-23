// `happy-mask.exe --check` tries the swap by itself, `--check-panes` the panes, and then the window closes.
// The real mouse and keys are left alone.

use std::path::Path;
use std::time::Duration;

use gpui::{App, AsyncWindowContext, Entity, Window};

use crate::desk::Desk;
use crate::play::{self, Mouse, Order};
use crate::screens::Screen;
use crate::tree::Rect;

struct Check<'a> {
    desk: Entity<Desk>,
    cx: &'a mut AsyncWindowContext,
    failed: usize,
}

pub fn run(desk: Entity<Desk>, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let mut check = Check { desk, cx, failed: 0 };
            let panes = std::env::args().any(|word| word == "--check-panes");
            if let Err(error) = if panes { check.panes().await } else { check.swap().await } {
                eprintln!("[check] stopped: {error}");
                check.failed += 1;
            }
            eprintln!("[check] {}", if check.failed == 0 { "ALL PASSED".into() } else { format!("{} FAILED", check.failed) });
            let _ = check.cx.update(|_, cx| cx.quit());
        })
        .detach();
}

impl Check<'_> {
    async fn wait(&mut self, millis: u64) {
        self.cx.background_executor().timer(Duration::from_millis(millis)).await;
    }

    fn ask<T>(&mut self, ask: impl FnOnce(&mut Desk, &mut gpui::Context<Desk>) -> T) -> anyhow::Result<T> {
        let desk = self.desk.clone();
        self.cx.update(|_, cx| desk.update(cx, ask))
    }

    async fn until(&mut self, what: &str, longest: u64, is_so: impl Fn(&Desk) -> bool) -> anyhow::Result<()> {
        for waited in 0..longest / 20 {
            if self.ask(|desk, _| is_so(desk))? {
                self.tell(&format!("{what} ({} ms)", waited * 20), true);
                return Ok(());
            }
            self.wait(20).await;
        }
        self.tell(what, false);
        Ok(())
    }

    fn tell(&mut self, what: &str, fine: bool) {
        eprintln!("[check] {}: {what}", if fine { "ok" } else { "FAILED" });
        self.failed += usize::from(!fine);
    }

    // What GPUI drew, saved from its own scene. The screen is not read.
    fn picture(&mut self, name: &str) -> anyhow::Result<()> {
        #[cfg(feature = "pictures")]
        self.cx.update(|window, _| -> anyhow::Result<()> {
            Ok(window.render_to_image()?.save(shots().join(format!("{name}.png")))?)
        })??;
        #[cfg(not(feature = "pictures"))]
        let _ = name;
        Ok(())
    }

    fn where_is(&mut self, screen: Screen) -> anyhow::Result<Rect> {
        let panes = self.ask(|desk, _| desk.panes())?;
        let found = panes.into_iter().find(|(_, shown, _)| *shown == Some(screen));
        found.map(|(.., at)| at).ok_or_else(|| anyhow::anyhow!("{} is not open", screen.name()))
    }

    async fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        play::order(Order::Mouse(Mouse::Press, from.0, from.1));
        for step in 1..=8 {
            let along = step as f32 / 8.0;
            let at = (from.0 + (to.0 - from.0) * along, from.1 + (to.1 - from.1) * along);
            play::order(Order::Mouse(Mouse::Drag, at.0, at.1));
            self.wait(15).await;
        }
        self.wait(320).await;
    }

    async fn release(&mut self, at: (f32, f32)) {
        play::order(Order::Mouse(Mouse::Release, at.0, at.1));
        self.wait(560).await;
    }

    async fn click(&mut self, at: (f32, f32)) {
        play::order(Order::Mouse(Mouse::Press, at.0, at.1));
        self.release(at).await;
    }

    async fn panes(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(500).await;
        self.ask(|desk, cx| desk.open(Screen::Weather, None, cx))?;
        self.until("opening a pane sends the bar away at once", 520, Desk::bar_is_away).await?;
        for screen in [Screen::Moods, Screen::Food, Screen::Gifts] {
            self.ask(|desk, cx| desk.open(screen, None, cx))?;
            self.wait(520).await;
        }
        let bar = |at: Rect| (at.x + 90.0, at.y + 24.0);
        let key = |at: Rect, from_right: f32| (at.x + at.w - 23.0 - 24.0 * from_right, at.y + 24.0);
        let middle = |at: Rect| (at.x + at.w / 2.0, at.y + at.h / 2.0);
        let near = |a: f32, b: f32| (a - b).abs() < 1.5;

        let old = self.where_is(Screen::Weather)?;
        let line = (old.x + old.w + 4.0, 300.0);
        self.drag(line, (line.0 + 60.0, 320.0)).await;
        self.picture("p1-a-line-held")?;
        self.release((line.0 + 60.0, 320.0)).await;
        let new = self.where_is(Screen::Weather)?;
        self.tell("a line between panes follows the mouse", near(new.w, old.w + 60.0));
        let line = (new.x + new.w + 4.0, 300.0);
        self.drag(line, (1200.0, 300.0)).await;
        self.release((1200.0, 300.0)).await;
        let (food, gifts) = (self.where_is(Screen::Food)?, self.where_is(Screen::Gifts)?);
        self.tell("and stops where a pane would get too small", near(food.w + gifts.w, 520.0));
        let now = self.where_is(Screen::Weather)?;
        let line = (now.x + now.w + 4.0, 300.0);
        self.drag(line, (old.x + old.w + 4.0, 300.0)).await;
        self.release((old.x + old.w + 4.0, 300.0)).await;

        let (weather, moods) = (self.where_is(Screen::Weather)?, self.where_is(Screen::Moods)?);
        self.drag(bar(moods), middle(weather)).await;
        self.picture("p2-carried-onto-another")?;
        self.release(middle(weather)).await;
        let traded = self.where_is(Screen::Moods)? == weather && self.where_is(Screen::Weather)? == moods;
        self.tell("a pane dropped on another trades places with it", traded);

        let moods = self.where_is(Screen::Moods)?;
        let edge = (middle(moods).0, moods.y + moods.h - 40.0);
        let gifts = self.where_is(Screen::Gifts)?;
        self.drag(bar(gifts), edge).await;
        self.picture("p3-carried-to-an-edge")?;
        self.release(edge).await;
        let (moods, gifts) = (self.where_is(Screen::Moods)?, self.where_is(Screen::Gifts)?);
        self.tell("a pane dropped at an edge goes beside", near(moods.x, gifts.x) && near(moods.h, gifts.h) && gifts.y > moods.y);
        self.picture("p4-beside")?;

        let before = self.ask(|desk, _| desk.arrangement())?;
        self.drag(bar(gifts), (gifts.x + 30.0, gifts.y + 60.0)).await;
        self.release((gifts.x + 30.0, gifts.y + 60.0)).await;
        let after = self.ask(|desk, _| desk.arrangement())?;
        self.tell("dropped on itself, nothing changes", before == after);

        self.click(key(gifts, 1.0)).await;
        let size = self.cx.update(|window, _| window.viewport_size())?;
        let big = self.where_is(Screen::Gifts)?;
        self.tell("expand fills the space", near(big.w, f32::from(size.width) - 28.0) && near(big.h, f32::from(size.height) - 28.0));
        self.picture("p5-expanded")?;
        self.click(key(big, 1.0)).await;
        let back = self.where_is(Screen::Gifts)?;
        self.tell("and goes back", back == gifts);

        let weather = self.where_is(Screen::Weather)?;
        self.click(key(weather, 2.0)).await;
        self.picture("p6-split")?;
        let fresh = self.ask(|desk, _| desk.panes())?.into_iter().find(|(_, shown, _)| shown.is_none());
        self.tell("split opens a half to choose for", fresh.is_some());
        if let Some((id, _, at)) = fresh {
            // The middle itself is the gap between two of the choices.
            self.click((middle(at).0 - 56.0, middle(at).1 + 24.0)).await;
            let chosen = self.ask(|desk, _| desk.panes())?.into_iter().any(|(pane, shown, _)| pane == id && shown.is_some());
            self.tell("and the pick opens there", chosen);
            self.picture("p7-chosen")?;
        }
        let small = self.where_is(Screen::Weather)?;
        let count = self.ask(|desk, _| desk.panes().len())?;
        self.click(key(small, 2.0)).await;
        let still = self.ask(|desk, _| desk.panes().len())?;
        self.tell("a pane too small to split stays whole", count == still);

        for left in (0..count).rev() {
            let Some((.., at)) = self.ask(|desk, _| desk.panes())?.pop() else { break };
            self.click(key(at, 0.0)).await;
            let open = self.ask(|desk, _| desk.panes().len())?;
            if open != left {
                self.tell("the x closes a pane", false);
            }
        }
        self.wait(500).await;
        self.now("closing the last pane leaves Home, with the bar", Desk::bar_is_out)?;
        self.picture("p8-home-again")
    }

    async fn swap(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(1500).await;
        self.now("the bar stays on Home", Desk::bar_is_out)?;
        self.picture("1-home")?;
        for (screen, name) in [
            (Screen::Weather, "2-one"),
            (Screen::Moods, "3-two"),
            (Screen::Food, "4-three"),
            (Screen::Gifts, "5-four"),
        ] {
            self.ask(|desk, cx| desk.open(screen, None, cx))?;
            self.wait(650).await;
            self.picture(name)?;
        }
        self.ask(|desk, cx| {
            desk.scroll_last(60.0);
            cx.notify();
        })?;
        self.wait(100).await;
        let before = self.ask(|desk, _| desk.arrangement())?;
        self.tell("a pane is scrolled down", before.iter().any(|(_, _, scrolled)| *scrolled < -50.0));

        self.until("the bar is away over the panes", 2000, Desk::bar_is_away).await?;
        self.touch_top().await?;
        self.ask(|desk, cx| desk.mouse_at(20.0, cx))?;
        self.picture("5-four-and-bar")?;
        self.wait(1200).await;
        self.now("the bar stays while the mouse is on it", Desk::bar_is_out)?;
        self.ask(|desk, cx| desk.mouse_at(300.0, cx))?;
        self.until("and goes when the mouse leaves it", 2000, Desk::bar_is_away).await?;

        self.ask(|desk, cx| desk.swap(cx))?;
        self.until("the game opened", 8000, Desk::is_in_game).await?;
        self.wait(200).await;
        self.whose_mouse(false)?;
        self.touch_top().await?;
        self.whose_mouse(true)?;
        self.picture("6-over-the-game")?;
        self.until("the bar goes away from the game", 2000, Desk::bar_is_away).await?;
        self.whose_mouse(false)?;
        play::order(Order::Run("dispatchEvent(new PointerEvent('pointermove', { clientX: 300, clientY: 3 }))"));
        self.until("the mouse at the game's own top brings the bar too", 2000, Desk::bar_is_out).await?;
        self.wait(1000).await;
        self.now("the bar stays while the mouse is at the game's top", Desk::bar_is_out)?;
        self.ask(|desk, cx| desk.mouse_at(300.0, cx))?;
        self.until("and it goes again", 2000, Desk::bar_is_away).await?;
        self.ask(|desk, _| desk.paces.clear())?;
        self.wait(5_000).await;
        eprintln!("[test] the bar slides over and over:");
        for _ in 0..3 {
            play::order(Order::TouchTop);
            self.wait(1500).await;
        }
        play::order(Order::Picture(shots().join("7-the-game.png")));
        self.wait(700).await;
        let paces = self.ask(|desk, _| desk.paces.len())?;
        self.tell(&format!("{paces} readings of the game's speed"), paces >= 4);

        play::order(Order::PressBack);
        self.until("F10 inside the game brought Bombers back", 2000, Desk::is_home).await?;
        let after = self.ask(|desk, _| desk.arrangement())?;
        self.tell("the panes are as they were left, scrolling too", before == after);
        self.wait(100).await;
        self.picture("8-back")?;

        let kept = self.ask(|desk, _| desk.has_game())?;
        self.tell("the game is still open behind", kept);
        self.ask(|desk, cx| desk.swap(cx))?;
        self.until("going back to the running game", 2000, Desk::is_in_game).await?;

        play::order(Order::Run("setTimeout(() => { for (;;); }, 0)"));
        self.wait(2500).await;
        play::order(Order::PressBack);
        self.until("F10 works while the game is frozen", 2000, Desk::is_home).await?;
        self.ask(|desk, cx| desk.swap(cx))?;
        self.until("back to the frozen game", 2000, Desk::is_in_game).await?;
        self.touch_top().await?;
        self.whose_mouse(true)?;
        self.ask(|desk, cx| desk.back(true, cx))?;
        self.until("ending a frozen game", 3000, |desk| desk.is_home() && !desk.has_game()).await?;
        self.ask(|desk, cx| desk.swap(cx))?;
        self.until("the game opens again afterwards", 8000, Desk::is_in_game).await?;
        self.ask(|desk, cx| desk.back(true, cx))?;
        self.until("and closes", 2000, Desk::is_home).await?;
        let last = self.ask(|desk, _| desk.arrangement())?;
        self.tell("the panes are still as they were left", before == last);

        self.ask(|desk, cx| desk.press_mark(cx))?;
        self.until("back on Home, the bar comes and stays", 2000, Desk::bar_is_out).await?;
        self.ask(|desk, cx| desk.swap(cx))?;
        self.until("a game opened from Home", 8000, Desk::is_in_game).await?;
        self.until("sends the bar away", 3000, Desk::bar_is_away).await?;
        self.ask(|desk, cx| desk.press_mark(cx))?;
        self.until("the bomb mark ends the game", 2000, |desk| desk.is_home() && !desk.has_game()).await?;
        self.until("and the bar is back on Home", 2000, Desk::bar_is_out).await?;

        Ok(())
    }

    fn now(&mut self, what: &str, is_so: impl Fn(&Desk) -> bool) -> anyhow::Result<()> {
        let fine = self.ask(|desk, _| is_so(desk))?;
        self.tell(what, fine);
        Ok(())
    }

    async fn touch_top(&mut self) -> anyhow::Result<()> {
        play::order(Order::TouchTop);
        self.until("touching the top brings the bar out", 2000, Desk::bar_is_out).await
    }

    fn whose_mouse(&mut self, bar_has_it: bool) -> anyhow::Result<()> {
        let size = self.cx.update(|window, _| window.viewport_size())?;
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        let rim = [(w / 2.0, 3.0), (3.0, h / 2.0), (w / 2.0, h - 3.0)];
        self.tell("the rim is Bombers'", rim.iter().all(|(x, y)| play::is_ours_at(*x, *y) == Some(true)));
        let rest = [(20.0, 27.0), (60.0, 27.0), (w - 30.0, 27.0), (w / 2.0, h / 2.0), (12.0, 60.0), (w - 12.0, h - 12.0)];
        self.tell(
            if bar_has_it { "with the mouse on the bar, the game doesn't get it" } else { "without the bar, the mouse is the game's" },
            rest.iter().all(|(x, y)| play::is_ours_at(*x, *y) == Some(bar_has_it)),
        );
        Ok(())
    }
}

fn shots() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/shots"))
}
