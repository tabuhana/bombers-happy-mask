// Where everything in the town stands, which look it wears, and the hour that is held. Happy Mask keeps it in a file of its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

// As many tiles across as the town has places for, and as many things on a wall. The page has the same numbers.
const ACROSS: u8 = 3;
const HOOKS: u8 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Part {
    Desk,
    Television,
    RecordPlayer,
    Notebook,
    Health,
    Money,
    Clock,
    Calendar,
    Weather,
    Moods,
    // The sun or the moon, on its ring.
    Sun,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    Left,
    Right,
}

// What falls from the sky.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Falls {
    Clear,
    Rain,
    Snow,
}

// What is behind the room. The page draws it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Behind {
    Forest,
    City,
    River,
    // As the page writes one: #4f8a5b.
    Colour(String),
}

impl Behind {
    pub fn colour(colour: u32) -> Behind {
        Behind::Colour(format!("#{:06x}", colour & 0xFFFFFF))
    }

    pub fn is_colour(&self) -> Option<u32> {
        let Behind::Colour(written) = self else { return None };
        let digits = written.strip_prefix('#').filter(|digits| digits.len() == 6)?;
        u32::from_str_radix(digits, 16).ok()
    }
}

const TILES: [(Part, (u8, u8)); 6] = [
    (Part::Desk, (0, 0)),
    (Part::Television, (1, 0)),
    (Part::RecordPlayer, (0, 1)),
    (Part::Health, (2, 0)),
    (Part::Notebook, (1, 1)),
    (Part::Money, (0, 2)),
];
// Counted from the corner between the walls.
const WALL: [(Part, (Side, u8)); 4] = [
    (Part::Clock, (Side::Left, 0)),
    (Part::Moods, (Side::Left, 2)),
    (Part::Calendar, (Side::Right, 0)),
    (Part::Weather, (Side::Right, 2)),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stands {
    pub look: String,
    // None is live: the time it is.
    pub hour: Option<f32>,
    // None is live here too: what the forecast says.
    pub weather: Option<Falls>,
    // It goes with any of them.
    pub wind: bool,
    // None is only the sky.
    pub behind: Option<Behind>,
    pub tiles: BTreeMap<Part, (u8, u8)>,
    pub wall: BTreeMap<Part, (Side, u8)>,
}

impl Default for Stands {
    fn default() -> Stands {
        Stands { look: "cosy".into(), hour: None, weather: None, wind: false, behind: None, tiles: TILES.into(), wall: WALL.into() }
    }
}

// Every part has a place, and none has another's.
fn mend<At: Copy + PartialEq>(places: &mut BTreeMap<Part, At>, first: &[(Part, At)], every: &[At]) {
    let mut taken = Vec::new();
    places.retain(|part, at| {
        let is_good = first.iter().any(|(known, _)| known == part) && every.contains(at) && !taken.contains(at);
        if is_good {
            taken.push(*at);
        }
        is_good
    });
    for (part, at) in first {
        if !places.contains_key(part) {
            let free = if taken.contains(at) { every.iter().find(|at| !taken.contains(at)) } else { Some(at) };
            if let Some(at) = free {
                taken.push(*at);
                places.insert(*part, *at);
            }
        }
    }
}

impl Stands {
    pub fn mended(mut self, looks: &[Look]) -> Stands {
        let cells: Vec<_> = (0..ACROSS).flat_map(|x| (0..ACROSS).map(move |z| (x, z))).collect();
        let hooks: Vec<_> = [Side::Left, Side::Right].into_iter().flat_map(|side| (0..HOOKS).map(move |nth| (side, nth))).collect();
        mend(&mut self.tiles, &TILES, &cells);
        mend(&mut self.wall, &WALL, &hooks);
        self.hour = self.hour.filter(|hour| (0.0..24.0).contains(hour));
        self.behind = self.behind.filter(|behind| !matches!(behind, Behind::Colour(_)) || behind.is_colour().is_some());
        if !looks.iter().any(|look| look.id == self.look) {
            self.look = Stands::default().look;
        }
        self
    }

    pub fn load(file: &Path, looks: &[Look]) -> Stands {
        let Ok(saved) = std::fs::read(file) else { return Stands::default() };
        let stands = serde_json::from_slice(&saved).unwrap_or_else(|error| {
            eprintln!("the town could not be read ({error}). It is kept as town-broken.json.");
            let _ = std::fs::rename(file, file.with_file_name("town-broken.json"));
            Stands::default()
        });
        stands.mended(looks)
    }

    // Everything but the time and the weather.
    pub fn is_laid_out_as(&self, other: &Stands) -> bool {
        (&self.look, &self.behind, &self.tiles, &self.wall) == (&other.look, &other.behind, &other.tiles, &other.wall)
    }
}

// A folder of models. What one doesn't have, the page takes from the first.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub id: String,
    pub name: String,
    pub picture: PathBuf,
}

pub fn looks(folder: &Path) -> Vec<Look> {
    #[derive(Deserialize)]
    struct About {
        name: String,
    }
    let read = |entry: std::io::Result<std::fs::DirEntry>| -> anyhow::Result<Look> {
        let folder = entry?.path();
        let about: About = serde_json::from_slice(&std::fs::read(folder.join("look.json"))?)?;
        let id = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
        Ok(Look { id, name: about.name, picture: folder.join("look.png") })
    };
    let entries = std::fs::read_dir(folder).into_iter().flatten();
    let mut looks: Vec<_> = entries.filter_map(|entry| read(entry).inspect_err(|error| eprintln!("a look can't be read: {error}")).ok()).collect();
    looks.sort_by(|one, two| one.id.cmp(&two.id));
    looks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cosy() -> Vec<Look> {
        vec![Look { id: "cosy".into(), name: "Cosy".into(), picture: PathBuf::new() }]
    }

    #[test]
    fn it_is_the_same_after_being_kept() {
        let mut stands = Stands { hour: Some(21.5), weather: None, wind: true, ..Stands::default() };
        stands.tiles.insert(Part::Money, (2, 2));
        stands.wall.insert(Part::Clock, (Side::Right, 1));
        let kept = serde_json::to_string(&stands).unwrap();
        assert!(kept.contains(r#""record-player":[0,1]"#) && kept.contains(r#""clock":["right",1]"#), "{kept}");
        assert_eq!(serde_json::from_str::<Stands>(&kept).unwrap().mended(&cosy()), stands);
    }

    #[test]
    fn what_is_behind_it_is_written_as_the_page_reads_it() {
        let written = |behind| serde_json::to_string(&Stands { behind, ..Stands::default() }).unwrap();
        assert!(written(Some(Behind::Forest)).contains(r#""behind":"forest""#));
        assert!(written(Some(Behind::colour(0x0F8A5B))).contains(r##""behind":{"colour":"#0f8a5b"}"##));
        let read = |behind: &str| serde_json::from_str::<Stands>(&format!(r#"{{"behind":{behind}}}"#)).unwrap().mended(&cosy()).behind;
        assert_eq!(read(r##"{"colour":"#0f8a5b"}"##).and_then(|behind| behind.is_colour()), Some(0x0F8A5B));
        assert_eq!((read(r#"{"colour":"green"}"#), read("null")), (None, None));
    }

    #[test]
    fn every_part_has_a_place_of_its_own() {
        let odd = r#"{"look":"gone","hour":99,"tiles":{"desk":[1,1],"money":[1,1],"health":[9,0],"sun":[2,2]},"wall":{"clock":["right",0]}}"#;
        let stands = serde_json::from_str::<Stands>(odd).unwrap().mended(&cosy());
        assert_eq!((stands.look.as_str(), stands.hour), ("cosy", None));
        // It was kept before there was any weather.
        assert_eq!((stands.weather, stands.wind), (None, false));
        assert_eq!(stands.tiles.keys().copied().collect::<Vec<_>>(), [Part::Desk, Part::Television, Part::RecordPlayer, Part::Notebook, Part::Health, Part::Money]);
        assert_eq!((stands.tiles[&Part::Desk], stands.wall[&Part::Clock]), ((1, 1), (Side::Right, 0)));
        let mut tiles: Vec<_> = stands.tiles.values().collect();
        let mut wall: Vec<_> = stands.wall.values().collect();
        tiles.sort();
        tiles.dedup();
        wall.sort();
        wall.dedup();
        assert_eq!((tiles.len(), wall.len()), (6, 4));
    }

    #[test]
    fn every_look_that_comes_with_it_can_be_read() {
        let looks = looks(&crate::here().join("town/looks"));
        assert_eq!(looks.iter().map(|look| look.id.as_str()).collect::<Vec<_>>(), ["cosy", "first"]);
        assert!(looks.iter().all(|look| look.picture.is_file()));
    }
}
