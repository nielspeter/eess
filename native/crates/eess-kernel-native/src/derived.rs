//! What a host derived from the disk itself, judged by the family's rule for a read (bugs 0797 and
//! 0832): a dialect-free question any host may ask (eess-py's host of its project's roots and its
//! interpreter's environment, which it derives in Python, [ADR-026](../../../../adr/026-eess-py-reads-its-environment-from-the-interpreter.md);
//! eess-ts's of a tsconfig's options, bug 0834). The host stamps each path before it reads it, as
//! the door does: what it saw. The kernel judges those stamps as it judges a read of its own
//! ([`Fingerprint::seen`], [`Fingerprint::holds`]): each against the disk as it is now, the
//! racily-clean rule included. Nothing is kept: every ask brings its stamps, so no record lost or
//! never had is taken as "unchanged".
//!
//!   `{"dialect": "eess", "op": "derived", "cwd", "derived": {"at": <seconds since the epoch>,
//!   "torn": bool, "seen": [[path, "follow" | "unfollowed" | "listed", stamp | null]…]}}` →
//!   `{"holds": bool}`
//!
//! A stamp is `[kind, length, modified, changed, inode, device]` as [`Stamp`] holds it: `kind` one of
//! `"file"`, `"folder"`, `"link"`, `"other"`; `modified` and `changed` each `[seconds, nanoseconds]`
//! since the epoch (`modified` `null` where the file system keeps none); `inode` and `device` decimal
//! strings, so a host whose numbers stop at 2^53 (JavaScript's) writes each exactly. `null` where
//! nothing was there.
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::door::{Fingerprint, Seen};
use crate::stamp::{Kind, Stamp};

/// A time as `[seconds, nanoseconds]` since the epoch, the seconds before it where negative (as
/// `stat` gives them: the nanoseconds always forward).
fn time_of(value: &Value) -> Option<(i64, i64)> {
    let parts = value.as_array().filter(|parts| parts.len() == 2)?;
    let nanos = parts[1]
        .as_i64()
        .filter(|n| (0..1_000_000_000).contains(n))?;
    Some((parts[0].as_i64()?, nanos))
}

/// `(seconds, nanoseconds)` since the epoch as a [`SystemTime`].
fn system_time((seconds, nanos): (i64, i64)) -> Option<SystemTime> {
    let since = Duration::from_secs(seconds.unsigned_abs());
    let at = if seconds < 0 {
        UNIX_EPOCH.checked_sub(since)?
    } else {
        UNIX_EPOCH.checked_add(since)?
    };
    at.checked_add(Duration::from_nanos(u64::try_from(nanos).ok()?))
}

/// The stamp a host took, as `seen` carries it; `Ok(None)` where it saw nothing there.
fn stamp_of(value: &Value) -> Result<Option<Stamp>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let not_one = || format!("`derived.seen` holds the stamp {value}, not one");
    let parts = value
        .as_array()
        .filter(|parts| parts.len() == 6)
        .ok_or_else(not_one)?;
    let kind = match parts[0].as_str() {
        Some("file") => Kind::File,
        Some("folder") => Kind::Folder,
        Some("link") => Kind::Link,
        Some("other") => Kind::Other,
        _ => return Err(not_one()),
    };
    let decimal = |at: usize| {
        parts[at]
            .as_str()
            .and_then(|text| text.parse::<u64>().ok())
            .ok_or_else(not_one)
    };
    let modified = match &parts[2] {
        Value::Null => None,
        time => Some(time_of(time).and_then(system_time).ok_or_else(not_one)?),
    };
    Ok(Some(Stamp {
        kind,
        len: parts[1].as_u64().ok_or_else(not_one)?,
        modified,
        changed: time_of(&parts[3]).ok_or_else(not_one)?,
        inode: decimal(4)?,
        device: decimal(5)?,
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
    #[expect(
        clippy::disallowed_methods,
        reason = "the stamps a host took itself, judged by the door's rule: the op that asks (bug 0832)"
    )]
    let fingerprint = Fingerprint::seen(at, torn, seen);
    Ok(fingerprint)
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
        std::thread::sleep(crate::stamp::RACY + Duration::from_millis(200));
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
        let pair = |at: SystemTime| {
            let since = at.duration_since(UNIX_EPOCH).unwrap();
            json!([since.as_secs(), since.subsec_nanos()])
        };
        json!([
            kind,
            stamp.len,
            stamp.modified.map_or(Value::Null, pair),
            [stamp.changed.0, stamp.changed.1],
            stamp.inode.to_string(),
            stamp.device.to_string()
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

    /// `link.cfg` made to name `setup.cfg` in place of `pyproject.toml`.
    fn relink(dir: &Path) {
        std::fs::remove_file(dir.join("link.cfg")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("setup.cfg", dir.join("link.cfg")).unwrap();
    }

    /// Bugs 0797 and 0832: what the host saw holds while the disk is as it saw it, and only then: a
    /// manifest edited, a probed file made, a folder made where it saw none (no listing of its parent
    /// needed), a `.pth` file removed, a file added to a listed folder, a link retargeted each make it not hold, however often the
    /// engine was asked before.
    #[test]
    fn what_the_host_saw_holds_until_a_path_it_stamped_changes() {
        let dir = std::env::temp_dir().join(format!("eess-kernel-derived-{}", std::process::id()));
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
            changes.push(("a link retargeted", relink));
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
            std::env::temp_dir().join(format!("eess-kernel-derived-young-{}", std::process::id()));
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
        let dir =
            std::env::temp_dir().join(format!("eess-kernel-derived-torn-{}", std::process::id()));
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
        let stamp = |kind: &str, len: i64| json!([kind, len, [0, 0], [0, 0], "1", "1"]);
        let with = |modified: Value, inode: Value| json!(["file", 1, modified, [0, 0], inode, "1"]);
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
            (
                json!({ "at": 1.0, "torn": false, "seen": [["a", "follow", with(json!(0), json!("1"))]] }),
                "not one",
            ),
            (
                json!({ "at": 1.0, "torn": false, "seen": [["a", "follow", with(json!([0, 1_000_000_000]), json!("1"))]] }),
                "not one",
            ),
            (
                json!({ "at": 1.0, "torn": false, "seen": [["a", "follow", with(json!([0, 0]), json!(1))]] }),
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
