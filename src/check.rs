// `happy-mask.exe --check`: the swap tried by itself, then the window closes. The real mouse and keys are left alone.

use std::path::Path;
use std::time::Duration;

use gpui::{App, AsyncWindowContext, Entity, Window};

use crate::desk::{Desk, Of};
use crate::play::{self, Order};
use crate::screens::Screen;

struct Check<'a> {
    desk: Entity<Desk>,
    cx: &'a mut AsyncWindowContext,
    failed: usize,
}

pub fn run(desk: Entity<Desk>, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let mut check = Check { desk, cx, failed: 0 };
            if let Err(error) = check.all().await {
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

    async fn all(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.until("the bar goes away by itself", 3000, |desk| desk.bar_is_away(Of::Window)).await?;
        self.picture("1-home")?;
        self.ask(|desk, cx| desk.touch(Of::Widget(Screen::Gifts), true, cx))?;
        self.wait(500).await;
        self.picture("1-home-and-a-widget-bar")?;
        self.ask(|desk, cx| desk.touch(Of::Widget(Screen::Gifts), false, cx))?;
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

        let Some((of, at)) = self.ask(|desk, _| desk.last_pane())? else { anyhow::bail!("no pane") };
        play::order(Order::Touch { x: at.x + 60.0, y: at.y + 12.0, press: false });
        self.until("touching the top of a pane brings its own bar out", 2000, move |desk| desk.bar_is_out(of)).await?;
        self.ask(|desk, cx| desk.touch(of, true, cx))?;
        self.wait(1000).await;
        self.now("it stays while the mouse is on it", move |desk| desk.bar_is_out(of))?;
        self.picture("5-four-and-a-pane-bar")?;
        self.ask(|desk, cx| desk.touch(of, false, cx))?;
        self.until("and goes when the mouse leaves it", 2000, move |desk| desk.bar_is_away(of)).await?;

        self.touch_top().await?;
        self.ask(|desk, cx| desk.mouse_at(20.0, cx))?;
        self.picture("5-four-and-bar")?;
        self.wait(1200).await;
        self.now("the bar stays while the mouse is on it", |desk| desk.bar_is_out(Of::Window))?;
        self.ask(|desk, cx| desk.mouse_at(300.0, cx))?;
        self.until("and goes when the mouse leaves it", 2000, |desk| desk.bar_is_away(Of::Window)).await?;

        self.ask(|desk, cx| desk.swap(cx))?;
        self.until("the game opened", 8000, Desk::is_in_game).await?;
        self.wait(200).await;
        self.whose_mouse(false)?;
        self.touch_top().await?;
        self.whose_mouse(true)?;
        self.picture("6-over-the-game")?;
        self.until("the bar goes away from the game", 2000, |desk| desk.bar_is_away(Of::Window)).await?;
        self.whose_mouse(false)?;
        play::order(Order::Run("dispatchEvent(new PointerEvent('pointermove', { clientX: 300, clientY: 3 }))"));
        self.until("the mouse at the game's own top brings the bar too", 2000, |desk| desk.bar_is_out(Of::Window)).await?;
        self.wait(1000).await;
        self.now("the bar stays while the mouse is at the game's top", |desk| desk.bar_is_out(Of::Window))?;
        self.ask(|desk, cx| desk.mouse_at(300.0, cx))?;
        self.until("and it goes again", 2000, |desk| desk.bar_is_away(Of::Window)).await?;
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

        play::order(Order::Touch { x: at.x + 61.0, y: at.y + 12.0, press: false });
        self.until("a pane's bar comes out again", 2000, move |desk| desk.bar_is_out(of)).await?;
        play::order(Order::Touch { x: at.x + at.w - 24.0, y: at.y + 24.0, press: true });
        self.until("the x on it closes the pane", 2000, move |desk| desk.last_pane().is_none_or(|(last, _)| last != of)).await?;
        self.until("and its bar goes with it", 2000, move |desk| desk.bar_is_away(of)).await?;
        Ok(())
    }

    fn now(&mut self, what: &str, is_so: impl Fn(&Desk) -> bool) -> anyhow::Result<()> {
        let fine = self.ask(|desk, _| is_so(desk))?;
        self.tell(what, fine);
        Ok(())
    }

    async fn touch_top(&mut self) -> anyhow::Result<()> {
        play::order(Order::TouchTop);
        self.until("touching the top brings the bar out", 2000, |desk| desk.bar_is_out(Of::Window)).await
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
