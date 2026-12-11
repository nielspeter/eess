//! Where a runner that stages in the system's temporary folder stages: that folder by its real path
//! (finding 6188).
//!
//! A runner maps the paths native answers with back to the recorded ones by the stage's prefix. The
//! resolver answers an import by its real path, so under a temporary folder with a link among its
//! ancestors (macOS's `/var/folders/…/T`, where `/var` is a link to `/private/var`, or a `TMPDIR`
//! set through a link) the prefix of the answer is not the stage's, and the mapping misses. Staged
//! under the real path, the prefix is the same either way.

use std::path::PathBuf;

/// The system's temporary folder, by its real path.
pub fn temp_dir() -> PathBuf {
    real(std::env::temp_dir())
}

/// `dir` by its real path, or as given when it cannot be resolved (it does not exist): staging
/// there then fails as it did before, with the path the runner was given.
pub fn real(dir: PathBuf) -> PathBuf {
    std::fs::canonicalize(&dir).unwrap_or(dir)
}

#[cfg(test)]
mod tests {
    use super::{real, temp_dir};

    /// A file staged under the real path of a folder reached through a link resolves to a path
    /// with the stage's prefix; staged under the link, it does not.
    #[test]
    fn a_stage_root_under_a_link_is_its_real_path() {
        let base = temp_dir().join(format!("eess-stage-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("real")).unwrap();
        std::os::unix::fs::symlink(base.join("real"), base.join("link")).unwrap();
        let link = base.join("link");
        std::fs::write(link.join("a.ts"), "").unwrap();

        let resolved = std::fs::canonicalize(link.join("a.ts")).unwrap();
        assert!(!resolved.starts_with(&link));
        let root = real(link.clone());
        assert_eq!(root, base.join("real"));
        assert!(resolved.starts_with(&root));
        assert_eq!(std::fs::canonicalize(temp_dir()).unwrap(), temp_dir());
        assert_eq!(real(base.join("none")), base.join("none"));
        std::fs::remove_dir_all(&base).unwrap();
    }
}
