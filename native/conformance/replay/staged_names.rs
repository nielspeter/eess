//! Whether a staged project holds every name the case wrote, by its own spelling (finding 6200).
//!
//! eess records its cases on Linux, where `src/api` and `src/Api`, or `src/ss` and `src/ß`, are
//! two folders. A file system that ignores case or Unicode normalization (macOS's APFS by default)
//! makes them one: what is written to the second lands in the first, and the staged project is
//! another project than the recorded one. This does not predict which names a file system makes
//! one; it asks the file system. After staging, each name of each written path is looked for, as
//! spelled, among its folder's entries; one that is not there was merged with another, on this
//! file system. On Linux every name is listed as written.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

/// The first of `paths` (sorted; each as staged below `root`, from `/`) one of whose names is not
/// listed, by its own spelling, in its folder under `root`: a name the file system merged with
/// another. None when every name is listed as written.
pub fn first_merged(root: &Path, paths: &[String]) -> Option<String> {
    let mut sorted: Vec<&String> = paths.iter().collect();
    sorted.sort();
    sorted.dedup();
    let mut listed: HashMap<PathBuf, HashSet<OsString>> = HashMap::new();
    for path in sorted {
        let mut folder = root.to_path_buf();
        for component in Path::new(path.trim_start_matches('/')).components() {
            let Component::Normal(name) = component else {
                continue;
            };
            let names = listed.entry(folder.clone()).or_insert_with(|| {
                std::fs::read_dir(&folder)
                    .map(|entries| entries.flatten().map(|e| e.file_name()).collect())
                    .unwrap_or_default()
            });
            if !names.contains(name) {
                return Some(path.clone());
            }
            folder.push(name);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::first_merged;
    use std::path::{Path, PathBuf};

    fn stage(name: &str, files: &[&str]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("eess-staged-names-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in files {
            let at = root.join(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, "").unwrap();
        }
        root
    }

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| format!("/{p}")).collect()
    }

    /// Every name listed as written: nothing merged, whether two names differ in case or not, and
    /// a link is listed by its own name even when it leads nowhere.
    #[test]
    fn a_stage_that_holds_every_name_as_written_merged_nothing() {
        let written = [
            "p/src/api/odd0.ts",
            "p/src/Api/odd1.ts",
            "p/src/ß/a.ts",
            "p/src/ss/b.ts",
        ];
        let root = stage("kept", &written);
        let link = root.join("p/src/link");
        std::os::unix::fs::symlink(Path::new("nowhere"), &link).unwrap();
        let mut all = paths(&written);
        all.push("/p/src/link".to_string());
        if cfg!(target_os = "macos") {
            // APFS makes `Api` one with `api` and `ss` one with `ß`: each is then not as written.
            assert!(first_merged(&root, &all).is_some());
        } else {
            assert_eq!(first_merged(&root, &all), None);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// What a file system that makes two names one leaves, staged as it leaves it on any file
    /// system: the files of the second folder in the first. The first name not listed as written
    /// is the merged one, in sorted order; case, `ß` against `ss`, and a name written decomposed
    /// (NFD) where the folder was made composed (NFC) are each found.
    #[test]
    fn a_name_the_file_system_merged_is_named() {
        let root = stage(
            "merged",
            &[
                "p/src/api/odd0.ts",
                "p/src/api/odd1.ts",
                "p/src/ß/odd2.ts",
                "p/src/ß/odd3.ts",
                "p/src/\u{e9}clair/odd4.ts",
                "p/src/\u{e9}clair/odd5.ts",
            ],
        );
        let case = |second: &str| {
            first_merged(
                &root,
                &paths(&[
                    "p/src/api/odd0.ts",
                    "p/src/ß/odd2.ts",
                    "p/src/\u{e9}clair/odd4.ts",
                    second,
                ]),
            )
        };
        assert_eq!(
            case("p/src/Api/odd1.ts"),
            Some("/p/src/Api/odd1.ts".to_string())
        );
        assert_eq!(
            case("p/src/ss/odd3.ts"),
            Some("/p/src/ss/odd3.ts".to_string())
        );
        assert_eq!(
            case("p/src/e\u{301}clair/odd5.ts"),
            Some("/p/src/e\u{301}clair/odd5.ts".to_string())
        );
        assert_eq!(case("p/src/api/odd1.ts"), None);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
