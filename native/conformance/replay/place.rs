//! Where stock's clone stood when its answers were recorded, so a runner compares the answers and
//! not where they were recorded (finding 6132).
//!
//! Stock 8595143 was recorded with its clone seven folders deep, under no folder whose name starts
//! with a dot. Two kinds of answer carry that place:
//!
//! - a path written relative to a working folder in the clone that climbs out of it to a file
//!   outside it (an in-memory project at `/`): `../` as many times as the working folder is deep.
//!   [`rooted`] writes such a climb, on each side, as the absolute path it names;
//! - a glob matched against absolute paths, whose `**` crosses no folder whose name starts with a
//!   dot: an answer that reads no disk is judged with the clone at a place of the recorded shape
//!   instead of where it is (eess-ts's `function_cases`).

/// How many folders deep the clone stood when stock's answers were recorded.
pub const RECORDED_DEPTH: usize = 7;

/// How many folders deep `path` is (`/a/b` is two).
pub fn folders(path: &str) -> usize {
    path.split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .count()
}

/// How deep the working folder `cwd` stood when recorded, where the clone `root` stands now: its
/// folders below the clone on the recorded clone's depth, or its own depth outside the clone.
pub fn recorded_depth(cwd: &str, root: &str) -> usize {
    let root = root.trim_end_matches('/');
    match cwd.strip_prefix(root) {
        Some(rest) if root.is_empty() || rest.is_empty() || rest.starts_with('/') => {
            RECORDED_DEPTH + folders(rest)
        }
        _ => folders(cwd),
    }
}

/// `text` with each path that climbs from a working folder `depth` folders deep to the root
/// (`../` exactly `depth` times, at the start of a path) written as the absolute path it names.
/// A shorter or longer climb is left as written.
pub fn rooted(text: &str, depth: usize) -> String {
    if depth == 0 {
        return text.to_string();
    }
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        // A climb starts a path: at the start, or after a character no path name holds.
        let starts = at == 0
            || !(matches!(bytes[at - 1], b'/' | b'.' | b'_' | b'-' | b'~' | b'@')
                || bytes[at - 1].is_ascii_alphanumeric());
        if starts && text[at..].starts_with("../") {
            let mut n = 0;
            while text[at + 3 * n..].starts_with("../") {
                n += 1;
            }
            if n == depth {
                out.push('/');
            } else {
                out.push_str(&text[at..at + 3 * n]);
            }
            at += 3 * n;
            continue;
        }
        let c = text[at..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&text[at..at + c]);
        at += c;
    }
    out
}

/// Every string of `v` (and every key) [`rooted`].
pub fn rooted_value(v: &serde_json::Value, depth: usize) -> serde_json::Value {
    use serde_json::Value;
    match v {
        Value::String(s) => Value::String(rooted(s, depth)),
        Value::Array(a) => Value::Array(a.iter().map(|x| rooted_value(x, depth)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (rooted(k, depth), rooted_value(x, depth)))
                .collect(),
        ),
        other => other.clone(),
    }
}
