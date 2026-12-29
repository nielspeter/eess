//! A whole source file's walk, rebuilt natively, against ts-morph's `sourceFile.getDescendants()` as
//! recorded in `native/conformance/cases/ts-walk/walks.json` (`node proto/conformance/record/ts-walk.mjs`):
//! each node's kind, full start, start, end, parent and walk parent (the node whose `getChildren()`
//! holds it: what the native view's `getChildren()` and roles read, finding 4413). What
//! `getElementName` and `comment()` read off a node is this, so a body match is named from it
//! (finding 3925). Every file must come out identical, node for node, or be declined by a reason
//! listed in `DECLINED`.

use std::path::Path;

use serde_json::Value;

/// Files this engine declines to rebuild, by the reason it gives: never a guess. None since
/// finding 4940 rebuilt a dotted namespace name (`forms/dotted-namespace.ts`, declined before).
const DECLINED: [(&str, &str); 0] = [];

/// A node as recorded: kind, full start, start, end, parent, walk parent.
type Node = (String, u64, u64, u64, Option<u64>, Option<u64>);

#[test]
fn every_recorded_file_walks_as_ts_morph_walks_it() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/ts-walk/walks.json");
    let text = std::fs::read_to_string(&path).expect("the recorded walks");
    let recorded: Value = serde_json::from_str(&text).expect("JSON");
    let (mut identical, mut declined, mut nodes) = (0, 0, 0);
    let mut differing: Vec<String> = Vec::new();
    for file in recorded["files"].as_array().expect("files") {
        let name = file["name"].as_str().expect("name");
        let source = file["text"].as_str().expect("text");
        let wanted: Vec<Node> = file["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .map(|n| {
                (
                    n[0].as_str().expect("kind").to_string(),
                    n[1].as_u64().expect("pos"),
                    n[2].as_u64().expect("start"),
                    n[3].as_u64().expect("end"),
                    n[4].as_u64(),
                    n[5].as_u64(),
                )
            })
            .collect();
        let file_name = if name.ends_with(".json") {
            "f.json"
        } else if name.ends_with('x') {
            "f.tsx"
        } else {
            "f.ts"
        };
        match eess_ts_native::ts_kinds::file_tree(file_name, source) {
            Err(reason) => {
                declined += 1;
                if !DECLINED.contains(&(name, reason.as_str())) {
                    differing.push(format!("{name}: declined, not listed: {reason}"));
                }
            }
            Ok(tree) => {
                let got: Vec<Node> = tree
                    .nodes
                    .iter()
                    .enumerate()
                    .map(|(i, n)| {
                        (
                            n.kind.to_string(),
                            u64::from(n.pos),
                            u64::from(n.start),
                            u64::from(n.end),
                            n.parent.map(|p| p as u64),
                            tree.walk_parent(i).map(|p| p as u64),
                        )
                    })
                    .collect();
                let differs = |i: usize| wanted.get(i) != got.get(i);
                match (0..wanted.len().max(got.len())).find(|&i| differs(i)) {
                    None => {
                        identical += 1;
                        nodes += got.len();
                    }
                    Some(at) => differing.push(format!(
                        "{name}: node {at} of {} (native {}): native {:?}, ts-morph {:?}; before: {:?}",
                        wanted.len(),
                        got.len(),
                        got.get(at),
                        wanted.get(at),
                        wanted.get(at.saturating_sub(2)..at)
                    )),
                }
            }
        }
    }
    println!(
        "ts-walk: {identical} files identical, {nodes} nodes, {declined} declined, {} differing",
        differing.len()
    );
    for d in &differing {
        println!("  {d}");
    }
    assert!(identical > 0, "no file was compared");
    assert!(differing.is_empty(), "{} file(s) differ", differing.len());
}

/// What a JSDoc tag holds that this engine does not read, most of it read by TypeScript with an
/// error, is declined by its name (bug 1140): never a walk with something missing.
#[test]
fn a_jsdoc_tag_this_engine_does_not_read_is_declined_by_name() {
    const CLAUSE: &str = "a JSDoc @import whose clause is no import's";
    const MODULE: &str = "a JSDoc @import whose module is no string";
    const ATTRIBUTES: &str = "a JSDoc @import whose attributes are no import's";
    for (comment, reason) in [
        // Prose, as in TypeScript's own `lib.dom.d.ts`.
        ("the @import at-rule of a style sheet", CLAUSE),
        ("@import type { A } from './a.js'", CLAUSE),
        ("@import * from './a.js'", CLAUSE),
        ("@import * as class from './a.js'", CLAUSE),
        ("@import A, B from './a.js'", CLAUSE),
        ("@import { A B } from './a.js'", CLAUSE),
        ("@import { 'a b' } from './a.js'", CLAUSE),
        ("@import { A as } from './a.js'", CLAUSE),
        ("@import { A } './a.js'", CLAUSE),
        ("@import", MODULE),
        ("@import { A } from a", MODULE),
        ("@import { A } from './a.js", MODULE),
        ("@import { A } from './a.js' with x", ATTRIBUTES),
        (
            "@import { A } from './a.js' with { type 'json' }",
            ATTRIBUTES,
        ),
        (
            "@import { A } from './a.js' with { type: json }",
            ATTRIBUTES,
        ),
        (
            "@param {A // what\n | B} a",
            "a JSDoc type with a comment in it",
        ),
        (
            "@param {(a = 1) => void} a",
            "a JSDoc type with an expression in it",
        ),
        (
            "@param {{ [a + b]: A }} a",
            "a JSDoc type with an expression in it",
        ),
        (
            "@param {`${A} a",
            "a JSDoc type with an unclosed literal in it",
        ),
        (
            "@param {'abc} a",
            "a JSDoc type with an unclosed literal in it",
        ),
        (
            "@param {`abc} a",
            "a JSDoc type with an unclosed literal in it",
        ),
        (
            "@param {(...a, @b c: A) => void} d",
            "a JSDoc type with a decorator in it",
        ),
        (
            "@param {(...a 'b': A) => void} c",
            "a JSDoc type with tokens TypeScript passes over in it",
        ),
        (
            "@param {{ get a() { return 1 } }} b",
            "a JSDoc type with a block in it",
        ),
        (
            "@param {string} [a=<div>] b",
            "a JSDoc parameter whose default reads otherwise as JSX",
        ),
        (
            "@template {A} static B a",
            "a JSDoc template parameter with a modifier inside a body",
        ),
        (
            "@template [T] a",
            "a bracketed JSDoc template parameter with no default",
        ),
        (
            "@template [T=string a",
            "a JSDoc template parameter whose `[` is not closed",
        ),
    ] {
        let text = format!("/** {comment} */\nexport const a = 1\n");
        let declined = eess_ts_native::ts_kinds::file_tree("f.js", &text).err();
        assert_eq!(declined.as_deref(), Some(reason), "{comment}");
    }
}
