//! Walks `icons/` at compile time, applies the dedup policy described in the
//! README/spec, and emits a single `bundle.zst` into `OUT_DIR` which is then
//! `include_bytes!`'d into the binary.
//!
//! Dedup policy:
//!   - AWS Architecture-Service-Icons: keep only `*/64/*.svg` (one vector size
//!     per icon — SVGs scale at runtime, the four AWS sizes are redundant).
//!   - AWS Architecture-Group-Icons: keep all .svg (only one variant exists).
//!   - AWS Category-Icons: keep `*_64/*.svg` only.
//!   - AWS Resource-Icons: keep all `_48.svg` (the only size shipped).
//!   - CNCF: keep only `-color` variants (drop black/white/mono).
//!   - Azure, GCP, k8s: keep all .svg.
//!
//! Cargo `rerun-if-changed=icons` retriggers the build only when icons change.

use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=icons");
    println!("cargo:rerun-if-changed=bundle/bundle.zst");
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let icons_root = manifest_dir.join("icons");
    let prebuilt = manifest_dir.join("bundle/bundle.zst");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let bundle_path = out_dir.join("bundle.zst");

    if icons_root.is_dir() {
        // Dev path: walk icons/, apply the dedup policy, compress. Also write
        // the result to bundle/bundle.zst so it ships in the published crate
        // and `cargo install` works without anyone needing icons/ on disk.
        let kept = collect_kept_files(&icons_root);
        let raw_bytes: usize = kept.iter().map(|(_, b)| b.len()).sum();
        let mut tar_buf = Vec::with_capacity(raw_bytes + 64 * 1024);
        {
            let mut builder = tar::Builder::new(&mut tar_buf);
            for (rel, bytes) in &kept {
                let mut header = tar::Header::new_gnu();
                header.set_size(bytes.len() as u64);
                header.set_mode(0o644);
                header.set_cksum();
                builder
                    .append_data(&mut header, rel, bytes.as_slice())
                    .expect("append");
            }
            builder.finish().expect("tar finish");
        }
        let compressed = zstd::encode_all(tar_buf.as_slice(), 19).expect("zstd encode");
        fs::write(&bundle_path, &compressed).expect("write OUT_DIR bundle");
        fs::create_dir_all(prebuilt.parent().unwrap()).expect("mkdir bundle/");
        fs::write(&prebuilt, &compressed).expect("write prebuilt bundle");
        eprintln!(
            "logi bundle: {} files, {} B raw, {} B compressed",
            kept.len(),
            raw_bytes,
            compressed.len()
        );
    } else if prebuilt.is_file() {
        // Crates.io path: icons/ wasn't shipped (too large); the prebuilt
        // bundle that the dev committed is the source of truth.
        fs::copy(&prebuilt, &bundle_path).expect("copy prebuilt bundle");
    } else {
        panic!(
            "build.rs: neither {} nor {} exists. Run `./scripts/fetch-icons.sh` then `cargo build` from a clone, or use the published crate.",
            icons_root.display(),
            prebuilt.display(),
        );
    }
}

/// Returns `(relative_path_from_icons_root, bytes)` for every file that survives
/// the dedup policy.
fn collect_kept_files(icons_root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut kept = Vec::new();
    for entry in walkdir::WalkDir::new(icons_root)
        .into_iter()
        .filter_map(Result::ok)
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let rel = path.strip_prefix(icons_root).expect("strip prefix").to_path_buf();
        if !keep(&rel) {
            continue;
        }
        let bytes = match fs::read(path) {
            Ok(b) => b,
            Err(_) => continue,
        };
        kept.push((rel, bytes));
    }
    kept.sort_by(|a, b| a.0.cmp(&b.0));
    kept
}

/// Dedup rules. Operates on the path relative to `icons/`.
fn keep(rel: &Path) -> bool {
    let s = rel.to_string_lossy();

    // Only SVG survives — PNG bundling is wasteful when we have a renderer.
    if !s.ends_with(".svg") {
        return false;
    }

    // AWS Architecture-Service-Icons: keep only the 64px tier (basename ends
    // _64.svg AND the parent dir is named "64").
    if s.starts_with("Architecture-Service-Icons_") {
        return s.contains("/64/") && s.ends_with("_64.svg");
    }

    // AWS Architecture-Group-Icons: one variant per icon. Keep light (drop
    // `_Dark` companions) to align with the default "light" rendering.
    if s.starts_with("Architecture-Group-Icons_") {
        return !s.contains("_Dark.");
    }

    // AWS Category-Icons: keep only the 64-size dir.
    if s.starts_with("Category-Icons_") {
        return s.contains("_64/");
    }

    // AWS Resource-Icons: keep all 48px (the only size shipped); skip Dark.
    if s.starts_with("Resource-Icons_") {
        return s.ends_with("_48.svg") && !s.contains("_Dark");
    }

    // CNCF: drop -black, -white, -mono. Keep both `-icon-color` and `-color`
    // naming styles (different projects use different conventions).
    if s.starts_with("cncf/") {
        let bn = rel
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");
        return bn.ends_with("-icon-color.svg") || bn.ends_with("-color.svg");
    }

    // Azure, GCP, k8s-resources: keep every SVG.
    s.starts_with("azure/") || s.starts_with("gcp/") || s.starts_with("k8s-resources/")
}
