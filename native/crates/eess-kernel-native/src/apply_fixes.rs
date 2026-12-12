//! `apply-fixes.ts` (plan 0066): apply the deterministic fixes the violations carry.

/// `ArchFix`: replace the text between two offsets of a file (UTF-16 code units, as JavaScript
/// strings count) with `replacement`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub file: String,
    pub start: usize,
    pub end: usize,
    pub replacement: String,
    pub describe: String,
}

/// `ApplyResult`
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// Distinct edits applied (or, in a dry run, that would apply); a copy of an applied edit is
    /// counted neither here nor in `skipped`.
    pub applied: usize,
    /// Fixes skipped because they overlap another fix that differs from them.
    pub skipped: usize,
    /// The files edited (or that would be), in the order first named.
    pub files: Vec<String>,
    /// The applied fixes' descriptions, by file, then by offset.
    pub descriptions: Vec<String>,
}

/// Touching endpoints do not overlap.
fn overlaps(a: &Fix, b: &Fix) -> bool {
    a.start < b.end && b.start < a.end
}

/// One file, one span, one replacement (bug 0564).
fn same_edit(a: &Fix, b: &Fix) -> bool {
    a.file == b.file && a.start == b.start && a.end == b.end && a.replacement == b.replacement
}

/// `String.prototype.slice` over UTF-16 code units, for offsets that are not negative.
fn slice(units: &[u16], from: usize, to: usize) -> &[u16] {
    let to = to.min(units.len());
    &units[from.min(to)..to]
}

/// A file-system call `applyFixes` made that failed, as Node's `fs` reports it: libuv's code and
/// description, the call, and the path when the call names one (`readFileSync` of a directory
/// opens it and fails to `read`, which Node reports with no path).
#[derive(Debug)]
pub struct FsError {
    pub error: std::io::Error,
    pub syscall: &'static str,
    pub path: Option<String>,
}

impl FsError {
    /// Node's `errno` (negative), `code` and message: `ENOENT: no such file or directory, open
    /// '/x'`. An error number libuv's table here does not name keeps the system's own text.
    pub fn node(&self) -> (Option<i32>, String, String) {
        let errno = self.error.raw_os_error();
        let (code, description) = errno
            .and_then(crate::js::uv)
            .map_or(("UNKNOWN", self.error.to_string()), |(c, d)| {
                (c, d.to_string())
            });
        let message = match &self.path {
            Some(path) => format!("{code}: {description}, {} '{path}'", self.syscall),
            None => format!("{code}: {description}, {}", self.syscall),
        };
        (errno.map(|n| -n), code.to_string(), message)
    }

    /// The error as a host throws it, as Node's `fs` made it: an `Error` with its message and its
    /// own fields `errno`, `code`, `syscall` and `path` (when the call names one), in that order.
    pub fn thrown(&self) -> serde_json::Value {
        let (errno, code, message) = self.node();
        let mut thrown = serde_json::json!({ "name": "Error", "message": message, "errno": errno, "code": code, "syscall": self.syscall });
        if let Some(path) = &self.path {
            thrown["path"] = serde_json::json!(path);
        }
        thrown
    }
}

impl std::fmt::Display for FsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.node().2)
    }
}

/// `readFileSync(file, 'utf8')`: the open names the path, the read does not.
pub(crate) fn read(file: &str, at: &std::path::Path) -> Result<String, FsError> {
    use std::io::Read;
    let mut handle = std::fs::File::open(at).map_err(|error| FsError {
        error,
        syscall: "open",
        path: Some(file.to_string()),
    })?;
    let mut bytes = Vec::new();
    handle.read_to_end(&mut bytes).map_err(|error| FsError {
        error,
        syscall: "read",
        path: None,
    })?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}

/// `applyFixes(violations, { write })`, given the fixes of the violations that carry one, in
/// their order. Identical fixes are one edit; fixes that overlap and differ are all skipped. Each
/// file is read whole and its edits applied end to start; with `write` false nothing is written.
/// An error is the file that could not be read or written, as `readFileSync` throws it.
pub fn apply_fixes(fixes: &[Fix], write: bool) -> std::io::Result<Applied> {
    apply_fixes_in(fixes, write, std::path::Path::new("")).map_err(|e| e.error)
}

/// [`apply_fixes`], a relative file read from `cwd` (the host's working directory, which a library
/// does not take from its process: finding 4153); the files are named as given. The error is the
/// call that failed, as Node's `fs` reports it ([`FsError::node`]).
pub fn apply_fixes_in(
    fixes: &[Fix],
    write: bool,
    cwd: &std::path::Path,
) -> Result<Applied, FsError> {
    let mut by_file: Vec<(&str, Vec<&Fix>)> = Vec::new();
    for f in fixes {
        match by_file.iter_mut().find(|(file, _)| *file == f.file) {
            Some((_, list)) => list.push(f),
            None => by_file.push((&f.file, vec![f])),
        }
    }
    let mut out = Applied::default();
    for (file, fixes) in by_file {
        let distinct: Vec<&Fix> = fixes
            .iter()
            .enumerate()
            .filter(|(i, f)| fixes.iter().position(|o| same_edit(o, f)) == Some(*i))
            .map(|(_, f)| *f)
            .collect();
        let safe: Vec<&Fix> = distinct
            .iter()
            .enumerate()
            .filter(|(i, f)| {
                !distinct
                    .iter()
                    .enumerate()
                    .any(|(j, o)| j != *i && overlaps(f, o))
            })
            .map(|(_, f)| *f)
            .collect();
        out.skipped += fixes
            .iter()
            .filter(|f| !safe.iter().any(|s| same_edit(s, f)))
            .count();
        if safe.is_empty() {
            continue;
        }
        // A stable sort, as `Array.prototype.sort` is.
        let mut ordered = safe.clone();
        ordered.sort_by_key(|f| std::cmp::Reverse(f.start));
        let at = cwd.join(file);
        let mut content: Vec<u16> = read(file, &at)?.encode_utf16().collect();
        for f in ordered {
            let mut next = slice(&content, 0, f.start).to_vec();
            next.extend(f.replacement.encode_utf16());
            next.extend_from_slice(slice(&content, f.end, content.len()));
            content = next;
        }
        if write {
            std::fs::write(&at, String::from_utf16_lossy(&content)).map_err(|error| FsError {
                error,
                syscall: "open",
                path: Some(file.to_string()),
            })?;
        }
        out.files.push(file.to_string());
        out.applied += safe.len();
        let mut by_offset = safe;
        by_offset.sort_by_key(|f| f.start);
        out.descriptions
            .extend(by_offset.into_iter().map(|f| f.describe.clone()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn eess() -> Value {
        let doc: Value =
            serde_json::from_str(include_str!("../tests/eess_pool/apply_fixes.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        doc
    }

    /// eess's `applyFixes` (`tests/eess_pool/record.mjs`) over copies of the same two files, each
    /// list written: touching, overlapping, repeated and differing fixes, offsets in UTF-16 units
    /// and past the end. What it answers, and what the files hold after.
    #[test]
    fn fixes_apply_as_eess_applies_them() {
        let doc = eess();
        let texts = doc["texts"].as_object().unwrap();
        for (n, case) in doc["fixes"].as_array().unwrap().iter().enumerate() {
            let dir =
                std::env::temp_dir().join(format!("eess-pool-fix-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            for (name, text) in texts {
                std::fs::write(dir.join(name), text.as_str().unwrap()).unwrap();
            }
            let fixes: Vec<Fix> = case["fixes"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| Fix {
                    file: f["file"].as_str().unwrap().into(),
                    start: f["start"].as_u64().unwrap() as usize,
                    end: f["end"].as_u64().unwrap() as usize,
                    replacement: f["replacement"].as_str().unwrap().into(),
                    describe: f["describe"].as_str().unwrap().into(),
                })
                .collect();
            let applied = apply_fixes_in(&fixes, true, &dir).unwrap();
            let answer = &case["answer"];
            let strings = |v: &Value| -> Vec<String> { serde_json::from_value(v.clone()).unwrap() };
            assert_eq!(
                applied,
                Applied {
                    applied: answer["applied"].as_u64().unwrap() as usize,
                    skipped: answer["skipped"].as_u64().unwrap() as usize,
                    files: strings(&answer["files"]),
                    descriptions: strings(&answer["descriptions"]),
                },
                "{case}"
            );
            for (name, text) in case["after"].as_object().unwrap() {
                let after = std::fs::read_to_string(dir.join(name)).unwrap();
                assert_eq!(after, text.as_str().unwrap(), "{name}: {case}");
            }
            std::fs::remove_dir_all(&dir).unwrap();
        }
    }

    /// Each error number a read or write meets, named and described as Node's `fs` names it
    /// (`util.getSystemErrorMap()`, recorded on Linux); one libuv's table here does not name is
    /// `UNKNOWN` with the system's own text.
    #[test]
    fn an_error_is_named_as_node_names_it() {
        let error = |n: i32| FsError {
            error: std::io::Error::from_raw_os_error(n),
            syscall: "open",
            path: Some("x".into()),
        };
        let doc = eess();
        if cfg!(target_os = "linux") {
            assert_eq!(doc["platform"], "linux");
            let errors = doc["errors"].as_array().unwrap();
            assert_eq!(errors.len(), 10);
            for e in errors {
                let n = i32::try_from(e[0].as_i64().unwrap()).unwrap();
                let (name, description) = (e[1].as_str().unwrap(), e[2].as_str().unwrap());
                assert_eq!(
                    error(n).node(),
                    (
                        Some(-n),
                        name.to_string(),
                        format!("{name}: {description}, open 'x'")
                    )
                );
            }
        }
        let (errno, code, _) = error(17).node();
        assert_eq!((errno, code.as_str()), (Some(-17), "UNKNOWN"));
    }

    fn fix(start: usize, end: usize, replacement: &str) -> Fix {
        Fix {
            file: "/eess-native-unit/never/a.md".into(),
            start,
            end,
            replacement: replacement.into(),
            describe: format!("{start}"),
        }
    }

    #[test]
    fn identical_fixes_are_one_edit_and_overlapping_ones_are_skipped() {
        // Nothing is read for a file whose every fix is skipped.
        let r = apply_fixes(&[fix(0, 4, "a"), fix(2, 6, "b")], false);
        assert_eq!(r.ok().map(|r| (r.applied, r.skipped)), Some((0, 2)));
        // A file that cannot be read is an error, as `readFileSync` throws.
        assert!(apply_fixes(&[fix(0, 4, "a"), fix(0, 4, "a")], false).is_err());
    }

    /// A file that cannot be opened is Node's error for `open`, with the path as given; a relative
    /// path is read from the given folder, and named as given.
    #[test]
    fn a_failed_open_is_nodes_error_and_a_relative_file_is_read_from_the_folder_given() {
        let dir = std::env::temp_dir().join(format!("eess-apply-fixes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok();
        std::fs::write(dir.join("a.md"), "see [x](old.md)\n").ok();
        let rel = Fix {
            file: "a.md".into(),
            start: 8,
            end: 14,
            replacement: "new.md".into(),
            describe: "moved".into(),
        };
        let r = apply_fixes_in(std::slice::from_ref(&rel), true, &dir);
        assert_eq!(
            r.ok().map(|r| (r.applied, r.files)),
            Some((1, vec!["a.md".to_string()]))
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("a.md")).ok().as_deref(),
            Some("see [x](new.md)\n")
        );
        let missing = Fix {
            file: "gone.md".into(),
            ..rel
        };
        let e = apply_fixes_in(&[missing], false, &dir)
            .err()
            .map(|e| e.node());
        assert_eq!(
            e,
            Some((
                Some(-2),
                "ENOENT".to_string(),
                "ENOENT: no such file or directory, open 'gone.md'".to_string()
            ))
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
