//! `node:path` (posix), the three functions the kernel calls.

thread_local! {
    /// How many paths this thread has resolved ([`resolve`]): the measure of a walk that resolves
    /// its root once for a folder and not once for a file (bug 1107).
    static RESOLVED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many paths this thread has resolved.
pub fn resolutions() -> usize {
    RESOLVED.with(std::cell::Cell::get)
}

/// `path.resolve(cwd, path)`: absolute and normalised, no trailing separator.
pub fn resolve(cwd: &str, path: &str) -> String {
    RESOLVED.with(|n| n.set(n.get() + 1));
    let joined = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("{cwd}/{path}")
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    format!("/{}", parts.join("/"))
}

/// `path.relative(from, to)`, both read from `cwd` when relative.
pub fn relative(cwd: &str, from: &str, to: &str) -> String {
    let from = resolve(cwd, from);
    let to = resolve(cwd, to);
    if from == to {
        return String::new();
    }
    let a: Vec<&str> = from.split('/').filter(|s| !s.is_empty()).collect();
    let b: Vec<&str> = to.split('/').filter(|s| !s.is_empty()).collect();
    let shared = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let mut out: Vec<&str> = vec![".."; a.len() - shared];
    out.extend(&b[shared..]);
    out.join("/")
}

/// `path.dirname(path)` (posix): everything before the last name, separators after it ignored; a
/// path that is only its root keeps it, and a leading `//` is kept as Node keeps it.
pub fn dirname(path: &str) -> &str {
    let Some(&first) = path.as_bytes().first() else {
        return ".";
    };
    let rooted = first == b'/';
    // The last separator before the last name, the first character never counted (Node's loop
    // stops at 1).
    let rest = &path.as_bytes()[1..];
    let name_end = rest.iter().rposition(|&b| b != b'/');
    let end = name_end.and_then(|n| rest[..n].iter().rposition(|&b| b == b'/'));
    match end {
        None if rooted => "/",
        None => ".",
        // The separator just after a root: `//x`.
        Some(0) if rooted => "//",
        // `end` is a separator's index in `rest`: one more in `path`, and ASCII, so a boundary.
        Some(at) => &path[..=at],
    }
}

/// `path.basename(path)`
pub fn basename(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    trimmed.rsplit('/').next().unwrap_or(trimmed)
}

/// `path.posix.normalize`
pub fn normalize(path: &str) -> String {
    if path.is_empty() {
        return ".".to_string();
    }
    let absolute = path.starts_with('/');
    let trailing = path.ends_with('/');
    let mut out: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if out.last().is_some_and(|l| *l != "..") {
                    out.pop();
                } else if !absolute {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    let mut joined = out.join("/");
    if joined.is_empty() && !absolute {
        joined.push('.');
    }
    // A trailing slash stays on anything but nothing ("." keeps it too).
    if trailing && !joined.is_empty() {
        joined.push('/');
    }
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}
/// `path.posix.join`
pub fn join(parts: &[&str]) -> String {
    let joined = parts
        .iter()
        .filter(|p| !p.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join("/");
    normalize(&joined)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// Node's `path.posix` (`tests/eess_pool/record.mjs`), which eess calls: each function over
    /// paths empty, rooted, doubled, dotted and climbing past their root.
    #[test]
    fn paths_are_read_as_node_reads_them() {
        let doc: Value =
            serde_json::from_str(include_str!("../tests/eess_pool/paths.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        let cwd = doc["cwd"].as_str().unwrap();
        let s = |v: &Value| v.as_str().unwrap().to_string();
        let mut wrong = Vec::new();
        let mut check = |what: &str, input: &Value, native: String, node: &Value| {
            if native != s(node) {
                wrong.push(format!("{what}({input}): node {node}, native {native:?}"));
            }
        };
        for c in doc["resolve"].as_array().unwrap() {
            check("resolve", &c[0], resolve(cwd, &s(&c[0])), &c[1]);
        }
        for c in doc["relative"].as_array().unwrap() {
            check(
                "relative",
                &Value::from(vec![c[0].clone(), c[1].clone()]),
                relative(cwd, &s(&c[0]), &s(&c[1])),
                &c[2],
            );
        }
        for c in doc["dirname"].as_array().unwrap() {
            check("dirname", &c[0], dirname(&s(&c[0])).to_string(), &c[1]);
        }
        for c in doc["basename"].as_array().unwrap() {
            check("basename", &c[0], basename(&s(&c[0])).to_string(), &c[1]);
        }
        for c in doc["normalize"].as_array().unwrap() {
            check("normalize", &c[0], normalize(&s(&c[0])), &c[1]);
        }
        for c in doc["join"].as_array().unwrap() {
            let parts: Vec<String> = serde_json::from_value(c[0].clone()).unwrap();
            let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
            check("join", &c[0], join(&parts), &c[1]);
        }
        assert!(
            wrong.is_empty(),
            "{} differ from node:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }
}
