//! A project as eess-py's rules read it (spike 0695, points 2 to 4): `project()` as the caller wrote
//! it, the Python files the walk keeps, what it does not walk and why, and each file's facts or why
//! it has none. The interpreter's data (ADR-026) is not here: the request carries it beside the plan.
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use eess_kernel::budget::Budget;
use eess_kernel::code_frame::generate_code_frame_to;
use eess_kernel::file_walk::{NotWalked, Walked, walk_marked, walk_marked_within};
use eess_kernel::glob::Glob;
use eess_kernel::stamp::Kind;
use eess_kernel::words::Words;
use ruff_source_file::LineIndex;
use ruff_text_size::TextSize;
use serde::Serialize;
use serde_json::Value;

use crate::disk::Reading;
use crate::facts::Facts;
use crate::plan::PROJECT_OPTIONS;
use crate::resolve::Root;
use crate::unread::Unread;
use crate::{Declined, Parse, PyVersion};

/// `project({ root, scriptDirs, ignore })` as the caller wrote it, each key absent when not given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectCall {
    /// The folder walked, read from the request's working directory.
    pub root: String,
    /// The folders the caller runs scripts from; each must be among the request's roots.
    pub script_dirs: Vec<String>,
    /// The caller's globs of files left out, matched against the path from `root`.
    pub ignore: Vec<String>,
    /// What is said of it is said in the words of the rule's host (plan 0686, task 43).
    pub words: Words,
}

/// A list of texts an option takes.
fn texts(value: &Value, what: &str) -> Result<Vec<String>, String> {
    value
        .as_array()
        .ok_or_else(|| format!("{what} is {value}, not a list of texts"))?
        .iter()
        .map(|v| {
            v.as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("{what} holds {v}, not a text"))
        })
        .collect()
}

/// The one `project()` call a plan's subject was given, or why it is refused.
pub fn project_call(value: &Value, words: &Words) -> Result<ProjectCall, String> {
    let step = match value["chain"].as_array().map(Vec::as_slice) {
        Some([step]) if step["name"] == "project" => step,
        _ => return Err(format!("a subject given {value}, not one project() call")),
    };
    let options = match step["args"].as_array().map(Vec::as_slice) {
        Some([options]) => options
            .as_object()
            .ok_or_else(|| format!("project() given {options}, not an options object"))?,
        _ => {
            let reads: Vec<&str> = PROJECT_OPTIONS
                .iter()
                .map(|def| words.step(def.name))
                .collect();
            return Err(format!(
                "project() takes one options object, which holds {}",
                reads.join(", ")
            ));
        }
    };
    let mut call = ProjectCall {
        root: ".".to_owned(),
        script_dirs: Vec::new(),
        ignore: Vec::new(),
        words: words.clone(),
    };
    let reads = || PROJECT_OPTIONS.iter().map(|def| def.name);
    if let Some(other) = options.keys().find(|key| !reads().any(|name| name == *key)) {
        let reads: Vec<&str> = reads().map(|name| words.step(name)).collect();
        let other = words.step(other);
        return Err(format!(
            "the project() option `{other}` is not eess-py's: it reads {}",
            reads.join(", ")
        ));
    }
    for (key, value) in options {
        let what = words.option_of("project", key);
        match key.as_str() {
            "root" => {
                call.root = value
                    .as_str()
                    .ok_or_else(|| format!("{what} is {value}, not a text"))?
                    .to_owned();
            }
            "scriptDirs" => call.script_dirs = texts(value, &what)?,
            "ignore" => call.ignore = texts(value, &what)?,
            _ => return Err(format!("{what} is read by nothing")),
        }
    }
    if let Some(refusal) = eess_kernel::file_walk::empty_folder_refusal(
        &words.option_of("project", "root"),
        &call.root,
    ) {
        return Err(refusal);
    }
    Ok(call)
}

/// What a file read gave: its facts, CPython's syntax error, or why eess-py declines it.
#[derive(Debug)]
pub enum Read {
    Facts(std::sync::Arc<Facts>),
    /// A syntax error, with its message and the line it is on, for the Python that read it.
    Syntax {
        message: String,
        line: usize,
        version: PyVersion,
    },
    /// Declined, for this reason.
    Declined(Declined),
}

impl Read {
    /// Why the file at `file` is not judged, as a sentence that names it; `None` where it is.
    fn why_not(&self, file: &str) -> Option<String> {
        match self {
            Read::Facts(_) => None,
            Read::Syntax {
                message, version, ..
            } => {
                // The parser names a token it cannot take as it is written, and Python 2's `` `x` `` has one that would
                // quote the rest of this text: what to do among it.
                let paired = message.matches('`').count().is_multiple_of(2);
                let message = if paired {
                    Cow::Borrowed(message.as_str())
                } else {
                    Cow::Owned(message.replace('`', "backtick"))
                };
                // The Python that runs the rules reads the files, whatever the project says it is for: what is valid for
                // another is an error here, and only its version says so.
                Some(format!(
                    "`{file}` cannot be parsed: a syntax error for Python {}, which runs these rules ({message})",
                    version.name()
                ))
            }
            Read::Declined(reason) => Some(reason.why(file)),
        }
    }

    /// Why the file at `file`, which the project leaves out already, is not judged, and what to do about it. Of one that reads
    /// it is said that it cannot be read: who asks has no facts of it, and that is never nothing.
    pub(crate) fn why_and_mend(&self, file: &str) -> String {
        match self.why_not(file) {
            Some(why) => format!("{why}; {}", self.mend()),
            None => Declined::NotRead.message(file),
        }
    }

    /// What to do about it, but to leave the file out.
    fn mend(&self) -> &'static str {
        match self {
            Read::Facts(_) | Read::Syntax { .. } => "correct it",
            Read::Declined(reason) => reason.mend(),
        }
    }

    /// The line the reason is on; a file's first where it is of the file as a whole.
    pub fn line(&self) -> usize {
        match self {
            Read::Syntax { line, .. } => *line,
            Read::Facts(_) | Read::Declined(_) => 1,
        }
    }
}

/// A folder the walk could not read: its path from the project's root, from the working directory, as
/// a message says it, and as a finding names it ([`named`]), and why.
#[derive(Clone, Debug)]
pub struct Unreadable {
    pub path: String,
    pub file: String,
    pub absolute: std::path::PathBuf,
    pub error: String,
}

/// How many lines a code frame shows on each side of a finding's: the kernel's `code_frame`'s, as every dialect's.
const CONTEXT_LINES: usize = 3;

/// How many lines a frame may be long to reach the `def` of a function framed at its first decorator.
const FRAME_LINES: u32 = 20;

/// One Python file of the project.
#[derive(Debug)]
pub struct PyFile {
    /// Its path from the request's working directory: what a message says.
    pub file: String,
    /// Its path from the project's root: what a glob matches.
    pub path: String,
    /// Its path as it is read, and as a finding names it ([`named`]).
    pub absolute: std::path::PathBuf,
    pub read: Read,
    /// Its bytes as the walk read them, which the read holds: what a finding's code frame is cut from, never read again
    /// (plan 0795; plan 0686, task 43). `None` of a file that could not be read.
    bytes: Option<std::sync::Arc<[u8]>>,
    /// Where each of its lines but the last ends, found at its first frame: as Python counts lines, by `\n`, by `\r\n` and by a
    /// `\r` alone, for a finding's line is counted so.
    ends: std::sync::OnceLock<Vec<usize>>,
}

impl PyFile {
    /// Its text as its facts were read from it, which a place of theirs is a place of; `None` of one that has none. Each asking reads the
    /// whole of its bytes, so of many elements of one file it is asked once.
    pub(crate) fn source(&self) -> Option<&str> {
        crate::text::shown(self.bytes.as_deref()?)
    }

    /// The source around `line`, as the kernel frames it for a report; `None` of a line it does not have, and of bytes that
    /// are no text.
    pub(crate) fn code_frame(&self, line: u32) -> Option<String> {
        self.code_frame_to(line, line)
    }

    /// [`PyFile::code_frame`] of what starts at `line` and has the line a reader knows it by at `to`: a function by its `def`,
    /// below its decorators. One further down than a frame is long is not shown.
    pub(crate) fn code_frame_to(&self, line: u32, to: u32) -> Option<String> {
        let source = self.source()?;
        let ends = self.ends.get_or_init(|| {
            let index = LineIndex::from_source_text(source);
            let starts = index.line_starts().iter().skip(1);
            starts.map(|start| start.to_usize() - 1).collect()
        });
        // What follows the last line's break is no line, for Python and for its author; a finding may stand there, at the text's end.
        let (source, ends) = match ends.split_last() {
            Some((last, before)) if last + 1 == source.len() && line as usize <= ends.len() => {
                (&source[..*last], before)
            }
            _ => (source, ends.as_slice()),
        };
        let to = if to.saturating_sub(line) < FRAME_LINES {
            to
        } else {
            line
        };
        let frame = generate_code_frame_to(source, ends, (line, to), CONTEXT_LINES);
        (!frame.is_empty()).then_some(frame)
    }

    /// Why the file is not judged, and what to do about it ([`crate::words::parted`]), in `words`; `None` where it is.
    pub(crate) fn not_read(&self, words: &Words) -> Option<String> {
        let why = self.read.why_not(&self.file)?;
        let left_out = words.with_list("project", "ignore", &[&self.path]);
        let mend = self.read.mend();
        Some(format!("{why}; {mend}, or leave it out: {left_out}"))
    }

    /// What a finding of this file names as its `file` ([`named`]).
    pub(crate) fn named(&self) -> String {
        named(&self.absolute)
    }
}

/// A path as a finding names it: absolute, as eess-ts's and eess-md's findings name theirs, for the
/// kernel reads it so: its report writes it from the working directory, and its diff filter keeps a
/// finding of a file that changed by its absolute path (bug 0788).
pub(crate) fn named(absolute: &Path) -> String {
    absolute.to_string_lossy().into_owned()
}

/// How much of a folder the walk left out is read to say something of it (plan 0686, task 107;
/// ADR-016): the folder is another's (a venv, `node_modules`, a version control's own), and may be of
/// any size. Entries of its folders, as eess-ts's disk walk counts its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// To count its Python files for the note of what was left out. No verdict rests on the count
    /// (spike 1026's sabotage), so past this the note says "more than", and nothing is red. Set from
    /// that spike's measurement (549,680 entries listed in 1.1 to 1.4 s and kept in about 100 MB):
    /// 100,000 entries are about a quarter of a second and 18 MB for a folder left out, at every
    /// read, which counts nearly every venv and stops at a tree of generated output.
    pub counted: i64,
    /// To say whether a dead glob matches Python there, which a rule of absence turns on: past
    /// this the glob is at fault, for what it may match was not read ([`crate::globs::why_dead`]).
    /// eess-ts's budget for its own walk of the disk, 500,000 entries, which that spike measured
    /// here at 1.2 to 1.7 s and about 100 MB.
    pub walked: i64,
}

impl Default for Bounds {
    fn default() -> Bounds {
        Bounds {
            counted: 100_000,
            walked: 500_000,
        }
    }
}

/// A path the walk did not walk, with why and how many Python files it holds where that is known; or a file that holds Python
/// and is no `.py` file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LeftOut {
    pub path: String,
    pub reason: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files: Option<usize>,
    /// The entries it was read up to, where it holds more and its Python files were not counted
    /// ([`Bounds::counted`]): the count limits what is known of the folder, and says so (ADR-016).
    #[serde(rename = "moreThan", skip_serializing_if = "Option::is_none")]
    pub more_than: Option<i64>,
    /// What it is, for what else is asked of it. Never serialised.
    #[serde(skip)]
    pub what: Left,
}

/// What a path the walk did not walk is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// A folder under the project's root, left out by this marker: its files can be read.
    Folder(Marker),
    /// A link to a folder, or to nothing.
    Link,
    /// A folder that cannot be read.
    Unreadable,
    /// One of the caller's `ignore` globs.
    Ignored,
    /// A file that holds Python and is no `.py` file: never judged (bug 0931).
    Unread(Unread),
}

impl LeftOut {
    /// The files that hold Python and that `glob`, one of the caller's `ignore`, leaves out.
    fn ignored(glob: String, files: usize) -> LeftOut {
        LeftOut {
            path: glob,
            reason: "the project's ignore".to_owned(),
            files: Some(files),
            more_than: None,
            what: Left::Ignored,
        }
    }

    /// A file that holds Python and is no `.py` file.
    fn unread(path: String, what: Unread) -> LeftOut {
        LeftOut {
            path,
            reason: what.reason(),
            files: None,
            more_than: None,
            what: Left::Unread(what),
        }
    }

    /// This, with the count of its Python files, or, where it holds more entries than are read for the count, that bound.
    fn counted(self, files: Option<usize>, bound: i64) -> LeftOut {
        LeftOut {
            files,
            more_than: files.is_none().then_some(bound),
            ..self
        }
    }

    /// The marker that leaves a folder out; none for what is no folder that can be read.
    pub(crate) fn marker(&self) -> Option<Marker> {
        match self.what {
            Left::Folder(marker) => Some(marker),
            Left::Link | Left::Unreadable | Left::Ignored | Left::Unread(_) => None,
        }
    }
}

/// A project read: its Python files, what the walk left out (disclosed), and the folders it could
/// not read (each a cause where the rule's filters may select what it holds).
#[derive(Debug, Default)]
pub struct Project {
    pub files: Vec<PyFile>,
    pub left_out: Vec<LeftOut>,
    pub unreadable: Vec<Unreadable>,
    /// The request's working directory, which a path a finding names is written from.
    pub cwd: std::path::PathBuf,
    /// The project's root, as the request gives it and as a path to read.
    pub root: String,
    pub root_path: std::path::PathBuf,
    /// The folders under the project's root that modules are imported from, each by its path from it: `src`, and nothing for the root.
    pub source_roots: Vec<String>,
    /// What the walk read and did not keep, each path from the root: the files that hold Python and that the caller's
    /// `ignore` leaves out, and every other that is neither a `.py` file nor named in `left_out` for the Python it holds (what a
    /// dead glob may match).
    pub ignored: Vec<String>,
    pub others: Vec<String>,
    /// Each link to a folder the walk saw, by its path from the root, and the folder it leads to.
    pub links: Vec<(String, std::path::PathBuf)>,
    /// How much of a folder left out is read ([`Bounds`]).
    pub bounds: Bounds,
}

impl Project {
    /// What the walk did not walk, each path with why, and the count of its Python files where they are
    /// the project's; a folder that cannot be read is also a cause of the rules that may select what it
    /// holds.
    fn disclose(&mut self, reading: &Reading, not_walked: &[(String, NotWalked)], named: &Named) {
        for (path, why) in not_walked {
            let counted = self.bounds.counted;
            let of = |reason: String, files: Option<usize>, what: Left| LeftOut {
                path: path.clone(),
                reason,
                files,
                more_than: None,
                what,
            };
            let left = match why {
                NotWalked::LeftOut(reason) => {
                    let folder = self.root_path.join(path);
                    let files = python_files_in(reading, &folder, counted);
                    let marker = leave_out(reading, &folder, path).or_else(|| {
                        let (_, marker) = named.beside_the_way(reading, &self.root_path, path)?;
                        Some(marker)
                    });
                    // Nothing but a marker leaves a folder out.
                    let marker = marker.unwrap_or(Marker::Hidden);
                    of(reason.clone(), None, Left::Folder(marker)).counted(files, counted)
                }
                NotWalked::FolderLink => {
                    let leads = reading.real_path(&self.root_path.join(path));
                    self.links
                        .extend(leads.clone().map(|leads| (path.clone(), leads)));
                    folder_link(reading, (&self.root_path, counted), path, leads, not_walked)
                }
                NotWalked::BrokenLink => {
                    of("a symbolic link to nothing".to_owned(), None, Left::Link)
                }
                NotWalked::Unreadable(error) => {
                    self.unreadable.push(Unreadable {
                        path: path.clone(),
                        file: from_cwd(&self.root, path),
                        absolute: normal(&self.root_path.join(path)),
                        error: error.clone(),
                    });
                    of(
                        format!("a folder that cannot be read ({error})"),
                        None,
                        Left::Unreadable,
                    )
                }
            };
            self.left_out.push(left);
        }
    }

    /// The paths findings name the files at `places` by.
    pub fn names_of<'a>(
        &self,
        places: impl IntoIterator<Item = &'a usize>,
    ) -> std::collections::BTreeSet<String> {
        let files = places.into_iter().filter_map(|&at| self.files.get(at));
        files.map(PyFile::named).collect()
    }

    /// Whether the walk kept no Python file: the kernel's `sourceEmpty` (spike 0695, point 3).
    pub fn source_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The names something of the project's could be imported by ([`bearers_of`]), and whether every folder of it was
    /// read: of what the walk read, of what `ignore` leaves out, and of each folder it left out but those that hold
    /// somebody else's ([`Marker::is_not_the_projects`]). Each has what bears it first by its path: the file, the folder that
    /// holds one, or the link.
    pub(crate) fn bearers(
        &self,
        reading: &Reading,
        suffixes: &[&str],
    ) -> (BTreeMap<String, String>, bool) {
        let mut bearers: BTreeMap<String, String> = BTreeMap::new();
        let said = &mut |stem: &str, path: &str| match bearers.get_mut(stem) {
            Some(first) if path < first.as_str() => path.clone_into(first),
            Some(_) => {}
            None => drop(bearers.insert(stem.to_owned(), path.to_owned())),
        };
        let kept = self.files.iter().map(|file| &file.path);
        let files = kept.chain(&self.ignored).chain(&self.others);
        let links = self.left_out.iter().filter(|left| left.what == Left::Link);
        bearers_of(files, links.map(|left| &left.path), suffixes, said);
        let mut whole = self.unreadable.is_empty();
        for folder in self.folders_not_walked() {
            whole &= each_bearer_under(reading, &folder, &self.root_path, suffixes, said);
        }
        (bearers, whole)
    }

    /// The folders the walk left out that may hold what is the project's.
    fn folders_not_walked(&self) -> impl Iterator<Item = std::path::PathBuf> {
        let may_hold = |left: &&LeftOut| {
            let marker = left.marker();
            marker.is_some_and(|marker| !marker.is_not_the_projects())
        };
        let folders = self.left_out.iter().filter(may_hold);
        folders.map(|left| self.root_path.join(&left.path))
    }

    /// The Python files of the project's that the walk did not keep, by its `ignore` or in a folder it left out, each by
    /// its path from the root.
    pub(crate) fn python_files_not_kept(&self, reading: &Reading) -> Vec<String> {
        let inside = |folder: std::path::PathBuf| {
            let walked = walk_marked(
                reading,
                "",
                &folder.to_string_lossy(),
                &self.root_path.to_string_lossy(),
                &not_the_projects(reading),
            );
            walked.files.into_iter()
        };
        let under = self.folders_not_walked().flat_map(inside);
        under
            .chain(self.ignored.iter().cloned())
            .filter(|path| path.ends_with(".py"))
            .collect()
    }
}

/// Why a folder is not walked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    Venv,
    Conda,
    /// The folder a version control keeps its own files in.
    VersionControl,
    Hidden,
    NodeModules,
    PyCache,
}

impl Marker {
    /// The marker as `leftOut` says it.
    fn said(self) -> &'static str {
        match self {
            Marker::Venv => "a venv: it holds pyvenv.cfg",
            Marker::Conda => "a conda environment: it holds conda-meta",
            Marker::VersionControl | Marker::Hidden => "a hidden folder",
            Marker::NodeModules => "node_modules, which is not the project's source",
            Marker::PyCache => "__pycache__, which is not the project's source",
        }
    }

    /// Whether what lies there is somebody else's: what is installed, and a version control's own files. What is hidden
    /// for another reason may be the project's, and what Python compiled is of a module it has, or had.
    fn is_not_the_projects(self) -> bool {
        matches!(
            self,
            Marker::Venv | Marker::Conda | Marker::VersionControl | Marker::NodeModules
        )
    }
}

/// The folders the version controls keep their own files in. None can be a package's, for none is a name of Python's.
const VERSION_CONTROL: &[&str] = &[".git", ".hg", ".jj", ".svn"];

/// Why a folder is not walked, by what it holds, never by a name a package can have (spike 0695,
/// point 3): a folder holding `__init__.py` or `__init__.pyi` is always walked; a venv (`pyvenv.cfg`,
/// Python's own marker), a conda environment (`conda-meta/`), a hidden folder, `node_modules` and `__pycache__` are not.
pub fn leave_out(reading: &Reading, folder: &Path, relative: &str) -> Option<Marker> {
    if reading.is_file(&folder.join("__init__.py")) || reading.is_file(&folder.join("__init__.pyi"))
    {
        return None;
    }
    let name = relative.rsplit('/').next().unwrap_or(relative);
    if reading.is_file(&folder.join("pyvenv.cfg")) {
        Some(Marker::Venv)
    } else if reading.is_dir(&folder.join("conda-meta")) {
        Some(Marker::Conda)
    } else if VERSION_CONTROL.contains(&name) {
        Some(Marker::VersionControl)
    } else if name.starts_with('.') {
        Some(Marker::Hidden)
    } else if name == "node_modules" {
        Some(Marker::NodeModules)
    } else if name == "__pycache__" {
        Some(Marker::PyCache)
    } else {
        None
    }
}

/// Whether `folder` is an environment, by its marker: what is there is installed.
pub(crate) fn is_an_environment(reading: &Reading, folder: &Path) -> bool {
    reading.is_file(&folder.join("pyvenv.cfg")) || reading.is_dir(&folder.join("conda-meta"))
}

/// How a walk of a folder of the project's that was left out passes over what is somebody else's.
fn not_the_projects(reading: &Reading) -> impl Fn(&Path, &str) -> Option<String> + '_ {
    move |folder, relative| {
        let marker = leave_out(reading, folder, relative).filter(|m| m.is_not_the_projects())?;
        Some(marker.said().to_owned())
    }
}

/// The Python files a folder not walked holds, each path from `root`: each `.py` file under it, a
/// link to a file among them, as the walk would keep them were nothing left out (no link to a folder
/// followed, so the list is bounded).
pub(crate) fn python_files_under(
    reading: &Reading,
    folder: &Path,
    root: &Path,
    entries: i64,
) -> Option<Vec<String>> {
    let (dir, root) = (folder.to_string_lossy(), root.to_string_lossy());
    let mut budget = Budget::new(entries);
    // A walk that gave up hands on nothing: a part of what is there is no answer to whether a glob matches there.
    let walked = walk_marked_within(reading, "", &dir, &root, &|_, _| None, &mut budget)?;
    let mut files = walked.files;
    files.retain(|f| f.ends_with(".py"));
    Some(files)
}

/// How many Python files a folder not walked holds, as the run's explanation names it: as many as
/// [`python_files_under`] lists, and without their paths, for a venv holds thousands of files and every rule says this.
fn python_files_in(reading: &Reading, folder: &Path, entries: i64) -> Option<usize> {
    let (mut count, mut inside) = (0, vec![folder.to_path_buf()]);
    let mut budget = Budget::new(entries);
    while let Some(folder) = inside.pop() {
        let Ok(listing) = reading.list(&folder) else {
            continue;
        };
        let listed = i64::try_from(listing.entries().len()).unwrap_or(i64::MAX);
        if !budget.spend(".", listed) {
            return None;
        }
        for (entry, kind) in listing.entries() {
            let is_python = || entry.as_os_str().as_encoded_bytes().ends_with(b".py");
            if *kind == Kind::Folder {
                inside.push(entry.clone());
            } else if is_python() && (*kind == Kind::File || reading.is_file(entry)) {
                count += 1;
            }
        }
    }
    Some(count)
}

/// `path` from `root`, with `/`; `None` where the root does not hold it.
pub(crate) fn from_root(path: &Path, root: &Path) -> Option<String> {
    let parts: Vec<String> = path
        .strip_prefix(root)
        .ok()?
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(parts.join("/"))
}

/// Whether some file under `folder`, or under a folder a link there leads to, ends in one of `suffixes`.
pub(crate) fn holds_python(reading: &Reading, folder: &Path, suffixes: &[&str]) -> bool {
    let mut inside = vec![folder.to_path_buf()];
    let mut entered = BTreeSet::new();
    while let Some(folder) = inside.pop() {
        // A folder that cannot be read may hold some; one a link leads back to was read.
        let (Some(entries), Some(real)) = (reading.entries(&folder), reading.real_path(&folder))
        else {
            return true;
        };
        if !entered.insert(real) {
            continue;
        }
        for at in entries {
            let name = at.file_name().unwrap_or_default().to_os_string();
            if reading.is_dir(&at) {
                // What Python compiled and left: no module is loaded from it once its source is gone.
                inside.extend((name != "__pycache__").then_some(at));
            } else if suffixes
                .iter()
                .any(|suffix| name.to_string_lossy().ends_with(suffix))
            {
                return true;
            }
        }
    }
    false
}

/// The names that what lies under `folder` could be imported by ([`bearers_of`]), by its path from `root`, and whether every
/// folder there could be read.
pub(crate) fn importable_stems(
    reading: &Reading,
    folder: &Path,
    root: &Path,
    suffixes: &[&str],
) -> (BTreeSet<String>, bool) {
    let mut stems = BTreeSet::new();
    // A project says each of its folders' names once for every file in it: copied where it is new.
    let said = &mut |stem: &str, _: &str| {
        if !stems.contains(stem) {
            stems.insert(stem.to_owned());
        }
    };
    let whole = each_bearer_under(reading, folder, root, suffixes, said);
    (stems, whole)
}

/// Says each name that what lies under `folder` could be imported by, and what bears it, by its path from `root`; whether every
/// folder there could be read.
fn each_bearer_under(
    reading: &Reading,
    folder: &Path,
    root: &Path,
    suffixes: &[&str],
    said: &mut dyn FnMut(&str, &str),
) -> bool {
    let (dir, root) = (folder.to_string_lossy(), root.to_string_lossy());
    let walked = walk_marked(reading, "", &dir, &root, &not_the_projects(reading));
    let is_link = |why: &NotWalked| matches!(why, NotWalked::FolderLink | NotWalked::BrokenLink);
    let not_walked = walked.not_walked.iter();
    let links = not_walked.clone().filter(|(_, why)| is_link(why));
    bearers_of(&walked.files, links.map(|(path, _)| path), suffixes, said);
    let mut why = not_walked.map(|(_, why)| why);
    !why.any(|why| matches!(why, NotWalked::Unreadable(_)))
}

/// Says the names a module could be imported by that is one of `files`, by its suffix, or lies behind one of `links`: each part of
/// its path, up to the first dot, with the path to that part. A folder with neither in it holds nothing an import could mean
/// (`docs/redis/`).
fn bearers_of<'p>(
    files: impl IntoIterator<Item = &'p String>,
    links: impl Iterator<Item = &'p String>,
    suffixes: &[&str],
    said: &mut dyn FnMut(&str, &str),
) {
    let is_one = |path: &&String| suffixes.iter().any(|suffix| path.ends_with(suffix));
    for path in files.into_iter().filter(is_one).chain(links) {
        let mut begins = 0;
        for part in path.split('/') {
            let ends = begins + part.len();
            let stem = part.split('.').next().unwrap_or_default();
            said(stem, &path[..ends]);
            begins = ends + 1;
        }
    }
}

/// How a symbolic link to a folder is disclosed (spike 0695, point 3: not followed): a link whose
/// target the walk enters under its own path says so, with no count, for none of its files is left
/// out; one whose target is left out says whether it links a package, with the count of the `.py`
/// files there; one whose target lies outside the project's root says so, uncounted, so a link to a
/// large tree is never walked to count it (the reviews of tasks 30 to 32).
fn folder_link(
    reading: &Reading,
    (root, counted): (&Path, i64),
    path: &str,
    leads: Option<std::path::PathBuf>,
    not_walked: &[(String, NotWalked)],
) -> LeftOut {
    let link = root.join(path);
    let what = if reading.is_file(&link.join("__init__.py"))
        || reading.is_file(&link.join("__init__.pyi"))
    {
        "a package"
    } else {
        "a folder"
    };
    let real_root = reading.real_path(root);
    let inside = leads
        .zip(real_root)
        .and_then(|(leads, root)| from_root(&leads, &root));
    let Some(target) = inside else {
        return LeftOut {
            path: path.to_owned(),
            reason: format!("a symbolic link to {what} outside the project, not followed"),
            files: None,
            more_than: None,
            what: Left::Link,
        };
    };
    let left_out = not_walked
        .iter()
        .any(|(gone, _)| target == *gone || target.starts_with(&format!("{gone}/")));
    if left_out {
        LeftOut {
            path: path.to_owned(),
            reason: format!("a symbolic link to {what}, not followed"),
            files: None,
            more_than: None,
            what: Left::Link,
        }
        .counted(python_files_in(reading, &link, counted), counted)
    } else {
        let target = if target.is_empty() {
            ".".to_owned()
        } else {
            target
        };
        LeftOut {
            path: path.to_owned(),
            reason: format!("a symbolic link to `{target}`, which the walk enters there"),
            files: None,
            more_than: None,
            what: Left::Link,
        }
    }
}

/// A path from `root` written from the working directory, with `/`.
pub(crate) fn from_cwd(root: &str, path: &str) -> String {
    if root == "." || root.is_empty() {
        return path.to_owned();
    }
    format!("{}/{path}", root.trim_end_matches('/'))
}

/// A root as a run and a finding name it: its folder from the working directory, `.` for that folder itself.
pub(crate) fn root_shown(project: &Project, root: &Root) -> String {
    let path = normal(&root.path);
    let from_here = path.strip_prefix(normal(&project.cwd)).unwrap_or(&path);
    if from_here.as_os_str().is_empty() {
        ".".to_owned()
    } else {
        named(from_here)
    }
}

/// A path with its `.` parts gone and its `..` parts applied, as a root's path is compared.
pub(crate) fn normal(path: &Path) -> std::path::PathBuf {
    let mut out = std::path::PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The folders the rule names under the project's root, each from the root with `/`: its
/// `scriptDirs` and the request's roots (ADR-026 clause 2). The caller naming a folder is evidence
/// that it holds source, so it outranks a marker: each is walked, and so is each folder on the way
/// to one (the enforcement review of tasks 30 to 32), or the rule is refused by name.
#[derive(Debug, Default)]
struct Named(Vec<String>);

impl Named {
    fn of(
        reading: &Reading,
        cwd: &Path,
        root: &Path,
        call: &ProjectCall,
        roots: &[Root],
    ) -> Result<Named, String> {
        let root = normal(root);
        let cwd = normal(cwd);
        let mut named = Vec::new();
        // A `scriptDirs` entry is walked, so it lies under the project's root and is a folder: one
        // outside the root would never be examined, which no `leftOut` could show.
        let script_dirs = call.words.option_of("project", "scriptDirs");
        for dir in &call.script_dirs {
            let path = normal(&root.join(dir));
            if !path.starts_with(&root) {
                return Err(format!(
                    "{script_dirs} names `{dir}`, outside the project's root `{}`: the walk reads only that root, so its scripts would never be examined; set the root to a folder that holds both",
                    root.strip_prefix(&cwd).unwrap_or(&root).display()
                ));
            }
            if !reading.is_dir(&path) {
                return Err(format!(
                    "{script_dirs} names `{dir}`, which is no folder: give a folder the caller runs scripts from"
                ));
            }
            named.push(path);
        }
        for given in roots {
            let path = normal(&given.path);
            let shown = path.strip_prefix(&cwd).unwrap_or(&path).display();
            if path.starts_with(&root) && !reading.is_dir(&path) {
                return Err(format!(
                    "the request's root `{shown}` ({}) is no folder: the host derives the roots from folders that are there",
                    given.reason
                ));
            }
            // A root spelled through another path than the working directory's (a link, a real
            // path) would be read as outside the project, and its folder left out by its marker.
            let under_by_another_path = !path.starts_with(&root)
                && reading
                    .real_path(&path)
                    .zip(reading.real_path(&root))
                    .is_some_and(|(path, root)| path.starts_with(root));
            if under_by_another_path {
                return Err(format!(
                    "the request's root `{shown}` ({}) lies under the project's root by another path: send it as the working directory spells it",
                    given.reason
                ));
            }
            named.push(path);
        }
        let mut relative: Vec<String> = named
            .iter()
            .filter_map(|path| path.strip_prefix(&root).ok())
            .map(|path| {
                path.components()
                    .map(|c| c.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .filter(|path| !path.is_empty())
            .collect();
        relative.sort();
        relative.dedup();
        Ok(Named(relative))
    }

    fn is_named(&self, relative: &str) -> bool {
        self.0.iter().any(|n| n == relative)
    }

    /// Whether `relative` lies on the way to a folder the rule names.
    fn on_the_way(&self, relative: &str) -> bool {
        self.0.iter().any(|n| {
            n.strip_prefix(relative)
                .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// Whether what lies at `relative` is beside the way through a marked folder the walk enters only
    /// toward a named folder: the nearest such ancestor and its marker. The ancestors are read from
    /// the nearest up, stopping at a named one, below which the markers apply as anywhere.
    fn beside_the_way(
        &self,
        reading: &Reading,
        root: &Path,
        relative: &str,
    ) -> Option<(String, Marker)> {
        let mut at = relative;
        while let Some((ancestor, _)) = at.rsplit_once('/') {
            if self.is_named(ancestor) {
                return None;
            }
            if self.on_the_way(ancestor)
                && let Some(marker) = leave_out(reading, &root.join(ancestor), ancestor)
            {
                return Some((ancestor.to_owned(), marker));
            }
            at = ancestor;
        }
        None
    }

    /// A folder the rule names is walked, or the rule is refused by name: never only disclosed.
    fn reached(&self, walked: &Walked, call: &ProjectCall) -> Result<(), String> {
        for name in &self.0 {
            // Only a link can stand on the way: a named folder and the folders on the way to one are
            // never left out, a broken link is no folder (`Named::of`), and an unreadable one is a
            // cause (`plan::judge`).
            let blocked = walked.not_walked.iter().find(|(path, why)| {
                matches!(why, NotWalked::FolderLink)
                    && (name == path || name.starts_with(&format!("{path}/")))
            });
            if let Some((path, _)) = blocked {
                return Err(format!(
                    "`{}` is a folder the rule names (a root or one of {}), and the walk cannot enter it: `{}` is a symbolic link to a folder, and the walk follows no link; set {} to the folder the link names, or to one that holds it",
                    from_cwd(&call.root, name),
                    call.words.option_of("project", "scriptDirs"),
                    from_cwd(&call.root, path),
                    call.words.option_of("project", "root"),
                ));
            }
        }
        Ok(())
    }

    /// How the walk decides on a folder: a named folder and each folder on the way to one are
    /// walked; what lies in a folder passed through is left out by its marker; anything else by
    /// its own.
    fn decide(
        &self,
        reading: &Reading,
        root: &Path,
        folder: &Path,
        relative: &str,
    ) -> Option<String> {
        if self.is_named(relative) || self.on_the_way(relative) {
            return None;
        }
        if let Some(own) = leave_out(reading, folder, relative) {
            return Some(own.said().to_owned());
        }
        let (ancestor, marker) = self.beside_the_way(reading, root, relative)?;
        Some(format!(
            "in `{ancestor}`, {}, which the walk enters only toward a folder the rule names",
            marker.said()
        ))
    }
}

/// How many projects this process has read ([`load`]): the measure of a handle that keeps the project
/// it read for each rule after (plan 0686, task 56).
static LOADS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// How many projects this process has read.
pub fn loads() -> u64 {
    LOADS.load(std::sync::atomic::Ordering::Relaxed)
}

/// The project `call` names, read in `cwd` as Python `version` reads it, the request's `roots`
/// beside it: the walk, then each kept `.py` file read to its facts or to why it has none. Refused
/// when its root is no folder, one of its `ignore` globs is not one, or a folder the rule names
/// (a `scriptDirs` entry, a root under the project's) is not there or cannot be walked.
pub fn load(
    reading: &Reading,
    cwd: &str,
    call: &ProjectCall,
    roots: &[Root],
    version: PyVersion,
) -> Result<Project, String> {
    load_within(reading, cwd, call, roots, version, Bounds::default())
}

/// The path from `root` of each of `roots` that lies under it, once each, in their order.
fn under(root: &Path, roots: &[Root]) -> Vec<String> {
    let mut under: Vec<String> = Vec::new();
    for given in roots {
        let path = from_root(&normal(&given.path), root);
        if let Some(path) = path.filter(|path| !under.contains(path)) {
            under.push(path);
        }
    }
    under
}

/// The globs of the caller's `ignore`, each beside its text.
fn ignored_by(call: &ProjectCall) -> Result<Vec<(String, Glob)>, String> {
    let globs = call.ignore.iter();
    let globs = globs.map(|g| Glob::new(g, false).map(|glob| (g.clone(), glob)));
    globs.collect::<Result<_, _>>().map_err(|e| {
        let ignore = call.words.option_of("project", "ignore");
        format!("{ignore} holds a glob that does not read: {e}")
    })
}

/// [`load`], what it reads of the folders it leaves out bounded by `bounds`.
pub fn load_within(
    reading: &Reading,
    cwd: &str,
    call: &ProjectCall,
    roots: &[Root],
    version: PyVersion,
    bounds: Bounds,
) -> Result<Project, String> {
    LOADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let root_path = Path::new(cwd).join(&call.root);
    if !reading.is_dir(&root_path) {
        return Err(format!(
            "{} is no folder in {cwd}: give the folder the rules read",
            call.words.with_option("project", "root", &call.root)
        ));
    }
    let ignore = ignored_by(call)?;
    let named = Named::of(reading, Path::new(cwd), &root_path, call, roots)?;
    let root = root_path.to_string_lossy().into_owned();
    let walked = walk_marked(reading, "", &root, &root, &|folder, relative| {
        named.decide(reading, &root_path, folder, relative)
    });
    named.reached(&walked, call)?;
    let mut project = Project {
        cwd: normal(Path::new(cwd)),
        root: call.root.clone(),
        root_path: root_path.clone(),
        source_roots: under(&normal(&root_path), roots),
        bounds,
        ..Project::default()
    };
    project.disclose(reading, &walked.not_walked, &named);
    let mut passed: Vec<LeftOut> = Vec::new();
    let mut ignored: Vec<(String, usize)> = Vec::new();
    let mut unread: Vec<LeftOut> = Vec::new();
    for path in walked.files {
        let is_read = path.ends_with(".py");
        let what = (!is_read).then(|| Unread::of(reading, &root_path, &path));
        let what = what.flatten();
        if !is_read && what.is_none() {
            project.others.push(path);
            continue;
        }
        let parent = path.rsplit_once('/').map_or("", |(parent, _)| parent);
        if let Some((ancestor, marker)) = named.beside_the_way(reading, &root_path, &path) {
            // What a folder left out holds is counted by its `.py` files, one that is passed through as any other.
            if !is_read {
                project.others.push(path);
                continue;
            }
            let said = marker.said();
            match passed.iter_mut().find(|l| l.path == parent) {
                Some(LeftOut { files: Some(n), .. }) => *n += 1,
                _ => passed.push(LeftOut {
                    more_than: None,
                    path: parent.to_owned(),
                    reason: if ancestor == parent {
                        format!("{said}; the walk enters it only toward a folder the rule names")
                    } else {
                        format!(
                            "in `{ancestor}`, {said}, which the walk enters only toward a folder the rule names"
                        )
                    },
                    files: Some(1),
                    what: Left::Folder(marker),
                }),
            }
            continue;
        }
        if let Some((glob, _)) = ignore.iter().find(|(_, g)| g.is_match(&path)) {
            match ignored.iter_mut().find(|(g, _)| g == glob) {
                Some((_, n)) => *n += 1,
                None => ignored.push((glob.clone(), 1)),
            }
            project.ignored.push(path);
            continue;
        }
        if let Some(what) = what {
            unread.push(LeftOut::unread(path, what));
            continue;
        }
        let absolute = normal(&root_path.join(&path));
        let read = read_file(reading, &absolute, version);
        // The read keeps them for whoever asks what the module at this path holds, so its text is not parsed again (bug 0876).
        reading.facts(&absolute, version, || match &read {
            Read::Facts(facts) => Some(std::sync::Arc::clone(facts)),
            Read::Syntax { .. } | Read::Declined(_) => None,
        });
        project.files.push(PyFile {
            file: from_cwd(&call.root, &path),
            bytes: reading.bytes(&absolute),
            ends: std::sync::OnceLock::new(),
            absolute,
            path,
            read,
        });
    }
    project.left_out.extend(passed);
    let ignored = ignored.into_iter();
    let ignored = ignored.map(|(glob, files)| LeftOut::ignored(glob, files));
    project.left_out.extend(ignored);
    project.left_out.extend(unread);
    Ok(project)
}

/// One file read as Python `version` reads it.
pub(crate) fn read_file(reading: &Reading, path: &Path, version: PyVersion) -> Read {
    let Some(bytes) = reading.bytes(path) else {
        return Read::Declined(Declined::NotRead);
    };
    let source = crate::text(&bytes, version);
    let facts = match &source {
        Ok(source) => crate::facts(source, version),
        Err(answer) => Err(answer.clone()),
    };
    match facts {
        Ok(facts) => Read::Facts(std::sync::Arc::new(facts)),
        Err(Parse::SyntaxError { message, offset }) => Read::Syntax {
            message,
            // A source with no text is refused as a whole, at its start.
            line: LineIndex::from_source_text(source.unwrap_or_default())
                .line_index(TextSize::from(offset))
                .get(),
            version,
        },
        Err(Parse::Declined { reason }) => Read::Declined(reason),
        Err(Parse::Module { .. }) => Read::Declined(Declined::NotRead),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eess_kernel::words::TYPESCRIPT;
    use serde_json::json;

    fn call(options: Value) -> Result<ProjectCall, String> {
        let call = json!({ "chain": [{ "name": "project", "args": [options] }] });
        project_call(&call, &TYPESCRIPT)
    }

    /// A finding's code frame is cut from the text the walk read, by the lines Python counts: each of `\n`, `\r\n` and `\r` alone
    /// ends one, as each finding's line is counted; a line past the last has none, and neither have bytes that are no text.
    #[test]
    fn a_frame_is_cut_by_the_lines_python_counts() {
        let of = |bytes: &[u8]| PyFile {
            file: "a.py".to_owned(),
            path: "a.py".to_owned(),
            absolute: "/a.py".into(),
            read: Read::Declined(Declined::NotRead),
            bytes: Some(bytes.into()),
            ends: std::sync::OnceLock::new(),
        };
        let file = of(b"one\ntwo\r\nthree\rfour\n");
        assert_eq!(
            file.code_frame(3).as_deref(),
            Some("    1 | one\n    2 | two\r\n  > 3 | three\n    4 | four")
        );
        // The last line's break ends the text and begins no line, but for a finding at the text's end.
        assert!(file.code_frame(4).unwrap().ends_with("  > 4 | four"));
        assert!(file.code_frame(5).unwrap().ends_with("  > 5 | "));
        assert_eq!(file.code_frame(0), None);
        assert_eq!(
            of(b"\xef\xbb\xbfone\n").code_frame(1).as_deref(),
            Some("  > 1 | one")
        );
        assert_eq!(file.code_frame(9), None);
        assert_eq!(of(b"caf\xe9 = 1\n").code_frame(1), None);
        assert_eq!(
            PyFile {
                bytes: None,
                ..of(b"")
            }
            .code_frame(1),
            None
        );
    }

    /// What is said of a file with no facts is never nothing: why, and what to do; and of one that reads after all, that it
    /// cannot be read.
    #[test]
    fn a_file_with_no_facts_is_always_said_to_have_none() {
        let path = std::env::temp_dir().join(format!("eess-py-unsaid-{}.py", std::process::id()));
        let said = |source: &str, version| {
            std::fs::write(&path, source).unwrap();
            read_file(&Reading::new(), &path, version).why_and_mend("a.py")
        };
        let refused = said("class Box[T = int]: ...\n", PyVersion::Py312);
        let read = said("class Box[T = int]: ...\n", PyVersion::Py313);
        std::fs::remove_file(&path).unwrap();
        assert!(
            refused.starts_with(
                "`a.py` cannot be parsed: a syntax error for Python 3.12, which runs these rules ("
            ) && refused.ends_with("; correct it"),
            "{refused}"
        );
        assert_eq!(read, "`a.py` cannot be read; make it readable");
    }

    /// What bears a name is the file, the folder or the link of it, the first by its path, whether the walk kept what it holds
    /// or left it out.
    #[test]
    fn what_bears_a_name_is_the_first_by_its_path() {
        let dir = std::env::temp_dir().join(format!("eess-py-bearers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for file in [
            ".gen/absent.py",
            "b/absent/c/m.py",
            "docs/redis/index.md",
            "app/two.py",
            "a/two.cpython-312.so",
            ".venv/pyvenv.cfg",
            ".venv/lib/held.py",
        ] {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let reading = Reading::new();
        let project = load(
            &reading,
            &dir.to_string_lossy(),
            &call(json!({})).unwrap(),
            &[],
            PyVersion::Py312,
        )
        .unwrap();
        let suffixes = [".cpython-312.so", ".py"];
        let (bearers, whole) = project.bearers(&reading, &suffixes);
        let of = |name: &str| bearers.get(name).map(String::as_str);
        assert_eq!(of("absent"), Some(".gen/absent.py"));
        assert_eq!(of("c"), Some("b/absent/c"));
        assert_eq!(of("two"), Some("a/two.cpython-312.so"));
        // Notes are no package, and what is installed is somebody else's.
        assert_eq!((of("redis"), of("held")), (None, None));
        assert!(whole, "{bearers:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Git stores no compiled file here, so no recorded case can hold one.
    #[test]
    fn a_folder_of_what_python_compiled_and_left_holds_no_python() {
        let dir = std::env::temp_dir().join(format!("eess-py-left-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("gone/__pycache__")).unwrap();
        std::fs::write(dir.join("gone/__pycache__/db.cpython-312.pyc"), "").unwrap();
        assert!(!holds_python(&Reading::new(), &dir, &[".py", ".pyc"]));
        std::fs::write(dir.join("gone/db.pyc"), "").unwrap();
        assert!(holds_python(&Reading::new(), &dir, &[".py", ".pyc"]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn project_takes_its_three_options_and_refuses_anything_else_by_name() {
        assert_eq!(
            call(json!({ "root": "src", "scriptDirs": ["scripts"], "ignore": ["gen/**"] }))
                .unwrap(),
            ProjectCall {
                root: "src".to_owned(),
                script_dirs: vec!["scripts".to_owned()],
                ignore: vec!["gen/**".to_owned()],
                words: TYPESCRIPT,
            }
        );
        assert_eq!(call(json!({})).unwrap().root, ".");
        // Each option of the table is read: given what none of them takes, it is refused for that.
        for def in PROJECT_OPTIONS {
            let refused = call(json!({ def.name: 1 })).unwrap_err();
            assert!(
                refused.contains(&format!("project({{ {} }}) is 1, not a", def.name)),
                "{refused}"
            );
        }
        assert!(
            call(json!({ "roots": ["x"] }))
                .unwrap_err()
                .contains("`roots`")
        );
        assert!(
            call(json!({ "root": "" }))
                .unwrap_err()
                .contains("empty text")
        );
        assert!(
            call(json!({ "ignore": "gen/**" }))
                .unwrap_err()
                .contains("not a list")
        );
        assert!(
            project_call(
                &json!({ "chain": [{ "name": "features", "args": [{}] }] }),
                &TYPESCRIPT
            )
            .unwrap_err()
            .contains("project()")
        );
    }

    /// A folder the rule names (a `scriptDirs` entry, a request's root) is walked whatever marks it,
    /// and so is each folder on the way to one, whose other contents stay left out by its marker; a
    /// link to a package is disclosed as one, with its count; a named folder the walk cannot enter,
    /// or one that is not there, refuses the rule by name. Written by hand, apart from the evaluator.
    #[cfg(unix)]
    #[test]
    fn a_folder_the_rule_names_is_walked_whatever_marks_it() {
        let dir = std::env::temp_dir().join(format!("eess-py-named-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, text) in [
            ("app/__init__.py", ""),
            (".ci/deploy.py", ""),
            ("lib/pyvenv.cfg", ""),
            ("lib/l.py", ""),
            (".github/w.py", ""),
            (".github/scripts/s.py", ""),
            (".github/workflows/x.py", ""),
            ("elsewhere/pkg/__init__.py", ""),
            ("elsewhere/pkg/m.py", ""),
            (".old/pkg/__init__.py", ""),
            (".old/pkg/o.py", ""),
            (".github/actions/x.py", ""),
            (".github/actions/deploy/d.py", ""),
            (".github/actions/other/y.py", ""),
            ("tools/t.py", ""),
        ] {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        std::os::unix::fs::symlink(dir.join("elsewhere/pkg"), dir.join("app/linked")).unwrap();
        std::os::unix::fs::symlink(dir.join(".old/pkg"), dir.join("app/old")).unwrap();
        // A folder of its own, never one that holds this project: a walk that followed the link would
        // then never end.
        let beyond =
            std::env::temp_dir().join(format!("eess-py-named-beyond-{}", std::process::id()));
        std::fs::create_dir_all(&beyond).unwrap();
        std::os::unix::fs::symlink(&beyond, dir.join("app/outside")).unwrap();
        let cwd = dir.to_string_lossy().into_owned();
        let root = |path: &str| Root {
            path: dir.join(path),
            reason: "the test's".to_owned(),
        };
        let call = |script_dirs: &[&str]| ProjectCall {
            root: ".".to_owned(),
            script_dirs: script_dirs.iter().map(|d| (*d).to_owned()).collect(),
            ignore: Vec::new(),
            words: TYPESCRIPT,
        };
        let loaded = |script_dirs: &[&str], roots: &[&str]| {
            let roots: Vec<Root> = roots.iter().map(|r| root(r)).collect();
            load(
                &Reading::new(),
                &cwd,
                &call(script_dirs),
                &roots,
                PyVersion::Py312,
            )
        };
        let unnamed = loaded(&[], &["."]).unwrap();
        let named = loaded(
            &[".ci", ".github/scripts", ".github/actions/deploy"],
            &[
                ".",
                ".ci",
                ".github/scripts",
                ".github/actions/deploy",
                "lib",
            ],
        );
        let behind_a_link = loaded(&[], &[".", "app/linked"]);
        let not_there = loaded(&["gone"], &[".", "gone"]);
        let root_not_there = loaded(&[], &[".", "gone"]);
        // The refusal's remedy: the folder the link names as the project's root is walked.
        let remedy = load(
            &Reading::new(),
            &cwd,
            &ProjectCall {
                root: "elsewhere/pkg".to_owned(),
                script_dirs: Vec::new(),
                ignore: Vec::new(),
                words: TYPESCRIPT,
            },
            &[root("elsewhere/pkg")],
            PyVersion::Py312,
        )
        .unwrap();
        // A scriptDirs entry outside the project's root, spelled either way.
        let outside = |dir: &str| {
            load(
                &Reading::new(),
                &cwd,
                &ProjectCall {
                    root: "app".to_owned(),
                    script_dirs: vec![dir.to_owned()],
                    ignore: Vec::new(),
                    words: TYPESCRIPT,
                },
                &[root("app"), root("tools")],
                PyVersion::Py312,
            )
        };
        let outside_relative = outside("../tools");
        let outside_absolute = outside(&dir.join("tools").to_string_lossy());
        // A root under the project's, sent by another path than the working directory's.
        let through =
            std::env::temp_dir().join(format!("eess-py-named-link-{}", std::process::id()));
        let _ = std::fs::remove_file(&through);
        std::os::unix::fs::symlink(&dir, &through).unwrap();
        let by_another_path = load(
            &Reading::new(),
            &through.to_string_lossy(),
            &call(&[]),
            &[
                Root {
                    path: through.clone(),
                    reason: "the test's".to_owned(),
                },
                root("lib"),
            ],
            PyVersion::Py312,
        );
        let _ = std::fs::remove_file(&through);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&beyond);
        let paths = |p: &Project| p.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
        let left = |p: &Project| {
            p.left_out
                .iter()
                .map(|l| (l.path.clone(), l.reason.clone(), l.files))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            paths(&unnamed),
            vec![
                "app/__init__.py",
                "elsewhere/pkg/__init__.py",
                "elsewhere/pkg/m.py",
                "tools/t.py"
            ]
        );
        // A link is disclosed by where its target lies: walked under its own path (no count), left
        // out (a package, counted), or outside the project (uncounted).
        let links = left(&unnamed);
        assert!(links.contains(&(
            "app/linked".to_owned(),
            "a symbolic link to `elsewhere/pkg`, which the walk enters there".to_owned(),
            None
        )));
        assert!(links.contains(&(
            "app/old".to_owned(),
            "a symbolic link to a package, not followed".to_owned(),
            Some(2)
        )));
        assert!(links.contains(&(
            "app/outside".to_owned(),
            "a symbolic link to a folder outside the project, not followed".to_owned(),
            None
        )));
        let named = named.unwrap();
        assert_eq!(
            paths(&named),
            vec![
                ".ci/deploy.py",
                ".github/actions/deploy/d.py",
                ".github/scripts/s.py",
                "app/__init__.py",
                "elsewhere/pkg/__init__.py",
                "elsewhere/pkg/m.py",
                "lib/l.py",
                "tools/t.py"
            ]
        );
        let left = left(&named);
        assert!(left.contains(&(
            ".github/workflows".to_owned(),
            "in `.github`, a hidden folder, which the walk enters only toward a folder the rule names".to_owned(),
            Some(1)
        )));
        assert!(left.contains(&(
            ".github".to_owned(),
            "a hidden folder; the walk enters it only toward a folder the rule names".to_owned(),
            Some(1)
        )));
        assert!(
            !left.iter().any(|(p, _, _)| p == ".ci" || p == "lib"),
            "{left:?}"
        );
        // Beside the way, at every level: what a marked folder passed through holds is left out,
        // however deep the folder on the way that holds it.
        assert!(left.contains(&(
            ".github/actions".to_owned(),
            "in `.github`, a hidden folder, which the walk enters only toward a folder the rule names".to_owned(),
            Some(1)
        )));
        assert!(left.contains(&(
            ".github/actions/other".to_owned(),
            "in `.github`, a hidden folder, which the walk enters only toward a folder the rule names".to_owned(),
            Some(1)
        )));
        let behind_a_link = behind_a_link.unwrap_err();
        assert!(
            behind_a_link.contains("`app/linked` is a symbolic link to a folder")
                && behind_a_link.contains("set project({ root }) to the folder the link names"),
            "{behind_a_link}"
        );
        assert_eq!(paths(&remedy), vec!["__init__.py", "m.py"]);
        assert!(
            not_there
                .unwrap_err()
                .contains("project({ scriptDirs }) names `gone`, which is no folder")
        );
        assert!(
            root_not_there
                .unwrap_err()
                .contains("the request's root `gone` (the test's) is no folder")
        );
        for refused in [outside_relative, outside_absolute] {
            assert!(
                refused
                    .as_ref()
                    .unwrap_err()
                    .contains("outside the project's root `app`"),
                "{refused:?}"
            );
        }
        assert!(
            by_another_path
                .unwrap_err()
                .contains("lies under the project's root by another path")
        );
    }

    /// A folder that cannot be read may hold a file of any name, in a folder that the walk left out as anywhere; but what a
    /// venv holds is none of the project's, read or not.
    #[cfg(unix)]
    #[test]
    fn a_name_is_not_known_to_be_nobodys_where_a_folder_left_out_cannot_be_read() {
        use std::os::unix::fs::PermissionsExt;
        for (folder, whole) in [(".gen", false), (".venv", true)] {
            let dir =
                std::env::temp_dir().join(format!("eess-py-unread-{}{folder}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let locked = dir.join(folder).join("locked");
            std::fs::create_dir_all(&locked).unwrap();
            std::fs::write(dir.join("a.py"), "").unwrap();
            if whole {
                std::fs::write(dir.join(folder).join("pyvenv.cfg"), "").unwrap();
            }
            let mode = |mode| {
                std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(mode)).unwrap();
            };
            mode(0o000);
            let readable_anyway = std::fs::read_dir(&locked).is_ok();
            let asked = call(json!({})).unwrap();
            let reading = Reading::new();
            let project = load(
                &reading,
                &dir.to_string_lossy(),
                &asked,
                &[],
                PyVersion::Py312,
            )
            .unwrap();
            let (stems, read) = project.bearers(&reading, &[".py"]);
            mode(0o755);
            let _ = std::fs::remove_dir_all(&dir);
            assert!(!readable_anyway, "run as root? this test cannot see it");
            assert_eq!((stems.contains_key("a"), read), (true, whole), "{folder}");
        }
    }

    /// A folder is left out by what it holds: a package is always walked, whatever else marks it; a
    /// venv, a hidden folder, `node_modules` and `__pycache__` are not. Each package here carries a
    /// marker that would leave it out were it not a package, so the package rule is what keeps it
    /// (without it, or with `__init__.pyi` not read, each answer below changes).
    #[test]
    fn a_folder_is_left_out_by_its_marker_never_by_a_package_name() {
        let dir = std::env::temp_dir().join(format!("eess-py-leave-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (folder, markers) in [
            ("build", &["__init__.py", "pyvenv.cfg"][..]),
            ("venv", &["__init__.pyi", "pyvenv.cfg"][..]),
            ("env", &["pyvenv.cfg"][..]),
            (".hidden", &[][..]),
            (".pkg", &["__init__.py"][..]),
            (".stubs", &["__init__.pyi"][..]),
            ("node_modules", &[][..]),
            ("dist", &[][..]),
        ] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
            for marker in markers {
                std::fs::write(dir.join(folder).join(marker), "").unwrap();
            }
        }
        let decided = |f: &str| leave_out(&Reading::new(), &dir.join(f), f);
        let answers: Vec<Option<&str>> = [
            "build",
            "venv",
            "env",
            ".hidden",
            ".pkg",
            ".stubs",
            "node_modules",
            "dist",
        ]
        .into_iter()
        .map(|folder| decided(folder).map(Marker::said))
        .collect();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            answers[0], None,
            "a package named build that holds pyvenv.cfg"
        );
        assert_eq!(
            answers[1], None,
            "a stub package named venv that holds pyvenv.cfg"
        );
        assert!(answers[2].unwrap().contains("pyvenv.cfg"));
        assert!(answers[3].unwrap().contains("hidden"));
        assert_eq!(answers[4], None, "a hidden folder that is a package");
        assert_eq!(answers[5], None, "a hidden folder that is a stub package");
        assert!(answers[6].unwrap().contains("node_modules"));
        assert_eq!(answers[7], None, "a folder named dist");
    }
}
