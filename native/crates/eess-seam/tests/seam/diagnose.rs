//! eess-ts's `diagnose(rules, project?)` over the seam (finding 4675), driven from Rust: a closure is
//! the host, answering each rule's methods as `diagnose.ts` reads them; the projects are the
//! engine's. Every request, call and answer is checked against `eess-plan-1.schema.json`.
use std::path::Path;

use eess_seam::Engine;
use serde_json::{Value, json};

use crate::support::schema::Schema;
use crate::support::{request, scratch, ts_project};

fn schema() -> Schema {
    Schema::read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/eess-plan-1.schema.json"),
    )
}

fn project_plan() -> Value {
    json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] })
}

/// A `globs()` tree of one selector site that can match nothing.
fn dead_tree() -> Value {
    json!([{ "op": "any", "children": [{
        "glob": "**/nowhere-at-all/**", "kind": "file-path", "polarity": "positive",
        "position": "selector", "origin": "resideInFile(\"**/nowhere-at-all/**\")",
    }] }])
}

/// `diagnose()` of `rules` rules over `targets`, the host answering `answer(rule, method)`; the
/// answer and the calls, in order.
fn diagnosed(
    dir: &Path,
    rules: usize,
    projects: Value,
    targets: Value,
    answer: &dyn Fn(u64, &str) -> Value,
) -> (Value, Vec<(u64, String)>) {
    let schema = schema();
    let r = request(
        "eess-ts",
        "diagnose",
        Some(dir),
        json!({ "diagnose": { "rules": rules, "projects": projects, "targets": targets } }),
    );
    schema.check("request", &r).unwrap();
    let mut calls = Vec::new();
    let said = Engine::new().judge_with(&r.to_string(), &mut |text: String| {
        let call: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        schema
            .check("eess-ts-diagnose-call", &call)
            .unwrap_or_else(|e| panic!("a call outside the schema: {e}"));
        let (rule, method) = (
            call["rule"].as_u64().unwrap(),
            call["method"].as_str().unwrap(),
        );
        let given = answer(rule, method);
        schema
            .check("eess-ts-diagnose-answer", &given)
            .unwrap_or_else(|e| panic!("an answer outside the schema: {e}"));
        calls.push((rule, method.to_string()));
        Ok(given.to_string())
    });
    let said: Value = serde_json::from_str(&said).unwrap();
    schema.check("answer", &said).unwrap();
    let stdout = said["stdout"]
        .as_str()
        .unwrap_or_else(|| panic!("no answer on stdout: {said}"));
    (serde_json::from_str(stdout).unwrap(), calls)
}

#[test]
fn each_rule_is_asked_what_it_says_of_itself_and_the_engine_says_what_its_project_does() {
    let dir = scratch("ts-diagnose");
    ts_project(&dir, 2, true);
    // A second tsconfig that loads nothing.
    std::fs::create_dir_all(dir.join("empty")).unwrap();
    std::fs::write(
        dir.join("empty/tsconfig.json"),
        json!({ "files": [] }).to_string(),
    )
    .unwrap();
    let empty = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["empty/tsconfig.json"] }] });
    let config = dir.join("tsconfig.json").to_string_lossy().into_owned();
    let empty_config = dir
        .join("empty/tsconfig.json")
        .to_string_lossy()
        .into_owned();
    let answer = |rule: u64, method: &str| -> Value {
        let value = match (rule, method) {
            (0, "describeRule") => json!({ "id": "r0", "rule": "a sentence" }),
            (0, "assertsSomething") => json!(true),
            (0, "globs") => dead_tree(),
            (1, "describeRule") => json!({ "rule": "the rule's sentence" }),
            (1, "assertsSomething") => json!(false),
            (1, "assertionAdvice") => json!("add a condition"),
            (4, "examinedUnits") => json!(0),
            (_, "globs") => json!([]),
            (_, "inertAdvice") => json!(""),
            _ => Value::Null,
        };
        json!({ "value": value })
    };
    let (said, calls) = diagnosed(
        &dir,
        5,
        json!([{ "plan": project_plan(), "tsConfigPath": config }, { "plan": empty, "tsConfigPath": empty_config }]),
        json!([0, 0, 1, 1, null]),
        &answer,
    );
    assert_eq!(said["diagnosed"], true, "{said}");
    let findings = said["findings"].as_array().unwrap();
    let kinds: Vec<(&str, &str)> = findings
        .iter()
        .map(|f| (f["kind"].as_str().unwrap(), f["rule"].as_str().unwrap()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("dead-glob", "r0"),
            ("no-condition", "the rule's sentence"),
            ("project-empty", "unnamed rule"),
            ("zero-subjects", "unnamed rule"),
        ],
        "{said}"
    );
    // A dead glob's keys in `diagnose.ts`'s order, and why.
    let keys: Vec<&String> = findings[0].as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "kind", "rule", "origin", "glob", "position", "fault", "onDisk", "advice"
        ],
        "{said}"
    );
    assert_eq!(findings[0]["glob"], "**/nowhere-at-all/**");
    assert_eq!(findings[0]["position"], "selector");
    assert_eq!(findings[1]["advice"], "add a condition");
    assert!(
        findings[2]["advice"]
            .as_str()
            .unwrap()
            .contains(&format!("({empty_config})")),
        "{said}"
    );
    assert_eq!(
        findings[3]["advice"],
        "this rule examined 0 units, so it enforces nothing as written today."
    );
    // Asked in `diagnose.ts`'s order: the name, the assertion, the globs, then the project's; the
    // second rule on an empty project is not reported again; a rule with no project is asked its
    // evidence, and nothing after it.
    let asked = |rule: u64| -> Vec<&str> {
        calls
            .iter()
            .filter(|(r, _)| *r == rule)
            .map(|(_, m)| m.as_str())
            .collect()
    };
    assert_eq!(
        asked(0),
        [
            "describeRule",
            "assertsSomething",
            "globs",
            "assertsCardinality",
            "inertAdvice",
            "deferredWarningAdvice"
        ]
    );
    assert_eq!(
        asked(1),
        [
            "describeRule",
            "assertsSomething",
            "assertionAdvice",
            "globs",
            "inertAdvice",
            "deferredWarningAdvice"
        ]
    );
    assert_eq!(asked(3), ["describeRule", "assertsSomething", "globs"]);
    assert_eq!(
        asked(4),
        [
            "describeRule",
            "assertsSomething",
            "globs",
            "examinedUnits",
            "declaresEmpty",
            "assertsCardinality",
            "zeroSubjectsAdvice"
        ]
    );
}

#[test]
fn a_rule_s_method_that_throws_ends_the_diagnosis_by_its_throw() {
    let dir = scratch("ts-diagnose-throws");
    ts_project(&dir, 1, true);
    let (said, calls) = diagnosed(
        &dir,
        2,
        json!([]),
        json!([null, null]),
        &|rule, method| match (rule, method) {
            (1, _) => json!({ "threw": "its own" }),
            (_, "globs") => json!({ "value": [] }),
            _ => json!({ "value": Value::Null }),
        },
    );
    assert_eq!(said, json!({ "diagnosed": false, "threw": "its own" }));
    assert_eq!(calls.last().unwrap(), &(1, "describeRule".to_string()));
}

/// `orphanExclusions(rules)`: a comment naming an id no rule declares is reported, one naming a
/// declared id is not, and each file read says whether it may hold the directive.
#[test]
fn an_exclusion_naming_no_declared_rule_is_an_orphan() {
    let dir = scratch("ts-orphans");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("tsconfig.json"),
        json!({ "include": ["src"] }).to_string(),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/a.ts"),
        "// eess-exclude arch/renamed-away: was valid before the rename\nexport const a = 1\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/b.ts"),
        "// eess-exclude arch/live: deliberate\nexport const b = 1\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/c.ts"), "export const c = 1\n").unwrap();
    let config = dir.join("tsconfig.json").to_string_lossy().into_owned();
    let r = request(
        "eess-ts",
        "diagnose",
        Some(&dir),
        json!({ "orphans": { "ids": ["arch/live", null], "projects": [{ "plan": project_plan(), "tsConfigPath": config }] } }),
    );
    schema().check("request", &r).unwrap();
    let said: Value = serde_json::from_str(&Engine::new().judge(&r.to_string())).unwrap();
    let said: Value = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(said["diagnosed"], true, "{said}");
    let orphans = said["orphans"].as_array().unwrap();
    assert_eq!(orphans.len(), 1, "{said}");
    assert_eq!(orphans[0]["ruleId"], "arch/renamed-away");
    assert_eq!(orphans[0]["line"], 1);
    let mut scanned: Vec<bool> = said["scanned"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b.as_bool().unwrap())
        .collect();
    scanned.sort_unstable();
    assert_eq!(scanned, [false, true, true], "{said}");
}
