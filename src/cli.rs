//! CLI surface. `--px <N>` (any int ≥ 8) is the render size. `--png` (default)
//! or `--svg` chooses what gets emitted/copied. Positional args are the query
//! and are joined with spaces.

use clap::Parser;

#[derive(Parser, Debug)]
#[command(
    name = "logi",
    version,
    about = "Fuzzy-find a cloud/k8s icon and copy it to the clipboard.",
    long_about = "Fuzzy-find a cloud/k8s icon and copy it to the clipboard.\n\n\
        Examples:\n  \
          logi lambda            copy a 64×64 PNG of AWS Lambda\n  \
          logi --px 128 pod      render the Kubernetes Pod icon at 128×128\n  \
          logi --svg envoy       copy the Envoy SVG markup\n  \
          logi --px 512 ec2 > x.png   write a 512×512 PNG to file (pipe mode)",
)]
pub struct Cli {
    /// Render size in pixels, square (min 8).
    #[arg(
        long,
        default_value_t = 64,
        value_parser = clap::value_parser!(u32).range(8..=8192),
    )]
    pub px: u32,

    /// Emit a PNG rasterised from the SVG (default).
    #[arg(long, conflicts_with = "svg")]
    pub png: bool,

    /// Emit the SVG markup as text.
    #[arg(long)]
    pub svg: bool,

    /// Print the matched icon's basename to stdout and exit (no render,
    /// no clipboard). Handy for `name=$(logi --name lambda)` and for tests.
    #[arg(long)]
    pub name: bool,

    /// Print the top N matches (basename, one per line, best first) and exit.
    /// What you'd see in the interactive picker.
    #[arg(long, value_name = "N")]
    pub list: Option<usize>,

    /// Icon name; multiple words are joined with spaces.
    #[arg(required = true)]
    pub query: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Png,
    Svg,
}

impl Cli {
    pub fn format(&self) -> Format {
        if self.svg { Format::Svg } else { Format::Png }
    }

    pub fn query_string(&self) -> String {
        self.query.join(" ")
    }
}
