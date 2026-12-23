//! The one door of a project's read to the disk (bug 0716, spike 0714 finding 2): every path the
//! tsconfig read, the include walk, the module resolution and the reader touch while a project is
//! read is asked here, through a [`Reading`], which records it. The modules of a project's read
//! (`tsconfig`, `project` and its parts, `loading`) are denied `std::fs` and `Path`'s disk calls, the
//! stamp's own reads and the helpers named in `native/clippy.toml` by clippy's `disallowed-methods`,
//! so such a call there does not build (a test here keeps each module's `deny`). So are the helpers
//! that read round the door on purpose, for a caller outside any read: `plain()`, a [`Reading`]
//! whose fingerprint is dropped (`Reading::new`, `tsconfig::read`, `project::load`, …) and the
//! judgement-time resolution of `crate::judging`; each call of one there carries an `#[expect]`
//! saying why it is outside a read. What the lint cannot see is a review's: a helper of another
//! module that reads the disk, called from the read, and a resolver made by `Default::default`,
//! whose file system is the disk outside any read.
//!
//! No disk cache outlives one read (spike 0714 finding 3): the resolver that reads a package's
//! `exports` for its types alone and whether a file is a module are kept per [`Reading`]. A
//! resolution outside any project's read (a rule's judgement, a project the host holds) goes
//! through [`plain`], which records nothing: it makes the types-only resolver for each call, and
//! keeps whether a file is a module by the file's stamp (bug 0721).
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use eess_kernel::stamp::Stamp;
use oxc_resolver::{FileMetadata, FileSystem, ResolveError};

use crate::project::{self, Resolver};

/// How a read asked of a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum How {
    /// About what it names, links followed: its kind, or its text.
    Follow,
    /// About the path itself, a link not followed.
    Unfollowed,
    /// For a folder's entries.
    Listed,
}

/// What a read asked of a path.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Asked {
    path: PathBuf,
    how: How,
}

impl Asked {
    /// The path's stamp as the disk has it now, asked as the read asked it; `None` where nothing is
    /// there.
    fn stamp(&self) -> Option<Stamp> {
        let stamp = if self.how == How::Unfollowed {
            Stamp::read_unfollowed(&self.path)
        } else {
            Stamp::read(&self.path)
        };
        stamp.map(|stamp| self.seen(stamp))
    }

    /// What of `stamp` the read depended on. A folder asked of anything but its entries is asked
    /// what it is: its kind, inode and device; its times move with every entry added or removed in
    /// it, which such an answer does not read (each file the read probed in it has a stamp, or an
    /// absence, of its own). A folder such as `/tmp` or a home folder above a project changes all the
    /// time, and its times would let no read of the project be kept.
    fn seen(&self, stamp: Stamp) -> Stamp {
        if self.how == How::Listed || stamp.kind != eess_kernel::stamp::Kind::Folder {
            return stamp;
        }
        Stamp {
            len: 0,
            modified: None,
            changed: (0, 0),
            ..stamp
        }
    }

    /// Whether the stamp's times are part of what the read depended on.
    fn timed(&self, stamp: &Stamp) -> bool {
        self.how == How::Listed || stamp.kind != eess_kernel::stamp::Kind::Folder
    }
}

/// Every path one project's read touched, as it asked it, with its stamp when it was first asked,
/// or its absence (bug 0716). A path is stamped before it is read, so a change while it is read
/// leaves the stamp older than the text, never the other way round; a path two parts of the read
/// stamped differently leaves the read never kept.
pub struct Recorder {
    /// When the read began: a stamp that changed less than [`eess_kernel::stamp::RACY`] before is not
    /// trusted ([`Fingerprint`]).
    started: SystemTime,
    asked: Mutex<HashMap<Asked, Option<Stamp>>>,
    /// Whether two parts of the read stamped one path differently (it changed while it was read):
    /// the read is then never kept.
    torn: std::sync::atomic::AtomicBool,
}

impl Default for Recorder {
    fn default() -> Recorder {
        Recorder {
            started: SystemTime::now(),
            asked: Mutex::default(),
            torn: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

impl Recorder {
    /// `path`, asked as `how` says, was `stamp`: kept the first time it is asked. The stamp is
    /// taken only when the path was not asked before, and outside the lock, so the read's parallel
    /// parts do not wait on each other's `stat`.
    fn note(&self, path: &Path, how: How, stamp: impl FnOnce(&Asked) -> Option<Stamp>) {
        let asked = Asked {
            path: path.to_path_buf(),
            how,
        };
        if self
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains_key(&asked)
        {
            return;
        }
        let stamp = stamp(&asked).map(|stamp| asked.seen(stamp));
        let mut kept = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        let first = kept.entry(asked).or_insert_with(|| stamp.clone());
        if *first != stamp {
            self.torn.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
}

/// How a call reaches the disk: recorded for a project's read, or not.
#[derive(Clone, Copy)]
enum Through<'a> {
    Recorded(&'a Recorder),
    Plain,
}

impl Through<'_> {
    /// `path` is about to be read as `how` says: stamped now.
    fn stamp(self, path: &Path, how: How) {
        if let Through::Recorded(recorder) = self {
            recorder.note(path, how, Asked::stamp);
        }
    }

    /// `path`'s `meta`, as one `stat` answered it: the stamp is the answer's.
    fn answered(
        self,
        path: &Path,
        how: How,
        meta: io::Result<std::fs::Metadata>,
    ) -> io::Result<std::fs::Metadata> {
        if let Through::Recorded(recorder) = self {
            recorder.note(path, how, |_| meta.as_ref().ok().map(Stamp::of));
        }
        meta
    }

    fn metadata(self, path: &Path) -> io::Result<std::fs::Metadata> {
        self.answered(path, How::Follow, std::fs::metadata(path))
    }

    fn symlink_metadata(self, path: &Path) -> io::Result<std::fs::Metadata> {
        self.answered(path, How::Unfollowed, std::fs::symlink_metadata(path))
    }

    fn read(self, path: &Path) -> io::Result<Vec<u8>> {
        self.stamp(path, How::Follow);
        std::fs::read(path)
    }

    fn read_link(self, path: &Path) -> io::Result<PathBuf> {
        self.stamp(path, How::Unfollowed);
        std::fs::read_link(path)
    }

    /// `realpath`: the stamp of what the path names, links followed. A link along it retargeted
    /// names another file, so another inode.
    fn canonicalize(self, path: &Path) -> io::Result<PathBuf> {
        self.stamp(path, How::Follow);
        std::fs::canonicalize(path)
    }

    /// The entries of the folder at `path`, each by its path, those that cannot be read left out
    /// (as `read_dir(…).flatten()` leaves them). The folder's stamp is its list's: an entry added,
    /// removed or renamed moves its times.
    fn read_dir(self, path: &Path) -> io::Result<Vec<PathBuf>> {
        self.stamp(path, How::Listed);
        Ok(std::fs::read_dir(path)?
            .flatten()
            .map(|entry| entry.path())
            .collect())
    }
}

/// What one project's read depended on (bug 0716): every path it touched, each with its stamp then
/// or its absence, every folder it listed among them. The read holds while each is as it was.
#[derive(Debug)]
pub struct Fingerprint {
    asked: Vec<(Asked, Option<Stamp>)>,
    /// Whether every stamp changed at least [`eess_kernel::stamp::RACY`] before the read began: a read
    /// of a path changed within a coarse clock's grain is never trusted, and the next one reads
    /// again (git's "racily clean" entries, bug 0712's rule).
    settled: bool,
}

impl Fingerprint {
    /// Whether the read still holds: it was settled, and every path it touched has the stamp it had,
    /// or is still absent.
    pub fn holds(&self) -> bool {
        self.settled && self.asked.iter().all(|(asked, was)| asked.stamp() == *was)
    }

    /// How many paths the read touched.
    pub fn len(&self) -> usize {
        self.asked.len()
    }

    /// Whether the read touched no path.
    pub fn is_empty(&self) -> bool {
        self.asked.is_empty()
    }

    /// About what the fingerprint keeps, in bytes: each path's text and its stamp.
    pub fn bytes(&self) -> usize {
        self.asked
            .iter()
            .map(|(asked, _)| {
                asked.path.as_os_str().len() + std::mem::size_of::<(Asked, Option<Stamp>)>()
            })
            .sum::<usize>()
            + std::mem::size_of::<Fingerprint>()
    }
}

/// One project's read: its [`Recorder`], and what the read keeps for itself alone. Made only by
/// [`Reading::new`], which the modules of a project's read may call only where they say why (a read
/// whose fingerprint is dropped is a read round the door).
pub struct Reading {
    recorder: Arc<Recorder>,
    types_only: OnceLock<Resolver>,
    modules: Mutex<HashMap<String, bool>>,
}

impl Reading {
    #[expect(
        clippy::new_without_default,
        reason = "`Default` would make a reading clippy cannot tell from any other call (bug 0716)"
    )]
    pub fn new() -> Reading {
        Reading {
            recorder: Arc::default(),
            types_only: OnceLock::new(),
            modules: Mutex::default(),
        }
    }

    /// The door this read asks the disk through.
    pub fn door(&self) -> Door<'_> {
        Door(Inner::Read(self))
    }

    /// What the read depended on, as the disk was when it was read.
    pub fn fingerprint(&self) -> Fingerprint {
        let kept = self
            .recorder
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let started = self.recorder.started;
        Fingerprint {
            settled: !self
                .recorder
                .torn
                .load(std::sync::atomic::Ordering::Relaxed)
                && kept.iter().all(|(asked, stamp)| {
                    stamp
                        .as_ref()
                        .is_none_or(|stamp| !asked.timed(stamp) || stamp.settled(started))
                }),
            asked: kept
                .iter()
                .map(|(asked, stamp)| (asked.clone(), stamp.clone()))
                .collect(),
        }
    }
}

/// The door outside any project's read: it records nothing; whether a file is a module it keeps for
/// the process (bounded) by the file's stamp, and the types-only resolver for no longer than a call.
/// Denied to the modules of a project's read, where each use says why it is outside one.
pub fn plain() -> Door<'static> {
    Door(Inner::Plain)
}

/// How a read reaches the disk ([`Reading::door`], [`plain`]).
#[derive(Clone, Copy)]
pub struct Door<'a>(Inner<'a>);

#[derive(Clone, Copy)]
enum Inner<'a> {
    Read(&'a Reading),
    Plain,
}

impl<'a> Door<'a> {
    fn through(self) -> Through<'a> {
        match self.0 {
            Inner::Read(reading) => Through::Recorded(&reading.recorder),
            Inner::Plain => Through::Plain,
        }
    }

    /// The file system a resolver of this door reads through.
    pub fn disk(self) -> Disk {
        match self.0 {
            Inner::Read(reading) => Disk(Some(Arc::clone(&reading.recorder))),
            Inner::Plain => Disk(None),
        }
    }

    /// `std::fs::metadata`: links followed.
    pub fn metadata(self, path: &Path) -> io::Result<std::fs::Metadata> {
        self.through().metadata(path)
    }

    /// `std::fs::symlink_metadata`: about the path itself, a link not followed.
    pub fn symlink_metadata(self, path: &Path) -> io::Result<std::fs::Metadata> {
        self.through().symlink_metadata(path)
    }

    /// `Path::is_file`.
    pub fn is_file(self, path: &Path) -> bool {
        self.metadata(path).is_ok_and(|m| m.is_file())
    }

    /// `Path::is_dir`.
    pub fn is_dir(self, path: &Path) -> bool {
        self.metadata(path).is_ok_and(|m| m.is_dir())
    }

    /// `Path::exists`.
    pub fn exists(self, path: &Path) -> bool {
        self.metadata(path).is_ok()
    }

    /// `std::fs::read_to_string`: text that is not UTF-8 is an error.
    pub fn read_to_string(self, path: &Path) -> io::Result<String> {
        String::from_utf8(self.through().read(path)?).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "stream did not contain valid UTF-8",
            )
        })
    }

    /// A source file's text as ts-morph reads it ([`crate::reader::source_text`]).
    pub fn source_text(self, path: &Path) -> io::Result<String> {
        Ok(crate::reader::lossy(self.through().read(path)?))
    }

    /// A text file's text, `None` where it cannot be read ([`project::Texts`] of the disk).
    pub fn text(self, path: &str) -> Option<String> {
        self.read_to_string(Path::new(path)).ok()
    }

    /// `std::fs::canonicalize`.
    pub fn canonicalize(self, path: &Path) -> io::Result<PathBuf> {
        self.through().canonicalize(path)
    }

    /// The entries of the folder at `path`, each by its path.
    pub fn read_dir(self, path: &Path) -> io::Result<Vec<PathBuf>> {
        self.through().read_dir(path)
    }

    /// Whether the file at `path` is a module, as TypeScript reads it ([`project::is_module_text`]);
    /// a file that cannot be read is one. Kept by the read; outside any, kept for the process by the
    /// file's stamp, and asked again once the stamp changed or while it is too new to trust (bug
    /// 0721).
    pub fn is_module(self, path: &str) -> bool {
        let answer = |door: Door| {
            door.source_text(Path::new(path))
                .map_or(true, |source| project::is_module_text(path, &source))
        };
        match self.0 {
            Inner::Read(reading) => {
                if let Some(known) = reading
                    .modules
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get(path)
                    .copied()
                {
                    return known;
                }
                let module = answer(self);
                reading
                    .modules
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(path.to_string(), module);
                module
            }
            Inner::Plain => {
                // Stamped before it is read, so a change while it is read is seen next time.
                let stamp =
                    Stamp::read(Path::new(path)).filter(|stamp| stamp.settled(SystemTime::now()));
                let known = plain_modules();
                if let Some(stamp) = &stamp
                    && let Some((was, module)) = known
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .get(path)
                    && was == stamp
                {
                    return *module;
                }
                let module = answer(self);
                if let Some(stamp) = stamp {
                    let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
                    // Shared by every run and handle of the process: bounded, so a host that judges
                    // project after project does not keep every path it ever read (finding 4164).
                    if known.len() >= KNOWN_AT_MOST {
                        known.clear();
                    }
                    known.insert(path.to_string(), (stamp, module));
                }
                module
            }
        }
    }

    /// What a resolver that reads a package's `exports` for its types alone finds for `specifier`
    /// from `dir`: what the compiler falls through to when the condition it prefers names a file with
    /// no declarations. In a read, one resolver for the read, through its door; outside any, a
    /// resolver made for the call, so no manifest it read outlives it (bug 0721).
    pub fn types_only(self, dir: &Path, specifier: &str) -> Option<String> {
        let found = |resolver: &Resolver| {
            resolver
                .resolve(dir, specifier)
                .ok()
                .map(|found| found.path().to_string_lossy().into_owned())
        };
        match self.0 {
            Inner::Read(reading) => found(
                reading
                    .types_only
                    .get_or_init(|| project::resolver_through(&["types".to_string()], None, self)),
            ),
            Inner::Plain => found(&project::resolver_through(
                &["types".to_string()],
                None,
                self,
            )),
        }
    }
}

/// How many paths [`Door::is_module`] remembers outside a read before it starts again.
const KNOWN_AT_MOST: usize = 1 << 16;

/// Whether each file is a module, outside any read, with its stamp when it was read.
type Known = Mutex<HashMap<String, (Stamp, bool)>>;

fn plain_modules() -> &'static Known {
    static KNOWN: OnceLock<Known> = OnceLock::new();
    KNOWN.get_or_init(Default::default)
}

/// The disk as TypeScript's module resolution reads it, through a read's [`Recorder`] or not: a
/// `package.json` as `readJson` reads it ([`project::package_json_as_typescript`], finding 6055),
/// every other file as it is.
pub struct Disk(Option<Arc<Recorder>>);

impl Disk {
    fn through(&self) -> Through<'_> {
        match &self.0 {
            Some(recorder) => Through::Recorded(recorder),
            None => Through::Plain,
        }
    }
}

impl FileSystem for Disk {
    /// The disk outside any read: a resolver of a read is made with its door's
    /// ([`Door::disk`]).
    fn new() -> Self {
        Disk(None)
    }
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let bytes = self.through().read(path)?;
        if !project::is_package_json(path) {
            return Ok(bytes);
        }
        Ok(std::str::from_utf8(&bytes)
            .ok()
            .and_then(project::package_json_as_typescript)
            .map_or(bytes, String::into_bytes))
    }
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        let text = oxc_resolver::FileSystemOs::validate_string(self.through().read(path)?)?;
        if !project::is_package_json(path) {
            return Ok(text);
        }
        Ok(project::package_json_as_typescript(&text).unwrap_or(text))
    }
    fn metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        self.through().metadata(path).map(FileMetadata::from)
    }
    fn symlink_metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        self.through()
            .symlink_metadata(path)
            .map(FileMetadata::from)
    }
    fn read_link(&self, path: &Path) -> Result<PathBuf, ResolveError> {
        Ok(self.through().read_link(path)?)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.through().canonicalize(path)
    }
}

/// [`project::Texts`] of the disk outside any project's read: a file's text, `None` where it
/// cannot be read.
pub fn disk_text(path: &str) -> Option<String> {
    plain().text(path)
}

/// Waits until what a test just wrote is settled ([`eess_kernel::stamp::RACY`]): a read made before
/// that is never kept.
#[cfg(test)]
pub(crate) fn settle() {
    std::thread::sleep(eess_kernel::stamp::RACY + std::time::Duration::from_millis(100));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug 0721: outside any project's read (a rule's judgement), what the door kept of a file is
    /// used only while the file is as it was: whether a declaration file is a module, and a package's
    /// `exports` read for its types alone. Each is asked, the file changed, and asked again.
    #[test]
    fn the_plain_door_keeps_nothing_a_change_on_the_disk_would_make_stale() {
        let dir = std::env::temp_dir().join(format!("eess-ts-plain-{}", std::process::id()));
        let pkg = dir.join("node_modules/pkg");
        std::fs::create_dir_all(&pkg).unwrap();
        let script = dir.join("node_modules/pkg/script.d.ts");
        std::fs::write(&script, "declare const s: number\n").unwrap();
        std::fs::write(
            pkg.join("package.json"),
            r#"{ "name": "pkg", "exports": { ".": { "types": "./one.d.ts" } } }"#,
        )
        .unwrap();
        std::fs::write(pkg.join("one.d.ts"), "export declare const p: 1\n").unwrap();
        std::fs::write(pkg.join("two.d.ts"), "export declare const p: 2\n").unwrap();
        settle();
        let door = plain();
        let script_path = script.to_string_lossy().into_owned();
        assert!(!door.is_module(&script_path));
        let types = |door: Door| door.types_only(&dir, "pkg");
        assert!(types(door).is_some_and(|p| p.ends_with("one.d.ts")));
        std::fs::write(&script, "export const s: number\n").unwrap();
        std::fs::write(
            pkg.join("package.json"),
            r#"{ "name": "pkg", "exports": { ".": { "types": "./two.d.ts" } } }"#,
        )
        .unwrap();
        // Settled again, so only the stamp, not its being new, tells the file changed.
        settle();
        assert!(door.is_module(&script_path), "a file since made a module");
        assert!(
            types(door).is_some_and(|p| p.ends_with("two.d.ts")),
            "a package's exports since changed"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Bug 0716: the door holds only while the modules of a project's read deny every other way to
    /// the disk. The lint is allowed everywhere else, so taking a module's `deny` away, or an entry
    /// of `clippy.toml`'s list, would build green: this keeps both. (`project`'s parts are its child
    /// modules, so its `deny` is theirs.)
    #[test]
    fn the_modules_of_a_projects_read_deny_every_way_round_the_door() {
        let deny =
            "#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]";
        for (module, text) in [
            ("tsconfig.rs", include_str!("tsconfig.rs")),
            ("project.rs", include_str!("project.rs")),
            ("loading.rs", include_str!("loading.rs")),
        ] {
            assert!(
                text.contains(deny),
                "{module} no longer denies the ways round the door"
            );
        }
        let project = include_str!("project.rs");
        for part in [
            "cache",
            "classic",
            "esm",
            "type_directives",
            "typescript_first",
            "unread",
        ] {
            assert!(
                project.contains(&format!("\nmod {part};\n")),
                "project::{part} is not a child module"
            );
        }
        let config = include_str!("../../../clippy.toml");
        for path in [
            "std::fs::read",
            "std::fs::read_to_string",
            "std::fs::read_dir",
            "std::fs::read_link",
            "std::fs::metadata",
            "std::fs::symlink_metadata",
            "std::fs::canonicalize",
            "std::fs::exists",
            "std::fs::File::open",
            "std::fs::OpenOptions::open",
            "std::fs::DirEntry::metadata",
            "std::fs::DirEntry::file_type",
            "std::path::Path::is_file",
            "std::path::Path::is_dir",
            "std::path::Path::is_symlink",
            "std::path::Path::exists",
            "std::path::Path::try_exists",
            "std::path::Path::metadata",
            "std::path::Path::symlink_metadata",
            "std::path::Path::canonicalize",
            "std::path::Path::read_dir",
            "std::path::Path::read_link",
            "oxc_resolver::FileSystem::new",
            "eess_kernel::stamp::Stamp::read",
            "eess_kernel::stamp::Stamp::read_unfollowed",
            "oxc_resolver::ResolverGeneric::new",
            "eess_ts_native::reader::read",
            "eess_ts_native::reader::source_text",
            "eess_ts_native::disk::plain",
            "eess_ts_native::disk::disk_text",
            "oxc_resolver::FileSystemOs",
            "eess_ts_native::disk::Reading::new",
            "eess_ts_native::tsconfig::read",
            "eess_ts_native::tsconfig::options",
            "eess_ts_native::project::load",
            "eess_ts_native::project::automatic_type_files",
            "eess_ts_native::judging::resolver",
            "eess_ts_native::judging::resolve",
            "eess_ts_native::judging::resolve_imported",
            "eess_ts_native::judging::resolve_imported_in",
        ] {
            assert!(
                config.contains(&format!("path = \"{path}\"")),
                "clippy.toml no longer names {path}"
            );
        }
    }

    /// Bug 0716: a fingerprint holds while every path its read touched is as it was. A path it
    /// probed and found absent is part of it, apart from its folder; a same-length edit with the time
    /// of modification put back is a change (bug 0717); a read of a path changed less than two
    /// seconds before it began never holds.
    #[test]
    fn a_fingerprint_holds_while_every_path_its_read_touched_is_as_it_was() {
        let dir = std::env::temp_dir().join(format!("eess-ts-fingerprint-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.ts");
        std::fs::write(&file, "export const a = 1\n").unwrap();
        let fresh = Reading::new();
        assert!(fresh.door().read_to_string(&file).is_ok());
        assert!(
            !fresh.fingerprint().holds(),
            "a path written just before the read"
        );
        settle();
        // Only the absent path is asked: its folder is not.
        let probed = Reading::new();
        assert!(!probed.door().is_file(&dir.join("b.ts")));
        let absent = probed.fingerprint();
        assert_eq!(absent.len(), 1);
        let read = Reading::new();
        assert_eq!(
            read.door().text(&file.to_string_lossy()).as_deref(),
            Some("export const a = 1\n")
        );
        let text = read.fingerprint();
        assert!(absent.holds() && text.holds());
        std::fs::write(dir.join("b.ts"), "export const b = 2\n").unwrap();
        assert!(!absent.holds(), "a path found absent now exists");
        let modified = std::fs::metadata(&file).unwrap().modified().unwrap();
        std::fs::write(&file, "export const a = 2\n").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert!(
            !text.holds(),
            "the same length, the time of modification put back"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
