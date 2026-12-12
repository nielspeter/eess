//! The operations eess-mermaid, eess-gherkin and eess-crossvalidate are routed through (finding
//! 4590): each request validates as the schema's `request`, each answer as its `answer`, and the
//! line each writes on stdout as that operation's own definition; and each judges what its package
//! asked: a rule recorded as it was made, before the filters; a loaded diagram or feature set; a
//! binding's receipt before `finishPreset`, its functions called back on the host.
use std::path::Path;

use crate::support::schema::Schema;
use crate::support::{request, scratch};
use eess_seam::Engine;
use serde_json::{Value, json};

fn schema() -> Schema {
    Schema::read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/eess-plan-1.schema.json"),
    )
}

/// Judges `r` (with `host` when given), checks the request, the answer and the stdout line against
/// the schema, and gives the line.
fn said(
    schema: &Schema,
    engine: &Engine,
    r: &Value,
    line: &str,
    host: Option<(&str, &mut dyn FnMut(Value) -> Value)>,
) -> Value {
    schema
        .check("request", r)
        .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
    let text = match host {
        None => engine.judge(&r.to_string()),
        Some((def, host)) => engine.judge_with(&r.to_string(), &mut |call: String| {
            let call: Value = serde_json::from_str(&call).unwrap();
            schema
                .check(def, &call)
                .unwrap_or_else(|e| panic!("a host call outside the schema: {e}\n{call}"));
            Ok(host(call).to_string())
        }),
    };
    let answer: Value = serde_json::from_str(&text).unwrap();
    schema
        .check("answer", &answer)
        .unwrap_or_else(|e| panic!("an answer outside the schema: {e}\n{answer}"));
    let stdout = answer["stdout"]
        .as_str()
        .unwrap_or_else(|| panic!("not judged: {answer}"));
    let value: Value = serde_json::from_str(stdout).unwrap();
    if !line.is_empty() {
        schema
            .check(line, &value)
            .unwrap_or_else(|e| panic!("a {line} outside the schema: {e}\n{value}"));
    }
    value
}

fn features(dir: &Path) {
    std::fs::create_dir_all(dir.join("features")).unwrap();
    std::fs::write(
        dir.join("features/a.feature"),
        "Feature: A\n\n  @wip\n  Scenario: one\n    Given x\n\n  Scenario: one\n    Given y\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("features/b.feature"),
        "Feature: B\n\n  Scenario: two\n    Given z\n",
    )
    .unwrap();
}

fn scenarios(steps: Value) -> Value {
    let mut chain = vec![
        json!({ "name": "scenarios", "from": "@nielspeter/eess-gherkin", "args": [
        { "chain": [{ "name": "features", "from": "@nielspeter/eess-gherkin", "args": [{ "roots": ["features/**/*.feature"] }] }] }
    ] }),
    ];
    chain.extend(steps.as_array().cloned().unwrap_or_default());
    json!({ "chain": chain })
}

#[test]
fn a_gherkin_rule_is_judged_before_the_filters_and_select_names_the_sets_own_scenarios() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("routed-gherkin");
    features(&dir);
    let loaded = said(
        &schema,
        &engine,
        &request(
            "eess-gherkin",
            "features",
            Some(&dir),
            json!({ "roots": ["features/**/*.feature"] }),
        ),
        "",
        None,
    );
    assert_eq!(
        loaded["features"].as_array().map(Vec::len),
        Some(2),
        "{loaded}"
    );
    let unique = scenarios(json!([
        { "name": "should", "args": [] },
        { "name": "haveUniqueTitles", "args": [] },
        { "name": "rule", "args": [{ "id": "g/unique" }] },
        { "name": "excluding", "args": ["nothing-matches"] },
    ]));
    let judged = said(
        &schema,
        &engine,
        &request(
            "eess-gherkin",
            "rule",
            Some(&dir),
            json!({ "plan": unique }),
        ),
        "eess-dialect-rule-said",
        None,
    );
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(judged["examined"], 3, "{judged}");
    // Both members of the duplicate pair; the exclusion is the kernel terminal's to apply.
    let elements: Vec<&str> = judged["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["element"].as_str().unwrap())
        .collect();
    assert_eq!(
        elements,
        ["features/a.feature:4 › one", "features/a.feature:7 › one"]
    );
    assert_eq!(judged["findings"][0]["ruleId"], "g/unique");
    assert_eq!(
        judged["findings"][0]["keys"],
        json!(["rule", "ruleId", "element", "file", "line", "message"])
    );
    let tagged = said(
        &schema,
        &engine,
        &request(
            "eess-gherkin",
            "rule",
            Some(&dir),
            json!({ "plan": scenarios(json!([{ "name": "that", "args": [] }, { "name": "haveTag", "args": ["wip"] }])), "select": true }),
        ),
        "eess-dialect-rule-said",
        None,
    );
    assert_eq!(
        tagged,
        json!({ "judged": true, "elements": [0], "sourceEmpty": false })
    );
    let refused = said(
        &schema,
        &engine,
        &request(
            "eess-gherkin",
            "rule",
            Some(&dir),
            json!({ "plan": scenarios(json!([{ "name": "satisfy", "args": [{ "host": 0 }] }])) }),
        ),
        "eess-dialect-rule-said",
        None,
    );
    assert_eq!(refused["judged"], false, "{refused}");
    let parsed = said(
        &schema,
        &engine,
        &request(
            "eess-gherkin",
            "parse",
            None,
            json!({ "text": "Feature: F\n  Scenario: s\n", "file": "/x/f.feature", "relPath": "f.feature" }),
        ),
        "",
        None,
    );
    assert_eq!(parsed["scenarios"][0]["line"], 2, "{parsed}");
}

#[test]
fn a_mermaid_diagram_function_and_rule_are_answered_and_a_parse_error_says_its_errors() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("routed-mermaid");
    std::fs::write(
        dir.join("d.mmd"),
        "classDiagram\n  class OrderRepository\n  <<repository>> OrderRepository\n",
    )
    .unwrap();
    let loaded = said(
        &schema,
        &engine,
        &request(
            "eess-mermaid",
            "diagram",
            Some(&dir),
            json!({ "input": "d.mmd" }),
        ),
        "",
        None,
    );
    assert_eq!(loaded["ok"], true, "{loaded}");
    assert_eq!(
        loaded["filePath"], "d.mmd",
        "a relative input is read under cwd and kept as given"
    );
    let broken = said(
        &schema,
        &engine,
        &request(
            "eess-mermaid",
            "diagram",
            Some(&dir),
            json!({ "input": "classDiagram\n  class {" }),
        ),
        "",
        None,
    );
    assert_eq!(broken["ok"], false, "{broken}");
    let kind = said(
        &schema,
        &engine,
        &request(
            "eess-mermaid",
            "function",
            None,
            json!({ "name": "diagramKind", "text": "%%{init: {}}%%\nerDiagram\n" }),
        ),
        "",
        None,
    );
    assert_eq!(kind["value"], "erDiagram", "{kind}");
    let plan = json!({ "chain": [
        { "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [{ "chain": [{ "name": "diagram", "from": "@nielspeter/eess-mermaid", "args": ["d.mmd"] }] }] },
        { "name": "that", "args": [] },
        { "name": "haveStereotype", "args": ["repository"] },
        { "name": "should", "args": [] },
        { "name": "notExist", "args": [] },
    ] });
    let judged = said(
        &schema,
        &engine,
        &request("eess-mermaid", "rule", Some(&dir), json!({ "plan": plan })),
        "eess-dialect-rule-said",
        None,
    );
    assert_eq!(judged["examined"], 1, "{judged}");
    assert_eq!(judged["findings"][0]["file"], "d.mmd", "{judged}");
    assert_eq!(judged["findings"][0]["line"], 2, "{judged}");
}

/// A project whose one test cites a scenario of `features/`, and the call that reads both.
fn citing_project(dir: &Path) {
    features(dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("tsconfig.json"),
        json!({ "compilerOptions": {}, "include": ["src"] }).to_string(),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/b.test.ts"),
        "it('b.feature › two', () => {})\n",
    )
    .unwrap();
}

fn made(factory: &str, args: Value) -> Value {
    json!({ "chain": [{ "name": factory, "args": args }] })
}

#[test]
fn a_crossvalidate_preset_answers_its_receipt_before_finish_preset_and_calls_the_callers_functions_back()
 {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("routed-crossvalidate");
    citing_project(&dir);
    let inputs = |options: Value| {
        json!([
            made("project", json!(["tsconfig.json"])),
            made("features", json!([{ "roots": ["features/**/*.feature"] }])),
            options,
        ])
    };
    // `include`: every scenario but the one on line 4, answered by the host for every scenario in
    // one crossing of the seam.
    let mut asked = Vec::new();
    let mut include = |call: Value| {
        let lines: Vec<Value> = call["each"]
            .as_array()
            .unwrap()
            .iter()
            .map(|args| args[0]["scenario"]["line"].clone())
            .collect();
        asked.push(lines.clone());
        json!({ "values": lines.iter().map(|l| *l != 4).collect::<Vec<_>>() })
    };
    let covered = said(
        &schema,
        &engine,
        &request(
            "eess-crossvalidate",
            "call",
            Some(&dir),
            json!({ "function": "scenariosCovered", "args": inputs(json!({ "include": { "host": 0 }, "report": "warn" })) }),
        ),
        "eess-crossvalidate-call-said",
        Some(("eess-crossvalidate-host-call", &mut include)),
    );
    assert_eq!(
        asked,
        [vec![json!(4), json!(7), json!(3)]],
        "one call, every scenario"
    );
    let receipt = &covered["receipt"];
    assert_eq!(receipt["examined"], 2, "{covered}");
    let missing: Vec<&str> = receipt["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["element"].as_str().unwrap())
        .collect();
    assert_eq!(
        missing,
        ["features/a.feature › one"],
        "b.feature › two is cited"
    );
    // What a caller's function threw is what the binding throws.
    let mut throws = |_: Value| json!({ "threw": "no include today" });
    let threw = said(
        &schema,
        &engine,
        &request(
            "eess-crossvalidate",
            "call",
            Some(&dir),
            json!({ "function": "scenariosCovered", "args": inputs(json!({ "include": { "host": 0 } })) }),
        ),
        "eess-crossvalidate-call-said",
        Some(("eess-crossvalidate-host-call", &mut throws)),
    );
    assert_eq!(threw, json!({ "threw": "no include today", "by": "host" }));
    // The binding's own configuration error keeps its class and subject.
    let contradiction = said(
        &schema,
        &engine,
        &request(
            "eess-crossvalidate",
            "call",
            Some(&dir),
            json!({ "function": "adrCitationsResolve", "args": [made("corpus", json!([{ "roots": ["**/*.md"] }])), made("project", json!(["tsconfig.json"])), { "expectEmpty": true, "expectNonEmpty": true }] }),
        ),
        "eess-crossvalidate-call-said",
        None,
    );
    assert_eq!(contradiction["class"], "ArchConfigError", "{contradiction}");
    assert_eq!(contradiction["subject"], "expectEmpty", "{contradiction}");
    // A function and no host, an option not read, a value not data, a binding not ported.
    for (function, args, reason) in [
        (
            "scenariosCovered",
            inputs(json!({ "include": { "host": 0 } })),
            "value-not-data",
        ),
        (
            "scenariosCovered",
            inputs(json!({ "tag": "wip" })),
            "rule-kind-not-ported",
        ),
        (
            "scenariosCovered",
            inputs(json!({ "include": { "opaque": "function" } })),
            "value-not-data",
        ),
        ("noSuchBinding", json!([]), "rule-kind-not-ported"),
    ] {
        let refused = said(
            &schema,
            &engine,
            &request(
                "eess-crossvalidate",
                "call",
                Some(&dir),
                json!({ "function": function, "args": args }),
            ),
            "eess-crossvalidate-call-said",
            None,
        );
        assert_eq!(refused["refused"], reason, "{function}: {refused}");
    }
    let stats = said(
        &schema,
        &engine,
        &request(
            "eess-crossvalidate",
            "call",
            Some(&dir),
            json!({ "function": "scenarioTestStats", "args": inputs(Value::Null) }),
        ),
        "eess-crossvalidate-call-said",
        None,
    );
    assert_eq!(
        stats,
        json!({ "returned": { "citations": 1, "scenarios": 3 } })
    );
    let title = said(
        &schema,
        &engine,
        &request(
            "eess-crossvalidate",
            "call",
            Some(&dir),
            json!({ "function": "itTitleOf", "args": ["it('a b', () => {})"] }),
        ),
        "eess-crossvalidate-call-said",
        None,
    );
    assert_eq!(title, json!({ "returned": "a b" }));
}

/// A rule's predicate and condition the adopter wrote, called back across the seam with the
/// elements by index (finding 4594): eess-mermaid's classes and eess-gherkin's scenarios.
#[test]
fn a_mermaid_and_a_gherkin_rule_call_their_hand_written_functions_back() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("routed-satisfy");
    features(&dir);
    std::fs::write(dir.join("d.mmd"), "classDiagram\n  class A\n  class B\n").unwrap();
    let steps = json!([
        { "name": "that", "args": [] },
        { "name": "satisfy", "args": [{ "host": 0, "description": "are picked", "as": "predicate" }] },
        { "name": "should", "args": [] },
        { "name": "satisfy", "args": [{ "host": 1, "description": "be fine", "as": "condition" }] },
    ]);
    let mut seen = Vec::new();
    let mut host = |call: Value| {
        seen.push(call["elements"].clone());
        if call["call"] == "test" {
            let n = call["elements"].as_array().unwrap().len();
            json!({ "values": (0..n).map(|i| i == 1).collect::<Vec<_>>() })
        } else {
            json!({ "violations": [{ "rule": call["context"]["rule"], "element": "e", "file": "f", "line": 1, "message": "not fine" }], "keys": [["rule", "element", "file", "line", "message"]] })
        }
    };
    let mut chain = vec![
        json!({ "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [{ "chain": [{ "name": "diagram", "args": ["d.mmd"] }] }] }),
    ];
    chain.extend(steps.as_array().unwrap().iter().cloned());
    let judged = said(
        &schema,
        &engine,
        &request(
            "eess-mermaid",
            "rule",
            Some(&dir),
            json!({ "plan": { "chain": chain } }),
        ),
        "eess-dialect-rule-said",
        Some(("eess-dialect-host-call", &mut host)),
    );
    assert_eq!(judged["examined"], 1, "{judged}");
    assert_eq!(judged["findings"][0]["message"], "not fine", "{judged}");
    assert_eq!(
        seen,
        [json!([0, 1]), json!([1])],
        "the condition sees what the predicate admitted"
    );
    let mut host = |call: Value| {
        if call["call"] == "test" {
            json!({ "values": call["elements"].as_array().unwrap().iter().map(|_| true).collect::<Vec<_>>() })
        } else {
            json!({ "threw": "not today" })
        }
    };
    let threw = said(
        &schema,
        &engine,
        &request(
            "eess-gherkin",
            "rule",
            Some(&dir),
            json!({ "plan": scenarios(steps) }),
        ),
        "eess-dialect-rule-said",
        Some(("eess-dialect-host-call", &mut host)),
    );
    assert_eq!(threw, json!({ "judged": false, "threw": "not today" }));
}

/// eess-mermaid's parser API as data (finding 4591): a tree, what the package's functions read of
/// a diagram's text, and the parse errors.
#[test]
fn a_diagram_parses_to_data_and_the_package_functions_read_it() {
    let (schema, engine) = (schema(), Engine::new());
    let parsed = said(
        &schema,
        &engine,
        &request(
            "eess-mermaid",
            "parse",
            None,
            json!({ "grammar": "er", "text": "erDiagram\n  A ||--o{ B : has\n" }),
        ),
        "",
        None,
    );
    assert_eq!(parsed["ast"]["$type"], "ErDiagram", "{parsed}");
    assert_eq!(parsed["ast"]["relationships"][0]["lhs"], "A", "{parsed}");
    let read = said(
        &schema,
        &engine,
        &request(
            "eess-mermaid",
            "read",
            None,
            json!({ "what": "references", "text": "classDiagram\n  A <|-- B\n" }),
        ),
        "",
        None,
    );
    assert_eq!(read["ok"], true, "{read}");
    assert_eq!(
        read["value"].as_array().map(Vec::len),
        Some(2),
        "two unresolved references: {read}"
    );
    let broken = said(
        &schema,
        &engine,
        &request(
            "eess-mermaid",
            "parse",
            None,
            json!({ "grammar": "class", "text": "classDiagram\n  class {" }),
        ),
        "",
        None,
    );
    assert_eq!(broken["ok"], false, "{broken}");
}
