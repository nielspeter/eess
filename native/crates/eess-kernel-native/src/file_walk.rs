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
    let mut listed: Vec<(std::ffi::OsString, std::fs::FileType)> = entries
        .flatten()
        .filter_map(|e| Some((e.file_name(), e.file_type().ok()?)))
        .collect();
    listed.sort_by(|a, b| a.0.as_encoded_bytes().cmp(b.0.as_encoded_bytes()));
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

#[cfg(test)]
mod tests {
    use super::*;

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
