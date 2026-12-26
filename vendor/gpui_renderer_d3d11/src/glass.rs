//! Glass, for Happy Mask. GPUI has no fill that shows what is behind it, so this is one: it goes on a plain box, and the
//! renderer draws the box as a pane of glass over everything drawn before it.

use std::cell::RefCell;

use anyhow::{Context, Result};
use gpui::{Background, Bounds, Hsla, Quad, Rgba, ScaledPixels, linear_color_stop, linear_gradient};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::Win32::UI::HiDpi::GetDpiForWindow;

use crate::directx_renderer::shader_resources::{ShaderModule, ShaderStage, shader_bytes};
use crate::directx_renderer::{
    RENDER_TARGET_FORMAT, create_blend_state, create_constant_buffer, create_fragment_shader, create_opaque_blend_state,
    create_vertex_shader, update_buffer,
};

/// A pane of glass. The box it is put on must have no corners or border of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    /// Its own colour, and in `a` how much of that lies over what shows through.
    pub tint: Rgba,
    /// How much it bends and shines, from 0 to 1.
    pub bend: f32,
    /// How frosted it is, from 0 to 1.
    pub frost: f32,
    /// As dark and as light as it may get for the words on it to be read, from 0 to 1.
    pub reads: (f32, f32),
    /// How round its corners are, in the app's pixels, up to 63.
    pub round: f32,
    /// How far in a hole in the middle begins: from the top, and from the other three sides. Up to 63.
    pub hole: Option<(f32, f32)>,
}

/// Cuts the corners off the window, that round. It goes on a box over the whole window, after everything else.
pub fn window_shape(round: f32) -> Background {
    let black = Hsla { h: 0.0, s: 0.0, l: 0.0, a: 1.0 };
    linear_gradient(-1.0 - pack([round, 0.0, 0.0]), linear_color_stop(black, SHAPES), linear_color_stop(black, 0.0))
}

/// Cuts a hole into all that is drawn so far, as round at its corners below. What lies under the window's drawing is seen
/// through it. It fades with what it belongs to.
pub fn window_hole(round: f32) -> Background {
    let black = Hsla { h: 0.0, s: 0.0, l: 0.0, a: 1.0 };
    linear_gradient(-1.0 - pack([round, HOLE, 0.0]), linear_color_stop(black, SHAPES), linear_color_stop(black, 0.0))
}

/// Takes a picture of all that is drawn so far where it lies, and draws nothing itself. `picture_taken` has it from the next frame on.
pub fn window_picture() -> Background {
    let black = Hsla { h: 0.0, s: 0.0, l: 0.0, a: 1.0 };
    linear_gradient(-1.0 - pack([0.0, PICTURE, 0.0]), linear_color_stop(black, SHAPES), linear_color_stop(black, 0.0))
}

/// What `window_picture` lay over, in the window's own dots.
#[derive(Debug)]
pub struct Picture {
    pub wide: u32,
    pub high: u32,
    /// Four numbers for each dot: blue, green, red, and how much of it there is, which the others are already dimmed by.
    pub dots: Vec<u8>,
}

struct Taken {
    context: ID3D11DeviceContext,
    texture: ID3D11Texture2D,
    size: (u32, u32),
}

thread_local! {
    // Windows are drawn and asked for it on the same thread.
    static TAKEN: RefCell<Option<Taken>> = const { RefCell::new(None) };
}

/// The picture, once. Asked for a frame later, the graphics card has it ready and nobody waits for that.
pub fn picture_taken() -> Option<Result<Picture>> {
    TAKEN.take().map(|taken| taken.read())
}

impl Taken {
    fn read(self) -> Result<Picture> {
        let (wide, high) = self.size;
        let row = wide as usize * 4;
        let mut dots = vec![0; row * high as usize];
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        unsafe { self.context.Map(&self.texture, 0, D3D11_MAP_READ, 0, Some(&mut mapped))? };
        for (nth, line) in dots.chunks_exact_mut(row).enumerate() {
            // SAFETY: while it is mapped there are `high` rows of `RowPitch` bytes, which is never less than a row's own.
            line.copy_from_slice(unsafe { std::slice::from_raw_parts(mapped.pData.cast::<u8>().add(nth * mapped.RowPitch as usize), row) });
        }
        unsafe { self.context.Unmap(&self.texture, 0) };
        Ok(Picture { wide, high, dots })
    }
}

pub(crate) fn take_picture(device: &ID3D11Device, context: &ID3D11DeviceContext, from: &ID3D11Texture2D, quad: &Quad) -> Result<()> {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    unsafe { from.GetDesc(&mut desc) };
    let sides = [quad.bounds.origin.x, quad.bounds.origin.y, quad.bounds.origin.x + quad.bounds.size.width, quad.bounds.origin.y + quad.bounds.size.height];
    let [left, top, right, bottom] = sides.map(|side| side.as_f32().round().max(0.0) as u32);
    let (right, bottom) = (right.min(desc.Width), bottom.min(desc.Height));
    if right <= left || bottom <= top {
        return Ok(());
    }
    let size = (right - left, bottom - top);
    let desc = D3D11_TEXTURE2D_DESC {
        Width: size.0,
        Height: size.1,
        MipLevels: 1,
        ArraySize: 1,
        Usage: D3D11_USAGE_STAGING,
        BindFlags: 0,
        CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
        MiscFlags: 0,
        ..desc
    };
    let mut texture = None;
    let cut = D3D11_BOX { left, top, front: 0, right, bottom, back: 1 };
    unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture))? };
    let texture: ID3D11Texture2D = texture.context("no texture for a picture")?;
    unsafe { context.CopySubresourceRegion(&texture, 0, 0, 0, 0, from, 0, Some(&cut)) };
    TAKEN.set(Some(Taken { context: context.clone(), texture, size }));
    Ok(())
}

/// The colour for a shadow that glass casts, which falls that many of the app's pixels, whole ones. It isn't drawn under
/// the glass, where it would be seen through it.
pub fn shadow_of_glass(colour: Hsla, falls: f32) -> Hsla {
    // Whole turns leave a hue as it is.
    Hsla { h: colour.h.fract() + 1.0 + falls.round(), ..colour }
}

pub(crate) fn scale_of(window: HWND) -> f32 {
    unsafe { GetDpiForWindow(window) as f32 / 96.0 }
}

/// GPUI's `Background`, which keeps its parts to itself. The shader reads the very same bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct Parts {
    tag: u32,
    colour_space: u32,
    solid: [f32; 4],
    angle: f32,
    first: [f32; 5],
    second: [f32; 5],
    pad: u32,
}

impl Parts {
    fn of_ours(fill: &Background) -> Option<Parts> {
        // SAFETY: both are plain numbers, the same size, and laid out alike (`repr(C)`), which the shader relies on too.
        let parts: Parts = unsafe { std::mem::transmute_copy(fill) };
        (parts.tag == GRADIENT && parts.angle <= -1.0).then_some(parts)
    }
}

/// What is cut: all but a shape that is this round, or a hole that is, and how much of that. Or nothing, and a picture is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Cut {
    round: f32,
    hole: f32,
    takes_picture: bool,
}

impl Cut {
    pub(crate) fn is_hole(self) -> bool {
        self.hole > 0.0
    }

    pub(crate) fn takes_picture(self) -> bool {
        self.takes_picture
    }

    /// It is about what lies under it, so everything has to be drawn in its order.
    pub(crate) fn needs_order(self) -> bool {
        self.is_hole() || self.takes_picture
    }

    fn read(fill: &Background) -> Option<Cut> {
        let parts = Parts::of_ours(fill)?;
        let [round, kind, _] = unpack(-1.0 - parts.angle);
        (parts.first[4] == SHAPES).then(|| Cut { round, hole: if kind == HOLE { parts.first[3] } else { 0.0 }, takes_picture: kind == PICTURE })
    }
}

pub(crate) fn shape_of(quad: &Quad) -> Option<Cut> {
    Cut::read(&quad.background)
}

const _: () = assert!(size_of::<Parts>() == size_of::<Background>());
const GRADIENT: u32 = 1;
/// Where a pane has how strong its colour is, which is never over 1.
const SHAPES: f32 = 2.0;
/// Where a pane has how far in its hole begins.
const HOLE: f32 = 1.0;
const PICTURE: f32 = 2.0;
const FROSTS: f32 = 32.0;
const GRAIN: f32 = 0.045;

/// Three lengths in quarters of a pixel, side by side in the whole numbers an f32 can hold.
fn pack(lengths: [f32; 3]) -> f32 {
    lengths.iter().fold(0.0, |packed, length| packed * 256.0 + (length * 4.0).round().clamp(0.0, 255.0))
}

fn unpack(packed: f32) -> [f32; 3] {
    let packed = packed as u32;
    [packed >> 16, (packed >> 8) & 255, packed & 255].map(|length| length as f32 / 4.0)
}

impl Glass {
    /// Written as a gradient at an angle no gradient has: whole turns below zero. GPUI passes it on untouched, and fades
    /// it by its colours' `a`.
    pub fn fill(self) -> Background {
        let tint = Hsla::from(Rgba { a: 1.0, ..self.tint });
        let (top, sides) = self.hole.unwrap_or_default();
        let numbers = Hsla { h: self.bend, s: self.frost, l: self.reads.0, a: 1.0 };
        linear_gradient(
            -1.0 - pack([self.round, top, sides]),
            linear_color_stop(tint, self.tint.a),
            linear_color_stop(numbers, self.reads.1),
        )
    }

    fn read(fill: &Background) -> Option<(Glass, f32)> {
        let parts = Parts::of_ours(fill)?;
        let [h, s, l, shows, strength] = parts.first;
        if strength == SHAPES {
            return None;
        }
        let [bend, frost, darkest, _, lightest] = parts.second;
        let [round, top, sides] = unpack(-1.0 - parts.angle);
        let tint = Rgba { a: strength, ..Rgba::from(Hsla { h, s, l, a: 1.0 }) };
        Some((Glass { tint, bend, frost, reads: (darkest, lightest), round, hole: (top > 0.0 || sides > 0.0).then_some((top, sides)) }, shows))
    }

    pub(crate) fn of(quad: &Quad) -> Option<Pane> {
        Self::read(&quad.background).map(|(glass, shows)| Pane { glass, shows })
    }
}

/// A pane as it is drawn: faded with what it belongs to.
pub(crate) struct Pane {
    glass: Glass,
    shows: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct GlassParams {
    place: [f32; 4],
    part: [f32; 4],
    hole: [f32; 4],
    tint: [f32; 4],
    window_size: [f32; 2],
    picture_size: [f32; 2],
    scale: f32,
    corner: f32,
    bend: f32,
    frost: f32,
    grain: f32,
    darkest: f32,
    lightest: f32,
    shows: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SmearParams {
    part: [f32; 4],
    target: [f32; 2],
    source: [f32; 2],
    edge: [f32; 4],
    step: [f32; 2],
    sigma: f32,
    radius: f32,
}

/// The window being drawn, to look at and to draw on.
pub(crate) struct Target<'a> {
    pub texture: &'a ID3D11Texture2D,
    pub view: &'a Option<ID3D11RenderTargetView>,
    pub depth: Option<&'a ID3D11DepthStencilView>,
    pub viewport: D3D11_VIEWPORT,
    pub sampler: &'a Option<ID3D11SamplerState>,
    pub hwnd: HWND,
}

/// A picture as big as the window, that can be drawn on and read.
struct Sheet {
    texture: ID3D11Texture2D,
    view: Option<ID3D11ShaderResourceView>,
    target: Option<ID3D11RenderTargetView>,
}

impl Sheet {
    fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Sheet> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: RENDER_TARGET_FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let (mut texture, mut view, mut target) = (None, None, None);
        unsafe {
            device.CreateTexture2D(&desc, None, Some(&mut texture))?;
            let texture = texture.as_ref().context("no texture")?;
            device.CreateShaderResourceView(texture, None, Some(&mut view))?;
            device.CreateRenderTargetView(texture, None, Some(&mut target))?;
        }
        Ok(Sheet { texture: texture.context("no texture")?, view, target })
    }
}

struct Shaders {
    vertex: ID3D11VertexShader,
    fragment: ID3D11PixelShader,
    blend: ID3D11BlendState,
}

impl Shaders {
    fn new(device: &ID3D11Device, module: ShaderModule, blend: ID3D11BlendState) -> Result<Shaders> {
        Ok(Shaders {
            vertex: create_vertex_shader(device, shader_bytes(module, ShaderStage::Vertex)?)?,
            fragment: create_fragment_shader(device, shader_bytes(module, ShaderStage::Fragment)?)?,
            blend,
        })
    }
}

pub(crate) struct GlassPipeline {
    size: (u32, u32),
    behind: Sheet,
    smears: [Sheet; 2],
    glass: Shaders,
    smear: Shaders,
    shape: Shaders,
    glass_params: Option<ID3D11Buffer>,
    smear_params: Option<ID3D11Buffer>,
}

impl GlassPipeline {
    pub fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<GlassPipeline> {
        let sheet = || Sheet::new(device, width, height);
        Ok(GlassPipeline {
            size: (width, height),
            behind: sheet()?,
            smears: [sheet()?, sheet()?],
            glass: Shaders::new(device, ShaderModule::Glass, create_blend_state(device)?)?,
            smear: Shaders::new(device, ShaderModule::GlassSmear, create_opaque_blend_state(device)?)?,
            shape: Shaders::new(device, ShaderModule::GlassShape, create_cutting_blend_state(device)?)?,
            glass_params: create_constant_buffer::<GlassParams>(device)?,
            smear_params: create_constant_buffer::<SmearParams>(device)?,
        })
    }

    pub fn fits(&self, width: u32, height: u32) -> bool {
        self.size == (width, height)
    }

    pub fn draw(&self, context: &ID3D11DeviceContext, on: &Target, quad: &Quad, pane: &Pane) -> Result<()> {
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        let place = quad.bounds;
        let Some(seen) = whole(place, width, height) else { return Ok(()) };
        let Some(part) = whole(place.intersect(&quad.content_mask.bounds), width, height) else { return Ok(()) };
        let scale = scale_of(on.hwnd);
        let [left, top, right, bottom] = seen;
        unsafe {
            // A picture of what is behind it so far.
            let cut = D3D11_BOX { left: left as u32, top: top as u32, front: 0, right: right as u32, bottom: bottom as u32, back: 1 };
            context.OMSetRenderTargets(None, None);
            context.CopySubresourceRegion(&self.behind.texture, 0, left as u32, top as u32, 0, on.texture, 0, Some(&cut));
            context.PSSetSamplers(0, Some(std::slice::from_ref(on.sampler)));
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        }
        let sigma = pane.glass.frost * FROSTS * scale;
        let smaller = if sigma >= 8.0 { 4.0 } else if sigma >= 4.0 { 2.0 } else { 1.0 };
        let is_frosted = sigma >= 0.3;
        if is_frosted {
            let [w, h] = [width, height];
            let small = seen.map(|side| side / smaller);
            let small = [small[0].floor(), small[1].floor(), small[2].ceil(), small[3].ceil()];
            let within = |[l, t, r, b]: [f32; 4]| [(l + 0.5) / w, (t + 0.5) / h, (r - 0.5) / w, (b - 0.5) / h];
            let sigma = sigma / smaller;
            let pass = |to: usize, step: [f32; 2], sigma: f32, source: f32, edge: [f32; 4]| SmearPass {
                to,
                params: SmearParams {
                    part: [small[0], small[1], small[2] - small[0], small[3] - small[1]],
                    target: [w, h],
                    source: [source / w, source / h],
                    edge: within(edge),
                    step,
                    sigma,
                    radius: (sigma * 3.0).ceil(),
                },
            };
            self.spread(context, on, pass(0, [smaller / 4.0 / w, smaller / 4.0 / h], 0.0, smaller, seen))?;
            self.spread(context, on, pass(1, [1.0 / w, 0.0], sigma, 1.0, small))?;
            self.spread(context, on, pass(0, [0.0, 1.0 / h], sigma, 1.0, small))?;
        }
        let picture = if is_frosted { &self.smears[0] } else { &self.behind };
        let shrunk = if is_frosted { smaller } else { 1.0 };
        let tint = pane.glass.tint;
        let (hole_top, hole_side) = pane.glass.hole.unwrap_or_default();
        let origin = [place.origin.x.as_f32(), place.origin.y.as_f32()];
        let size = [place.size.width.as_f32(), place.size.height.as_f32()];
        let params = GlassParams {
            place: [origin[0], origin[1], size[0], size[1]],
            part: [part[0], part[1], part[2] - part[0], part[3] - part[1]],
            hole: [hole_side, hole_top, hole_side, hole_side],
            tint: [tint.r, tint.g, tint.b, tint.a],
            window_size: [width, height],
            picture_size: [width * shrunk, height * shrunk],
            scale,
            corner: pane.glass.round.min(size[0].min(size[1]) / scale / 2.0),
            bend: pane.glass.bend,
            frost: pane.glass.frost,
            grain: GRAIN * pane.glass.frost,
            darkest: pane.glass.reads.0,
            lightest: pane.glass.reads.1,
            shows: pane.shows,
        };
        let buffer = self.glass_params.as_ref().context("no buffer for glass")?;
        update_buffer(context, buffer, &[params])?;
        unsafe {
            context.OMSetRenderTargets(Some(std::slice::from_ref(on.view)), on.depth);
            context.RSSetViewports(Some(&[on.viewport]));
            context.VSSetConstantBuffers(2, Some(std::slice::from_ref(&self.glass_params)));
            context.PSSetConstantBuffers(2, Some(std::slice::from_ref(&self.glass_params)));
        }
        self.paint(context, &self.glass, picture);
        Ok(())
    }

    pub fn cut(&self, context: &ID3D11DeviceContext, on: &Target, quad: &Quad, cut: Cut) -> Result<()> {
        let sides = |of: Bounds<ScaledPixels>| [of.origin.x, of.origin.y, of.size.width, of.size.height].map(|side| side.as_f32());
        let place = sides(quad.bounds);
        // The corners reach out of what they belong to, and a hole never does.
        let part = if cut.is_hole() { sides(quad.bounds.intersect(&quad.content_mask.bounds)) } else { place };
        if part[2] <= 0.0 || part[3] <= 0.0 {
            return Ok(());
        }
        let params = GlassParams {
            place,
            part,
            window_size: [self.size.0 as f32, self.size.1 as f32],
            scale: scale_of(on.hwnd),
            corner: cut.round,
            shows: cut.hole,
            ..GlassParams::default()
        };
        let buffer = self.glass_params.as_ref().context("no buffer for glass")?;
        update_buffer(context, buffer, &[params])?;
        unsafe {
            context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            context.RSSetViewports(Some(&[on.viewport]));
            context.VSSetConstantBuffers(2, Some(std::slice::from_ref(&self.glass_params)));
            context.PSSetConstantBuffers(2, Some(std::slice::from_ref(&self.glass_params)));
        }
        self.paint(context, &self.shape, &self.behind);
        Ok(())
    }

    fn spread(&self, context: &ID3D11DeviceContext, on: &Target, pass: SmearPass) -> Result<()> {
        let from = if pass.params.sigma <= 0.0 { &self.behind } else { &self.smears[1 - pass.to] };
        let buffer = self.smear_params.as_ref().context("no buffer for frost")?;
        update_buffer(context, buffer, &[pass.params])?;
        unsafe {
            context.OMSetRenderTargets(Some(std::slice::from_ref(&self.smears[pass.to].target)), None);
            context.RSSetViewports(Some(&[on.viewport]));
            context.VSSetConstantBuffers(3, Some(std::slice::from_ref(&self.smear_params)));
            context.PSSetConstantBuffers(3, Some(std::slice::from_ref(&self.smear_params)));
        }
        self.paint(context, &self.smear, from);
        Ok(())
    }

    fn paint(&self, context: &ID3D11DeviceContext, shaders: &Shaders, picture: &Sheet) {
        unsafe {
            context.VSSetShader(&shaders.vertex, None);
            context.PSSetShader(&shaders.fragment, None);
            context.OMSetBlendState(&shaders.blend, None, 0xFFFFFFFF);
            context.PSSetShaderResources(0, Some(std::slice::from_ref(&picture.view)));
            context.Draw(4, 0);
            context.PSSetShaderResources(0, Some(&[None]));
        }
    }
}

/// Keeps of what is there as much as it is told, and adds nothing.
fn create_cutting_blend_state(device: &ID3D11Device) -> Result<ID3D11BlendState> {
    let mut desc = D3D11_BLEND_DESC::default();
    let target = &mut desc.RenderTarget[0];
    target.BlendEnable = true.into();
    (target.BlendOp, target.BlendOpAlpha) = (D3D11_BLEND_OP_ADD, D3D11_BLEND_OP_ADD);
    (target.SrcBlend, target.SrcBlendAlpha) = (D3D11_BLEND_ZERO, D3D11_BLEND_ZERO);
    (target.DestBlend, target.DestBlendAlpha) = (D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_SRC_ALPHA);
    target.RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
    let mut state = None;
    unsafe { device.CreateBlendState(&desc, Some(&mut state))? };
    state.context("no blend state")
}

struct SmearPass {
    to: usize,
    params: SmearParams,
}

/// The whole pixels of the window under a box: left, top, right, bottom.
fn whole(bounds: Bounds<ScaledPixels>, width: f32, height: f32) -> Option<[f32; 4]> {
    let left = bounds.origin.x.as_f32().floor().max(0.0);
    let top = bounds.origin.y.as_f32().floor().max(0.0);
    let right = (bounds.origin.x.as_f32() + bounds.size.width.as_f32()).ceil().min(width);
    let bottom = (bounds.origin.y.as_f32() + bounds.size.height.as_f32()).ceil().min(height);
    (right > left && bottom > top).then_some([left, top, right, bottom])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_comes_back_out_of_its_fill() {
        let glass = Glass { tint: Rgba { r: 0.2, g: 0.4, b: 0.6, a: 0.3 }, bend: 0.8, frost: 0.4, reads: (0.2, 0.9), round: 12.25, hole: Some((48.5, 6.0)) };
        let (back, shows) = Glass::read(&glass.fill().opacity(0.5)).unwrap();
        assert_eq!((back.bend, back.frost, back.reads, back.round, back.hole), (0.8, 0.4, (0.2, 0.9), 12.25, Some((48.5, 6.0))));
        assert!((back.tint.r - 0.2).abs() < 0.01 && (back.tint.b - 0.6).abs() < 0.01 && back.tint.a == 0.3);
        assert_eq!(shows, 0.5);
        assert!(Glass::read(&window_shape(26.0)).is_none());
        assert!(Glass::read(&window_hole(8.0)).is_none() && Cut::read(&glass.fill()).is_none());
        assert_eq!(Cut::read(&window_shape(26.0)), Some(Cut { round: 26.0, hole: 0.0, takes_picture: false }));
        assert!([window_hole(8.0), window_shape(26.0)].map(|fill| Cut::read(&fill).is_some_and(Cut::is_hole)) == [true, false]);
        assert_eq!(Cut::read(&window_hole(8.25).opacity(0.5)), Some(Cut { round: 8.25, hole: 0.5, takes_picture: false }));
        let takes = Cut::read(&window_picture()).unwrap();
        assert!(takes.takes_picture() && takes.needs_order() && !takes.is_hole() && Glass::read(&window_picture()).is_none());
        assert!(Glass::read(&linear_gradient(165.0, linear_color_stop(glass.tint, 0.0), linear_color_stop(glass.tint, 1.0))).is_none());
    }
}
