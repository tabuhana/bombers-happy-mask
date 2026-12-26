// The consoles on the games desk. Their games are cartridges: the desk's page shows them and says which one is plugged in, and the
// program that plays them draws the picture, which comes in front of the desk once its camera is at the console's own glass.

use std::path::PathBuf;

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use serde_json::json;

use super::*;
use crate::console::{Cartridge, Heard as Said, Program};
use crate::drops::Given;
use crate::games::Runs;

// For the picture that goes on the glass. Without it the glass is dark.
const PICTURE_TAKES: Duration = Duration::from_millis(600);
const STOPPED: &str = "The console stopped. What you saved is kept";

// Back from the game to the desk.
#[derive(Clone, Copy, PartialEq)]
enum Back {
    No,
    // The program was asked for what is on the screen now.
    Asked,
    // The desk was given it, and draws a frame with that over the whole window.
    Handed,
}

pub(super) struct Consoles {
    // None when there is none on this PC, or it can't run here.
    file: Option<PathBuf>,
    program: Option<Program>,
    // How many were started.
    nth: u32,
    tell: UnboundedSender<(u32, Said)>,
    listens: bool,
    games: Vec<Cartridge>,
    // What the desk was last told.
    told: Option<Vec<Cartridge>>,
    room: Option<(u32, u32)>,
    // The one that goes on was picked on the desk, whose camera takes the window there and back.
    by_desk: bool,
    at_glass: bool,
    back: Back,
    waits: Option<Task<()>>,
    // Files are being dragged over the desk.
    drags: bool,
    // For the self-check: what was on the console's screen when it last asked.
    pictured: Option<String>,
}

// What a game is told to do, a page or a console's.
pub(super) enum Runner {
    // With what it had saved in the Bombers from before, if it is to start from that.
    Open(Option<String>),
    Show,
    Enter,
    Leave,
    Hide,
    Close,
}

impl Consoles {
    pub(super) fn new(file: Option<PathBuf>, cx: &mut Context<Desk>) -> Consoles {
        let (tell, mut said) = unbounded();
        cx.spawn(async move |desk, cx| {
            while let Some((nth, said)) = said.next().await {
                if desk.update(cx, |desk, cx| desk.hear_console(nth, said, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        Consoles {
            file,
            program: None,
            nth: 0,
            tell,
            listens: false,
            games: Vec::new(),
            told: None,
            room: None,
            by_desk: false,
            at_glass: false,
            back: Back::No,
            waits: None,
            drags: false,
            pictured: None,
        }
    }

    fn say(&self, words: serde_json::Value) {
        if let Some(program) = &self.program {
            program.say(words);
        }
    }

    fn start(&mut self) {
        let Some(file) = self.file.as_ref().filter(|_| self.program.is_none()) else { return };
        self.nth += 1;
        (self.listens, self.games) = (false, Vec::new());
        match Program::start(file, &crate::saves().join("consoles"), crate::is_checking(), self.nth, self.tell.clone()) {
            Ok(program) => {
                self.program = Some(program);
                if let Some((w, h)) = self.room {
                    self.say(json!({ "size": [w, h] }));
                }
            }
            Err(error) => {
                eprintln!("the console program can't start: {error:#}");
                self.file = None;
            }
        }
    }

    // It saves by itself.
    fn stop(&mut self) {
        if self.program.take().is_some() {
            self.listens = false;
            play::order(Order::NoSurface);
        }
    }

    // The page starts afresh and knows nothing of them.
    pub(super) fn forget_told(&mut self) {
        self.told = None;
    }

    // The game leaves the desk, or comes back to it.
    pub(super) fn is_on_the_way(&self, stage: &Stage) -> bool {
        self.by_desk && matches!(stage, Stage::Waiting | Stage::Leaving(_) | Stage::Returning { .. })
    }

    // Its camera is at the glass, for a game that was picked there.
    pub(super) fn is_near(&self) -> bool {
        !self.by_desk || self.at_glass
    }

    // The game's last picture isn't on the desk's glass yet.
    pub(super) fn hides_desk(&self) -> bool {
        self.back != Back::No
    }
}

fn tell_desk(words: &serde_json::Value) {
    play::order(Order::TellTable(words.to_string()));
}

impl Desk {
    pub(super) fn is_on_console(&self) -> bool {
        self.game.runs == Runs::OnConsole
    }

    // The one that goes on was plugged in on the desk, which is still behind it.
    pub(super) fn is_from_desk(&self) -> bool {
        self.is_on_console() && self.consoles.by_desk && self.table.on
    }

    // Before each frame: it runs only while there is something of it to see or to go on with.
    pub(super) fn keep_consoles(&mut self) {
        let is_wanted = self.table.on || (self.game_is_open && self.is_on_console());
        if !is_wanted {
            return self.consoles.stop();
        }
        self.consoles.start();
        let consoles = &mut self.consoles;
        if consoles.listens && self.table.hears() && consoles.told.as_ref() != Some(&consoles.games) {
            tell_desk(&json!({ "games": consoles.games }));
            consoles.told = Some(consoles.games.clone());
        }
    }

    // The desk says that a cartridge was plugged in.
    pub(super) fn plug_in(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(cartridge) = self.consoles.games.iter().find(|game| game.id == id).cloned() else { return };
        if self.stage != Stage::Bombers {
            return;
        }
        let game = Game { id: cartridge.id, name: cartridge.name, icon: None, runs: Runs::OnConsole };
        (self.consoles.by_desk, self.consoles.at_glass, self.consoles.back) = (true, false, Back::No);
        self.to_game(game, cx);
    }

    pub(super) fn console_is_at_glass(&mut self) {
        self.consoles.at_glass = true;
    }

    // Whatever goes on is told the same way, a page or a console's game.
    pub(super) fn run_game(&mut self, does: Runner) {
        let consoles = &mut self.consoles;
        match (&self.game.runs, does) {
            (Runs::Page(page), Runner::Open(old)) => play::order(Order::Open { page: page.clone(), old }),
            (Runs::Page(_), Runner::Show) => play::order(Order::Show),
            (Runs::Page(_), Runner::Enter) => play::order(Order::Enter),
            (Runs::Page(_), Runner::Hide) => play::order(Order::Hide),
            (Runs::Page(_), Runner::Close) => play::order(Order::Close),
            (_, Runner::Leave) => play::order(Order::Leave),
            (Runs::OnConsole, Runner::Open(_)) => {
                consoles.start();
                consoles.say(json!({ "play": { "id": self.game.id } }));
                consoles.say(json!({ "pause": false }));
                if !consoles.by_desk {
                    play::order(Order::ShowConsole { fades: false });
                }
            }
            (Runs::OnConsole, Runner::Show) => {
                consoles.say(json!({ "pause": false }));
                if !consoles.by_desk {
                    play::order(Order::ShowConsole { fades: false });
                }
            }
            (Runs::OnConsole, Runner::Enter) => {
                play::order(Order::ShowConsole { fades: consoles.by_desk });
                play::order(Order::EnterConsole);
            }
            (Runs::OnConsole, Runner::Hide) => {
                consoles.say(json!({ "pause": true }));
                play::order(Order::HideConsole);
            }
            (Runs::OnConsole, Runner::Close) => {
                play::order(Order::HideConsole);
                consoles.stop();
            }
        }
    }

    // It was plugged in somewhere else than on the desk this time.
    pub(super) fn forget_the_desk(&mut self) {
        (self.consoles.by_desk, self.consoles.back, self.consoles.waits) = (false, Back::No, None);
    }

    // Out of the game: the desk gets its last picture and takes the window from there.
    pub(super) fn hand_game_to_desk(&mut self, cx: &mut Context<Self>) {
        if !self.is_from_desk() {
            return;
        }
        self.consoles.back = Back::Asked;
        self.consoles.say(json!({ "pause": true }));
        self.consoles.say(json!({ "picture": true }));
        self.wait_for_table(cx);
        self.consoles.waits = Some(cx.spawn(async move |desk, cx| {
            cx.background_executor().timer(PICTURE_TAKES).await;
            _ = desk.update(cx, |desk, _| desk.picture_came(None));
        }));
    }

    fn picture_came(&mut self, png: Option<String>) {
        if self.consoles.back != Back::Asked {
            return;
        }
        (self.consoles.back, self.consoles.waits) = (Back::Handed, None);
        let mut words = json!({ "out": true, "place": "game-boy" });
        if let Some(png) = png {
            words["screen"] = format!("data:image/png;base64,{png}").into();
        }
        tell_desk(&words);
    }

    // The desk drew that frame, and it looks the same as what lies over it.
    pub(super) fn desk_has_game(&mut self) {
        if self.consoles.back == Back::Handed {
            self.consoles.back = Back::No;
            play::order(Order::HideConsole);
        }
    }

    // The camera had not got there yet.
    pub(super) fn turn_desk_round(&mut self) {
        if self.is_on_console() && self.consoles.by_desk {
            tell_desk(&json!({ "go": "game-boy" }));
        }
    }

    fn hear_console(&mut self, nth: u32, said: Said, cx: &mut Context<Self>) {
        if nth != self.consoles.nth {
            return;
        }
        let goes_on = self.game_is_open && self.is_on_console();
        match said {
            Said::Hello => {
                (self.consoles.listens, self.game_told) = (true, if goes_on { None } else { self.game_told.take() });
                self.tell_level();
            }
            Said::Games { all } => self.consoles.games = all,
            Said::Surface { handle } => play::order(Order::Surface(handle)),
            Said::Drew { took } => {
                eprintln!("[test] {}: its first picture after {took} ms", self.game.name);
                if goes_on {
                    self.game_drew = true;
                }
            }
            Said::Plays { on } => {
                if goes_on {
                    self.game_plays(on);
                }
            }
            Said::Picture { png } => {
                self.consoles.pictured = Some(png.clone());
                self.picture_came(Some(png));
            }
            Said::Leave => {
                if goes_on && self.stage == Stage::Game {
                    self.back(false, cx);
                }
            }
            Said::Saved => return,
            Said::Cant { why, .. } => {
                if goes_on {
                    self.console_let_down(cx);
                }
                tell_desk(&json!({ "cant": why }));
            }
            Said::Broke { why } => eprintln!("the console program: {why}"),
            Said::Ended => self.console_ended(goes_on, cx),
        }
        cx.notify();
    }

    fn console_ended(&mut self, goes_on: bool, cx: &mut Context<Self>) {
        // One that never spoke won't the next time either.
        if self.consoles.program.is_some() && !self.consoles.listens {
            self.consoles.file = None;
        }
        self.consoles.stop();
        if goes_on {
            self.console_let_down(cx);
            tell_desk(&json!({ "cant": STOPPED }));
        }
    }

    // Its game can't go on.
    fn console_let_down(&mut self, cx: &mut Context<Self>) {
        match self.stage {
            Stage::Bombers => self.game_opens(false),
            Stage::Returning { began, .. } => {
                self.stage = Stage::Returning { began, ends_game: true };
                self.picture_came(None);
            }
            Stage::Waiting => {
                self.stage = Stage::Bombers;
                self.game_opens(false);
                play::order(Order::HideConsole);
                self.turn_desk_round();
            }
            Stage::Leaving(_) | Stage::Game => {
                self.back(true, cx);
                self.picture_came(None);
            }
        }
    }

    // ---- what its window says ----

    pub(super) fn console_has_room(&mut self, room: (u32, u32)) {
        self.consoles.room = Some(room);
        self.consoles.say(json!({ "size": [room.0, room.1] }));
    }

    pub(super) fn console_is_heard(&self, on: bool) {
        self.consoles.say(json!({ "heard": on }));
    }

    pub(super) fn press_on_console(&self, code: &str, down: bool) {
        self.consoles.say(json!({ "key": code, "down": down }));
    }

    pub(super) fn pause_console(&self, on: bool) {
        self.consoles.say(json!({ "pause": on }));
    }

    pub(super) fn tell_console_level(&mut self, level: f64) {
        let speakers = &self.brain.state.mixer.speakers;
        let told = json!({ "level": level, "speakers": speakers });
        if self.game_told.as_deref() != Some(&told.to_string()) {
            self.game_told = Some(told.to_string());
            self.consoles.say(told);
        }
    }

    // ---- files dropped on the desk ----

    pub(super) fn desk_takes_drops(&self) -> bool {
        self.is_at_table() && self.consoles.listens
    }

    pub(super) fn drag_over_desk(&mut self, on: bool) {
        if self.consoles.drags != on {
            self.consoles.drags = on;
            tell_desk(&json!({ "drag": on }));
        }
    }

    // Only what is a file already: a game stays where it is and is never copied.
    pub(super) fn drop_on_desk(&mut self, given: Vec<Given>) {
        self.drag_over_desk(false);
        let files: Vec<PathBuf> = given.into_iter().filter_map(|given| if let Given::Path(path) = given { Some(path) } else { None }).collect();
        if files.is_empty() {
            tell_desk(&json!({ "cant": "Save it in a folder first, then drop it here" }));
        } else {
            self.consoles.say(json!({ "add": files }));
        }
    }

    // ---- for the self-check ----

    // The names of the cartridges, once its program has said so.
    pub fn cartridges(&self) -> Option<Vec<String>> {
        self.consoles.listens.then(|| self.consoles.games.iter().map(|game| game.name.clone()).collect())
    }

    pub fn ask_console_picture(&mut self) {
        self.consoles.pictured = None;
        self.consoles.say(json!({ "picture": true }));
    }

    // How bright the middle of it was, from 0 to 1.
    pub fn console_shows(&self) -> Option<f32> {
        let png = BASE64_STANDARD.decode(self.consoles.pictured.as_ref()?).ok()?;
        let picture = image::load_from_memory(&png).ok()?.to_luma8();
        Some(f32::from(picture.get_pixel(picture.width() / 2, picture.height() / 2).0[0]) / 255.0)
    }

    pub fn put_on_desk(&mut self, file: PathBuf) {
        self.drop_on_desk(vec![Given::Path(file)]);
    }

    pub fn game_goes_on_console(&self) -> bool {
        self.game_is_open && self.is_on_console()
    }

    pub fn console_is_running(&self) -> bool {
        self.consoles.program.is_some()
    }
}
