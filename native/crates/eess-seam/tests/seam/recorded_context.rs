//! A rule judged from its recorded plan (eess-gherkin's) answers, where its request asks so
//! (`context`), its receipt and the rule in the form the kernel's `terminal` takes (plan 0686,
//! task 82). A host hands both on unread, so what a rule excludes, is named by or demands reaches
//! the verdict only by what stands there.
use eess_seam::Engine;
use serde_json::{Value, json};

use crate::named_corpora::said;
use crate::support::{request, scratch};

/// Two scenarios of one title in one feature file, asked for unique titles with what `more` writes.
fn asked(name: &str, more: &[Value], members: Value) -> Value {
    let folder = scratch(name);
    std::fs::write(
        folder.join("a.feature"),
        "Feature: A\n\n  Scenario: Retry\n\n  Scenario: Retry\n",
    )
    .unwrap();
    let mut chain = vec![
        json!({ "name": "scenarios", "args": [{ "chain": [{ "name": "features", "args": [{ "roots": ["**"] }] }] }] }),
        json!({ "name": "should", "args": [] }),
        json!({ "name": "haveUniqueTitles", "args": [] }),
    ];
    chain.extend(more.iter().cloned());
    let mut body = members;
    body["plan"] = json!({ "chain": chain });
    request("eess-gherkin", "rule", Some(&folder), body)
}

/// What the kernel's `terminal` answers of the rule, its receipt and its rule handed on as they came.
fn ended(name: &str, more: &[Value]) -> Value {
    ended_by("violations", name, more)
}

fn ended_by(terminal: &str, name: &str, more: &[Value]) -> Value {
    let engine = Engine::new();
    let judged = said(&engine, &asked(name, more, json!({ "context": true })));
    assert_eq!(judged["judged"], true, "{judged}");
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

const FIRST: &str = "a.feature:3 › Retry";

#[test]
fn a_rule_reaches_its_terminal_with_all_that_its_verdict_hangs_on() {
    let meta = json!({ "id": "a/titles", "because": "cited", "suggestion": "rename one", "docs": "https://d" });
    let told = ended_by("check", "context-meta", &[step("rule", json!([meta]))]).to_string();
    for part in ["a/titles", "cited", "rename one", "https://d"] {
        assert!(told.contains(part), "`{part}` is not in {told}");
    }
    let answer = ended("context-all-kept", &[]);
    assert_eq!(kept(&answer), 2, "{answer}");
    assert_eq!(answer["result"]["evidence"]["examined"], 2, "{answer}");
    for excluded in [json!(FIRST), json!({ "regex": "FEATURE:3", "flags": "i" })] {
        let answer = ended("context-excluded", &[step("excluding", json!([excluded]))]);
        assert_eq!(kept(&answer), 1, "{answer}");
    }
}

#[test]
fn a_stale_exclusion_is_told_and_a_silent_one_is_not() {
    let gone = |x: Value| ended("context-silent", &[step("excluding", json!([x]))]).to_string();
    assert!(gone(json!("gone")).contains("Unused exclusion 'gone'"));
    let silent = json!({ "chain": [{ "name": "silent", "args": ["gone"] }] });
    assert!(
        !gone(silent.clone()).contains("Unused exclusion"),
        "{}",
        gone(silent)
    );
}

#[test]
fn a_rule_that_excludes_all_it_found_fails_but_where_it_says_so() {
    let all = step("excluding", json!([{ "regex": ".", "flags": "" }]));
    let ended = |more: &[Value]| ended("context-all", more).to_string();
    assert!(ended(std::slice::from_ref(&all)).contains("suppressed every one of them"));
    let said_so = ended(&[all, step("expectAllExcluded", json!([]))]);
    assert!(
        !said_so.contains("suppressed every one of them"),
        "{said_so}"
    );
}

#[test]
fn what_it_says_is_in_its_hosts_words_and_a_host_that_is_none_is_refused() {
    let engine = Engine::new();
    let judged = |host: Value| {
        let nothing = step("expectEmpty", json!([]));
        let request = asked(
            "context-host",
            &[nothing],
            json!({ "context": true, "host": host }),
        );
        said(&engine, &request)
    };
    let python = json!({ "language": "python", "spelling": { "expectEmpty": "expect_empty" } });
    let told = judged(python).to_string();
    assert!(
        told.contains(".expect_empty()") && !told.contains("expectEmpty"),
        "{told}"
    );
    let refused = judged(json!({ "language": "cobol" }));
    assert_eq!(refused["judged"], false, "{refused}");
    assert!(
        refused["reason"].as_str().unwrap().contains("cobol"),
        "{refused}"
    );
}
