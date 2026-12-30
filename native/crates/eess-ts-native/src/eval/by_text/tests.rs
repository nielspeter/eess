//! What is told of an import glob that starts with a dot, and of whom a predicate written by hand is
//! asked because of it (bug 1181), over a project held in memory.
use serde_json::{Value, json};

use super::super::held::{Held, step};

/// The project, in the order its files are judged. `./in/../legacy-api.js` goes into a folder and out.
const FILES: [(&str, &str); 7] = [
    (
        "/p/src/db/types.ts",
        "import type { page } from '../ui/page.js'\nexport type Page = typeof page\n",
    ),
    ("/p/src/db/client.ts", "export const b = 1\n"),
    ("/p/src/ui/legacy-api.ts", "export const a = 1\n"),
    ("/p/src/ui/widgets/index.ts", "export const w = 1\n"),
    (
        "/p/src/ui/list.ts",
        "import { a } from './legacy-api.js'\nexport const list = a\n",
    ),
    (
        "/p/src/ui/page.ts",
        "import { a } from './legacy-api.js'\nimport { b } from '../db/client.js'\nimport { w } from './widgets'\nexport const page = [a, b, w]\n",
    ),
    (
        "/p/src/ui/round.ts",
        "import { a } from './in/../legacy-api.js'\nexport const round = a\n",
    ),
];

/// A rule judged: what it found, and the files a predicate written by hand was asked of, in order.
struct Judged {
    found: Vec<Value>,
    asked: Vec<String>,
}

impl Judged {
    /// Each finding's message.
    fn messages(&self) -> Vec<&str> {
        self.found
            .iter()
            .map(|v| v["message"].as_str().unwrap())
            .collect()
    }
    /// The globs that its one finding, about the rule itself, says to write.
    #[track_caller]
    fn told(&self) -> Vec<String> {
        let messages = self.messages();
        assert!(
            matches!(messages.as_slice(), [one] if one.contains("passes over the import it is written for")),
            "{messages:?}"
        );
        assert_eq!(self.found[0]["bypassFilters"], true, "{messages:?}");
        to_write(&self.found[0])
    }
}

/// The globs a finding's remedy gives: what it quotes, after the path they are to name.
fn to_write(found: &Value) -> Vec<String> {
    let remedy = found["suggestion"].as_str().unwrap();
    let quoted = remedy.split('"').skip(1).step_by(2);
    quoted.skip(1).map(ToString::to_string).collect()
}

/// `modules(p)` with `steps`; a predicate written by hand answers `test` of each file's path.
fn judged_with(steps: Vec<Value>, test: impl Fn(&str) -> Value) -> Judged {
    let mut asked = Vec::new();
    let host = |call: String| -> Result<String, String> {
        let call: Value = serde_json::from_str(&call).unwrap();
        let elements = call["elements"].as_array().unwrap();
        let paths = elements.iter().map(|of| of["file"].as_str().unwrap());
        let results: Vec<Value> = paths.clone().map(&test).collect();
        asked.extend(paths.map(|path| path.replace("/p/", "")));
        Ok(json!({ "results": results }).to_string())
    };
    let held = Held {
        on_disk: false,
        root: "/p",
        options: &json!({}),
        files: FILES.map(|(path, text)| (path.to_string(), text)).to_vec(),
    };
    let found = held.found(steps, host);
    Judged { found, asked }
}

fn judged(steps: Vec<Value>) -> Judged {
    judged_with(steps, |path| panic!("no predicate is asked of {path}"))
}

/// `.should().<condition>(...globs)` over every module.
fn each_module(condition: &str, globs: &Value) -> Judged {
    judged(vec![step("should", &json!([])), step(condition, globs)])
}

/// The same over `src/ui/list.ts` alone, whose one import is `./legacy-api.js`.
fn the_list(condition: &str, globs: &Value) -> Judged {
    judged(vec![
        step("that", &json!([])),
        step("resideInFile", &json!(["**/list.ts"])),
        step("should", &json!([])),
        step(condition, globs),
    ])
}

/// `.that().satisfy(predicate)… .should().notExist()`.
fn no_module(predicates: &[Value]) -> Vec<Value> {
    let mut steps = vec![step("that", &json!([]))];
    for predicate in predicates {
        steps.push(step("satisfy", &json!([predicate])));
    }
    steps.extend([
        step("expectEmpty", &json!([])),
        step("should", &json!([])),
        step("notExist", &json!([])),
    ]);
    steps
}

fn chain(name: &str, args: &Value) -> Value {
    json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": args }] })
}

const LEGACY: [&str; 2] = ["**/legacy*", "src/ui/legacy*"];
const NO_LEGACY: [&str; 2] = ["!**/legacy*", "!src/ui/legacy*"];

/// Each glob is green over the import it is written for, and says so; each glob it offers in its place finds
/// that import, so what is told can be done.
#[test]
fn a_glob_that_passes_over_an_import_offers_globs_that_find_it() {
    for (glob, write, line) in [
        ("./legacy*", &LEGACY[..], "list.ts imports"),
        // The file's own extension, for the `.js` an import writes and for none.
        (
            "./legacy-api.js",
            &["**/legacy-api.ts", "src/ui/legacy-api.ts"],
            "list.ts imports",
        ),
        (
            "../db/*.js",
            &["**/db/*.ts", "src/db/*.ts"],
            "page.ts imports",
        ),
        // A folder's own file.
        (
            "./widgets",
            &["**/widgets/index.ts", "src/ui/widgets/index.ts"],
            "page.ts imports",
        ),
        // With no name in it, it stands for the folder of the module: `**/*.ts` is every import.
        ("./*.js", &["src/ui/*.ts"], "list.ts imports"),
        // No path has a `..`, so nothing written so names the file: the file itself is offered.
        (
            "./in/../legacy*",
            &["src/ui/legacy-api.ts"],
            "round.ts imports",
        ),
    ] {
        assert_eq!(
            each_module("notImportFrom", &json!([glob])).told(),
            write,
            "{glob}"
        );
        for way in write {
            let found = each_module("notImportFrom", &json!([way]));
            let forbidden = format!("which matches forbidden [{way}]");
            assert!(
                found
                    .messages()
                    .iter()
                    .any(|m| m.starts_with(line) && m.ends_with(&forbidden)),
                "{way}: {:?}",
                found.messages()
            );
        }
    }
}

/// It names the first import, where that leads, and how many there are; each glob is told once, though two
/// conditions of the rule hold it.
#[test]
fn a_glob_is_told_once_with_the_import_it_passes_over() {
    let found = judged(vec![
        step("should", &json!([])),
        step("notImportFrom", &json!(["./legacy*", "../db/*"])),
        step("andShould", &json!([])),
        step("notImportFrom", &json!(["./legacy*"])),
    ]);
    let messages = found.messages();
    let [legacy, db] = messages.as_slice() else {
        panic!("{messages:?}")
    };
    assert!(
        legacy.contains("src/ui/list.ts:1 imports \"./legacy-api.js\", which leads to \"src/ui/legacy-api.ts\", and \"./legacy*\" is matched against that path and not against the text (2 imports are passed over so)"),
        "{legacy}"
    );
    assert!(
        db.contains("src/ui/page.ts:2 imports \"../db/client.js\", which leads to \"src/db/client.ts\", and \"../db/*\" is matched against that path and not against the text (1 import is passed over so)"),
        "{db}"
    );
}

/// A `!` leaves out what it is written for, and by the path it leaves out nothing: a condition that such an
/// import meets is told, and written as told it reports the import.
#[test]
fn a_condition_that_an_import_meets_past_a_bang_is_told() {
    for condition in ["onlyImportFrom", "dependOn"] {
        assert_eq!(
            the_list(condition, &json!(["!./legacy*"])).told(),
            NO_LEGACY,
            "{condition}"
        );
        for way in NO_LEGACY {
            let found = the_list(condition, &json!([way]));
            let messages = found.messages();
            assert!(
                matches!(messages.as_slice(), [one] if one.starts_with("list.ts ") && one.ends_with(&format!("[{way}]"))),
                "{condition} {way}: {messages:?}"
            );
        }
    }
    // Another glob answers for the import. `dependOn()` asks for one import that any of them names, so it is right.
    let beside = json!(["!./legacy*", "**/ui/**"]);
    assert_eq!(the_list("dependOn", &beside).messages(), [""; 0]);
    // `onlyImportFrom()` would let every import through (bug 1260). Of the two steps that it is told to be, the second is told
    // what to write for the path.
    let only = the_list("onlyImportFrom", &beside);
    assert!(
        matches!(only.messages().as_slice(), [one] if one.contains("takes nothing out")),
        "{:?}",
        only.messages()
    );
    let two_steps = judged(vec![
        step("that", &json!([])),
        step("resideInFile", &json!(["**/list.ts"])),
        step("should", &json!([])),
        step("onlyImportFrom", &json!(["**/ui/**"])),
        step("andShould", &json!([])),
        step("notImportFrom", &json!(["./legacy*"])),
    ]);
    assert_eq!(two_steps.told(), LEGACY);
}

/// `onlyHaveTypeImportsFrom()` is about the imports of a value: one of a type is as the rule wants it, and
/// nothing is told of it.
#[test]
fn a_type_import_is_never_passed_over_by_the_rule_that_asks_for_one() {
    assert_eq!(
        the_list("onlyHaveTypeImportsFrom", &json!(["./legacy*"])).told(),
        LEGACY
    );
    // `src/db/types.ts` imports the type of `../ui/page.js`.
    let typed = each_module("onlyHaveTypeImportsFrom", &json!(["../ui/*"]));
    assert_eq!(typed.messages(), [""; 0]);
    assert_eq!(
        each_module("notImportFrom", &json!(["../ui/*"])).told(),
        ["**/ui/*", "src/ui/*"]
    );
}

/// A rule that reports the import already is told nothing more: its finding holds the glob to write, where
/// one of its globs is written as that import is.
#[test]
fn a_finding_of_the_import_itself_has_the_glob_to_write() {
    for (condition, says) in [
        ("onlyImportFrom", "which does not match any of [./legacy*]"),
        ("dependOn", "[./legacy*]"),
    ] {
        let found = the_list(condition, &json!(["./legacy*"]));
        let messages = found.messages();
        assert!(
            matches!(messages.as_slice(), [one] if one.ends_with(says)),
            "{messages:?}"
        );
        assert_eq!(to_write(&found.found[0]), LEGACY, "{condition}");
        // Written as no import of the module is: there is nothing to write in its place.
        for other in ["./gone*", "../legacy*"] {
            let found = the_list(condition, &json!([other]));
            assert_eq!(found.found.len(), 1, "{condition} {other}");
            assert_eq!(found.found[0]["suggestion"], Value::Null, "{other}");
        }
    }
}

/// A module that the rule leaves out for its glob's sake alone is told, however the predicate is written, and
/// once for a glob in either of two; a rule that selects the module by another glob is judged on it.
#[test]
fn a_module_left_out_by_the_glob_of_a_predicate_is_told() {
    let imports = |globs: &Value| chain("importFrom", globs);
    let legacy = imports(&json!(["./legacy*"]));
    assert_eq!(
        judged(no_module(std::slice::from_ref(&legacy))).told(),
        LEGACY
    );
    let either = chain("or", &json!([legacy, legacy]));
    assert_eq!(judged(no_module(&[either])).told(), LEGACY);
    let but = chain("not", &json!([imports(&json!(["!./legacy*"]))]));
    assert_eq!(judged(no_module(&[but])).told(), NO_LEGACY);
    // Left out whatever the glob says, for the other predicate: nothing hangs on the glob.
    let db = chain("resideInFolder", &json!(["**/db/**"]));
    assert_eq!(judged(no_module(&[db, legacy])).messages(), [""; 0]);
    let selected = judged(vec![
        step("that", &json!([])),
        step("importFrom", &json!(["./legacy*", "**/legacy*"])),
        step("should", &json!([])),
        step("notImportFrom", &json!(["**/db/**"])),
    ]);
    assert_eq!(
        selected.messages(),
        ["page.ts imports \"/p/src/db/client.ts\" which matches forbidden [**/db/**]"]
    );
}

/// A predicate written by hand, after the glob: asked of the modules that reach it by the path and of those
/// that reach it by the text, of each once and of no other, for what is told hangs on its answer.
#[test]
fn a_predicate_written_by_hand_is_asked_of_the_modules_the_text_would_let_through() {
    let by_hand = json!({ "host": 0, "description": "by hand", "predicate": true });
    let rule = |globs: Value| no_module(&[chain("importFrom", &globs), by_hand.clone()]);
    // `types.ts` by the path of `**/ui/page.ts`, the two others by the text of `./legacy*`.
    let both = json!(["./legacy*", "**/ui/page.ts"]);
    let reached = ["src/db/types.ts", "src/ui/list.ts", "src/ui/page.ts"];
    let takes_none = judged_with(rule(both.clone()), |_| json!(false));
    assert_eq!(takes_none.asked, reached);
    assert_eq!(takes_none.messages(), [""; 0]);
    let takes_ui = judged_with(rule(both.clone()), |path| json!(path.contains("/ui/")));
    assert_eq!(takes_ui.asked, reached);
    assert_eq!(takes_ui.told(), LEGACY);
    // The two as one predicate, `not(or(not(…), not(…)))`: the same modules, and the same said.
    let [glob, hand] =
        [chain("importFrom", &both), by_hand.clone()].map(|of| chain("not", &json!([of])));
    let one = chain("not", &json!([chain("or", &json!([glob, hand]))]));
    let as_one = judged_with(no_module(&[one]), |path| json!(path.contains("/ui/")));
    assert_eq!(as_one.asked, reached);
    assert_eq!(as_one.told(), LEGACY);
    // Two globs that name one import ask no module twice.
    let two = judged_with(rule(json!(["./legacy*", "./legacy-api*"])), |_| {
        json!(false)
    });
    assert_eq!(two.asked, ["src/ui/list.ts", "src/ui/page.ts"]);
    // With no such glob, only those the rule's own reading brings to it.
    let by_path = judged_with(rule(json!(["**/ui/page.ts"])), |_| json!(false));
    assert_eq!(by_path.asked, ["src/db/types.ts"]);
}

/// One that cannot judge a module the text would let through leaves the glob in doubt, and in doubt it is
/// told: silence would say that the predicate left the module out.
#[test]
fn a_module_that_a_predicate_cannot_judge_is_told_of() {
    let unsure =
        json!({ "host": 0, "description": "by hand", "predicate": true, "undecided": true });
    let cause = json!([{ "file": "a.md", "line": 1, "element": "a", "message": "cannot tell" }]);
    let rule = no_module(&[chain("importFrom", &json!(["./legacy*"])), unsure]);
    let found = judged_with(rule, |_| cause.clone());
    assert_eq!(found.asked, ["src/ui/list.ts", "src/ui/page.ts"]);
    assert_eq!(found.told(), LEGACY);
}
