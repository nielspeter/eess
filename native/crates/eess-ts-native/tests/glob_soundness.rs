//! eess-ts's exhaustive glob-evaluator check, replayed against the native evaluator
//! (`vacuity.rs`: `declared` builds the tree, `Ground::is_dead` judges it).
//!
//! The pool is recorded from `packages/ts/tests/core/glob-evaluator-soundness.test.ts`
//! (`native/conformance/cases/eess-ts/pools/glob-evaluator-soundness.json`, schema
//! `eess-property-pool/1`, recorded by `proto/conformance/trace/pool.config.mjs`): every expression
//! of at most three combinator nodes over {dead, live, opaque} with at most three free leaves, each
//! free leaf with its own index, the brute-force verdict over a four-element universe
//! (`alwaysEmpty`), a witness assignment when it is not empty, the tree eess builds with
//! `combineGlobs`/`negateGlobs`/`globNode`, and eess's own verdict.
//!
//! Per expression the native tree is built through the native construction rule, from the
//! expression written as a plan (`resideInFile`, `and`, `or`, `not`, and an opaque part for a
//! predicate that declares no glob), so the rule "a missing declaration becomes a retained opaque
//! leaf" is under test natively as well. Then:
//!   - construction: the native tree has the shape of eess's tree;
//!   - the brute force is redone here, and must give the recorded verdict and witness;
//!   - soundness: no expression the native evaluator calls dead can select something;
//!   - completeness: every expression that selects nothing for every assignment is called dead;
//!   - an empty node, which no combinator builds, is never dead.
//!
//!   cargo test --profile quick -p eess-ts-native --test glob_soundness -- --nocapture
//!   GLOB_POOL=<file> to read another pool.
#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
use std::path::PathBuf;
use std::time::Instant;

use eess_ts_native::project::{File, Project};
use eess_ts_native::reader::Facts;
use eess_ts_native::vacuity::{Ground, Kind, Tree, declared};
use serde_json::{Value, json};

const U: u32 = 0b1111;

fn pool_path() -> PathBuf {
    std::env::var("GLOB_POOL")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../conformance/cases/eess-ts/pools/glob-evaluator-soundness.json")
        })
}

/// The recorded expression as the plan a rule would write.
fn plan(e: &Value, live: &str, dead: &str) -> Value {
    let step = |name: &str, args: Vec<Value>| json!({ "chain": [{ "name": name, "args": args }] });
    match e["t"].as_str().unwrap_or_default() {
        "dead" => step("resideInFile", vec![json!(dead)]),
        "live" => step("resideInFile", vec![json!(live)]),
        "opaque" => json!({ "opaque": "a predicate that declares no glob" }),
        "not" => step("not", vec![plan(&e["c"][0], live, dead)]),
        op @ ("and" | "or") => step(
            op,
            vec![plan(&e["c"][0], live, dead), plan(&e["c"][1], live, dead)],
        ),
        other => panic!("expression kind {other}"),
    }
}

/// The native tree for a plan value: `None` where eess's `toTree` gives `undefined`.
fn native_tree(value: &Value) -> Option<Tree> {
    let step = value.get("chain")?.as_array()?.first()?;
    declared(step, "test")
}

/// The native tree written as the recording writes eess's.
fn shape(tree: &Tree, live: &str, dead: &str) -> Value {
    match tree {
        Tree::Node { all, children } => {
            json!({ "op": if *all { "all" } else { "any" }, "children": children.iter().map(|c| shape(c, live, dead)).collect::<Vec<_>>() })
        }
        Tree::Opaque => json!({ "opaque": true }),
        Tree::Site(site) => {
            let name = if site.glob == live {
                "live"
            } else if site.glob == dead {
                "dead"
            } else {
                "other"
            };
            let kind_ok = site.kind == Kind::FilePath;
            let mut out = json!({ "site": if kind_ok { name } else { "wrong kind" } });
            if !site.positive {
                out["polarity"] = json!("negative");
            }
            out
        }
    }
}

/// eess's tree as recorded, with an explicit positive polarity (what a double negation leaves) dropped.
fn normal(v: &Value) -> Value {
    match v {
        Value::Object(m) if m.get("polarity") == Some(&json!("positive")) => {
            let mut m = m.clone();
            m.remove("polarity");
            Value::Object(m)
        }
        Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (k.clone(), normal(x))).collect()),
        Value::Array(items) => Value::Array(items.iter().map(normal).collect()),
        other => other.clone(),
    }
}

/// The test's `truth`: plain set semantics over a four-element universe.
fn truth(e: &Value, env: &[u32]) -> u32 {
    match e["t"].as_str().unwrap_or_default() {
        "dead" => 0,
        "live" | "opaque" => env
            .get(e["i"].as_u64().unwrap() as usize)
            .copied()
            .unwrap_or(0),
        "not" => U & !truth(&e["c"][0], env),
        "and" => truth(&e["c"][0], env) & truth(&e["c"][1], env),
        "or" => truth(&e["c"][0], env) | truth(&e["c"][1], env),
        other => panic!("expression kind {other}"),
    }
}

/// The first assignment under which the expression selects something, in the test's order.
fn witness(e: &Value, free: usize) -> Option<Vec<u32>> {
    (0u32..1 << (4 * free))
        .map(|bits| (0..free).map(|j| (bits >> (4 * j)) & U).collect::<Vec<_>>())
        .find(|env| truth(e, env) != 0)
}

fn ground() -> Ground {
    // The test's universe: one file, `/repo/src/live.ts`, under a project at `/repo`.
    let file = File::read("/repo/src/live.ts".into(), Vec::new(), Facts::default());
    Ground::new(&Project {
        config_path: "/repo/tsconfig.json".into(),
        custom_conditions: Vec::new(),
        maps_paths: false,
        takes_js: eess_ts_native::project::TakesJs::NONE,
        roots: Vec::new(),
        brought_in: std::sync::Arc::default(),
        files: vec![file],
        held: None,
        exports: std::sync::OnceLock::new(),
        type_packages: Some(Vec::new()),
        read: 0,
        content: String::new(),
        text_keys: Vec::new(),
    })
}

#[test]
fn glob_evaluator_soundness() {
    let started = Instant::now();
    let doc: Value =
        serde_json::from_str(&std::fs::read_to_string(pool_path()).expect("the recorded pool"))
            .expect("pool json");
    assert_eq!(doc["schema"], "eess-property-pool/1");
    let (live, dead) = (
        doc["sites"]["live"]["glob"].as_str().unwrap(),
        doc["sites"]["dead"]["glob"].as_str().unwrap(),
    );
    assert_eq!(doc["sites"]["live"]["kind"], "file-path");
    assert_eq!(doc["sites"]["dead"]["kind"], "file-path");
    assert_eq!(
        doc["universe"]["filePaths"],
        json!(["/repo/src/live.ts"]),
        "the native ground below is built for this universe"
    );
    let ground = ground();
    let cases = doc["cases"].as_array().expect("cases");
    let (mut false_reds, mut missed, mut shape_differs, mut truth_differs, mut eess_differs) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut dead_count, mut empty_count) = (0usize, 0usize);
    for case in cases {
        let expr = case["expr"].as_str().unwrap_or_default();
        let e = &case["expression"];
        let free = case["freeLeaves"].as_u64().unwrap() as usize;
        let empty = case["alwaysEmpty"].as_bool().unwrap();
        // The brute force, redone.
        let w = witness(e, free);
        if w.is_none() != empty || (!empty && json!(w) != case["witness"]) {
            truth_differs.push(expr.to_string());
        }
        // The construction rule.
        let tree = native_tree(&plan(e, live, dead));
        let native_shape = tree
            .as_ref()
            .map(|t| shape(t, live, dead))
            .unwrap_or(Value::Null);
        if native_shape != normal(&case["globTree"]) {
            shape_differs.push(expr.to_string());
        }
        // The verdict: a rule that declares no glob has nothing to fault.
        let is_dead = tree.as_ref().is_some_and(|t| ground.is_dead(t));
        if is_dead != case["dead"].as_bool().unwrap() {
            eess_differs.push(expr.to_string());
        }
        dead_count += usize::from(is_dead);
        empty_count += usize::from(empty);
        if is_dead && !empty {
            false_reds.push(expr.to_string());
        }
        if !is_dead && empty {
            missed.push(expr.to_string());
        }
    }
    let empty_nodes_dead = [true, false].iter().any(|all| {
        ground.is_dead(&Tree::Node {
            all: *all,
            children: Vec::new(),
        })
    });
    println!(
        "pool {}: checked {} (recorded {}), {} skipped over three free leaves; always empty {empty_count}; native dead {dead_count}; false reds {}; missed {}; construction differs {}; brute force differs {}; native differs from eess {}; empty node dead {empty_nodes_dead}; {:.2} s",
        doc["enumerated"],
        cases.len(),
        doc["checked"],
        doc["skippedOverThreeFreeLeaves"],
        false_reds.len(),
        missed.len(),
        shape_differs.len(),
        truth_differs.len(),
        eess_differs.len(),
        started.elapsed().as_secs_f64()
    );
    // Guard the guard: a pool that recorded nothing would pass trivially.
    assert!(
        cases.len() > 4000,
        "the pool holds {} expressions",
        cases.len()
    );
    assert_eq!(doc["checked"].as_u64(), Some(cases.len() as u64));
    assert!(
        truth_differs.is_empty(),
        "the brute force here disagrees with the recorded one: {:?}",
        &truth_differs[..truth_differs.len().min(20)]
    );
    assert!(
        shape_differs.is_empty(),
        "the native tree differs from eess's: {:?}",
        &shape_differs[..shape_differs.len().min(20)]
    );
    assert!(
        false_reds.is_empty(),
        "unsound: called dead though it can select something: {:?}",
        &false_reds[..false_reds.len().min(20)]
    );
    assert!(
        missed.is_empty(),
        "incomplete: selects nothing yet not called dead: {:?}",
        &missed[..missed.len().min(20)]
    );
    assert!(
        eess_differs.is_empty(),
        "native verdict differs from eess's: {:?}",
        &eess_differs[..eess_differs.len().min(20)]
    );
    assert!(!empty_nodes_dead, "an empty node is called dead");
}
