//! `file-walk.ts`: every file under a directory, as paths relative to a root.

use crate::budget::Budget;
use crate::door::Listing;
use crate::stamp::Kind;

/// `walkFiles(dir, root, ignoreDirs)` run in the working directory `cwd`: a relative `dir` or `root`
/// is read from there, as Node reads one from `process.cwd()` (an empty `cwd` reads them as given,
/// for a walk whose `dir` and `root` are one directory, whose paths are then the same from any
/// working directory). A directory's entries are taken in
/// byte order, which is the order Node lists them in; a directory that cannot be read is passed
/// over. A symbolic link is neither a directory nor a file to `Dirent`, so it is not followed and
/// not listed.
///
/// An empty `dir` names no folder: nothing is listed, as Node's `readdirSync('')` reads none, never
/// the working directory (finding 5993). A caller that takes the folder from its user refuses an
/// empty one by name before it walks ([`empty_folder_refusal`]). A folder whose name is not UTF-8 is
/// entered by its own bytes, where stock read its name decoded, a path that is not there: an
/// intended difference (finding 5993, the owner's decision in finding 6075).
pub fn walk_files(
    cwd: &str,
    dir: &str,
    root: &str,
    ignore_dirs: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    let mut acc = Vec::new();
    if dir.is_empty() {
        return acc;
    }
    walk_into(
        cwd,
        std::path::Path::new(dir),
        std::path::Path::new(root),
        ignore_dirs,
        &mut acc,
    );
    acc
}

fn walk_into(
    cwd: &str,
    dir: &std::path::Path,
    root: &std::path::Path,
    ignore_dirs: &dyn Fn(&str) -> bool,
    acc: &mut Vec<String>,
) {
    let Ok(entries) = std::fs::read_dir(std::path::Path::new(cwd).join(dir)) else {
        return;
    };
    let listed = listed_sorted(entries);
    for (name, kind) in listed {
        let path = dir.join(&name);
        if kind.is_dir() {
            if !ignore_dirs(&name.to_string_lossy()) {
                walk_into(cwd, &path, root, ignore_dirs, acc);
            }
        } else if kind.is_file() {
            let absolute = path.to_string_lossy();
            acc.push(crate::paths::relative(
                cwd,
                &root.to_string_lossy(),
                &absolute,
            ));
        }
    }
}

/// Why `what` (a folder a user named, to be walked) is refused, if it is empty: an empty text names
/// no folder, and walking it would read either nothing or, joined to the working directory, all of
/// it (finding 5993).
pub fn empty_folder_refusal(what: &str, dir: &str) -> Option<String> {
    dir.is_empty().then(|| {
        format!(
            "{what} is an empty text, which names no folder: give the folder, or leave it out for the working directory"
        )
    })
}

/// What a marked walk did not walk, and why (spike 0695, point 3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotWalked {
    /// A folder the caller's decision left out, with its reason.
    LeftOut(String),
    /// A folder that could not be read, with the error.
    Unreadable(String),
    /// A symbolic link to a folder: not followed, so a link never makes a cycle.
    FolderLink,
    /// A symbolic link to nothing that can be read.
    BrokenLink,
}

/// What [`walk_marked`] found: the files, and each path it did not walk with why, all relative to
/// the walk's root, in the walk's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Walked {
    pub files: Vec<String>,
    pub not_walked: Vec<(String, NotWalked)>,
    /// Whether the walk gave up past its budget: then `files` and `not_walked` are what it read
    /// before it did, and not all there is. Not for a caller to read: [`walk_marked_within`] hands on
    /// no walk that gave up, so a part of a folder is never taken for the folder.
    gave_up: bool,
}

/// How a marked walk decides on a folder: given its path as read and its path from the root, the
/// reason to leave it out, or `None` to walk it.
pub type LeaveOut<'a> = dyn Fn(&std::path::Path, &str) -> Option<String> + 'a;

/// What a marked walk asks of the disk ([`walk_marked`]): a folder's listing, and what a link leads
/// to. The kernel's door answers it ([`crate::door::Door`]); a dialect's read that keeps its listings
/// answers it from them, so a folder its walk and its resolver both read is listed once (spike 0786).
pub trait Lister {
    /// The folder at `dir`'s entries with what each is itself, or why it cannot be listed.
    fn list(&self, dir: &std::path::Path) -> Result<std::sync::Arc<Listing>, String>;
    /// What `path` is, links followed; `None` where nothing can be stat'd there.
    fn followed(&self, path: &std::path::Path) -> Option<Kind>;
}

impl Lister for crate::door::Door<'_> {
    fn list(&self, dir: &std::path::Path) -> Result<std::sync::Arc<Listing>, String> {
        (*self)
            .list(dir)
            .map(std::sync::Arc::new)
            .map_err(|error| error.to_string())
    }

    fn followed(&self, path: &std::path::Path) -> Option<Kind> {
        let meta = (*self).metadata(path).ok()?;
        Some(crate::stamp::Stamp::of(&meta).kind)
    }
}

/// Every file under `dir`, read from `cwd`, relative to `root`, in [`walk_files`]' order, for a
/// dialect that must say what it did not read (spike 0695, point 3): a folder is left out only by
/// `leave_out`, which sees the folder's path, so it can decide by what the folder holds rather than
/// by its name; a folder left out, a folder that cannot be read, a symbolic link to a folder (not
/// followed) and a link to nothing are each reported in `not_walked`, never passed over. A symbolic
/// link to a file is followed and listed, as the file it names is read through it. Every folder is
/// listed, and every link followed, through `lister` (spike 0786): a read's door, or the plain one.
pub fn walk_marked(
    lister: &dyn Lister,
    cwd: &str,
    dir: &str,
    root: &str,
    leave_out: &LeaveOut<'_>,
) -> Walked {
    walk_of(lister, (cwd, dir, root), leave_out, None)
}

/// [`walk_marked`] within `budget` (plan 0686, task 107): each folder's entries are spent from it
/// as the folder is listed, under the name of the top-level folder of `root` they lie in (`.` for the
/// root's own), as eess-ts's disk walk counts its own, and a walk that spends more than the budget
/// holds stops there. `None`: it gave up, and what it had read is not handed on, for a part of a
/// folder is no answer to what the folder holds (ADR-016: a walk that ran out limits what is known,
/// and says so). What ran out is the budget's to say ([`Budget::exhausted`]); one budget may be
/// spent by several walks.
pub fn walk_marked_within(
    lister: &dyn Lister,
    cwd: &str,
    dir: &str,
    root: &str,
    leave_out: &LeaveOut<'_>,
    budget: &mut Budget,
) -> Option<Walked> {
    let walked = walk_of(lister, (cwd, dir, root), leave_out, Some(budget));
    (!walked.gave_up).then_some(walked)
}

fn walk_of(
    lister: &dyn Lister,
    (cwd, dir, root): (&str, &str, &str),
    leave_out: &LeaveOut<'_>,
    budget: Option<&mut Budget>,
) -> Walked {
    let mut walked = Walked::default();
    if !dir.is_empty() {
        let at = Walk {
            lister,
            cwd,
            root,
            leave_out,
            budget: budget.map(std::cell::RefCell::new),
        };
        at.folder(std::path::Path::new(dir), &mut walked);
    }
    walked
}

/// One marked walk's fixed parts, and the budget it spends, where it has one.
struct Walk<'w> {
    lister: &'w dyn Lister,
    cwd: &'w str,
    root: &'w str,
    leave_out: &'w LeaveOut<'w>,
    budget: Option<std::cell::RefCell<&'w mut Budget>>,
}

impl Walk<'_> {
    fn folder(&self, dir: &std::path::Path, walked: &mut Walked) {
        let from_root = |path: &std::path::Path| {
            crate::paths::relative(self.cwd, self.root, &path.to_string_lossy())
        };
        let read = std::path::Path::new(self.cwd).join(dir);
        let listing = match self.lister.list(&read) {
            Ok(listing) => listing,
            Err(error) => {
                walked
                    .not_walked
                    .push((from_root(dir), NotWalked::Unreadable(error)));
                return;
            }
        };
        if let Some(budget) = &self.budget {
            // Counted by the top-level folder of the root, as eess-ts's walk names what consumed it.
            let relative = from_root(dir);
            let top = relative.split('/').next().filter(|top| !top.is_empty());
            let entries = i64::try_from(listing.entries().len()).unwrap_or(i64::MAX);
            if !budget.borrow_mut().spend(top.unwrap_or("."), entries) {
                walked.gave_up = true;
                return;
            }
        }
        for (entry, kind) in listing.entries() {
            if walked.gave_up {
                return;
            }
            let Some(name) = entry.file_name() else {
                continue;
            };
            let path = dir.join(name);
            match kind {
                Kind::Link => {
                    match self
                        .lister
                        .followed(&std::path::Path::new(self.cwd).join(&path))
                    {
                        Some(Kind::Folder) => walked
                            .not_walked
                            .push((from_root(&path), NotWalked::FolderLink)),
                        Some(Kind::File) => walked.files.push(from_root(&path)),
                        _ => walked
                            .not_walked
                            .push((from_root(&path), NotWalked::BrokenLink)),
                    }
                }
                Kind::Folder => {
                    let relative = from_root(&path);
                    let folder = std::path::Path::new(self.cwd).join(&path);
                    match (self.leave_out)(&folder, &relative) {
                        Some(reason) => walked
                            .not_walked
                            .push((relative, NotWalked::LeftOut(reason))),
                        None => self.folder(&path, walked),
                    }
                }
                Kind::File => walked.files.push(from_root(&path)),
                Kind::Other => {}
            }
        }
    }
}

/// A folder's entries that report their kind, by name in byte order: every walk lists a folder so.
fn listed_sorted(entries: std::fs::ReadDir) -> Vec<(std::ffi::OsString, std::fs::FileType)> {
    let mut listed: Vec<(std::ffi::OsString, std::fs::FileType)> = entries
        .flatten()
        .filter_map(|e| Some((e.file_name(), e.file_type().ok()?)))
        .collect();
    listed.sort_by(|a, b| a.0.as_encoded_bytes().cmp(b.0.as_encoded_bytes()));
    listed
}

#[cfg(test)]
mod tests {
    /// A marked walk leaves a folder out only by its caller's decision, which sees the folder's
    /// path, and reports what it did not walk: the folder left out with its reason, a link to a
    /// folder (not followed), a link to nothing; a link to a file is followed and listed.
    #[cfg(unix)]
    #[test]
    fn a_marked_walk_reports_what_it_did_not_walk() {
        let dir = std::env::temp_dir().join(format!("eess-walk-marked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for folder in ["pkg", "venv", "real"] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        std::fs::write(dir.join("pkg/a.py"), "").unwrap();
        std::fs::write(dir.join("venv/pyvenv.cfg"), "").unwrap();
        std::fs::write(dir.join("venv/b.py"), "").unwrap();
        std::fs::write(dir.join("real/c.py"), "").unwrap();
        std::os::unix::fs::symlink(dir.join("real"), dir.join("folder_link")).unwrap();
        std::os::unix::fs::symlink(dir.join("real/c.py"), dir.join("file_link.py")).unwrap();
        std::os::unix::fs::symlink(dir.join("nowhere"), dir.join("broken.py")).unwrap();
        let root = dir.to_string_lossy().into_owned();
        let walked = walk_marked(
            &crate::door::plain(),
            "",
            &root,
            &root,
            &|path, relative| {
                path.join("pyvenv.cfg")
                    .exists()
                    .then(|| format!("{relative} holds pyvenv.cfg"))
            },
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(walked.files, vec!["file_link.py", "pkg/a.py", "real/c.py"]);
        assert_eq!(
            walked.not_walked,
            vec![
                ("broken.py".to_string(), NotWalked::BrokenLink),
                ("folder_link".to_string(), NotWalked::FolderLink),
                (
                    "venv".to_string(),
                    NotWalked::LeftOut("venv holds pyvenv.cfg".to_string())
                ),
            ]
        );
    }

    use super::*;

    /// A walk within a budget that holds lists what a walk without one lists, and has not given up; one
    /// whose budget runs out stops where it does, says so, and the budget names the top-level folder
    /// that consumed it, the one that pushed it over among them. One budget is spent by every walk
    /// that is given it.
    #[test]
    fn a_marked_walk_within_a_budget_stops_past_it_and_says_so() {
        let dir = std::env::temp_dir().join(format!("eess-walk-budget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for file in [
            "a.py",
            "big/1.py",
            "big/2.py",
            "big/deep/3.py",
            "small/4.py",
            "z.py",
        ] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), "").unwrap();
        }
        let root = dir.to_string_lossy().into_owned();
        let door = crate::door::plain();
        let within = |budget: &mut Budget, from: &str| {
            let from = dir.join(from).to_string_lossy().into_owned();
            walk_marked_within(&door, "", &from, &root, &|_, _| None, budget)
        };
        let whole = walk_marked(&door, "", &root, &root, &|_, _| None);
        let consumed = |budget: Budget| {
            let said = budget.exhausted(root.clone());
            (said.budget, said.consumers)
        };
        let of = |named: &[(&str, i64)]| -> Vec<(String, i64)> {
            named
                .iter()
                .map(|(name, n)| ((*name).to_string(), *n))
                .collect()
        };
        // Nine entries in all: four at the root, three in `big`, one in `big/deep`, one in `small`.
        let mut enough = Budget::new(9);
        assert_eq!(within(&mut enough, ""), Some(whole));
        // Eight: `small` is listed after `big` and pushes the walk over. Nothing of the walk is handed on.
        let mut short = Budget::new(8);
        assert_eq!(within(&mut short, ""), None);
        assert_eq!(
            consumed(short),
            (8, of(&[(".", 4), ("big", 4), ("small", 1)]))
        );
        // A walk that gives up in a folder reads no more of what lies after it: `small` is never listed.
        let mut least = Budget::new(6);
        assert_eq!(within(&mut least, ""), None);
        assert_eq!(consumed(least), (6, of(&[(".", 4), ("big", 3)])));
        // Two walks of one budget: the second finds what the first left of it.
        let mut shared = Budget::new(5);
        assert!(within(&mut shared, "big").is_some());
        assert!(within(&mut shared, "small").is_some());
        assert!(within(&mut shared, "small").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An entry that is neither a file, a folder nor a link (a socket) is neither walked nor reported,
    /// as the stock walk passes it over; the files beside it are listed.
    #[cfg(unix)]
    #[test]
    fn a_marked_walk_passes_over_an_entry_that_is_no_file_folder_or_link() {
        let dir = std::env::temp_dir().join(format!("eess-walk-other-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.py"), "").unwrap();
        let socket = std::os::unix::net::UnixListener::bind(dir.join("s.sock")).unwrap();
        let root = dir.to_string_lossy().into_owned();
        let walked = walk_marked(&crate::door::plain(), "", &root, &root, &|_, _| None);
        drop(socket);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(walked.files, vec!["a.py"]);
        assert!(walked.not_walked.is_empty());
    }

    /// A folder the walk cannot read is reported with its path and the error, never passed over: the
    /// files beside it are still listed. Run as root, `read_dir` reads a folder of mode 000, so the
    /// test cannot make one: it fails rather than pass without having seen the branch.
    #[cfg(unix)]
    #[test]
    fn a_marked_walk_reports_a_folder_it_cannot_read() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("eess-walk-unreadable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("locked")).unwrap();
        std::fs::write(dir.join("locked/hidden.py"), "").unwrap();
        std::fs::write(dir.join("open.py"), "").unwrap();
        std::fs::set_permissions(dir.join("locked"), std::fs::Permissions::from_mode(0o000))
            .unwrap();
        let readable_anyway = std::fs::read_dir(dir.join("locked")).is_ok();
        let root = dir.to_string_lossy().into_owned();
        let walked = walk_marked(&crate::door::plain(), "", &root, &root, &|_, _| None);
        std::fs::set_permissions(dir.join("locked"), std::fs::Permissions::from_mode(0o755))
            .unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            !readable_anyway,
            "a folder of mode 000 can be read here (run as root?): this test cannot see the branch"
        );
        assert_eq!(walked.files, vec!["open.py"]);
        assert!(
            matches!(
                walked.not_walked.as_slice(),
                [(path, NotWalked::Unreadable(error))] if path == "locked" && !error.is_empty()
            ),
            "{:?}",
            walked.not_walked
        );
    }

    /// An empty `dir` lists nothing, from any working directory, and is refused by name where a
    /// user named it (finding 5993).
    #[test]
    fn an_empty_folder_lists_nothing_and_is_refused_by_name() {
        let here = env!("CARGO_MANIFEST_DIR");
        assert!(walk_files(here, "", ".", &|_| false).is_empty());
        assert!(walk_files("", "", "", &|_| false).is_empty());
        assert!(!walk_files(here, "src", "src", &|_| false).is_empty());
        assert_eq!(
            empty_folder_refusal("corpus()'s cwd", "").as_deref(),
            Some(
                "corpus()'s cwd is an empty text, which names no folder: give the folder, or leave it out for the working directory"
            )
        );
        assert_eq!(empty_folder_refusal("corpus()'s cwd", "."), None);
    }
}
