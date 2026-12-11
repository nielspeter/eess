//! Whether a case's project can be staged as it was recorded on a file system that folds case
//! (finding 6200).
//!
//! eess records its cases on Linux, where `src/api` and `src/Api` are two folders. On a file system
//! that folds case (macOS's APFS by default) they are one: the files written to the second land in
//! the first, and the staged project is another project than the recorded one. Stock eess-ts, given
//! that project, answers for it, as native does; the recorded answer is for the other. A runner on
//! such a file system declines a case whose project holds two paths that differ only in case,
//! naming them, instead of comparing an answer the file system decided.

use std::collections::HashMap;
use std::path::Path;

/// Whether the file system under `root` folds case: a file written as `.eess-case-probe` is found
/// as `.EESS-CASE-PROBE`. `root` is made if it is missing; the probe is removed.
pub fn folds_case(root: &Path) -> std::io::Result<bool> {
    std::fs::create_dir_all(root)?;
    let probe = root.join(".eess-case-probe");
    std::fs::write(&probe, "")?;
    let folds = root.join(".EESS-CASE-PROBE").exists();
    std::fs::remove_file(&probe)?;
    Ok(folds)
}

/// The first two of `paths`, or of the folders above them, whose spellings differ only in case,
/// in the order given: on a file system that folds case they name one path.
pub fn case_variants<'a>(paths: impl IntoIterator<Item = &'a str>) -> Option<(String, String)> {
    let mut seen: HashMap<String, String> = HashMap::new();
    for path in paths {
        let ends = path
            .match_indices('/')
            .map(|(i, _)| i)
            .filter(|&i| i > 0)
            .chain(std::iter::once(path.len()));
        for end in ends {
            let spelled = &path[..end];
            let held = seen
                .entry(spelled.to_lowercase())
                .or_insert_with(|| spelled.to_string());
            if held != spelled {
                return Some((held.clone(), spelled.to_string()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{case_variants, folds_case};

    /// Two folders that differ only in case are named, by the folder, not by a file below it;
    /// paths that differ otherwise, or are the same, are not.
    #[test]
    fn two_folders_that_differ_only_in_case_are_named() {
        let pair = case_variants([
            "/tmp/p/tsconfig.json",
            "/tmp/p/src/api/odd0.ts",
            "/tmp/p/src/api/one0.ts",
            "/tmp/p/src/Api/odd1.ts",
        ]);
        assert_eq!(
            pair,
            Some(("/tmp/p/src/api".to_string(), "/tmp/p/src/Api".to_string()))
        );
        assert_eq!(
            case_variants(["/a/b.ts", "/a/B.ts"]),
            Some(("/a/b.ts".to_string(), "/a/B.ts".to_string()))
        );
        assert_eq!(case_variants(["/a/b.ts", "/a/b.ts", "/a/c/b.ts"]), None);
        assert_eq!(
            case_variants(["/src/user-profile/a.ts", "/src/users/a.ts"]),
            None
        );
    }

    /// The probe answers for the file system it is asked about and leaves nothing behind. This
    /// test's folder is in the temporary folder the runners stage in, on each platform's default
    /// file system: Linux's does not fold case, macOS's (APFS) does.
    #[test]
    fn the_probe_leaves_its_folder_as_it_was() {
        let root = std::env::temp_dir().join(format!("eess-case-fold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folds = folds_case(&root).unwrap();
        assert_eq!(folds, cfg!(target_os = "macos"));
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
