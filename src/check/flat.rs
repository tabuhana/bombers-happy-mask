// The 2D Home as somebody's own: widgets in their sizes and colours, words, several things as one, what opens and how, wallpapers
// that stay, and the hour and the weather over them.

use super::*;
use crate::board::{Hue, Letters, Outside, Shows, Size, Widget};

// What a page like that might try, and what comes of it. All of it has to be refused, and its own files there.
const ENGINE_PAGE: &str = r#"<!doctype html><meta charset="utf-8"><style>body{margin:0;background:#224;color:#fff;font:26px sans-serif}pre{padding:90px 40px}</style>
<pre id="out"></pre><script src="beside.js"></script><script>
const out = document.getElementById("out"), say = (what, is) => { out.textContent += `${what}: ${is}\n`; };
window.wallpaperPropertyListener = { applyUserProperties(all) { say("its colour", all.colour?.value); } };
wallpaperRegisterAudioListener(tones => say("tones", tones.length));
say("a file of its own", window.beside === true);
const tries = (what, does) => does.then(() => say(what, "WENT OUT")).catch(() => say(what, "refused"));
tries("a site", fetch("https://example.com/"));
tries("an address on the home network", fetch("http://192.168.1.1/"));
tries("Bombers' own pages", fetch("https://wall.bombers.example/"));
// Somebody listens there, and says whether anything came.
tries("this PC", fetch("http://127.0.0.1:PORT/", { mode: "no-cors" }).then(is => { if (is.type === "opaque") throw is; }));
new Image().src = "http://127.0.0.1:PORT/image";
navigator.sendBeacon("http://127.0.0.1:PORT/beacon", "words");
tries("a socket on this PC", new Promise((done, fails) => { const it = new WebSocket("ws://127.0.0.1:PORT/"); it.onopen = done; it.onerror = fails; }));
const frame = document.createElement("iframe"); frame.src = "http://127.0.0.1:PORT/frame"; document.documentElement.append(frame);
tries("a socket", new Promise((done, fails) => { const it = new WebSocket("wss://example.com/"); it.onopen = done; it.onerror = fails; }));
tries("the microphone", navigator.mediaDevices.getUserMedia({ audio: true }));
say("a way to Bombers", Boolean(window.chrome?.webview?.hostObjects?.sync && 0));
try { say("a window", window.open("https://example.com/") ? "OPENED" : "refused"); } catch { say("a window", "refused"); }
let nth = 0; setInterval(() => { document.body.style.background = `hsl(${nth++ % 360} 40% 25%)`; }, 60);
</script>"#;

// How long all of this program has worked, in seconds.
fn used() -> f64 {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let mut times = [FILETIME::default(); 4];
    let [began, ended, inside, own] = &mut times;
    let _ = unsafe { GetProcessTimes(GetCurrentProcess(), began, ended, inside, own) };
    let seconds = |time: &FILETIME| ((u64::from(time.dwHighDateTime) << 32) + u64::from(time.dwLowDateTime)) as f64 / 1e7;
    seconds(inside) + seconds(own)
}

fn is_widget(screen: Screen) -> impl Fn(&What) -> bool {
    move |what| matches!(what, What::Widget(widget) if widget.screen == screen)
}

impl Check<'_> {
    pub(super) async fn flat(&mut self) -> anyhow::Result<()> {
        std::fs::create_dir_all(shots())?;
        self.wait(900).await;
        play::take_keyboard();
        self.picture("f0-home")?;
        self.widgets_in_sizes().await?;
        self.words_on_home().await?;
        self.opening_things().await?;
        self.walls_that_stay().await?;
        self.walls_that_move().await?;
        self.outside().await
    }

    async fn widgets_in_sizes(&mut self) -> anyhow::Result<()> {
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.ask(|desk, cx| desk.show_shelf(0, cx))?;
        self.wait(700).await;
        self.picture("f1-widgets")?;
        let had = self.ask(|desk, _| desk.things().len())?;
        for (nth, screen) in Screen::ALL.into_iter().filter(|screen| screen.has_widget()).enumerate() {
            self.ask(|desk, cx| desk.show_sizes_of(screen, cx))?;
            self.until(&format!("the shelf shows the sizes of {}", screen.name()), 1500, |desk| desk.looks_at() == Some(screen) && desk.is_resting()).await?;
            self.wait(250).await;
            self.picture(&format!("f2-{nth:02}-{}", screen.id()))?;
        }
        self.ask(|desk, cx| desk.show_sizes_of(Screen::Weather, cx))?;
        self.wait(500).await;
        // The three sizes of it, by what is drawn there: each turns the one that is on Home into that size.
        for size in [Size::Big, Size::Small, Size::Wide] {
            let spot = self.ask(|desk, _| desk.sample_spot(Screen::Weather, size))?.ok_or_else(|| anyhow::anyhow!("that size isn't on the shelf"))?;
            let is = self.ask(|desk, _| desk.widget_on_home(Screen::Weather))?;
            if is.is_none_or(|is| is.size != size) {
                self.click(spot).await;
            }
            self.now(&format!("a press on it makes it {}", size.name().to_lowercase()), |desk| desk.widget_on_home(Screen::Weather).is_some_and(|is| is.size == size))?;
        }
        self.now("and there is still one of it", |desk| desk.things().len() == had || desk.things().len() == had + 1)?;
        let spot = self.ask(|desk, _| desk.sample_spot(Screen::Weather, Size::Wide))?.unwrap_or_default();
        self.click(spot).await;
        self.now("pressed again it goes", |desk| desk.widget_on_home(Screen::Weather).is_none())?;
        self.press("ctrl-z").await?;
        self.wait(500).await;

        // By its corner it goes from one size to the next, and nowhere between.
        self.ask(|desk, cx| desk.show_sizes_of(Screen::Weather, cx))?;
        self.wait(400).await;
        let (id, _, wide) = self.thing(is_widget(Screen::Weather))?;
        self.ask(|desk, cx| desk.pick_things(vec![id], cx))?;
        self.wait(300).await;
        self.picture("f3-its-tools")?;
        // The shelf is narrower with words on it, so the corner isn't under it.
        self.ask(|desk, cx| desk.show_shelf(2, cx))?;
        self.ask(|desk, cx| desk.pick_things(vec![id], cx))?;
        self.wait(500).await;
        let corner = wide.point(1.0, 1.0);
        self.drag_on_home(corner, (corner.0 - 190.0, corner.1 + 4.0)).await;
        let (_, what, now) = self.thing(is_widget(Screen::Weather))?;
        let is = Size::Small.is();
        self.tell("its corner pulls it to the next size it comes in", matches!(what, What::Widget(Widget { size: Size::Small, .. })) && (now.w / now.h - is.0 / is.1).abs() < 0.02);
        let held = (now.x - now.w / 2.0 - (wide.x - wide.w / 2.0)).abs() + (now.y - now.h / 2.0 - (wide.y - wide.h / 2.0)).abs();
        self.tell(&format!("and the corner across stays where it was ({held:.1})"), held < 2.0);
        for (hue, name) in [(Hue::Green, "green"), (Hue::Magenta, "magenta")] {
            self.ask(|desk, cx| desk.colour_widget(id, Some(hue), cx))?;
            self.wait(400).await;
            self.now(&format!("it can lean to {name}"), |desk| desk.widget_on_home(Screen::Weather).is_some_and(|is| is.hue == Some(hue)))?;
            self.picture(&format!("f4-{name}"))?;
        }
        self.press("ctrl-z").await?;
        self.press("ctrl-z").await?;
        self.now("and back", |desk| desk.widget_on_home(Screen::Weather).is_some_and(|is| is.hue.is_none()))?;
        self.press("escape").await?;
        self.wait(300).await;
        Ok(())
    }

    async fn words_on_home(&mut self) -> anyhow::Result<()> {
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.ask(|desk, cx| desk.show_shelf(2, cx))?;
        self.wait(600).await;
        self.picture("f5-words")?;
        let had = self.ask(|desk, _| desk.things().len())?;
        self.drag(Desk::in_window((150.0, 60.0)), Desk::in_window((640.0, 360.0))).await;
        self.release(Desk::in_window((640.0, 360.0))).await;
        self.now("words are carried off the shelf, and wait to be written", |desk| desk.things().len() == had + 1 && desk.is_writing())?;
        self.picture("f6-write-here")?;
        self.types("Good morning").await?;
        self.wait(300).await;
        let is_words = |what: &What| matches!(what, What::Picture(look) if look.is_words());
        let said = |what: &What| if let What::Picture(look) = what { look.words(Side::Inside).to_owned() } else { String::new() };
        let (id, what, short) = self.thing(is_words)?;
        self.tell(&format!("what is typed is there: {:?}", said(&what)), said(&what) == "Good morning");
        self.press("escape").await?;
        self.wait(400).await;
        self.picture("f7-written")?;
        self.ask(|desk, cx| desk.pick_things(vec![id], cx))?;
        for letters in Letters::ALL {
            self.ask(|desk, cx| desk.set_letters(letters, Some(0xF3DE9B), cx))?;
            self.until("they are drawn", 1500, Desk::is_drawn).await?;
            self.wait(150).await;
            self.picture(&format!("f8-{letters:?}"))?;
        }
        let (.., typed) = self.thing(is_words)?;
        self.tell("other letters are as big, and as wide as they are", (typed.h - short.h).abs() < 1.0 && (typed.w - short.w).abs() > 2.0);

        // With nothing written they are nothing.
        let had = self.ask(|desk, _| desk.things().len())?;
        self.drag(Desk::in_window((150.0, 140.0)), Desk::in_window((640.0, 470.0))).await;
        self.release(Desk::in_window((640.0, 470.0))).await;
        self.press("escape").await?;
        self.wait(400).await;
        self.now("words that were never written aren't kept", |desk| desk.things().len() == had)?;
        Ok(())
    }

    async fn opening_things(&mut self) -> anyhow::Result<()> {
        let (words, _, at) = self.thing(|what| matches!(what, What::Picture(look) if look.is_words()))?;
        let (poster, ..) = self.thing(|what| matches!(what, What::Picture(look) if look.source == Source::art("art-poster")))?;
        self.ask(|desk, cx| desk.pick_things(vec![words, poster], cx))?;
        self.press("ctrl-g").await?;
        self.wait(300).await;
        self.picture("f9-together")?;
        self.click(Desk::in_window((at.x, at.y))).await;
        self.now("put together, a press picks both", |desk| desk.picked().len() == 2)?;
        self.ask(|desk, cx| desk.choose_what_it_opens(vec![words, poster], cx))?;
        self.until("what they open is chosen in the apps menu", 2000, Desk::apps_are_out).await?;
        self.types("calendar").await?;
        self.wait(300).await;
        self.press("enter").await?;
        self.wait(500).await;
        let opens = Do::read("open calendar");
        self.now("both open it", |desk| [words, poster].iter().all(|id| desk.opens_what(*id) == opens))?;
        self.picture("f10-opens")?;
        self.ask(|desk, cx| desk.arrange_home(false, cx))?;
        self.wait(500).await;

        self.hold(Desk::in_window((at.x, at.y)), 320).await;
        self.now("under the mouse all of it comes up", |desk| desk.is_lifted(words) && desk.is_lifted(poster))?;
        self.picture("f11-lifted")?;
        self.click(Desk::in_window((at.x, at.y))).await;
        self.until("a press on the words opens it", 2000, |desk| desk.panes().iter().any(|(_, screen, _)| *screen == Some(Screen::Calendar))).await?;
        self.press("alt-w").await?;
        self.until("back on Home", 2000, Desk::is_at_home).await?;
        self.point((600.0, 5.0)).await;

        self.press("tab").await?;
        let first = self.ask(|desk, _| desk.under_keys())?;
        self.tell("tab goes to the first one", first.is_some());
        self.press("tab").await?;
        self.now("and to the next", |desk| desk.under_keys().is_some() && desk.under_keys() != first)?;
        self.wait(250).await;
        self.picture("f12-by-keys")?;
        for _ in 0..12 {
            if self.ask(|desk, _| desk.under_keys())?.is_some_and(|id| id == words || id == poster) {
                break;
            }
            self.press("tab").await?;
        }
        self.press("enter").await?;
        self.until("return opens it", 2000, |desk| desk.panes().iter().any(|(_, screen, _)| *screen == Some(Screen::Calendar))).await?;
        self.press("alt-w").await?;
        self.until("and Home again", 2000, Desk::is_at_home).await?;

        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.ask(|desk, cx| desk.pick_things(vec![words, poster], cx))?;
        self.press("ctrl-shift-g").await?;
        self.ask(|desk, cx| desk.pick_things(vec![words], cx))?;
        self.now("taken apart it is one", |desk| desk.picked() == [words])?;

        // An address is something to open too.
        self.ask(|desk, cx| desk.choose_what_it_opens(vec![words], cx))?;
        self.until("the apps menu is there again", 2000, Desk::apps_are_out).await?;
        self.types("example.com/garden").await?;
        self.wait(400).await;
        self.picture("f13-an-address")?;
        self.press("enter").await?;
        self.wait(400).await;
        let opens = self.ask(|desk, _| desk.opens_what(words))?.map(|does| does.to_string());
        self.tell(&format!("an address that is typed is what it opens: {opens:?}"), opens.as_deref() == Some("web https://example.com/garden"));
        self.ask(|desk, cx| desk.make_it_open(&[words], None, cx))?;
        self.ask(|desk, cx| desk.arrange_home(false, cx))
    }

    async fn walls_that_stay(&mut self) -> anyhow::Result<()> {
        let folder = shots().join("../target/check-saves");
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.ask(|desk, cx| desk.show_shelf(3, cx))?;
        for (nth, tone) in [[200u8, 120, 90], [90, 130, 200]].into_iter().enumerate() {
            let file = folder.join(format!("a hill {nth}.png"));
            let [r, g, b] = tone;
            image::RgbaImage::from_fn(900, 600, |x, y| if y > 300 + x / 9 { image::Rgba([r / 2, g / 2, b / 2, 255]) } else { image::Rgba([r, g, b, 255]) }).save(&file)?;
            self.ask(|desk, cx| desk.add_wallpaper(file, cx))?;
            self.until("a wallpaper is added", 4000, move |desk| desk.own_walls() == nth + 1).await?;
        }
        self.wait(1400).await;
        self.picture("f14-wallpapers")?;
        let names = self.ask(|desk, _| desk.wall_names())?;
        self.tell(&format!("the newest is first after those that came with it: {names:?}"), names.ends_with(&["a hill 1".into(), "a hill 0".into()]));
        self.press("escape").await?;
        self.press("escape").await?;
        self.wait(300).await;
        self.press("alt-b").await?;
        self.until("both are in the picker, the last one in the middle", 4000, |desk| desk.walls_are_out() && desk.picked_wall().0 == "a hill 1").await?;
        self.wait(400).await;
        self.picture("f15-in-the-picker")?;
        self.press("delete").await?;
        self.until("delete takes it off the list, and the next is there", 3000, |desk| desk.own_walls() == 1 && desk.picked_wall().0 == "a hill 0").await?;
        self.press("ctrl-z").await?;
        self.until("ctrl-z brings it back", 3000, |desk| desk.own_walls() == 2 && desk.picked_wall().0 == "a hill 1").await?;
        self.press("escape").await?;
        self.until("escape puts them away", 3000, Desk::walls_are_away).await?;
        self.tell("the user's own files are where they were", folder.join("a hill 0.png").exists() && folder.join("a hill 1.png").exists());
        Ok(())
    }

    // A GIF, and pages laid out the way Wallpaper Engine does it. A video too, if there is one that this check was given.
    async fn walls_that_move(&mut self) -> anyhow::Result<()> {
        let folder = shots().join("../target/check-saves");
        let file = folder.join("a ball.gif");
        {
            let mut frames = image::codecs::gif::GifEncoder::new(std::fs::File::create(&file)?);
            frames.set_repeat(image::codecs::gif::Repeat::Infinite)?;
            for nth in 0..12u32 {
                let frame = image::RgbaImage::from_fn(480, 300, |x, y| {
                    let far = x.abs_diff(40 + nth * 36).pow(2) + y.abs_diff(150).pow(2);
                    if far < 900 { image::Rgba([240, 190, 90, 255]) } else { image::Rgba([40, 60 + (y / 4) as u8, 110, 255]) }
                });
                frames.encode_frame(image::Frame::from_parts(frame, 0, 0, image::Delay::from_numer_denom_ms(80, 1)))?;
            }
        }
        self.ask(|desk, cx| desk.add_wallpaper(file, cx))?;
        self.film_comes("a GIF is a wallpaper that moves", 9000).await?;
        self.until("without a word from the window", 8000, |desk| desk.noted().is_none()).await?;
        #[cfg(feature = "pictures")]
        {
            let clear = self.clear_dots()?;
            self.tell(&format!("the window is seen through where it plays ({:.0} %)", clear * 100.0), clear > 0.1);
        }
        self.both_film("f23-a-gif").await?;
        self.ask(|desk, _| desk.frames())?;
        self.wait(1500).await;
        let frames = self.ask(|desk, _| desk.frames().0)?;
        let moves = self.ask(|desk, _| desk.what_moves())?;
        self.tell(&format!("the window itself drew {frames} times meanwhile {moves:?}"), frames < 5);
        self.ask(|desk, cx| desk.open(Screen::Habits, None, cx))?;
        self.until("under a pane it goes, and rests", 3000, Desk::film_is_away).await?;
        self.picture("f24-its-still-under-a-pane")?;
        self.press("alt-w").await?;
        self.film_comes("and comes back with Home", 4000).await?;
        self.press("alt-b").await?;
        self.until("the cards make it go", 3000, |desk| desk.film_is_away() && desk.walls_are_out()).await?;
        self.press("escape").await?;
        self.film_comes("and escape brings it back", 4000).await?;
        self.ask(|desk, cx| desk.play(GAME, cx))?;
        self.until("a game comes in its place", 9000, |desk| desk.is_in_game() && desk.film_is_away()).await?;
        self.ask(|desk, cx| desk.back(true, cx))?;
        self.until("out of it again, at the games", 6000, Desk::is_home).await?;
        self.wait(1500).await;
        self.press("f10").await?;
        self.film_comes("and it is there after", 6000).await?;
        crate::calm::say(Some(true));
        self.ask(|_, cx| cx.notify())?;
        self.until("with Windows showing less movement it stands still by itself", 4000, Desk::film_is_away).await?;
        self.ask(|desk, cx| desk.keep_films_still(Some(false), cx))?;
        self.film_comes("unless somebody wants it all the same", 4000).await?;
        crate::calm::say(None);
        self.ask(|desk, cx| desk.keep_films_still(Some(true), cx))?;
        self.until("still pictures only is a switch", 4000, Desk::film_is_away).await?;
        self.ask(|desk, cx| desk.keep_films_still(None, cx))?;

        let listens = std::net::TcpListener::bind("127.0.0.1:0")?;
        listens.set_nonblocking(true)?;
        self.lay_out_engine(&folder.join("steam"), listens.local_addr()?.port())?;
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        self.ask(|desk, cx| desk.show_shelf(3, cx))?;
        let names = if self.a_video().is_some() { vec!["A page".to_owned(), "A video".to_owned()] } else { vec!["A page".to_owned()] };
        self.until("what there is of Wallpaper Engine is on the shelf", 4000, |desk| desk.papers() == (names.clone(), 2)).await?;
        self.wait(900).await;
        self.picture("f25-the-engine")?;
        self.ask(|desk, cx| desk.arrange_home(false, cx))?;
        self.ask(|desk, cx| desk.take_paper_called("A page", cx))?;
        self.film_comes("a page of it moves", 9000).await?;
        // It tried everything it isn't allowed, and wrote what came of it on itself.
        self.wait(3600).await;
        self.both_film("f26-a-page").await?;
        self.tell("nothing it tried came out, not even to this PC", listens.accept().is_err());
        if self.a_video().is_some() {
            self.ask(|desk, cx| desk.take_paper_called("A video", cx))?;
            self.film_comes("a video of it plays", 12000).await?;
            self.wait(600).await;
            self.both_film("f27-a-video").await?;
        }
        self.ask(|desk, cx| desk.take_wallpaper("wall-night-rain", cx))?;
        self.until("the one before it goes", 4000, |desk| !desk.film_is_there()).await?;
        self.film_comes("a living painting that comes with Bombers moves", 12000).await?;
        self.now("without a word from the window", |desk| desk.noted().is_none())?;
        self.both_film("f28-night-rain").await?;
        self.wait(2500).await;
        eprintln!("[check] the painting goes on for a while, to be measured");
        for _ in 0..4 {
            let (from, _) = (used(), self.ask(|desk, _| desk.frames())?);
            self.wait(2000).await;
            let (to, frames) = (used(), self.ask(|desk, _| desk.frames().0)?);
            eprintln!("[check] in 2 s the window drew {frames} times and used {:.0} ms of a processor", (to - from) * 1000.0);
        }
        self.both_film("f29-night-rain-later").await?;
        let (first, later) = (std::fs::read(shots().join("f28-night-rain-under.jpg"))?, std::fs::read(shots().join("f29-night-rain-later-under.jpg"))?);
        self.tell("it isn't the same picture after", first != later);
        for wall in ["harbour", "porch", "sea-wall"] {
            self.ask(|desk, cx| desk.take_wallpaper(&format!("wall-{wall}"), cx))?;
            self.until("the one before it goes", 4000, |desk| !desk.film_is_there()).await?;
            self.film_comes(&format!("{wall} moves"), 12000).await?;
            self.now("without a word from the window", |desk| desk.noted().is_none())?;
            let name = format!("f30-{wall}");
            self.both_film(&name).await?;
            self.wait(1200).await;
            let later = format!("{name}-later");
            self.both_film(&later).await?;
            let under = |name: &str| std::fs::read(shots().join(format!("{name}-under.jpg")));
            self.tell("it isn't the same picture after", under(&name)? != under(&later)?);
        }
        let bad = folder.join("no video.mp4");
        std::fs::write(&bad, "hello")?;
        let had = self.ask(|desk, _| desk.own_walls())?;
        self.ask(|desk, cx| desk.add_wallpaper(bad, cx))?;
        self.until("what can't be played says so, and isn't kept", 9000, move |desk| desk.noted().is_some_and(|note| note.contains("can’t be played")) && desk.own_walls() == had).await?;
        self.film_comes("and the one before it goes on", 6000).await?;
        self.ask(|desk, cx| desk.take_wallpaper("wall-dusk", cx))?;
        self.until("with a still one it is gone", 4000, Desk::film_is_away).await
    }

    fn a_video(&self) -> Option<PathBuf> {
        crate::given("--video=").map(PathBuf::from).filter(|video| video.is_file())
    }

    fn lay_out_engine(&mut self, steam: &Path, port: u16) -> anyhow::Result<()> {
        let all = steam.join("steamapps/workshop/content/431960");
        let _ = std::fs::remove_dir_all(steam);
        let put = |id: &str, about: &str| {
            let folder = all.join(id);
            std::fs::create_dir_all(&folder)?;
            std::fs::write(folder.join("project.json"), about)?;
            image::RgbImage::from_fn(192, 192, |x, y| image::Rgb([80, (x / 2 + 60) as u8, (y / 2 + 90) as u8])).save(folder.join("preview.png"))?;
            anyhow::Ok(folder)
        };
        let page = put("1", r#"{"title":"A page","type":"web","file":"index.html","preview":"preview.png","general":{"properties":{"colour":{"type":"color","value":"0.2 0.5 0.4"}}}}"#)?;
        std::fs::write(page.join("index.html"), ENGINE_PAGE.replace("PORT", &port.to_string()))?;
        std::fs::write(page.join("beside.js"), "window.beside = true;")?;
        put("2", r#"{"title":"A scene","type":"scene","file":"scene.json"}"#)?;
        put("3", r#"{"title":"A program","type":"application","file":"a.exe"}"#)?;
        if let Some(video) = self.a_video() {
            let folder = put("4", r#"{"title":"A video","type":"video","file":"a.mp4","preview":"preview.png"}"#)?;
            std::fs::copy(video, folder.join("a.mp4"))?;
        }
        Ok(())
    }

    // The window's own picture, and the one under it.
    async fn film_comes(&mut self, what: &str, longest: u64) -> anyhow::Result<()> {
        self.until(what, longest, Desk::film_is_there).await?;
        if !self.ask(|desk, _| desk.film_is_there())? {
            eprintln!("[check] {}", self.ask(|desk, _| desk.film_waits_for())?);
        }
        Ok(())
    }

    async fn both_film(&mut self, name: &str) -> anyhow::Result<()> {
        self.picture(name)?;
        play::order(Order::Film(crate::film::Order::Picture(shots().join(format!("{name}-under.jpg")))));
        self.wait(700).await;
        Ok(())
    }

    async fn outside(&mut self) -> anyhow::Result<()> {
        self.ask(|desk, cx| desk.arrange_home(true, cx))?;
        for (nth, name) in [(4, "f16-time"), (5, "f17-weather")] {
            self.ask(|desk, cx| desk.show_shelf(nth, cx))?;
            self.wait(700).await;
            self.picture(name)?;
        }
        self.ask(|desk, cx| desk.arrange_home(false, cx))?;
        self.now("by day nothing lies over the wallpaper", |desk| desk.sky_is().0 == 0.0)?;
        let hours = [("f18-morning", 7.0, Falls::Clear), ("f19-evening", 18.0, Falls::Clear), ("f20-night", 22.5, Falls::Clear), ("f21-rain", 12.0, Falls::Rain), ("f22-snow-at-night", 22.5, Falls::Snow)];
        for (name, hour, falls) in hours {
            self.ask(|desk, cx| desk.put_outside(Outside { hour: Shows::At(hour), weather: Shows::At(falls) }, cx))?;
            self.wait(2200).await;
            self.picture(name)?;
        }
        let falls = |check: &mut Self| check.ask(|desk, _| desk.sky_is().1);
        let was = falls(self)?;
        self.ask(|desk, _| desk.frames())?;
        self.wait(2000).await;
        let frames = self.ask(|desk, _| desk.frames().0)?;
        let is = falls(self)?;
        self.tell(&format!("it falls, and the window draws {frames} times in 2 s for it"), is > was + 1.0 && frames < 80);
        self.ask(|desk, cx| desk.open(Screen::Habits, None, cx))?;
        self.wait(900).await;
        let was = falls(self)?;
        self.wait(700).await;
        let is = falls(self)?;
        self.tell("under a pane it stands still", is == was);
        self.press("alt-w").await?;
        self.until("Home again", 2000, Desk::is_at_home).await?;
        self.wait(900).await;
        let is = falls(self)?;
        self.tell("and there it falls again", is > was);
        crate::calm::say(Some(true));
        self.wait(1200).await;
        let was = falls(self)?;
        self.wait(500).await;
        let is = falls(self)?;
        self.tell("with Windows showing less movement nothing falls", is == was);
        crate::calm::say(None);
        self.ask(|desk, cx| desk.put_outside(Outside::default(), cx))?;
        self.until("all of it goes again", 2500, |desk| desk.sky_is().0 == 0.0).await
    }
}
