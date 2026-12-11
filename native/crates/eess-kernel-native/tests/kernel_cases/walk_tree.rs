//! The tree a written `walkFiles` case carries (`cases/kernel/written/walkFiles.json`, recorded by
//! `proto/conformance/record/kernel-walk-files.mjs`, finding 5972), made in a new temporary folder
//! as the recorder made it: `{ path | hex, kind, to?, mode? }`, `kind` a `file` (its text is its
//! path), `dir`, `link` (to `to`, which need not exist) or `fifo`; `hex` the path's bytes, for a name
//! that is not UTF-8; each `mode` set after every entry is made, deepest first. Removed, its modes
//! given back first, when dropped.
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde_json::Value;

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
        let root =
            std::env::temp_dir().join(format!("eess-walk-files-{}-{key}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).map_err(|e| format!("{}: {e}", root.display()))?;
        let mut tree = Tree {
            root,
            modes: Vec::new(),
        };
        let mut modes: Vec<(PathBuf, u32)> = Vec::new();
        for e in entries {
            let path = match (e["path"].as_str(), e["hex"].as_str()) {
                (Some(p), _) => tree.root.join(p),
                (None, Some(h)) => tree.root.join(OsStr::from_bytes(&hex(h)?)),
                (None, None) => return Err(format!("a tree entry with no path: {e}")),
            };
            let shown = |e: std::io::Error| format!("{}: {e}", path.display());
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
