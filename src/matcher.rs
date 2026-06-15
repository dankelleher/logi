//! The ranker. Port of the awk scoring in the bash `logi` script, simplified
//! because the embedded bundle is SVG-only and one-size-per-icon — the size
//! and format penalties from the bash version no longer apply.

/// Normalise a basename into the matchable form used for both candidate names
/// and query strings.
pub fn normname(basename: &str) -> String {
    let mut s: String = basename.to_string();
    // Strip extension.
    if let Some(idx) = s.rfind('.') {
        let ext = &s[idx + 1..];
        if ext.eq_ignore_ascii_case("svg") || ext.eq_ignore_ascii_case("png") {
            s.truncate(idx);
        }
    }
    // Strip @5x marker.
    if let Some(stripped) = s.strip_suffix("@5x") { s = stripped.to_string(); }
    // Strip AWS variants and size tokens.
    if let Some(stripped) = s.strip_suffix("_Dark") { s = stripped.to_string(); }
    s = strip_trailing_underscore_digits(&s);
    s = strip_prefix(&s, "Arch-Category_");
    s = strip_prefix(&s, "Arch_");
    s = strip_prefix(&s, "Res_");
    // Azure: 10006-icon-service-Foo
    s = strip_azure_id_prefix(&s);
    // CNCF variant suffixes (both naming styles)
    s = strip_cncf_variant(&s);
    // Lowercase + separators → spaces.
    s = s.to_ascii_lowercase();
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch == '-' || ch == '_' { out.push(' '); } else { out.push(ch); }
    }
    s = collapse_spaces(out.trim());
    // Brand prefixes.
    if let Some(rest) = s.strip_prefix("aws ") { s = rest.to_string(); }
    else if let Some(rest) = s.strip_prefix("amazon ") { s = rest.to_string(); }
    if let Some(rest) = s.strip_prefix("k8s ") { s = rest.to_string(); }
    s
}

fn strip_prefix(s: &str, p: &str) -> String {
    if let Some(rest) = s.strip_prefix(p) { rest.to_string() } else { s.to_string() }
}

fn strip_trailing_underscore_digits(s: &str) -> String {
    // matches /_\d+$/
    let bytes = s.as_bytes();
    let mut i = bytes.len();
    while i > 0 && bytes[i - 1].is_ascii_digit() { i -= 1; }
    if i < bytes.len() && i > 0 && bytes[i - 1] == b'_' {
        s[..i - 1].to_string()
    } else {
        s.to_string()
    }
}

fn strip_azure_id_prefix(s: &str) -> String {
    // matches /^\d+-icon-service-/
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() { i += 1; }
    if i > 0 && s[i..].starts_with("-icon-service-") {
        s[i + "-icon-service-".len()..].to_string()
    } else {
        s.to_string()
    }
}

fn strip_cncf_variant(s: &str) -> String {
    // matches /(-icon)?-(color|mono|white|black)$/ after extension already gone
    for v in ["color", "mono", "white", "black"] {
        let with_icon = format!("-icon-{v}");
        let bare = format!("-{v}");
        if let Some(rest) = s.strip_suffix(&with_icon) { return rest.to_string(); }
        if let Some(rest) = s.strip_suffix(&bare) { return rest.to_string(); }
    }
    s.to_string()
}

fn collapse_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_was_space = false;
    for ch in s.chars() {
        if ch == ' ' {
            if !last_was_space { out.push(' '); last_was_space = true; }
        } else {
            out.push(ch);
            last_was_space = false;
        }
    }
    out
}

/// First letter of each space-separated word.
pub fn initials(s: &str) -> String {
    let mut out = String::new();
    for word in s.split(' ').filter(|w| !w.is_empty()) {
        if let Some(c) = word.chars().next() { out.push(c); }
    }
    out
}

/// `needle` is a subsequence of `hay` (chars appear in order, gaps allowed).
pub fn subseq(needle: &str, hay: &str) -> bool {
    let mut iter = hay.chars();
    'outer: for c in needle.chars() {
        for h in iter.by_ref() {
            if h == c { continue 'outer; }
        }
        return false;
    }
    true
}

/// A scored match against a candidate.
pub struct Scored<'a> {
    pub score: f64,
    pub basename: &'a str,
    pub vendor: &'a str,
    pub bytes: &'a [u8],
    pub normname: String,
}

/// Rank every candidate against the query, dedupe by normname (keeping the
/// best per group), and return the top `limit` results sorted ascending by
/// score (best first).
pub fn rank<'a>(
    query_norm: &str,
    candidates: &'a [crate::bundle::Icon],
    limit: usize,
) -> Vec<Scored<'a>> {
    let q = query_norm;
    let qc: String = q.chars().filter(|c| *c != ' ').collect();
    let mut scored: Vec<Scored<'a>> = Vec::new();

    for icon in candidates {
        let basename = &icon.basename;
        let bytes = icon.bytes.as_slice();
        let vendor = icon.vendor;
        let name = normname(basename);
        let nc: String = name.chars().filter(|c| *c != ' ').collect();
        let ini = initials(&name);

        // Scoring tiers (lower = better). Length tiebreak baked in so shorter
        // names win when the primary tier is tied (e.g. EC2 over EC2-Auto-Scaling).
        let len_adj = name.chars().count() as f64 / 1000.0;
        let score = if name == q || (!qc.is_empty() && qc == nc) {
            Some(0.0 + len_adj)
        } else if !qc.is_empty() && qc == ini {
            Some(5.0 + len_adj)
        } else if let Some(p) = find_index(&name, q) {
            if p == 0 { Some(10.0 + len_adj) } else { Some(20.0 + p as f64 + len_adj) }
        } else if !qc.is_empty() && ini.starts_with(&qc) {
            Some(30.0 + len_adj)
        } else if !qc.is_empty() && subseq(&qc, &nc) {
            Some(100.0 + len_adj)
        } else {
            None
        };

        if let Some(score) = score {
            scored.push(Scored { score, basename, vendor, bytes, normname: name });
        }
    }

    scored.sort_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal));

    // Dedupe by normname (best per group survives because we sorted by score).
    let mut seen = std::collections::HashSet::new();
    scored.retain(|m| seen.insert(m.normname.clone()));
    scored.truncate(limit);
    scored
}

fn find_index(haystack: &str, needle: &str) -> Option<usize> {
    if needle.is_empty() { return None; }
    haystack.find(needle)
}
