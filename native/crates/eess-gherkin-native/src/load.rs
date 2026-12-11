//! `load.ts`: the line grammar of a feature file, and the walk that loads a set of them.
use eess_kernel::glob::Glob;
use eess_kernel::{js, paths};

#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    pub title: String,
    pub keyword: &'static str,
    pub feature: String,
    pub file: String,
    pub rel_path: String,
    pub line: usize,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Feature {
    pub title: String,
    pub file: String,
    pub rel_path: String,
    pub line: usize,
    pub tags: Vec<String>,
    pub scenarios: Vec<Scenario>,
}

/// `/^<keyword>:\s*(.*)$/` on a trimmed line: the title, when the pattern matches. `.` stops at a
/// line terminator and `$` wants the end, so a title holding one (a lone `\r` inside the line) is
/// no match at all.
fn titled<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(keyword)?.strip_prefix(':')?;
    let rest = rest.trim_start_matches(js::is_space);
    (!rest.contains(js::is_line_terminator)).then_some(rest)
}

/// `parseFeature`
pub fn parse_feature(text: &str, file: &str, rel_path: &str) -> Feature {
    let mut feature_title = String::new();
    let mut feature_line = 0usize;
    let mut feature_tags: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();
    let mut docstring: Option<&'static str> = None;
    let mut scenarios = Vec::new();

    for (i, raw) in text.split('\n').enumerate() {
        let line = js::trim(raw);
        if let Some(fence) = docstring {
            if line.starts_with(fence) {
                docstring = None;
            }
            continue;
        }
        if line.starts_with("\"\"\"") {
            docstring = Some("\"\"\"");
            continue;
        }
        if line.starts_with("```") {
            docstring = Some("```");
            continue;
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // `/^@\S/`
        let mut chars = line.chars();
        if chars.next() == Some('@') && chars.next().is_some_and(|c| !js::is_space(c)) {
            pending.extend(
                line.split(js::is_space)
                    .filter(|t| t.starts_with('@'))
                    .map(|t| t[1..].to_string()),
            );
            continue;
        }
        if feature_line == 0
            && let Some(title) = titled(line, "Feature")
        {
            feature_title = title.to_string();
            feature_line = i + 1;
            feature_tags = std::mem::take(&mut pending);
            continue;
        }
        // The alternation's order: `Scenario Outline` before `Scenario`.
        let scenario = ["Scenario Outline", "Scenario", "Example"]
            .iter()
            .find_map(|k| titled(line, k).map(|t| (*k, t)));
        if let Some((keyword, title)) = scenario {
            scenarios.push(Scenario {
                title: title.to_string(),
                keyword,
                feature: feature_title.clone(),
                file: file.to_string(),
                rel_path: rel_path.to_string(),
                line: i + 1,
                tags: std::mem::take(&mut pending),
            });
            continue;
        }
        pending.clear();
    }
    Feature {
        title: feature_title,
        file: file.to_string(),
        rel_path: rel_path.to_string(),
        line: feature_line,
        tags: feature_tags,
        scenarios,
    }
}

pub struct FeatureSet {
    pub root: String,
    pub features: Vec<Feature>,
}

impl FeatureSet {
    pub fn scenarios(&self) -> Vec<&Scenario> {
        self.features
            .iter()
            .flat_map(|f| f.scenarios.iter())
            .collect()
    }
}

const BUILTIN_IGNORE: [&str; 3] = ["node_modules", ".git", "dist"];

/// A file-system call that failed, as Node's `fs` reports it (finding 4593): libuv's code and
/// description, the call and the path it was given, so the error the host throws is Node's own
/// (`ENOENT: no such file or directory, scandir '/x'`, with `errno`, `code`, `syscall`, `path`).
#[derive(Debug)]
pub struct NodeError {
    pub errno: i32,
    pub code: String,
    pub syscall: &'static str,
    pub path: String,
    description: String,
}

impl std::fmt::Display for NodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {}, {} '{}'",
            self.code, self.description, self.syscall, self.path
        )
    }
}

impl std::error::Error for NodeError {}

/// `error` from the call `syscall` on `path`, as Node reports it.
fn node_error(error: std::io::Error, syscall: &'static str, path: &str) -> std::io::Error {
    let Some(errno) = error.raw_os_error() else {
        return error;
    };
    // Any other is `UNKNOWN: unknown error` (finding 5004: Node names them).
    let (code, description) = js::uv(errno).unwrap_or(("UNKNOWN", "unknown error"));
    std::io::Error::new(
        error.kind(),
        NodeError {
            errno: -errno,
            code: code.to_string(),
            syscall,
            path: path.to_string(),
            description: description.to_string(),
        },
    )
}

/// `path` read from the working directory `from`: itself when absolute.
fn at(from: &str, path: &str) -> std::path::PathBuf {
    std::path::Path::new(from).join(path)
}

/// `walk`: every entry that is not a directory, whatever it is named. `statSync` follows a link, and
/// an entry it cannot stat stops the load, as it throws there. A relative `dir` is read from `from`.
/// A folder's entries are taken in byte order of their names, the order Node's `readdirSync` lists
/// them in (libuv's `scandir`, sorted by `strcmp`), so the entry the load stops on is the same on
/// every file system (finding 6137).
fn walk(from: &str, dir: &str, rel: &str, acc: &mut Vec<String>) -> std::io::Result<()> {
    let scandir = |e| node_error(e, "scandir", dir);
    let mut names = std::fs::read_dir(at(from, if dir.is_empty() { "." } else { dir }))
        .map_err(scandir)?
        .map(|entry| entry.map(|e| e.file_name()))
        .collect::<std::io::Result<Vec<_>>>()
        .map_err(scandir)?;
    names.sort_by(|a, b| a.as_encoded_bytes().cmp(b.as_encoded_bytes()));
    for name in names {
        let name = name.to_string_lossy().into_owned();
        if BUILTIN_IGNORE.contains(&name.as_str()) {
            continue;
        }
        let abs = paths::join(&[dir, &name]);
        let below = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        if std::fs::metadata(at(from, &abs))
            .map_err(|e| node_error(e, "stat", &abs))?
            .is_dir()
        {
            walk(from, &abs, &below, acc)?;
        } else {
            acc.push(below);
        }
    }
    Ok(())
}

/// `features({ roots, cwd })`, run in the working directory `from` (finding 4153): a relative `cwd`
/// is read from there, and kept as it was given: it gives relative `file`s.
pub fn features(roots: &[String], cwd: &str, from: &str) -> std::io::Result<FeatureSet> {
    let mut all = Vec::new();
    walk(from, cwd, "", &mut all)?;
    let globs: Vec<Glob> = roots
        .iter()
        .map(|r| Glob::negatable(r, false))
        .collect::<Result<_, _>>()
        .map_err(std::io::Error::other)?;
    let mut matched: Vec<String> = all
        .into_iter()
        .filter(|rel| rel.ends_with(".feature") && globs.iter().any(|g| g.is_match(rel)))
        .collect();
    matched.sort_by(|a, b| js::compare(a, b));
    let mut features = Vec::new();
    for rel in matched {
        let file = paths::join(&[cwd, &rel]);
        let text = js::read_utf8(&at(from, &file).to_string_lossy())
            .map_err(|e| node_error(e, "open", &file))?;
        features.push(parse_feature(&text, &file, &rel));
    }
    Ok(FeatureSet {
        root: cwd.to_string(),
        features,
    })
}

/// A feature as `eess-gherkin-native` writes it.
pub fn feature_json(f: &Feature) -> serde_json::Value {
    serde_json::json!({
        "title": f.title, "file": f.file, "relPath": f.rel_path, "line": f.line, "tags": f.tags,
        "scenarios": f.scenarios.iter().map(|s| serde_json::json!({
            "title": s.title, "keyword": s.keyword, "feature": s.feature, "file": s.file, "relPath": s.rel_path, "line": s.line, "tags": s.tags,
        })).collect::<Vec<_>>(),
    })
}

/// A feature set as `eess-gherkin-native` writes it.
pub fn set_json(set: &FeatureSet) -> serde_json::Value {
    serde_json::json!({ "root": set.root, "features": set.features.iter().map(feature_json).collect::<Vec<_>>() })
}

/// What `eess-gherkin-native load <cwd> <root>…` writes (finding 4152): the feature set
/// `features({ roots, cwd })` loads in the working directory `from`, or the error it stopped on.
pub fn load_answer(roots: &[String], cwd: &str, from: &str) -> serde_json::Value {
    match features(roots, cwd, from) {
        Ok(set) => set_json(&set),
        Err(e) => match e.get_ref().and_then(|x| x.downcast_ref::<NodeError>()) {
            // Node's error, member for member, as `util.inspect` shows it.
            Some(n) => serde_json::json!({
                "error": n.to_string(), "errno": n.errno, "code": n.code, "syscall": n.syscall, "path": n.path,
            }),
            None => serde_json::json!({ "error": e.to_string() }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // `load_answer` answers the error `features` stopped on, as data: a folder that is not there.
    #[test]
    fn a_load_that_fails_is_answered_as_its_error() {
        let answer = load_answer(&["**".to_string()], "no-such-folder-here", "/");
        assert_eq!(
            answer["error"], "ENOENT: no such file or directory, scandir 'no-such-folder-here'",
            "answered {answer}"
        );
        assert_eq!(answer["code"], "ENOENT");
        assert_eq!(answer["errno"], -2);
        assert_eq!(answer["syscall"], "scandir");
        assert!(answer.get("features").is_none(), "answered {answer}");
    }

    /// The error `features({ cwd, roots: ['**/*.feature'] })` stops on, as eess-gherkin 8595143
    /// throws it on Node 24 (recorded from its `dist`, in a folder holding these): a `cwd` that is a
    /// file, one that cannot be read, a link that points at itself, a name past the limit, and a
    /// feature file that cannot be opened.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_load_stops_on_the_error_node_throws() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("eess-gherkin-load-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let made = std::fs::create_dir_all(dir.join("locked"))
            .and_then(|()| std::fs::create_dir_all(dir.join("loop")))
            .and_then(|()| std::fs::write(dir.join("afile.feature"), "Feature: F\n"))
            .and_then(|()| std::os::unix::fs::symlink("self", dir.join("loop/self")))
            .and_then(|()| std::fs::create_dir_all(dir.join("unreadable")))
            .and_then(|()| std::fs::write(dir.join("unreadable/a.feature"), "Feature: F\n"))
            .and_then(|()| {
                std::fs::set_permissions(
                    dir.join("unreadable/a.feature"),
                    std::fs::Permissions::from_mode(0o000),
                )
            })
            .and_then(|()| {
                std::fs::set_permissions(dir.join("locked"), std::fs::Permissions::from_mode(0o000))
            });
        assert!(made.is_ok(), "the folder: {made:?}");
        let from = dir.to_string_lossy().to_string();
        let long = "n".repeat(300);
        for (cwd, message, errno, syscall, path) in [
            (
                "afile.feature",
                "ENOTDIR: not a directory, scandir 'afile.feature'",
                -20,
                "scandir",
                "afile.feature",
            ),
            (
                "locked",
                "EACCES: permission denied, scandir 'locked'",
                -13,
                "scandir",
                "locked",
            ),
            (
                "unreadable",
                "EACCES: permission denied, open 'unreadable/a.feature'",
                -13,
                "open",
                "unreadable/a.feature",
            ),
            (
                "loop",
                "ELOOP: too many symbolic links encountered, stat 'loop/self'",
                -40,
                "stat",
                "loop/self",
            ),
            (
                long.as_str(),
                &format!("ENAMETOOLONG: name too long, scandir '{long}'"),
                -36,
                "scandir",
                long.as_str(),
            ),
        ] {
            let answer = load_answer(&["**/*.feature".to_string()], cwd, &from);
            assert_eq!(answer["error"], message, "answered {answer}");
            assert_eq!(answer["errno"], errno, "answered {answer}");
            assert_eq!(answer["syscall"], syscall, "answered {answer}");
            assert_eq!(answer["path"], path, "answered {answer}");
        }
        let _ =
            std::fs::set_permissions(dir.join("locked"), std::fs::Permissions::from_mode(0o755));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Of two entries that both stop the load, the one first in byte order is named, as Node's
    /// sorted `readdirSync` reaches it first, whatever order the file system lists them in (finding
    /// 6137). Made on a `tmpfs` where there is one: it lists a folder newest first, so the
    /// unsorted walk named the other.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_load_stops_on_the_first_entry_in_name_order_on_any_file_system() {
        let base = Some(std::path::PathBuf::from("/dev/shm"))
            .filter(|p| p.is_dir())
            .unwrap_or_else(std::env::temp_dir);
        let dir = base.join(format!("eess-gherkin-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let made = std::fs::create_dir_all(&dir)
            .and_then(|()| std::os::unix::fs::symlink("gone-a", dir.join("a-dangling")))
            .and_then(|()| std::os::unix::fs::symlink("gone-b", dir.join("b-dangling")));
        assert!(made.is_ok(), "the folder: {made:?}");
        let answer = load_answer(&["**/*.feature".to_string()], ".", &dir.to_string_lossy());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            answer["error"], "ENOENT: no such file or directory, stat 'a-dangling'",
            "answered {answer}"
        );
    }

    /// A root this reader cannot compile stops the load, named; a folder the loader never walks is
    /// left out; an error that is not the system's is kept as it is.
    #[test]
    fn a_root_the_reader_cannot_compile_is_answered_by_name() {
        // Four backslashes ending a glob outside picomatch's fast branch: picomatch never returns
        // on it (an extglob across segments, refused here before finding 5595, now compiles).
        let answer = load_answer(
            &["x/a\\\\\\\\".to_string()],
            ".",
            env!("CARGO_MANIFEST_DIR"),
        );
        assert_eq!(
            answer,
            serde_json::json!({ "error": "glob x/a\\\\\\\\: a glob ending in four or more backslashes is one picomatch never returns on" })
        );
        let dir = std::env::temp_dir().join(format!("eess-gherkin-ignored-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("node_modules"));
        let _ = std::fs::write(dir.join("a.feature"), "Feature: A\n");
        let _ = std::fs::write(dir.join("node_modules/b.feature"), "Feature: B\n");
        let loaded = load_answer(&["**/*.feature".to_string()], ".", &dir.to_string_lossy());
        assert_eq!(
            loaded["features"]
                .as_array()
                .map(|f| f.iter().map(|f| f["relPath"].clone()).collect::<Vec<_>>()),
            Some(vec![serde_json::json!("a.feature")]),
            "node_modules is never walked: {loaded}"
        );
        let _ = std::fs::remove_dir_all(&dir);
        let kept = node_error(std::io::Error::other("not the system's"), "open", "a");
        assert_eq!(kept.to_string(), "not the system's");
    }
}
