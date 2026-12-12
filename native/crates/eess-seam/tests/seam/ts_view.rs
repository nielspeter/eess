//! eess-ts's hand-written conditions across the callback (decision record 4340), driven from Rust: a
//! closure is the host. Every call the engine makes is the schema's `eess-ts-host-call`, every
//! answer the host gives its `eess-ts-host-answer`; a file's view is sent once per handle, again
//! after `clear()`; a refusal of the view or a throw declines the rule by its text.
use std::path::Path;

use eess_seam::Engine;
use serde_json::{Value, json};

use crate::support::schema::Schema;
use crate::support::{request, scratch};

fn schema() -> Schema {
    Schema::read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/eess-plan-1.schema.json"),
    )
}

/// Two files, one with a class nested in a function inside a class (not one of `classes()`'s).
fn project(name: &str) -> std::path::PathBuf {
    let dir = scratch(name);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("tsconfig.json"),
        json!({ "include": ["src"] }).to_string(),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/a.ts"),
        "export class A {\n  m() { class Inner {} return Inner }\n}\nexport class B {}\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/b.ts"), "export const é = '😀'\n").unwrap();
    dir
}

/// `<head>(project('tsconfig.json')).should().satisfy(<host 0>).rule({ id, because })`.
fn rule(dir: &Path, head: &str) -> String {
    let plan = json!({ "chain": [
        { "name": head, "from": "@nielspeter/eess-ts", "args": [{ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] }] },
        { "name": "should", "args": [] },
        { "name": "satisfy", "args": [{ "host": 0, "description": "be looked at by hand" }] },
        { "name": "rule", "args": [{ "id": "by-hand", "because": "a reason" }] },
    ] });
    let r = request(
        "eess-ts",
        "rule",
        Some(dir),
        json!({ "id": "by-hand", "plan": plan, "collect": true }),
    );
    schema().check("request", &r).unwrap();
    r.to_string()
}

/// A host that answers each call by `answer(call)`, checking both against the schema; the calls kept.
fn judged(
    engine: &Engine,
    request: &str,
    calls: &mut Vec<Value>,
    answer: &dyn Fn(&Value) -> Value,
) -> Value {
    let schema = schema();
    let said = engine.judge_with(request, &mut |text: String| {
        let call: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        schema
            .check("eess-ts-host-call", &call)
            .unwrap_or_else(|e| panic!("a call outside the schema: {e}"));
        let given = answer(&call);
        schema
            .check("eess-ts-host-answer", &given)
            .unwrap_or_else(|e| panic!("an answer outside the schema: {e}"));
        calls.push(call);
        Ok(given.to_string())
    });
    let said: Value = serde_json::from_str(&said).unwrap();
    schema.check("answer", &said).unwrap();
    let stdout = said["stdout"]
        .as_str()
        .unwrap_or_else(|| panic!("no answer on stdout: {said}"));
    serde_json::from_str(stdout).unwrap()
}

/// One finding per element, named by the element's file and the kind of its node.
fn per_element(call: &Value) -> Value {
    let views: Vec<&Value> = call["files"].as_array().unwrap().iter().collect();
    let found: Vec<Value> = call["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let file = e["file"].as_str().unwrap();
            let kind = views
                .iter()
                .find(|v| v["path"] == file)
                .map(|v| v["kinds"][v["k"][e["node"].as_u64().unwrap() as usize].as_u64().unwrap() as usize].clone())
                .unwrap_or(Value::Null);
            json!({ "rule": call["context"]["rule"], "element": kind, "file": file, "line": 1, "message": "looked at" })
        })
        .collect();
    json!({ "violations": found })
}

#[test]
fn a_condition_gets_each_file_once_per_handle_and_its_findings_stand() {
    let dir = project("ts-view-modules");
    let request = rule(&dir, "modules");
    let engine = Engine::new();
    let mut calls = Vec::new();
    let first = judged(&engine, &request, &mut calls, &per_element);
    assert_eq!(first["judged"], true, "{first}");
    let violations = first["receipt"]["violations"].as_array().unwrap();
    assert_eq!(violations.len(), 2, "{first}");
    assert!(violations.iter().all(|v| v["element"] == "SourceFile"));
    assert_eq!(first["receipt"]["examined"], 2);
    let call = &calls[0];
    assert_eq!(call["fn"], 0);
    assert_eq!(call["files"].as_array().unwrap().len(), 2);
    assert_eq!(call["context"]["ruleId"], "by-hand");
    assert_eq!(call["context"]["because"], "a reason");
    // UTF-16: `é` one unit, `😀` two.
    let b = call["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["path"].as_str().unwrap().ends_with("b.ts"))
        .unwrap();
    assert_eq!(
        b["end"][0],
        b["text"].as_str().unwrap().encode_utf16().count()
    );
    // The same handle has sent them: none again, and the host still answers from its own.
    calls.clear();
    let again = judged(
        &engine,
        &request,
        &mut calls,
        &|_| json!({ "violations": [] }),
    );
    assert_eq!(again["judged"], true, "{again}");
    assert_eq!(calls[0]["files"], json!([]));
    assert_eq!(calls[0]["elements"].as_array().unwrap().len(), 2);
    // A cleared handle holds none: they are sent again.
    engine.clear().unwrap();
    calls.clear();
    judged(
        &engine,
        &request,
        &mut calls,
        &|_| json!({ "violations": [] }),
    );
    assert_eq!(calls[0]["files"].as_array().unwrap().len(), 2);
}

/// A host function that asks the handle judging it, to judge or to clear, is answered by name and
/// the rule still judged (finding 5048): before, it waited on the handle's lock its own thread held,
/// and never returned. Run on a thread of its own, so a hang fails the test instead of the run.
#[test]
fn a_host_function_that_asks_its_own_handle_is_answered_not_left_waiting() {
    let dir = project("ts-view-reentered");
    let request = rule(&dir, "modules");
    let (done, answered) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let engine = Engine::new();
        let mut asked = Vec::new();
        let said = engine.judge_with(&request, &mut |_: String| {
            asked.push((engine.judge(&request), engine.clear()));
            Ok(json!({ "violations": [] }).to_string())
        });
        // The same handle, asked again after: judged, as a handle that was never asked meanwhile.
        let again = engine.judge_with(&request, &mut |_: String| {
            Ok(json!({ "violations": [] }).to_string())
        });
        let _ = done.send((said, asked, again));
    });
    let (said, asked, again) = answered
        .recv_timeout(std::time::Duration::from_secs(120))
        .expect("the request was answered: a host function that asks its own handle must not hang");
    let said: Value = serde_json::from_str(&said).unwrap();
    let stdout: Value = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(stdout["judged"], true, "{said}");
    assert_eq!(asked.len(), 1, "the host was called once");
    let (inner, cleared) = &asked[0];
    let inner: Value = serde_json::from_str(inner).unwrap();
    schema().check("answer", &inner).unwrap();
    assert_eq!(inner["declined"], "handle-already-judging", "{inner}");
    assert!(
        inner["detail"]
            .as_str()
            .unwrap()
            .contains("ask another handle"),
        "{inner}"
    );
    assert!(
        cleared
            .as_ref()
            .is_err_and(|why| why.contains("ask another handle")),
        "{cleared:?}"
    );
    let again: Value = serde_json::from_str(&again).unwrap();
    let stdout: Value = serde_json::from_str(again["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(stdout["judged"], true, "{again}");
}

#[test]
fn a_class_condition_gets_the_classes_outside_any_other_class() {
    let dir = project("ts-view-classes");
    let engine = Engine::new();
    let mut calls = Vec::new();
    let said = judged(&engine, &rule(&dir, "classes"), &mut calls, &per_element);
    assert_eq!(said["judged"], true, "{said}");
    let elements: Vec<&str> = said["receipt"]["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["element"].as_str().unwrap())
        .collect();
    assert_eq!(elements, ["ClassDeclaration", "ClassDeclaration"]);
    let nodes: Vec<u64> = calls[0]["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["node"].as_u64().unwrap())
        .collect();
    assert_eq!(nodes.len(), 2);
    assert!(nodes[0] < nodes[1]);
}

#[test]
fn a_refusal_or_a_throw_declines_the_rule_by_its_text() {
    let dir = project("ts-view-declines");
    let request = rule(&dir, "modules");
    for (answer, says) in [
        (
            json!({ "declined": "EessViewError: getType() on a SourceFile: it needs TypeScript's type checker" }),
            "does not answer: EessViewError: getType()",
        ),
        (
            json!({ "threw": "the adopter's own error" }),
            "the hand-written condition threw: the adopter's own error",
        ),
    ] {
        let said = judged(&Engine::new(), &request, &mut Vec::new(), &|_| {
            answer.clone()
        });
        assert_eq!(said["judged"], false, "{said}");
        assert!(said["reason"].as_str().unwrap().contains(says), "{said}");
    }
    // With no host to call, the rule is not judged.
    let said: Value = serde_json::from_str(&Engine::new().judge(&request)).unwrap();
    let said: Value = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(said["judged"], false, "{said}");
    assert!(
        said["reason"]
            .as_str()
            .unwrap()
            .contains("judged only with a host"),
        "{said}"
    );
}

#[test]
fn the_view_schema_refuses_what_it_does_not_allow() {
    let schema = schema();
    for (def, value) in [
        (
            "eess-ts-host-call",
            json!({ "call": "test", "fn": 0, "elements": [], "files": [], "context": { "rule": "r" } }),
        ),
        (
            "eess-ts-host-call",
            json!({ "call": "evaluate", "fn": 0, "elements": [{ "file": "a" }], "files": [], "context": { "rule": "r" } }),
        ),
        ("eess-ts-host-answer", json!({ "violations": [{}] })),
        ("eess-ts-host-answer", json!({ "declined": 1 })),
        ("eess-ts-file-view", json!({ "path": "a" })),
    ] {
        assert!(schema.check(def, &value).is_err(), "{def}: {value}");
    }
}

/// Functions, calls and JSX elements, for the hand-written predicates, matchers and key functions.
fn functions_project(name: &str) -> std::path::PathBuf {
    let dir = scratch(name);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("tsconfig.json"),
        json!({ "compilerOptions": { "jsx": "preserve" }, "include": ["src"] }).to_string(),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/f.ts"),
        "export function plain(a: number) { return a }\nexport const arrow = async (b: string) => b\nexport class K {\n  method(c: boolean) { return c }\n}\ndeclare const app: any\napp.get('/x', { schema: { type: 'object', inner: { type: 'object' } } }, () => 1)\napp.post('/y', [1], () => 2)\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/v.tsx"),
        "declare const p: object\nexport const V = () => <div {...p} />\nexport const W = () => <span a=\"1\">x</span>\n",
    )
    .unwrap();
    dir
}

fn project_arg() -> Value {
    json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] })
}

/// A rule request over `chain` (its head's project the test's), with a host.
fn rule_of(dir: &Path, chain: Value) -> String {
    let r = request(
        "eess-ts",
        "rule",
        Some(dir),
        json!({ "id": "by-hand", "plan": { "chain": chain }, "collect": true }),
    );
    schema().check("request", &r).unwrap();
    r.to_string()
}

fn head(name: &str) -> Value {
    json!({ "name": name, "from": "@nielspeter/eess-ts", "args": [project_arg()] })
}

fn step(name: &str, args: Value) -> Value {
    json!({ "name": name, "args": args })
}

/// The names of a call's elements, as the engine hands them.
fn names(call: &Value) -> Vec<String> {
    call["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap_or("").to_string())
        .collect()
}

#[test]
fn a_functions_predicate_is_asked_first_and_its_condition_gets_what_it_kept() {
    let dir = functions_project("ts-view-functions");
    let request = rule_of(
        &dir,
        json!([
            head("functions"),
            step("that", json!([])),
            step(
                "satisfy",
                json!([{ "host": 0, "description": "is picked" }])
            ),
            step("should", json!([])),
            step(
                "satisfy",
                json!([{ "host": 1, "description": "be looked at" }])
            ),
            step("rule", json!([{ "id": "by-hand" }])),
        ]),
    );
    let mut calls = Vec::new();
    let said = judged(
        &Engine::new(),
        &request,
        &mut calls,
        &|call| match call["call"].as_str().unwrap() {
            "test" => {
                json!({ "results": names(call).iter().map(|n| n != "arrow").collect::<Vec<_>>() })
            }
            _ => json!({ "violations": call["elements"].as_array().unwrap().iter().map(|e| json!({
                "rule": "r", "element": e["name"], "file": e["file"], "line": 1, "message": "looked at",
            })).collect::<Vec<_>>() }),
        },
    );
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(
        (calls[0]["call"].as_str(), calls[0]["fn"].as_u64()),
        (Some("test"), Some(0))
    );
    assert_eq!(names(&calls[0]), ["plain", "arrow", "K.method", "V", "W"]);
    // Each function by the node `getNode()` names and its function-like node: the arrow's is
    // another node than its variable declaration, a declaration's its own.
    let e = calls[0]["elements"].as_array().unwrap();
    assert_eq!(e[0]["node"], e[0]["fn"]);
    assert_ne!(e[1]["node"], e[1]["fn"]);
    // And the engine's facts of each, as `isExported()`, `isAsync()` and `getScope()` read them.
    assert_eq!(
        (
            &e[1]["exported"],
            &e[1]["async"],
            &e[2]["exported"],
            &e[2]["scope"]
        ),
        (&json!(true), &json!(true), &json!(true), &json!("public"))
    );
    assert_eq!(calls[0]["files"].as_array().unwrap().len(), 2);
    assert_eq!(calls[1]["call"], "evaluate");
    assert_eq!(names(&calls[1]), ["plain", "K.method", "V", "W"]);
    assert_eq!(calls[1]["files"], json!([]), "sent once per handle");
    assert_eq!(said["receipt"]["examined"], 4);
    let found: Vec<&str> = said["receipt"]["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["element"].as_str().unwrap())
        .collect();
    assert_eq!(found, ["plain", "K.method", "V", "W"]);
}

#[test]
fn a_jsx_predicate_is_asked_of_each_element_the_rest_of_the_selection_keeps() {
    let dir = functions_project("ts-view-jsx");
    let request = rule_of(
        &dir,
        json!([
            head("jsxElements"),
            step("that", json!([])),
            step(
                "satisfy",
                json!([{ "host": 0, "description": "spreads props" }])
            ),
            step("should", json!([])),
            step("notExist", json!([])),
            step("rule", json!([{ "id": "by-hand" }])),
        ]),
    );
    let mut calls = Vec::new();
    let said = judged(
        &Engine::new(),
        &request,
        &mut calls,
        &|call| json!({ "results": (0..call["elements"].as_array().unwrap().len()).map(|i| i == 0).collect::<Vec<_>>() }),
    );
    assert_eq!(said["judged"], true, "{said}");
    let elements = calls[0]["elements"].as_array().unwrap();
    assert_eq!(elements.len(), 2);
    assert!(elements.iter().all(|e| e["jsx"] == true));
    let kinds: Vec<Value> = elements
        .iter()
        .map(|e| {
            let v = &calls[0]["files"][0];
            v["kinds"][v["k"][e["node"].as_u64().unwrap() as usize]
                .as_u64()
                .unwrap() as usize]
                .clone()
        })
        .collect();
    assert_eq!(kinds, [json!("JsxSelfClosingElement"), json!("JsxElement")]);
    let violations = said["receipt"]["violations"].as_array().unwrap();
    assert_eq!(violations.len(), 1, "{said}");
    assert_eq!(violations[0]["element"], "<div>");
}

#[test]
fn a_matcher_is_asked_of_each_candidate_under_the_arguments() {
    let dir = functions_project("ts-view-matcher");
    let matcher =
        json!({ "host": 0, "description": "an object", "kinds": ["ObjectLiteralExpression"] });
    let chain = |condition: &str| {
        json!([
            head("calls"),
            step("should", json!([])),
            step(condition, json!([matcher])),
            step("rule", json!([{ "id": "by-hand" }])),
        ])
    };
    let mut calls = Vec::new();
    let said = judged(
        &Engine::new(),
        &rule_of(&dir, chain("notHaveArgumentContaining")),
        &mut calls,
        &|call| json!({ "results": vec![true; call["elements"].as_array().unwrap().len()] }),
    );
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["call"], "matches");
    // The outer object (the argument itself) and the inner one.
    assert_eq!(calls[0]["elements"].as_array().unwrap().len(), 3);
    let messages: Vec<&str> = said["receipt"]["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["message"].as_str().unwrap())
        .collect();
    // Below an argument first, then the arguments that match themselves.
    assert_eq!(
        messages,
        [
            "app.get argument contains an object at line 7",
            "app.get argument contains an object at line 7",
            "app.get argument contains an object at line 7",
        ]
    );
    let identities: Vec<&str> = said["receipt"]["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["identity"].as_str().unwrap())
        .collect();
    assert!(
        identities[0].starts_with("call-argument::"),
        "{identities:?}"
    );
    assert!(identities[0].ends_with("#1") && identities[1].ends_with("#2"));
    // Required and matched nowhere: each call has none.
    let said = judged(
        &Engine::new(),
        &rule_of(&dir, chain("haveArgumentContaining")),
        &mut Vec::new(),
        &|call| json!({ "results": vec![false; call["elements"].as_array().unwrap().len()] }),
    );
    let messages: Vec<&str> = said["receipt"]["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["message"].as_str().unwrap())
        .collect();
    assert_eq!(
        messages,
        [
            "app.get has no argument containing an object",
            "app.post has no argument containing an object"
        ]
    );
}

#[test]
fn a_key_function_keys_the_calls_of_its_side() {
    let dir = functions_project("ts-view-keys");
    let side = json!({ "chain": [head("calls"), step("that", json!([])), step("onObject", json!(["app"]))] });
    let request = rule_of(
        &dir,
        json!([
            { "name": "crossProject", "from": "@nielspeter/eess-ts", "args": [project_arg()] },
            step("side", json!(["matrix", ["GET /x", "GET /z"]])),
            step("side", json!(["routes", side, { "host": 0, "description": "" }])),
            step("should", json!([])),
            step("beComplete", json!([])),
            step("rule", json!([{ "id": "by-hand" }])),
        ]),
    );
    let mut calls = Vec::new();
    let said = judged(&Engine::new(), &request, &mut calls, &|call| {
        let e = call["elements"].as_array().unwrap();
        assert!(e.iter().all(|e| e["call"] == true));
        json!({ "results": [json!("GET /x"), json!(["POST /y", "POST /y2"])] })
    });
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(calls[0]["call"], "key");
    let violations = said["receipt"]["violations"].as_array().unwrap();
    assert_eq!(violations.len(), 1, "{said}");
    assert!(
        violations[0]["message"]
            .as_str()
            .unwrap()
            .contains("GET /z"),
        "{said}"
    );
}

#[test]
fn a_functions_selection_s_subjects_are_handed_with_their_views() {
    let dir = functions_project("ts-view-subjects");
    let chain = json!([
        head("functions"),
        step("that", json!([])),
        step(
            "haveNameMatching",
            json!([{ "regex": "^(plain|arrow)$", "flags": "" }])
        ),
    ]);
    let r = request(
        "eess-ts",
        "rule",
        Some(&dir),
        json!({ "id": "(subjects)", "plan": { "chain": chain }, "subjects": true }),
    );
    schema().check("request", &r).unwrap();
    let engine = Engine::new();
    let said = engine.judge_with(&r.to_string(), &mut |_| {
        Err("the host is not asked for subjects".to_string())
    });
    let said: Value = serde_json::from_str(&said).unwrap();
    let said: Value = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(said["judged"], true, "{said}");
    let subjects = said["subjects"].as_array().unwrap();
    let schema = schema();
    for s in subjects {
        schema.check("eess-ts-host-element", s).unwrap();
    }
    assert_eq!(names(&json!({ "elements": subjects })), ["plain", "arrow"]);
    assert_eq!(
        (
            subjects[1]["async"].as_bool(),
            subjects[1]["exported"].as_bool(),
            subjects[1]["scope"].as_str()
        ),
        (Some(true), Some(true), Some("public"))
    );
    assert_eq!(said["files"].as_array().unwrap().len(), 1);
    // A builder with conditions is answered by its predicates alone (`subjects()` never runs its
    // conditions): with none, every function.
    let conditioned = request(
        "eess-ts",
        "rule",
        Some(&dir),
        json!({ "id": "(subjects)", "plan": { "chain": [
            head("functions"),
            step("should", json!([])),
            step("notExist", json!([]))
        ] }, "subjects": true }),
    );
    let said: Value =
        serde_json::from_str(&engine.judge_with(&conditioned.to_string(), &mut |_| {
            Err("the host is not asked for subjects".to_string())
        }))
        .unwrap();
    let said: Value = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(
        names(&json!({ "elements": said["subjects"] })),
        ["plain", "arrow", "K.method", "V", "W"]
    );
    // A builder whose elements are handed as no view is not answered.
    let r = request(
        "eess-ts",
        "rule",
        Some(&dir),
        json!({ "id": "(subjects)", "plan": { "chain": [head("slices")] }, "subjects": true }),
    );
    let said: Value = serde_json::from_str(&engine.judge(&r.to_string())).unwrap();
    let said: Value = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(said["judged"], false, "{said}");
}

/// A calls() builder's `select()` (finding 4641): the calls its selector keeps, each a node of its
/// file's view, with the views the handle has not sent, and no host asked; a selection that holds a
/// function written by hand, or another builder's, is not answered.
#[test]
fn a_calls_selection_is_handed_as_views_and_no_host_is_asked() {
    let dir = scratch("ts-view-select");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("tsconfig.json"),
        json!({ "include": ["src"] }).to_string(),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/routes.ts"),
        "app.get('/a', h)\nother.get('/b')\napp.post('/c', h)\n",
    )
    .unwrap();
    let select = |chain: Value| {
        let r = request(
            "eess-ts",
            "rule",
            Some(&dir),
            json!({ "id": "select()", "plan": { "chain": chain }, "select": true }),
        );
        schema().check("request", &r).unwrap();
        r.to_string()
    };
    let engine = Engine::new();
    let said = engine.judge_with(
        &select(json!([
            head("calls"),
            step("that", json!([])),
            step("onObject", json!(["app"]))
        ])),
        &mut |_| Err("the host is not asked for a selection".to_string()),
    );
    let said: Value = serde_json::from_str(&said).unwrap();
    schema().check("answer", &said).unwrap();
    let said: Value = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(said["judged"], true, "{said}");
    let elements = said["select"]["elements"].as_array().unwrap();
    let schema = schema();
    for e in elements {
        schema.check("eess-ts-host-element", e).unwrap();
    }
    assert_eq!(elements.len(), 2, "{said}");
    assert!(elements.iter().all(|e| e["call"] == true));
    assert_eq!(said["select"]["sourceEmpty"], false);
    let files = said["files"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    schema.check("eess-ts-file-view", &files[0]).unwrap();
    // Each element names a CallExpression of the view.
    let kind = |e: &Value| {
        let k = files[0]["k"][e["node"].as_u64().unwrap() as usize]
            .as_u64()
            .unwrap() as usize;
        files[0]["kinds"][k].clone()
    };
    assert!(elements.iter().all(|e| kind(e) == "CallExpression"));
    for chain in [
        json!([
            head("calls"),
            step("that", json!([])),
            step("satisfy", json!([{ "host": 0, "description": "by hand" }]))
        ]),
        json!([head("slices")]),
    ] {
        let said: Value = serde_json::from_str(&engine.judge(&select(chain))).unwrap();
        let said: Value = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
        assert_eq!(said["judged"], false, "{said}");
    }
}

#[test]
fn a_host_answer_that_cannot_be_read_declines_the_rule_by_name() {
    let dir = functions_project("ts-view-pre-declines");
    let predicate = rule_of(
        &dir,
        json!([
            head("functions"),
            step("that", json!([])),
            step("satisfy", json!([{ "host": 0, "description": "p" }])),
            step("should", json!([])),
            step("notExist", json!([])),
        ]),
    );
    let matcher = rule_of(
        &dir,
        json!([
            head("calls"),
            step("should", json!([])),
            step(
                "notHaveArgumentContaining",
                json!([{ "host": 0, "description": "m", "kinds": ["ObjectLiteralExpression"] }])
            ),
        ]),
    );
    for (request, answer, says) in [
        (
            &predicate,
            json!({ "results": [true] }),
            "no result for each element",
        ),
        (
            &predicate,
            json!({ "results": ["yes", true, true, true, true] }),
            "not a boolean",
        ),
        (
            &predicate,
            json!({ "declined": "EessViewError: getType()" }),
            "does not answer: EessViewError: getType()",
        ),
        (
            &predicate,
            json!({ "threw": "its own" }),
            "the hand-written function threw: its own",
        ),
        (
            &matcher,
            json!({ "results": [] }),
            "no result for each element",
        ),
        (
            &matcher,
            json!({ "results": ["a", "b", "c"] }),
            "not a boolean",
        ),
    ] {
        let said = judged(&Engine::new(), request, &mut Vec::new(), &|_| {
            answer.clone()
        });
        assert_eq!(said["judged"], false, "{said}");
        assert!(
            said["reason"].as_str().unwrap().contains(says),
            "{says}: {said}"
        );
    }
    // Where the native view answers no such function, the rule is declined by that.
    for (chain, says) in [
        (
            json!([
                head("calls"),
                step("should", json!([])),
                step(
                    "notHaveCallbackContaining",
                    json!([{ "host": 0, "description": "m", "kinds": ["CallExpression"] }])
                )
            ]),
            "in a callback condition",
        ),
        (
            json!([
                head("calls"),
                step("should", json!([])),
                step(
                    "notHaveArgumentContaining",
                    json!([{ "host": 0, "description": "m" }])
                )
            ]),
            "without syntaxKinds",
        ),
        (
            json!([
                head("jsxElements"),
                step("should", json!([])),
                step("satisfy", json!([{ "host": 0, "description": "c" }]))
            ]),
            "over jsxElements()",
        ),
    ] {
        let said = judged(
            &Engine::new(),
            &rule_of(&dir, chain),
            &mut Vec::new(),
            &|_| json!({ "results": [] }),
        );
        assert_eq!(said["judged"], false, "{said}");
        assert!(
            said["reason"].as_str().unwrap().contains(says),
            "{says}: {said}"
        );
    }
    // A predicate written as a function over types() is judged, as eess-ts judges it (finding
    // 5866; it was declined "over types()"): this project holds no type, so eess-ts asks it of
    // none, and the rule examines nothing.
    let mut calls = Vec::new();
    let said = judged(
        &Engine::new(),
        &rule_of(
            &dir,
            json!([
                head("types"),
                step("that", json!([])),
                step("satisfy", json!([{ "host": 0, "description": "p" }])),
                step("should", json!([])),
                step("notExist", json!([]))
            ]),
        ),
        &mut calls,
        &|_| json!({ "results": [] }),
    );
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(said["receipt"]["examined"], 0, "{said}");
    assert_eq!(said["receipt"]["violations"], json!([]), "{said}");
    assert!(calls.is_empty(), "asked of no type: {calls:?}");
}

#[test]
fn a_return_type_condition_asks_the_host_s_checker_once_and_judges_its_matcher() {
    let dir = functions_project("ts-view-return-types");
    let request = rule_of(
        &dir,
        json!([
            head("functions"),
            step("should", json!([])),
            step(
                "haveReturnTypeMatching",
                json!([{ "chain": [{ "name": "matching", "args": [{ "regex": "^number$", "flags": "" }] }] }])
            ),
            step("rule", json!([{ "id": "by-hand" }])),
        ]),
    );
    let typed = |call: &Value| {
        // The matcher reads the non-nullable type: `arrow`'s `number | undefined` holds.
        json!({ "results": names(call).iter().map(|n| match n.as_str() {
            "plain" => facts("number", "number"),
            "arrow" => facts("number | undefined", "number"),
            _ => facts("string | undefined", "string"),
        }).collect::<Vec<_>>() })
    };
    let mut calls = Vec::new();
    let said = judged(&Engine::new(), &request, &mut calls, &typed);
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["call"], "typeReads");
    assert_eq!(calls[0]["read"], json!({ "of": "return", "depth": 0 }));
    // The project the host builds TypeScript's checker for: the rule's tsconfig, absolute.
    let tsconfig = calls[0]["project"]["tsconfig"].as_str().unwrap();
    assert_eq!(Path::new(tsconfig), dir.join("tsconfig.json"));
    assert_eq!(names(&calls[0]), ["plain", "arrow", "K.method", "V", "W"]);
    let messages: Vec<&str> = said["receipt"]["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["message"].as_str().unwrap())
        .collect();
    assert_eq!(messages.len(), 3, "{said}");
    assert_eq!(
        messages[0],
        "K.method has return type 'string | undefined' which does not match the expected type constraint"
    );
    // What the checker could not answer declines the rule by that.
    let declined = judged(
        &Engine::new(),
        &request,
        &mut Vec::new(),
        &|_| json!({ "declined": "EessViewError: no typescript" }),
    );
    assert_eq!(declined["judged"], false);
    assert!(
        declined["reason"]
            .as_str()
            .unwrap()
            .contains("did not answer a type read: EessViewError: no typescript"),
        "{declined}"
    );
}

/// One type's facts as the host's checker answers them: its text, its non-nullable type's.
fn facts(text: &str, non_nullable: &str) -> Value {
    json!({ "text": text, "nonNullable": {
        "text": non_nullable, "string": non_nullable == "string", "number": non_nullable == "number",
        "boolean": non_nullable == "boolean", "array": false, "union": null, "stringLiteral": null, "element": null,
    } })
}

#[test]
fn a_type_predicate_is_asked_of_the_checker_first_and_its_condition_reads_what_it_kept() {
    let dir = functions_project("ts-view-typed-predicate");
    let request = rule_of(
        &dir,
        json!([
            head("functions"),
            step("that", json!([])),
            step(
                "not",
                json!([{ "chain": [{ "name": "haveReturnType", "args": ["string"] }] }])
            ),
            step("should", json!([])),
            step(
                "notAcceptParameterOfType",
                json!([{ "chain": [{ "name": "isNumber", "args": [] }] }])
            ),
            step("rule", json!([{ "id": "by-hand" }])),
        ]),
    );
    let typed = |call: &Value| {
        let read = &call["read"]["of"];
        json!({ "results": names(call).iter().map(|n| {
            let (returns, param) = match n.as_str() {
                "plain" => ("number", "number"),
                "arrow" => ("Promise<string>", "string"),
                "K.method" => ("boolean", "boolean"),
                _ => ("string", "number"),
            };
            if read == "return" {
                facts(returns, returns)
            } else {
                // Each parameter the engine named, by its span: its type (finding 5983).
                json!([facts(param, param)])
            }
        }).collect::<Vec<_>>() })
    };
    let mut calls = Vec::new();
    let said = judged(&Engine::new(), &request, &mut calls, &typed);
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(calls.len(), 2, "{calls:?}");
    // The predicate first, under `not(…)`, with every function as a candidate.
    assert_eq!(calls[0]["read"], json!({ "of": "return", "depth": 0 }));
    assert_eq!(names(&calls[0]), ["plain", "arrow", "K.method", "V", "W"]);
    // Then the condition, with what the predicate kept: `haveReturnType('string')` is eess-ts's
    // `new RegExp('string').test(text)`, so `arrow` (`Promise<string>`), `V` and `W` match it.
    assert_eq!(calls[1]["read"], json!({ "of": "parameters", "depth": 0 }));
    assert_eq!(names(&calls[1]), ["plain", "K.method"]);
    // Each function's one parameter, named by the engine and sent by its span (`a`, `c`).
    let spans: Vec<&Value> = calls[1]["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| &e["params"])
        .collect();
    assert_eq!(spans, [&json!([[22, 31]]), &json!([[116, 126]])]);
    let messages: Vec<&str> = said["receipt"]["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["message"].as_str().unwrap())
        .collect();
    assert_eq!(messages, ["plain parameter \"a\" has type \"number\""]);
    // Without a host, the rule is declined by the name of what reads a type, as before.
    let alone = Engine::new().judge(&request);
    let alone: Value = serde_json::from_str(&alone).unwrap();
    let alone: Value = serde_json::from_str(alone["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(alone["judged"], false, "{alone}");
    assert!(
        alone["reason"]
            .as_str()
            .unwrap()
            .contains("needs the type checker"),
        "{alone}"
    );
}

#[test]
fn a_types_predicate_is_asked_of_the_checker_first_and_its_condition_reads_the_properties_it_answers()
 {
    let dir = scratch("ts-view-element-reads");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("tsconfig.json"),
        json!({ "include": ["src"] }).to_string(),
    )
    .unwrap();
    std::fs::write(
        dir.join("src/t.ts"),
        "export interface A { readonly id: string; name: string }\nexport interface B { other: number }\nexport type C = Readonly<A>\n",
    )
    .unwrap();
    let request = rule_of(
        &dir,
        json!([
            head("types"),
            step("that", json!([])),
            step("haveProperty", json!(["id"])),
            step("should", json!([])),
            step("haveOnlyReadonlyProperties", json!([])),
            step("rule", json!([{ "id": "by-hand" }])),
        ]),
    );
    let mut calls = Vec::new();
    let said = judged(&Engine::new(), &request, &mut calls, &|call: &Value| {
        let spans: Vec<u64> = call["elements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                e["node"]
                    .as_u64()
                    .or_else(|| e["at"]["start"].as_u64())
                    .unwrap()
            })
            .collect();
        let read = &call["read"]["of"];
        // A, B, C as the engine hands them, in the file's order: A and C have `id`; C's are all
        // readonly (`Readonly<A>`), A's `name` is not.
        let answers: Vec<Value> = (0..spans.len())
            .map(|k| match (read.as_str().unwrap(), k) {
                ("propertyType", 1) => Value::Null,
                ("propertyType", _) => facts("string", "string"),
                ("typeProperties", 0) => json!([{ "name": "id", "readonly": true }, { "name": "name", "readonly": false }]),
                ("typeProperties", _) => json!([{ "name": "id", "readonly": true }, { "name": "name", "readonly": true }]),
                other => panic!("a read not asked: {other:?}"),
            })
            .collect();
        json!({ "results": answers })
    });
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(calls.len(), 2, "{calls:?}");
    // The predicate first, over every type; then the condition, over the two it kept.
    assert_eq!(
        calls[0]["read"],
        json!({ "of": "propertyType", "property": "id", "depth": 0 })
    );
    assert_eq!(calls[0]["elements"].as_array().unwrap().len(), 3);
    assert_eq!(
        calls[1]["read"],
        json!({ "of": "typeProperties", "depth": 0 })
    );
    assert_eq!(calls[1]["elements"].as_array().unwrap().len(), 2);
    let messages: Vec<&str> = said["receipt"]["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["message"].as_str().unwrap())
        .collect();
    assert_eq!(messages, ["A has mutable property \"name\""]);
    // Without a host, the rule is declined by the name of what reads a type.
    let alone = Engine::new().judge(&request);
    let alone: Value = serde_json::from_str(&alone).unwrap();
    let alone: Value = serde_json::from_str(alone["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(alone["judged"], false, "{alone}");
    assert_eq!(
        alone["reason"], "predicate `haveProperty` needs the type checker",
        "{alone}"
    );
}

#[test]
fn a_pattern_reads_each_property_the_checker_answers_for_the_return_type() {
    let dir = functions_project("ts-view-pattern");
    let pattern = json!({ "chain": [{ "name": "definePattern", "from": "@nielspeter/eess-ts", "args": ["paged", { "returnShape": { "total": "number", "items": "T[]" } }] }] });
    let request = rule_of(
        &dir,
        json!([
            head("functions"),
            step("that", json!([])),
            step(
                "haveNameMatching",
                json!([{ "regex": "^plain$", "flags": "" }])
            ),
            step("should", json!([])),
            step("followPattern", json!([pattern])),
            step("rule", json!([{ "id": "by-hand" }])),
        ]),
    );
    let mut calls = Vec::new();
    let said = judged(&Engine::new(), &request, &mut calls, &|call: &Value| {
        assert_eq!(
            call["read"],
            json!({ "of": "returnShape", "depth": 0, "properties": ["total", "items"] })
        );
        json!({ "results": [[{ "type": facts("string", "string") }, { "missing": true }]] })
    });
    assert_eq!(calls.len(), 1, "{calls:?}");
    let messages: Vec<&str> = said["receipt"]["violations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["message"].as_str().unwrap())
        .collect();
    assert_eq!(
        messages,
        [
            "\"plain\" does not follow pattern \"paged\": property \"total\" has type 'string', expected 'number'; missing property \"items\""
        ]
    );
}

#[test]
fn a_host_that_wants_a_file_s_view_gets_it_and_is_asked_again() {
    let dir = functions_project("ts-view-wants");
    let request = rule_of(
        &dir,
        json!([
            head("functions"),
            step("that", json!([])),
            step(
                "haveNameMatching",
                json!([{ "regex": "^plain$", "flags": "" }])
            ),
            step("should", json!([])),
            step(
                "satisfy",
                json!([{ "host": 0, "description": "be looked at" }])
            ),
        ]),
    );
    let v = dir.join("src/v.tsx").to_string_lossy().into_owned();
    let mut calls = Vec::new();
    let said = judged(&Engine::new(), &request, &mut calls, &|call| {
        let has_v = call["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["path"] == v.as_str());
        if has_v {
            json!({ "violations": [] })
        } else {
            json!({ "wants": [v] })
        }
    });
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1]["files"].as_array().unwrap().len(), 1);
    assert_eq!(calls[1]["elements"], calls[0]["elements"], "the same call");
}

#[test]
fn what_a_held_project_weighs_is_told_while_a_handle_holds_it() {
    let dir = project("ts-view-held");
    let bytes: u64 = ["src/a.ts", "src/b.ts"]
        .iter()
        .map(|f| std::fs::metadata(dir.join(f)).unwrap().len())
        .sum();
    let engine = Engine::new();
    judged(
        &engine,
        &rule(&dir, "modules"),
        &mut Vec::new(),
        &per_element,
    );
    // Seven bytes held per byte of its files (finding 4391); other tests' projects may be held too.
    assert!(
        eess_seam::held_bytes() >= 7 * bytes,
        "{} held, {} of this project's",
        eess_seam::held_bytes(),
        7 * bytes
    );
}

#[test]
fn a_host_that_panics_faults_its_handle_by_what_the_panic_said() {
    let dir = project("ts-view-panics");
    let request = rule(&dir, "modules");
    // A literal message, and a formatted one: a `&str` and a `String` as the panic's payload.
    let literal = Engine::new().judge_with(&request, &mut |_: String| -> Result<String, String> {
        panic!("a host's own panic")
    });
    assert!(literal.contains("a host's own panic"), "{literal}");
    let formatted = Engine::new()
        .judge_with(&request, &mut |_: String| -> Result<String, String> {
            panic!("a host's {} panic", "formatted")
        });
    assert!(
        formatted.contains("a host's formatted panic"),
        "{formatted}"
    );
}

/// `satisfy(<pred>)` with `pred` a predicate value of the plan (`not`, `and`, `or` over hosts).
fn combined(name: &str, args: Value) -> Value {
    json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": args }] })
}

/// A cause a predicate's `undecided` gives for the element it is asked of (ADR-021).
fn cause(element: &str) -> Value {
    json!({ "file": "status.md", "line": 1, "element": element, "message": "status cannot be read" })
}

/// A host whose predicate 0 cannot judge any element, whose predicate 1 holds for every element and
/// whose predicate 2 for none; a condition finds nothing.
fn undecided_host(call: &Value) -> Value {
    let n = call["elements"].as_array().map_or(0, Vec::len);
    match (call["call"].as_str(), call["fn"].as_u64()) {
        (Some("test"), Some(0)) => {
            json!({ "results": (0..n).map(|i| json!([cause(&format!("e{i}"))])).collect::<Vec<_>>() })
        }
        (Some("test"), Some(1)) => json!({ "results": vec![true; n] }),
        (Some("test"), _) => json!({ "results": vec![false; n] }),
        _ => json!({ "violations": [] }),
    }
}

/// eess-ts's `matchingElements` with `TS_RULE` (ADR-021): a predicate written by hand whose
/// `undecided` gives causes refuses the rule through eess-ts's door, under `not(…)` too; `and`
/// and `or` decide by the kernel's truth table, so a decided branch decides.
#[test]
fn an_undecided_subject_refuses_the_rule_through_eess_ts_s_door() {
    let dir = project("ts-view-undecided");
    let classes = |pred: Value| {
        rule_of(
            &dir,
            json!([
                head("classes"),
                step("that", json!([])),
                step("satisfy", json!([pred])),
                step("should", json!([])),
                step("notExist", json!([])),
                step("rule", json!([{ "id": "by-hand" }])),
            ]),
        )
    };
    let host = |n: u64| json!({ "host": n, "description": format!("host {n}") });
    let refused = |said: &Value| said["configError"].clone();
    // not(?): every class undecided, the first cause named and how many more.
    let said = judged(
        &Engine::new(),
        &classes(combined("not", json!([host(0)]))),
        &mut Vec::new(),
        &undecided_host,
    );
    assert_eq!(refused(&said)["subject"], "an eess-ts rule", "{said}");
    let message = refused(&said)["message"].as_str().unwrap().to_string();
    assert!(
        message.starts_with("an eess-ts rule cannot answer: a predicate cannot judge a subject")
            && message.contains("e0: status cannot be read (and 1 more)")
            && message.ends_with(
                "eess-ts rules refuse an undecided subject rather than report it (ADR-021)."
            ),
        "{message}"
    );
    // or(true, ?) selects every class, and(false, ?) none: neither refuses.
    let all = judged(
        &Engine::new(),
        &classes(combined("or", json!([host(1), host(0)]))),
        &mut Vec::new(),
        &undecided_host,
    );
    assert_eq!(all["judged"], true, "{all}");
    assert!(all.get("configError").is_none(), "{all}");
    assert_eq!(
        all["receipt"]["violations"].as_array().unwrap().len(),
        2,
        "{all}"
    );
    let none = judged(
        &Engine::new(),
        &classes(combined("and", json!([host(2), host(0)]))),
        &mut Vec::new(),
        &undecided_host,
    );
    assert!(none.get("configError").is_none(), "{none}");
    // and(true, ?) and or(false, ?) are undecided: refused.
    for pred in [
        combined("and", json!([host(1), host(0)])),
        combined("or", json!([host(2), host(0)])),
    ] {
        let said = judged(
            &Engine::new(),
            &classes(pred),
            &mut Vec::new(),
            &undecided_host,
        );
        assert_eq!(refused(&said)["subject"], "an eess-ts rule", "{said}");
    }
    // `select()` refuses through its own door.
    let r = request(
        "eess-ts",
        "rule",
        Some(&dir),
        json!({ "id": "select()", "plan": { "chain": [
            head("classes"), step("that", json!([])), step("satisfy", json!([host(0)])),
        ] }, "select": true }),
    );
    let said = judged(
        &Engine::new(),
        &r.to_string(),
        &mut Vec::new(),
        &undecided_host,
    );
    assert_eq!(refused(&said)["subject"], "select()", "{said}");
    assert!(
        refused(&said)["message"]
            .as_str()
            .unwrap()
            .starts_with("select() cannot answer"),
        "{said}"
    );
}

/// Finding 4683: a predicate written by hand under `not(…)` is asked of every candidate, and the
/// rule judges only those it does not hold for, over each head that takes one.
#[test]
fn a_hand_written_predicate_under_not_is_asked_of_every_candidate() {
    let dir = functions_project("ts-view-not-host");
    for (name, candidates) in [
        ("functions", 5),
        ("modules", 2),
        ("classes", 1),
        ("jsxElements", 2),
    ] {
        let request = rule_of(
            &dir,
            json!([
                head(name),
                step("that", json!([])),
                step(
                    "satisfy",
                    json!([combined(
                        "not",
                        json!([{ "host": 0, "description": "picked" }])
                    )])
                ),
                step("should", json!([])),
                step("notExist", json!([])),
                step("rule", json!([{ "id": "by-hand" }])),
            ]),
        );
        let mut calls = Vec::new();
        // The predicate holds for the first of two or more candidates only, for a lone one not:
        // the rest are judged.
        let said = judged(
            &Engine::new(),
            &request,
            &mut calls,
            &|call| match call["call"].as_str() {
                Some("test") => {
                    let n = call["elements"].as_array().unwrap().len();
                    json!({ "results": (0..n).map(|i| i == 0 && n > 1).collect::<Vec<_>>() })
                }
                _ => json!({ "violations": [] }),
            },
        );
        let judged_count = if candidates > 1 {
            candidates - 1
        } else {
            candidates
        };
        assert_eq!(said["judged"], true, "{name}: {said}");
        assert_eq!(calls[0]["call"], "test", "{name}");
        assert_eq!(
            calls[0]["elements"].as_array().unwrap().len(),
            candidates,
            "{name}: asked of every candidate"
        );
        assert_eq!(calls.len(), 1, "{name}: asked once");
        assert_eq!(
            said["receipt"]["violations"].as_array().unwrap().len(),
            judged_count,
            "{name}: judged where the predicate does not hold: {said}"
        );
        assert_eq!(said["receipt"]["examined"], judged_count, "{name}");
    }
}

/// A class body condition with a matcher written by hand (finding 4674): `matches` is asked of
/// each candidate node of the classes' search regions, of the matcher's kinds only; a trivia
/// matcher's `matchedTriviaPositions` of each root and its candidates, a comment found once, at
/// its own line, named by the node that holds it.
#[test]
fn a_class_body_matcher_written_by_hand_is_asked_of_the_search_s_candidates() {
    let dir = scratch("ts-view-class-search");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("tsconfig.json"),
        json!({ "include": ["src"] }).to_string(),
    )
    .unwrap();
    let text = "export class Trivia {\n  field =\n    // TODO: a real value\n    1\n  m() { return f() }\n}\n";
    std::fs::write(dir.join("src/t.ts"), text).unwrap();
    let request = |matcher: Value| {
        rule_of(
            &dir,
            json!([
                head("classes"),
                step("should", json!([])),
                step(
                    "satisfy",
                    json!([{ "chain": [{ "name": "classNotContain", "from": "@nielspeter/eess-ts", "args": [matcher] }] }])
                ),
                step("rule", json!([{ "id": "by-hand" }])),
            ]),
        )
    };
    let kind_of = |call: &Value, e: &Value| {
        let v = &call["files"][0];
        v["kinds"][v["k"][e["node"].as_u64().unwrap() as usize]
            .as_u64()
            .unwrap() as usize]
            .clone()
    };
    // By kind: only the call is asked of, and it matches.
    let mut calls = Vec::new();
    let said = judged(
        &Engine::new(),
        &request(json!({ "host": 0, "description": "any call", "kinds": ["CallExpression"] })),
        &mut calls,
        &|call| json!({ "results": vec![true; call["elements"].as_array().unwrap().len()] }),
    );
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert_eq!(calls[0]["call"], "matches");
    let asked: Vec<Value> = calls[0]["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| kind_of(&calls[0], e))
        .collect();
    assert_eq!(asked, [json!("CallExpression")]);
    let found = said["receipt"]["violations"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{said}");
    assert_eq!(found[0]["message"], "Trivia contains any call at line 5");
    assert!(
        found[0]["identity"]
            .as_str()
            .unwrap()
            .ends_with("::Trivia.m::any call#1"),
        "{said}"
    );
    // Trivia: the initializer (a literal) is asked once; the comment it names is reported once.
    let comment = text[..text.find("// TODO").unwrap()].encode_utf16().count();
    let mut calls = Vec::new();
    let said = judged(
        &Engine::new(),
        &request(json!({
            "host": 0, "description": "TODO on a numeric literal", "kinds": ["NumericLiteral"], "trivia": true,
        })),
        &mut calls,
        &|call| {
            let results: Vec<Value> = call["elements"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| {
                    if kind_of(call, e) == "NumericLiteral" {
                        json!([comment])
                    } else {
                        json!([])
                    }
                })
                .collect();
            json!({ "results": results })
        },
    );
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(calls[0]["call"], "trivia");
    let found = said["receipt"]["violations"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{said}");
    assert_eq!(
        found[0]["message"],
        "Trivia contains TODO on a numeric literal at line 3"
    );
    // A position that is not one of the file's declines the rule by name.
    let said = judged(
        &Engine::new(),
        &request(
            json!({ "host": 0, "description": "d", "kinds": ["NumericLiteral"], "trivia": true }),
        ),
        &mut Vec::new(),
        &|call| json!({ "results": vec![json!([100_000]); call["elements"].as_array().unwrap().len()] }),
    );
    assert_eq!(said["judged"], false, "{said}");
    assert!(
        said["reason"].as_str().unwrap().contains("not one of"),
        "{said}"
    );
}
