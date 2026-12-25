// The program that plays console games, `fuse-console`. It is on for as long as the games desk or a game of its own is, and draws on a
// surface that is shown where a game's web view goes. Both say one JSON object to a line; the words are in its own README.

use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Sender, channel};

use futures::channel::mpsc::UnboundedSender;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cartridge {
    pub id: String,
    pub console: String,
    pub name: String,
    #[serde(default)]
    pub label: Option<String>,
    // Its file isn't where it was.
    #[serde(default)]
    pub missing: bool,
}

#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "says", rename_all = "lowercase")]
pub enum Heard {
    Hello,
    Games { all: Vec<Cartridge> },
    // The picture, as a handle of this process.
    Surface { handle: u64 },
    Drew { took: u64 },
    Plays { on: bool },
    Picture { png: String },
    // The pad's own way out.
    Leave,
    Saved,
    Cant { file: String, why: String },
    Broke { why: String },
    // Not one of its words: the program is gone.
    #[serde(skip)]
    Ended,
}

// It saves and ends once nobody holds this any more.
pub struct Program {
    say: Sender<Value>,
}

impl Program {
    // Everything it says comes with the number it was started with, so what an earlier one still says can be told apart.
    pub fn start(program: &Path, folder: &Path, quiet: bool, nth: u32, tell: UnboundedSender<(u32, Heard)>) -> anyhow::Result<Program> {
        std::fs::create_dir_all(folder)?;
        let mut child = Command::new(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .creation_flags(CREATE_NO_WINDOW.0)
            .spawn()?;
        let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else { anyhow::bail!("it can't be talked to") };
        let (say, said) = channel::<Value>();
        // One that hangs must not hold up the window, so writing has a thread of its own.
        std::thread::Builder::new().name("console-says".into()).spawn(move || {
            for words in said {
                if to.write_all(format!("{words}\n").as_bytes()).and_then(|()| to.flush()).is_err() {
                    break;
                }
            }
        })?;
        std::thread::Builder::new().name("console-hears".into()).spawn(move || {
            for line in BufReader::new(from).lines().map_while(Result::ok) {
                match serde_json::from_str(&line) {
                    Ok(heard) => drop(tell.unbounded_send((nth, heard))),
                    Err(error) => eprintln!("the console program said {line}: {error}"),
                }
            }
            _ = child.wait();
            _ = tell.unbounded_send((nth, Heard::Ended));
        })?;
        let program = Program { say };
        program.say(json!({ "start": { "process": std::process::id(), "folder": folder, "quiet": quiet } }));
        Ok(program)
    }

    pub fn say(&self, words: Value) {
        _ = self.say.send(words);
    }
}

// A key by its place on the keyboard, called as a browser's `code` calls it. Its number is the one Windows gives the place, and
// `more` is for the keys beside the letters.
pub fn code(place: u8, more: bool) -> Option<&'static str> {
    if more {
        return Some(match place {
            0x1C => "NumpadEnter",
            0x1D => "ControlRight",
            // Some keyboards say so of it.
            0x36 => "ShiftRight",
            0x47 => "Home",
            0x48 => "ArrowUp",
            0x49 => "PageUp",
            0x4B => "ArrowLeft",
            0x4D => "ArrowRight",
            0x4F => "End",
            0x50 => "ArrowDown",
            0x51 => "PageDown",
            0x52 => "Insert",
            0x53 => "Delete",
            _ => return None,
        });
    }
    const TOP: [&str; 13] =
        ["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0", "Minus", "Equal", "Backspace"];
    const UPPER: [&str; 13] = ["Tab", "KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP", "BracketLeft", "BracketRight"];
    const MIDDLE: [&str; 12] =
        ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL", "Semicolon", "Quote", "Backquote"];
    const LOWER: [&str; 13] =
        ["ShiftLeft", "Backslash", "KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma", "Period", "Slash", "ShiftRight"];
    let of = |row: &'static [&'static str], from: u8| row.get(usize::from(place - from)).copied();
    match place {
        0x02..=0x0E => of(&TOP, 0x02),
        0x0F..=0x1B => of(&UPPER, 0x0F),
        0x1C => Some("Enter"),
        0x1D => Some("ControlLeft"),
        0x1E..=0x29 => of(&MIDDLE, 0x1E),
        0x2A..=0x36 => of(&LOWER, 0x2A),
        0x39 => Some("Space"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_understands_the_program() {
        let hear = |words: &str| serde_json::from_str::<Heard>(words).unwrap();
        assert_eq!(hear(r#"{"says":"hello","version":"0.1.0"}"#), Heard::Hello);
        assert_eq!(hear(r#"{"says":"surface","handle":123}"#), Heard::Surface { handle: 123 });
        assert_eq!(hear(r#"{"says":"leave"}"#), Heard::Leave);
        let Heard::Games { all } = hear(r#"{"says":"games","all":[{"id":"a","console":"game-boy","name":"A","label":null,"missing":true}]}"#) else { panic!() };
        assert!(all[0].missing && all[0].label.is_none());
        assert!(serde_json::from_str::<Heard>(r#"{"says":"ended"}"#).is_err());
    }

    #[test]
    fn a_key_is_called_by_its_place() {
        let plain = [(0x11, "KeyW"), (0x1E, "KeyA"), (0x1F, "KeyS"), (0x20, "KeyD"), (0x2C, "KeyZ"), (0x2D, "KeyX"), (0x25, "KeyK"), (0x26, "KeyL"), (0x36, "ShiftRight"), (0x0E, "Backspace"), (0x1C, "Enter"), (0x39, "Space")];
        assert!(plain.iter().all(|(place, name)| code(*place, false) == Some(name)));
        assert_eq!(code(0x48, true), Some("ArrowUp"));
        // The same place on the number pad is another key.
        assert_eq!(code(0x48, false), None);
    }
}
