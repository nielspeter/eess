//! `mentions({ resolve: { anchorRule } })` through the seam (bug 1136): the author's function is
//! handed each mention's target as the author's own `ids` make it, and an `ids` that breaks its
//! contract refuses the rule, in the words of the request's host.
use eess_seam::Engine;
use serde_json::{Value, json};

use crate::named_corpora::said;
use crate::support::request;

/// What the engine said of `mentions(…).that().satisfy(<links to no anchor>).should().notExist()`,
/// `ids` answering `ids`, and the fragment of each target the predicate was handed.
fn judged(ids: &Value, host: Option<Value>) -> (Value, Vec<String>) {
    let engine = Engine::new();
    let c0 = said(
        &engine,
        &request(
            "eess-md",
            "load",
            Some("/".as_ref()),
            json!({ "root": "/mentions", "options": {},
                "texts": { "a.md": "# A\n\n## Two Words\n\nSee [plan 1](#two-words).\n" } }),
        ),
    );
    assert_eq!(c0["ok"], true, "{c0}");
    let function = |id: u64| json!({ "host": id, "as": "function", "description": "" });
    let chain = json!([
        { "name": "mentions", "args": [{ "corpus": "c0" }, {
            "pattern": { "regex": "plan \\d", "flags": "g" },
            "resolve": { "anchorRule": { "name": "mine", "ids": function(0), "keepsHtmlAnchor": function(1) } },
        }] },
        { "name": "that", "args": [] },
        { "name": "satisfy", "args": [{ "host": 2, "as": "predicate", "description": "link to no anchor" }] },
        { "name": "should", "args": [] },
        { "name": "notExist", "args": [] },
    ]);
    let mut body = json!({ "kind": "rule", "unfiltered": true, "plan": { "chain": chain },
        "corpora": { "c0": { "ticket": c0["ticket"], "key": c0["key"] } } });
    if let Some(host) = host {
        body["host"] = host;
    }
    let mut handed = Vec::new();
    let line = engine.judge_with(
        &request("eess-md", "judge", None, body).to_string(),
        &mut |text: String| {
            let call: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let each = |of: &str| call[of].as_array().cloned().unwrap_or_default();
            if call["call"] == "test" {
                let elements = each("elements");
                let missed = elements.iter().map(|mention| {
                    let kind = mention["link"]["target"]["fragment"]["kind"].clone();
                    handed.push(kind.as_str().unwrap_or_default().to_string());
                    kind != "found"
                });
                return Ok(json!({ "values": missed.collect::<Vec<bool>>() }).to_string());
            }
            let other = json!(false);
            let answer = if call["fn"] == 0 { ids } else { &other };
            Ok(json!({ "values": vec![answer; each("args").len()], "tagged": true }).to_string())
        },
    );
    let answer: Value = serde_json::from_str(&line).unwrap();
    (
        serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap(),
        handed,
    )
}

#[test]
fn a_mention_s_target_is_read_by_the_author_s_ids() {
    let (missed, handed) = judged(&json!(["h0", "h1"]), None);
    assert_eq!(missed["judged"], true, "{missed}");
    assert_eq!(
        missed["findings"].as_array().map(Vec::len),
        Some(1),
        "{missed}"
    );
    assert_eq!(handed, ["absent"]);
    let (hit, handed) = judged(&json!(["a", "two-words"]), None);
    assert_eq!(hit["judged"], true, "{hit}");
    assert_eq!(hit["findings"], json!([]), "{hit}");
    assert_eq!(handed, ["found"]);
}

#[test]
fn an_ids_that_breaks_its_contract_refuses_a_rule_over_mentions() {
    let python = json!({ "language": "python", "comment": "<!--",
        "spelling": { "anchorRule": "anchor_rule" } });
    for (host, ids, key, says) in [
        (
            None,
            json!(false),
            "reason",
            "value-not-data: `ids` of the mine anchor rule (`anchorRule`) answered `false`",
        ),
        (
            Some(python),
            json!(null),
            "reason",
            "value-not-data: `ids` of the mine anchor rule (`anchor_rule`) answered `None`",
        ),
        (
            None,
            json!(["h0"]),
            "refused",
            "anchors: the mine rule gave 1 ids for the 2 headings of a.md",
        ),
    ] {
        let (answer, handed) = judged(&ids, host);
        assert!(
            answer[key]
                .as_str()
                .is_some_and(|said| said.starts_with(says)),
            "{ids}: {answer}"
        );
        assert_eq!(handed, Vec::<String>::new(), "{ids}");
    }
}
