// The living paintings that come with Bombers: wallpapers of our own that move. Each is one large painting and the parts of it that
// move, drawn by the wallpapers' own page (`painting.js`) and not a video, so it is small and as sharp as the screen. `still.jpg` is how
// it looks at rest, for wherever it doesn't move.

macro_rules! painting {
    ($folder:literal: $($file:literal),+) => { &[$(($file, include_bytes!(concat!("../paintings/", $folder, "/", $file)) as &[u8])),+] };
}

struct Painting {
    // As the list of wallpapers calls it.
    wall: &'static str,
    folder: &'static str,
    still: &'static [u8],
    files: &'static [(&'static str, &'static [u8])],
}

const ALL: [Painting; 4] = [
    Painting {
        wall: "wall-night-rain",
        folder: "night-rain",
        still: include_bytes!("../paintings/night-rain/still.jpg"),
        files: painting!("night-rain": "paint.json", "base.jpg", "shine.png", "front-lantern.png", "front-hydrangea.png", "front-fern.png"),
    },
    Painting {
        wall: "wall-harbour",
        folder: "harbour",
        still: include_bytes!("../paintings/harbour/still.jpg"),
        files: painting!("harbour": "paint.json", "base.jpg", "sky.jpg", "sky-mask.png", "shine.png", "front-boat-red.png", "front-boat-white.png", "front-boat-yellow.png", "front-bougainvillea.png"),
    },
    Painting {
        wall: "wall-porch",
        folder: "porch",
        still: include_bytes!("../paintings/porch/still.jpg"),
        files: painting!("porch": "paint.json", "base.jpg", "sky.jpg", "sky-mask.png", "shine.png", "front-chime-fish.png", "front-chime-lemon.png", "front-chime-sea.png"),
    },
    Painting {
        wall: "wall-sea-wall",
        folder: "sea-wall",
        still: include_bytes!("../paintings/sea-wall/still.jpg"),
        files: painting!("sea-wall": "paint.json", "base.jpg", "sky.jpg", "sky-mask.png", "shine.png", "front-bush.png", "front-daisies.png", "front-lemon-tree.png", "front-tail-black.png", "front-tail-calico.png", "front-tail-tabby.png"),
    },
];

pub fn still(wall: &str) -> Option<&'static [u8]> {
    ALL.iter().find(|painting| painting.wall == wall).map(|painting| painting.still)
}

pub fn folder(wall: &str) -> Option<&'static str> {
    ALL.iter().find(|painting| painting.wall == wall).map(|painting| painting.folder)
}

// One of their files, as the page asks for it: `night-rain/base.jpg`. With what it is.
pub fn file(path: &str) -> Option<(&'static [u8], &'static str)> {
    let (folder, name) = path.split_once('/')?;
    let painting = ALL.iter().find(|painting| painting.folder == folder)?;
    let (_, bytes) = painting.files.iter().find(|(file, _)| *file == name)?;
    let kind = match name.rsplit_once('.')?.1 {
        "json" => "application/json",
        "jpg" => "image/jpeg",
        _ => "image/png",
    };
    Some((bytes, kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_a_painting_names_is_in_it() {
        for painting in &ALL {
            let says: serde_json::Value = serde_json::from_slice(file(&format!("{}/paint.json", painting.folder)).expect("it says what moves").0).expect("it can be read");
            let mut names = vec![says["base"].clone(), says["shine"]["mask"].clone()];
            names.extend([says["sky"]["src"].clone(), says["sky"]["mask"].clone()]);
            names.extend(says["fronts"].as_array().into_iter().flatten().map(|front| front["src"].clone()));
            for name in names.iter().filter_map(|name| name.as_str()) {
                let bytes = file(&format!("{}/{name}", painting.folder)).unwrap_or_else(|| panic!("{name} isn't there")).0;
                image::load_from_memory(bytes).expect("it is a picture");
            }
            let still = image::load_from_memory(painting.still).expect("so is that");
            assert!(still.width() >= 2560, "it covers a large window");
        }
    }
}
