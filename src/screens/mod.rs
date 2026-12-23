// The screens a pane can hold, each with a small face for Home. What they say is made up, from the sketch.

mod calendar;
pub mod choose;
mod food;
mod moods;
mod notebook;
mod notes;
mod weather;

use serde::{Deserialize, Serialize};

use gpui::{AnyElement, Background, Context, linear_color_stop, linear_gradient, rgb};

use crate::desk::Desk;
use moods::Mood;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Screen {
    Gifts,
    Piranesi,
    Food,
    Weather,
    Moods,
    Calendar,
    Notebook,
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
    pub const ALL: [Screen; 7] = [
        Screen::Notebook,
        Screen::Calendar,
        Screen::Weather,
        Screen::Moods,
        Screen::Food,
        Screen::Gifts,
        Screen::Piranesi,
    ];

    // The rest are only opened.
    pub fn has_widget(self) -> bool {
        self != Screen::Notebook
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
        }
    }

    pub fn paper(self) -> Background {
        match self {
            Screen::Gifts | Screen::Piranesi | Screen::Notebook => rgb(0xFBF8F2).into(),
            Screen::Calendar => rgb(0xFBF3EC).into(),
            Screen::Food => rgb(0xF2F4EC).into(),
            Screen::Moods => rgb(0xF6F2FB).into(),
            Screen::Weather => {
                linear_gradient(165.0, linear_color_stop(rgb(0x1F3760), 0.0), linear_color_stop(rgb(0x2D5784), 1.0))
            }
        }
    }

    pub fn ink(self) -> u32 {
        match self {
            Screen::Gifts | Screen::Piranesi | Screen::Notebook | Screen::Calendar => 0x2B2522,
            Screen::Food => 0x27321F,
            Screen::Weather => 0xF3F7FC,
            Screen::Moods => 0x342B48,
        }
    }

    pub fn face(self, said: &Said, h: f32) -> Option<AnyElement> {
        match self {
            Screen::Gifts => Some(notes::gifts_face(said)),
            Screen::Piranesi => Some(notes::piranesi_face()),
            Screen::Food => Some(food::face(h)),
            Screen::Weather => Some(weather::face(h)),
            Screen::Moods => Some(moods::face(said)),
            Screen::Calendar => Some(calendar::face(h)),
            Screen::Notebook => None,
        }
    }

    // The whole screen, laid out for the size of its pane.
    pub fn full(self, pane: u32, w: f32, h: f32, said: &Said, cx: &mut Context<Desk>) -> AnyElement {
        match self {
            Screen::Gifts => notes::gifts(pane, w, said, cx),
            Screen::Piranesi => notes::piranesi(w),
            Screen::Food => food::full(w),
            Screen::Weather => weather::full(w, h),
            Screen::Moods => moods::full(pane, w, h, said, cx),
            Screen::Calendar => calendar::full(w, h),
            Screen::Notebook => notebook::full(pane, w, h, said, cx),
        }
    }
}
