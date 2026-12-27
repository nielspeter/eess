//! The callback paths with a Rust closure as the host (decision 4200 item 3): `rows()` and
//! `taskItems()` with hand-written predicates and conditions, `select()` answered as views, and
//! `adrEnforcement` before its report. Each runs through the link, as a host's request does.
use std::cell::RefCell;

use serde_json::{Value, json};

use super::{Host, HostTest, is_condition, reference};
use crate::builder::RunError;
use crate::cmd::serve::Link;
use crate::corpus_rule::M;

const A: &str = "# A\n\n## Enforcement\n\n| Clause | Tier | Status |\n| --- | --- | --- |\n| one | 1 | gated |\n| two | 9 | banana |\n\n- [ ] open thing\n- [x] done thing\n- [~] partly\n";
const B: &str = "# B\n\n- [ ] other open\n\nSee [a](a.md) and [gone](gone.md), and [the ref][r].\n\n[r]: a.md\n";

/// A link holding the corpus `c1` of `a.md` and `b.md`, read from their texts.
fn link() -> Link {
    let mut link = Link::new(eess_kernel::Invocation::default());
    let loaded = link.answer(
        &json!({ "op": "corpus", "id": "c1", "root": "/__eess_text_corpus__/h",
        "documents": [["a.md", false, A], ["b.md", false, B]],
        "fileIndex": ["a.md", "b.md"], "roots": ["a.md", "b.md"], "ignore": [],
        "texts": { "a.md": A, "b.md": B } }),
    );
    assert_eq!(loaded["ok"], true, "{loaded}");
    link
}

fn judge(kind: &str, chain: Value) -> Value {
    json!({ "op": "judge", "kind": kind, "unfiltered": true, "plan": { "chain": chain } })
}

fn pattern(source: &str) -> Value {
    json!({ "regex": source, "flags": "" })
}

/// A host answering with `test` per element and `evaluate` over the selection, recording calls.
fn answering<'a>(
    calls: &'a RefCell<Vec<Value>>,
    test: &'a dyn Fn(&Value) -> bool,
    evaluate: &'a dyn Fn(&Value, &Value) -> Option<Value>,
) -> impl FnMut(&str) -> Result<String, String> + 'a {
    move |call: &str| {
        let call: Value = serde_json::from_str(call).map_err(|e| e.to_string())?;
        calls.borrow_mut().push(call.clone());
        let elements = call["elements"].as_array().cloned().unwrap_or_default();
        Ok(match call["call"].as_str() {
            Some("test") => json!({ "values": elements.iter().map(test).collect::<Vec<_>>() }),
            _ => json!({ "violations": elements.iter().filter_map(|e| evaluate(e, &call["context"])).collect::<Vec<_>>() }),
        }
        .to_string())
    }
}

fn finding(ctx: &Value, element: &str, line: &Value, message: &str) -> Value {
    json!({ "rule": ctx["rule"], "ruleId": ctx["ruleId"], "element": element,
        "file": "/h/a.md", "line": line, "message": message })
}

fn messages(answer: &Value) -> Vec<String> {
    answer["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| f["message"].as_str().unwrap_or("").to_string())
        .collect()
}

/// `rows()…satisfy(<predicate>).should().satisfy(<condition>)`: the host is asked once per
/// predicate for every row, and once to evaluate the selected rows, each named by its view (cells,
/// `get` by role, index, line, document, table); its findings are the rule's, with the engine's
/// evidence. Without a host, the same rule is declined.
#[test]
fn a_row_rule_asks_the_host_per_row() {
    let mut link = link();
    let rule = judge(
        "rule",
        json!([
            { "name": "rows", "args": [{ "corpus": "c1" },
                { "columns": { "clause": pattern("^Clause$"), "status": pattern("^Status$") }, "section": "Enforcement" }] },
            { "name": "that", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "are not row two", "as": "predicate" }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 1, "description": "be gated", "as": "condition" }] },
            { "name": "rule", "args": [{ "id": "t/rows" }] },
        ]),
    );
    let calls = RefCell::new(Vec::new());
    let test = |row: &Value| row["get"]["$byRole"]["clause"] != "two";
    let evaluate = |row: &Value, ctx: &Value| {
        (row["get"]["$byRole"]["status"] != "gated")
            .then(|| finding(ctx, "a.md row", &row["line"], "not gated"))
    };
    let mut call = answering(&calls, &test, &evaluate);
    let host = Host::new(&mut call);
    let judged = link.answer_with(&rule, Some(&host));
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(judged["examined"], 1, "{judged}");
    assert!(messages(&judged).is_empty(), "{judged}");
    let calls = calls.borrow().clone();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert_eq!(calls[0]["call"], "test");
    let rows = calls[0]["elements"].as_array().expect("rows");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[1]["cells"], json!(["two", "9", "banana"]));
    assert_eq!(rows[1]["rowIndex"], 1);
    assert_eq!(rows[1]["line"], 8);
    assert_eq!(rows[1]["doc"]["$document"], "a.md");
    assert_eq!(
        rows[1]["table"]["header"],
        json!(["Clause", "Tier", "Status"])
    );
    assert_eq!(calls[1]["call"], "evaluate");
    assert_eq!(calls[1]["context"]["ruleId"], "t/rows");
    assert_eq!(calls[1]["elements"].as_array().map(Vec::len), Some(1));

    // Every row selected: the host's finding is the rule's.
    let calls = RefCell::new(Vec::new());
    let all = |_: &Value| true;
    let mut call = answering(&calls, &all, &evaluate);
    let host = Host::new(&mut call);
    let judged = link.answer_with(&rule, Some(&host));
    assert_eq!(judged["examined"], 2, "{judged}");
    assert_eq!(messages(&judged), ["not gated"], "{judged}");
    assert_eq!(judged["findings"][0]["ruleId"], "t/rows", "{judged}");

    let declined = link.answer(&rule);
    assert_eq!(declined["judged"], false, "{declined}");
}

/// `taskItems()` with a hand-written predicate: the host is asked about every read box in its own
/// state and every unread box read as open, done and unjudged, as `inScope` reads it, so an
/// undeclared mark the predicate reaches is reported; the condition gets the selected boxes. As
/// stock's `collectViolations` runs them: the selection, the condition, then `inScope` (finding
/// 5850; recorded from stock as `logged-boxes-condition-violations-*`).
#[test]
fn a_task_rule_asks_the_host_about_read_and_unread_boxes() {
    let mut link = link();
    let rule = judge(
        "rule",
        json!([
            { "name": "taskItems", "args": [{ "corpus": "c1" }] },
            { "name": "that", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "are open" }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 1, "description": "carry a disposition" }] },
            { "name": "rule", "args": [{ "id": "t/boxes" }] },
        ]),
    );
    let calls = RefCell::new(Vec::new());
    let test = |b: &Value| b["state"] == "open";
    let evaluate = |b: &Value, ctx: &Value| {
        Some(finding(
            ctx,
            b["doc"]["$document"].as_str().unwrap_or(""),
            &b["line"],
            &format!("no disposition: {}", b["text"].as_str().unwrap_or("")),
        ))
    };
    let mut call = answering(&calls, &test, &evaluate);
    let host = Host::new(&mut call);
    let judged = link.answer_with(&rule, Some(&host));
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(judged["examined"], 2, "{judged}");
    let said = messages(&judged);
    assert!(
        said.contains(&"no disposition: open thing".to_string()),
        "{judged}"
    );
    assert!(
        said.contains(&"no disposition: other open".to_string()),
        "{judged}"
    );
    assert!(
        said.iter().any(|m| m.contains("`[~]` is not a box mark")),
        "{judged}"
    );
    // 3 read boxes, as the selection reads them; the condition; then the unread `[~]` three
    // times, as `inScope`'s `membership` reads it (findings 5738, 5850).
    let calls = calls.borrow().clone();
    assert_eq!(calls.len(), 3, "{calls:?}");
    let asked = calls[0]["elements"].as_array().expect("boxes");
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert_eq!(calls[0]["read"], "two");
    assert_eq!(asked[1]["checked"], true);
    assert_eq!(calls[1]["call"], "evaluate");
    let unread = calls[2]["elements"].as_array().expect("boxes");
    assert_eq!(unread.len(), 3, "{unread:?}");
    assert!(unread.iter().all(|b| b["mark"] == "~"), "{unread:?}");
    assert_eq!(unread[2]["state"], "unjudged");
    assert_eq!(calls[2]["read"], "three");
}

/// `taskItems().select()` partitions the read boxes only: the unread `[~]` is never asked about,
/// as stock's selection never reaches `inScope` (finding 5848; recorded from stock as
/// `logged-boxes-select-*`).
#[test]
fn a_task_select_asks_nothing_about_an_unread_box() {
    let mut link = link();
    let calls = RefCell::new(Vec::new());
    let test = |_: &Value| true;
    let evaluate = |_: &Value, _: &Value| None;
    let mut call = answering(&calls, &test, &evaluate);
    let host = Host::new(&mut call);
    for p in [hand_written(0, "are any"), undecidable(0, "are any")] {
        calls.borrow_mut().clear();
        let selected = link.answer_with(
            &judge(
                "select",
                json!([{ "name": "taskItems", "args": [{ "corpus": "c1" }] },
                    { "name": "that", "args": [] }, { "name": "satisfy", "args": [p] }]),
            ),
            Some(&host),
        );
        assert_eq!(selected["judged"], true, "{selected}");
        let asked = tests_asked(&calls);
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0].1.len(), 3, "{asked:?}");
        assert!(asked[0].1.iter().all(|b| b["mark"] != "~"), "{asked:?}");
    }
}

/// `select()` answered as views, with the host evaluating the predicates: `docs()`, `taskItems()`,
/// `rows()`, `links()` and `sections()`; `sourceEmpty` is false over a loaded corpus; without a host,
/// a select holding a hand-written predicate is declined.
#[test]
fn a_select_is_answered_as_views() {
    let mut link = link();
    let calls = RefCell::new(Vec::new());
    let test = |e: &Value| {
        e.as_str() != Some("b.md") && e["doc"]["$document"] != "b.md" && e["state"] != "done"
    };
    let evaluate = |_: &Value, _: &Value| None;
    let mut call = answering(&calls, &test, &evaluate);
    let host = Host::new(&mut call);
    let selected = |link: &mut Link, chain: Value| {
        let a = link.answer_with(&judge("select", chain), Some(&host));
        assert_eq!(a["judged"], true, "{a}");
        a["output"].clone()
    };
    let hand = json!({ "host": 0, "description": "not in b", "as": "predicate" });
    let docs = selected(
        &mut link,
        json!([{ "name": "docs", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
            { "name": "satisfy", "args": [hand] }]),
    );
    assert_eq!(docs["elements"].as_array().map(Vec::len), Some(1), "{docs}");
    assert_eq!(docs["elements"][0]["$document"], "a.md");
    assert_eq!(docs["sourceEmpty"], false);
    let boxes = selected(
        &mut link,
        json!([{ "name": "taskItems", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
            { "name": "satisfy", "args": [hand] }]),
    );
    assert_eq!(
        boxes["elements"].as_array().map(Vec::len),
        Some(1),
        "{boxes}"
    );
    assert_eq!(boxes["elements"][0]["text"], "open thing");
    let rows = selected(
        &mut link,
        json!([{ "name": "rows", "args": [{ "corpus": "c1" }, { "columns": { "tier": pattern("^Tier$") } }] },
            { "name": "that", "args": [] }, { "name": "satisfy", "args": [hand] }]),
    );
    assert_eq!(rows["elements"].as_array().map(Vec::len), Some(2), "{rows}");
    assert_eq!(rows["elements"][0]["get"]["$byRole"]["tier"], "1");
    let links = selected(
        &mut link,
        json!([{ "name": "links", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
            { "name": "areInternal", "args": [] }]),
    );
    let urls: Vec<&Value> = links["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| &l["url"])
        .collect();
    assert_eq!(
        urls,
        [&json!("a.md"), &json!("gone.md"), &json!("a.md")],
        "{links}"
    );
    assert_eq!(
        links["elements"][2]["definition"],
        json!({ "label": "r", "line": 7 }),
        "{links}"
    );
    assert_eq!(links["elements"][0]["doc"]["$document"], "b.md");
    let sections = link.answer_with(
        &judge(
            "select",
            json!([{ "name": "sections", "args": [{ "corpus": "c1" }] }]),
        ),
        Some(&host),
    );
    // A section's view, as `sections()` hands it to a rule (finding 4644's eess-md part: no longer
    // eess-md's JavaScript).
    assert_eq!(sections["judged"], true, "{sections}");
    assert!(
        sections["output"]["elements"]
            .as_array()
            .is_some_and(|e| !e.is_empty()
                && e.iter()
                    .all(|s| s["doc"]["$document"].is_string() && s["name"].is_string())),
        "{sections}"
    );
    let unhosted = link.answer(&judge(
        "select",
        json!([{ "name": "docs", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "x" }] }]),
    ));
    assert_eq!(unhosted["judged"], false, "{unhosted}");
}

/// A select whose predicates reach a link the rule cannot read refuses, as `refuseUndecided`
/// does, with the whole message (the recorder keeps only its first 300 units).
#[test]
fn a_select_that_cannot_answer_refuses_with_the_whole_message() {
    let mut link = Link::new(eess_kernel::Invocation::default());
    // An HTML link whose unquoted values hold a `/`: the parser reads its tag as text.
    let text = "# A\n\nsee <a href=./b.md title=a/b>x</a>\n";
    let loaded = link.answer(
        &json!({ "op": "corpus", "id": "c1", "root": "/__eess_text_corpus__/h",
        "documents": [["a.md", false, text]], "fileIndex": ["a.md", "b.md"], "roots": ["a.md"],
        "ignore": [], "texts": { "a.md": text, "b.md": "# B\n" } }),
    );
    assert_eq!(loaded["ok"], true, "{loaded}");
    let a = link.answer(&judge(
        "select",
        json!([{ "name": "links", "args": [{ "corpus": "c1" }] }]),
    ));
    let refused = a["refused"].as_str().unwrap_or_default();
    assert!(refused.starts_with("select() cannot answer"), "{a}");
    assert!(refused.ends_with("which report it."), "{a}");
}

/// `adrEnforcement` before its report: the merged receipt with its evidence, for the host's
/// `finishPreset`; with a `format`, which only the finishing caller reads. Without `unfiltered`,
/// a `format` is not taken, and the engine reports itself (`report: 'throw'` throws its findings).
#[test]
fn adr_enforcement_hands_back_the_receipt_before_its_report() {
    let mut link = Link::new(eess_kernel::Invocation::default());
    let adr = "# 001 An ADR\n\n## Enforcement\n\n| Clause | Tier | Mechanism | Status |\n| --- | --- | --- | --- |\n| one | 7 | `x.ts` | gated |\n";
    let loaded = link.answer(
        &json!({ "op": "corpus", "id": "c1", "root": "/__eess_text_corpus__/h",
        "documents": [["docs/adr/001-a.md", false, adr]], "fileIndex": ["docs/adr/001-a.md"],
        "roots": ["docs/adr/**"], "ignore": [], "texts": { "docs/adr/001-a.md": adr } }),
    );
    assert_eq!(loaded["ok"], true, "{loaded}");
    let call = |unfiltered: bool, options: Value| {
        json!({ "op": "judge", "kind": "preset", "unfiltered": unfiltered, "plan": { "chain": [
            { "name": "adrEnforcement", "args": [{ "corpus": "c1" }, options] }] } })
    };
    let options = json!({ "verifyCitations": false, "format": "json" });
    let unfinished = link.answer(&call(true, options.clone()));
    assert_eq!(unfinished["judged"], true, "{unfinished}");
    assert_eq!(unfinished["threw"], Value::Null, "{unfinished}");
    assert_eq!(unfinished["examined"], 2, "{unfinished}");
    assert!(
        messages(&unfinished)
            .iter()
            .any(|m| m.contains("no valid tier")),
        "{unfinished}"
    );
    let finished = link.answer(&call(false, options));
    assert_eq!(finished["judged"], false, "{finished}");
    let thrown = link.answer(&call(false, json!({ "verifyCitations": false })));
    assert_eq!(thrown["judged"], true, "{thrown}");
    assert!(
        thrown["threw"]
            .as_str()
            .is_some_and(|t| t.starts_with("ArchRuleError")),
        "{thrown}"
    );
}

/// `adrEnforcement({ tiers })` keeps each tier as the number written: `tiers: [4294967297]` is not
/// tier 1 (it was read as a `u32` and wrapped to 1), so a row of tier 1 has no valid tier, as
/// eess's `tiers.has(Number('1'))` says (`rules/adr.ts` `validateTier`; finding 4980).
#[test]
fn an_adr_tier_past_u32_is_not_wrapped_to_a_small_one() {
    let mut link = Link::new(eess_kernel::Invocation::default());
    let adr = "# 001 An ADR\n\n## Enforcement\n\n| Clause | Tier | Mechanism | Status |\n| --- | --- | --- | --- |\n| one | 1 | `x.ts` | gated |\n";
    let loaded = link.answer(
        &json!({ "op": "corpus", "id": "c1", "root": "/__eess_text_corpus__/h",
        "documents": [["docs/adr/001-a.md", false, adr]], "fileIndex": ["docs/adr/001-a.md"],
        "roots": ["docs/adr/**"], "ignore": [], "texts": { "docs/adr/001-a.md": adr } }),
    );
    assert_eq!(loaded["ok"], true, "{loaded}");
    let mut judged = |tiers: Value| {
        link.answer(
            &json!({ "op": "judge", "kind": "preset", "unfiltered": true, "plan": { "chain": [
            { "name": "adrEnforcement", "args": [{ "corpus": "c1" },
                { "verifyCitations": false, "tiers": tiers }] }] } }),
        )
    };
    let one = judged(json!([1]));
    assert_eq!(one["judged"], true, "{one}");
    assert!(
        !messages(&one).iter().any(|m| m.contains("no valid tier")),
        "{one}"
    );
    let wide = judged(json!([4_294_967_297_u64]));
    assert_eq!(wide["judged"], true, "{wide}");
    assert!(
        messages(&wide)
            .iter()
            .any(|m| m == "clause \"one\" has no valid tier (1–5): got \"1\""),
        "{wide}"
    );
}

/// `honestyAtClose` before its report, as `adrEnforcement` above: the merged receipt of its rules
/// with its evidence, for `rules/ledger.ts`'s own `finishPreset`, whose report options (`format`,
/// `reason`, `expectEmpty`) only that finishing caller reads; without `unfiltered`, the engine
/// reports itself and a `format` is not taken.
#[test]
fn honesty_at_close_hands_back_the_receipt_before_its_report() {
    let mut link = Link::new(eess_kernel::Invocation::default());
    let item = "# 0001 An item\n\n**State:** Done\n\n- [ ] still open\n";
    let loaded = link.answer(
        &json!({ "op": "corpus", "id": "c1", "root": "/__eess_text_corpus__/l",
        "documents": [["work/0001-an-item.md", false, item]], "fileIndex": ["work/0001-an-item.md"],
        "roots": ["work/**"], "ignore": [], "texts": { "work/0001-an-item.md": item } }),
    );
    assert_eq!(loaded["ok"], true, "{loaded}");
    let call = |unfiltered: bool, options: Value| {
        json!({ "op": "judge", "kind": "preset", "unfiltered": unfiltered, "plan": { "chain": [
            { "name": "honestyAtClose", "args": [{ "corpus": "c1" }, options] }] } })
    };
    let options = json!({ "closeInPlace": true, "format": "json", "reason": "r" });
    let unfinished = link.answer(&call(true, options.clone()));
    assert_eq!(unfinished["judged"], true, "{unfinished}");
    assert_eq!(unfinished["threw"], Value::Null, "{unfinished}");
    assert_eq!(unfinished["examined"], 2, "{unfinished}");
    assert!(
        messages(&unfinished)
            .iter()
            .any(|m| m.starts_with("unchecked box with no disposition")),
        "{unfinished}"
    );
    // Each finding written with the keys `rules/ledger.ts`'s `v()` writes, in its order (finding
    // 4640); without them the host wrote every optional member as a key.
    let silent = unfinished["findings"]
        .as_array()
        .and_then(|f| {
            f.iter()
                .find(|f| f["rule"] == crate::rule_ids::ledger::SILENT_OPEN_BOX)
        })
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        silent["keys"],
        json!(["rule", "element", "file", "line", "message", "because"]),
        "{unfinished}"
    );
    let finished = link.answer(&call(false, options));
    assert_eq!(finished["judged"], false, "{finished}");
    let thrown = link.answer(&call(false, json!({ "closeInPlace": true })));
    assert_eq!(thrown["judged"], true, "{thrown}");
    assert!(
        thrown["threw"]
            .as_str()
            .is_some_and(|t| t.starts_with("ArchRuleError")),
        "{thrown}"
    );
}

/// What a host can get wrong is a decline by its reason, never a verdict: an answer that is not
/// JSON, a test answer without values or with another number of them, a function that threw, a
/// host called while it answers; an element it was not asked about leaves every combinator.
#[test]
fn a_host_that_cannot_answer_is_a_reason() {
    let mut not_json = |_: &str| -> Result<String, String> { Ok("nope".into()) };
    let host = Host::new(&mut not_json);
    assert!(
        host.test(0, &["a".into()])
            .is_err_and(|e| e.contains("not JSON"))
    );
    let mut no_values = |_: &str| -> Result<String, String> { Ok("{}".into()) };
    let host = Host::new(&mut no_values);
    assert!(
        host.test(0, &["a".into()])
            .is_err_and(|e| e.contains("no values"))
    );
    let mut short = |_: &str| -> Result<String, String> { Ok(r#"{"values":[]}"#.into()) };
    let host = Host::new(&mut short);
    assert!(
        host.test(0, &["a".into()])
            .is_err_and(|e| e.contains("number"))
    );
    let ctx = crate::builder::Ctx {
        rule: "r".into(),
        because: Some("b".into()),
        rule_id: None,
        suggestion: None,
        docs: None,
        words: eess_kernel::words::Words::default(),
    };
    assert!(
        host.evaluate(0, &[], &ctx)
            .is_err_and(|e| e.contains("no violations"))
    );
    let mut bad = |_: &str| -> Result<String, String> { Ok(r#"{"violations":[1]}"#.into()) };
    let host = Host::new(&mut bad);
    assert!(
        host.evaluate(0, &[], &ctx)
            .is_err_and(|e| e.contains("not one"))
    );
    let mut threw = |_: &str| -> Result<String, String> { Ok(r#"{"threw":"boom"}"#.into()) };
    let host = Host::new(&mut threw);
    assert!(host.test(0, &[]).is_err_and(|e| e.contains("boom")));
    let t: HostTest<usize> = HostTest::new(3, "p".into());
    assert!(matches!(
        t.bind(None, vec![0], &[json!("a")]),
        Err(RunError::Unsupported(_))
    ));
    assert!(t.bind(Some(&host), vec![0], &[json!("a")]).is_err());
    assert!(matches!(t.judge_offered(&0), M::Throws));
    assert_eq!(format!("{t:?}"), "p (host 3)");
    assert_eq!(
        super::context_json(&ctx),
        json!({ "rule": "r", "because": "b" })
    );
    assert_eq!(reference(&json!({ "host": 2 })), Some((2, String::new())));
    assert!(is_condition(&json!({ "as": "condition" }), false));
    assert!(!is_condition(&json!({ "as": "predicate" }), true));
    assert!(is_condition(&json!({}), true));
}

/// A hand-written predicate after another is asked only about the elements the earlier ones admit,
/// as eess's `membership` stops at the first predicate that leaves an element out: after
/// `areOpen()`, the two read open boxes; `select()` never reads the unread `[~]` (finding 5848).
#[test]
fn a_later_predicate_is_asked_only_about_what_reaches_it() {
    let mut link = link();
    let calls = RefCell::new(Vec::new());
    let test = |_: &Value| true;
    let evaluate = |_: &Value, _: &Value| None;
    let mut call = answering(&calls, &test, &evaluate);
    let host = Host::new(&mut call);
    let a = link.answer_with(
        &judge(
            "select",
            json!([{ "name": "taskItems", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
                { "name": "areOpen", "args": [] }, { "name": "and", "args": [] },
                { "name": "satisfy", "args": [{ "host": 0, "description": "any", "as": "predicate" }] }]),
        ),
        Some(&host),
    );
    assert_eq!(
        a["output"]["elements"].as_array().map(Vec::len),
        Some(2),
        "{a}"
    );
    // The two read open boxes as the selection reads them; stock's selection never reaches
    // `inScope`, which alone reads the unread `[~]` (finding 5848).
    let calls = calls.borrow().clone();
    let asked: Vec<&Value> = calls
        .iter()
        .flat_map(|c| c["elements"].as_array().expect("boxes"))
        .collect();
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked.iter().all(|b| b["state"] == "open"), "{asked:?}");
}

/// A row or box condition the host cannot evaluate (no host, or the function threw) declines the
/// rule by that reason; it never stands as a verdict.
#[test]
fn a_condition_the_host_cannot_evaluate_declines_the_rule() {
    let mut link = link();
    let condition = json!({ "host": 0, "description": "be fine", "as": "condition" });
    let rows = judge(
        "rule",
        json!([
            { "name": "rows", "args": [{ "corpus": "c1" }, { "columns": { "tier": pattern("^Tier$") } }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [condition] },
        ]),
    );
    let boxes = judge(
        "rule",
        json!([
            { "name": "taskItems", "args": [{ "corpus": "c1" }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [condition] },
        ]),
    );
    for rule in [&rows, &boxes] {
        let unhosted = link.answer(rule);
        assert_eq!(unhosted["judged"], false, "{unhosted}");
        assert!(
            unhosted["reason"]
                .as_str()
                .is_some_and(|r| r.contains("no host")),
            "{unhosted}"
        );
        let mut threw =
            |_: &str| -> Result<String, String> { Ok(json!({ "threw": "boom" }).to_string()) };
        let host = Host::new(&mut threw);
        let declined = link.answer_with(rule, Some(&host));
        assert_eq!(declined["judged"], false, "{declined}");
        assert!(
            declined["reason"]
                .as_str()
                .is_some_and(|r| r.contains("boom")),
            "{declined}"
        );
    }
}

/// Finding 4645: what `honestyAtClose`'s rules' filters write on stderr (a waiver without a
/// reason, a directive on a rule that declares no id) and the findings their waivers remove come
/// back with the receipt, for the host to write and record on its run.
#[test]
fn honesty_at_close_hands_back_what_its_filters_wrote() {
    let mut link = Link::new(eess_kernel::Invocation::default());
    let item =
        "# 0001 An item\n\n**State:** Done\n\n<!-- eess-exclude md/x -->\n\n- [ ] still open\n";
    let loaded = link.answer(
        &json!({ "op": "corpus", "id": "c1", "root": "/__eess_text_corpus__/w",
        "documents": [["work/0001-an-item.md", false, item]], "fileIndex": ["work/0001-an-item.md"],
        "roots": ["work/**"], "ignore": [], "texts": { "work/0001-an-item.md": item } }),
    );
    assert_eq!(loaded["ok"], true, "{loaded}");
    let unfinished = link.answer(
        &json!({ "op": "judge", "kind": "preset", "unfiltered": true,
        "plan": { "chain": [{ "name": "honestyAtClose",
            "args": [{ "corpus": "c1" }, { "closeInPlace": true }] }] } }),
    );
    assert_eq!(unfinished["judged"], true, "{unfinished}");
    let stderr: Vec<&str> = unfinished["stderr"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    assert!(
        stderr
            .iter()
            .any(|l| l.starts_with("[eess] Undocumented exclusion at ")),
        "{unfinished}"
    );
    assert!(
        stderr.iter().any(|l| l.contains("declares no id")),
        "{unfinished}"
    );
}

/// A plain function the caller wrote (a `beUniqueBy` key) is called back once per element, each
/// document named by reference; what it returned groups them. A predicate that cannot judge a
/// subject answers with its causes, which the rule reports as eess-md does (ADR-021).
#[test]
fn a_plain_function_and_an_undecided_predicate_are_called_back() {
    let mut link = link();
    let calls = RefCell::new(Vec::new());
    let mut call = |text: &str| -> Result<String, String> {
        let c: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        calls.borrow_mut().push(c.clone());
        Ok(match c["call"].as_str() {
            // Every document has the same key: each is a duplicate of the other.
            Some("apply") => json!({ "values": c["args"].as_array().map(|a| vec![json!("same"); a.len()]) }),
            Some("test") => json!({ "values": c["elements"].as_array().map(|e| e.iter().map(|d| {
                if d == "a.md" { json!([{ "file": "/x/a.md", "line": 1, "element": "a.md", "message": "cannot judge a" }]) } else { json!(true) }
            }).collect::<Vec<_>>()) }),
            _ => json!({ "threw": "unexpected" }),
        }
        .to_string())
    };
    let host = Host::new(&mut call);
    let key = json!({ "host": 0, "as": "function", "description": "", "source": "(d) => 'same'" });
    let unique = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "docs", "args": [{ "corpus": "c1" }] }, { "name": "should", "args": [] },
                { "name": "beUniqueBy", "args": [key, "key"] }]),
        ),
        Some(&host),
    );
    assert_eq!(unique["judged"], true, "{unique}");
    let messages: Vec<&str> = unique["findings"]
        .as_array()
        .map(|f| f.iter().filter_map(|x| x["message"].as_str()).collect())
        .unwrap_or_default();
    assert_eq!(messages.len(), 2, "{unique}");
    assert!(
        messages[0].contains("has the same key as 1 other"),
        "{unique}"
    );
    assert_eq!(
        calls.borrow()[0]["args"],
        json!([[{ "$document": "a.md" }], [{ "$document": "b.md" }]])
    );
    let undecided = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "docs", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
                { "name": "satisfy", "args": [{ "host": 1, "description": "p", "as": "predicate" }] },
                { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
        ),
        Some(&host),
    );
    assert_eq!(undecided["judged"], true, "{undecided}");
    assert_eq!(undecided["undecided"], 1, "{undecided}");
    assert!(
        undecided["findings"].as_array().is_some_and(|f| f
            .iter()
            .any(|x| x["message"] == "cannot judge a" && x["bypassFilters"] == true)),
        "{undecided}"
    );
}

/// A recorded call as a plan value names it (`{ chain: [{ name, args }] }`).
fn call(name: &str, args: Value) -> Value {
    json!({ "chain": [{ "name": name, "args": args }] })
}

/// A hand-written predicate as a plan names it.
fn hand_written(id: u64, description: &str) -> Value {
    json!({ "host": id, "description": description, "as": "predicate" })
}

/// A hand-written predicate that has `undecided`, as the host's plan marks it (finding 5665).
fn undecidable(id: u64, description: &str) -> Value {
    json!({ "host": id, "description": description, "as": "predicate", "undecided": true })
}

/// Each `test` call's function and the elements it was asked about, as the host saw them.
fn tests_asked(calls: &RefCell<Vec<Value>>) -> Vec<(u64, Vec<Value>)> {
    calls
        .borrow()
        .iter()
        .filter(|c| c["call"] == "test")
        .map(|c| {
            (
                c["fn"].as_u64().unwrap_or(u64::MAX),
                c["elements"].as_array().cloned().unwrap_or_default(),
            )
        })
        .collect()
}

/// A lift's hand-written document predicate (`inDocuments(p)`) is asked, once, about the
/// documents of the elements the rule reaches, as eess-md's memo asks it, and with `memo` (the
/// host keeps the answers per lift, finding 4695): `b.md` holds the links, `a.md` none, so `a.md`
/// is never asked about. Before, every document of the corpus was.
#[test]
fn a_lifted_predicate_is_asked_only_about_the_documents_the_rule_reaches() {
    let mut link = link();
    let calls = RefCell::new(Vec::new());
    let test = |_: &Value| true;
    let evaluate = |_: &Value, _: &Value| None;
    let mut host = answering(&calls, &test, &evaluate);
    let host = Host::new(&mut host);
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "links", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
                { "name": "satisfy", "args": [call("inDocuments", json!([hand_written(0, "are p")]))] },
                { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
        ),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(judged["examined"], 3, "{judged}");
    assert_eq!(tests_asked(&calls), vec![(0, vec![json!("b.md")])]);
    assert!(calls.borrow().iter().all(|c| c["memo"] == true));
}

/// A lift whose predicate has no `undecided` and answers a cause: `liftToDocument`'s `test()`
/// refuses the first document's, and the rule ends there; the next document is never asked about
/// (finding 5849; recorded from stock as `logged-in-documents-refuses*`).
#[test]
fn a_lift_that_refuses_asks_nothing_more() {
    let mut link = link_of(&[
        ("a.md", "# A\n\n[b](b.md)\n"),
        ("b.md", "# B\n\n[a](a.md)\n"),
    ]);
    let calls = RefCell::new(Vec::new());
    let mut host = |call: &str| {
        let call: Value = serde_json::from_str(call).map_err(|e| e.to_string())?;
        calls.borrow_mut().push(call.clone());
        // Every document gives a cause; asked `until: causes`, the host answers up to the first.
        let cause = json!([{ "element": "e", "file": "docs/a.md", "line": 3, "message": "m" }]);
        let elements = call["elements"].as_array().cloned().unwrap_or_default();
        let answered = if call["until"] == "causes" {
            1
        } else {
            elements.len()
        };
        let values = vec![cause; answered.min(elements.len())];
        Ok(json!({ "values": values }).to_string())
    };
    let host = Host::new(&mut host);
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "links", "args": [{ "corpus": "t1" }] }, { "name": "that", "args": [] },
                { "name": "satisfy", "args": [call("inDocuments", json!([hand_written(0, "are p")]))] },
                { "name": "should", "args": [] }, { "name": "resolve", "args": [] }]),
        ),
        Some(&host),
    );
    assert!(
        judged["refused"]
            .as_str()
            .is_some_and(|r| r.starts_with("test() cannot answer")),
        "{judged}"
    );
    let asked = tests_asked(&calls);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(calls.borrow().iter().all(|c| c["until"] == "causes"));
}

/// A hand-written predicate inside `or()` is asked only about the boxes the predicate before it
/// leaves out (eess's `or` stops at the first that admits), and one inside `inSections(p)` about
/// the sections of the documents that hold boxes. Before, both were never asked, and the rules
/// selected nothing (finding 4695's round).
#[test]
fn a_hand_written_predicate_under_or_and_in_a_section_scope_is_judged() {
    let mut link = link();
    let calls = RefCell::new(Vec::new());
    let test = |e: &Value| e["state"] == "done" || e["name"] == "A" || e["mark"] == " ";
    let evaluate = |_: &Value, _: &Value| None;
    let mut host = answering(&calls, &test, &evaluate);
    let host = Host::new(&mut host);
    let either = call(
        "or",
        json!([hand_written(0, "are done"), hand_written(1, "are open")]),
    );
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "taskItems", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
                { "name": "satisfy", "args": [either] },
                { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
        ),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(judged["examined"], 3, "{judged}");
    let asked = tests_asked(&calls);
    let second: Vec<&Value> = asked
        .iter()
        .filter(|(f, _)| *f == 1)
        .flat_map(|(_, e)| e)
        .collect();
    assert!(!second.is_empty(), "{asked:?}");
    assert!(second.iter().all(|b| b["state"] != "done"), "{asked:?}");
    calls.borrow_mut().clear();
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "taskItems", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
                { "name": "satisfy", "args": [call("inSections", json!([hand_written(2, "are A")]))] },
                { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
        ),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    // The three read boxes of `a.md` sit under its `# A` (its `## Enforcement` holds none).
    assert_eq!(judged["examined"], 2, "{judged}");
    assert!(!tests_asked(&calls).is_empty());
}

/// `links()` judges a hand-written predicate under `not()` (asked about each link once) and an
/// `inDocuments` scope that cannot judge a document (its causes reported as findings, as eess-md
/// reports them); before, both were declined by name (finding 4692).
#[test]
fn links_judge_a_nested_hand_written_predicate_and_an_undecided_scope() {
    let mut link = link();
    let calls = RefCell::new(Vec::new());
    let mut host = |text: &str| -> Result<String, String> {
        let c: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        calls.borrow_mut().push(c.clone());
        let elements = c["elements"].as_array().cloned().unwrap_or_default();
        let values: Vec<Value> = elements
            .iter()
            .map(|e| match e {
                // The document predicate cannot judge `b.md`.
                Value::String(_) => json!([{ "file": "b.md", "line": 1, "element": "b.md", "message": "cannot tell" }]),
                // The link predicate: a link to `a.md`.
                link => json!(link["url"] == "a.md"),
            })
            .collect();
        Ok(json!({ "values": values }).to_string())
    };
    let host = Host::new(&mut host);
    let not_to_a = call("not", json!([hand_written(0, "go to a.md")]));
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "links", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
                { "name": "satisfy", "args": [not_to_a] },
                { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
        ),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(judged["examined"], 1, "{judged}");
    assert_eq!(messages(&judged), vec!["b.md:5 should not exist"]);
    let asked: usize = tests_asked(&calls).iter().map(|(_, e)| e.len()).sum();
    assert_eq!(asked, 3);
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "links", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
                // Predicate 1 has `undecided`, as the host's plan says (finding 5665).
                { "name": "satisfy", "args": [call("inDocuments", json!([undecidable(1, "are told")]))] },
                { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
        ),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(judged["undecided"], 1, "{judged}");
    assert_eq!(messages(&judged), vec!["cannot tell"]);
}

/// A hand-written condition over a selection a lifted predicate decides is called once, on the
/// selection eess-md hands it: not on a selection still waiting for the predicate's answers, and
/// not again when the rule is read again.
#[test]
fn a_condition_is_called_once_on_the_selection_eess_md_hands_it() {
    let mut link = link();
    let calls = RefCell::new(Vec::new());
    let test = |d: &Value| d == "a.md";
    let evaluate = |_: &Value, _: &Value| None;
    let mut host = answering(&calls, &test, &evaluate);
    let host = Host::new(&mut host);
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "taskItems", "args": [{ "corpus": "c1" }] }, { "name": "that", "args": [] },
                { "name": "satisfy", "args": [call("inDocuments", json!([hand_written(0, "are a")]))] },
                { "name": "should", "args": [] },
                { "name": "satisfy", "args": [{ "host": 1, "description": "be counted", "as": "condition" }] }]),
        ),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    let evaluated: Vec<Value> = calls
        .borrow()
        .iter()
        .filter(|c| c["call"] == "evaluate")
        .cloned()
        .collect();
    assert_eq!(evaluated.len(), 1, "{evaluated:?}");
    let docs: Vec<&Value> = evaluated[0]["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|b| &b["doc"]["$document"])
        .collect();
    assert_eq!(docs, vec!["a.md", "a.md"], "{evaluated:?}");
}

/// `agreeWithFolder({ field: { value }, normalize })`: `normalize` is handed only the values the
/// caller's `value` cut, as eess-md hands it, never the text before the cut (finding 4696).
#[test]
fn normalize_is_handed_only_the_values_eess_md_hands_it() {
    let texts = [
        ("work/0001-live.md", "# R\n\n**State:** Draft (soon)\n"),
        ("work/fixed/0002-done.md", "# R\n\n**State:** Fixed now\n"),
    ];
    let mut link = Link::new(eess_kernel::Invocation::default());
    let documents: Vec<Value> = texts.iter().map(|(p, t)| json!([p, false, t])).collect();
    let paths: Vec<&str> = texts.iter().map(|(p, _)| *p).collect();
    let by_path: serde_json::Map<String, Value> = texts
        .iter()
        .map(|(p, t)| ((*p).to_string(), json!(t)))
        .collect();
    let loaded = link.answer(&json!({ "op": "corpus", "id": "c2", "root": "/__eess_text_corpus__/f",
        "documents": documents, "fileIndex": paths, "roots": paths, "ignore": [], "texts": by_path }));
    assert_eq!(loaded["ok"], true, "{loaded}");
    let applied = RefCell::new(Vec::new());
    let mut host = |text: &str| -> Result<String, String> {
        let c: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let values: Vec<Value> = c["args"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|args| {
                let arg = args[0].as_str().unwrap_or("").to_string();
                applied.borrow_mut().push((c["fn"].as_u64(), arg.clone()));
                match c["fn"].as_u64() {
                    // `value`: the first word.
                    Some(0) => json!(arg.split_whitespace().next().unwrap_or("")),
                    _ => json!(arg.to_lowercase()),
                }
            })
            .collect();
        Ok(json!({ "values": values }).to_string())
    };
    let host = Host::new(&mut host);
    let function =
        |id: u64| json!({ "host": id, "as": "function", "description": "", "source": null });
    let options = json!({
        "field": { "label": "State", "forms": ["bold"], "value": function(0) },
        "groups": [{ "values": ["Draft"], "folders": "rest" }, { "values": ["Fixed"], "folders": ["work/fixed/**"] }],
        "direction": "both", "normalize": function(1) });
    let judged = link.answer_with(
        &json!({ "op": "judge", "kind": "rule", "unfiltered": true, "plan": { "chain": [
            { "name": "docs", "args": [{ "corpus": "c2" }] }, { "name": "should", "args": [] },
            { "name": "agreeWithFolder", "args": [options] }] } }),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    let normalized: Vec<String> = applied
        .borrow()
        .iter()
        .filter(|(f, _)| *f == Some(1))
        .map(|(_, v)| v.clone())
        .collect();
    assert!(!normalized.is_empty());
    for v in &normalized {
        assert!(["Draft", "Fixed"].contains(&v.as_str()), "{normalized:?}");
    }
}

/// `agreeWithFolder`'s declared values are handed to `normalize` one call at a time, in declaration
/// order, and none after the first two that collide, as eess-md's `refuse` hands them; a declaration
/// of 20 values is judged, its readings not counted against the 16 rounds (finding 5460).
#[test]
fn declared_values_are_handed_to_normalize_in_order_up_to_a_collision() {
    let run = |groups: Value| -> (Value, Vec<Vec<String>>) {
        let mut link = link_of(&[("work/a/1.md", "# R\n\n**State:** Open\n")]);
        let calls = RefCell::new(Vec::new());
        let mut host = |text: &str| -> Result<String, String> {
            let c: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
            let args: Vec<String> = c["args"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| a[0].as_str().unwrap_or("").to_string())
                .collect();
            let values: Vec<Value> = args.iter().map(|a| json!(a.to_lowercase())).collect();
            calls.borrow_mut().push(args);
            Ok(json!({ "values": values }).to_string())
        };
        let host = Host::new(&mut host);
        let options = json!({ "field": { "label": "State", "forms": ["bold"] }, "groups": groups,
            "direction": "both",
            "normalize": { "host": 0, "as": "function", "description": "", "source": null } });
        let answer = link.answer_with(
            &judge(
                "rule",
                json!([{ "name": "docs", "args": [{ "corpus": "t1" }] },
                    { "name": "should", "args": [] },
                    { "name": "agreeWithFolder", "args": [options] }]),
            ),
            Some(&host),
        );
        (answer, calls.into_inner())
    };
    let (answer, calls) = run(json!([
        { "values": ["Open", "Ready"], "folders": ["work/a/**"] },
        { "values": ["OPEN", "Later"], "folders": ["work/b/**"] }]));
    assert_eq!(
        answer["refused"],
        "agreeWithFolder: groups[1].values: 'OPEN' is also in groups[0] after normalize; a value belongs to one group",
        "{answer}"
    );
    assert_eq!(calls, [["Open"], ["Ready"], ["OPEN"]]);
    let values: Vec<String> = (0..20).map(|i| format!("V{i}")).collect();
    let (answer, calls) = run(json!([
        { "values": ["Open"], "folders": ["work/a/**"] },
        { "values": values, "folders": "rest" }]));
    assert_eq!(answer["judged"], true, "{answer}");
    let asked: Vec<Vec<String>> = std::iter::once("Open".to_string())
        .chain(values)
        .map(|v| vec![v])
        .collect();
    assert_eq!(calls, asked);
}

/// A link holding the corpus `t1` of these texts.
fn link_of(texts: &[(&str, &str)]) -> Link {
    let mut link = Link::new(eess_kernel::Invocation::default());
    let documents: Vec<Value> = texts.iter().map(|(p, t)| json!([p, false, t])).collect();
    let paths: Vec<&str> = texts.iter().map(|(p, _)| *p).collect();
    let by_path: serde_json::Map<String, Value> = texts
        .iter()
        .map(|(p, t)| ((*p).to_string(), json!(t)))
        .collect();
    let loaded = link.answer(&json!({ "op": "corpus", "id": "t1", "root": "/__eess_text_corpus__/t",
        "documents": documents, "fileIndex": paths, "roots": paths, "ignore": [], "texts": by_path }));
    assert_eq!(loaded["ok"], true, "{loaded}");
    link
}

/// Finding 4793: `mentions(…).that().satisfy(not(areInTitleLinks(options)))` is built natively, as
/// eess-md's example `a-link-names-the-record-it-mentions` writes it: a link whose text, less its
/// prefix, is its target's title less the title's prefix is exempt (letter case, markup and
/// whitespace aside); a mention that is the link's whole text, a link to no document, and a
/// mention inside the stripped prefix are not. Before, the predicate was declined.
#[test]
fn are_in_title_links_is_judged_natively() {
    let mut link = link_of(&[
        ("work/bugs/0001-a.md", "# Bug 0001: one\n"),
        (
            "work/bugs/0002-b.md",
            "# Bug 0002: [bug 0001](./0001-a.md) is  *Quoted*\n",
        ),
        ("work/bugs/0003-c.md", "# Bug 0003: bug 0001\n"),
        (
            "docs/notes.md",
            "# Notes\n\n[0002 — bug 0001 is quoted](../work/bugs/0002-b.md)\n\n[bug 0001](../work/bugs/0003-c.md)\n\n[0002 — bug 0001 is quoted](../work/bugs/0009-gone.md)\n\n[bug 0001 — bug 0001 is quoted](../work/bugs/0002-b.md)\n",
        ),
    ]);
    let prefixes = json!({ "linkPrefix": { "regex": "^\\d{4} — ", "flags": "g" },
        "titlePrefix": { "regex": "^(Bug|Plan) \\d{4}: ", "flags": "" } });
    let chain = |not: bool| {
        let title = json!({ "chain": [{ "name": "areInTitleLinks", "args": [prefixes] }] });
        let p = if not {
            call("not", json!([title]))
        } else {
            title
        };
        json!([{ "name": "mentions", "args": [{ "corpus": "t1" }, { "pattern": { "regex": "\\b(?<kind>bug)\\s+(?<n>\\d{4})\\b", "flags": "gi" } }] },
            { "name": "resideInFile", "args": ["docs/notes.md"] },
            { "name": "that", "args": [] }, { "name": "satisfy", "args": [p] }])
    };
    let lines = |answer: &Value| -> Vec<String> {
        assert_eq!(answer["judged"], true, "{answer}");
        answer["output"]["elements"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| format!("{} {}", m["line"], m["text"].as_str().unwrap_or("")))
            .collect()
    };
    let exempt = link.answer(&judge("select", chain(false)));
    assert_eq!(lines(&exempt), ["3 bug 0001"], "{exempt}");
    let judged = link.answer(&judge("select", chain(true)));
    assert_eq!(
        lines(&judged),
        ["5 bug 0001", "7 bug 0001", "9 bug 0001", "9 bug 0001"],
        "{judged}"
    );
}

/// Finding 4792: `fields(…).should().resolveAgainst(vocabulary(c, { terms, normalize }))`, as
/// eess's `check:corpus` writes its lane rules, is judged natively with the caller's `normalize`
/// called back on each term and on each value judged (and on nothing else), and `terms.size` counts
/// what `normalize` made. Before, the option was declined.
#[test]
fn a_vocabulary_normalize_is_called_back_on_terms_and_values() {
    let mut link = link_of(&[
        ("a.md", "# A\n\n**State:** Won’t fix\n"),
        ("b.md", "# B\n\n**State:** Closed\n"),
        ("c.md", "# C\n\n**State:**  open\n"),
    ]);
    let applied = RefCell::new(Vec::new());
    let mut host = |text: &str| -> Result<String, String> {
        let c: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let values: Vec<Value> = c["args"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|args| {
                let arg = args[0].as_str().unwrap_or("").to_string();
                applied.borrow_mut().push(arg.clone());
                // `foldApostrophe`, lowercased: two terms fold into one.
                json!(arg.trim().replace('’', "'").to_lowercase())
            })
            .collect();
        Ok(json!({ "values": values }).to_string())
    };
    let host = Host::new(&mut host);
    let normalize = json!({ "host": 0, "as": "function", "description": "", "source": "(v) => v" });
    let vocabulary = call(
        "vocabulary",
        json!([{ "corpus": "t1" }, { "terms": ["Won't fix", "Open", "OPEN"], "normalize": normalize }]),
    );
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "fields", "args": [{ "corpus": "t1" }, { "label": "State", "forms": ["bold"] }] },
                { "name": "should", "args": [] }, { "name": "resolveAgainst", "args": [vocabulary] }]),
        ),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(
        messages(&judged),
        ["'Closed' (State, line 3) does not resolve against the vocabulary (2 terms)"],
        "{judged}"
    );
    let mut asked = applied.borrow().clone();
    asked.sort();
    asked.dedup();
    assert_eq!(
        asked,
        ["Closed", "OPEN", "Open", "Won't fix", "Won’t fix", "open"]
    );
}

/// What this reader cannot judge in a `terms`/`fields` rule is a decline by its reason, never the
/// refusal eess throws (`judged: true, refused`): a vocabulary glob the kernel's glob reader does
/// not compile (one picomatch never returns on: an extglob across segments compiles since finding
/// 5595, and its answer is the recorded host case `vocabulary-fromFolders-extglob-across-segments`),
/// and a hand-written key with no host to call (finding 4983).
#[test]
fn a_terms_rule_this_reader_cannot_judge_is_declined_not_refused() {
    let mut link = link_of(&[("a.md", "# A\n\n**State:** Open\n")]);
    let vocabulary = call(
        "vocabulary",
        json!([{ "corpus": "t1" }, { "fromFolders": "docs/x\\\\\\\\" }]),
    );
    let judged = link.answer(&judge(
        "rule",
        json!([{ "name": "fields", "args": [{ "corpus": "t1" }, { "label": "State", "forms": ["bold"] }] },
            { "name": "should", "args": [] }, { "name": "resolveAgainst", "args": [vocabulary] }]),
    ));
    assert_eq!(judged["judged"], false, "{judged}");
    assert_eq!(judged["refused"], Value::Null, "{judged}");
    let key = hand_written(0, "(t) => t.value");
    let judged = link.answer(&judge(
        "rule",
        json!([{ "name": "fields", "args": [{ "corpus": "t1" }, { "label": "State", "forms": ["bold"] }] },
            { "name": "should", "args": [] }, { "name": "beUniqueBy", "args": [key, "same"] }]),
    ));
    assert_eq!(judged["judged"], false, "{judged}");
    assert_eq!(judged["refused"], Value::Null, "{judged}");
}

/// `vocabulary(c, { fromHeadings: { files, depth } })`: a depth that is not a whole number is a
/// filter no heading passes (eess: `section.depth !== depth`), not the absence of a filter
/// (finding 4984).
#[test]
fn a_heading_depth_that_is_not_whole_admits_no_heading() {
    let mut link = link_of(&[
        ("a.md", "# A\n\n**State:** Open\n"),
        ("g.md", "# Glossary\n\n## Open\n"),
    ]);
    let mut judged = |depth: Value| {
        let vocabulary = call(
            "vocabulary",
            json!([{ "corpus": "t1" }, { "fromHeadings": { "files": "g.md", "depth": depth } }]),
        );
        let answer = link.answer(&judge(
            "rule",
            json!([{ "name": "fields", "args": [{ "corpus": "t1" }, { "label": "State", "forms": ["bold"] }] },
                { "name": "should", "args": [] }, { "name": "resolveAgainst", "args": [vocabulary] }]),
        ));
        assert_eq!(answer["judged"], true, "{answer}");
        messages(&answer)
    };
    assert_eq!(judged(json!(2)), Vec::<String>::new());
    for depth in [json!(2.5), json!(-1), json!("2")] {
        assert_eq!(
            judged(depth),
            ["'Open' (State, line 3) does not resolve against the vocabulary (0 terms)"]
        );
    }
}

/// `findMentions` throws at the first empty match of the pattern, in the runs it reads and in the
/// unread text (image alt) alike, for the `mentions()` rule as for `select()`: the rule passed over
/// it and judged (finding 4986).
#[test]
fn an_empty_mention_match_is_refused_in_the_rule_and_in_unread_text() {
    let rule = |pattern: &str| {
        judge(
            "rule",
            json!([{ "name": "mentions", "args": [{ "corpus": "t1" }, { "pattern": { "regex": pattern, "flags": "" } }] },
                { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
        )
    };
    let mut link = link_of(&[("a.md", "See ADR-x\n")]);
    let judged = link.answer(&rule("(?<=ADR-)\\d*"));
    assert_eq!(
        judged["refused"],
        "mentions: the pattern /(?<=ADR-)\\d*/ matched an empty string at offset 8 of \"See ADR-x\", so it cannot say where a mention is. Write a pattern that needs at least one character.",
        "{judged}"
    );
    let mut link = link_of(&[("a.md", "![x](a.png)\n")]);
    let judged = link.answer(&rule("(?<=x)y?"));
    assert_eq!(
        judged["refused"],
        "mentions: the pattern /(?<=x)y?/ matched an empty string at offset 1 of \"x\", so it cannot say where a mention is. Write a pattern that needs at least one character.",
        "{judged}"
    );
}

/// `haveTable({ columns, section: '' })`: eess writes the section only when it is truthy
/// (`opts.section ? … : ''`), so an empty name adds nothing to the message (finding 4988).
#[test]
fn an_empty_section_name_is_not_written_into_the_message() {
    let mut link = link_of(&[("a.md", "# A\n\ntext\n")]);
    let judged = link.answer(&judge(
        "rule",
        json!([{ "name": "docs", "args": [{ "corpus": "t1" }] }, { "name": "should", "args": [] },
            { "name": "haveTable", "args": [{ "columns": [pattern("A")], "section": "" }] }]),
    ));
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(
        messages(&judged),
        ["no table with the required columns (/A/)"],
        "{judged}"
    );
}

/// A pattern eess tests as the caller's own RegExp carries its `lastIndex` from one test to the
/// next under `g` or `y` (`/ADR/y` over `my-ADR.md` is false in eess, `/^ADR/g` over three ADRs
/// `[true, false, true]`): declined by that reason, where it was judged as if the flag were not
/// there (finding 4990).
#[test]
fn a_caller_tested_pattern_with_g_or_y_is_declined() {
    let mut link = link_of(&[("a.md", "# A\n\n| A |\n| --- |\n| 1 |\n")]);
    let flagged = |flags: &str| json!({ "regex": "a", "flags": flags });
    for flags in ["g", "y", "gi"] {
        let judged = link.answer(&judge(
            "rule",
            json!([{ "name": "docs", "args": [{ "corpus": "t1" }] }, { "name": "that", "args": [] },
                { "name": "haveNameMatching", "args": [flagged(flags)] },
                { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
        ));
        assert_eq!(judged["judged"], false, "{judged}");
        assert!(
            judged["reason"]
                .as_str()
                .is_some_and(|r| r.contains("lastIndex")),
            "{judged}"
        );
        let judged = link.answer(&judge(
            "rule",
            json!([{ "name": "docs", "args": [{ "corpus": "t1" }] }, { "name": "should", "args": [] },
                { "name": "haveTable", "args": [{ "columns": [flagged(flags)] }] }]),
        ));
        assert_eq!(judged["judged"], false, "{judged}");
    }
    let judged = link.answer(&judge(
        "rule",
        json!([{ "name": "docs", "args": [{ "corpus": "t1" }] }, { "name": "that", "args": [] },
            { "name": "haveNameMatching", "args": [flagged("i")] },
            { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
    ));
    assert_eq!(judged["judged"], true, "{judged}");
}

/// A hand-written condition after `mentions(…).should()` (`check:corpus`' `be counted`) is
/// evaluated by the host on the selected mentions' views, as `sections()`' is. Before, it was
/// declined.
#[test]
fn a_mention_condition_is_evaluated_by_the_host() {
    let mut link = link_of(&[("a.md", "# A\n\nSee bug 0001 and [bug 0002](a.md).\n")]);
    let calls = RefCell::new(Vec::new());
    let test = |_: &Value| true;
    let evaluate = |e: &Value, ctx: &Value| {
        (e["text"] == "bug 0002").then(|| finding(ctx, "a.md:3", &json!(3), "counted"))
    };
    let mut call = answering(&calls, &test, &evaluate);
    let host = Host::new(&mut call);
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "mentions", "args": [{ "corpus": "t1" }, { "pattern": { "regex": "bug \\d{4}", "flags": "g" } }] },
                { "name": "should", "args": [] },
                { "name": "satisfy", "args": [{ "host": 3, "description": "be counted", "as": "condition" }] }]),
        ),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(judged["examined"], 2, "{judged}");
    assert_eq!(messages(&judged), ["counted"], "{judged}");
    let evaluated: Vec<Value> = calls
        .borrow()
        .iter()
        .filter(|c| c["call"] == "evaluate")
        .map(|c| c["elements"].clone())
        .collect();
    assert_eq!(evaluated.len(), 1, "{evaluated:?}");
    // The view as eess-md makes it: the link to its own document resolved as `self`.
    assert_eq!(evaluated[0][1]["link"]["target"]["kind"], "self");
}

/// `docs(…).should().satisfy(haveTableRowsSatisfying({ section, columns, row }))`, as
/// `adrEnforcement` writes its own rules (`rules/adr.ts`, judged rule by rule when eess-md's source
/// is imported): the caller's `row` is called back once on each row's view (`MdRow`: cells, `get` by
/// role, index, table and document), and each message it returns is a finding at the table's line.
/// Before, the condition was declined.
#[test]
fn table_rows_are_judged_by_the_caller_s_row_function() {
    let mut link = link();
    let applied = RefCell::new(Vec::new());
    let mut host = |text: &str| -> Result<String, String> {
        let c: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let values: Vec<Value> = c["args"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|args| {
                let row = &args[0];
                applied.borrow_mut().push(row.clone());
                let tier = row["get"]["$byRole"]["tier"].as_str().unwrap_or("");
                if tier == "1" {
                    json!([])
                } else {
                    json!([format!(
                        "clause \"{}\" has tier {tier}",
                        row["cells"][0].as_str().unwrap_or("")
                    )])
                }
            })
            .collect();
        Ok(json!({ "values": values }).to_string())
    };
    let host = Host::new(&mut host);
    let options = json!({ "section": { "regex": "^enforcement$", "flags": "i" },
        "columns": { "tier": { "regex": "^tier$", "flags": "i" }, "status": { "regex": "^status$", "flags": "i" } },
        "row": { "host": 0, "as": "function", "description": "", "source": "(ctx) => validateTier(ctx, tiers)" } });
    let judged = link.answer_with(
        &judge(
            "rule",
            json!([{ "name": "docs", "args": [{ "corpus": "c1" }] }, { "name": "should", "args": [] },
                { "name": "satisfy", "args": [call("haveTableRowsSatisfying", json!([options]))] }]),
        ),
        Some(&host),
    );
    assert_eq!(judged["judged"], true, "{judged}");
    assert_eq!(messages(&judged), ["clause \"two\" has tier 9"], "{judged}");
    let findings = judged["findings"].as_array().cloned().unwrap_or_default();
    assert_eq!(findings[0]["element"], "a.md (/^enforcement$/i row 2)");
    assert_eq!(findings[0]["line"], 5);
    let rows = applied.borrow();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[1]["rowIndex"], 1);
    assert_eq!(rows[1]["doc"]["$document"], "a.md");
}

/// eess-md's example `a-named-code-reference-appears-in-the-cited-file`, `violating-empty-name`,
/// judged with `EESS_MD_NATIVE_SABOTAGE` set to `env` in the run: the answer and what it said on
/// stderr.
fn judged_with_sabotage(env: Option<&str>) -> (Value, Vec<String>) {
    let texts = [
        (
            "docs/refs.md",
            "# References\n\nThe index is built by `pathSuffixIndex.` (`src/index.py:1`).\n",
        ),
        (
            "src/index.py",
            "def pathSuffixIndex(paths):\n    return paths\n",
        ),
    ];
    const NAMED: &str = r"`(?<name>[A-Za-z_$][\w$.]*)(?:\([^`)]*\))?`(?<gap>[^`\n]{0,12})`(?<path>[\w./@-]+\.[A-Za-z]+):(?<line>\d+)(?:-(?<end>\d+))?`";
    let run = eess_kernel::Invocation {
        env: env
            .map(|v| ("EESS_MD_NATIVE_SABOTAGE".to_string(), v.to_string()))
            .into_iter()
            .collect(),
        ..eess_kernel::Invocation::default()
    };
    let mut link = Link::new(run);
    let paths: Vec<&str> = texts.iter().map(|(p, _)| *p).collect();
    let by_path: serde_json::Map<String, Value> = texts
        .iter()
        .map(|(p, t)| ((*p).to_string(), json!(t)))
        .collect();
    let loaded = link.answer(&json!({ "op": "corpus", "id": "m1", "root": "/__eess_text_corpus__/m",
        "documents": [["docs/refs.md", false, texts[0].1]], "fileIndex": paths, "roots": ["docs/refs.md"],
        "ignore": [], "texts": by_path }));
    assert_eq!(loaded["ok"], true, "{loaded}");
    let answer = link.answer(&judge(
        "rule",
        json!([{ "name": "mentions", "args": [{ "corpus": "m1" }, { "pattern": { "regex": NAMED, "flags": "g" }, "keepBackticks": true }] },
            { "name": "should", "args": [] }, { "name": "appearInTheCitedFile", "args": [] }]),
    ));
    (answer, link.take_stderr())
}

/// A non-vacuity probe's engine mutant (`mutants.rs`, findings 4796 and 4850), switched on by the
/// host's `EESS_MD_NATIVE_SABOTAGE` in a library built with `nonvacuity-mutants`:
/// `name-rule-removed` passes a cited name with nothing after its last dot, which the rule reports
/// otherwise; the judgement says so on stderr first; an unknown name is refused by name; and
/// without the variable the verdict is the rule's.
#[cfg(feature = "nonvacuity-mutants")]
#[test]
fn an_engine_mutant_is_loud_and_changes_only_its_own_judgement() {
    assert_eq!(crate::mutants::MUTANT_VAR, "EESS_MD_NATIVE_SABOTAGE");
    let (plain, said) = judged_with_sabotage(None);
    assert_eq!(plain["judged"], true, "{plain}");
    assert_eq!(messages(&plain).len(), 1, "{plain}");
    assert!(said.is_empty(), "{said:?}");
    let (mutated, said) = judged_with_sabotage(Some("name-rule-removed"));
    assert_ne!(messages(&mutated), messages(&plain), "{mutated}");
    assert!(
        said.first()
            .is_some_and(|l| l.contains("SABOTAGE ON (name-rule-removed)")),
        "{said:?}"
    );
    let (refused, _) = judged_with_sabotage(Some("no-such-mutant"));
    assert!(
        refused.to_string().contains("no mutant `no-such-mutant`"),
        "{refused}"
    );
    let (after, _) = judged_with_sabotage(None);
    assert_eq!(messages(&after), messages(&plain));
}

/// The build that ships has no engine mutants (finding 4850): `EESS_MD_NATIVE_SABOTAGE` in the run,
/// a mutant's name or one the engine never had, changes nothing and says nothing. (The seam does
/// not even carry the variable to the engine: `eess_seam::ENV_READ` leaves it out.)
#[cfg(not(feature = "nonvacuity-mutants"))]
#[test]
fn the_build_that_ships_reads_no_engine_mutant() {
    let (plain, said) = judged_with_sabotage(None);
    assert_eq!(plain["judged"], true, "{plain}");
    assert_eq!(messages(&plain).len(), 1, "{plain}");
    assert!(said.is_empty(), "{said:?}");
    for spec in ["name-rule-removed", "no-such-mutant"] {
        let (asked, said) = judged_with_sabotage(Some(spec));
        assert_eq!(messages(&asked), messages(&plain), "{spec}: {asked}");
        assert_eq!(asked["judged"], true, "{spec}: {asked}");
        assert!(said.is_empty(), "{spec}: {said:?}");
    }
}

/// `parses`: how many document texts the process has parsed, which eess-md's `parseMemoStats()`
/// reports natively (finding 4796): a corpus of a text not parsed before adds to it. (Other tests
/// parse in the same process, so only the growth is pinned.)
#[test]
fn parses_counts_the_document_texts_the_engine_parsed() {
    let mut link = Link::new(eess_kernel::Invocation::default());
    let count = |link: &mut Link| link.answer(&json!({ "op": "parses" }))["value"].as_u64();
    let before = count(&mut link).unwrap_or(u64::MAX);
    let text = "# A text no other test holds: parses_counts_the_document_texts\n";
    let loaded = link.answer(
        &json!({ "op": "corpus", "id": "p1", "root": "/__eess_text_corpus__/p",
        "documents": [["p.md", false, text]], "fileIndex": ["p.md"], "roots": ["p.md"],
        "ignore": [], "texts": { "p.md": text } }),
    );
    assert_eq!(loaded["ok"], true, "{loaded}");
    assert!(count(&mut link).is_some_and(|after| after > before));
}

/// A `docs()` rule over `a.md` and `b.md` whose predicate `0` answers, for every document, `two`
/// when asked two-valued and `three` when asked as `membership` judges it, beside predicate `1`
/// (which has `undecided` and answers `true`) when `three_valued`: the judgement, and each call the
/// host was asked.
fn valued(two: &Value, three: &Value, three_valued: bool) -> (Value, Vec<Value>) {
    let mut link = link();
    let mut chain = vec![
        json!({ "name": "docs", "args": [{ "corpus": "c1" }] }),
        json!({ "name": "that", "args": [] }),
        json!({ "name": "satisfy", "args": [{ "host": 0, "description": "valued", "as": "predicate" }] }),
    ];
    if three_valued {
        chain.push(json!({ "name": "satisfy", "args": [{ "host": 1, "description": "able", "as": "predicate", "undecided": true }] }));
    }
    chain.push(json!({ "name": "should", "args": [] }));
    chain.push(json!({ "name": "haveSection", "args": ["Z"] }));
    let calls = RefCell::new(Vec::new());
    let mut call = |text: &str| -> Result<String, String> {
        let call: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        calls.borrow_mut().push(call.clone());
        let n = call["elements"].as_array().map_or(0, Vec::len);
        let value = if call["read"] == "three" { three } else { two };
        Ok(match call["fn"].as_u64() {
            Some(0) if value.get("threw").is_some() => value.clone(),
            Some(0) => json!({ "values": vec![value.clone(); n] }),
            _ => json!({ "values": vec![json!(true); n] }),
        }
        .to_string())
    };
    let host = Host::new(&mut call);
    let judged = link.answer_with(&judge("rule", Value::Array(chain)), Some(&host));
    (judged, calls.into_inner())
}

/// A `test()` that answered other than a boolean is read as stock reads it where it is read
/// (findings 5665, 5713): the host is asked it as its context asks it, `two` where no predicate of
/// the selection has `undecided` (its truthiness) and `three` where one has (`membership`'s spread,
/// made by the host: `'ab'` spreads into `'a'` and `'b'`, whose members are `undefined`: one
/// finding, its members `undefined`); a spread that makes no cause admits; one that threw is the
/// function's throw.
#[test]
fn a_test_that_answers_other_than_a_boolean_is_read_as_its_selection_reads_it() {
    let undefined = json!({ "$undefined": true });
    let letter =
        json!({ "element": undefined, "file": undefined, "line": undefined, "message": undefined });
    let ab = json!([letter, letter]);
    let (two, calls) = valued(&json!(true), &ab, false);
    assert_eq!(two["examined"], 2, "{two}");
    assert_eq!(messages(&two), ["missing section \"Z\""; 2], "{two}");
    assert!(calls.iter().all(|c| c["read"] == "two"), "{calls:?}");

    let (three, calls) = valued(&json!(true), &ab, true);
    assert!(calls.iter().all(|c| c["read"] == "three"), "{calls:?}");
    assert_eq!(three["examined"], 0, "{three}");
    let findings = three["findings"].as_array().expect("findings");
    assert_eq!(findings.len(), 1, "{three}");
    let f = &findings[0];
    assert_eq!(f["bypassFilters"], true, "{f}");
    for key in ["element", "file", "line", "message"] {
        assert_eq!(f[key], Value::Null, "{key}: {f}");
    }
    assert_eq!(
        f["keys"],
        json!(["rule", "element", "file", "line", "message", "suggestion"]),
        "{f}"
    );

    assert_eq!(valued(&json!(false), &json!([]), false).0["examined"], 0);
    assert_eq!(valued(&json!(false), &json!([]), true).0["examined"], 2);

    let spread = "Spread syntax requires ...iterable[Symbol.iterator] to be a function";
    let zero = json!({ "threw": spread });
    assert_eq!(valued(&json!(false), &zero, false).0["examined"], 0);
    let (threw, _) = valued(&json!(false), &zero, true);
    assert_eq!(threw["judged"], false, "{threw}");
    assert!(
        threw["reason"]
            .as_str()
            .is_some_and(|r| r.contains("Spread syntax")),
        "{threw}"
    );
}

/// A cause that is `null` is carried to where stock reads it (finding 5711): reporting it reads its
/// `file`, so the host is asked to throw that `TypeError`; a cause whose members are of another
/// kind is reported with them as the caller wrote them.
#[test]
fn a_cause_that_is_null_or_of_other_members_is_read_as_stock_reads_it() {
    let nul = json!([{ "$cause": "null" }]);
    let (threw, calls) = valued(&json!(true), &nul, true);
    assert_eq!(threw["judged"], false, "{threw}");
    assert_eq!(
        calls.last(),
        Some(
            &json!({ "call": "raise", "error": { "name": "TypeError", "message": "Cannot read properties of null (reading 'file')" } })
        ),
        "{calls:?}"
    );
    // Two-valued, the value's truthiness is all that is read.
    assert_eq!(valued(&json!(true), &nul, false).0["examined"], 2);

    let other = json!([{ "element": 7, "file": "a.md", "line": "two", "message": null }]);
    let (three, _) = valued(&json!(true), &other, true);
    let findings = three["findings"].as_array().expect("findings");
    assert_eq!(findings.len(), 1, "{three}");
    let f = &findings[0];
    assert_eq!(f["element"], 7, "{f}");
    assert_eq!(f["line"], "two", "{f}");
    assert_eq!(f["message"], json!({ "$null": true }), "{f}");
}
