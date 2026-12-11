//! `diskSet(project)`'s walk is held for the host until it gives it back (findings 5323, 5350):
//! eess-ts walked a project once and answered every glob from that walk while the project lived.
//! The walks are the process's, not a handle's: a host's function the engine calls back asks
//! through the next handle, a handle's `clear()` keeps them (eess-ts's `clearRegisteredCaches` kept
//! its disk sets), and no count of other projects lets one go.
use std::path::Path;
use std::sync::Mutex;

use eess_seam::Engine;
use serde_json::{Value, json};

use crate::support::{request, scratch};

/// The walks are the process's: the tests that count them take turns.
static COUNTED: Mutex<()> = Mutex::new(());

fn said(answer: &str) -> Value {
    let answer: Value = serde_json::from_str(answer).unwrap();
    assert_eq!(answer["exit"], 0, "{answer}");
    serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap()
}

/// A repository holding a project `apps/api` (its tsconfig's path) and one TypeScript file elsewhere.
fn repo(dir: &Path) -> String {
    std::fs::create_dir_all(dir.join("apps/api/src")).unwrap();
    std::fs::create_dir_all(dir.join("apps/legacy/src")).unwrap();
    std::fs::write(dir.join("package.json"), r#"{"name":"repo"}"#).unwrap();
    std::fs::write(dir.join("apps/api/src/a.ts"), "export const a = 1\n").unwrap();
    std::fs::write(dir.join("apps/legacy/src/old.ts"), "export const o = 1\n").unwrap();
    let tsconfig = dir.join("apps/api/tsconfig.json");
    std::fs::write(&tsconfig, r#"{"include":["src"]}"#).unwrap();
    tsconfig.to_string_lossy().into_owned()
}

/// The project walked and held on `engine`: its number.
fn hold(engine: &Engine, tsconfig: &str) -> u64 {
    let r = request("eess-ts", "diskSet", None, json!({ "tsconfig": tsconfig }));
    let line = said(&engine.judge(&r.to_string()));
    assert_eq!(line["exhaustion"], Value::Null, "{line}");
    line["diskSet"].as_u64().unwrap()
}

/// `diskSet(project).classify(glob)` of the walk held as `held`, asked on `engine`.
fn classify(engine: &Engine, cwd: &Path, tsconfig: &str, held: u64, glob: &str) -> String {
    let r = request(
        "eess-ts",
        "call",
        Some(cwd),
        json!({ "function": "diskSet", "args": [tsconfig, [glob], [], held] }),
    );
    let line = said(&engine.judge(&r.to_string()));
    line["value"]["classify"][0].as_str().unwrap().to_string()
}

/// The walk held as `held` given back, asked bare (no working directory), as a finalizer asks it:
/// how many walks are held after.
fn release(engine: &Engine, held: u64) -> u64 {
    let r = request("eess-ts", "release", None, json!({ "diskSet": held }));
    let line = said(&engine.judge(&r.to_string()));
    assert_eq!(line["ok"], true, "{line}");
    line["held"].as_u64().unwrap()
}

#[test]
fn a_project_s_walk_is_held_across_handles_clears_and_other_projects_until_given_back() {
    let _turn = COUNTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = scratch("disk-sets");
    let tsconfig = repo(&dir);
    // The handle a rule judges on, and the next, which a function it calls back asks through.
    let (outer, inner) = (Engine::new(), Engine::new());
    let first = hold(&outer, &tsconfig);
    assert_eq!(
        classify(&outer, &dir, &tsconfig, first, "apps/later/**"),
        "absent"
    );
    std::fs::create_dir_all(dir.join("apps/later")).unwrap();
    std::fs::write(dir.join("apps/later/x.ts"), "export const x = 1\n").unwrap();
    // From another call depth: the first walk's answer.
    assert_eq!(
        classify(&inner, &dir, &tsconfig, first, "apps/later/*.ts"),
        "absent"
    );
    // After more projects than any bound the walks had (8).
    let others: Vec<u64> = (0..12).map(|_| hold(&outer, &tsconfig)).collect();
    assert_eq!(
        classify(&outer, &dir, &tsconfig, first, "apps/later/x.ts"),
        "absent"
    );
    // After `clearNative()`, which clears and drops every handle: a new one asks.
    outer.clear().unwrap();
    inner.clear().unwrap();
    let fresh = Engine::new();
    assert_eq!(
        classify(&fresh, &dir, &tsconfig, first, "apps/later/**/*.ts"),
        "absent"
    );
    // Another project of the same tsconfig is walked now, and sees the file.
    assert_eq!(
        classify(&fresh, &dir, &tsconfig, others[0], "apps/later/**"),
        "holds-typescript"
    );
    // Given back, each walk goes; giving one back twice is no error.
    let before = release(&fresh, first);
    for held in &others {
        release(&inner, *held);
    }
    let after = release(&fresh, first);
    assert_eq!(after + 12, before);
    // A number given back names no walk: asked again, it is walked now.
    assert_eq!(
        classify(&fresh, &dir, &tsconfig, first, "apps/later/**"),
        "holds-typescript"
    );
    assert_eq!(release(&fresh, first), after);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A host that holds and gives back many projects' walks ends holding none of them.
#[test]
fn walks_given_back_are_let_go() {
    let _turn = COUNTED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let dir = scratch("disk-sets-many");
    let tsconfig = repo(&dir);
    let engine = Engine::new();
    let held: Vec<u64> = (0..200).map(|_| hold(&engine, &tsconfig)).collect();
    let mut distinct = held.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), held.len());
    let most = release(&engine, 0);
    for h in &held {
        release(&engine, *h);
    }
    let left = release(&engine, 0);
    assert_eq!(left + 200, most);
    std::fs::remove_dir_all(&dir).unwrap();
}
