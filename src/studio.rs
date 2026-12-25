// Draws the pictures on Home: the photo in its frame with its words and tape, turned, with a soft shadow under it.
// GPUI can't turn a picture, so each is drawn here at the size it shows, away from the window's own thread.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Context;
use gpui::{DevicePixels, RenderImage, SvgRenderer, SvgSize, SvgTextFont, size};
use image::imageops::{FilterType, crop_imm, resize};
use image::{DynamicImage, Frame, GenericImageView, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use tiny_skia::{
    ColorU8, FillRule, FilterQuality, IntSize, Paint, Path, PathBuilder, Pattern, Pixmap, PixmapPaint, PremultipliedColorU8, Rect,
    SpreadMode, Transform,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppRGBA, IWICImagingFactory, WICConvertBitmapSource, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::SHCreateMemStream;

use crate::board::{Cut, Look, Print, Side, Source, Tape};
use crate::look::picture;

// Paper and ink.
pub const FRAMES: [(u32, u32); 7] = [
    (0xFCFBF7, 0x3A3633),
    (0x26222B, 0xEDE6F0),
    (0xC9A77C, 0x3F2E1B),
    (0xF0C9C0, 0x5A3530),
    (0xC6D2B6, 0x34402A),
    (0xBCD2E2, 0x27394A),
    (0xF3DE9B, 0x54431A),
];

pub const TAPES: [u32; 8] = [0xE8D49A, 0xF2A7B5, 0xF0B183, 0xB7D3A0, 0xA9C9E8, 0xCDB4E3, 0xFBFAF6, 0x3B3640];

// The pictures that come with Happy Mask, with their shapes.
pub const ART: [(&str, f32); 4] =
    [("art-poster", 2.0 / 3.0), ("art-flowers", 8.0 / 15.0), ("art-lake", 1.0), ("art-sticker", 1.0)];
pub const WALLPAPERS: [&str; 5] = ["wall-dusk", "wall-sea", "wall-meadow", "wall-paper", "wall-plum"];

const HAND: &str = "Segoe Print";
pub const WRITE_HERE: &str = "Write here";
const LARGEST_PHOTO: u32 = 1600;
const LARGEST_WALLPAPER: u32 = 2560;
const MOST_PIXELS: u64 = 200_000_000;
const THUMB: u32 = 260;
const WALL_CARD: u32 = 900;
// The shadow is soft, so a small one stretched looks the same.
const SHADE_SHRUNK: f32 = 4.0;
const SHADE: (u8, u8, u8) = (0x0E, 0x08, 0x18);
const SHADE_STRENGTH: f32 = 0.38;

#[derive(Clone)]
pub struct Studio {
    renderer: SvgRenderer,
    folder: PathBuf,
    photos: Arc<Mutex<HashMap<Source, Arc<RgbaImage>>>>,
}

pub struct Card {
    face: Pixmap,
    shade: Pixmap,
    wide: f32,
    soft: f32,
}

// The user's own picture, kept.
pub struct Kept {
    pub source: Source,
    pub shape: f32,
    // Cut out already: there is nothing in its corners, so a frame would only show through it.
    pub is_cut_out: bool,
}

// A picture ready to show, and its size as a share of the card's width.
#[derive(Clone)]
pub struct Drawn {
    pub image: Arc<RenderImage>,
    pub w: f32,
    pub h: f32,
}

fn premultiply(pixels: &mut RgbaImage) {
    for pixel in pixels.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let through = ColorU8::from_rgba(r, g, b, a).premultiply();
        pixel.0 = [through.red(), through.green(), through.blue(), through.alpha()];
    }
}

fn shrunk(picture: DynamicImage, largest: u32) -> DynamicImage {
    if picture.width().max(picture.height()) > largest { picture.resize(largest, largest, FilterType::Triangle) } else { picture }
}

fn decode(bytes: &[u8]) -> anyhow::Result<DynamicImage> {
    let mut decoder = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?.into_decoder()?;
    // Phones save a photo lying down and note which way is up.
    let up = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(up);
    Ok(picture)
}

// Windows opens kinds that `image` can't, like the AVIF of many websites and the HEIC of an iPhone.
fn by_windows(bytes: &[u8]) -> anyhow::Result<DynamicImage> {
    let read = || unsafe {
        let factory: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = SHCreateMemStream(Some(bytes)).context("no room for the picture")?;
        let decoder = factory.CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
        let frame = WICConvertBitmapSource(&GUID_WICPixelFormat32bppRGBA, &decoder.GetFrame(0)?)?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h)?;
        anyhow::ensure!(w > 0 && h > 0 && w as u64 * h as u64 <= MOST_PIXELS, "a picture of {w} by {h}");
        let mut pixels = RgbaImage::new(w, h);
        frame.CopyPixels(std::ptr::null(), w * 4, &mut pixels)?;
        Ok(DynamicImage::ImageRgba8(pixels))
    };
    unsafe {
        let began = CoInitializeEx(None, COINIT_MULTITHREADED);
        let picture = read();
        if began.is_ok() {
            CoUninitialize();
        }
        picture
    }
}

pub fn is_drawing(bytes: &[u8]) -> bool {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]);
    start.trim_start_matches('\u{FEFF}').trim_start().starts_with('<') && start.contains("<svg")
}

// There is nothing in any of its corners.
fn is_cut_out(picture: &impl GenericImageView<Pixel = image::Rgba<u8>>) -> bool {
    let (w, h) = picture.dimensions();
    w > 0 && h > 0 && [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].into_iter().all(|(x, y)| picture.get_pixel(x, y).0[3] < 16)
}

// GPUI takes blue first.
fn to_show(mut pixels: RgbaImage) -> Arc<RenderImage> {
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Arc::new(RenderImage::new(vec![Frame::new(pixels)]))
}

impl Studio {
    pub fn new(renderer: SvgRenderer, folder: PathBuf) -> Studio {
        Studio { renderer, folder, photos: Arc::default() }
    }

    fn drawing(&self, svg: &[u8], w: u32, h: u32) -> anyhow::Result<RgbaImage> {
        let fits = SvgSize::Size(size(DevicePixels(w as i32), DevicePixels(h as i32)));
        let drawn = self.renderer.render_parsed(&self.renderer.parse_svg(svg)?, fits)?;
        let real = drawn.size(0);
        let bytes = drawn.as_bytes(0).context("nothing was drawn")?.to_vec();
        let mut pixels = RgbaImage::from_raw(real.width.0 as u32, real.height.0 as u32, bytes).context("a drawing of the wrong size")?;
        for pixel in pixels.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        Ok(pixels)
    }

    fn read(&self, source: &Source, largest: u32) -> anyhow::Result<RgbaImage> {
        match source {
            Source::Art(name) => {
                self.drawing(picture(name).with_context(|| format!("no art called {name}"))?, largest, largest)
            }
            Source::File(name) if name.ends_with(".svg") => self.drawing(&std::fs::read(self.folder.join(name))?, largest, largest),
            Source::File(name) => Ok(shrunk(decode(&std::fs::read(self.folder.join(name))?)?, largest).into_rgba8()),
        }
    }

    // Any picture there is, no larger than that.
    pub fn picture_of(&self, bytes: &[u8], largest: u32) -> anyhow::Result<RgbaImage> {
        if is_drawing(bytes) {
            return self.drawing(bytes, largest, largest);
        }
        Ok(shrunk(decode(bytes).or_else(|_| by_windows(bytes))?, largest).into_rgba8())
    }

    fn photo(&self, source: &Source) -> anyhow::Result<Arc<RgbaImage>> {
        let known = || self.photos.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(photo) = known().get(source) {
            return Ok(photo.clone());
        }
        let mut photo = self.read(source, LARGEST_PHOTO)?;
        premultiply(&mut photo);
        let photo = Arc::new(photo);
        known().insert(source.clone(), photo.clone());
        Ok(photo)
    }

    // Takes a copy of the user's picture, so it is still there when the original moves.
    pub fn keep(&self, bytes: &[u8]) -> anyhow::Result<Kept> {
        let known = image::guess_format(bytes).ok().and_then(|kind| Some((kind, decode(bytes).ok()?)));
        let mut again = Vec::new();
        let ending = |kind: ImageFormat| kind.extensions_str().first().copied().unwrap_or("img");
        let (ending, picture, bytes) = match known {
            Some((kind, picture)) => (ending(kind), picture, bytes),
            None if is_drawing(bytes) => ("svg", DynamicImage::ImageRgba8(self.drawing(bytes, THUMB, THUMB)?), bytes),
            None => {
                let picture = by_windows(bytes)?;
                picture.write_to(&mut Cursor::new(&mut again), ImageFormat::Png)?;
                (ending(ImageFormat::Png), picture, &again[..])
            }
        };
        let (w, h) = picture.dimensions();
        anyhow::ensure!(w > 0 && h > 0, "a picture of {w} by {h}");
        let shape = w as f32 / h as f32;
        let is_cut_out = is_cut_out(&picture);
        let mut hash = DefaultHasher::new();
        bytes.hash(&mut hash);
        let name = format!("{:016x}.{}", hash.finish(), ending);
        std::fs::create_dir_all(&self.folder)?;
        let kept = self.folder.join(&name);
        if !kept.exists() {
            std::fs::write(kept, bytes)?;
        }
        Ok(Kept { source: Source::File(name), shape: shape.clamp(0.2, 5.0), is_cut_out })
    }

    // Our own copy of the user's picture.
    pub fn copy_of(&self, source: &Source) -> Option<PathBuf> {
        match source {
            Source::File(name) => Some(self.folder.join(name)),
            Source::Art(_) => None,
        }
    }

    pub fn wallpaper(&self, source: &Source) -> anyhow::Result<Arc<RenderImage>> {
        Ok(to_show(self.read(source, if matches!(source, Source::Art(_)) { 1920 } else { LARGEST_WALLPAPER })?))
    }

    pub fn thumb(&self, source: &Source) -> anyhow::Result<Arc<RenderImage>> {
        Ok(to_show(self.read(source, THUMB)?))
    }

    // A picture that something to open brings, small.
    pub fn sign(&self, bytes: &[u8], largest: u32) -> anyhow::Result<Arc<RenderImage>> {
        Ok(to_show(self.picture_of(bytes, largest)?))
    }

    // The user's own pictures, the newest first.
    pub fn own(&self) -> Vec<Source> {
        let kept = std::fs::read_dir(&self.folder).into_iter().flatten().flatten();
        let mut own: Vec<_> = kept.filter_map(|file| Some((file.metadata().ok()?.modified().ok()?, file.file_name().into_string().ok()?))).collect();
        own.sort_by(|a, b| b.cmp(a));
        own.into_iter().map(|(_, name)| Source::File(name)).collect()
    }

    // What the wallpaper picker shows of it. A picture that is cut out can't be a wallpaper.
    pub fn wall_card(&self, source: &Source) -> anyhow::Result<Option<Arc<RenderImage>>> {
        let picture = self.read(source, WALL_CARD)?;
        Ok((!is_cut_out(&picture)).then(|| to_show(picture)))
    }

    // How wide words are on a card, in its own unit.
    pub fn measure(&self, words: &str, size: f32) -> f32 {
        let font = SvgTextFont { family: HAND, size, weight: "normal", style: "normal" };
        self.renderer.measure_text_width(words, &font).unwrap_or_default()
    }

    // The card lying straight, that many pixels wide.
    pub fn card(&self, look: &Look, wide: u32) -> anyhow::Result<Card> {
        let ((w, h), air) = (look.size(), look.air());
        let scale = wide as f32 / w;
        let canvas = |units: f32| ((units + air * 2.0) * scale).round().max(1.0) as u32;
        let (cw, ch) = (canvas(w), canvas(h));
        let mut face = Pixmap::new(cw, ch).context("a card without a size")?;
        let lay = |face: &mut Pixmap, inner: String| -> anyhow::Result<()> {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}">{inner}</svg>"#,
                -air,
                -air,
                w + air * 2.0,
                h + air * 2.0
            );
            let mut layer = self.drawing(svg.as_bytes(), cw, ch)?;
            premultiply(&mut layer);
            let fits = Transform::from_scale(cw as f32 / layer.width() as f32, ch as f32 / layer.height() as f32);
            draw(face, &pixmap(layer)?, fits);
            Ok(())
        };
        let (side, above, _) = look.edges();
        let (pw, ph) = look.photo();
        // How round the corners are: the paper's, then the photo's.
        let (paper_round, photo_round) = match look.style.cut {
            Cut::Square => (3.0, 0.0),
            Cut::Soft => (12.0 + side * 0.6, 12.0),
            Cut::Round => (w / 2.0, pw / 2.0),
        };
        if let Some((paper, ink)) = look.style.frame.and_then(|frame| FRAMES.get(frame)) {
            let words = |side: Side| match look.words(side) {
                _ if !look.takes_words() => String::new(),
                "" if look.writing == Some(side) => written(WRITE_HERE, w / 2.0, look.line(side), pw, *ink, 0.45),
                "" => String::new(),
                text => written(text, w / 2.0, look.line(side), pw, *ink, 1.0),
            };
            let (above, below) = (words(Side::Above), words(Side::Below));
            lay(&mut face, format!(r##"<rect width="{w}" height="{h}" rx="{paper_round}" fill="#{paper:06x}"/>{above}{below}"##))?;
        }
        let (fw, fh) = ((pw * scale).round().max(1.0) as u32, (ph * scale).round().max(1.0) as u32);
        let photo = self.photo(&look.source)?;
        let photo = if look.style.cut == Cut::Round {
            let (across, down) = photo.dimensions();
            let least = across.min(down).max(1);
            resize(&*crop_imm(&*photo, (across - least) / 2, (down - least) / 2, least, least), fw, fh, FilterType::Triangle)
        } else {
            resize(&*photo, fw, fh, FilterType::Triangle)
        };
        let at = |units: f32| ((units + air) * scale).round();
        let place = Rect::from_xywh(at(side), at(above), fw as f32, fh as f32).context("a photo without a size")?;
        let photo = pixmap(photo)?;
        fill(&mut face, &rounded(place, photo_round * scale), &photo, Transform::from_translate(place.x(), place.y()), Transform::identity());
        if let Some(tape) = &look.style.tape {
            let (x, y) = ((tape.x + 1.0) * w / 2.0, (tape.y + 1.0) * h / 2.0);
            if let Print::Own(source) = &tape.print {
                let own = self.photo(source)?;
                let high = (tape.h * scale).round().max(1.0) as u32;
                let across = (high as f32 * own.width() as f32 / own.height().max(1) as f32).round().max(1.0) as u32;
                let own = pixmap(resize(&*own, across, high, FilterType::Triangle))?;
                let (long, high) = (tape.w * scale, high as f32);
                let strip = rounded(Rect::from_xywh(0.0, 0.0, long, high).context("tape without a size")?, 0.0);
                let onto = Transform::from_translate((x + air) * scale, (y + air) * scale)
                    .pre_rotate(tape.turn)
                    .pre_translate(-long / 2.0, -high / 2.0);
                fill(&mut face, &strip, &own, Transform::identity(), onto);
            } else {
                lay(&mut face, drawn_tape(tape, x, y))?;
            }
        }
        let soft = (w.min(h) * 0.04 * scale).max(1.0);
        Ok(Card { shade: shade(&face, soft)?, face, wide: wide as f32, soft })
    }
}

// A shape filled with a picture, which goes on past its edges.
fn fill(onto: &mut Pixmap, shape: &Path, with: &Pixmap, lies: Transform, at: Transform) {
    let paint = Paint {
        shader: Pattern::new(with.as_ref(), SpreadMode::Repeat, FilterQuality::Bilinear, 1.0, lies),
        anti_alias: true,
        ..Paint::default()
    };
    onto.fill_path(shape, &paint, FillRule::Winding, at, None);
}

fn rounded(at: Rect, round: f32) -> Path {
    let round = round.min(at.width() / 2.0).min(at.height() / 2.0);
    if round <= 0.0 {
        return PathBuilder::from_rect(at);
    }
    // Where a curve has to pull to come close to a quarter of a circle.
    let pull = round * 0.4477;
    let (l, t, r, b) = (at.left(), at.top(), at.right(), at.bottom());
    let mut line = PathBuilder::new();
    line.move_to(l + round, t);
    line.line_to(r - round, t);
    line.cubic_to(r - pull, t, r, t + pull, r, t + round);
    line.line_to(r, b - round);
    line.cubic_to(r, b - pull, r - pull, b, r - round, b);
    line.line_to(l + round, b);
    line.cubic_to(l + pull, b, l, b - pull, l, b - round);
    line.line_to(l, t + round);
    line.cubic_to(l, t + pull, l + pull, t, l + round, t);
    line.close();
    line.finish().unwrap_or_else(|| PathBuilder::from_rect(at))
}

fn pixmap(premultiplied: RgbaImage) -> anyhow::Result<Pixmap> {
    let size = IntSize::from_wh(premultiplied.width(), premultiplied.height()).context("a picture without a size")?;
    Pixmap::from_vec(premultiplied.into_raw(), size).context("a picture of the wrong size")
}

fn draw(onto: &mut Pixmap, what: &Pixmap, at: Transform) {
    let paint = PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() };
    onto.draw_pixmap(0, 0, what.as_ref(), &paint, at, None);
}

// How big the letters are, so the words fit on their edge.
pub fn letters(text: &str, room: f32) -> f32 {
    (room / (text.chars().count().max(1) as f32 * 0.62)).clamp(5.0, 15.0)
}

fn written(text: &str, x: f32, y: f32, room: f32, ink: u32, strong: f32) -> String {
    let size = letters(text, room);
    let text = text.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r##"<text xml:space="preserve" x="{x}" y="{}" text-anchor="middle" font-family="{HAND}" font-size="{size}" fill="#{ink:06x}" fill-opacity="{strong}">{text}</text>"##,
        y + size * 0.32
    )
}

// What is printed on a tape of that colour.
pub fn print_on(colour: u32) -> u32 {
    let part = |by: u32| (colour >> by & 0xFF) as f32;
    let is_dark = part(16) + part(8) + part(0) < 300.0;
    let toned = |by: u32| (if is_dark { part(by) + 38.0 } else { part(by) * 0.89 }) as u32;
    toned(16) << 16 | toned(8) << 8 | toned(0)
}

fn drawn_tape(tape: &Tape, x: f32, y: f32) -> String {
    let (colour, on_it) = (tape.colour, print_on(tape.colour));
    let (w, h) = (tape.w, tape.h);
    let print = match tape.print {
        Print::Stripes => format!(r#"<rect x="2.5" width="3" height="{h}"/>"#),
        Print::Dots => r#"<circle cx="2" cy="2" r="1.5"/><circle cx="6" cy="6" r="1.5"/>"#.into(),
        Print::Checks => r#"<rect width="4" height="4"/><rect x="4" y="4" width="4" height="4"/>"#.into(),
        Print::Plain | Print::Own(_) => String::new(),
    };
    let high = if tape.print == Print::Stripes { h } else { 8.0 };
    format!(
        r##"<defs><pattern id="p" width="8" height="{high}" patternUnits="userSpaceOnUse" fill="#{on_it:06x}">{print}</pattern></defs>
        <g transform="translate({x} {y}) rotate({}) translate({} {})"><rect width="{w}" height="{h}" fill="#{colour:06x}"/>{}</g>"##,
        tape.turn,
        -w / 2.0,
        -h / 2.0,
        if print.is_empty() { String::new() } else { format!(r##"<rect width="{w}" height="{h}" fill="url(#p)"/>"##) }
    )
}

fn shade(face: &Pixmap, soft: f32) -> anyhow::Result<Pixmap> {
    let soft = soft / SHADE_SHRUNK;
    let room = (soft * 3.0).ceil();
    let across = |side: u32| (side as f32 / SHADE_SHRUNK).ceil() as u32 + room as u32 * 2;
    let mut small = Pixmap::new(across(face.width()), across(face.height())).context("a shadow without a size")?;
    let shrink = 1.0 / SHADE_SHRUNK;
    draw(&mut small, face, Transform::from_translate(room, room).pre_scale(shrink, shrink));
    let (w, h) = (small.width() as usize, small.height() as usize);
    let mut dark: Vec<f32> = small.pixels().iter().map(|pixel| f32::from(pixel.alpha())).collect();
    // Three plain averages in a row come close to a real blur.
    let reach = (soft * 0.98).round().max(1.0) as usize;
    for _ in 0..3 {
        dark = averaged(&dark, w, h, reach);
        dark = averaged(&dark, h, w, reach);
    }
    for (pixel, dark) in small.pixels_mut().iter_mut().zip(dark) {
        let alpha = (dark * SHADE_STRENGTH).round() as u8;
        *pixel = ColorU8::from_rgba(SHADE.0, SHADE.1, SHADE.2, alpha).premultiply();
    }
    Ok(small)
}

// Each row averaged along itself, and the rows laid down as columns. Twice gives both ways, the right way up.
fn averaged(from: &[f32], w: usize, h: usize, reach: usize) -> Vec<f32> {
    let mut to = vec![0.0; from.len()];
    let over = (reach * 2 + 1) as f32;
    for y in 0..h {
        let row = &from[y * w..(y + 1) * w];
        let mut sum: f32 = row.iter().take(reach + 1).sum();
        for x in 0..w {
            to[x * h + y] = sum / over;
            sum += row.get(x + reach + 1).unwrap_or(&0.0);
            sum -= if x >= reach { row[x - reach] } else { 0.0 };
        }
    }
    to
}

impl Card {
    pub fn turned(&self, turn: f32) -> anyhow::Result<Drawn> {
        let (w, h) = (self.face.width() as f32, self.face.height() as f32);
        let (sin, cos) = turn.to_radians().sin_cos();
        let drop = self.soft;
        let room = self.soft * 3.0 + drop;
        let (across, down) = ((w * cos).abs() + (h * sin).abs() + room * 2.0, (w * sin).abs() + (h * cos).abs() + room * 2.0);
        // The card stays on whole pixels while it lies straight, so it stays sharp.
        let even = |side: f32, card: f32| side.ceil() as u32 + ((side.ceil() as u32 + card as u32) & 1);
        let (across, down) = (even(across, w), even(down, h));
        let mut page = Pixmap::new(across, down).context("a picture without a size")?;
        let middle = |below: f32| Transform::from_translate(across as f32 / 2.0, down as f32 / 2.0 + below).pre_rotate(turn);
        draw(
            &mut page,
            &self.shade,
            middle(drop)
                .pre_scale(SHADE_SHRUNK, SHADE_SHRUNK)
                .pre_translate(-(self.shade.width() as f32) / 2.0, -(self.shade.height() as f32) / 2.0),
        );
        draw(&mut page, &self.face, middle(0.0).pre_translate(-w / 2.0, -h / 2.0));
        let straight = page.pixels().iter().map(|pixel: &PremultipliedColorU8| pixel.demultiply());
        let bytes = straight.flat_map(|pixel| [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]).collect();
        let pixels = RgbaImage::from_raw(across, down, bytes).context("a picture of the wrong size")?;
        Ok(Drawn { image: to_show(pixels), w: across as f32 / self.wide, h: down as f32 / self.wide })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_photo_saved_lying_down_stands_up() {
        // The smallest note a camera can leave: one line that says "turn me a quarter".
        let note = [b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0];
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new(&mut bytes);
        image::ImageEncoder::set_exif_metadata(&mut encoder, note.to_vec()).unwrap();
        encoder.encode_image(&image::RgbImage::new(40, 20)).unwrap();
        let photo = decode(&bytes).unwrap();
        assert_eq!((photo.width(), photo.height()), (20, 40));
    }

    #[test]
    fn a_blur_keeps_everything_and_its_place() {
        let mut dark = vec![0.0; 21 * 11];
        dark[5 * 21 + 8] = 255.0;
        let soft = averaged(&averaged(&dark, 21, 11, 2), 11, 21, 2);
        assert!((soft.iter().sum::<f32>() - 255.0).abs() < 0.01);
        assert!((soft[5 * 21 + 8] - 255.0 / 25.0).abs() < 0.01);
        assert!(soft[5 * 21 + 11].abs() < 0.01);
    }
}
