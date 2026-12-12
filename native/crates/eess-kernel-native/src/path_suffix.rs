//! `path-suffix.ts`: a path as written, found among the paths there are.

pub enum Resolved {
    Exact(String),
    Unique(String),
    Ambiguous(Vec<String>),
    None,
}

/// `pathSuffixIndex(paths).resolve(wanted)`
pub fn resolve_suffix(paths: &[String], wanted: &str) -> Resolved {
    if paths.iter().any(|p| p == wanted) {
        return Resolved::Exact(wanted.to_string());
    }
    let suffix = format!("/{wanted}");
    let mut matches: Vec<String> = Vec::new();
    for p in paths {
        if p.ends_with(&suffix) && !matches.contains(p) {
            matches.push(p.clone());
        }
    }
    match matches.len() {
        0 => Resolved::None,
        1 => Resolved::Unique(matches.remove(0)),
        _ => Resolved::Ambiguous(matches),
    }
}
