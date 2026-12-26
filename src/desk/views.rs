// What the games desk's window looks out on: the place that is picked for Home in 3D, at the same hour and in the same weather. Its
// page takes pictures of the place, by day, with a low sun and at night. They are kept, so the desk has them from its first moment.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::json;

use super::town::Behind;
use super::*;

// Pictures as a page takes them, without an address.
#[derive(Debug, Deserialize, Serialize)]
pub(super) struct View {
    day: String,
    low: String,
    night: String,
}

impl View {
    fn is_whole(&self) -> bool {
        [&self.day, &self.low, &self.night].iter().all(|picture| picture.starts_with("data:image/jpeg;base64,") && picture.len() > 1000)
    }
}

#[derive(Clone, PartialEq)]
struct Told {
    // Which place, and how often its pictures have been made anew.
    of: Option<(String, u32)>,
    hour: Option<f32>,
    falls: Falls,
    much: f32,
    wind: f32,
}

pub(super) struct Views {
    folder: PathBuf,
    // By the place's name. None is still being read, or isn't there.
    all: HashMap<String, Option<(View, u32)>>,
    told: Option<Told>,
}

impl Views {
    pub(super) fn new() -> Views {
        Views { folder: crate::saves().join("views"), all: HashMap::new(), told: None }
    }

    pub(super) fn page_is_new(&mut self) {
        self.told = None;
    }

    fn put(&mut self, name: String, view: View) {
        let nth = self.all.get(&name).and_then(Option::as_ref).map_or(0, |(_, nth)| nth + 1);
        self.all.insert(name, Some((view, nth)));
    }
}

// A place has a name, and a colour or only the sky has none.
fn name_of(behind: Option<&Behind>) -> Option<String> {
    Some(serde_json::to_value(behind?).ok()?.as_str()?.to_owned())
}

impl Desk {
    // Before each frame, whether the desk is open or not: it is read ahead.
    pub(super) fn keep_view(&mut self, cx: &mut Context<Self>) {
        if !self.table.is_here() {
            return;
        }
        let name = name_of(self.town.stands.behind.as_ref());
        if let Some(name) = name.clone().filter(|name| !self.views.all.contains_key(name)) {
            self.views.all.insert(name.clone(), None);
            let file = self.views.folder.join(format!("{name}.json"));
            cx.spawn(async move |desk, cx| {
                let read = cx.background_spawn(async move { serde_json::from_slice::<View>(&std::fs::read(file).ok()?).ok() }).await;
                let _ = desk.update(cx, |desk, cx| {
                    // The page may have made new ones meanwhile.
                    if let Some(view) = read.filter(View::is_whole).filter(|_| desk.views.all.get(&name).is_some_and(Option::is_none)) {
                        desk.views.put(name, view);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        if !self.table.hears() {
            return;
        }
        let view = name.as_ref().and_then(|name| self.views.all.get(name)?.as_ref());
        let (falls, much, wind) = self.over_town();
        let told = Told { of: name.clone().zip(view.map(|(_, nth)| *nth)), hour: self.town.stands.hour, falls, much, wind };
        let was = self.views.told.as_ref();
        if was == Some(&told) {
            return;
        }
        let mut words = json!({ "hour": told.hour, "falls": told.falls, "much": told.much, "wind": told.wind });
        if was.is_none_or(|was| was.of != told.of) {
            words["view"] = json!(view.map(|(view, _)| view));
        }
        play::order(Order::TellTable(words.to_string()));
        self.views.told = Some(told);
    }

    // The town's page took them.
    pub(super) fn view_came(&mut self, name: String, view: View) {
        let is_name = !name.is_empty() && name.bytes().all(|letter| letter.is_ascii_lowercase() || letter == b'-');
        if !is_name || !view.is_whole() {
            return eprintln!("the pictures of what is behind the room can't be used: {name}");
        }
        let kept = std::fs::create_dir_all(&self.views.folder)
            .map_err(anyhow::Error::from)
            .and_then(|()| crate::settings::write(&self.views.folder.join(format!("{name}.json")), &view));
        if let Err(error) = kept {
            eprintln!("the pictures of what is behind the room can't be kept: {error}");
        }
        self.views.put(name, view);
    }

    // ---- for the self-check ----

    // Which place the desk's window was told to show.
    pub fn desk_looks_out_on(&self) -> Option<&str> {
        self.views.told.as_ref()?.of.as_ref().map(|(name, _)| name.as_str())
    }

    pub fn desk_weather(&self) -> Option<(Option<f32>, Falls)> {
        self.views.told.as_ref().map(|told| (told.hour, told.falls))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_place_has_a_view() {
        assert_eq!(name_of(Some(&Behind::Forest)).as_deref(), Some("forest"));
        assert_eq!((name_of(Some(&Behind::colour(0x112233))), name_of(None)), (None, None));
    }
}
