// The pictures on Home, drawn once before the window shows so nothing appears late.

use std::sync::Arc;

use gpui::{DevicePixels, RenderImage, SvgRenderer, SvgSize, size};

use crate::look::picture;
use crate::tree::Rect;

// Room round a picture for its shadow and its turned corners, as a share of its size.
const ROOM: f32 = 0.25;

pub struct Piece {
    pub image: Arc<RenderImage>,
    shape: f32,
}

pub struct Art {
    pub wallpaper: Arc<RenderImage>,
    pub poster: Piece,
    pub polaroid: Piece,
    pub sticker: Piece,
    pub flowers: Piece,
}

impl Art {
    pub fn draw(renderer: &SvgRenderer) -> anyhow::Result<Art> {
        let wallpaper = picture("art-wallpaper").unwrap_or_default();
        Ok(Art {
            wallpaper: renderer.render_parsed(&renderer.parse_svg(wallpaper)?, wide(1920))?,
            poster: piece(renderer, "art-poster", [0.0, 0.0, 200.0, 300.0], -2.2)?,
            polaroid: piece(renderer, "art-polaroid", [0.0, -14.0, 200.0, 258.0], 3.5)?,
            sticker: piece(renderer, "art-sticker", [0.0, 0.0, 100.0, 100.0], 8.0)?,
            flowers: piece(renderer, "art-flowers", [0.0, 0.0, 160.0, 300.0], -2.5)?,
        })
    }
}

fn wide(pixels: i32) -> SvgSize {
    SvgSize::Size(size(DevicePixels(pixels), DevicePixels(pixels)))
}

// A picture turned by a few degrees, with a soft shadow below it.
fn piece(renderer: &SvgRenderer, name: &str, [x, y, w, h]: [f32; 4], turned: f32) -> anyhow::Result<Piece> {
    let drawing = std::str::from_utf8(picture(name).unwrap_or_default())?;
    let inner = &drawing[drawing.find('>').map_or(0, |at| at + 1)..drawing.rfind("</svg>").unwrap_or(drawing.len())];
    let (room_w, room_h) = (w * ROOM, h * ROOM);
    let page = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}"><defs><filter id="under" x="-0.3" y="-0.3" width="1.6" height="1.6"><feDropShadow dx="0" dy="{}" stdDeviation="{}" flood-color="#0E0818" flood-opacity="0.38"/></filter></defs><g filter="url(#under)"><g transform="rotate({turned} {} {})">{inner}</g></g></svg>"##,
        x - room_w,
        y - room_h,
        w + room_w * 2.0,
        h + room_h * 2.0,
        w * 0.035,
        w * 0.035,
        x + w / 2.0,
        y + h / 2.0,
    );
    Ok(Piece { image: renderer.render_parsed(&renderer.parse_svg(page.as_bytes())?, wide(720))?, shape: w / h })
}

impl Piece {
    // Where the whole image goes so the picture itself fits the space it was given.
    pub fn place(&self, space: Rect) -> Rect {
        let h = space.h.min(space.w / self.shape);
        let w = h * self.shape;
        let (x, y) = (space.x + (space.w - w) / 2.0, space.y + (space.h - h) / 2.0);
        Rect { x: x - w * ROOM, y: y - h * ROOM, w: w * (1.0 + ROOM * 2.0), h: h * (1.0 + ROOM * 2.0) }
    }
}
