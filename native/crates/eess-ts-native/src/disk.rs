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
//! The recorder, the fingerprint and the door's own calls are the kernel's (`eess_kernel::door`, moved
//! there by spike 0786, so eess-py reads through the same door); what is here is TypeScript's: the
//! file system oxc's resolver reads through ([`Disk`]), and whether a file is a module.
//!
//! No disk cache outlives one read (spike 0714 finding 3): whether a file is a module, what a
//! `package.json` says, and where packages may be, are kept per [`Reading`]. A resolution outside any
//! project's read (a rule's judgement, a project the host holds) goes through [`plain`], which
//! records nothing, and keeps whether a file is a module by the file's stamp (bug 0721).
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use eess_kernel::door as kernel;
use eess_kernel::door::Recorder;
use eess_kernel::stamp::{Kind, Stamp};
use oxc_resolver::{FileMetadata, FileSystem, ResolveError};
use serde_json::Value;

use crate::project;

/// What one project's read depended on: the kernel's ([`eess_kernel::door::Fingerprint`], moved
/// there from here by spike 0786).
pub use eess_kernel::door::Fingerprint;

/// One project's read: the kernel's [`kernel::Reading`] (its recorder), and what the read keeps for
/// itself alone. Made only by [`Reading::new`], which the modules of a project's read may call only
/// where they say why (a read whose fingerprint is dropped is a read round the door).
pub struct Reading {
    core: kernel::Reading,
    modules: Kept<bool>,
    packages: Kept<Arc<Value>>,
    folders: Kept<Arc<[String]>>,
}

/// What a read keeps of each path it has asked for.
type Kept<T> = Mutex<HashMap<String, T>>;

impl Reading {
    #[expect(
        clippy::new_without_default,
        reason = "`Default` would make a reading clippy cannot tell from any other call (bug 0716)"
    )]
    pub fn new() -> Reading {
        Reading {
            core: kernel::Reading::new(),
            modules: Mutex::default(),
            packages: Mutex::default(),
            folders: Mutex::default(),
        }
    }

    /// The door this read asks the disk through.
    pub fn door(&self) -> Door<'_> {
        Door(Inner::Read(self))
    }

    /// What the read depended on, as the disk was when it was read.
    pub fn fingerprint(&self) -> Fingerprint {
        self.core.fingerprint()
    }
}

/// The door outside any project's read: it records nothing; whether a file is a module it keeps for
/// the process (bounded) by the file's stamp.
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
    /// The kernel's door this one asks through.
    fn kernel(self) -> kernel::Door<'a> {
        match self.0 {
            Inner::Read(reading) => reading.core.door(),
            Inner::Plain => kernel::plain(),
        }
    }

    /// The file system a resolver of this door reads through.
    pub fn disk(self) -> Disk {
        match self.0 {
            Inner::Read(reading) => Disk(Some(reading.core.recorder())),
            Inner::Plain => Disk(None),
        }
    }

    /// What `path` names is, links followed.
    pub fn kind(self, path: &Path) -> io::Result<Kind> {
        self.kernel().kind(path)
    }

    /// What `path` itself is, a link not followed.
    pub fn own_kind(self, path: &Path) -> io::Result<Kind> {
        self.kernel().own_kind(path)
    }

    /// `Path::is_file`.
    pub fn is_file(self, path: &Path) -> bool {
        self.kernel().is_file(path)
    }

    /// `Path::is_dir`.
    pub fn is_dir(self, path: &Path) -> bool {
        self.kernel().is_dir(path)
    }

    /// `Path::exists`.
    pub fn exists(self, path: &Path) -> bool {
        self.kernel().exists(path)
    }

    /// `std::fs::read_to_string`: text that is not UTF-8 is an error.
    pub fn read_to_string(self, path: &Path) -> io::Result<String> {
        self.kernel().read_to_string(path)
    }

    /// A source file's text as ts-morph reads it ([`crate::reader::source_text`]).
    pub fn source_text(self, path: &Path) -> io::Result<String> {
        Ok(crate::reader::lossy(self.kernel().read(path)?))
    }

    /// A text file's text, `None` where it cannot be read ([`project::Texts`] of the disk).
    pub fn text(self, path: &str) -> Option<String> {
        self.read_to_string(Path::new(path)).ok()
    }

    /// `std::fs::canonicalize`.
    pub fn canonicalize(self, path: &Path) -> io::Result<PathBuf> {
        self.kernel().canonicalize(path)
    }

    /// The entries of the folder at `path`, each by its path.
    pub fn read_dir(self, path: &Path) -> io::Result<Vec<PathBuf>> {
        self.kernel().read_dir(path)
    }

    /// What the `package.json` at `path` says, by `read`: kept by the read, for each file that imports a
    /// package asks (bug 1252). Outside any it is read anew.
    pub(crate) fn package_json(self, path: &str, read: impl FnOnce() -> Value) -> Arc<Value> {
        self.kept(|reading| &reading.packages, path, || Arc::new(read()))
    }

    /// The `node_modules` folders that a file in `dir` looks for a package in, the nearest first: those that
    /// are there, kept by the read. Outside any the files may be a host's, so each that may be is named.
    pub(crate) fn package_folders(self, dir: &str) -> Arc<[String]> {
        let there = |folder: &PathBuf| match self.0 {
            Inner::Read(_) => self.is_dir(folder),
            Inner::Plain => true,
        };
        self.kept(
            |reading| &reading.folders,
            dir,
            || {
                Path::new(dir)
                    .ancestors()
                    .filter(|folder| folder.file_name().is_none_or(|n| n != "node_modules"))
                    .map(|folder| folder.join("node_modules"))
                    .filter(there)
                    .map(|folder| folder.to_string_lossy().into_owned())
                    .collect()
            },
        )
    }

    /// What `make` gives for `path`, once in a read; outside any, each time.
    fn kept<T: Clone>(
        self,
        of: fn(&Reading) -> &Kept<T>,
        path: &str,
        make: impl FnOnce() -> T,
    ) -> T {
        let Inner::Read(reading) = self.0 else {
            return make();
        };
        let kept = || of(reading).lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(known) = kept().get(path) {
            return known.clone();
        }
        let made = make();
        kept().insert(path.to_string(), made.clone());
        made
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
            Inner::Read(_) => self.kept(|reading| &reading.modules, path, || answer(self)),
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
    /// The kernel's door this file system asks through.
    fn kernel(&self) -> kernel::Door<'_> {
        match &self.0 {
            Some(recorder) => kernel::Door::recorded(recorder),
            None => kernel::plain(),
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
        let bytes = self.kernel().read(path)?;
        if !project::is_package_json(path) {
            return Ok(bytes);
        }
        Ok(std::str::from_utf8(&bytes)
            .ok()
            .and_then(project::package_json_as_typescript)
            .map_or(bytes, String::into_bytes))
    }
    #[expect(
        clippy::disallowed_types,
        reason = "a check of a text the door has read: no disk is reached"
    )]
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        let text = oxc_resolver::FileSystemOs::validate_string(self.kernel().read(path)?)?;
        if !project::is_package_json(path) {
            return Ok(text);
        }
        Ok(project::package_json_as_typescript(&text).unwrap_or(text))
    }
    fn metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        self.kernel().kind(path).map(metadata_of)
    }
    fn symlink_metadata(&self, path: &Path) -> io::Result<FileMetadata> {
        self.kernel().own_kind(path).map(metadata_of)
    }
    fn read_link(&self, path: &Path) -> Result<PathBuf, ResolveError> {
        Ok(self.kernel().read_link(path)?)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.kernel().canonicalize(path)
    }
}

/// What a resolver is told of a path: what it is, as `std::fs::Metadata` says it.
fn metadata_of(kind: Kind) -> FileMetadata {
    let is = |of| kind == of;
    FileMetadata::new(is(Kind::File), is(Kind::Folder), is(Kind::Link))
}

/// [`project::Texts`] of the disk outside any project's read: a file's text, `None` where it
/// cannot be read.
pub fn disk_text(path: &str) -> Option<String> {
    plain().text(path)
}

/// Waits until what a test just wrote is settled ([`eess_kernel::stamp::RACY`]): a read made after that is held by its stamps
/// alone, and one made before it by what each path answers too.
#[cfg(test)]
pub(crate) fn settle() {
    std::thread::sleep(eess_kernel::stamp::RACY + std::time::Duration::from_millis(100));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bug 0721: outside any project's read (a rule's judgement), what the door kept of a file is
    /// used only while the file is as it was: whether a declaration file is a module, and what a
    /// `package.json` says. Each is asked, the file changed, and asked again.
    #[test]
    fn the_plain_door_keeps_nothing_a_change_on_the_disk_would_make_stale() {
        let dir = std::env::temp_dir().join(format!("eess-ts-plain-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("node_modules/pkg")).unwrap();
        let script = dir.join("node_modules/pkg/script.d.ts");
        std::fs::write(&script, "declare const s: number\n").unwrap();
        settle();
        let door = plain();
        let script_path = script.to_string_lossy().into_owned();
        assert!(!door.is_module(&script_path));
        let manifest = dir.join("node_modules/pkg/package.json");
        std::fs::write(&manifest, r#"{ "types": "./one.d.ts" }"#).unwrap();
        assert_eq!(types_of(door, &manifest), "./one.d.ts");
        std::fs::write(&script, "export const s: number\n").unwrap();
        std::fs::write(&manifest, r#"{ "types": "./two.d.ts" }"#).unwrap();
        // Settled again, so only the stamp, not its being new, tells the file changed.
        settle();
        assert!(door.is_module(&script_path), "a file since made a module");
        assert_eq!(
            types_of(door, &manifest),
            "./two.d.ts",
            "a package since changed"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn types_of(door: Door, manifest: &Path) -> String {
        let path = manifest.to_string_lossy();
        let json = door.package_json(&path, || {
            serde_json::from_str(&door.text(&path).unwrap()).unwrap()
        });
        json["types"].as_str().unwrap().to_string()
    }

    /// Bug 1252: every file that imports a package asks for its `package.json`, and for the folders it may
    /// be in. Read anew for each, they made the load of a project of 1,900 files half as long again.
    #[test]
    fn a_read_asks_once_for_a_package_and_only_the_folders_that_are_there() {
        let dir = std::env::temp_dir().join(format!("eess-ts-packages-{}", std::process::id()));
        let pkg = dir.join("node_modules/pkg");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::create_dir_all(dir.join("app/src")).unwrap();
        let manifest = pkg.join("package.json");
        std::fs::write(&manifest, r#"{ "types": "./one.d.ts" }"#).unwrap();
        let reading = Reading::new();
        assert_eq!(types_of(reading.door(), &manifest), "./one.d.ts");
        std::fs::write(&manifest, r#"{ "types": "./two.d.ts" }"#).unwrap();
        assert_eq!(types_of(reading.door(), &manifest), "./one.d.ts");
        let within = |door: Door| {
            let folders = door.package_folders(&dir.join("app/src").to_string_lossy());
            let under = |folder: &String| {
                folder
                    .strip_prefix(&*dir.to_string_lossy())
                    .map(String::from)
            };
            folders.iter().filter_map(under).collect::<Vec<_>>()
        };
        assert_eq!(within(reading.door()), ["/node_modules"]);
        // Outside a read a host may hold the files: no disk says that a folder is not there
        let every = [
            "/app/src/node_modules",
            "/app/node_modules",
            "/node_modules",
        ];
        assert_eq!(within(plain()), every);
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
            "exports",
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
            "eess_kernel::door::plain",
            "eess_kernel::door::Reading::new",
            "eess_kernel::door::Fingerprint::seen",
            "eess_ts_native::tsconfig::read",
            "eess_ts_native::tsconfig::options",
            "eess_ts_native::project::load",
            "eess_ts_native::project::automatic_type_files",
            "eess_ts_native::judging::resolver",
            "eess_ts_native::judging::resolve",
            "eess_ts_native::judging::resolve_imported",
            "eess_ts_native::judging::resolve_imported_in",
            "oxc_resolver::ResolverImpl::resolve",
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
    /// seconds before it began holds while that is as it was (plan 1102).
    #[test]
    fn a_fingerprint_holds_while_every_path_its_read_touched_is_as_it_was() {
        let dir = std::env::temp_dir().join(format!("eess-ts-fingerprint-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.ts");
        std::fs::write(&file, "export const a = 1\n").unwrap();
        let fresh = Reading::new();
        assert!(fresh.door().read_to_string(&file).is_ok());
        let fresh = fresh.fingerprint();
        assert!(fresh.holds(), "written just before the read, and as it was");
        std::fs::write(&file, "export const a = 1 + 1\n").unwrap();
        assert!(!fresh.holds(), "written again");
        std::fs::write(&file, "export const a = 1\n").unwrap();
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
