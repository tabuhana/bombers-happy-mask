// The screens a pane can hold, each with a small face for Home. What they say is made up, from the sketch.

mod calendar;
pub mod choose;
mod food;
mod moods;
mod notebook;
mod notes;
pub mod weather;

use serde::{Deserialize, Serialize};

use gpui::{AnyElement, Context, rgb, rgba};

use crate::desk::Desk;
use crate::theme::Sheet;
use moods::Mood;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Screen {
    Gifts,
    Piranesi,
    Food,
    Weather,
    Moods,
    Calendar,
    Notebook,
    Terminal,
}

// What the user has changed on the screens. Two panes on the same screen show the same thing.
pub struct Said {
    ticked: [bool; 6],
    mood: Mood,
    // The note open in the notebook.
    note: usize,
}

impl Default for Said {
    fn default() -> Said {
        Said { ticked: [true, true, false, false, false, false], mood: Mood::Great, note: 0 }
    }
}

impl Screen {
    pub const ALL: [Screen; 8] = [
        Screen::Notebook,
        Screen::Terminal,
        Screen::Calendar,
        Screen::Weather,
        Screen::Moods,
        Screen::Food,
        Screen::Gifts,
        Screen::Piranesi,
    ];

    // The rest are only opened.
    pub fn has_widget(self) -> bool {
        !matches!(self, Screen::Notebook | Screen::Terminal)
    }

    // What Bombers knows it by.
    pub fn id(self) -> &'static str {
        match self {
            Screen::Gifts => "gifts",
            Screen::Piranesi => "piranesi",
            Screen::Food => "food",
            Screen::Weather => "weather",
            Screen::Moods => "moods",
            Screen::Calendar => "calendar",
            Screen::Notebook => "notebook",
            Screen::Terminal => "terminal",
        }
    }

    pub fn of(id: &str) -> Option<Screen> {
        Screen::ALL.into_iter().find(|screen| screen.id() == id)
    }

    // For where there is little room.
    pub fn short_name(self) -> &'static str {
        match self {
            Screen::Food => "Food",
            Screen::Piranesi => "Piranesi",
            _ => self.name(),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Screen::Gifts => "Gift ideas",
            Screen::Piranesi => "Piranesi, reading notes",
            Screen::Food => "Food calendar",
            Screen::Weather => "Weather",
            Screen::Moods => "Moods",
            Screen::Calendar => "Calendar",
            Screen::Notebook => "Notebook",
            Screen::Terminal => "Terminal",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Screen::Gifts | Screen::Piranesi => "note",
            Screen::Food => "food",
            Screen::Weather => "rain",
            Screen::Moods => "smile",
            Screen::Calendar => "calendar",
            Screen::Notebook => "book",
            Screen::Terminal => "terminal",
        }
    }

    // Its own paper and inks, for the look that lets every app have them. A terminal always has the theme's.
    pub fn sheet(self) -> Option<Sheet> {
        let note = Sheet {
            top: rgb(0xFBF8F2),
            end: rgb(0xFBF8F2),
            ink: rgb(0x2B2522),
            soft: rgb(0x7F7166),
            edge: rgb(0xB5A89C),
            card: rgb(0xFFFFFF),
            tint: rgb(0xF2EADF),
            tint_on: rgb(0xE5D9C8),
            mark: rgb(0xB5643C),
            red: rgb(0xB9504A),
            orange: rgb(0xD9A27C),
            yellow: rgb(0xF2BE57),
            green: rgb(0x4F7A5B),
            blue: rgb(0x4C7391),
            magenta: rgb(0x74588F),
        };
        Some(match self {
            Screen::Terminal => return None,
            Screen::Gifts | Screen::Piranesi | Screen::Notebook => note,
            Screen::Calendar => Sheet {
                top: rgb(0xFBF3EC),
                end: rgb(0xFBF3EC),
                soft: rgb(0x7C6F68),
                edge: rgb(0xEADFD6),
                mark: rgb(0xB9603F),
                orange: rgb(0xB9603F),
                ..note
            },
            Screen::Food => Sheet {
                top: rgb(0xF2F4EC),
                end: rgb(0xF2F4EC),
                ink: rgb(0x27321F),
                soft: rgb(0x6B7660),
                edge: rgb(0xE2E7D8),
                tint_on: rgb(0xDDE8CC),
                mark: rgb(0x9DB97C),
                ..note
            },
            Screen::Moods => Sheet {
                top: rgb(0xF6F2FB),
                end: rgb(0xF6F2FB),
                ink: rgb(0x342B48),
                soft: rgb(0x7C7193),
                edge: rgb(0xE6DEF1),
                tint: rgb(0xEAE4F2),
                mark: rgb(0x7A5CC2),
                yellow: rgb(0xF2BE57),
                green: rgb(0x9FCB8C),
                blue: rgb(0x93B6DC),
                magenta: rgb(0xB9A3DD),
                red: rgb(0xE39191),
                ..note
            },
            Screen::Weather => Sheet {
                top: rgb(0x1F3760),
                end: rgb(0x2D5784),
                ink: rgb(0xF3F7FC),
                soft: rgb(0xC9D8EA),
                edge: rgba(0xD6E4F538),
                tint: rgba(0x05122859),
                blue: rgb(0x8EC5F2),
                yellow: rgb(0xF6C677),
                ..note
            },
        })
    }

    pub fn face(self, said: &Said, h: f32) -> Option<AnyElement> {
        match self {
            Screen::Gifts => Some(notes::gifts_face(said)),
            Screen::Piranesi => Some(notes::piranesi_face()),
            Screen::Food => Some(food::face(h)),
            Screen::Weather => Some(weather::face(h)),
            Screen::Moods => Some(moods::face(said)),
            Screen::Calendar => Some(calendar::face(h)),
            Screen::Notebook | Screen::Terminal => None,
        }
    }

    // The whole screen, laid out for the size of its pane, and for what the pane keeps free above it. A terminal isn't the same
    // in two panes, so each pane has its own.
    pub fn full(self, pane: u32, (w, h, above): (f32, f32, f32), said: &Said, cx: &mut Context<Desk>) -> Option<AnyElement> {
        Some(match self {
            Screen::Terminal => return None,
            Screen::Gifts => notes::gifts(pane, w, said, cx),
            Screen::Piranesi => notes::piranesi(w),
            Screen::Food => food::full(w),
            Screen::Weather => weather::full(w, h),
            Screen::Moods => moods::full(pane, w, h, said, cx),
            Screen::Calendar => calendar::full(w, h),
            Screen::Notebook => notebook::full(pane, (w, h, above), said, cx),
        })
    }
}
