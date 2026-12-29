//! A caller's anchor rule whose `ids` or `aliases`, and a field's `split`, that answer anything but
//! a list of texts (bugs 1122 and 1137): the rule is declined by name and never judged by the stand-in the reader uses
//! while it waits (GitHub's ids; the value unsplit).
use std::cell::RefCell;

use serde_json::{Value, json};

use super::Host;
use super::tests_reads::{link_of, rule};

const FUNCTION: &str = "function";

/// The rule judged, each function of the plan answered by `answer(fn, arguments)`: what the engine
/// said, and the calls it made (`[fn, number of argument lists]`).
fn judged(
    texts: &[(&str, &str)],
    chain: Value,
    host: Option<Value>,
    answer: &dyn Fn(u64, &Value) -> Value,
) -> (Value, Vec<(u64, usize)>) {
    let mut link = link_of(texts);
    let calls = RefCell::new(Vec::new());
    let mut ask = |text: &str| -> Result<String, String> {
        let call: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        assert_eq!(call["call"], "apply", "{call}");
        let id = call["fn"].as_u64().unwrap_or(99);
        let args = call["args"].as_array().cloned().unwrap_or_default();
        calls.borrow_mut().push((id, args.len()));
        let values: Vec<Value> = args.iter().map(|a| answer(id, a)).collect();
        Ok(json!({ "values": values, "tagged": true }).to_string())
    };
    let ask = Host::new(&mut ask);
    let mut request = rule(chain);
    if let Some(host) = host {
        request["host"] = host;
    }
    let said = link.answer_with(&request, Some(&ask));
    (said, calls.into_inner())
}

fn python() -> Value {
    json!({ "language": "python", "comment": "<!--",
        "spelling": { "anchorRule": "anchor_rule", "haveField": "have_field" } })
}

/// `links(c).should().resolve({ anchorRule: { name: 'mine', ids, keepsHtmlAnchor } })`: `ids` is
/// function 0, `keepsHtmlAnchor` function 1.
fn links_under_my_rule() -> Value {
    json!([
        { "name": "links", "args": [{ "corpus": "t1" }] },
        { "name": "should", "args": [] },
        { "name": "resolve", "args": [{ "anchorRule": { "name": "mine",
            "ids": { "host": 0, "as": FUNCTION, "description": "" },
            "keepsHtmlAnchor": { "host": 1, "as": FUNCTION, "description": "" } } }] },
    ])
}

/// A link whose fragment is GitHub's id of the heading it means.
const LINKED: &[(&str, &str)] = &[("a.md", "# A\n\n## Two Words\n\n[x](#two-words)\n")];

/// `ids` answering `ids`, `keepsHtmlAnchor` answering false.
fn ids_answering(texts: &[(&str, &str)], host: Option<Value>, ids: &Value) -> Value {
    judged(texts, links_under_my_rule(), host, &|id, _| {
        if id == 0 { ids.clone() } else { json!(false) }
    })
    .0
}

/// What stays: a rule that answers a list of texts judges the link by its own ids.
#[test]
fn an_anchor_rule_that_answers_its_ids_judges_the_links_by_them() {
    let other = ids_answering(LINKED, None, &json!(["h0", "h1"]));
    assert_eq!(other["judged"], true, "{other}");
    let messages: Vec<&str> = other["findings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["message"].as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "broken fragment: \"#two-words\" is no heading or anchor in this document under the mine anchor rule"
        ]
    );
    let same = ids_answering(LINKED, None, &json!(["a", "two-words"]));
    assert_eq!(same["judged"], true, "{same}");
    assert_eq!(same["findings"], json!([]), "{same}");
    // Another number of ids than headings is still eess-md's own configuration error.
    let short = ids_answering(LINKED, None, &json!(["a"]));
    assert_eq!(
        short["refused"],
        "anchors: the mine rule gave 1 ids for the 2 headings of a.md; it must give one id per heading, in order.",
        "{short}"
    );
}

/// Bug 1122: `ids` answering anything but a list of texts declines the rule. Before, each was read
/// as "not answered yet" for good, the link was judged by GitHub's ids, and it passed.
#[test]
fn ids_of_another_kind_declines_the_rule_and_never_stands_in_github_s() {
    const TAKES: &str = "It answers a list of texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a rule their author did not write: correct the function.";
    for (answer, host, shown, step) in [
        (json!(false), None, "`false`", "anchorRule"),
        (json!(true), None, "`true`", "anchorRule"),
        (json!(null), None, "`null`", "anchorRule"),
        (
            json!({ "$undefined": true }),
            None,
            "nothing (`undefined`)",
            "anchorRule",
        ),
        (json!("x"), None, "the text \"x\"", "anchorRule"),
        (json!("xy"), None, "the text \"xy\"", "anchorRule"),
        (json!(2), None, "the number 2", "anchorRule"),
        (
            json!({ "0": "a", "1": "b" }),
            None,
            "an object",
            "anchorRule",
        ),
        (
            json!([1, 2]),
            None,
            "a list that holds the number 1",
            "anchorRule",
        ),
        (
            json!(["a", null]),
            None,
            "a list that holds `null`",
            "anchorRule",
        ),
        (json!(false), Some(python()), "`False`", "anchor_rule"),
        (json!(null), Some(python()), "`None`", "anchor_rule"),
        (json!({ "a": 1 }), Some(python()), "a dict", "anchor_rule"),
        (
            json!(["a", null]),
            Some(python()),
            "a list that holds `None`",
            "anchor_rule",
        ),
    ] {
        let said = ids_answering(LINKED, host, &answer);
        assert_eq!(said["judged"], false, "{answer}: {said}");
        assert_eq!(
            said["reason"],
            format!(
                "value-not-data: `ids` of the mine anchor rule (`{step}`) answered {shown} for the 2 headings of a.md. {TAKES}"
            ),
            "{answer}"
        );
    }
}

/// A member that is no text was written out as JSON writes it, and a link to that text passed
/// (`#2` under ids `[1, 2]`), where stock threw.
#[test]
fn a_link_to_what_a_member_that_is_no_text_writes_out_as_does_not_pass() {
    let texts = [("a.md", "# A\n\n## Two Words\n\n[x](#2)\n")];
    let said = ids_answering(&texts, None, &json!([1, 2]));
    assert_eq!(said["judged"], false, "{said}");
}

/// The refusal stands where the rule is read again for what its other functions answer: each
/// reading of a link condition makes the document's anchors anew, and reads what `ids` answered
/// again.
#[test]
fn ids_of_another_kind_is_declined_where_another_function_is_asked_too() {
    // An element of HTML with an id, so `keepsHtmlAnchor` is asked too.
    let texts = [(
        "a.md",
        "# A\n\n<a id=\"kept\"></a>\n\n## Two Words\n\n[x](#two-words) [y](#kept)\n",
    )];
    let (said, calls) = judged(&texts, links_under_my_rule(), None, &|id, _| {
        if id == 0 { json!(false) } else { json!(true) }
    });
    assert_eq!(said["judged"], false, "{said}: {calls:?}");
    assert!(
        said["reason"]
            .as_str()
            .is_some_and(|r| r.starts_with("value-not-data: `ids` of the mine anchor rule")),
        "{said}"
    );
}

/// A link to `#fragment` under a rule whose ids are `h0` and `h1`, `aliases` answering `answer`.
fn aliased(fragment: &str, host: Option<Value>, answer: &Value) -> Value {
    let text = format!("# A\n\n## Two Words\n\n[x](#{fragment})\n");
    let mut chain = links_under_my_rule();
    chain[2]["args"][0]["anchorRule"]["aliases"] =
        json!({ "host": 2, "as": FUNCTION, "description": "" });
    judged(&[("a.md", &text)], chain, host, &|id, _| match id {
        0 => json!(["h0", "h1"]),
        2 => answer.clone(),
        _ => json!(false),
    })
    .0
}

/// What stays of `aliases`: a list of texts is the other fragments of an id, and an empty list,
/// `null` and nothing are none, as stock reads them.
#[test]
fn aliases_that_answer_a_list_or_nothing_are_read_as_they_were() {
    for (answer, fragment, found) in [
        (json!(["p"]), "p", 0),
        (json!(["p"]), "q", 1),
        (json!([]), "h1", 0),
        (json!([]), "p", 1),
        (json!(null), "h1", 0),
        (json!(null), "null", 1),
        (json!({ "$undefined": true }), "h1", 0),
        (json!({ "$undefined": true }), "undefined", 1),
    ] {
        let said = aliased(fragment, None, &answer);
        assert_eq!(said["judged"], true, "{answer} #{fragment}: {said}");
        assert_eq!(
            said["findings"].as_array().map(Vec::len),
            Some(found),
            "{answer} #{fragment}: {said}"
        );
    }
}

/// Bug 1137: `aliases` that answers anything but a list of texts, `null` or nothing declines the
/// rule. A member that is no text was written out as JSON writes it, and a link to that text passed.
#[test]
fn aliases_of_another_kind_decline_the_rule_and_are_never_written_out() {
    const TAKES: &str = "It answers a list of texts, the other fragments the id answers to, and an empty list for none. An answer of another kind is not read as no alias, nor a member of it as the text it is written out as, since the links would be judged by aliases their author did not write: correct the function.";
    for (answer, fragment, host, shown, step) in [
        (
            json!([1]),
            "1",
            None,
            "a list that holds the number 1",
            "anchorRule",
        ),
        (
            json!(["p", null]),
            "null",
            None,
            "a list that holds `null`",
            "anchorRule",
        ),
        (
            json!([true]),
            "true",
            Some(python()),
            "a list that holds `True`",
            "anchor_rule",
        ),
        (json!(false), "h1", None, "`false`", "anchorRule"),
        (json!("h1"), "h1", None, "the text \"h1\"", "anchorRule"),
        (json!({}), "h1", None, "an object", "anchorRule"),
        (
            json!({ "a": 1 }),
            "h1",
            Some(python()),
            "a dict",
            "anchor_rule",
        ),
    ] {
        let said = aliased(fragment, host, &answer);
        assert_eq!(said["judged"], false, "{answer}: {said}");
        assert_eq!(
            said["reason"],
            format!(
                "value-not-data: `aliases` of the mine anchor rule (`{step}`) answered {shown} for the id \"h0\". {TAKES}"
            ),
            "{answer}"
        );
    }
}

/// `docs(c).should().haveField({ label: 'Tags', forms: ['bold'], split, oneOf })`: `split` is
/// function 0. The value "a, bad" satisfies `oneOf` whole; its part "bad" does not.
fn tags(answer: &Value, host: Option<Value>) -> Value {
    let texts = [("n.md", "# N\n\n**Tags:** a, bad\n")];
    let chain = json!([
        { "name": "docs", "args": [{ "corpus": "t1" }] },
        { "name": "should", "args": [] },
        { "name": "haveField", "args": [{ "label": "Tags", "forms": ["bold"],
            "split": { "host": 0, "as": FUNCTION, "description": "" },
            "oneOf": { "regex": "^a(, bad)?$", "flags": "" } }] },
    ]);
    judged(&texts, chain, host, &|_, _| answer.clone()).0
}

/// What stays of `split`: a list is the values, an empty list no value the rule can read, and a
/// member that is no text is written out, as stock writes it.
#[test]
fn a_split_that_answers_a_list_is_read_as_it_was() {
    let message = |said: &Value| -> Vec<String> {
        assert_eq!(said["judged"], true, "{said}");
        said["findings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["message"].as_str().map(str::to_string))
            .collect()
    };
    assert_eq!(
        message(&tags(&json!(["a", "bad"]), None)),
        ["'bad' (Tags, line 3) does not match /^a(, bad)?$/"]
    );
    assert_eq!(message(&tags(&json!(["a"]), None)), Vec::<String>::new());
    assert_eq!(
        message(&tags(&json!([]), None)),
        ["Tags at line 3 has no value this rule can read"]
    );
    assert_eq!(
        message(&tags(&json!([1]), None)),
        ["'1' (Tags, line 3) does not match /^a(, bad)?$/"]
    );
}

/// Bug 1122: a `split` that answers no list declines the rule. Before, the value was read unsplit
/// for good, and one that satisfies the rule whole passed with a part that does not.
#[test]
fn a_split_of_another_kind_declines_the_rule_and_never_stands_in_the_value_unsplit() {
    const TAKES: &str = "It answers a list of texts, the values the one value holds. An answer of another kind is not read as the value unsplit, since its parts would not be judged: correct the function.";
    for (answer, host, shown) in [
        (json!(false), None, "`false`"),
        (json!(true), None, "`true`"),
        (json!(null), None, "`null`"),
        (json!({ "$undefined": true }), None, "nothing (`undefined`)"),
        (json!("a"), None, "the text \"a\""),
        (json!(1), None, "the number 1"),
        (json!({ "a": 1 }), None, "an object"),
        (json!(false), Some(python()), "`False`"),
        (json!(null), Some(python()), "`None`"),
        (json!({ "a": 1 }), Some(python()), "a dict"),
    ] {
        let said = tags(&answer, host);
        assert_eq!(said["judged"], false, "{answer}: {said}");
        assert_eq!(
            said["reason"],
            format!(
                "value-not-data: `split` of the field Tags answered {shown} for the value \"a, bad\" at line 3. {TAKES}"
            ),
            "{answer}"
        );
    }
}
