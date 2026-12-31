//! The one door of a read to the disk (bug 0716, spike 0714 finding 2), for every dialect: every path
//! a read touches is asked through a [`Reading`]'s [`Door`], which records it with its stamp, so the
//! read can be kept for as long as each path is as it was ([`Fingerprint::holds`]). Moved from eess-ts's
//! `disk.rs` (spike 0786), which keeps only what is TypeScript's; eess-py reads through it too.
//!
//! A dialect's read modules are denied `std::fs` and `Path`'s disk calls, the stamp's own reads and
//! this module's ways round a read ([`plain`], [`Reading::new`]) by clippy's `disallowed-methods`
//! (`native/clippy.toml`), so such a call there does not build; each module keeps its `deny` by a test
//! of its own dialect.
//!
//! A path that changed less than two seconds before is not told by its stamp, for a second change can leave that as it was
//! ([`crate::stamp`]). What a read was given of such a path is recorded as a digest, and the path is asked again when the read
//! is ([`Kept::check`]; ADR-010 part 5).
//!
//! No disk cache outlives one read (spike 0714 finding 3): what a dialect keeps of a read's answers it
//! keeps beside the [`Reading`], for as long as it keeps the read.
use std::collections::HashMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use crate::stamp::{Kind, Stamp};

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
        if self.how == How::Listed || stamp.kind != Kind::Folder {
            return stamp;
        }
        Stamp {
            len: 0,
            modified: None,
            changed: (0, 0),
            ..stamp
        }
    }

    /// Whether `stamp` may stay as it is through another change: the path changed less than [`crate::stamp::RACY`] before
    /// `began`, and its times are part of what the read depended on.
    fn young(&self, stamp: Option<&Stamp>, began: SystemTime) -> bool {
        let timed = |stamp: &Stamp| self.how == How::Listed || stamp.kind != Kind::Folder;
        stamp.is_some_and(|stamp| timed(stamp) && !stamp.settled(began))
    }
}

/// What a read asked of a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Question {
    /// What it is. Its stamp holds the answer, so none is recorded beside it.
    Kind,
    Bytes,
    /// Its first bytes, that many.
    Begins(u64),
    /// A folder's entries with what each is ([`Door::list`]).
    Entries,
    /// The paths of a folder's entries ([`Door::read_dir`]).
    Paths,
    /// Where a link leads.
    Target,
    RealPath,
}

impl Question {
    /// What the disk answers now. `None`: the stamp is the answer.
    fn ask(self, path: &Path) -> Option<Answer> {
        Some(match self {
            Question::Kind => return None,
            Question::Bytes => Answer::of(&std::fs::read(path)),
            Question::Begins(bytes) => Answer::of(&first(path, bytes)),
            Question::Entries => Answer::of(&entries(path)),
            Question::Paths => Answer::of(&paths(path)),
            Question::Target => Answer::of(&std::fs::read_link(path)),
            Question::RealPath => Answer::of(&std::fs::canonicalize(path)),
        })
    }
}

/// The SHA-256 of what the disk answered: of what was read, or of what kind of error it was.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Answer([u8; 32]);

impl Answer {
    fn of<T: Digested>(said: &io::Result<T>) -> Answer {
        let mut hash = Sha256::new();
        match said {
            Ok(said) => {
                hash.update([1]);
                said.digest(&mut hash);
            }
            Err(error) => {
                hash.update([0]);
                hash.update(format!("{:?}", error.kind()));
            }
        }
        Answer(hash.finalize().into())
    }
}

/// An answer of the disk that a digest can be made of: two that differ give two.
trait Digested {
    fn digest(&self, hash: &mut Sha256);
}

impl Digested for Vec<u8> {
    fn digest(&self, hash: &mut Sha256) {
        hash.update(self);
    }
}

impl Digested for PathBuf {
    fn digest(&self, hash: &mut Sha256) {
        let path = self.as_os_str().as_encoded_bytes();
        hash.update(path.len().to_le_bytes());
        hash.update(path);
    }
}

impl Digested for Vec<PathBuf> {
    fn digest(&self, hash: &mut Sha256) {
        self.iter().for_each(|path| path.digest(hash));
    }
}

impl Digested for Listing {
    fn digest(&self, hash: &mut Sha256) {
        hash.update([u8::from(self.searchable)]);
        for (path, kind) in &self.entries {
            path.digest(hash);
            hash.update(format!("{kind:?}"));
        }
    }
}

/// One path that a read asked about.
#[derive(Clone, Debug)]
struct Known {
    /// Its stamp when it was first asked; `None` where nothing was there.
    stamp: Option<Stamp>,
    /// What was asked of it while its stamp was young, each with the answer. An answer that is not there, and a young stamp that
    /// nothing is written of (a host's own, [`Fingerprint::seen`]), is no evidence: the read does not hold.
    asked: Vec<(Question, Option<Answer>)>,
}

/// What one read depended on: every path it touched, as it asked it.
#[derive(Clone, Debug)]
struct Kept {
    /// When the read began, or the clock before the last check that found each path as it was: what a stamp's age is counted
    /// from.
    began: SystemTime,
    asked: HashMap<Asked, Known>,
    /// Whether the read met a change while it was made: one path in two stamps, or one question with two answers. What it was
    /// made of is then not known to be one state of the disk, and it never holds.
    torn: bool,
}

impl Kept {
    fn since(began: SystemTime) -> Kept {
        Kept {
            began,
            asked: HashMap::new(),
            torn: false,
        }
    }

    /// The path is recorded with `stamp` where it was not before. One that was is as it was then, or the read met a change.
    fn stamped(&mut self, asked: &Asked, stamp: Option<Stamp>) {
        if let Some(first) = self.asked.get(asked) {
            self.torn |= first.stamp != stamp;
            return;
        }
        let known = Known {
            stamp,
            asked: Vec::new(),
        };
        self.asked.insert(asked.clone(), known);
    }

    /// `question` is asked of a path that is recorded: whether its answer is to be recorded too.
    fn ask(&mut self, asked: &Asked, question: Question) -> bool {
        let Some(known) = self.asked.get_mut(asked) else {
            return false;
        };
        if !asked.young(known.stamp.as_ref(), self.began) {
            return false;
        }
        if known.asked.iter().all(|(before, _)| *before != question) {
            known.asked.push((question, None));
        }
        true
    }

    /// Whether the read still is what the disk holds: how many answers were asked for again to know it, or `None` where it is
    /// not. Each stamp is compared with the disk's, and each answer of a path too young for that with what the disk answers now.
    ///
    /// Where everything is as it was, the age of a stamp is counted from the `clock` as it was before the comparing: a path that
    /// changes after that has a time later than two seconds before it, and one that is settled by it does not, so their stamps
    /// differ. So a path is asked again until it is two seconds old, and no longer.
    fn check(&mut self, clock: impl FnOnce() -> SystemTime) -> Option<usize> {
        let now = clock();
        let is_young =
            |(asked, known): &(&Asked, &Known)| asked.young(known.stamp.as_ref(), self.began);
        let young: Vec<(&Asked, &Known)> = self.asked.iter().filter(is_young).collect();
        let told = |(_, known): &(&Asked, &Known)| !known.asked.is_empty();
        let as_it_was = |(asked, known): (&Asked, &Known)| asked.stamp() == known.stamp;
        if self.torn || !young.iter().all(told) || !self.asked.iter().all(as_it_was) {
            return None;
        }
        let mut compared = 0;
        for (asked, known) in young {
            for (question, was) in &known.asked {
                let is = question.ask(&asked.path);
                if is != *was {
                    return None;
                }
                compared += usize::from(is.is_some());
            }
        }
        self.began = now;
        Some(compared)
    }

    /// About what the record keeps, in bytes: each path's text, its stamp and the answers.
    fn bytes(&self) -> usize {
        let of = |(asked, known): (&Asked, &Known)| {
            asked.path.as_os_str().len()
                + std::mem::size_of::<(Asked, Known)>()
                + known.asked.len() * std::mem::size_of::<(Question, Option<Answer>)>()
        };
        self.asked.iter().map(of).sum::<usize>() + std::mem::size_of::<Fingerprint>()
    }
}

/// `kept`, whatever a thread that panicked left of it: a record is whole after each of its changes.
fn lock(kept: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    kept.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every path one read touched, as it asked it, with its stamp when it was first asked, or its
/// absence (bug 0716). A path is stamped before it is read, so a change while it is read leaves the
/// stamp older than the text, never the other way round; a path two parts of the read stamped
/// differently leaves the read never kept.
pub struct Recorder {
    kept: Mutex<Kept>,
}

impl Recorder {
    /// A recorder of a read beginning now. Private: a recorder comes only with its [`Reading`]
    /// ([`Reading::recorder`]), so a door that records cannot be made of one whose record is dropped,
    /// a way round the lint that denies [`Reading::new`] (the architecture review of #396, its F2).
    fn new() -> Recorder {
        Recorder {
            kept: Mutex::new(Kept::since(SystemTime::now())),
        }
    }

    /// `question` is about to be asked of `path`: it is stamped now, where it was not before, and outside the lock, so
    /// the read's parallel parts do not wait on each other's `stat`. The path as it was asked, where the answer is to be
    /// recorded ([`Recorder::answered`]).
    fn note(&self, path: &Path, how: How, question: Question) -> Option<Asked> {
        let asked = Asked {
            path: path.to_path_buf(),
            how,
        };
        let mut kept = lock(&self.kept);
        if !kept.asked.contains_key(&asked) {
            drop(kept);
            let stamp = asked.stamp();
            kept = lock(&self.kept);
            kept.stamped(&asked, stamp);
        }
        kept.ask(&asked, question).then_some(asked)
    }

    /// `answer` is what the disk said to `question`.
    fn answered(&self, asked: &Asked, question: Question, answer: Answer) {
        let mut kept = lock(&self.kept);
        let known = kept.asked.get_mut(asked);
        let was = known.and_then(|known| known.asked.iter_mut().find(|(of, _)| *of == question));
        if let Some((_, was)) = was {
            let torn = was.as_ref().is_some_and(|was| *was != answer);
            *was = Some(answer);
            kept.torn |= torn;
        }
    }

    /// `path` was asked what it is: `stamp` says it.
    fn is(&self, path: &Path, how: How, stamp: Option<Stamp>) {
        let asked = Asked {
            path: path.to_path_buf(),
            how,
        };
        let stamp = stamp.map(|stamp| asked.seen(stamp));
        let mut kept = lock(&self.kept);
        let kind = |stamp: &Option<Stamp>| stamp.as_ref().map(|stamp| stamp.kind);
        let is = kind(&stamp);
        let known = kept.asked.entry(asked.clone()).or_insert_with(|| Known {
            stamp,
            asked: Vec::new(),
        });
        let torn = kind(&known.stamp) != is;
        kept.torn |= torn;
        kept.ask(&asked, Question::Kind);
    }
}

/// How a call reaches the disk: recorded for a read, or not.
#[derive(Clone, Copy)]
enum Through<'a> {
    Recorded(&'a Recorder),
    Plain,
}

impl Through<'_> {
    /// What the disk says to `question` of `path`, which `ask` asks: the path is stamped before it is asked.
    fn ask<T: Digested>(
        self,
        path: &Path,
        how: How,
        question: Question,
        ask: impl FnOnce(&Path) -> io::Result<T>,
    ) -> io::Result<T> {
        let Through::Recorded(recorder) = self else {
            return ask(path);
        };
        let young = recorder.note(path, how, question);
        let said = ask(path);
        if let Some(asked) = young {
            recorder.answered(&asked, question, Answer::of(&said));
        }
        said
    }

    /// What `path` is, by its `meta`: of all that a `stat` says, the reader is given this alone, so nothing else of it can be
    /// what the read depended on.
    fn kind(self, path: &Path, how: How, meta: io::Result<std::fs::Metadata>) -> io::Result<Kind> {
        let stamp = meta.map(|meta| Stamp::of(&meta));
        if let Through::Recorded(recorder) = self {
            recorder.is(path, how, stamp.as_ref().ok().cloned());
        }
        stamp.map(|stamp| stamp.kind)
    }
}

/// What one read depended on (bug 0716): every path it touched, each with its stamp then or its
/// absence, every folder it listed among them. The read holds while each is as it was.
#[derive(Debug)]
pub struct Fingerprint {
    kept: Mutex<Kept>,
}

/// How a host asked of a path it read itself and names to the engine with the stamp it took
/// ([`Fingerprint::seen`]): as a read through the door asks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seen {
    /// About what it names, links followed: its kind, or its text.
    Follow,
    /// About the path itself, a link not followed.
    Unfollowed,
    /// For a folder's entries.
    Listed,
}

impl From<Seen> for How {
    fn from(seen: Seen) -> How {
        match seen {
            Seen::Follow => How::Follow,
            Seen::Unfollowed => How::Unfollowed,
            Seen::Listed => How::Listed,
        }
    }
}

impl Fingerprint {
    /// What a host's own read depended on, as the host saw it (bug 0832): each path as it asked it,
    /// with the stamp it took before it read it, or `None` where nothing was there, from a read that
    /// began at `started`. Judged as a read through the door is ([`Fingerprint::holds`]): each stamp
    /// against the disk as it is now, the racily-clean rule included, and never kept where the host
    /// stamped one path twice differently (`torn`, or two of `seen` disagreeing). Nothing the host did
    /// not stamp is in it, so a path it read is never taken as unchanged for want of a stamp.
    pub fn seen(
        started: SystemTime,
        torn: bool,
        seen: impl IntoIterator<Item = (PathBuf, Seen, Option<Stamp>)>,
    ) -> Fingerprint {
        let mut kept = Kept::since(started);
        kept.torn = torn;
        for (path, how, stamp) in seen {
            let asked = Asked {
                path,
                how: how.into(),
            };
            let stamp = stamp.map(|stamp| asked.seen(stamp));
            kept.stamped(&asked, stamp);
        }
        Fingerprint {
            kept: Mutex::new(kept),
        }
    }

    /// Whether the read still holds: every path it touched is as it was, or is still absent ([`Kept::check`]).
    pub fn holds(&self) -> bool {
        lock(&self.kept).check(SystemTime::now).is_some()
    }

    /// How many paths the read touched.
    pub fn len(&self) -> usize {
        lock(&self.kept).asked.len()
    }

    /// Whether the read touched no path.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// About what the fingerprint keeps, in bytes ([`Kept::bytes`]).
    pub fn bytes(&self) -> usize {
        lock(&self.kept).bytes()
    }
}

/// One read: its [`Recorder`]. Made only by [`Reading::new`], which a dialect's read modules may call
/// only where they say why (a read whose fingerprint is dropped is a read round the door). What a
/// dialect keeps for the read alone it keeps beside it.
pub struct Reading {
    recorder: Arc<Recorder>,
}

impl Reading {
    #[expect(
        clippy::new_without_default,
        reason = "`Default` would make a reading clippy cannot tell from any other call (bug 0716)"
    )]
    pub fn new() -> Reading {
        Reading {
            recorder: Arc::new(Recorder::new()),
        }
    }

    /// The door this read asks the disk through.
    pub fn door(&self) -> Door<'_> {
        Door(Through::Recorded(&self.recorder))
    }

    /// The read's recorder, for a file system a resolver owns ([`Door::recorded`]).
    pub fn recorder(&self) -> Arc<Recorder> {
        Arc::clone(&self.recorder)
    }

    /// Whether the read still holds ([`Fingerprint::holds`]), checked over what it asked without copying
    /// it: what a holder of a read that goes on asks once for each rule.
    pub fn holds(&self) -> bool {
        lock(&self.recorder.kept).check(SystemTime::now).is_some()
    }

    /// About what the read's record keeps, in bytes, as its [`Fingerprint::bytes`] would say, without
    /// copying it: for a holder that weighs a read as it grows.
    pub fn bytes(&self) -> usize {
        lock(&self.recorder.kept).bytes()
    }

    /// What the read depended on, as the disk was when each path was first asked. A read that goes
    /// on after its first answers (eess-py's, which resolves as rules ask) takes it again at each
    /// check, so every path asked since is in it.
    pub fn fingerprint(&self) -> Fingerprint {
        Fingerprint {
            kept: Mutex::new(lock(&self.recorder.kept).clone()),
        }
    }
}

/// The door outside any read: it records nothing. Denied to a dialect's read modules, where each use
/// says why it is outside one.
pub fn plain() -> Door<'static> {
    Door(Through::Plain)
}

/// How a read reaches the disk ([`Reading::door`], [`plain`]).
#[derive(Clone, Copy)]
pub struct Door<'a>(Through<'a>);

impl<'a> Door<'a> {
    /// The door of the read `recorder` records, for a file system that holds the recorder itself.
    pub fn recorded(recorder: &'a Recorder) -> Door<'a> {
        Door(Through::Recorded(recorder))
    }

    /// What `path` names is, links followed.
    pub fn kind(self, path: &Path) -> io::Result<Kind> {
        self.0.kind(path, How::Follow, std::fs::metadata(path))
    }

    /// What `path` itself is, a link not followed.
    pub fn own_kind(self, path: &Path) -> io::Result<Kind> {
        let meta = std::fs::symlink_metadata(path);
        self.0.kind(path, How::Unfollowed, meta)
    }

    /// `Path::is_file`.
    pub fn is_file(self, path: &Path) -> bool {
        self.kind(path).is_ok_and(|kind| kind == Kind::File)
    }

    /// `Path::is_dir`.
    pub fn is_dir(self, path: &Path) -> bool {
        self.kind(path).is_ok_and(|kind| kind == Kind::Folder)
    }

    /// `Path::exists`.
    pub fn exists(self, path: &Path) -> bool {
        self.kind(path).is_ok()
    }

    /// `std::fs::read`.
    pub fn read(self, path: &Path) -> io::Result<Vec<u8>> {
        let read = |path: &Path| std::fs::read(path);
        self.0.ask(path, How::Follow, Question::Bytes, read)
    }

    /// The first `bytes` of the file at `path`, or all of a shorter one: what says which program runs it, of a file that may be
    /// of any size (bug 0931).
    pub fn begins(self, path: &Path, bytes: u64) -> io::Result<Vec<u8>> {
        let read = |path: &Path| first(path, bytes);
        self.0.ask(path, How::Follow, Question::Begins(bytes), read)
    }

    /// `std::fs::read_to_string`: text that is not UTF-8 is an error.
    pub fn read_to_string(self, path: &Path) -> io::Result<String> {
        String::from_utf8(self.read(path)?).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "stream did not contain valid UTF-8",
            )
        })
    }

    /// `std::fs::read_link`.
    pub fn read_link(self, path: &Path) -> io::Result<PathBuf> {
        let read = |path: &Path| std::fs::read_link(path);
        self.0.ask(path, How::Unfollowed, Question::Target, read)
    }

    /// `realpath`: the stamp of what the path names, links followed. A link along it retargeted
    /// names another file, so another inode.
    pub fn canonicalize(self, path: &Path) -> io::Result<PathBuf> {
        let real = |path: &Path| std::fs::canonicalize(path);
        self.0.ask(path, How::Follow, Question::RealPath, real)
    }

    /// The entries of the folder at `path`, each by its path, those that cannot be read left out
    /// (as `read_dir(…).flatten()` leaves them). The folder's stamp is its list's: an entry added,
    /// removed or renamed moves its times.
    pub fn read_dir(self, path: &Path) -> io::Result<Vec<PathBuf>> {
        self.0.ask(path, How::Listed, Question::Paths, paths)
    }

    /// The folder at `path`'s entries with what each is itself, as the listing says it (`d_type`, a
    /// link not followed), recorded as the listing alone ([`Listing`]). An entry whose kind cannot be
    /// read is left out, as the marked walk has always left it (bug 0739).
    pub fn list(self, path: &Path) -> io::Result<Listing> {
        self.0.ask(path, How::Listed, Question::Entries, entries)
    }
}

/// [`Door::begins`].
fn first(path: &Path, bytes: u64) -> io::Result<Vec<u8>> {
    let mut first = Vec::new();
    std::fs::File::open(path)?
        .take(bytes)
        .read_to_end(&mut first)?;
    Ok(first)
}

/// [`Door::read_dir`].
fn paths(path: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = std::fs::read_dir(path)?.flatten();
    Ok(entries.map(|entry| entry.path()).collect())
}

/// [`Door::list`].
fn entries(path: &Path) -> io::Result<Listing> {
    let mut entries: Vec<(PathBuf, Kind)> = std::fs::read_dir(path)?
        .flatten()
        .filter_map(|entry| Some((entry.path(), kind_of(entry.file_type().ok()?))))
        .collect();
    entries.sort_by(|a, b| {
        let (a, b) = (a.0.file_name(), b.0.file_name());
        a.map(std::ffi::OsStr::as_encoded_bytes)
            .cmp(&b.map(std::ffi::OsStr::as_encoded_bytes))
    });
    // Whether the folder can be searched as well as read: a folder of mode `r--` lists its
    // entries, but `stat` of each fails, as Python's `_path_isfile` and `_path_isdir` then do (the
    // enforcement review of #396, its B1). Asked of one entry; a change of the folder's mode
    // moves its time of change, which the listing's stamp keeps.
    let searchable = entries.first().is_none_or(|(entry, _)| {
        std::fs::symlink_metadata(entry)
            .err()
            .is_none_or(|error| error.kind() != io::ErrorKind::PermissionDenied)
    });
    Ok(Listing::of(entries, searchable))
}

fn kind_of(file_type: std::fs::FileType) -> Kind {
    if file_type.is_symlink() {
        Kind::Link
    } else if file_type.is_dir() {
        Kind::Folder
    } else if file_type.is_file() {
        Kind::File
    } else {
        Kind::Other
    }
}

/// A folder's entries, each with what it is itself, in byte order of their names ([`Door::list`]).
///
/// What the listing says of an entry that is no link holds for as long as the listing's stamp does:
/// an entry changes what it is only by being removed and made again, which moves the folder's times
/// (spike 0786). So a reader that keeps a listing may answer an entry's kind from it, and ask the door
/// again only of a link, whose target the listing does not say ([`Listing::says`]). An entry absent
/// from it is absent while the stamp holds, as a probe of it would record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    entries: Vec<(PathBuf, Kind)>,
    by_name: HashMap<std::ffi::OsString, Kind>,
    /// Whether the folder can be searched: where it cannot, what each entry is (`d_type`) is no
    /// answer to whether it can be reached, which `stat` gives.
    searchable: bool,
}

/// What a [`Listing`] says of a name in its folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// No entry of that name.
    Absent,
    /// An entry that is no link: a file, a folder, or something else.
    Is(Kind),
    /// A link: what it leads to is the door's to say.
    Link,
    /// The listing cannot say; the door's `stat` must, as the file system answers it, so the answer
    /// does not depend on whether the folder was listed first. Either the folder can be listed but
    /// not searched, so no entry can be reached, though the listing names it; or no entry has that
    /// exact name, but one the name may name on a volume that folds case or normalises names (macOS's
    /// default): an entry of that name in another letter case, or a name that is not ASCII.
    Unsure,
}

impl Listing {
    fn of(entries: Vec<(PathBuf, Kind)>, searchable: bool) -> Listing {
        let by_name = entries
            .iter()
            .filter_map(|(path, kind)| Some((path.file_name()?.to_os_string(), *kind)))
            .collect();
        Listing {
            entries,
            by_name,
            searchable,
        }
    }

    /// The entries, each by its path and what it is itself, in byte order of their names.
    pub fn entries(&self) -> &[(PathBuf, Kind)] {
        &self.entries
    }

    /// What the listing says of the entry named `name`. Of a folder that can be listed but not
    /// searched, nothing: every name is [`Said::Unsure`], for only `stat` says whether it can be
    /// reached. A name absent from it is [`Said::Absent`] only
    /// where no volume could take it for an entry: an ASCII name that matches no entry in any letter
    /// case. Python's import system matches a module's name to a listing in its exact case
    /// (`FileFinder`, `PYTHONCASEOK` unset), which a dialect does with the entries themselves; a path
    /// probed by `stat` is the file system's to answer, and this says when only it can.
    pub fn says(&self, name: &std::ffi::OsStr) -> Said {
        if !self.searchable {
            return Said::Unsure;
        }
        match self.by_name.get(name) {
            Some(Kind::Link) => Said::Link,
            Some(kind) => Said::Is(*kind),
            None if !name.is_ascii() => Said::Unsure,
            None if self
                .by_name
                .keys()
                .any(|entry| entry.eq_ignore_ascii_case(name)) =>
            {
                Said::Unsure
            }
            None => Said::Absent,
        }
    }
}

#[cfg(unix)]
#[cfg(test)]
mod young;

#[cfg(test)]
mod tests {
    use super::*;

    fn settle() {
        std::thread::sleep(crate::stamp::RACY + std::time::Duration::from_millis(100));
    }

    /// Bug 0832: what a host saw is judged by the door's own rule. Its stamps hold while the disk is
    /// as it saw it; a file removed, one made where it saw none, a folder made where it saw none, a
    /// link retargeted and a listing changed each make it not hold; a stamp younger than two seconds
    /// when the host began never holds; nor does a path it stamped twice differently.
    #[test]
    fn what_a_host_saw_holds_by_the_doors_own_rule() {
        let dir = std::env::temp_dir().join(format!("eess-kernel-seen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("listed")).unwrap();
        std::fs::write(dir.join("a.cfg"), "a\n").unwrap();
        std::fs::write(dir.join("b.cfg"), "b\n").unwrap();
        std::fs::write(dir.join("gone.cfg"), "g\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("a.cfg", dir.join("link.cfg")).unwrap();
        settle();
        let paths = |dir: &Path| {
            let mut seen = vec![
                (dir.join("a.cfg"), Seen::Follow),
                (dir.join("gone.cfg"), Seen::Follow),
                (dir.join("absent.cfg"), Seen::Follow),
                (dir.join("src"), Seen::Follow),
                (dir.join("listed"), Seen::Listed),
            ];
            if cfg!(unix) {
                seen.push((dir.join("link.cfg"), Seen::Follow));
            }
            seen
        };
        let saw = |at: SystemTime| {
            Fingerprint::seen(
                at,
                false,
                paths(&dir).into_iter().map(|(path, how)| {
                    let stamp = if how == Seen::Unfollowed {
                        Stamp::read_unfollowed(&path)
                    } else {
                        Stamp::read(&path)
                    };
                    (path, how, stamp)
                }),
            )
        };
        let now = SystemTime::now();
        assert!(saw(now).holds(), "as the host saw it");
        type Change = fn(&Path);
        let mut changes: Vec<(&str, Change)> = vec![
            ("a file removed", |dir| {
                std::fs::remove_file(dir.join("gone.cfg")).unwrap()
            }),
            ("a file made where none was", |dir| {
                std::fs::write(dir.join("absent.cfg"), "x\n").unwrap()
            }),
            ("a folder made where none was", |dir| {
                std::fs::create_dir(dir.join("src")).unwrap()
            }),
            ("a listing changed", |dir| {
                std::fs::write(dir.join("listed/new.py"), "").unwrap()
            }),
        ];
        if cfg!(unix) {
            changes.push(("a link retargeted", |dir| {
                std::fs::remove_file(dir.join("link.cfg")).unwrap();
                #[cfg(unix)]
                std::os::unix::fs::symlink("b.cfg", dir.join("link.cfg")).unwrap();
            }));
        }
        for (what, change) in changes {
            settle();
            let before = saw(SystemTime::now());
            assert!(before.holds(), "{what}: before");
            change(&dir);
            assert!(!before.holds(), "{what}: told");
        }
        settle();
        let young_at = SystemTime::now();
        std::fs::write(dir.join("a.cfg"), "a again\n").unwrap();
        assert!(
            !saw(young_at).holds(),
            "a stamp younger than two seconds when the host began"
        );
        settle();
        let at = SystemTime::now();
        let file = dir.join("a.cfg");
        let stamp = Stamp::read(&file);
        let mut other = stamp.clone();
        if let Some(other) = other.as_mut() {
            other.len += 1;
        }
        assert!(
            Fingerprint::seen(at, false, [(file.clone(), Seen::Follow, stamp.clone())]).holds()
        );
        assert!(
            !Fingerprint::seen(at, true, [(file.clone(), Seen::Follow, stamp.clone())]).holds(),
            "torn"
        );
        assert!(
            !Fingerprint::seen(
                at,
                false,
                [
                    (file.clone(), Seen::Follow, stamp),
                    (file, Seen::Follow, other)
                ]
            )
            .holds(),
            "stamped twice differently"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Bugs 0716 and 0717, as eess-ts's `disk.rs` proves them through its own door: a fingerprint
    /// holds while every path its read touched is as it was; an absent path is part of it, its folder
    /// not; a listed folder is, by its entries; a read of a path changed within two seconds holds while
    /// that is as it was (plan 1102); the door outside any read records nothing.
    #[test]
    fn a_fingerprint_holds_while_every_path_its_read_touched_is_as_it_was() {
        let dir = std::env::temp_dir().join(format!("eess-kernel-door-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("listed")).unwrap();
        let file = dir.join("a.py");
        std::fs::write(&file, "a = 1\n").unwrap();
        let fresh = Reading::new();
        assert!(fresh.door().read_to_string(&file).is_ok());
        let fresh = fresh.fingerprint();
        assert!(fresh.holds(), "written just before the read, and as it was");
        std::fs::write(&file, "a = 1 # and more\n").unwrap();
        assert!(!fresh.holds(), "written again");
        std::fs::write(&file, "a = 1\n").unwrap();
        settle();
        let probed = Reading::new();
        assert!(!probed.door().is_file(&dir.join("b.py")));
        assert_eq!(probed.fingerprint().len(), 1, "the absent path alone");
        let listed = Reading::new();
        assert!(
            listed
                .door()
                .read_dir(&dir.join("listed"))
                .unwrap()
                .is_empty()
        );
        let read = Reading::new();
        assert_eq!(read.door().read(&file).unwrap(), b"a = 1\n");
        let (absent, list, text) = (
            probed.fingerprint(),
            listed.fingerprint(),
            read.fingerprint(),
        );
        assert!(absent.holds() && list.holds() && text.holds());
        std::fs::write(dir.join("b.py"), "b = 2\n").unwrap();
        assert!(!absent.holds(), "a path found absent now exists");
        std::fs::write(dir.join("listed/c.py"), "").unwrap();
        assert!(!list.holds(), "an entry added to a listed folder");
        std::fs::write(&file, "a = 2\n").unwrap();
        assert!(!text.holds(), "a file read was written");
        let outside = plain();
        assert!(outside.exists(&file));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Spike 0786: a listing says what each entry is, a link as a link; and each change that alters
    /// what it says moves the folder's stamp, so a read that listed the folder no longer holds: an
    /// entry made, an entry removed, a file made a folder in its place. What a link leads to, changed,
    /// is told by the stamp of what the reader asked of the door through it; the listing is unchanged. A file's text edited alters
    /// nothing the listing says, and the listing still holds.
    #[cfg(unix)]
    #[test]
    fn a_listing_says_what_each_entry_is_while_its_stamp_holds() {
        use std::ffi::OsStr;
        let dir = std::env::temp_dir().join(format!("eess-kernel-listing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("in/pkg")).unwrap();
        std::fs::create_dir_all(dir.join("one")).unwrap();
        std::fs::write(dir.join("in/m.py"), "m = 1\n").unwrap();
        std::fs::write(dir.join("in/gone.py"), "").unwrap();
        std::fs::write(dir.join("in/swap"), "").unwrap();
        std::os::unix::fs::symlink(dir.join("one"), dir.join("in/link")).unwrap();
        settle();
        let listed = |read: &Reading| read.door().list(&dir.join("in")).unwrap();
        let read = Reading::new();
        let listing = listed(&read);
        let names: Vec<_> = listing
            .entries()
            .iter()
            .map(|(p, k)| (p.file_name().unwrap().to_owned(), *k))
            .collect();
        assert_eq!(
            names,
            vec![
                ("gone.py".into(), Kind::File),
                ("link".into(), Kind::Link),
                ("m.py".into(), Kind::File),
                ("pkg".into(), Kind::Folder),
                ("swap".into(), Kind::File),
            ]
        );
        assert_eq!(listing.says(OsStr::new("pkg")), Said::Is(Kind::Folder));
        assert_eq!(listing.says(OsStr::new("link")), Said::Link);
        assert_eq!(listing.says(OsStr::new("absent.py")), Said::Absent);
        assert_eq!(read.fingerprint().len(), 1, "the listing alone is recorded");
        let holds = |change: &dyn Fn()| {
            let read = Reading::new();
            let before = listed(&read);
            // What a reader asks of a link: what it leads to.
            assert!(read.door().is_dir(&dir.join("in/link")));
            let fingerprint = read.fingerprint();
            change();
            let held = fingerprint.holds();
            settle();
            (held, before != listed(&Reading::new()))
        };
        assert_eq!(
            holds(&|| std::fs::write(dir.join("in/m.py"), "m = 2\n").unwrap()),
            (true, false),
            "a text edited"
        );
        assert_eq!(
            holds(&|| std::fs::write(dir.join("in/new.py"), "").unwrap()),
            (false, true),
            "an entry made"
        );
        assert_eq!(
            holds(&|| std::fs::remove_file(dir.join("in/gone.py")).unwrap()),
            (false, true),
            "an entry removed"
        );
        let swap = || {
            std::fs::remove_file(dir.join("in/swap")).unwrap();
            std::fs::create_dir(dir.join("in/swap")).unwrap();
        };
        assert_eq!(
            holds(&swap),
            (false, true),
            "a file made a folder in its place"
        );
        // The link stays as it is; what it leads to is made a file. The listing says the same.
        let retarget = || {
            std::fs::remove_dir(dir.join("one")).unwrap();
            std::fs::write(dir.join("one"), "").unwrap();
        };
        assert_eq!(
            holds(&retarget),
            (false, false),
            "what a link leads to, changed"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The architecture review of #396, its F4: a name absent from a listing only by its letter case,
    /// or one not ASCII, is not said absent: on a volume that folds case (macOS's default) `stat` finds
    /// it, so the listing leaves it to the door, and the answer is the same whether or not the folder
    /// was listed first. A name no entry matches in any case is absent.
    #[test]
    fn a_name_only_its_case_tells_from_an_entry_is_left_to_the_door() {
        let dir = std::env::temp_dir().join(format!("eess-kernel-case-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pkg")).unwrap();
        std::fs::write(dir.join("mod.py"), "").unwrap();
        let listing = Reading::new().door().list(&dir).unwrap();
        use std::ffi::OsStr;
        assert_eq!(listing.says(OsStr::new("pkg")), Said::Is(Kind::Folder));
        assert_eq!(listing.says(OsStr::new("PKG")), Said::Unsure);
        assert_eq!(listing.says(OsStr::new("Mod.py")), Said::Unsure);
        assert_eq!(
            listing.says(OsStr::new("m\u{f6}d.py")),
            Said::Unsure,
            "not ASCII"
        );
        assert_eq!(listing.says(OsStr::new("other.py")), Said::Absent);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The enforcement review of #396, its B1: a folder of mode `r--` lists its entries, each with
    /// what it is, but none can be reached (`stat` fails, as Python's own probes then do): its
    /// listing says nothing of them, and leaves each to the door. Run as root, `stat` succeeds there,
    /// so the test cannot make the case: it fails rather than pass without having seen it.
    #[cfg(unix)]
    #[test]
    fn a_folder_listed_but_not_searched_says_nothing_of_its_entries() {
        use std::ffi::OsStr;
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("eess-kernel-search-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("lib/y.py"), "").unwrap();
        let mode =
            |m| std::fs::set_permissions(dir.join("lib"), std::fs::Permissions::from_mode(m));
        mode(0o444).unwrap();
        let reachable_anyway = std::fs::metadata(dir.join("lib/y.py")).is_ok();
        let listing = Reading::new().door().list(&dir.join("lib"));
        mode(0o755).unwrap();
        let open = Reading::new().door().list(&dir.join("lib")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(
            !reachable_anyway,
            "an entry of a folder of mode r-- can be stat'd here (root?)"
        );
        let listing = listing.unwrap();
        assert_eq!(listing.entries().len(), 1, "it lists its entries");
        assert_eq!(listing.says(OsStr::new("y.py")), Said::Unsure);
        assert_eq!(open.says(OsStr::new("y.py")), Said::Is(Kind::File));
    }

    /// Every way a read asks the disk is recorded, through its own door or one made of its recorder
    /// (eess-ts's file system holds the recorder): a link asked of itself and followed, its target,
    /// a folder's entries, a file's text, one not UTF-8 an error. Each change of what was asked makes the
    /// record no longer hold; the record weighs what it holds.
    #[cfg(unix)]
    #[test]
    fn every_way_a_read_asks_is_recorded_and_held_to_the_disk() {
        let dir = std::env::temp_dir().join(format!("eess-kernel-ways-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("folder")).unwrap();
        std::fs::write(dir.join("text.py"), "t = 1\n").unwrap();
        std::fs::write(dir.join("latin.py"), b"\xe9\n").unwrap();
        std::fs::write(dir.join("begins"), "#!/bin/sh\n").unwrap();
        std::os::unix::fs::symlink(dir.join("text.py"), dir.join("link.py")).unwrap();
        settle();
        let read = Reading::new();
        assert!(read.fingerprint().is_empty() && read.holds());
        let door = read.door();
        assert!(door.own_kind(&dir.join("link.py")).unwrap() == Kind::Link);
        assert_eq!(
            door.read_link(&dir.join("link.py")).unwrap(),
            dir.join("text.py")
        );
        assert_eq!(door.read_dir(&dir.join("folder")).unwrap().len(), 0);
        assert!(
            door.read_to_string(&dir.join("latin.py")).is_err(),
            "not UTF-8"
        );
        let begins = |bytes| door.begins(&dir.join("begins"), bytes).unwrap();
        assert_eq!(
            (&*begins(4), &*begins(400)),
            (&b"#!/b"[..], &b"#!/bin/sh\n"[..])
        );
        let recorder = read.recorder();
        let held = Door::recorded(&recorder);
        assert!(held.exists(&dir.join("text.py")) && held.is_file(&dir.join("text.py")));
        assert!(held.is_dir(&dir.join("folder")));
        let fingerprint = read.fingerprint();
        assert_eq!(
            fingerprint.len(),
            6,
            "the link itself, the folder listed and asked what it is, latin.py, begins, text.py"
        );
        assert_eq!(fingerprint.bytes(), read.bytes());
        assert!(fingerprint.holds() && read.holds());
        std::fs::remove_file(dir.join("link.py")).unwrap();
        std::os::unix::fs::symlink(dir.join("latin.py"), dir.join("link.py")).unwrap();
        assert!(
            !fingerprint.holds() && !read.holds(),
            "the link asked of itself changed"
        );
        assert!(
            plain().read(&dir.join("text.py")).is_ok(),
            "the door outside any read"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
