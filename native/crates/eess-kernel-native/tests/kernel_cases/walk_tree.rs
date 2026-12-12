//! The tree a written `walkFiles` case carries (`cases/kernel/written/walkFiles.json`, recorded by
//! `proto/conformance/record/kernel-walk-files.mjs`, finding 5972), made in a new temporary folder
//! as the recorder made it: `{ path | hex, kind, to?, mode? }`, `kind` a `file` (its text is its
//! path), `dir`, `link` (to `to`, which need not exist) or `fifo`; `hex` the path's bytes, for a name
//! that is not UTF-8; each `mode` set after every entry is made, deepest first. Removed, its modes
//! given back first, when dropped. A file system that refuses a name the recording made (macOS's
//! refuse one that is not UTF-8) declines the case by `NAME_REFUSED` (`replay/decided.rs`).
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::known::decided::NAME_REFUSED;

/// `EILSEQ`, what a file system answers when it refuses a name for its bytes.
#[cfg(target_os = "macos")]
const EILSEQ: i32 = 92;
#[cfg(not(target_os = "macos"))]
const EILSEQ: i32 = 84;

/// Whether making an entry named `name` (its bytes below the tree's root) failed with `error`
/// because the file system refuses the name: it is not UTF-8, and the answer was `EILSEQ`.
fn refuses_name(name: &[u8], error: &std::io::Error) -> bool {
    std::str::from_utf8(name).is_err() && error.raw_os_error() == Some(EILSEQ)
}

pub struct Tree {
    pub root: PathBuf,
    modes: Vec<PathBuf>,
}

impl Drop for Tree {
    fn drop(&mut self) {
        for p in &self.modes {
            let _ = fs::set_permissions(p, fs::Permissions::from_mode(0o755));
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn hex(text: &str) -> Result<Vec<u8>, String> {
    (0..text.len())
        .step_by(2)
        .map(|i| {
            text.get(i..i + 2)
                .and_then(|b| u8::from_str_radix(b, 16).ok())
                .ok_or_else(|| format!("not hexadecimal: {text}"))
        })
        .collect()
}

impl Tree {
    /// The tree of `entries`, under a folder of its own named by `key`; `Err` names what could not
    /// be made as the recorder made it (a decline, never a difference).
    pub fn make(entries: &[Value], key: &str) -> Result<Tree, String> {
        let root = crate::stage_root::temp_dir()
            .join(format!("eess-walk-files-{}-{key}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
        let mut tree = Tree {
            root,
            modes: Vec::new(),
        };
        let mut modes: Vec<(PathBuf, u32)> = Vec::new();
        for e in entries {
            let name = match (e["path"].as_str(), e["hex"].as_str()) {
                (Some(p), _) => p.as_bytes().to_vec(),
                (None, Some(h)) => hex(h)?,
                (None, None) => return Err(format!("a tree entry with no path: {e}")),
            };
            let path = tree.root.join(OsStr::from_bytes(&name));
            let shown = |e: std::io::Error| {
                if refuses_name(&name, &e) {
                    format!("{NAME_REFUSED}: {}: {e}", path.display())
                } else {
                    format!("{}: {e}", path.display())
                }
            };
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(shown)?;
            }
            match e["kind"].as_str() {
                Some("file") => {
                    let text = e["path"].as_str().or(e["hex"].as_str()).unwrap_or_default();
                    fs::write(&path, text).map_err(shown)?;
                }
                Some("dir") => fs::create_dir_all(&path).map_err(shown)?,
                Some("link") => {
                    std::os::unix::fs::symlink(e["to"].as_str().unwrap_or_default(), &path)
                        .map_err(shown)?
                }
                Some("fifo") => {
                    let made = std::process::Command::new("mkfifo")
                        .arg(&path)
                        .status()
                        .map_err(shown)?;
                    if !made.success() {
                        return Err(format!("mkfifo {}: {made}", path.display()));
                    }
                }
                _ => return Err(format!("a tree entry of no kind: {e}")),
            }
            if let Some(mode) = e["mode"].as_str() {
                let mode =
                    u32::from_str_radix(mode, 8).map_err(|_| format!("not a mode: {mode}"))?;
                modes.push((path, mode));
            }
        }
        modes.sort_by_key(|(p, _)| std::cmp::Reverse(p.as_os_str().len()));
        for (path, mode) in modes {
            tree.modes.push(path.clone());
            fs::set_permissions(&path, fs::Permissions::from_mode(mode))
                .map_err(|e| format!("{}: {e}", path.display()))?;
            // A user every folder is open to (root) reads what the recording could not.
            if mode & 0o400 == 0 && fs::read_dir(&path).is_ok() {
                return Err(format!(
                    "{}: a folder of mode {mode:o} reads: this user is not refused as the recording's was",
                    rel(&tree.root, &path)
                ));
            }
        }
        Ok(tree)
    }
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::{EILSEQ, NAME_REFUSED, Tree, refuses_name};
    use serde_json::json;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    /// A name is refused for its bytes only when it is not UTF-8 and the file system said `EILSEQ`.
    #[test]
    fn a_name_is_refused_only_when_it_is_not_utf8_and_the_file_system_says_so() {
        let eilseq = std::io::Error::from_raw_os_error(EILSEQ);
        let denied = std::io::Error::from_raw_os_error(13);
        assert!(refuses_name(b"d\xff/in.md", &eilseq));
        assert!(!refuses_name(b"d/in.md", &eilseq));
        assert!(!refuses_name(b"d\xff/in.md", &denied));
        assert!(!refuses_name(
            b"d\xff/in.md",
            &std::io::Error::other("no os error")
        ));
    }

    /// The tree of a name that is not UTF-8 (case 3c99c5355787's `d\xff/in.md`) is made where the
    /// file system takes it (Linux's), and declined by `NAME_REFUSED` where it refuses it (macOS's);
    /// never declined by another reason.
    #[test]
    fn a_tree_with_a_name_not_utf8_is_made_or_declined_by_the_refusal() {
        let entries = [json!({ "hex": "64ff2f696e2e6d64", "kind": "file" })];
        match Tree::make(&entries, &format!("name-refused-{}", std::process::id())) {
            Ok(tree) => assert!(tree.root.join(OsStr::from_bytes(b"d\xff/in.md")).is_file()),
            Err(why) => assert!(why.starts_with(&format!("{NAME_REFUSED}: ")), "{why}"),
        }
    }
}
