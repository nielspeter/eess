//! eess-py's read of the disk (plan 0795; spike 0786): the kernel's door ([`eess_kernel::door`], moved
//! there from eess-ts), and the answers a read keeps for as long as it is kept, as eess-ts's read keeps
//! its resolver and whether a file is a module. Every module of the crate reaches the disk only through
//! a [`Reading`]: the crate denies `std::fs` and `Path`'s disk calls (`lib.rs`, `native/clippy.toml`).
//!
//! A read is one project's, shared by every run and every rule judged on it: what the disk alone
//! decides is the same whatever the roots (a folder's entries and what each is, a path's real path, a
//! file's bytes and its facts, a package's own `__path__` reading). What depends on the roots stays in
//! each run's [`crate::resolve::Resolver`]. A read is handed out again only while its fingerprint holds
//! ([`Reading::holds`]); no answer outlives it (spike 0714's finding 3).
//!
//! An entry's kind is answered from its folder's listing where the read listed that folder, and asked
//! of the door only for a link, or for a name the listing cannot tell from an entry on a volume that
//! folds case ([`eess_kernel::door::Said::Unsure`]): what a listing says holds while the listing's stamp
//! does, and the answer does not depend on whether the folder was listed first.
use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use eess_kernel::door::{self as kernel, Listing, Said};
use eess_kernel::stamp::Kind;

use crate::PyVersion;
use crate::facts::Facts;

/// What a read asked of the disk itself, for [`Reading::asked`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Asked {
    /// What a path is, links followed.
    Kind,
    /// A path's real path.
    RealPath,
    /// A folder's entries.
    Listing,
    /// A file's bytes.
    Bytes,
}

type Kept<K, V> = Mutex<HashMap<K, V>>;

/// How many reads this process holds now, and the most it has held at once: the measure of a handle that lets a read
/// it will not hand out again go before it makes the next (bug 1085).
static LIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static MOST: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The most reads this process has held at once.
pub fn most_held_at_once() -> usize {
    MOST.load(std::sync::atomic::Ordering::Relaxed)
}

impl Drop for Reading {
    fn drop(&mut self) {
        LIVE.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    }
}

/// One project's read: the kernel's [`kernel::Reading`], and each answer it gave.
pub struct Reading {
    core: kernel::Reading,
    kinds: Kept<PathBuf, Option<Kind>>,
    real: Kept<PathBuf, Option<PathBuf>>,
    lists: Kept<PathBuf, Result<Arc<Listing>, String>>,
    bytes: Kept<PathBuf, Option<Arc<[u8]>>>,
    facts: Kept<(PathBuf, PyVersion), Option<Arc<Facts>>>,
    folders: Kept<PathBuf, Option<Arc<crate::resolve::Listing>>>,
    own_paths: Kept<(PathBuf, PyVersion), Arc<crate::own_path::PathUse>>,
    /// The own statements of each module asked what it binds, whose facts the read does not hold.
    bodies: Kept<(PathBuf, PyVersion), Option<crate::body::Body>>,
    /// How many times each path reached the disk, by what was asked of it.
    asked: Kept<(PathBuf, Asked), u32>,
}

/// `map[key]`, or `make()` kept there: made outside the lock, so the read's parts do not wait on each
/// other's disk; the first kept wins where two made it at once.
fn keep<K: Hash + Eq + Clone, V: Clone>(map: &Kept<K, V>, key: &K, make: impl FnOnce() -> V) -> V {
    if let Some(known) = map.lock().unwrap_or_else(PoisonError::into_inner).get(key) {
        return known.clone();
    }
    let made = make();
    map.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .entry(key.clone())
        .or_insert(made)
        .clone()
}

impl Reading {
    #[expect(
        clippy::new_without_default,
        reason = "`Default` would make a reading clippy cannot tell from any other call (bug 0716)"
    )]
    pub fn new() -> Reading {
        #[expect(
            clippy::disallowed_methods,
            reason = "eess-py's read itself: a held read is kept by this fingerprint (plan 0795)"
        )]
        let core = kernel::Reading::new();
        let live = LIVE.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
        MOST.fetch_max(live, std::sync::atomic::Ordering::Relaxed);
        Reading {
            core,
            kinds: Mutex::default(),
            real: Mutex::default(),
            lists: Mutex::default(),
            bytes: Mutex::default(),
            facts: Mutex::default(),
            folders: Mutex::default(),
            own_paths: Mutex::default(),
            bodies: Mutex::default(),
            asked: Mutex::default(),
        }
    }

    /// Every path that reached the disk, what was asked of it, and how many times: once each, but
    /// where two parts of the read asked at once.
    pub fn asked(&self) -> Vec<(PathBuf, Asked, u32)> {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let mut asked: Vec<_> = asked
            .iter()
            .map(|((path, what), n)| (path.clone(), *what, *n))
            .collect();
        asked.sort();
        asked
    }

    /// About what the read keeps, in bytes: the files' bytes, twice over for their facts (an estimate,
    /// not measured); each folder's listing, by its entries' paths; and the kernel's record of every
    /// path asked ([`kernel::Reading::bytes`]). It grows as rules ask more of the read, which its holder
    /// announces to its bounded map (`BoundedMap::grew`, plan 0795).
    pub fn weight(&self) -> usize {
        let bytes = self.bytes.lock().unwrap_or_else(PoisonError::into_inner);
        let held: usize = bytes.values().flatten().map(|b| b.len()).sum();
        drop(bytes);
        let lists = self.lists.lock().unwrap_or_else(PoisonError::into_inner);
        let listed: usize = lists
            .iter()
            .map(|(folder, listing)| {
                let entries = listing.as_ref().map_or(0, |listing| {
                    let paths = listing.entries().iter();
                    paths.map(|(p, _)| p.as_os_str().len() + 48).sum()
                });
                folder.as_os_str().len() + 64 + entries
            })
            .sum();
        drop(lists);
        2 * held + listed + self.core.bytes()
    }

    /// Whether the read still holds: every path it asked of the disk is as it was ([`kernel::Fingerprint`]),
    /// checked without copying what it asked.
    pub fn holds(&self) -> bool {
        self.core.holds()
    }

    fn counted(&self, path: &Path, what: Asked) {
        *self
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry((path.to_path_buf(), what))
            .or_default() += 1;
    }

    fn door(&self) -> kernel::Door<'_> {
        self.core.door()
    }

    /// What the read's listing of `path`'s folder says of it, where the read listed that folder.
    fn listed(&self, path: &Path) -> Option<Said> {
        let (folder, name) = (path.parent()?, path.file_name()?);
        let lists = self.lists.lock().unwrap_or_else(PoisonError::into_inner);
        let listing = lists.get(folder)?.as_ref().ok()?;
        Some(listing.says(name))
    }

    /// What `path` is, links followed; `None` where nothing can be stat'd there.
    pub fn kind(&self, path: &Path) -> Option<Kind> {
        match self.listed(path) {
            Some(Said::Absent) => None,
            Some(Said::Is(kind)) => Some(kind),
            Some(Said::Link | Said::Unsure) | None => {
                keep(&self.kinds, &path.to_path_buf(), || {
                    self.counted(path, Asked::Kind);
                    let meta = self.door().metadata(path).ok()?;
                    Some(eess_kernel::stamp::Stamp::of(&meta).kind)
                })
            }
        }
    }

    /// `Path::is_file`.
    pub fn is_file(&self, path: &Path) -> bool {
        self.kind(path) == Some(Kind::File)
    }

    /// `Path::is_dir`.
    pub fn is_dir(&self, path: &Path) -> bool {
        self.kind(path) == Some(Kind::Folder)
    }

    /// `std::fs::canonicalize`: `None` where it fails.
    pub fn real_path(&self, path: &Path) -> Option<PathBuf> {
        keep(&self.real, &path.to_path_buf(), || {
            self.counted(path, Asked::RealPath);
            self.door().canonicalize(path).ok()
        })
    }

    /// The folder at `folder`'s entries with what each is itself, or why it cannot be listed (the
    /// error's words).
    pub fn list(&self, folder: &Path) -> Result<Arc<Listing>, String> {
        keep(&self.lists, &folder.to_path_buf(), || {
            self.counted(folder, Asked::Listing);
            self.door()
                .list(folder)
                .map(Arc::new)
                .map_err(|error| error.to_string())
        })
    }

    /// The folder at `folder`'s entries by path; `None` where it cannot be listed.
    pub fn entries(&self, folder: &Path) -> Option<Vec<PathBuf>> {
        let listing = self.list(folder).ok()?;
        Some(listing.entries().iter().map(|(p, _)| p.clone()).collect())
    }

    /// The file at `path`'s bytes; `None` where it cannot be read.
    pub fn bytes(&self, path: &Path) -> Option<Arc<[u8]>> {
        keep(&self.bytes, &path.to_path_buf(), || {
            self.counted(path, Asked::Bytes);
            self.door().read(path).ok().map(Arc::from)
        })
    }

    /// The first `bytes` of the file at `path`, or all of a shorter one, kept by nothing: who asks, asks once. `None` where it
    /// cannot be read.
    pub(crate) fn begins(&self, path: &Path, bytes: u64) -> Option<Vec<u8>> {
        self.counted(path, Asked::Bytes);
        self.door().begins(path, bytes).ok()
    }

    /// The file at `path`'s text as Python `version` reads it ([`crate::text`]), `None` where it cannot
    /// be read or is one eess-py does not read.
    pub fn text(&self, path: &Path, version: PyVersion) -> Option<String> {
        let bytes = self.bytes(path)?;
        let text = crate::text(&bytes, version).ok()?;
        Some(text.to_owned())
    }

    /// The facts of the source at `path` as Python `version` reads it, made once by `make`: a file's
    /// facts are its text's, whatever the roots.
    pub(crate) fn facts(
        &self,
        path: &Path,
        version: PyVersion,
        make: impl FnOnce() -> Option<Arc<Facts>>,
    ) -> Option<Arc<Facts>> {
        keep(&self.facts, &(path.to_path_buf(), version), make)
    }

    /// The own statements of the module whose text is at `path`, as Python `version` reads it ([`crate::body`]): those its
    /// facts hold, where the read has them; else read from its text, once, as a text that cannot be read is read, as none.
    /// `None` where the text does not parse. They are the text's, whichever of the two they come from.
    pub(crate) fn body(&self, path: &Path, version: PyVersion) -> Option<crate::body::Body> {
        let key = (path.to_path_buf(), version);
        let facts = self.facts.lock().unwrap_or_else(PoisonError::into_inner);
        let held = facts.get(&key).cloned().flatten();
        drop(facts);
        if let Some(facts) = held {
            return Some(facts.body.clone());
        }
        keep(&self.bodies, &key, || {
            let source = self.text(path, version).unwrap_or_default();
            crate::own_statements(&source, version)
        })
    }

    /// The resolver's listing of `folder` ([`crate::resolve::Listing`]), made once by `make`.
    pub(crate) fn folder(
        &self,
        folder: &Path,
        make: impl FnOnce() -> Option<crate::resolve::Listing>,
    ) -> Option<Arc<crate::resolve::Listing>> {
        keep(&self.folders, &folder.to_path_buf(), || {
            make().map(Arc::new)
        })
    }

    /// How the package `__init__` at `path` uses its own `__path__` as Python `version` reads it,
    /// made once by `make`.
    pub(crate) fn own_path(
        &self,
        path: &Path,
        version: PyVersion,
        make: impl FnOnce() -> crate::own_path::PathUse,
    ) -> Arc<crate::own_path::PathUse> {
        keep(&self.own_paths, &(path.to_path_buf(), version), || {
            Arc::new(make())
        })
    }
}

impl eess_kernel::file_walk::Lister for Reading {
    fn list(&self, dir: &Path) -> Result<Arc<Listing>, String> {
        Reading::list(self, dir)
    }

    fn followed(&self, path: &Path) -> Option<Kind> {
        self.kind(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The crate reaches the disk only through a read: it denies every other way (`native/clippy.toml`),
    /// and the lint is allowed everywhere else, so taking the `deny` away would build green; this keeps
    /// it (plan 0795, as eess-ts's `disk.rs` keeps its modules').
    #[test]
    fn the_crate_denies_every_way_round_the_door() {
        let deny =
            "#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]";
        assert!(
            include_str!("lib.rs").contains(deny),
            "lib.rs no longer denies the ways round the door"
        );
        let config = include_str!("../../../clippy.toml");
        for path in [
            "std::fs::read",
            "std::fs::read_dir",
            "std::fs::metadata",
            "std::fs::canonicalize",
            "std::path::Path::is_file",
            "std::path::Path::is_dir",
            "eess_kernel::door::plain",
            "eess_kernel::door::Reading::new",
            "eess_kernel::door::Fingerprint::seen",
            "eess_py_native::disk::Reading::new",
            "eess_kernel::file_walk::walk_files",
            "eess_kernel::filters::DiskWaivers",
            "std::str::from_utf8",
            "str::from_utf8",
            "std::string::String::from_utf8",
            "std::string::String::from_utf8_lossy",
        ] {
            assert!(
                config.contains(&format!("path = \"{path}\"")),
                "clippy.toml no longer names {path}"
            );
        }
    }

    /// The architecture review of #396, its F4: a name that differs from an entry only by its letter
    /// case answers as the file system does, whether it is asked before its folder is listed or after
    /// (on a case-folding volume `stat` finds it, on Linux it does not; either way, both orders agree).
    #[test]
    fn a_name_in_another_case_answers_alike_before_and_after_its_folder_is_listed() {
        let dir = std::env::temp_dir().join(format!("eess-py-case-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pkg")).unwrap();
        let before = Reading::new();
        let first = before.is_dir(&dir.join("PKG"));
        assert!(before.list(&dir).is_ok());
        let after = Reading::new();
        assert!(after.list(&dir).is_ok());
        let then = after.is_dir(&dir.join("PKG"));
        let by_stat = std::fs::metadata(dir.join("PKG")).is_ok_and(|m| m.is_dir());
        assert_eq!((first, then), (by_stat, by_stat));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A module's own statements are its text's where the read holds no facts of it (bug 0896): read from the text, as
    /// the facts' are; a text that cannot be read is read as an empty one, and one that does not parse has none.
    #[test]
    fn a_text_with_no_facts_is_read_for_its_own_statements() {
        let dir = std::env::temp_dir().join(format!("eess-py-body-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let text = "import a\nif a:\n    b = 1\n";
        std::fs::write(dir.join("m.py"), text).unwrap();
        std::fs::write(dir.join("broken.py"), "def (:\n").unwrap();
        let read = Reading::new();
        let version = PyVersion::Py312;
        let facts = crate::facts(text, version).unwrap();
        assert_eq!(facts.body.len(), 2, "{:?}", facts.body);
        assert_eq!(read.body(&dir.join("m.py"), version), Some(facts.body));
        assert_eq!(read.body(&dir.join("broken.py"), version), None);
        let absent = read.body(&dir.join("absent.py"), version);
        assert_eq!(absent.as_deref(), Some(&[][..]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Where the read holds a text's facts, its own statements are theirs, and nothing is read for them.
    #[test]
    fn a_text_with_facts_gives_the_statements_kept_with_them() {
        let read = Reading::new();
        let (path, version) = (Path::new("/nowhere/m.py"), PyVersion::Py312);
        let facts = Arc::new(crate::facts("x = 1\n", version).unwrap());
        read.facts(path, version, || Some(facts.clone()));
        assert_eq!(read.body(path, version), Some(facts.body.clone()));
        assert!(read.asked().is_empty(), "{:?}", read.asked());
    }

    /// An entry of a folder the read listed is answered from the listing, a link asked again; a folder
    /// not listed is asked of the door, once.
    #[cfg(unix)]
    #[test]
    fn a_listed_folders_entries_are_answered_from_the_listing() {
        let dir = std::env::temp_dir().join(format!("eess-py-reading-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pkg")).unwrap();
        std::fs::write(dir.join("m.py"), "").unwrap();
        std::os::unix::fs::symlink(dir.join("pkg"), dir.join("link")).unwrap();
        let read = Reading::new();
        assert!(read.is_file(&dir.join("m.py")), "asked before the listing");
        assert!(read.list(&dir).is_ok());
        assert!(read.is_dir(&dir.join("pkg")));
        assert!(!read.is_file(&dir.join("absent.py")));
        assert!(read.is_dir(&dir.join("link")));
        assert!(read.is_dir(&dir.join("link")));
        let asked: Vec<_> = read
            .asked()
            .into_iter()
            .map(|(p, what, n)| (p.strip_prefix(&dir).unwrap().to_path_buf(), what, n))
            .collect();
        assert_eq!(
            asked,
            vec![
                (PathBuf::new(), Asked::Listing, 1),
                (PathBuf::from("link"), Asked::Kind, 1),
                (PathBuf::from("m.py"), Asked::Kind, 1),
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
