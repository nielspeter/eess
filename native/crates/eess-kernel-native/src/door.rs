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
//! No disk cache outlives one read (spike 0714 finding 3): what a dialect keeps of a read's answers it
//! keeps beside the [`Reading`], for as long as it keeps the read.
use std::collections::HashMap;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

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

    /// Whether the stamp's times are part of what the read depended on.
    fn timed(&self, stamp: &Stamp) -> bool {
        self.how == How::Listed || stamp.kind != Kind::Folder
    }
}

/// Every path one read touched, as it asked it, with its stamp when it was first asked, or its
/// absence (bug 0716). A path is stamped before it is read, so a change while it is read leaves the
/// stamp older than the text, never the other way round; a path two parts of the read stamped
/// differently leaves the read never kept.
pub struct Recorder {
    /// When the read began: a stamp that changed less than [`crate::stamp::RACY`] before is not
    /// trusted ([`Fingerprint`]).
    started: SystemTime,
    asked: Mutex<HashMap<Asked, Option<Stamp>>>,
    /// Whether two parts of the read stamped one path differently (it changed while it was read):
    /// the read is then never kept.
    torn: AtomicBool,
}

impl Recorder {
    /// A recorder of a read beginning now. Private: a recorder comes only with its [`Reading`]
    /// ([`Reading::recorder`]), so a door that records cannot be made of one whose record is dropped,
    /// a way round the lint that denies [`Reading::new`] (the architecture review of #396, its F2).
    fn new() -> Recorder {
        Recorder {
            started: SystemTime::now(),
            asked: Mutex::default(),
            torn: AtomicBool::new(false),
        }
    }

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
            self.torn.store(true, Ordering::Relaxed);
        }
    }
}

/// How a call reaches the disk: recorded for a read, or not.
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
}

/// What one read depended on (bug 0716): every path it touched, each with its stamp then or its
/// absence, every folder it listed among them. The read holds while each is as it was.
#[derive(Debug)]
pub struct Fingerprint {
    asked: Vec<(Asked, Option<Stamp>)>,
    /// Whether every stamp changed at least [`crate::stamp::RACY`] before the read began: a read of a
    /// path changed within a coarse clock's grain is never trusted, and the next one reads again
    /// (git's "racily clean" entries, bug 0712's rule).
    settled: bool,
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
        let mut torn = torn;
        let mut kept: HashMap<Asked, Option<Stamp>> = HashMap::new();
        for (path, how, stamp) in seen {
            let asked = Asked {
                path,
                how: how.into(),
            };
            let stamp = stamp.map(|stamp| asked.seen(stamp));
            match kept.get(&asked) {
                Some(first) => torn |= *first != stamp,
                None => {
                    kept.insert(asked, stamp);
                }
            }
        }
        Fingerprint {
            settled: settled(&kept, started, torn),
            asked: kept.into_iter().collect(),
        }
    }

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
        weight_of(self.asked.iter().map(|(asked, _)| asked))
    }
}

/// About what a record of the paths `asked` keeps, in bytes: each path's text and its stamp.
fn weight_of<'a>(asked: impl Iterator<Item = &'a Asked>) -> usize {
    asked
        .map(|asked| asked.path.as_os_str().len() + std::mem::size_of::<(Asked, Option<Stamp>)>())
        .sum::<usize>()
        + std::mem::size_of::<Fingerprint>()
}

/// Whether every stamp of `kept` whose times the read depended on changed at least
/// [`crate::stamp::RACY`] before the read began at `started`, and no two parts of it stamped one path
/// differently (`torn`).
fn settled(kept: &HashMap<Asked, Option<Stamp>>, started: SystemTime, torn: bool) -> bool {
    !torn
        && kept.iter().all(|(asked, stamp)| {
            stamp
                .as_ref()
                .is_none_or(|stamp| !asked.timed(stamp) || stamp.settled(started))
        })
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
        let kept = self
            .recorder
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let torn = self.recorder.torn.load(Ordering::Relaxed);
        settled(&kept, self.recorder.started, torn)
            && kept.iter().all(|(asked, was)| asked.stamp() == *was)
    }

    /// About what the read's record keeps, in bytes, as its [`Fingerprint::bytes`] would say, without
    /// copying it: for a holder that weighs a read as it grows.
    pub fn bytes(&self) -> usize {
        let kept = self
            .recorder
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        weight_of(kept.keys())
    }

    /// What the read depended on, as the disk was when each path was first asked. A read that goes
    /// on after its first answers (eess-py's, which resolves as rules ask) takes it again at each
    /// check, so every path asked since is in it.
    pub fn fingerprint(&self) -> Fingerprint {
        let kept = self
            .recorder
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let torn = self.recorder.torn.load(Ordering::Relaxed);
        Fingerprint {
            settled: settled(&kept, self.recorder.started, torn),
            asked: kept
                .iter()
                .map(|(asked, stamp)| (asked.clone(), stamp.clone()))
                .collect(),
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

    /// `std::fs::metadata`: links followed.
    pub fn metadata(self, path: &Path) -> io::Result<std::fs::Metadata> {
        self.0.answered(path, How::Follow, std::fs::metadata(path))
    }

    /// `std::fs::symlink_metadata`: the path itself.
    pub fn symlink_metadata(self, path: &Path) -> io::Result<std::fs::Metadata> {
        self.0
            .answered(path, How::Unfollowed, std::fs::symlink_metadata(path))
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

    /// `std::fs::read`.
    pub fn read(self, path: &Path) -> io::Result<Vec<u8>> {
        self.0.stamp(path, How::Follow);
        std::fs::read(path)
    }

    /// The first `bytes` of the file at `path`, or all of a shorter one: what says which program runs it, of a file that may be
    /// of any size (bug 0931).
    pub fn begins(self, path: &Path, bytes: u64) -> io::Result<Vec<u8>> {
        self.0.stamp(path, How::Follow);
        let mut begins = Vec::new();
        std::fs::File::open(path)?
            .take(bytes)
            .read_to_end(&mut begins)?;
        Ok(begins)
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
        self.0.stamp(path, How::Unfollowed);
        std::fs::read_link(path)
    }

    /// `realpath`: the stamp of what the path names, links followed. A link along it retargeted
    /// names another file, so another inode.
    pub fn canonicalize(self, path: &Path) -> io::Result<PathBuf> {
        self.0.stamp(path, How::Follow);
        std::fs::canonicalize(path)
    }

    /// The entries of the folder at `path`, each by its path, those that cannot be read left out
    /// (as `read_dir(…).flatten()` leaves them). The folder's stamp is its list's: an entry added,
    /// removed or renamed moves its times.
    pub fn read_dir(self, path: &Path) -> io::Result<Vec<PathBuf>> {
        self.0.stamp(path, How::Listed);
        Ok(std::fs::read_dir(path)?
            .flatten()
            .map(|entry| entry.path())
            .collect())
    }

    /// The folder at `path`'s entries with what each is itself, as the listing says it (`d_type`, a
    /// link not followed), recorded as the listing alone ([`Listing`]). An entry whose kind cannot be
    /// read is left out, as the marked walk has always left it (bug 0739).
    pub fn list(self, path: &Path) -> io::Result<Listing> {
        self.0.stamp(path, How::Listed);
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
    /// not; a listed folder is, by its entries; a read of a path changed within two seconds never
    /// holds; the door outside any read records nothing.
    #[test]
    fn a_fingerprint_holds_while_every_path_its_read_touched_is_as_it_was() {
        let dir = std::env::temp_dir().join(format!("eess-kernel-door-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("listed")).unwrap();
        let file = dir.join("a.py");
        std::fs::write(&file, "a = 1\n").unwrap();
        let fresh = Reading::new();
        assert!(fresh.door().read_to_string(&file).is_ok());
        assert!(!fresh.fingerprint().holds(), "written just before the read");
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
        assert!(
            door.symlink_metadata(&dir.join("link.py"))
                .unwrap()
                .file_type()
                .is_symlink()
        );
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
