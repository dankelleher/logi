//! Dispatches the chosen icon. Behaviour depends on whether stdout is a TTY:
//!
//!   - TTY stdout:    copy to clipboard via arboard, print confirmation to stderr.
//!   - non-TTY:       write the raw bytes (PNG or SVG) to stdout for piping.
//!                    `logi lambda > lambda.png` and `logi --svg envoy | cat`
//!                    both Just Work.

use crate::cli::Format;
use crate::render;
use anyhow::{Context, Result};
use arboard::{Clipboard, ImageData};
use std::borrow::Cow;
use std::io::{IsTerminal, Write};

pub fn emit(format: Format, basename: &str, svg_bytes: &[u8], px: u32) -> Result<()> {
    let stdout_is_tty = std::io::stdout().is_terminal();

    match (format, stdout_is_tty) {
        (Format::Png, true) => {
            let raster = render::rasterise(svg_bytes, px)?;
            let (w, h) = (raster.width, raster.height);
            let rgba = raster.to_rgba_for_clipboard();
            let mut clipboard = Clipboard::new().context("open clipboard")?;
            clipboard
                .set_image(ImageData {
                    width: w as usize,
                    height: h as usize,
                    bytes: Cow::Owned(rgba),
                })
                .context("set clipboard image")?;
            eprintln!("copied image: {} [{}×{} png]", basename, w, h);
        }
        (Format::Svg, true) => {
            let text = std::str::from_utf8(svg_bytes)
                .context("svg is not valid utf-8")?
                .to_string();
            let mut clipboard = Clipboard::new().context("open clipboard")?;
            clipboard.set_text(text).context("set clipboard text")?;
            eprintln!("copied svg markup: {}", basename);
        }
        (Format::Png, false) => {
            let raster = render::rasterise(svg_bytes, px)?;
            let png = raster.to_png_bytes()?;
            let mut out = std::io::stdout().lock();
            out.write_all(&png)?;
            out.flush()?;
        }
        (Format::Svg, false) => {
            let mut out = std::io::stdout().lock();
            out.write_all(svg_bytes)?;
            out.flush()?;
        }
    }
    Ok(())
}
