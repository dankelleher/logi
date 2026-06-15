//! `logi` — fuzzy-find an embedded cloud/k8s icon and copy it to the clipboard.
//!
//! All icons ship inside the binary as a zstd-compressed tar of SVGs. PNG
//! output is rendered on the fly with `resvg`, so any `--px` size works.

mod aliases;
mod bundle;
mod cli;
mod matcher;
mod output;
mod render;
mod selector;

use anyhow::Result;
use clap::Parser;
use cli::Cli;
use std::io::IsTerminal;

const MAX_SELECTOR_CHOICES: usize = 12;

fn main() {
    if let Err(e) = run() {
        eprintln!("logi: {e:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let args = Cli::parse();
    let raw_query = args.query_string();
    let qnorm_owned = normalise_query(&raw_query);
    let qnorm = aliases::rewrite(&qnorm_owned).unwrap_or(qnorm_owned.as_str());

    let icons = bundle::load()?;
    let limit = args.list.unwrap_or(MAX_SELECTOR_CHOICES);
    let matches = matcher::rank(qnorm, &icons, limit);

    if matches.is_empty() {
        anyhow::bail!("no icon matching '{}'", raw_query);
    }

    if let Some(_) = args.list {
        for m in &matches {
            println!("{}", m.basename);
        }
        return Ok(());
    }

    let chosen = if matches.len() > 1
        && std::io::stdin().is_terminal()
        && std::io::stderr().is_terminal()
    {
        let rows: Vec<selector::Row> = matches
            .iter()
            .map(|m| selector::Row {
                name: m.basename.to_string(),
                vendor: m.vendor.to_string(),
            })
            .collect();
        match selector::pick(&rows)? {
            Some(idx) => idx,
            None => {
                eprintln!("cancelled");
                return Ok(());
            }
        }
    } else {
        0
    };

    let m = &matches[chosen];
    if args.name {
        println!("{}", m.basename);
        return Ok(());
    }
    output::emit(args.format(), m.basename, m.bytes, args.px)
}

/// Normalise the user-supplied query the same way candidate basenames are
/// normalised — lowercase, separators → spaces, collapsed whitespace, then
/// strip any leading vendor brand word that `matcher::normname` also strips
/// from filenames. The strip is what makes `logi k8s configmap` and
/// `logi aws lambda` equivalent to `logi configmap` / `logi lambda`.
fn normalise_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_was_space = false;
    for ch in s.chars() {
        let normalised = if ch == '-' || ch == '_' { ' ' } else { ch.to_ascii_lowercase() };
        if normalised == ' ' {
            if !last_was_space && !out.is_empty() {
                out.push(' ');
                last_was_space = true;
            }
        } else {
            out.push(normalised);
            last_was_space = false;
        }
    }
    if out.ends_with(' ') { out.pop(); }
    for prefix in ["amazon ", "aws ", "kubernetes ", "k8s "] {
        if let Some(rest) = out.strip_prefix(prefix) {
            return rest.to_string();
        }
    }
    out
}
