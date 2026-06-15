//! SVG → PNG rendering via `resvg`. Two outputs are produced from the same
//! pixmap because the targets need different memory layouts:
//!
//!   - `to_png_bytes`: encoded PNG file bytes, for piping to a file or another
//!     command. Includes the PNG header/IDAT chunks.
//!   - `to_rgba_for_clipboard`: raw straight-alpha RGBA, what `arboard` wants
//!     for `set_image`. tiny-skia stores premultiplied; we de-premultiply.
//!
//! The SVG is fit into an `px × px` square, preserving aspect ratio.

use anyhow::{Context, Result};
use resvg::usvg;
use resvg::tiny_skia::{Pixmap, Transform};

pub struct Raster {
    pub width: u32,
    pub height: u32,
    pixmap: Pixmap,
}

pub fn rasterise(svg_bytes: &[u8], px: u32) -> Result<Raster> {
    let opts = usvg::Options::default();
    let tree = usvg::Tree::from_data(svg_bytes, &opts).context("parse svg")?;
    let size = tree.size();
    let (sw, sh) = (size.width(), size.height());
    let scale = (px as f32) / sw.max(sh);
    let w = (sw * scale).round().max(1.0) as u32;
    let h = (sh * scale).round().max(1.0) as u32;
    let mut pixmap = Pixmap::new(w, h).context("alloc pixmap")?;
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Ok(Raster { width: w, height: h, pixmap })
}

impl Raster {
    pub fn to_png_bytes(&self) -> Result<Vec<u8>> {
        self.pixmap.encode_png().context("encode png")
    }

    /// Returns straight-alpha RGBA bytes — what `arboard::ImageData` wants.
    /// tiny-skia stores premultiplied alpha; we un-premultiply per pixel.
    /// For pixels that are fully opaque or fully transparent (the majority of
    /// flat icons) this is a no-op fast path.
    pub fn to_rgba_for_clipboard(self) -> Vec<u8> {
        let mut bytes = self.pixmap.take();
        for px in bytes.chunks_exact_mut(4) {
            let a = px[3];
            if a == 0 || a == 255 { continue; }
            let af = a as f32 / 255.0;
            px[0] = ((px[0] as f32 / af).min(255.0)) as u8;
            px[1] = ((px[1] as f32 / af).min(255.0)) as u8;
            px[2] = ((px[2] as f32 / af).min(255.0)) as u8;
        }
        bytes
    }
}
