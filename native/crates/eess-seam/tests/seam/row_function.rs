//! `haveTableRowsSatisfying({ columns, row })` with the caller's own `row`, through the seam (bugs
//! 1111 and 1112): the host is asked of every row in one call, and an answer that is no list of
//! texts leaves the rule unjudged by `value-not-data`, said in the words of the request's host.
use eess_seam::Engine;
use serde_json::{Value, json};

use crate::named_corpora::said;
use crate::support::request;

/// Seventeen notes, each with a table of two rows under "Grades": the second holds the grade 9.
fn notes() -> Value {
    let texts: serde_json::Map<String, Value> = (1..=17)
        .map(|n| {
            (
                format!("notes/{n:03}.md"),
                json!(format!(
                    "# Note {n}\n\n## Grades\n\n| Item | Grade |\n| --- | --- |\n| one | 1 |\n| two | 9 |\n"
                )),
            )
        })
        .collect();
    json!({ "root": "/row-function", "options": {}, "texts": texts })
}

/// The rule judged with `row` answering `answer(view)`, as `host` writes it: what the engine said,
/// and how many rows each call of the host asked of.
fn judged(host: Option<Value>, answer: &dyn Fn(&Value) -> Value) -> (Value, Vec<usize>) {
    let engine = Engine::new();
    let c0 = said(
        &engine,
        &request("eess-md", "load", Some("/".as_ref()), notes()),
    );
    assert_eq!(c0["ok"], true, "{c0}");
    let options = json!({ "section": "Grades",
        "columns": { "item": { "regex": "^Item$", "flags": "" }, "grade": { "regex": "^Grade$", "flags": "" } },
        "row": { "host": 0, "as": "function", "description": "", "source": "row" } });
    let chain = json!([
        { "name": "docs", "args": [{ "corpus": "c0" }] },
        { "name": "should", "args": [] },
        { "name": "satisfy", "args": [{ "chain": [{ "name": "haveTableRowsSatisfying", "args": [options] }] }] },
    ]);
    let mut body = json!({ "kind": "rule", "unfiltered": true, "plan": { "chain": chain },
        "corpora": { "c0": { "ticket": c0["ticket"], "key": c0["key"] } } });
    if let Some(host) = host {
        body["host"] = host;
    }
    let mut calls = Vec::new();
    let line = engine.judge_with(
        &request("eess-md", "judge", None, body).to_string(),
        &mut |text: String| {
            let call: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let args = call["args"].as_array().cloned().unwrap_or_default();
            calls.push(args.len());
            let values: Vec<Value> = args.iter().map(|a| answer(&a[0])).collect();
            Ok(json!({ "values": values, "tagged": true }).to_string())
        },
    );
    let answer: Value = serde_json::from_str(&line).unwrap();
    let said: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    (said, calls)
}

fn python() -> Value {
    json!({ "language": "python", "comment": "<!--",
        "spelling": { "haveTableRowsSatisfying": "have_table_rows_satisfying" } })
}

#[test]
fn thirty_four_rows_are_asked_of_in_one_call_and_judged() {
    let (said, calls) = judged(None, &|row| {
        if row["get"]["$byRole"]["grade"] == "9" {
            json!(["grade 9"])
        } else {
            json!([])
        }
    });
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(said["examined"], 17, "{said}");
    assert_eq!(
        said["findings"].as_array().map(Vec::len),
        Some(17),
        "{said}"
    );
    assert_eq!(calls, [34]);
}

#[test]
fn a_row_answer_of_another_kind_leaves_the_rule_unjudged_by_name() {
    const TAKES: &str = "It answers a list of texts, one for each fault of the row, and an empty list for a row that is as it should be. An answer of another kind is not read as no fault, since the row would pass without having been judged: correct the function.";
    for (host, answer, says) in [
        (
            None,
            json!(false),
            "haveTableRowsSatisfying()'s `row` answered `false`",
        ),
        (
            None,
            json!(null),
            "haveTableRowsSatisfying()'s `row` answered `null`",
        ),
        (
            None,
            json!("bad"),
            "haveTableRowsSatisfying()'s `row` answered the text \"bad\"",
        ),
        (
            None,
            json!([1]),
            "haveTableRowsSatisfying()'s `row` answered a list that holds the number 1",
        ),
        (
            Some(python()),
            json!(false),
            "have_table_rows_satisfying()'s `row` answered `False`",
        ),
        (
            Some(python()),
            json!(null),
            "have_table_rows_satisfying()'s `row` answered `None`",
        ),
        (
            Some(python()),
            json!({ "grade": "wrong" }),
            "have_table_rows_satisfying()'s `row` answered a dict",
        ),
    ] {
        let (said, calls) = judged(host, &|_| answer.clone());
        assert_eq!(said["judged"], false, "{answer}: {said}");
        assert_eq!(
            said["reason"],
            format!("value-not-data: {says} for row 1 of the table in notes/001.md. {TAKES}"),
            "{answer}"
        );
        assert_eq!(calls, [34], "{answer}");
    }
}
