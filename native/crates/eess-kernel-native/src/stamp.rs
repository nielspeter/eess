//! A path's stamp: what tells that a file changed without reading it, as git's index stamps a file
//! (bugs 0712 and 0717). One stamp for the family: eess-md keeps a file outside its corpus by it, and
//! eess-ts a project's read.
//!
//! A path is the same while its kind, its length, its time of modification, its time of change (which
//! no caller can set back: a write, a `chmod`, a rename each move it), its inode and its device are.
//! Off Unix there is no time of change, inode or device: the kind, the length and the time of
//! modification alone. A stamp read less than [`RACY`] after the later of its two times is not
//! [`Stamp::settled`]: a second change within a coarse clock's grain would leave it as it was (git's
//! "racily clean" entries).
use std::path::Path;
use std::time::{Duration, SystemTime};

/// What the path names, as `stat` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Folder,
    /// A link, where the path was asked of itself (`lstat`).
    Link,
    Other,
}

/// A path's stamp ([`Stamp::of`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub kind: Kind,
    pub len: u64,
    /// The time of modification, where the file system keeps one.
    pub modified: Option<SystemTime>,
    /// The time of change: seconds and nanoseconds (`(0, 0)` off Unix).
    pub changed: (i64, i64),
    pub inode: u64,
    pub device: u64,
}

/// How recently a path may have changed and its stamp still be trusted: a change within the clock's
/// grain of the time it was stamped would leave the stamp as it was; 2 s is the coarsest grain a file
/// system in use keeps (FAT).
pub const RACY: Duration = Duration::from_secs(2);

impl Stamp {
    /// The stamp of `meta`, as `std::fs::metadata` or `symlink_metadata` read it.
    pub fn of(meta: &std::fs::Metadata) -> Stamp {
        let file_type = meta.file_type();
        let kind = if file_type.is_symlink() {
            Kind::Link
        } else if file_type.is_dir() {
            Kind::Folder
        } else if file_type.is_file() {
            Kind::File
        } else {
            Kind::Other
        };
        #[cfg(unix)]
        let (changed, inode, device) = {
            use std::os::unix::fs::MetadataExt;
            ((meta.ctime(), meta.ctime_nsec()), meta.ino(), meta.dev())
        };
        #[cfg(not(unix))]
        let (changed, inode, device) = ((0, 0), 0, 0);
        Stamp {
            kind,
            len: meta.len(),
            modified: meta.modified().ok(),
            changed,
            inode,
            device,
        }
    }

    /// The stamp of what `path` names, links followed; `None` where nothing can be stat'd there.
    pub fn read(path: &Path) -> Option<Stamp> {
        std::fs::metadata(path).ok().map(|meta| Stamp::of(&meta))
    }

    /// The stamp of `path` itself, a link not followed; `None` where nothing is there.
    pub fn read_unfollowed(path: &Path) -> Option<Stamp> {
        std::fs::symlink_metadata(path)
            .ok()
            .map(|meta| Stamp::of(&meta))
    }

    /// The later of its time of modification and its time of change; `None` where it has no time
    /// of modification.
    pub fn latest(&self) -> Option<SystemTime> {
        let modified = self.modified?;
        let changed = u64::try_from(self.changed.0).ok().and_then(|secs| {
            let nanos = u32::try_from(self.changed.1).unwrap_or(0);
            std::time::UNIX_EPOCH.checked_add(Duration::new(secs, nanos))
        });
        Some(changed.map_or(modified, |at| at.max(modified)))
    }

    /// Whether the stamp, read at `at`, may be trusted: the path changed at least [`RACY`] before.
    /// A stamp with no time of modification, or one that changed after `at`, never is.
    pub fn settled(&self, at: SystemTime) -> bool {
        self.latest()
            .and_then(|latest| at.duration_since(latest).ok())
            .is_some_and(|age| age >= RACY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bugs 0712 and 0717: a file modified or changed less than two seconds ago is not settled; its
    /// time of change counts even when its time of modification is set far back. A folder and a link
    /// are told from a file. (A time of modification put back exactly is told by the time of change:
    /// eess-ts's `disk.rs` and `loading.rs` tests.)
    #[test]
    fn a_stamp_changed_less_than_two_seconds_ago_is_not_settled() {
        let dir = std::env::temp_dir().join(format!("eess-kernel-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("y.md");
        std::fs::write(&file, "# Y\n").unwrap();
        let stamp = Stamp::read(&file).unwrap();
        assert_eq!(stamp.kind, Kind::File);
        assert_eq!(stamp.len, 4);
        assert!(!stamp.settled(SystemTime::now()), "just written");
        assert!(stamp.settled(SystemTime::now() + RACY + Duration::from_millis(10)));
        let old = std::time::UNIX_EPOCH + Duration::from_secs(946_684_800);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(old)
            .unwrap();
        let back = Stamp::read(&file).unwrap();
        assert!(
            !back.settled(SystemTime::now()),
            "modified long ago, changed just now"
        );
        assert_ne!(back, stamp, "the time of modification moved");
        assert_eq!(Stamp::read(&dir).unwrap().kind, Kind::Folder);
        assert_eq!(Stamp::read(&dir.join("missing.md")), None, "missing");
        #[cfg(unix)]
        {
            let link = dir.join("l.md");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            assert_eq!(Stamp::read_unfollowed(&link).unwrap().kind, Kind::Link);
            assert_eq!(Stamp::read(&link), Stamp::read(&file));
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
