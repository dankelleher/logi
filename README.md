# logi

Fuzzy-find a cloud or kubernetes icon and copy it to the clipboard. One static
binary; icons live inside it.

<video src="https://github.com/dankelleher/logi/raw/main/assets/logi-demo.mp4" controls width="700"></video>

```
$ logi lambda                   # AWS Lambda PNG on clipboard
$ logi --px 128 pod             # render the k8s Pod hex at 128×128
$ logi --svg envoy              # copy the Envoy SVG markup
$ logi --px 512 ec2 > ec2.png   # pipe mode: writes raw PNG bytes
$ cat $(logi --name lambda)     # --name prints the basename only
```

## Install

```
cargo install logi-icons      # from crates.io — installs a binary called `logi`
```

Or from source:
```
git clone https://github.com/dankelleher/logi
cd logi
./scripts/fetch-icons.sh      # pull Azure/GCP/CNCF/k8s sources (~80 MB)
cargo install --path .
```

Requires Rust 1.74+. Tested on macOS arm64; the underlying crates are
cross-platform.

## Attribution

Icon assets bundled inside the binary are the trademarks and copyrights of
their respective owners (AWS, Microsoft, Google, the CNCF, the Linux
Foundation). They are included to support the intended use case of building
architecture diagrams, training materials, and documentation. See `NOTICE` for
per-vendor attribution and terms.

## What's in the bundle

Icons are sparse-cloned/downloaded from each vendor's official source, deduped
at build time, tar+zstd compressed, and `include_bytes!`d into the binary:

| Set | Source | Files after dedup |
|---|---|---|
| AWS | `icons/` (vendored — Architecture-Service/Group/Category/Resource) | 768 |
| Azure | `arch-center.azureedge.net/icons/Azure_Public_Service_Icons_V23.zip` | 705 |
| GCP | `cloud.google.com/icons/files/google-cloud-icons.zip` | 216 |
| CNCF | `github.com/cncf/artwork` (color variants only) | 203 |
| Kubernetes resources | `github.com/kubernetes/community/icons/svg/.../labeled` | 39 |

**Total: 1,931 SVGs → 15.5 MB raw → 3.6 MB zstd → embedded in a 6.7 MB binary.**

## CLI

```
logi [OPTIONS] <QUERY>...

  --px <N>   Render size in pixels, square (min 8, max 8192). Default 64.
  --png      Emit a PNG rasterised from the SVG (default).
  --svg      Emit the SVG markup as text.
  --name     Print the matched icon's basename to stdout and exit.
  -h         Help.
  -V         Version.
```

**Output depends on whether stdout is a TTY:**
- Interactive: result lands on the clipboard, friendly message to stderr.
- Piped / redirected: raw PNG or SVG bytes go to stdout.

**Multiple matches**: an arrow-key picker appears on stderr (`↑/↓` or `k/j`,
Enter to copy, `q` to cancel). Skipped when there's only one match or when
stdin/stderr isn't a terminal.

## Matching

The ranker normalises both query and candidate basenames (strip vendor
prefixes/suffixes, lowercase, dashes/underscores → spaces, drop the
`amazon `/`aws `/`k8s ` brand prefix). Then scoring tiers (lower wins):

| Tier | Score | Example |
|---|---|---|
| Exact name | 0 | `lambda` → `aws lambda` (after brand strip) |
| Space-insensitive exact | 0 | `configmap` → `config map` |
| Initials of full name | 5 | `gke` → `google kubernetes engine` |
| Starts with substring | 10 | `ec2` → `ec2 image builder` |
| Contains substring | 20 + position | `cron` → `cron job` |
| Initials prefix | 30 | `gk` → `google kubernetes engine` |
| Loose subsequence | 100 | `dynmo` → `dynamodb` |

`src/aliases.rs` lists hand-coded shortcuts where AWS, Azure, or kubectl
naming defeats the heuristics — e.g. `s3` → `simple storage service`,
`aks` → `kubernetes services`, `svc` → `service`.

After scoring, candidates are deduped by normalised name so the same icon at
different sizes (AWS) or variant styles (CNCF color/black/white) collapses to
one selector row.

## Adding a new vendor

Two steps:

1. **Fetch the icons into `icons/<name>/`.** Edit `scripts/fetch-icons.sh` to
   add a `fetch_<name>` function (look at the existing Azure/GCP/CNCF/k8s
   examples — each is ~20 lines), then run `./scripts/fetch-icons.sh <name>`.

2. **Teach `build.rs` the dedup policy.** Add a branch to the `keep` function
   in `build.rs` that returns `true` for the files you want bundled (typically
   "all `.svg` under `<name>/`"). Rebuild — cargo's `rerun-if-changed=icons`
   picks it up.

Optional third step: add aliases to `src/aliases.rs` for any short names that
don't appear literally in the new vendor's filenames.

## Layout

```
Cargo.toml          deps (resvg, tiny-skia, arboard, clap, crossterm, …)
build.rs            dedup + tar + zstd at compile time
icons/              source SVGs (build input — not part of the runtime path)
scripts/
  fetch-icons.sh    download Azure/GCP/CNCF/k8s into icons/
src/
  main.rs           CLI flow
  cli.rs            clap struct (--px / --png / --svg / --name)
  bundle.rs         include_bytes!(bundle.zst), decode at startup
  matcher.rs        normname, scoring, dedupe
  aliases.rs        query rewrites
  render.rs         resvg pipeline (RGBA for clipboard, PNG bytes for stdout)
  selector.rs       crossterm arrow-key picker
  output.rs         TTY vs pipe dispatch
```
