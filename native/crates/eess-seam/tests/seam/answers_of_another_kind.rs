//! A caller's anchor rule whose `ids` or `aliases`, and a field's `split`, that answer no list of
//! texts, through the seam (bugs 1122 and 1137): the rule is left unjudged by `value-not-data`, in the words of the
//! request's host, and is never judged by GitHub's ids or by the value unsplit.
use eess_seam::Engine;
use serde_json::{Value, json};

use crate::named_corpora::said;
use crate::support::request;

/// `chain` judged over the texts, every function of the plan answering what `answer(fn)` gives.
fn judged(texts: Value, chain: Value, host: Option<Value>, answer: &dyn Fn(u64) -> Value) -> Value {
    let engine = Engine::new();
    let c0 = said(
        &engine,
        &request(
            "eess-md",
            "load",
            Some("/".as_ref()),
            json!({ "root": "/answers", "options": {}, "texts": texts }),
        ),
    );
    assert_eq!(c0["ok"], true, "{c0}");
    let mut body = json!({ "kind": "rule", "unfiltered": true, "plan": { "chain": chain },
        "corpora": { "c0": { "ticket": c0["ticket"], "key": c0["key"] } } });
    if let Some(host) = host {
        body["host"] = host;
    }
    let line = engine.judge_with(
        &request("eess-md", "judge", None, body).to_string(),
        &mut |text: String| {
            let call: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let id = call["fn"].as_u64().unwrap_or(99);
            let values: Vec<Value> = call["args"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|_| answer(id))
                .collect();
            Ok(json!({ "values": values, "tagged": true }).to_string())
        },
    );
    let answer: Value = serde_json::from_str(&line).unwrap();
    serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap()
}

fn python() -> Value {
    json!({ "language": "python", "comment": "<!--",
        "spelling": { "anchorRule": "anchor_rule", "haveField": "have_field" } })
}

fn function(id: u64) -> Value {
    json!({ "host": id, "as": "function", "description": "" })
}

#[test]
fn ids_of_another_kind_leaves_the_rule_unjudged_by_name() {
    let chain = json!([
        { "name": "links", "args": [{ "corpus": "c0" }] },
        { "name": "should", "args": [] },
        { "name": "resolve", "args": [{ "anchorRule": { "name": "mine", "ids": function(0), "keepsHtmlAnchor": function(1) } }] },
    ]);
    let texts = json!({ "a.md": "# A\n\n## Two Words\n\n[x](#two-words)\n" });
    let own = judged(texts.clone(), chain.clone(), None, &|id| {
        if id == 0 {
            json!(["h0", "h1"])
        } else {
            json!(false)
        }
    });
    assert_eq!(own["judged"], true, "{own}");
    assert_eq!(own["findings"].as_array().map(Vec::len), Some(1), "{own}");
    for (host, answer, says) in [
        (None, json!(false), "(`anchorRule`) answered `false`"),
        (None, json!("xy"), "(`anchorRule`) answered the text \"xy\""),
        (
            None,
            json!([1, 2]),
            "(`anchorRule`) answered a list that holds the number 1",
        ),
        (
            Some(python()),
            json!(null),
            "(`anchor_rule`) answered `None`",
        ),
    ] {
        let said = judged(texts.clone(), chain.clone(), host, &|id| {
            if id == 0 {
                answer.clone()
            } else {
                json!(false)
            }
        });
        assert_eq!(said["judged"], false, "{answer}: {said}");
        assert_eq!(
            said["reason"],
            format!(
                "value-not-data: `ids` of the mine anchor rule {says} for the 2 headings of a.md. It answers a list of texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a rule their author did not write: correct the function."
            ),
            "{answer}"
        );
    }
}

#[test]
fn aliases_of_another_kind_leave_the_rule_unjudged_by_name() {
    let chain = json!([
        { "name": "links", "args": [{ "corpus": "c0" }] },
        { "name": "should", "args": [] },
        { "name": "resolve", "args": [{ "anchorRule": { "name": "mine", "ids": function(0),
            "keepsHtmlAnchor": function(1), "aliases": function(2) } }] },
    ]);
    let texts = json!({ "a.md": "# A\n\n## Two Words\n\n[x](#1)\n" });
    for (host, answer, says) in [
        (None, json!(["1"]), None),
        (
            None,
            json!([1]),
            Some("(`anchorRule`) answered a list that holds the number 1"),
        ),
        (
            Some(python()),
            json!(false),
            Some("(`anchor_rule`) answered `False`"),
        ),
    ] {
        let said = judged(texts.clone(), chain.clone(), host, &|id| match id {
            0 => json!(["h0", "h1"]),
            2 => answer.clone(),
            _ => json!(false),
        });
        let Some(says) = says else {
            assert_eq!(said["findings"], json!([]), "{answer}: {said}");
            continue;
        };
        assert_eq!(said["judged"], false, "{answer}: {said}");
        let opens =
            format!("value-not-data: `aliases` of the mine anchor rule {says} for the id \"h0\".");
        assert!(
            said["reason"]
                .as_str()
                .is_some_and(|reason| reason.starts_with(&opens)),
            "{answer}: {said}"
        );
    }
}

#[test]
fn a_split_of_another_kind_leaves_the_rule_unjudged_by_name() {
    let chain = json!([
        { "name": "docs", "args": [{ "corpus": "c0" }] },
        { "name": "should", "args": [] },
        { "name": "haveField", "args": [{ "label": "Tags", "forms": ["bold"], "split": function(0),
            "oneOf": { "regex": "^a(, bad)?$", "flags": "" } }] },
    ]);
    let texts = json!({ "n.md": "# N\n\n**Tags:** a, bad\n" });
    let parts = judged(texts.clone(), chain.clone(), None, &|_| json!(["a", "bad"]));
    assert_eq!(parts["judged"], true, "{parts}");
    assert_eq!(
        parts["findings"].as_array().map(Vec::len),
        Some(1),
        "{parts}"
    );
    for (host, answer, shown) in [
        (None, json!(false), "`false`"),
        (None, json!("a"), "the text \"a\""),
        (Some(python()), json!(null), "`None`"),
    ] {
        let said = judged(texts.clone(), chain.clone(), host, &|_| answer.clone());
        assert_eq!(said["judged"], false, "{answer}: {said}");
        assert_eq!(
            said["reason"],
            format!(
                "value-not-data: `split` of the field Tags answered {shown} for the value \"a, bad\" at line 3. It answers a list of texts, the values the one value holds. An answer of another kind is not read as the value unsplit, since its parts would not be judged: correct the function."
            ),
            "{answer}"
        );
    }
}
