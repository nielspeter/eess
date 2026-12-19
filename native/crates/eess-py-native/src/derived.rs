//! What eess-py's host derived a project's roots and its interpreter's environment from, held to the
//! disk as every read of the family is (bug 0797). The host derives them in Python, as only it can
//! ([ADR-026](../../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md): the manifests, the
//! pytest configuration, the collection walk, the interpreter's site folders and `.pth` files), and
//! names what it read: each file it read or probed, each folder it listed, and when it began. The engine
//! asks each through the kernel's door, in a read begun then ([`Reading::begun_at`]), and keeps that read
//! in a bounded map, as it keeps a project's: before each rule the host asks whether it still holds, and
//! derives again where it does not. No answer of the host's is kept here, only what it depended on.
//!
//!   `{"op": "derived", "cwd", "derived": {"at": <seconds since the epoch>, "files": [path…],
//!   "folders": [path…]}}` → `{"holds": true | false}`
//!
//! A read named for the first time holds unless a path changed after the host began; a kept one holds
//! while every path is as it was and changed at least two seconds before the host began (the kernel's
//! racily-clean rule), so a derivation from a path changed just before it is made again once, at the
//! next rule.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eess_kernel::bounded::BoundedMap;
use serde_json::{Map, Value, json};

use crate::disk::Reading;

/// What the host derived from: when it began, the files it read or probed, the folders it listed, each
/// path read from the request's working directory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Derived {
    at: SystemTime,
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

/// The paths a list holds, each read from `cwd`, in order and once.
fn paths(value: Option<&Value>, what: &str, cwd: &Path) -> Result<Vec<PathBuf>, String> {
    let items = value
        .and_then(Value::as_array)
        .ok_or_else(|| format!("`derived.{what}` is not a list of paths"))?;
    let mut found: Vec<PathBuf> = items
        .iter()
        .map(|item| {
            item.as_str()
                .map(|path| cwd.join(path))
                .ok_or_else(|| format!("`derived.{what}` holds {item}, not a path"))
        })
        .collect::<Result<_, _>>()?;
    found.sort();
    found.dedup();
    Ok(found)
}

impl Derived {
    /// `{"at", "files", "folders"}` as a request carries it, read from `cwd`.
    pub fn of(value: &Value, cwd: &Path) -> Result<Derived, String> {
        let seconds = value
            .get("at")
            .and_then(Value::as_f64)
            .ok_or("`derived.at` is not a time in seconds since the epoch")?;
        let since = Duration::try_from_secs_f64(seconds)
            .map_err(|_| format!("`derived.at` is {seconds}, no time since the epoch"))?;
        let at = UNIX_EPOCH
            .checked_add(since)
            .ok_or_else(|| format!("`derived.at` is {seconds}, past any time this system holds"))?;
        Ok(Derived {
            at,
            files: paths(value.get("files"), "files", cwd)?,
            folders: paths(value.get("folders"), "folders", cwd)?,
        })
    }

    /// What names the derivation in the map: when it began and every path, so a derivation made again
    /// (later) is another, as is one from other paths.
    fn key(&self) -> String {
        let at = self
            .at
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let text = |paths: &[PathBuf]| -> Vec<String> {
            paths
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect()
        };
        json!([at.to_string(), text(&self.files), text(&self.folders)]).to_string()
    }
}

/// What the host's reads may weigh between requests: they hold paths and stamps alone (no file's text),
/// a few thousand for a large workspace; 16 MB keeps hundreds of derivations.
pub const HOST_READS_AT_MOST: usize = 16 << 20;

/// The host's reads a handle keeps, each by the derivation it was named for, bounded by weight in the
/// kernel's [`BoundedMap`] (bug 0718's rule): one let go is read again when the host asks, and holds or
/// not as the disk says, never as it was.
pub struct HostReads {
    kept: BoundedMap<Arc<Reading>>,
    bound: usize,
}

impl Default for HostReads {
    fn default() -> HostReads {
        HostReads::bounded(HOST_READS_AT_MOST)
    }
}

impl HostReads {
    /// A handle's host reads, kept while they weigh at most `bound` between requests.
    pub fn bounded(bound: usize) -> HostReads {
        HostReads {
            kept: BoundedMap::new(|read: &Arc<Reading>| read.weight()),
            bound,
        }
    }

    /// Whether what the host derived from still holds. Named for the first time, each path is asked
    /// through the kernel's door in a read begun when the host began (files first, so each is stamped
    /// itself, not answered from its folder's listing), and it holds unless a path changed after then;
    /// kept, it holds while every path is as it was ([`Reading::holds`]).
    pub fn holds(&mut self, derived: &Derived) -> bool {
        let key = derived.key();
        let holds = match self.kept.get(&key) {
            Some(read) => read.holds(),
            None => {
                #[expect(
                    clippy::disallowed_methods,
                    reason = "the host's read: kept by its fingerprint in this map (bug 0797)"
                )]
                let read = Reading::begun_at(derived.at);
                for file in &derived.files {
                    let _ = read.kind(file);
                }
                for folder in &derived.folders {
                    let _ = read.list(folder);
                }
                let holds = !read.changed_since_begun();
                self.kept.replace(key, Arc::new(read));
                holds
            }
        };
        self.kept.trim(self.bound);
        holds
    }
}

/// The answer to `{"op": "derived", "derived": {…}}` in `cwd`: `{"holds": true | false}`. `Err`: a
/// request whose `derived` is not one, which the seam turns away for its shape.
pub fn answer(
    request: &Map<String, Value>,
    cwd: &str,
    reads: &mut HostReads,
) -> Result<Value, String> {
    let given = request
        .get("derived")
        .ok_or("a `derived` request with no `derived`")?;
    let derived = Derived::of(given, Path::new(cwd))?;
    Ok(json!({ "holds": reads.holds(&derived) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle() {
        std::thread::sleep(eess_kernel::stamp::RACY + Duration::from_millis(200));
    }

    fn asked(dir: &Path, at: SystemTime) -> Map<String, Value> {
        let seconds = at.duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        let derived = json!({
            "at": seconds,
            "files": ["pyproject.toml", "setup.cfg", "site/x.pth"],
            "folders": [".", "site"],
        });
        let mut request = Map::new();
        request.insert("derived".to_string(), derived);
        let _ = dir;
        request
    }

    /// Bug 0797: what the host derived from holds while every file it read or probed and every folder
    /// it listed is as it was; a manifest edited, a probed file made, a `.pth` file removed each make it
    /// no longer hold, and a derivation made again from the changed disk holds.
    #[test]
    fn what_the_host_derived_from_holds_until_a_path_it_read_changes() {
        let dir = std::env::temp_dir().join(format!("eess-py-derived-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("site")).unwrap();
        std::fs::write(dir.join("pyproject.toml"), "[project]\nname = 'p'\n").unwrap();
        std::fs::write(dir.join("site/x.pth"), "/somewhere\n").unwrap();
        settle();
        let cwd = dir.to_string_lossy().into_owned();
        let mut reads = HostReads::default();
        let ask = |reads: &mut HostReads, at: SystemTime| {
            answer(&asked(&dir, at), &cwd, reads).unwrap()["holds"]
                .as_bool()
                .unwrap()
        };
        let first = SystemTime::now();
        assert!(
            ask(&mut reads, first),
            "named for the first time, nothing changed since"
        );
        assert!(ask(&mut reads, first), "kept, nothing changed");
        type Change = fn(&Path);
        let changes: [(&str, Change); 3] = [
            ("a manifest edited", |dir| {
                std::fs::write(dir.join("pyproject.toml"), "[project]\nname = 'q'\n").unwrap();
            }),
            ("a probed file made", |dir| {
                std::fs::write(dir.join("setup.cfg"), "[options]\n").unwrap();
            }),
            ("a .pth file removed", |dir| {
                std::fs::remove_file(dir.join("site/x.pth")).unwrap();
            }),
        ];
        for (what, change) in changes {
            let at = SystemTime::now();
            assert!(ask(&mut reads, at), "{what}: before the change");
            change(&dir);
            assert!(
                !ask(&mut reads, at),
                "{what}: the derivation no longer holds"
            );
            settle();
            assert!(
                ask(&mut reads, SystemTime::now()),
                "{what}: derived again, it holds"
            );
        }
        // Named with a time before a change it read: the change is after the host began.
        let begun = SystemTime::now();
        std::thread::sleep(Duration::from_millis(50));
        std::fs::write(dir.join("pyproject.toml"), "[project]\nname = 'r'\n").unwrap();
        assert!(
            !ask(&mut reads, begun),
            "a path changed after the host began"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_derivation_that_is_not_one_is_refused_by_name() {
        let cwd = std::env::temp_dir().to_string_lossy().into_owned();
        let mut reads = HostReads::default();
        for (derived, said) in [
            (json!({ "files": [], "folders": [] }), "`derived.at`"),
            (
                json!({ "at": -1.0, "files": [], "folders": [] }),
                "no time since the epoch",
            ),
            (
                json!({ "at": 1.0, "files": [3], "folders": [] }),
                "not a path",
            ),
            (json!({ "at": 1.0, "files": [] }), "`derived.folders`"),
        ] {
            let mut request = Map::new();
            request.insert("derived".to_string(), derived);
            let refused = answer(&request, &cwd, &mut reads).unwrap_err();
            assert!(refused.contains(said), "{refused}");
        }
        assert!(answer(&Map::new(), &cwd, &mut reads).is_err());
    }
}
