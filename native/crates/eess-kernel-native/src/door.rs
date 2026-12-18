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
use std::io;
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

impl Default for Recorder {
    fn default() -> Recorder {
        Recorder {
            started: SystemTime::now(),
            asked: Mutex::default(),
            torn: AtomicBool::new(false),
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
            recorder: Arc::default(),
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

    /// What the read depended on, as the disk was when each path was first asked. A read that goes
    /// on after its first answers (eess-py's, which resolves as rules ask) takes it again at each
    /// check, so every path asked since is in it.
    pub fn fingerprint(&self) -> Fingerprint {
        let kept = self
            .recorder
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let started = self.recorder.started;
        Fingerprint {
            settled: !self.recorder.torn.load(Ordering::Relaxed)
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle() {
        std::thread::sleep(crate::stamp::RACY + std::time::Duration::from_millis(100));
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
}
