//! `source-roots.ts` (ADR-024): registered source text for files that are not on disk.
//!
//! A dialect whose files live in memory claims a root and hands the kernel the texts of the files
//! under it; the waiver scan of `applyFilters` then reads a claimed file's directives from those
//! texts, never from the disk. JavaScript keeps the registry on `globalThis`, where any code in the
//! realm can write it; here it is the [`Session`](crate::session::Session)'s
//! [`SourceText`], and what other code could have left there is a state of it ([`Slot`]).
use std::path::Path;

use crate::config_error::ConfigError;
use crate::paths;

/// The shape version this kernel writes and reads.
const SHAPE_VERSION: u32 = 1;
const CALL: &str = "registerSourceText";

/// The texts claimed per root, in the order the roots were claimed (`Map`'s order).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Registry {
    roots: Vec<(String, Vec<(String, String)>)>,
}

impl Registry {
    /// A registry as it was written, root by root: what a caller wrote past `registerSourceText`
    /// when the shape is this kernel's (`{ version: 1, roots: Map<string, Map<string, string>> }`).
    pub fn from_roots(roots: Vec<(String, Vec<(String, String)>)>) -> Self {
        Self { roots }
    }

    /// A registry of these roots, in the order they were claimed, whose texts the host holds: a
    /// lookup asks for the text of a file it needs ([`SourceText::lookup_with`]).
    pub fn of_roots(roots: Vec<String>) -> Self {
        Self {
            roots: roots.into_iter().map(|r| (r, Vec::new())).collect(),
        }
    }

    /// The claimed roots, in the order they were claimed.
    pub fn roots(&self) -> impl Iterator<Item = &str> {
        self.roots.iter().map(|(r, _)| r.as_str())
    }

    fn texts(&self, root: &str) -> Option<&[(String, String)]> {
        self.roots
            .iter()
            .find(|(r, _)| r == root)
            .map(|(_, t)| t.as_slice())
    }
}

/// What a value on the registry key that is not a registry of this shape is (`readRegistry`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Foreign {
    /// `null`
    Null,
    /// Not an object: its `typeof`.
    NotAnObject(String),
    /// An object with no numeric `version`.
    NoShapeVersion,
    /// An object with a numeric `version` (as `String(version)` writes it) that is not a
    /// well-formed registry of this kernel's shape.
    Shape(String),
}

impl Foreign {
    /// `{ found, malformed }`: every kernel copy writes a numeric version, so anything else was
    /// written past `registerSourceText`; another number is another kernel copy's shape.
    fn found(&self) -> (String, bool) {
        match self {
            Foreign::Null => ("null, not a registry".into(), true),
            Foreign::NotAnObject(kind) => (format!("a {kind}, not a registry"), true),
            Foreign::NoShapeVersion => ("an object with no shape version".into(), true),
            Foreign::Shape(v) if *v == SHAPE_VERSION.to_string() => {
                (format!("shape {v}, malformed"), true)
            }
            Foreign::Shape(v) => (format!("shape {v}"), false),
        }
    }

    /// `unreadable(read)`: the cause and the remedy, one sentence each.
    pub fn unreadable(&self) -> (String, String) {
        let (found, malformed) = self.found();
        if malformed {
            (
                format!(
                    "the source-text registry on this realm is {found}: written past `registerSourceText`"
                ),
                "remove the code that writes the registry directly; register through `registerSourceText`".into(),
            )
        } else {
            (
                format!(
                    "the source-text registry on this realm holds {found}, and this kernel reads shape {SHAPE_VERSION}: two kernel copies of different shapes share it"
                ),
                "install one registry shape: upgrade the package that brings the older kernel"
                    .into(),
            )
        }
    }
}

/// What the registry key holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Slot {
    /// Nothing: no root is claimed.
    #[default]
    Empty,
    /// Nothing, and the key cannot be written (a non-writable key, a frozen realm).
    Locked,
    Registry(Registry),
    /// Something that is not a registry this kernel reads.
    Unreadable(Foreign),
}

/// What the waiver scan reads one violating file's directives from (ADR-024 clause 5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    Disk,
    Text(String),
    Finding { cause: String, remedy: String },
}

/// The realm's source-text registry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SourceText {
    pub slot: Slot,
}

/// `path.posix.isAbsolute(p) || path.win32.isAbsolute(p)`
fn is_absolute(p: &str) -> bool {
    let b = p.as_bytes();
    match b.first() {
        Some(b'/' | b'\\') => true,
        Some(c) if c.is_ascii_alphabetic() => {
            b.get(1) == Some(&b':') && matches!(b.get(2), Some(b'/' | b'\\'))
        }
        _ => false,
    }
}

/// `normalizeSourcePath`: separators become POSIX, `posix.normalize` collapses `//`, `.` and
/// `..`, a trailing slash goes.
fn normalize_source_path(p: &str) -> String {
    let posix = paths::normalize(&p.replace('\\', "/"));
    match posix.strip_suffix('/') {
        Some(stripped) if posix.len() > 1 => stripped.to_string(),
        _ => posix,
    }
}

/// `p` is `root` or lies under it, by whole path segments.
fn is_under(p: &str, root: &str) -> bool {
    if p == root {
        return true;
    }
    if root.ends_with('/') {
        p.starts_with(root)
    } else {
        p.strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// `badKey`: why a key is not a canonical relative POSIX path.
fn bad_key(key: &str) -> Option<&'static str> {
    if key.is_empty() {
        return Some("is empty");
    }
    if key.contains('\\') {
        return Some("contains a backslash");
    }
    if is_absolute(key) {
        return Some("is absolute");
    }
    if key.split('/').any(|s| s == "..") {
        return Some("contains '..'");
    }
    if key.starts_with("./") {
        return Some("starts with './'");
    }
    if paths::normalize(key) != key || key.ends_with('/') {
        return Some("is not normalised");
    }
    None
}

fn same_texts(a: &[(String, String)], b: &[(String, String)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .all(|(k, v)| b.iter().any(|(k2, v2)| k2 == k && v2 == v))
}

fn exists(p: &str) -> bool {
    Path::new(p).exists()
}

impl SourceText {
    /// The root `register(root, …)` would claim, where the registry holds it already: the one root
    /// whose texts a claim compares (finding 5971: a host that keeps the texts hands only those).
    pub fn claimed_already(&self, root: &str) -> Option<String> {
        let Slot::Registry(r) = &self.slot else {
            return None;
        };
        let claimed = normalize_source_path(root);
        r.roots().any(|other| other == claimed).then_some(claimed)
    }

    /// `registerSourceText(root, files)`: claim `root`, each file under it being the text `files`
    /// holds for its path relative to `root`. `files` is in the caller's order; a `None` text is a
    /// value that is not a string. Refused with the kernel's own words, as `ArchConfigError`.
    pub fn register(
        &mut self,
        root: &str,
        files: &[(String, Option<String>)],
    ) -> Result<(), ConfigError> {
        let refuse = |message: String| Err(ConfigError::new(CALL, message));
        if !is_absolute(root) {
            return refuse(format!(
                "{CALL}: root '{root}' is relative; a claimed root is absolute."
            ));
        }
        let claimed = normalize_source_path(root);
        if exists(root) || exists(&claimed) {
            return refuse(format!(
                "{CALL}: root '{claimed}' exists on disk, so registered text would stand in for a real file."
            ));
        }
        let mut texts: Vec<(String, String)> = Vec::with_capacity(files.len());
        for (key, text) in files {
            if let Some(why) = bad_key(key) {
                return refuse(format!("{CALL}: key '{key}' under '{claimed}' {why}."));
            }
            let Some(text) = text else {
                return refuse(format!(
                    "{CALL}: the text of '{key}' under '{claimed}' is not a string."
                ));
            };
            match texts.iter_mut().find(|(k, _)| k == key) {
                Some(slot) => slot.1 = text.clone(),
                None => texts.push((key.clone(), text.clone())),
            }
        }
        let roots: &[(String, Vec<(String, String)>)] = match &self.slot {
            Slot::Unreadable(foreign) => {
                let (cause, remedy) = foreign.unreadable();
                return refuse(format!("{CALL}: {cause}. To fix: {remedy}."));
            }
            Slot::Registry(r) => &r.roots,
            Slot::Empty | Slot::Locked => &[],
        };
        for (other, other_texts) in roots {
            if *other == claimed {
                if same_texts(other_texts, &texts) {
                    return Ok(());
                }
                return refuse(format!(
                    "{CALL}: root '{claimed}' is already claimed with other texts; a root names one text per path for the realm."
                ));
            }
            if is_under(&claimed, other) || is_under(other, &claimed) {
                return refuse(format!(
                    "{CALL}: root '{claimed}' overlaps the claimed root '{other}'; one file would have two texts."
                ));
            }
        }
        match &mut self.slot {
            Slot::Registry(r) => r.roots.push((claimed, texts)),
            // A new registry that cannot be written: every waiver in its texts would silently not apply.
            Slot::Locked => {
                return refuse(format!(
                    "{CALL}: the source-text registry could not be written to this realm's `globalThis`, so root '{claimed}' is not claimed."
                ));
            }
            slot => {
                *slot = Slot::Registry(Registry {
                    roots: vec![(claimed, texts)],
                });
            }
        }
        Ok(())
    }

    /// `sourceLookup()(file)`: where the waiver scan reads `file`'s directives from, in ADR-024
    /// clause 5's order, over the registry as it stands now.
    pub fn lookup(&self, file: &str) -> Lookup {
        self.lookup_with(file, &mut |root, key| {
            let Slot::Registry(r) = &self.slot else {
                return None;
            };
            r.texts(root)
                .and_then(|t| t.iter().find(|(k, _)| k == key))
                .map(|(_, text)| text.clone())
        })
    }

    /// [`SourceText::lookup`], the text registered for `key` under `root` read by `text_of`: where
    /// the texts are the host's, the lookup reads only the one it needs.
    pub fn lookup_with(
        &self,
        file: &str,
        text_of: &mut dyn FnMut(&str, &str) -> Option<String>,
    ) -> Lookup {
        let registry = match &self.slot {
            Slot::Empty | Slot::Locked => return Lookup::Disk,
            Slot::Unreadable(foreign) => {
                let (cause, remedy) = foreign.unreadable();
                return Lookup::Finding {
                    cause: format!("{cause}, so it cannot tell whether '{file}' is claimed"),
                    remedy,
                };
            }
            Slot::Registry(r) => r,
        };
        if file.is_empty() || !is_absolute(file) {
            return Lookup::Disk;
        }
        let normal = normalize_source_path(file);
        let roots: Vec<&str> = registry
            .roots
            .iter()
            .map(|(r, _)| r.as_str())
            .filter(|r| is_under(&normal, r))
            .collect();
        let Some(&root) = roots.first() else {
            return Lookup::Disk;
        };
        if roots.len() > 1 {
            return Lookup::Finding {
                cause: format!(
                    "'{file}' lies under {} claimed roots ('{}')",
                    roots.len(),
                    roots.join("', '")
                ),
                remedy: "claim roots that do not overlap; the registry was written past its own refusals".into(),
            };
        }
        if exists(root) {
            return Lookup::Finding {
                cause: format!(
                    "the claimed root '{root}' exists on disk, created after it was claimed or never checked"
                ),
                remedy: format!(
                    "remove what was created at '{root}', or claim a root that does not exist"
                ),
            };
        }
        if exists(file) {
            return Lookup::Finding {
                cause: format!(
                    "'{file}' exists on disk, and its spelling folds under the claimed root '{root}'"
                ),
                remedy: "claim a root no real path folds onto (in eess-md, leave `root` unset), rename the directory, or report the file by its resolved path".into(),
            };
        }
        let key = if normal == root {
            ""
        } else {
            &normal[root.len() + usize::from(!root.ends_with('/'))..]
        };
        match text_of(root, key) {
            Some(text) => Lookup::Text(text),
            None => Lookup::Finding {
                cause: format!(
                    "the rule reported '{file}', which the texts claimed at '{root}' do not hold (or spell differently)"
                ),
                remedy: "report the document's `file`, or add the file to the map".into(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `path.posix.isAbsolute(p) || path.win32.isAbsolute(p)` as Node answers it
    /// (`tests/eess_pool/paths.json`): a root, a drive and its near misses.
    #[test]
    fn absolute_is_node_s() {
        let doc: serde_json::Value =
            serde_json::from_str(include_str!("../tests/eess_pool/paths.json")).unwrap();
        for case in doc["absolute"].as_array().unwrap() {
            let p = case[0].as_str().unwrap();
            assert_eq!(is_absolute(p), case[1] == true, "{p:?}");
        }
    }

    fn files(pairs: &[(&str, &str)]) -> Vec<(String, Option<String>)> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), Some(v.to_string())))
            .collect()
    }

    #[test]
    fn paths_are_read_as_node_reads_them() {
        assert!(is_absolute("/a") && is_absolute("\\a") && is_absolute("C:/a"));
        assert!(!is_absolute("C:") && !is_absolute("a/b"));
        assert_eq!(normalize_source_path("/t/x/../a//b/"), "/t/a/b");
        assert_eq!(normalize_source_path("/"), "/");
        assert!(is_under("/t/1/a", "/t/1") && !is_under("/t/10", "/t/1"));
        assert_eq!(bad_key("a//b.md"), Some("is not normalised"));
        assert_eq!(bad_key("./a.md"), Some("starts with './'"));
    }

    /// A relative file is read from the disk whatever the registry holds (`source-roots.ts`:
    /// `if (file === '' || !isAbsolute(file)) return { kind: 'disk' }`), even under a root a caller
    /// wrote past `registerSourceText` that is itself relative.
    #[test]
    fn a_relative_file_is_read_from_the_disk_under_any_registry() {
        let s = SourceText {
            slot: Slot::Registry(Registry::from_roots(vec![(
                "src".into(),
                vec![("a.ts".into(), "x".into())],
            )])),
        };
        assert_eq!(s.lookup("src/a.ts"), Lookup::Disk);
        assert_eq!(s.lookup(""), Lookup::Disk);
    }

    #[test]
    fn a_registered_text_is_looked_up_and_a_miss_is_a_finding() {
        let mut s = SourceText::default();
        let root = "/eess-native-unit/never/on/disk";
        assert!(s.register(root, &files(&[("a.md", "x")])).is_ok());
        assert_eq!(s.lookup(&format!("{root}//a.md")), Lookup::Text("x".into()));
        assert!(matches!(
            s.lookup(&format!("{root}/b.md")),
            Lookup::Finding { .. }
        ));
        assert_eq!(s.lookup("relative/a.md"), Lookup::Disk);
        // The same root with the same texts again is accepted; other texts are refused.
        assert!(s.register(root, &files(&[("a.md", "x")])).is_ok());
        assert!(s.register(root, &files(&[("a.md", "y")])).is_err());
        // The root a claim would compare, in its normalised spelling; none for another root.
        assert_eq!(
            s.claimed_already(&format!("{root}/")),
            Some(root.to_string())
        );
        assert_eq!(s.claimed_already("/eess-native-unit/never/on"), None);
        assert_eq!(SourceText::default().claimed_already(root), None);
    }

    #[test]
    fn a_locked_key_refuses_and_a_foreign_shape_is_named() {
        let mut s = SourceText { slot: Slot::Locked };
        let e = s
            .register("/eess-native-unit/x", &files(&[]))
            .err()
            .map(|e| e.message);
        assert!(e.is_some_and(|m| m.contains("could not be written")));
        let foreign = SourceText {
            slot: Slot::Unreadable(Foreign::Shape("99".into())),
        };
        assert!(matches!(
            foreign.lookup("/a.md"),
            Lookup::Finding { cause, .. } if cause.contains("holds shape 99, and this kernel reads shape 1")
        ));
    }
}
