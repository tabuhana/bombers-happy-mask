// The way to the games desk and back, from each Home, and what the desk's window looks out on.

use super::*;

impl Check<'_> {
    // Something can be pressed there again: until then every key only ends the way.
    async fn has_arrived(&mut self) -> anyhow::Result<()> {
        self.until("it stands still", 2500, |desk| !desk.is_on_the_way()).await
    }

    // The desk is there, and its camera has gone back from its computer.
    pub(super) async fn at_desk(&mut self, what: &str, longest: u64) -> anyhow::Result<()> {
        self.until(what, longest, Desk::table_is_there).await?;
        self.has_arrived().await
    }

    fn went(&mut self, way: &'static str) -> anyhow::Result<()> {
        self.now(&format!("it went all the way: {way}"), move |desk| desk.ways_gone().last() == Some(&way))
    }

    // The key again and again, sometimes in the middle of the way, sometimes at its end. Wherever that leads, it is one of
    // the two, all of it, and the next press leads on from there.
    async fn in_a_rush(&mut self, from: &str, is_home: fn(&Desk) -> bool) -> anyhow::Result<()> {
        for (keys, apart) in [(&["f10"][..], 30), (&["f10"], 110), (&["f10"], 260), (&["f10", "enter", "f10", "escape"], 150)] {
            for nth in 0..12 {
                self.press(keys[nth % keys.len()]).await?;
                self.wait(apart).await;
            }
            self.wait(1500).await;
            self.has_arrived().await?;
            // That can have led into the computer.
            if self.ask(|desk, _| desk.menu_is_out())? {
                self.press("escape").await?;
                self.at_desk("out of the menu", 3000).await?;
            }
            self.until(&format!("{from}, twelve keys {} ms apart lead to one of the two", apart + 70), 3000, move |desk| {
                desk.table_is_there() != (desk.table_is_away() && is_home(desk))
            })
            .await?;
            if self.ask(|desk, _| desk.table_is_there())? {
                self.press("f10").await?;
            }
            self.until("from there it is Home again", 4000, move |desk| desk.table_is_away() && is_home(desk)).await?;
            self.has_arrived().await?;
            self.press("f10").await?;
            self.at_desk("and the desk comes as ever", 4000).await?;
            self.press("f10").await?;
            self.until("and goes", 4000, move |desk| desk.table_is_away() && is_home(desk)).await?;
            self.has_arrived().await?;
        }
        Ok(())
    }

    pub(super) async fn ways(&mut self) -> anyhow::Result<()> {
        // The flat Home gets small on the computer's screen.
        self.press("f10").await?;
        for nth in 0..4 {
            self.with_desk(&format!("w1-from-home-{nth}")).await?;
        }
        self.at_desk("from the 2D home to the desk", 3000).await?;
        self.went("from Home")?;
        self.wait(700).await;
        self.with_desk("w2-the-menu-is-on-the-glass").await?;
        self.press("f10").await?;
        self.until("and back", 3000, |desk| desk.table_is_away() && desk.is_at_home()).await?;
        self.went("to Home")?;
        self.picture("w3-home")?;
        self.until("the desk is hidden after", 1500, Desk::table_is_hidden).await?;

        self.press("f10").await?;
        self.press("right").await?;
        self.at_desk("a key on the way ends it, at the desk", 2000).await?;
        self.press("f10").await?;
        self.press("right").await?;
        self.until("and at Home", 2000, |desk| desk.table_is_away() && desk.is_at_home()).await?;

        self.in_a_rush("from the 2D home", Desk::is_at_home).await?;
        self.press("alt-c").await?;
        self.wait(700).await;
        self.press("f10").await?;
        self.at_desk("from a pane to the desk", 3000).await?;
        self.went("from Home")?;
        self.press("f10").await?;
        self.until("and to the pane again", 3000, |desk| desk.table_is_away() && desk.panes().len() == 1 && !desk.is_at_home()).await?;
        self.press("alt-w").await?;
        self.until("back on Home", 1500, |desk| desk.panes().is_empty() && desk.is_at_home()).await?;

        crate::calm::say(Some(true));
        let gone = self.ask(|desk, _| desk.ways_gone().len())?;
        self.press("f10").await?;
        self.until("with less movement one fades into the other", 3000, Desk::table_is_there).await?;
        self.press("f10").await?;
        self.until("and back", 3000, |desk| desk.table_is_away() && desk.is_at_home()).await?;
        self.now("without going any way", move |desk| desk.ways_gone().len() == gone)?;
        crate::calm::say(None);
        self.ways_in_3d().await
    }

    async fn ways_in_3d(&mut self) -> anyhow::Result<()> {
        let views = crate::saves().join("views");
        if views.exists() {
            std::fs::remove_dir_all(&views)?;
        }
        let first = self.ask(|desk, _| desk.town.stands.clone())?;
        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("Home in 3D is there", 8000, Desk::town_is_there).await?;
        for (name, behind, hour, falls) in
            [("forest", Behind::Forest, 11.0, Falls::Clear), ("city", Behind::City, 23.0, Falls::Rain), ("river", Behind::River, 17.6, Falls::Snow)]
        {
            self.ask(move |desk, cx| desk.change_town(cx, |stands| (stands.behind, stands.hour, stands.weather) = (Some(behind), Some(hour), Some(falls))))?;
            let file = views.join(format!("{name}.json"));
            for _ in 0..100 {
                if file.exists() {
                    break;
                }
                self.wait(100).await;
            }
            self.tell(&format!("there are pictures of the {name}"), file.exists());
            if let Ok(all) = std::fs::read(&file) {
                self.show_views(name, &serde_json::from_slice(&all)?)?;
            }
            self.press("f10").await?;
            for nth in 0..3 {
                self.both(&format!("w4-{name}-to-the-television-{nth}")).await?;
            }
            self.at_desk("from Home in 3D to the desk", 4000).await?;
            self.went("from the town")?;
            self.now("Home in 3D makes room for it", Desk::town_is_gone_for_now)?;
            self.now(&format!("the desk looks out on the {name}, at its hour and in its weather"), move |desk| {
                desk.desk_looks_out_on() == Some(name) && desk.desk_weather() == Some((Some(hour), falls))
            })?;
            self.wait(900).await;
            self.with_desk(&format!("w5-{name}-in-the-window")).await?;
            self.press("f10").await?;
            self.until("and back", 4000, |desk| desk.table_is_away() && desk.town_is_there()).await?;
            self.went("to the town")?;
            self.has_arrived().await?;
            self.both(&format!("w6-{name}-back")).await?;
        }
        self.ask(|desk, cx| desk.change_town(cx, |stands| stands.behind = Some(Behind::colour(0x4F8A5B))))?;
        self.wait(1500).await;
        self.press("f10").await?;
        self.at_desk("again", 4000).await?;
        self.now("behind a colour the desk keeps its little town", |desk| desk.desk_looks_out_on().is_none() && desk.desk_weather().is_some())?;
        self.with_desk("w7-the-little-town").await?;

        self.press("enter").await?;
        self.until("into the menu", 5000, Desk::menu_is_out).await?;
        self.ask(|desk, cx| desk.do_line("home", cx))?;
        self.until("from the menu it is the television's own screen that is left", 4000, |desk| desk.menu_is_away() && desk.table_is_away() && desk.town_is_there()).await?;
        self.went("to the town")?;
        self.has_arrived().await?;

        self.press("f10").await?;
        self.press("right").await?;
        self.at_desk("a key on the way ends that too", 3000).await?;
        self.press("escape").await?;
        self.until("escape is the way back as well", 4000, |desk| desk.table_is_away() && desk.town_is_there()).await?;
        self.has_arrived().await?;
        self.in_a_rush("from Home in 3D", Desk::town_is_there).await?;
        self.ask(move |desk, cx| desk.change_town(cx, |stands| *stands = first))?;
        self.wait(600).await;
        self.ask(|desk, cx| desk.change_view(cx))?;
        self.until("the 2D home again", 3000, |desk| desk.town_is_gone_for_now() && desk.is_at_home()).await
    }

    // To be looked at: what the page took of a place.
    fn show_views(&mut self, name: &str, all: &serde_json::Value) -> anyhow::Result<()> {
        use base64::Engine;
        for hour in ["day", "low", "night"] {
            let jpeg = all[hour].as_str().and_then(|address| address.split_once(',')).context("no picture")?.1;
            let picture = image::load_from_memory(&base64::prelude::BASE64_STANDARD.decode(jpeg)?)?;
            self.tell(&format!("the {name}, {hour}, fits the desk's window"), (picture.width(), picture.height()) == (1160, 840));
            picture.save(shots().join(format!("w0-{name}-{hour}.png")))?;
        }
        Ok(())
    }
}
