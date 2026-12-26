// The wallpapers somebody has from Wallpaper Engine, on their own PC. Its folders are only read. Its videos and its web pages can play
// here. What it calls a scene is a format of its own, and a program is never started.

use std::path::{Component, Path, PathBuf};

use serde::Deserialize;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{HSTRING, PCWSTR, w};

// What every wallpaper there has beside it.
pub const ABOUT: &str = "project.json";
// Its number on Steam.
const WORKSHOP: &str = "steamapps/workshop/content/431960";
const PROGRAM: &str = "steamapps/common/wallpaper_engine/projects";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Video,
    Page,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Paper {
    pub name: String,
    pub kind: Kind,
    pub folder: PathBuf,
    // In that folder.
    pub file: PathBuf,
    pub preview: Option<PathBuf>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Found {
    pub papers: Vec<Paper>,
    // How many there are that can't be shown here.
    pub others: usize,
}

#[derive(Deserialize)]
struct About {
    #[serde(default)]
    title: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    file: String,
    #[serde(default)]
    preview: String,
}

// A name inside a folder that says nothing of any other folder.
fn within(name: &str) -> Option<PathBuf> {
    let path = Path::new(name);
    (!name.is_empty() && path.components().all(|part| matches!(part, Component::Normal(_)))).then(|| path.to_owned())
}

pub fn read(folder: &Path) -> Option<Result<Paper, ()>> {
    let about = std::fs::read(folder.join(ABOUT)).ok()?;
    let about: About = serde_json::from_slice(about.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&about)).ok()?;
    let kind = match about.kind.to_lowercase().as_str() {
        "video" => Kind::Video,
        "web" => Kind::Page,
        _ => return Some(Err(())),
    };
    let file = within(&about.file).filter(|file| folder.join(file).is_file());
    let Some(file) = file else { return Some(Err(())) };
    let name = about.title.trim();
    let name = if name.is_empty() { folder.file_name()?.to_string_lossy().into_owned() } else { name.to_owned() };
    let preview = within(&about.preview).filter(|preview| folder.join(preview).is_file());
    Some(Ok(Paper { name, kind, folder: folder.to_owned(), file, preview }))
}

// All there are in Steam's folders, by their names.
pub fn find(steam: &[PathBuf]) -> Found {
    let mut found = Found::default();
    for library in steam {
        for place in [library.join(WORKSHOP), library.join(PROGRAM).join("myprojects"), library.join(PROGRAM).join("defaultprojects")] {
            for item in std::fs::read_dir(place).into_iter().flatten().flatten() {
                match read(&item.path()) {
                    Some(Ok(paper)) => found.papers.push(paper),
                    Some(Err(())) => found.others += 1,
                    None => {}
                }
            }
        }
    }
    found.papers.sort_by_key(|paper| (paper.name.to_lowercase(), paper.folder.clone()));
    found
}

// Steam's own list of its folders: lines like `"path"		"D:\\Games"`.
fn libraries(list: &str) -> Vec<PathBuf> {
    let path = |line: &str| {
        let said = line.trim().strip_prefix("\"path\"")?.trim();
        Some(PathBuf::from(said.strip_prefix('"')?.strip_suffix('"')?.replace("\\\\", "\\")))
    };
    list.lines().filter_map(path).collect()
}

pub fn steam() -> Vec<PathBuf> {
    // The self-check never looks at what the user has.
    if crate::is_checking() {
        return vec![crate::saves().join("steam")];
    }
    let mut said = [0u16; 1024];
    let mut long = size_of_val(&said) as u32;
    let asked = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Valve\\Steam"), w!("SteamPath"), RRF_RT_REG_SZ, None, Some(said.as_mut_ptr().cast()), Some(&mut long)) };
    if asked.is_err() {
        return Vec::new();
    }
    let steam = PathBuf::from(unsafe { HSTRING::from_wide(PCWSTR(said.as_ptr()).as_wide()) }.to_os_string());
    let list = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).unwrap_or_default();
    let mut all = libraries(&list);
    if !all.iter().any(|known| same(known, &steam)) {
        all.insert(0, steam);
    }
    all
}

fn same(one: &Path, other: &Path) -> bool {
    let plain = |path: &Path| path.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    plain(one) == plain(other)
}

// What the page of one is set to, as its maker or Wallpaper Engine left it. What begins it comes first.
pub fn page(folder: &Path) -> Option<(String, String)> {
    let about = std::fs::read(folder.join(ABOUT)).ok()?;
    let about: serde_json::Value = serde_json::from_slice(about.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&about)).ok()?;
    let begins = within(about["file"].as_str()?)?.to_string_lossy().replace('\\', "/");
    let set = &about["general"]["properties"];
    Some((begins, if set.is_object() { set.to_string() } else { "{}".into() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_says_where_its_games_are() {
        let list = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"D:\\\\Program Files (x86)\\\\Steam\"\n\t\t\"label\"\t\t\"\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"E:\\\\SteamLibrary\"\n\t}\n}";
        assert_eq!(libraries(list), [PathBuf::from("D:\\Program Files (x86)\\Steam"), PathBuf::from("E:\\SteamLibrary")]);
        assert!(same(Path::new("d:/program files (x86)/steam"), Path::new("D:\\Program Files (x86)\\Steam")));
    }

    #[test]
    fn only_what_can_play_here_is_found() {
        let steam = std::env::temp_dir().join(format!("happy-mask-engine-{}", std::process::id()));
        let put = |id: &str, about: &str, files: &[&str]| {
            let folder = steam.join(WORKSHOP).join(id);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(ABOUT), about).unwrap();
            files.iter().for_each(|file| std::fs::write(folder.join(file), "x").unwrap());
        };
        put("1", r#"{"title":"Sea","type":"video","file":"sea.mp4","preview":"preview.jpg"}"#, &["sea.mp4", "preview.jpg"]);
        put("2", "\u{FEFF}{\"title\":\" \",\"type\":\"Web\",\"file\":\"index.html\",\"general\":{\"properties\":{\"speed\":{\"value\":2}}}}", &["index.html"]);
        put("3", r#"{"title":"A scene","type":"scene","file":"scene.json"}"#, &["scene.json"]);
        put("4", r#"{"title":"A program","type":"application","file":"x.exe"}"#, &["x.exe"]);
        put("5", r#"{"title":"Out","type":"video","file":"..\\1\\sea.mp4"}"#, &[]);
        put("6", "nothing", &[]);
        let found = find(&[steam.clone()]);
        let shown: Vec<_> = found.papers.iter().map(|paper| (paper.name.as_str(), paper.kind, paper.preview.is_some())).collect();
        assert_eq!(shown, [("2", Kind::Page, false), ("Sea", Kind::Video, true)]);
        assert_eq!(found.others, 3);
        assert_eq!(page(&steam.join(WORKSHOP).join("2")), Some(("index.html".into(), r#"{"speed":{"value":2}}"#.into())));
        std::fs::remove_dir_all(steam).unwrap();
    }
}
