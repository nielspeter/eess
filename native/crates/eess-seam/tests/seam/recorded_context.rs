//! A rule judged from its recorded plan (eess-gherkin's, eess-mermaid's) answers, where its request
//! asks so (`context`), its receipt and the rule in the form the kernel's `terminal` takes (plan
//! 0686, task 82). A host hands both on unread, so what a rule excludes, is named by or demands reaches
//! the verdict only by what stands there.
use std::path::Path;

use eess_seam::Engine;
use serde_json::{Value, json};

use crate::named_corpora::said;
use crate::support::schema::Schema;
use crate::support::{request, scratch};

/// A rule of a dialect's that finds two things, and what names the first of them: a text, and a
/// pattern that has a flag.
struct Finds {
    dialect: &'static str,
    chain: fn() -> Vec<Value>,
    first: &'static str,
    pattern: &'static str,
}

/// Two scenarios of one title in one feature file, asked for unique titles; two classes of a diagram,
/// asked for a base that is none.
const BOTH: [Finds; 2] = [
    Finds {
        dialect: "eess-gherkin",
        chain: || {
            vec![
                json!({ "name": "scenarios", "args": [{ "chain": [{ "name": "features", "args": [{ "roots": ["**"] }] }] }] }),
                step("should", json!([])),
                step("haveUniqueTitles", json!([])),
            ]
        },
        first: "a.feature:3 › Retry",
        pattern: "FEATURE:3",
    },
    Finds {
        dialect: "eess-mermaid",
        chain: || {
            let from = "@nielspeter/eess-mermaid";
            let drawn = "classDiagram\nclass Mail\nclass Order";
            vec![
                json!({ "name": "classes", "from": from, "args": [{ "chain": [{ "name": "diagram", "from": from, "args": [drawn] }] }] }),
                step("should", json!([])),
                step("extend", json!(["Base"])),
            ]
        },
        first: "Mail",
        pattern: "^MAIL",
    },
];

/// The rule of `of` with what `more` writes after it.
fn asked(of: &Finds, name: &str, more: &[Value], members: Value) -> Value {
    let folder = scratch(&format!("{name}-{}", of.dialect));
    std::fs::write(
        folder.join("a.feature"),
        "Feature: A\n\n  Scenario: Retry\n\n  Scenario: Retry\n",
    )
    .unwrap();
    let mut chain = (of.chain)();
    chain.extend(more.iter().cloned());
    let mut body = members;
    body["plan"] = json!({ "chain": chain });
    request(of.dialect, "rule", Some(&folder), body)
}

fn in_the_schema(answer: &Value) {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/eess-plan-1.schema.json");
    Schema::read(&path)
        .check("eess-context-said", answer)
        .unwrap_or_else(|why| panic!("{why}\n{answer}"));
}

/// What the kernel's `terminal` answers of the rule, its receipt and its rule handed on as they came.
fn ended(of: &Finds, name: &str, more: &[Value]) -> Value {
    ended_by("violations", of, name, more)
}

fn ended_by(terminal: &str, of: &Finds, name: &str, more: &[Value]) -> Value {
    let engine = Engine::new();
    let judged = said(&engine, &asked(of, name, more, json!({ "context": true })));
    assert_eq!(judged["judged"], true, "{judged}");
    in_the_schema(&judged);
    let body =
        json!({ "terminal": terminal, "receipt": judged["receipt"], "rule": judged["rule"] });
    said(
        &engine,
        &request("eess", "terminal", Some("/".as_ref()), body),
    )
}

/// How many findings a terminal handed back: two where nothing is excluded. It names those of the
/// receipt by their places, a run of them as one.
fn kept(answer: &Value) -> u64 {
    let runs = answer["result"]["violations"].as_array().unwrap();
    runs.iter()
        .map(|run| match run["at"].as_u64() {
            Some(at) => run["to"].as_u64().map_or(1, |to| to - at),
            None => 1,
        })
        .sum()
}

fn step(name: &str, args: Value) -> Value {
    json!({ "name": name, "args": args })
}

#[test]
fn a_rule_reaches_its_terminal_with_all_that_its_verdict_hangs_on() {
    for of in &BOTH {
        let meta = json!({ "id": "a/titles", "because": "cited", "suggestion": "rename one", "docs": "https://d" });
        let told = ended_by("check", of, "context-meta", &[step("rule", json!([meta]))]);
        for part in ["a/titles", "cited", "rename one", "https://d"] {
            assert!(told.to_string().contains(part), "`{part}` is not in {told}");
        }
        let answer = ended(of, "context-all-kept", &[]);
        assert_eq!(kept(&answer), 2, "{answer}");
        assert_eq!(answer["result"]["evidence"]["examined"], 2, "{answer}");
        for excluded in [
            json!(of.first),
            json!({ "regex": of.pattern, "flags": "i" }),
        ] {
            let answer = ended(
                of,
                "context-excluded",
                &[step("excluding", json!([excluded]))],
            );
            assert_eq!(kept(&answer), 1, "{answer}");
        }
    }
}

#[test]
fn a_stale_exclusion_is_told_and_a_silent_one_is_not() {
    for of in &BOTH {
        let gone =
            |x: Value| ended(of, "context-silent", &[step("excluding", json!([x]))]).to_string();
        let nothing = "This exclusion excludes nothing: 'gone' matches no finding";
        assert!(gone(json!("gone")).contains(nothing));
        let silent = |args: Value| json!({ "chain": [{ "name": "silent", "args": args }] });
        let told = gone(silent(json!(["gone", "only one of the workspaces has it"])));
        assert!(!told.contains("excludes nothing"), "{told}");
        // With no reason it declares nothing, and the finding says what is missing.
        let told = gone(silent(json!(["gone"])));
        assert!(
            told.contains(nothing) && told.contains("states no reason"),
            "{told}"
        );
    }
}

#[test]
fn a_rule_that_excludes_all_it_found_fails_but_where_it_says_so() {
    let all = step("excluding", json!([{ "regex": ".", "flags": "" }]));
    for of in &BOTH {
        let ended = |more: &[Value]| ended(of, "context-all", more).to_string();
        assert!(ended(std::slice::from_ref(&all)).contains("suppressed every one of them"));
        let said_so = ended(&[all.clone(), step("expectAllExcluded", json!([]))]);
        assert!(
            !said_so.contains("suppressed every one of them"),
            "{said_so}"
        );
    }
}

#[test]
fn what_it_says_is_in_its_hosts_words_and_a_host_that_is_none_is_refused() {
    let engine = Engine::new();
    for of in &BOTH {
        let judged = |host: Value| {
            let nothing = step("expectEmpty", json!([]));
            let request = asked(
                of,
                "context-host",
                &[nothing],
                json!({ "context": true, "host": host }),
            );
            said(&engine, &request)
        };
        let python = json!({ "language": "python", "spelling": { "expectEmpty": "expect_empty" } });
        let mut told = judged(python);
        // That the rule says it looks at nothing is handed on beside its list, under the wire's own name: data, and no words.
        let declared = told["rule"].as_object_mut().unwrap().remove("expectEmpty");
        assert_eq!(declared, Some(json!(true)), "{told}");
        let told = told.to_string();
        assert!(
            told.contains(".expect_empty()") && !told.contains("expectEmpty"),
            "{told}"
        );
        let refused = judged(json!({ "language": "cobol" }));
        assert_eq!(refused["judged"], false, "{refused}");
        in_the_schema(&refused);
        assert!(
            refused["reason"].as_str().unwrap().contains("cobol"),
            "{refused}"
        );
    }
}

/// Two citations in one document, the second of a scenario that is none, asked of eess-crossvalidate.
fn citations(name: &str, members: &Value) -> Value {
    let folder = scratch(name);
    std::fs::write(
        folder.join("a.feature"),
        "Feature: A\n\n  Scenario: Retry\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("a.md"),
        "# A\n\n`a.feature` \"Retry\"\n\n`a.feature` \"Gone\"\n",
    )
    .unwrap();
    let made = |name: &str| json!({ "chain": [{ "name": name, "args": [{ "roots": ["**"] }] }] });
    let mut body = members.clone();
    body["function"] = json!("scenarioCitationsResolve");
    if body.get("args").is_none() {
        body["args"] = json!([made("corpus"), made("features")]);
    }
    request("eess-crossvalidate", "call", Some(&folder), body)
}

#[test]
fn a_bindings_receipt_reaches_the_kernels_end_of_a_preset_as_it_came() {
    let engine = Engine::new();
    let judged = said(
        &engine,
        &citations("context-call", &json!({ "context": true })),
    );
    in_the_schema(&judged);
    assert_eq!(judged["judged"], true, "{judged}");
    let body = json!({ "receipt": judged["receipt"], "report": "return" });
    let ended = said(
        &engine,
        &request("eess", "finish-preset", Some("/".as_ref()), body),
    );
    assert_eq!(kept(&ended), 1, "{ended}");
    assert_eq!(ended["result"]["evidence"]["examined"], 2, "{ended}");
    let found = &judged["receipt"]["violations"][0];
    assert!(
        found["message"].as_str().unwrap().contains("'Gone'"),
        "{found}"
    );
    // One it does not read is refused as a rule is, and a host that asks for no `context` is
    // answered as before.
    let refused = said(
        &engine,
        &citations(
            "context-call-refused",
            &json!({ "context": true, "args": [] }),
        ),
    );
    in_the_schema(&refused);
    assert_eq!(refused["judged"], false, "{refused}");
    // What a function of the caller's threw is said as a rule says it.
    let every = |name: &str| json!({ "chain": [{ "name": name, "args": [{ "roots": ["**"] }] }] });
    let args = json!([every("corpus"), every("features"), { "extract": { "host": 1 } }]);
    let call = citations(
        "context-call-threw",
        &json!({ "context": true, "args": args }),
    );
    let answer = engine.judge_with(&call.to_string(), &mut |_| {
        Ok(json!({ "threw": "their own error" }).to_string())
    });
    let answer: Value = serde_json::from_str(&answer).unwrap();
    let threw: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    in_the_schema(&threw);
    assert_eq!(
        (&threw["judged"], &threw["threw"]),
        (&json!(false), &json!("their own error")),
        "{threw}"
    );
    // A corpus of its own is refused in the words of the host that wrote the call.
    let made = |name: &str, roots: Value| json!({ "chain": [{ "name": name, "args": [{ "roots": roots }] }] });
    let args = json!([
        made("corpus", json!(["*.md", "gone/**"])),
        made("features", json!(["**"]))
    ]);
    let python =
        json!({ "language": "python", "spelling": { "expectEmptyRoots": "expect_empty_roots" } });
    for (host, spelt) in [
        (Value::Null, "expectEmptyRoots"),
        (python, "expect_empty_roots"),
    ] {
        let mut members = json!({ "context": true, "args": args });
        if host.is_object() {
            members["host"] = host;
        }
        let said = said(
            &engine,
            &citations(&format!("context-call-{spelt}"), &members),
        );
        in_the_schema(&said);
        let reason = said["reason"].as_str().unwrap_or_default();
        assert!(
            reason.contains("'gone/**' matches no file") && reason.contains(spelt),
            "{said}"
        );
    }
    let plain = said(&engine, &citations("context-call-plain", &json!({})));
    assert_eq!(plain["receipt"]["examined"], 2, "{plain}");
}
