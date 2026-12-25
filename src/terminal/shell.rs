// Which shell a terminal runs, and what that finds round it. It is the one the user's own Windows Terminal opens with.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use alacritty_terminal::tty;
use serde_json::Value;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
use windows::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

const SETTINGS: [&str; 3] = [
    r"Packages\Microsoft.WindowsTerminal_8wekyb3d8bbwe\LocalState\settings.json",
    r"Packages\Microsoft.WindowsTerminalPreview_8wekyb3d8bbwe\LocalState\settings.json",
    r"Microsoft\Windows Terminal\settings.json",
];
const POWERSHELL: &str = r"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe";
const FONT: &str = "Cascadia Mono";

// How a path has to be written for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tongue {
    Bash,
    Wsl,
    PowerShell,
    Cmd,
}

pub struct Shell {
    pub line: String,
    folder: PathBuf,
    around: HashMap<String, String>,
    pub font: String,
    pub tongue: Tongue,
}

impl Shell {
    pub fn find(fonts: &[String]) -> Shell {
        let mut around = fresh().unwrap_or_else(|error| {
            eprintln!("a terminal gets what this program was started with: {error}");
            HashMap::new()
        });
        let profile = settings(&around).and_then(|settings| Profile::first(&settings)).unwrap_or_default();
        let mut line = expand(profile.line.as_deref().unwrap_or(POWERSHELL), &around);
        let home = around.get("USERPROFILE").map(PathBuf::from).or_else(std::env::home_dir).unwrap_or_default();
        let mut folder = profile.folder.map(|folder| PathBuf::from(expand(&folder, &around))).filter(|folder| folder.is_dir()).unwrap_or(home);
        around.insert("TERM".into(), "xterm-256color".into());
        around.insert("COLORTERM".into(), "truecolor".into());
        if crate::is_checking() {
            folder = crate::saves();
            line = for_a_check(&line, &folder, &mut around);
        }
        let font = profile.font.filter(|font| fonts.contains(font)).unwrap_or(FONT.into());
        Shell { tongue: Tongue::of(&line), line, folder, around, font }
    }

    pub fn options(&self) -> tty::Options {
        tty::Options {
            shell: Some(tty::Shell::new(self.line.clone(), Vec::new())),
            working_directory: Some(self.folder.clone()),
            drain_on_exit: true,
            env: self.around.clone(),
            escape_args: false,
        }
    }
}

// The self-check's reads nothing of the user's, keeps no history, and has notes of its own.
fn for_a_check(theirs: &str, folder: &Path, around: &mut HashMap<String, String>) -> String {
    let own = folder.to_string_lossy();
    for (name, value) in [("HOME", &*own), ("TATL_HOME", &own), ("HISTFILE", "/dev/null"), ("PS1", "$ ")] {
        around.insert(name.into(), value.into());
    }
    let bash = theirs.to_lowercase().find("bash.exe").filter(|_| Tongue::of(theirs) == Tongue::Bash);
    match bash {
        Some(at) => format!("\"{}\" --norc --noprofile -i", theirs[..at + "bash.exe".len()].trim_matches('"')),
        None => "cmd.exe".into(),
    }
}

// What Windows gives a program the user starts. This one may have been started by something with more in it, and none of that
// is the shell's business. It is asked each time, so what was installed since can be found.
fn fresh() -> anyhow::Result<HashMap<String, String>> {
    let mut around = HashMap::new();
    unsafe {
        let mut user = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_DUPLICATE, &mut user)?;
        let mut block = null_mut();
        let made = CreateEnvironmentBlock(&mut block, Some(user), false);
        CloseHandle(user)?;
        made?;
        let mut at = block.cast_const().cast::<u16>();
        loop {
            let long = (0..).take_while(|nth| *at.add(*nth) != 0).count();
            if long == 0 {
                break;
            }
            let entry = String::from_utf16_lossy(std::slice::from_raw_parts(at, long));
            if let Some((name, value)) = entry.split_once('=').filter(|(name, _)| !name.is_empty()) {
                around.insert(name.into(), value.into());
            }
            at = at.add(long + 1);
        }
        DestroyEnvironmentBlock(block)?;
    }
    Ok(around)
}

// A shell also gets whatever this program has round it, so what isn't Windows' own goes, all but the folder Bombers is told to use.
// It has to come before anything else runs beside it.
pub fn forget_who_started_us() {
    let Ok(fresh) = fresh() else { return };
    for (name, _) in std::env::vars_os() {
        let known = name.to_string_lossy();
        let stays = known.starts_with('=') || known == bombers_shared::FOLDER || fresh.keys().any(|kept| kept.eq_ignore_ascii_case(&known));
        if !stays {
            unsafe { std::env::remove_var(&name) };
        }
    }
}

fn settings(around: &HashMap<String, String>) -> Option<Value> {
    let folder = Path::new(around.get("LOCALAPPDATA")?);
    let said = SETTINGS.iter().find_map(|file| std::fs::read_to_string(folder.join(file)).ok())?;
    let read = serde_json::from_str(&strict(&said));
    read.inspect_err(|error| eprintln!("Windows Terminal's settings can't be read: {error}")).ok()
}

// Its file may have comments, and a comma too many.
fn strict(loose: &str) -> String {
    let mut strict = String::with_capacity(loose.len());
    let mut rest = loose.trim_start_matches('\u{feff}').chars().peekable();
    let mut in_words = false;
    while let Some(letter) = rest.next() {
        match letter {
            '\\' if in_words => {
                strict.push(letter);
                strict.extend(rest.next());
                continue;
            }
            '"' => in_words = !in_words,
            _ if in_words => {}
            '/' if rest.peek() == Some(&'/') => {
                while rest.next_if(|letter| *letter != '\n').is_some() {}
                continue;
            }
            '/' if rest.peek() == Some(&'*') => {
                rest.next();
                let mut was = ' ';
                while let Some(letter) = rest.next() {
                    if (was, letter) == ('*', '/') {
                        break;
                    }
                    was = letter;
                }
                continue;
            }
            ']' | '}' => {
                let end = strict.trim_end().len();
                if strict[..end].ends_with(',') {
                    strict.truncate(end - 1);
                }
            }
            _ => {}
        }
        strict.push(letter);
    }
    strict
}

#[derive(Debug, Default, PartialEq)]
struct Profile {
    line: Option<String>,
    folder: Option<String>,
    font: Option<String>,
}

impl Profile {
    // The one it opens with.
    fn first(settings: &Value) -> Option<Profile> {
        let profiles = &settings["profiles"];
        let all = profiles["list"].as_array().or(profiles.as_array())?;
        let first = &settings["defaultProfile"];
        let first = all.iter().find(|profile| profile["guid"] == *first || profile["name"] == *first)?;
        // It can say only some of it itself.
        let word = |what: &str| [first, &profiles["defaults"]].iter().find_map(|said| Some(said.pointer(what)?.as_str()?.to_owned()));
        let made = || match first["source"].as_str()? {
            "Windows.Terminal.PowershellCore" => Some("pwsh.exe".into()),
            "Windows.Terminal.Wsl" => Some(format!("wsl.exe -d \"{}\"", first["name"].as_str()?)),
            _ => None,
        };
        Some(Profile {
            line: word("/commandline").or_else(made),
            folder: word("/startingDirectory"),
            font: word("/font/face").or_else(|| word("/fontFace")),
        })
    }
}

// Puts what %NAMES% stand for in their place.
fn expand(text: &str, around: &HashMap<String, String>) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        let named = after.split_once('%').and_then(|(name, after)| {
            let value = around.iter().find(|(known, _)| known.eq_ignore_ascii_case(name))?.1;
            Some((value, after))
        });
        match named {
            Some((value, after)) => {
                out.push_str(value);
                rest = after;
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out + rest
}

impl Tongue {
    fn of(line: &str) -> Tongue {
        let line = line.trim_start().to_lowercase();
        let program = match line.strip_prefix('"') {
            Some(rest) => rest.split('"').next().unwrap_or_default(),
            None => line.find(".exe").map_or(line.split(' ').next().unwrap_or_default(), |end| &line[..end]),
        };
        let name = program.rsplit(['\\', '/']).next().unwrap_or_default().trim_end_matches(".exe");
        match name {
            // Windows has a bash.exe of its own, which is the other Linux.
            "wsl" => Tongue::Wsl,
            "bash" if program.contains("system32") || program == "bash" => Tongue::Wsl,
            "bash" | "sh" | "zsh" | "fish" => Tongue::Bash,
            "pwsh" | "powershell" => Tongue::PowerShell,
            _ => Tongue::Cmd,
        }
    }

    // Quoted when there is anything in it the shell could read as something else.
    pub fn path(self, path: &Path) -> String {
        let path = path.to_string_lossy();
        let path = match self {
            Tongue::Bash => path.replace('\\', "/"),
            Tongue::Wsl => {
                let path = path.replace('\\', "/");
                match path.split_once(':') {
                    Some((drive, rest)) if drive.len() == 1 => format!("/mnt/{}{rest}", drive.to_lowercase()),
                    _ => path,
                }
            }
            Tongue::PowerShell | Tongue::Cmd => path.into_owned(),
        };
        if path.chars().all(|letter| letter.is_alphanumeric() || "/\\:._-".contains(letter)) {
            return path;
        }
        let has = |any: &str| path.contains(|letter| any.contains(letter));
        match self {
            Tongue::Bash | Tongue::Wsl if has("$`!") => format!("'{}'", path.replace('\'', r"'\''")),
            // It takes curly quotes for quotes.
            Tongue::PowerShell if has("$`“”„") => {
                let twice = path.chars().flat_map(|letter| [letter].into_iter().chain("'‘’‚‛".contains(letter).then_some(letter)));
                format!("'{}'", twice.collect::<String>())
            }
            _ => format!("\"{path}\""),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAID: &str = r#"// Mine
    {
        "defaultProfile": "{b}", /* the
        second */
        "profiles": {
            "defaults": { "font": { "face": "Some // Font", }, },
            "list": [
                { "guid": "{a}", "name": "PowerShell", "source": "Windows.Terminal.PowershellCore" },
                { "guid": "{b}", "commandline": "D:\\Program Files\\Git\\bin\\bash.exe", "startingDirectory": "%userprofile%\\x", "font": { "size": 12 } },
                { "guid": "{c}", "name": "Arch", "source": "Windows.Terminal.Wsl" },
            ],
        },
    }"#;

    #[test]
    fn it_is_the_one_windows_terminal_opens_with() {
        let mut settings: Value = serde_json::from_str(&strict(SAID)).unwrap();
        let first = Profile::first(&settings).unwrap();
        assert_eq!(first.line.as_deref(), Some(r"D:\Program Files\Git\bin\bash.exe"));
        assert_eq!(first.folder.as_deref(), Some(r"%userprofile%\x"));
        assert_eq!(first.font.as_deref(), Some("Some // Font"));
        for (id, line) in [("{a}", "pwsh.exe"), ("{c}", "wsl.exe -d \"Arch\"")] {
            settings["defaultProfile"] = id.into();
            assert_eq!(Profile::first(&settings).unwrap().line.as_deref(), Some(line));
        }
    }

    #[test]
    fn names_between_percent_signs_are_filled_in() {
        let around = HashMap::from([("UserProfile".into(), r"C:\Users\me".into())]);
        assert_eq!(expand(r"%userprofile%\notes", &around), r"C:\Users\me\notes");
        assert_eq!(expand("100% of %nobody% knows", &around), "100% of %nobody% knows");
    }

    #[test]
    fn each_shell_is_known() {
        let shells = [
            (r"D:\Program Files\Git\bin\bash.exe", Tongue::Bash),
            (r#""C:\Program Files\Git\bin\bash.exe" -i -l"#, Tongue::Bash),
            (r"C:\Windows\System32\bash.exe", Tongue::Wsl),
            (r"C:\Windows\system32\wsl.exe -d Arch", Tongue::Wsl),
            ("pwsh.exe -NoLogo", Tongue::PowerShell),
            (r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe", Tongue::PowerShell),
            (r"C:\Windows\System32\cmd.exe", Tongue::Cmd),
        ];
        for (line, tongue) in shells {
            assert_eq!(Tongue::of(line), tongue, "{line}");
        }
    }

    #[test]
    fn a_path_is_quoted_when_it_has_to_be() {
        let paths = [
            (Tongue::Bash, r"D:\art\lake.png", "D:/art/lake.png"),
            (Tongue::Bash, r"D:\my art\lake.png", "\"D:/my art/lake.png\""),
            (Tongue::Bash, r"D:\it's $5\a.png", r"'D:/it'\''s $5/a.png'"),
            (Tongue::Wsl, r"D:\my art\a.png", "\"/mnt/d/my art/a.png\""),
            (Tongue::PowerShell, r"D:\it's $5\a.png", r"'D:\it''s $5\a.png'"),
            (Tongue::PowerShell, r"D:\a & b.png", "\"D:\\a & b.png\""),
            (Tongue::Cmd, r"D:\art\lake.png", r"D:\art\lake.png"),
            (Tongue::Cmd, r"D:\a, b.png", "\"D:\\a, b.png\""),
        ];
        for (tongue, path, typed) in paths {
            assert_eq!(tongue.path(Path::new(path)), typed);
        }
    }

    #[test]
    fn a_shell_gets_what_windows_gives_everyone() {
        let around = fresh().unwrap();
        assert!(around.keys().any(|name| name.eq_ignore_ascii_case("PATH")));
        assert!(!around.contains_key("CARGO_MANIFEST_DIR"));
    }
}
