//! What eess-py's host derived a project's roots and its interpreter's environment from, judged by
//! the family's rule for a read (bugs 0797 and 0832). The host derives them in Python, as only it can
//! ([ADR-026](../../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md): the manifests, the
//! pytest configuration, the collection walk, the interpreter's site folders and `.pth` files), and
//! stamps each path before it reads it, as the kernel's door does: what it saw. The engine judges
//! those stamps as it judges a read of its own ([`Fingerprint::seen`], [`Fingerprint::holds`]): each
//! against the disk as it is now, the racily-clean rule included. Nothing is kept here: every ask
//! brings its stamps, so no record the engine lost or never had is taken as "unchanged".
//!
//!   `{"op": "derived", "cwd", "derived": {"at": <seconds since the epoch>, "torn": bool,
//!   "seen": [[path, "follow" | "unfollowed" | "listed", stamp | null]…]}}` → `{"holds": bool}`
//!
//! A stamp is `[kind, length, modified (ns since the epoch, or null), changed seconds, changed
//! nanoseconds, inode, device]`, `kind` one of `"file"`, `"folder"`, `"link"`, `"other"`, as
//! [`Stamp`] holds it; `null` where nothing was there.
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eess_kernel::door::{Fingerprint, Seen};
use eess_kernel::stamp::{Kind, Stamp};
use serde_json::{Map, Value, json};

/// A time in nanoseconds since the epoch, before it where negative.
fn time_of(nanos: i64) -> Option<SystemTime> {
    let since = Duration::from_nanos(nanos.unsigned_abs());
    if nanos < 0 {
        UNIX_EPOCH.checked_sub(since)
    } else {
        UNIX_EPOCH.checked_add(since)
    }
}

/// The stamp a host took, as `seen` carries it; `Ok(None)` where it saw nothing there.
fn stamp_of(value: &Value) -> Result<Option<Stamp>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let not_one = || format!("`derived.seen` holds the stamp {value}, not one");
    let parts = value
        .as_array()
        .filter(|parts| parts.len() == 7)
        .ok_or_else(not_one)?;
    let kind = match parts[0].as_str() {
        Some("file") => Kind::File,
        Some("folder") => Kind::Folder,
        Some("link") => Kind::Link,
        Some("other") => Kind::Other,
        _ => return Err(not_one()),
    };
    let unsigned = |at: usize| parts[at].as_u64().ok_or_else(not_one);
    let signed = |at: usize| parts[at].as_i64().ok_or_else(not_one);
    let modified = match &parts[2] {
        Value::Null => None,
        nanos => Some(nanos.as_i64().and_then(time_of).ok_or_else(not_one)?),
    };
    Ok(Some(Stamp {
        kind,
        len: unsigned(1)?,
        modified,
        changed: (signed(3)?, signed(4)?),
        inode: unsigned(5)?,
        device: unsigned(6)?,
    }))
}

/// What the host saw, its paths read from `cwd`: when it began, whether it stamped a path twice
/// differently, and each path with how it asked it and its stamp.
fn fingerprint_of(value: &Value, cwd: &Path) -> Result<Fingerprint, String> {
    let seconds = value
        .get("at")
        .and_then(Value::as_f64)
        .ok_or("`derived.at` is not a time in seconds since the epoch")?;
    let since = Duration::try_from_secs_f64(seconds)
        .map_err(|_| format!("`derived.at` is {seconds}, no time since the epoch"))?;
    let at = UNIX_EPOCH
        .checked_add(since)
        .ok_or_else(|| format!("`derived.at` is {seconds}, past any time this system holds"))?;
    let torn = value
        .get("torn")
        .and_then(Value::as_bool)
        .ok_or("`derived.torn` is not true or false")?;
    let items = value
        .get("seen")
        .and_then(Value::as_array)
        .ok_or("`derived.seen` is not a list of what the host saw")?;
    let seen = items
        .iter()
        .map(|item| {
            let not_one = || format!("`derived.seen` holds {item}, not [path, how, stamp]");
            let parts = item
                .as_array()
                .filter(|parts| parts.len() == 3)
                .ok_or_else(not_one)?;
            let path: PathBuf = cwd.join(parts[0].as_str().ok_or_else(not_one)?);
            let how = match parts[1].as_str() {
                Some("follow") => Seen::Follow,
                Some("unfollowed") => Seen::Unfollowed,
                Some("listed") => Seen::Listed,
                _ => return Err(not_one()),
            };
            Ok((path, how, stamp_of(&parts[2])?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Fingerprint::seen(at, torn, seen))
}

/// The answer to `{"op": "derived", "derived": {…}}` in `cwd`: `{"holds": true | false}`. `Err`: a
/// request whose `derived` is not one, which the seam turns away for its shape.
pub fn answer(request: &Map<String, Value>, cwd: &str) -> Result<Value, String> {
    let given = request
        .get("derived")
        .ok_or("a `derived` request with no `derived`")?;
    let fingerprint = fingerprint_of(given, Path::new(cwd))?;
    Ok(json!({ "holds": fingerprint.holds() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settle() {
        std::thread::sleep(eess_kernel::stamp::RACY + Duration::from_millis(200));
    }

    /// A stamp as a host writes it: `os.stat`'s fields, here `std::fs::metadata`'s.
    fn written(stamp: Option<Stamp>) -> Value {
        let Some(stamp) = stamp else {
            return Value::Null;
        };
        let kind = match stamp.kind {
            Kind::File => "file",
            Kind::Folder => "folder",
            Kind::Link => "link",
            Kind::Other => "other",
        };
        let modified = stamp.modified.map_or(Value::Null, |at| {
            json!(i64::try_from(at.duration_since(UNIX_EPOCH).unwrap().as_nanos()).unwrap())
        });
        json!([
            kind,
            stamp.len,
            modified,
            stamp.changed.0,
            stamp.changed.1,
            stamp.inode,
            stamp.device
        ])
    }

    /// What a host saw of `paths` in `dir` at `at`, each stamped now, as a request carries it.
    fn saw(dir: &Path, at: SystemTime, paths: &[(&str, &str)]) -> Map<String, Value> {
        let seen: Vec<Value> = paths
            .iter()
            .map(|(path, how)| {
                let full = dir.join(path);
                let stamp = if *how == "unfollowed" {
                    Stamp::read_unfollowed(&full)
                } else {
                    Stamp::read(&full)
                };
                json!([path, how, written(stamp)])
            })
            .collect();
        let seconds = at.duration_since(UNIX_EPOCH).unwrap().as_secs_f64();
        let mut request = Map::new();
        request.insert(
            "derived".to_string(),
            json!({ "at": seconds, "torn": false, "seen": seen }),
        );
        request
    }

    fn holds(request: &Map<String, Value>, dir: &Path) -> bool {
        answer(request, &dir.to_string_lossy()).unwrap()["holds"]
            .as_bool()
            .unwrap()
    }

    const PATHS: [(&str, &str); 6] = [
        ("pyproject.toml", "follow"),
        ("setup.cfg", "follow"),
        ("src", "follow"),
        ("site/x.pth", "follow"),
        ("site", "listed"),
        ("link.cfg", "unfollowed"),
    ];

    fn project(dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir.join("site")).unwrap();
        std::fs::write(dir.join("pyproject.toml"), "[project]\nname = 'p'\n").unwrap();
        std::fs::write(dir.join("site/x.pth"), "/somewhere\n").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("pyproject.toml", dir.join("link.cfg")).unwrap();
    }

    /// Bugs 0797 and 0832: what the host saw holds while the disk is as it saw it, and only then: a
    /// manifest edited, a probed file made, a folder made where it saw none (no listing of its parent
    /// needed), a `.pth` file removed, a file added to a listed folder, a link retargeted each make it not hold, however often the
    /// engine was asked before.
    #[test]
    fn what_the_host_saw_holds_until_a_path_it_stamped_changes() {
        let dir = std::env::temp_dir().join(format!("eess-py-derived-{}", std::process::id()));
        project(&dir);
        type Change = fn(&Path);
        let mut changes: Vec<(&str, Change)> = vec![
            ("a manifest edited", |dir| {
                std::fs::write(dir.join("pyproject.toml"), "[project]\nname = 'q'\n").unwrap();
            }),
            ("a probed file made", |dir| {
                std::fs::write(dir.join("setup.cfg"), "[options]\n").unwrap();
            }),
            ("a folder made where none was", |dir| {
                std::fs::create_dir(dir.join("src")).unwrap();
            }),
            ("a .pth file removed", |dir| {
                std::fs::remove_file(dir.join("site/x.pth")).unwrap();
            }),
            ("a file added to a listed folder", |dir| {
                std::fs::write(dir.join("site/y.pth"), "/elsewhere\n").unwrap();
            }),
        ];
        if cfg!(unix) {
            changes.push(("a link retargeted", |dir| {
                std::fs::remove_file(dir.join("link.cfg")).unwrap();
                #[cfg(unix)]
                std::os::unix::fs::symlink("setup.cfg", dir.join("link.cfg")).unwrap();
            }));
        }
        for (what, change) in changes {
            settle();
            let request = saw(&dir, SystemTime::now(), &PATHS);
            assert!(holds(&request, &dir), "{what}: as the host saw it");
            assert!(holds(&request, &dir), "{what}: asked again");
            change(&dir);
            assert!(!holds(&request, &dir), "{what}: told");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The racily-clean rule, from the first ask on (bug 0832): what the host saw of a path changed
    /// less than two seconds before it began never holds, for a second change in the same tick of a
    /// coarse clock would leave the stamp as it was; settled, it does.
    #[test]
    fn what_the_host_saw_of_a_path_changed_just_before_it_began_does_not_hold() {
        let dir =
            std::env::temp_dir().join(format!("eess-py-derived-young-{}", std::process::id()));
        project(&dir);
        let young = saw(&dir, SystemTime::now(), &PATHS);
        assert!(!holds(&young, &dir), "from paths changed just before it");
        settle();
        assert!(
            !holds(&young, &dir),
            "never, however late it is asked: the host began when they were young"
        );
        assert!(
            holds(&saw(&dir, SystemTime::now(), &PATHS), &dir),
            "settled"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A host that stamped a path twice differently read it while it changed: never holds.
    #[test]
    fn what_a_host_stamped_twice_differently_does_not_hold() {
        let dir = std::env::temp_dir().join(format!("eess-py-derived-torn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pyproject.toml"), "[project]\n").unwrap();
        settle();
        let mut request = saw(&dir, SystemTime::now(), &[("pyproject.toml", "follow")]);
        assert!(holds(&request, &dir));
        let mut twice = request.clone();
        if let Some(Value::Array(seen)) = twice["derived"].get_mut("seen") {
            let mut other = seen[0].clone();
            other[2][1] = json!(other[2][1].as_u64().unwrap() + 1);
            seen.push(other);
        }
        assert!(!holds(&twice, &dir), "one path, two stamps");
        if let Some(Value::Object(derived)) = request.get_mut("derived") {
            derived.insert("torn".to_string(), json!(true));
        }
        assert!(!holds(&request, &dir), "said torn");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_derivation_that_is_not_one_is_refused_by_name() {
        let cwd = std::env::temp_dir().to_string_lossy().into_owned();
        let stamp = |kind: &str, len: i64| json!([kind, len, 0, 0, 0, 1, 1]);
        for (derived, said) in [
            (json!({ "torn": false, "seen": [] }), "`derived.at`"),
            (
                json!({ "at": -1.0, "torn": false, "seen": [] }),
                "no time since the epoch",
            ),
            (json!({ "at": 1.0, "seen": [] }), "`derived.torn`"),
            (json!({ "at": 1.0, "torn": false }), "`derived.seen`"),
            (
                json!({ "at": 1.0, "torn": false, "seen": [[3, "follow", null]] }),
                "not [path, how, stamp]",
            ),
            (
                json!({ "at": 1.0, "torn": false, "seen": [["a", "read", null]] }),
                "not [path, how, stamp]",
            ),
            (
                json!({ "at": 1.0, "torn": false, "seen": [["a", "follow", stamp("pipe", 1)]] }),
                "not one",
            ),
            (
                json!({ "at": 1.0, "torn": false, "seen": [["a", "follow", stamp("file", -1)]] }),
                "not one",
            ),
            (
                json!({ "at": 1.0, "torn": false, "seen": [["a", "follow", ["file", 1]]] }),
                "not one",
            ),
        ] {
            let mut request = Map::new();
            request.insert("derived".to_string(), derived);
            let refused = answer(&request, &cwd).unwrap_err();
            assert!(refused.contains(said), "{refused}");
        }
        assert!(answer(&Map::new(), &cwd).is_err());
    }
}
