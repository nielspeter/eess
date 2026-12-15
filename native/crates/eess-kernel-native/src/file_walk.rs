//! `file-walk.ts`: every file under a directory, as paths relative to a root.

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
}

/// How a marked walk decides on a folder: given its path as read and its path from the root, the
/// reason to leave it out, or `None` to walk it.
pub type LeaveOut<'a> = dyn Fn(&std::path::Path, &str) -> Option<String> + 'a;

/// Every file under `dir`, read from `cwd`, relative to `root`, in [`walk_files`]' order, for a
/// dialect that must say what it did not read (spike 0695, point 3): a folder is left out only by
/// `leave_out`, which sees the folder's path, so it can decide by what the folder holds rather than
/// by its name; a folder left out, a folder that cannot be read, a symbolic link to a folder (not
/// followed) and a link to nothing are each reported in `not_walked`, never passed over. A symbolic
/// link to a file is followed and listed, as the file it names is read through it.
pub fn walk_marked(cwd: &str, dir: &str, root: &str, leave_out: &LeaveOut<'_>) -> Walked {
    let mut walked = Walked::default();
    if !dir.is_empty() {
        walk_marked_into(cwd, std::path::Path::new(dir), root, leave_out, &mut walked);
    }
    walked
}

fn walk_marked_into(
    cwd: &str,
    dir: &std::path::Path,
    root: &str,
    leave_out: &LeaveOut<'_>,
    walked: &mut Walked,
) {
    let from_root =
        |path: &std::path::Path| crate::paths::relative(cwd, root, &path.to_string_lossy());
    let read = std::path::Path::new(cwd).join(dir);
    let entries = match std::fs::read_dir(&read) {
        Ok(entries) => entries,
        Err(error) => {
            walked
                .not_walked
                .push((from_root(dir), NotWalked::Unreadable(error.to_string())));
            return;
        }
    };
    let listed = listed_sorted(entries);
    for (name, kind) in listed {
        let path = dir.join(&name);
        if kind.is_symlink() {
            match std::fs::metadata(std::path::Path::new(cwd).join(&path)) {
                Ok(target) if target.is_dir() => {
                    walked
                        .not_walked
                        .push((from_root(&path), NotWalked::FolderLink));
                }
                Ok(target) if target.is_file() => walked.files.push(from_root(&path)),
                Ok(_) | Err(_) => walked
                    .not_walked
                    .push((from_root(&path), NotWalked::BrokenLink)),
            }
        } else if kind.is_dir() {
            let relative = from_root(&path);
            match leave_out(&std::path::Path::new(cwd).join(&path), &relative) {
                Some(reason) => walked
                    .not_walked
                    .push((relative, NotWalked::LeftOut(reason))),
                None => walk_marked_into(cwd, &path, root, leave_out, walked),
            }
        } else if kind.is_file() {
            walked.files.push(from_root(&path));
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
        let walked = walk_marked("", &root, &root, &|path, relative| {
            path.join("pyvenv.cfg")
                .exists()
                .then(|| format!("{relative} holds pyvenv.cfg"))
        });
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
        let walked = walk_marked("", &root, &root, &|_, _| None);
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
