//! Loads the compressed tar of SVGs baked in by `build.rs`. Decompression runs
//! once at startup (~30-50 ms for a ~4 MB blob → ~16 MB tar). Entries are kept
//! as `(basename, bytes)`; the matcher only ever consults basenames.

use anyhow::{Context, Result};
use std::io::Read;
use std::path::Path;

/// Raw zstd blob embedded by build.rs.
const BUNDLE_ZST: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/bundle.zst"));

/// One bundled icon entry.
pub struct Icon {
    pub basename: String,
    /// Source vendor — for the picker's right-hand column.
    pub vendor: &'static str,
    pub bytes: Vec<u8>,
}

/// Decode the embedded bundle.
pub fn load() -> Result<Vec<Icon>> {
    let decompressed = zstd::decode_all(BUNDLE_ZST).context("zstd decompress")?;
    let mut archive = tar::Archive::new(decompressed.as_slice());
    let mut out = Vec::new();
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.into_owned();
        let basename = Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_default();
        if basename.is_empty() { continue; }
        let vendor = vendor_from_path(&path);
        let mut buf = Vec::with_capacity(entry.header().size().unwrap_or(0) as usize);
        entry.read_to_end(&mut buf)?;
        out.push(Icon { basename, vendor, bytes: buf });
    }
    Ok(out)
}

/// Classify by the top-level directory inside the bundle (which the build
/// script preserves — `azure/...`, `Architecture-Service-Icons_…/...`, etc.).
fn vendor_from_path(path: &Path) -> &'static str {
    let first = match path.components().next() {
        Some(c) => c.as_os_str().to_string_lossy().into_owned(),
        None => return "other",
    };
    if first.starts_with("Architecture-")
        || first.starts_with("Category-")
        || first.starts_with("Resource-")
    {
        "aws"
    } else if first == "azure" {
        "azure"
    } else if first == "gcp" {
        "gcp"
    } else if first == "cncf" {
        "cncf"
    } else if first == "k8s-resources" {
        "k8s"
    } else {
        "other"
    }
}
