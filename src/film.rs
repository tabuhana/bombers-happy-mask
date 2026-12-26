// A wallpaper that moves: a video, a GIF, or a page from Wallpaper Engine. It plays in a web view of its own, without sound, that lies
// under GPUI's drawing. It is apart from the other web views, because such a page comes from strangers: it gets no internet, no way
// out of its folder, and nothing of Bombers.
// All of it runs from the games' window's own message, like the other web views (see `play.rs`).

use std::cell::RefCell;
use std::path::PathBuf;

use futures::channel::mpsc::UnboundedSender;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{IStream, STGM_CREATE, STGM_READWRITE, STREAM_SEEK_END, STREAM_SEEK_SET};
use windows::Win32::UI::Shell::{SHCreateMemStream, SHCreateStreamOnFileEx};
use windows::core::{BOOL, HSTRING, Interface, PWSTR, w};

use crate::{painting, play};

// None of them leaves this PC: our page, the user's own copies that it shows, and a stranger's folder. Ours isn't at the same one as
// the copies, because a name that stands for a folder is never asked about here.
const SHOWS: &str = "wall.bombers.example";
const OURS: &str = "film.bombers.example";
const THEIRS: &str = "paper.bombers.example";
const PAGE: &str = "https://wall.bombers.example/";
const FILM: &str = include_str!("film.html");
const PAINTING: &str = include_str!("painting.js");
// No name on the internet is known here, no page may talk past that, and what is asked for all the same is refused (see `guard`).
const CLOSED: &str = "--disable-features=msSmartScreenProtection,HardwareMediaKeyHandling,msWebOOUI,msPdfOOUI --autoplay-policy=no-user-gesture-required --host-resolver-rules=\"MAP * ~NOTFOUND\" --force-webrtc-ip-handling-policy=disable_non_proxied_udp --disable-background-networking";
// Pages for Wallpaper Engine ask it for things. They get what the person who made one left set, and silence to dance to.
const FOR_PAGES: &str = include_str!("film.js");

// Our own copy of one.
#[derive(Clone, Debug, PartialEq)]
pub enum Film {
    // A file's name, among the pictures.
    File(String),
    // A living painting's folder (see `painting.rs`).
    Painting(&'static str),
    // A folder with a page in it, the page it begins with, and what it is set to.
    Page { folder: PathBuf, begins: String, set: String },
}

impl Film {
    // How our page is told of it.
    fn said(&self) -> Option<String> {
        match self {
            Film::File(name) => Some(serde_json::json!({ "wear": name }).to_string()),
            Film::Painting(folder) => Some(serde_json::json!({ "paint": folder }).to_string()),
            Film::Page { .. } => None,
        }
    }
}

pub enum Order {
    // The one that is shown from now on.
    Wear(Film),
    Show(bool),
    // Its first picture, for wherever it doesn't move.
    Still(String),
    // A stranger's page as it is now.
    Picture(PathBuf),
    // The same of whatever is worn, only to look at.
    Now,
    Close,
}

#[derive(Debug, PartialEq)]
pub enum News {
    Drew,
    Still { name: String, jpeg: Vec<u8> },
    // It can't be played, or no still can be made of it.
    Broke { name: String, why: String },
    Pictured(PathBuf),
    // A picture of it, or none if there can't be one.
    Now(Option<Vec<u8>>),
}

struct Inside {
    host: HWND,
    pictures: PathBuf,
    saves: PathBuf,
    tell: UnboundedSender<play::News>,
    environment: Option<ICoreWebView2Environment>,
    controller: Option<ICoreWebView2Controller>,
    // It is being made.
    comes: bool,
    // How often there was none to be had, one after the other.
    tried: u32,
    // Our page has said that it listens.
    listens: bool,
    size: (i32, i32),
    shown: bool,
    // What our page was asked to show and hasn't drawn yet. Asleep it never would.
    draws: bool,
    wears: Option<Film>,
    // What waits for the page.
    waits: Vec<String>,
}

thread_local! {
    static INSIDE: RefCell<Option<Inside>> = const { RefCell::new(None) };
}

// Never held while Windows is asked for something, because Windows may ask us something meanwhile.
fn inside<T>(ask: impl FnOnce(&mut Inside) -> T) -> Option<T> {
    INSIDE.with_borrow_mut(|inside| inside.as_mut().map(ask))
}

pub fn start(host: HWND, pictures: PathBuf, saves: PathBuf, tell: UnboundedSender<play::News>) {
    INSIDE.set(Some(Inside {
        host,
        pictures,
        saves,
        tell,
        environment: None,
        controller: None,
        comes: false,
        tried: 0,
        listens: false,
        size: (1, 1),
        shown: false,
        draws: false,
        wears: None,
        waits: Vec::new(),
    }));
}

fn say(news: News) {
    inside(|inside| inside.tell.unbounded_send(play::News::Film(news)).ok());
}

pub fn broke(why: String) {
    let name = inside(|inside| match &inside.wears {
        Some(Film::File(name)) => name.clone(),
        Some(Film::Painting(folder)) => (*folder).to_owned(),
        Some(Film::Page { folder, .. }) => folder.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        None => String::new(),
    });
    say(News::Broke { name: name.unwrap_or_default(), why });
}

pub fn fit(w: i32, h: i32) {
    if let Some(Some(controller)) = inside(|inside| {
        inside.size = (w, h);
        inside.controller.clone()
    }) {
        let _ = unsafe { controller.SetBounds(RECT { left: 0, top: 0, right: w, bottom: h }) };
    }
}

pub fn is_shown() -> bool {
    inside(|inside| inside.shown) == Some(true)
}

// Whether anybody can see it. One that nobody sees stands still.
pub fn see(seen: bool) {
    let Some((Some(controller), listens)) = inside(|inside| (inside.controller.clone(), inside.listens)) else { return };
    let mut was = BOOL::default();
    unsafe {
        let _ = controller.IsVisible(&mut was);
        if was.as_bool() == seen {
            return;
        }
        let _ = controller.SetIsVisible(seen);
    }
    if listens {
        tell(format!(r#"{{"goes":{seen}}}"#));
    }
    if !seen {
        rest(&controller);
    }
}

// Not only out of sight: it uses nothing at all. It falls asleep a moment later, and by then there may be something to draw again.
fn rest(controller: &ICoreWebView2Controller) {
    if inside(|inside| inside.draws) == Some(true) {
        return;
    }
    let done = TrySuspendCompletedHandler::create(Box::new(|_, _| {
        if let Some(Some(film)) = inside(|inside| inside.wears.clone().filter(|_| inside.draws)) {
            wake();
            film.said().into_iter().for_each(tell);
        }
        Ok(())
    }));
    let _ = unsafe { controller.CoreWebView2().and_then(|view| view.cast::<ICoreWebView2_3>()).and_then(|view| view.TrySuspend(&done)) };
}

// There is nothing left to stay awake for, unless it is seen.
fn drawn() {
    if let Some((false, Some(controller))) = inside(|inside| {
        inside.draws = false;
        (inside.shown, inside.controller.clone())
    }) {
        rest(&controller);
    }
}

// What is told to one that rests is lost.
fn wake() {
    if let Some(Some(controller)) = inside(|inside| inside.controller.clone()) {
        let _ = unsafe { controller.CoreWebView2().and_then(|view| view.cast::<ICoreWebView2_3>()).and_then(|view| view.Resume()) };
    }
}

fn tell(words: String) {
    let ready = inside(|inside| {
        let controller = inside.controller.clone().filter(|_| inside.listens);
        if controller.is_none() {
            inside.waits.push(words.clone());
        }
        controller
    });
    if let Some(Some(controller)) = ready {
        let _ = unsafe { controller.CoreWebView2().and_then(|view| view.PostWebMessageAsJson(&HSTRING::from(words))) };
    }
}

pub fn follow(order: Order) -> webview2_com::Result<()> {
    match order {
        Order::Wear(film) => {
            let was_page = inside(|inside| matches!(inside.wears.replace(film.clone()), Some(Film::Page { .. })));
            match film {
                // Out of a stranger's page only a new web view is sure to leave nothing of it behind.
                Film::File(_) | Film::Painting(_) if was_page == Some(true) => {
                    close();
                    make()?;
                }
                Film::File(_) | Film::Painting(_) => {
                    inside(|inside| inside.draws = true);
                    wake();
                    film.said().into_iter().for_each(tell);
                    make()?;
                }
                Film::Page { .. } => {
                    close();
                    make()?;
                }
            }
        }
        Order::Show(on) => {
            inside(|inside| inside.shown = on);
            play::see();
        }
        // Ours has to be there for that, also while a stranger's page is worn: then it comes back after.
        Order::Still(name) => {
            if inside(|inside| matches!(inside.wears, Some(Film::Page { .. }))) == Some(true) {
                close();
                inside(|inside| inside.wears = None);
            }
            wake();
            tell(serde_json::json!({ "still": name }).to_string());
            make()?;
        }
        Order::Picture(file) => picture(file)?,
        Order::Now => now().unwrap_or_else(|_| say(News::Now(None))),
        Order::Close => {
            inside(|inside| (inside.shown, inside.wears) = (false, None));
            play::see();
            close();
        }
    }
    Ok(())
}

// Beside the old one first, so that there is always a whole one.
fn picture(file: PathBuf) -> webview2_com::Result<()> {
    let Some(Some(controller)) = inside(|inside| inside.controller.clone()) else { return Ok(()) };
    let new = file.with_extension("new");
    unsafe {
        let stream = SHCreateStreamOnFileEx(&HSTRING::from(new.as_path()), (STGM_CREATE | STGM_READWRITE).0, 0, true, None)?;
        let kept = std::cell::Cell::new(Some(stream.clone()));
        let done = CapturePreviewCompletedHandler::create(Box::new(move |result| {
            // The file is only whole once nobody holds it.
            drop(kept.take());
            result?;
            match std::fs::rename(&new, &file) {
                Ok(()) => say(News::Pictured(file.clone())),
                Err(error) => eprintln!("a page's picture can't be kept: {error}"),
            }
            Ok(())
        }));
        controller.CoreWebView2()?.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &stream, &done)?;
    }
    Ok(())
}

fn now() -> webview2_com::Result<()> {
    let Some(Some(controller)) = inside(|inside| inside.controller.clone()) else {
        say(News::Now(None));
        return Ok(());
    };
    unsafe {
        let stream = SHCreateMemStream(None).ok_or_else(windows::core::Error::from_win32)?;
        let kept = stream.clone();
        let done = CapturePreviewCompletedHandler::create(Box::new(move |result| {
            say(News::Now(result.and_then(|()| all_of(&kept)).ok()));
            Ok(())
        }));
        controller.CoreWebView2()?.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &stream, &done)?;
    }
    Ok(())
}

fn all_of(stream: &IStream) -> windows::core::Result<Vec<u8>> {
    let mut long = 0;
    unsafe {
        stream.Seek(0, STREAM_SEEK_END, Some(&mut long))?;
        stream.Seek(0, STREAM_SEEK_SET, None)?;
        let mut bytes = vec![0; long as usize];
        let mut read = 0;
        stream.Read(bytes.as_mut_ptr().cast(), bytes.len() as u32, Some(&mut read)).ok()?;
        bytes.truncate(read as usize);
        Ok(bytes)
    }
}

fn close() {
    let old = inside(|inside| {
        inside.listens = false;
        inside.waits.clear();
        inside.controller.take()
    });
    if let Some(Some(old)) = old {
        let _ = unsafe { old.Close() };
    }
}

// The web view, if there is none yet. Whatever is wanted then is opened when it is there.
fn make() -> webview2_com::Result<()> {
    let Some((has, environment, saves, host)) = inside(|inside| {
        let has = inside.controller.is_some() || std::mem::replace(&mut inside.comes, true);
        (has, inside.environment.clone(), inside.saves.clone(), inside.host)
    }) else {
        return Ok(());
    };
    if has {
        return Ok(());
    }
    if let Some(environment) = environment {
        return make_view(&environment, host);
    }
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        let unseen = if crate::is_checking() { CLOSED.replacen("--disable-features=", "--disable-features=CalculateNativeWinOcclusion,", 1) } else { CLOSED.into() };
        options.set_additional_browser_arguments(unseen);
        CreateCoreWebView2EnvironmentWithOptions(
            None,
            &HSTRING::from(saves.join("films").as_path()),
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, environment| {
                if let Err(error) = result {
                    try_later(error.into());
                    return Ok(());
                }
                let Some(environment) = environment else { return Ok(()) };
                inside(|inside| inside.environment = Some(environment.clone()));
                make_view(&environment, host).unwrap_or_else(|error| broke(error.to_string()));
                Ok(())
            })),
        )?;
    }
    Ok(())
}

// The same as for the games and the pages.
fn try_later(error: webview2_com::Error) {
    let tried = inside(|inside| {
        (inside.environment, inside.comes) = (None, false);
        inside.tried += 1;
        inside.tried
    });
    if !play::comes_again(play::ForWhom::Film, tried.unwrap_or_default(), &error) {
        broke(error.to_string());
    }
}

pub fn try_again() {
    if inside(|inside| inside.wears.is_some() || !inside.waits.is_empty()) == Some(true) {
        make().unwrap_or_else(try_later);
    }
}

fn make_view(environment: &ICoreWebView2Environment, host: HWND) -> webview2_com::Result<()> {
    let of = environment.clone();
    let made = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |result, controller| {
        if let Err(error) = result {
            try_later(error.into());
            return Ok(());
        }
        inside(|inside| (inside.comes, inside.tried) = (false, 0));
        if let Some(controller) = controller {
            prepare(&of, &controller).unwrap_or_else(|error| broke(error.to_string()));
        }
        Ok(())
    }));
    unsafe { environment.CreateCoreWebView2Controller(host, &made)? };
    Ok(())
}

fn text(take: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> windows::core::Result<String> {
    let mut words = PWSTR::null();
    take(&mut words)?;
    Ok(take_pwstr(words))
}

fn is_at(address: &str, host: &str) -> bool {
    address.strip_prefix("https://").and_then(|rest| rest.strip_prefix(host)).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#']))
}

fn prepare(environment: &ICoreWebView2Environment, controller: &ICoreWebView2Controller) -> webview2_com::Result<()> {
    let Some((film, pictures, (w, h), shown)) = inside(|inside| (inside.wears.clone(), inside.pictures.clone(), inside.size, inside.shown)) else { return Ok(()) };
    let page = if let Some(Film::Page { folder, begins, set }) = film { Some((folder, begins, set)) } else { None };
    // Only our own page may read what comes from another name.
    let (host, hosts, reads): (_, &'static [&'static str], _) = if page.is_some() {
        (THEIRS, &[THEIRS], COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS)
    } else {
        (OURS, &[SHOWS, OURS], COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_ALLOW)
    };
    unsafe {
        controller.SetBounds(RECT { left: 0, top: 0, right: w, bottom: h })?;
        controller.cast::<ICoreWebView2Controller2>()?.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 })?;
        let view = controller.CoreWebView2()?;
        // For good: nothing takes it back.
        view.cast::<ICoreWebView2_8>()?.SetIsMuted(true)?;
        let settings = view.Settings()?.cast::<ICoreWebView2Settings3>()?;
        settings.SetAreBrowserAcceleratorKeysEnabled(false)?;
        settings.SetAreDefaultContextMenusEnabled(false)?;
        settings.SetAreDefaultScriptDialogsEnabled(false)?;
        settings.SetAreDevToolsEnabled(false)?;
        settings.SetAreHostObjectsAllowed(false)?;
        settings.SetIsStatusBarEnabled(false)?;
        settings.SetIsZoomControlEnabled(false)?;
        settings.SetIsWebMessageEnabled(page.is_none())?;
        guard(environment, &view, hosts)?;
        let folder = page.as_ref().map_or(&pictures, |(folder, ..)| folder);
        std::fs::create_dir_all(folder).unwrap_or_default();
        view.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(&HSTRING::from(host), &HSTRING::from(folder.as_path()), reads)?;

        let mut token = 0;
        let is_page = page.is_some();
        view.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                let mut fine = BOOL::default();
                if let Some(args) = args {
                    args.IsSuccess(&mut fine)?;
                }
                match (fine.as_bool(), is_page) {
                    (false, _) => broke("its page didn't load".into()),
                    // Ours says so itself, when there is a picture.
                    (true, true) => say(News::Drew),
                    (true, false) => {}
                }
                Ok(())
            })),
            &mut token,
        )?;
        view.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(|_, args| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(args) = args {
                    args.ProcessFailedKind(&mut kind)?;
                }
                if kind != COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
                    broke(format!("the web view stopped ({})", kind.0));
                }
                Ok(())
            })),
            &mut token,
        )?;
        if page.is_none() {
            view.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(|_, args| args.map_or(Ok(()), |args| hear(&args)))), &mut token)?;
        }
        inside(|inside| inside.controller = Some(controller.clone()));
        controller.SetIsVisible(shown || page.is_none())?;
        let Some((_, begins, set)) = page else {
            view.Navigate(&HSTRING::from(PAGE))?;
            return Ok(());
        };
        let begins = format!("https://{THEIRS}/{}", begins.replace('%', "%25").replace('#', "%23").replace('?', "%3F"));
        let open = view.clone();
        view.AddScriptToExecuteOnDocumentCreated(
            &HSTRING::from(FOR_PAGES.replace("SET_TO", &set)),
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |result, _| {
                result?;
                open.Navigate(&HSTRING::from(begins))
            })),
        )?;
        play::see();
    }
    Ok(())
}

// Nothing but its own folder is ever answered, it can't go anywhere else, open anything, ask for anything or save anything.
unsafe fn guard(environment: &ICoreWebView2Environment, view: &ICoreWebView2, hosts: &'static [&'static str]) -> webview2_com::Result<()> {
    let mut token = 0;
    let of = environment.clone();
    unsafe {
        view.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        view.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let request = args.Request()?;
                let address = text(|into| request.Uri(into))?;
                let ours = address.strip_prefix(PAGE).filter(|_| hosts[0] == SHOWS).and_then(|path| match path {
                    "" => Some((FILM.as_bytes(), "text/html; charset=utf-8")),
                    "painting.js" => Some((PAINTING.as_bytes(), "text/javascript; charset=utf-8")),
                    path => painting::file(path),
                });
                if let Some((bytes, kind)) = ours {
                    let body: Option<IStream> = SHCreateMemStream(Some(bytes));
                    let kind = HSTRING::from(format!("Content-Type: {kind}"));
                    args.SetResponse(&of.CreateWebResourceResponse(body.as_ref(), 200, w!("OK"), &kind)?)?;
                } else if !hosts.iter().any(|host| is_at(&address, host)) && !["data:", "blob:"].iter().any(|inline| address.starts_with(inline)) {
                    args.SetResponse(&of.CreateWebResourceResponse(None, 403, w!("Closed"), w!(""))?)?;
                }
                Ok(())
            })),
            &mut token,
        )?;
        let stays = move || {
            NavigationStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let address = text(|into| args.Uri(into))?;
                if is_at(&address, hosts[0]) || address == "about:blank" || address == "about:srcdoc" { Ok(()) } else { args.SetCancel(true) }
            }))
        };
        view.add_NavigationStarting(&stays(), &mut token)?;
        view.add_FrameNavigationStarting(&stays(), &mut token)?;
        view.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_, args| args.map_or(Ok(()), |args| args.SetHandled(true)))), &mut token)?;
        view.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| args.map_or(Ok(()), |args| args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)))),
            &mut token,
        )?;
        view.cast::<ICoreWebView2_4>()?.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(|_, args| args.map_or(Ok(()), |args| args.SetCancel(true)))), &mut token)?;
    }
    Ok(())
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "says")]
enum Says {
    Hello,
    Drew,
    Still { name: String, jpeg: String },
    Broke { name: String, why: String },
}

fn hear(args: &ICoreWebView2WebMessageReceivedEventArgs) -> windows::core::Result<()> {
    if text(|into| unsafe { args.Source(into) })? != PAGE {
        return Ok(());
    }
    let words = text(|into| unsafe { args.TryGetWebMessageAsString(into) })?;
    match serde_json::from_str(&words) {
        Ok(Says::Hello) => {
            let waits = inside(|inside| {
                inside.listens = true;
                // It may have been told before it was there, or be a new one in the old one's place.
                let mut waits = std::mem::take(&mut inside.waits);
                if let Some(words) = inside.wears.as_ref().and_then(Film::said) {
                    waits.retain(|words| !words.starts_with(r#"{"wear""#) && !words.starts_with(r#"{"paint""#));
                    waits.push(words);
                }
                waits.push(format!(r#"{{"goes":{}}}"#, inside.shown));
                waits
            });
            waits.unwrap_or_default().into_iter().for_each(tell);
        }
        Ok(Says::Drew) => {
            drawn();
            say(News::Drew);
        }
        Ok(Says::Still { name, jpeg }) => {
            use base64::Engine as _;
            match base64::engine::general_purpose::STANDARD.decode(jpeg.rsplit(',').next().unwrap_or_default()) {
                Ok(jpeg) => say(News::Still { name, jpeg }),
                Err(error) => say(News::Broke { name, why: error.to_string() }),
            }
            // It was only there for that.
            if inside(|inside| inside.shown) == Some(false) {
                see(false);
            }
        }
        Ok(Says::Broke { name, why }) => {
            drawn();
            say(News::Broke { name, why });
        }
        Err(error) => eprintln!("the wallpaper's page said {words:.80}: {error}"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_but_its_own_folder_is_its_own() {
        for ours in ["https://paper.bombers.example/index.html", "https://paper.bombers.example", "https://paper.bombers.example/a/b.js?x=1"] {
            assert!(is_at(ours, THEIRS), "{ours}");
        }
        for other in ["http://paper.bombers.example/", "https://paper.bombers.example.com/", "https://paper.bombers.example@evil.com/", "https://192.168.1.1/", "file:///C:/", "https://film.bombers.example/", PAGE] {
            assert!(!is_at(other, THEIRS), "{other}");
        }
    }
}
