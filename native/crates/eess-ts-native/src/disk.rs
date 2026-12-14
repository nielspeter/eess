//! The one door of a project's read to the disk (bug 0716, spike 0714 finding 2): every path the
//! tsconfig read, the include walk, the module resolution and the reader touch while a project is
//! read is asked here, through a [`Reading`], which records it. The modules of a project's read
//! (`tsconfig`, `project` and its parts, `loading`) are denied `std::fs` and `Path`'s disk calls by
//! clippy's `disallowed-methods` (`native/clippy.toml`), so a call that would go round the door does
//! not build.
//!
//! No disk cache outlives one read (spike 0714 finding 3): the resolver that reads a package's
//! `exports` for its types alone and whether a file is a module are kept per [`Reading`]. A
//! resolution outside any project's read (a rule's judgement, a project the host holds) goes
//! through [`plain`], which records nothing and keeps both for the process, as before.
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use oxc_resolver::{FileMetadata, FileSystem, ResolveError};

use crate::project::{self, Resolver};

/// What a read asked of a path: about the file it names, links followed, or about the path itself.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Asked {
    path: PathBuf,
    follow: bool,
}

/// Every path one project's read touched, as it asked it.
#[derive(Default)]
pub struct Recorder {
    asked: Mutex<HashSet<Asked>>,
}

impl Recorder {
    fn note(&self, path: &Path, follow: bool) {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(Asked {
                path: path.to_path_buf(),
                follow,
            });
    }

    /// How many paths the read touched, each as it asked it.
    pub fn len(&self) -> usize {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Whether the read touched no path.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// How a call reaches the disk: recorded for a project's read, or not.
#[derive(Clone, Copy)]
enum Through<'a> {
    Recorded(&'a Recorder),
    Plain,
}

impl Through<'_> {
    fn note(self, path: &Path, follow: bool) {
        if let Through::Recorded(recorder) = self {
            recorder.note(path, follow);
        }
    }

    fn metadata(self, path: &Path) -> io::Result<std::fs::Metadata> {
        self.note(path, true);
        std::fs::metadata(path)
    }

    fn symlink_metadata(self, path: &Path) -> io::Result<std::fs::Metadata> {
        self.note(path, false);
        std::fs::symlink_metadata(path)
    }

    fn read(self, path: &Path) -> io::Result<Vec<u8>> {
        self.note(path, true);
        std::fs::read(path)
    }

    fn read_link(self, path: &Path) -> io::Result<PathBuf> {
        self.note(path, false);
        std::fs::read_link(path)
    }

    fn canonicalize(self, path: &Path) -> io::Result<PathBuf> {
        self.note(path, true);
        std::fs::canonicalize(path)
    }

    /// The entries of the folder at `path`, each by its path, those that cannot be read left out
    /// (as `read_dir(…).flatten()` leaves them).
    fn read_dir(self, path: &Path) -> io::Result<Vec<PathBuf>> {
        self.note(path, true);
        Ok(std::fs::read_dir(path)?
            .flatten()
            .map(|entry| entry.path())
            .collect())
    }
}

/// One project's read: its [`Recorder`], and what the read keeps for itself alone.
#[derive(Default)]
pub struct Reading {
    recorder: Arc<Recorder>,
    types_only: OnceLock<Resolver>,
    modules: Mutex<HashMap<String, bool>>,
}

impl Reading {
    pub fn new() -> Reading {
        Reading::default()
    }

    /// The door this read asks the disk through.
    pub fn door(&self) -> Door<'_> {
        Door(Inner::Read(self))
    }

    /// What the read touched.
    pub fn recorder(&self) -> &Recorder {
        &self.recorder
    }
}

/// The door outside any project's read: it records nothing, and keeps the types-only resolver and
/// whether a file is a module for the process (bounded). Denied to the modules of a project's read,
/// where each use says why it is outside one.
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
    /// a file that cannot be read is one. Kept by the read, or, outside any, for the process.
    pub fn is_module(self, path: &str) -> bool {
        let known = match self.0 {
            Inner::Read(reading) => &reading.modules,
            Inner::Plain => plain_modules(),
        };
        if let Some(answer) = known
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(path)
            .copied()
        {
            return answer;
        }
        let answer = self
            .source_text(Path::new(path))
            .map_or(true, |source| project::is_module_text(path, &source));
        let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
        // Shared by every run and handle of the process outside a read: bounded, so a host that
        // judges project after project does not keep every path it ever read (finding 4164).
        if known.len() >= KNOWN_AT_MOST {
            known.clear();
        }
        known.insert(path.to_string(), answer);
        answer
    }

    /// A resolver that reads a package's `exports` for its types alone: what the compiler falls
    /// through to when the condition it prefers names a file with no declarations. Built once per
    /// read, through its door.
    pub fn types_only(self) -> &'a Resolver {
        match self.0 {
            Inner::Read(reading) => reading
                .types_only
                .get_or_init(|| project::resolver_through(&["types".to_string()], None, self)),
            Inner::Plain => {
                static FALLBACK: OnceLock<Resolver> = OnceLock::new();
                FALLBACK
                    .get_or_init(|| project::resolver_through(&["types".to_string()], None, self))
            }
        }
    }
}

/// How many paths [`Door::is_module`] remembers outside a read before it starts again.
const KNOWN_AT_MOST: usize = 1 << 16;

fn plain_modules() -> &'static Mutex<HashMap<String, bool>> {
    static KNOWN: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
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
