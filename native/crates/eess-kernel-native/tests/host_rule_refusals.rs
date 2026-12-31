//! A host rule (`host_rule::judge`) whose plan or whose host's answer is not what the kernel asked
//! is refused by name, never judged on a guess (finding 5954): the kernel's own protocol with its
//! host, which stock does not have (its rule objects are the caller's code, not a plan and calls
//! back), so these are written here, not recorded. Each refusal says what was missing.
use eess_kernel::host_rule::{answer, judge};
use serde_json::{Value, json};

/// A rule over three elements with one predicate and one condition.
fn rule() -> Value {
    json!({ "kind": "rule", "class": "WidgetRules", "describe": { "rule": "widgets" },
            "elements": 3, "predicates": [{ "description": "are widgets" }],
            "conditions": [{ "description": "be gone", "cardinality": false }],
            "reachedShould": true, "misplaced": [] })
}

/// A correspondence of two sides of two elements each, matched by key, checked for completeness.
fn correspondence() -> Value {
    json!({ "kind": "correspondence", "class": "CorrespondenceBuilder", "describe": { "rule": "pairs" },
            "left": { "label": "Left", "ids": [1, 2] }, "right": { "label": "Right", "ids": [3, 4] },
            "matchBy": false, "suggest": { "left": false, "right": false },
            "checks": [{ "check": "complete" }] })
}

/// A host that answers each call from `answers`, by its name and side (`key:left`) or by its name
/// (`key`), and anything else as a throw no test expects.
fn host(answers: Value) -> impl FnMut(Value) -> Result<Value, String> {
    move |call: Value| {
        let name = call["call"].as_str().unwrap_or_default().to_string();
        let sided = format!("{name}:{}", call["side"].as_str().unwrap_or_default());
        Ok(answers
            .get(&sided)
            .or_else(|| answers.get(&name))
            .cloned()
            .unwrap_or_else(|| json!({ "threw": format!("not asked: {sided}") })))
    }
}

/// `judge`'s answer is a refusal whose reason holds `why`.
fn refused(plan: &Value, answers: Value, why: &str) {
    let said = judge(plan, &mut host(answers));
    assert!(
        said["judged"] == false && said["reason"].as_str().is_some_and(|r| r.contains(why)),
        "not refused by {why:?}: {said}"
    );
}

#[test]
fn a_plan_that_is_not_a_kernel_rule_is_refused() {
    let mut plan = rule();
    plan["kind"] = json!("table");
    refused(&plan, json!({}), "not a kernel rule");
    let mut plan = rule();
    plan.as_object_mut().map(|p| p.remove("elements"));
    refused(&plan, json!({}), "a rule with no element count");
}

#[test]
fn an_undecided_cause_without_its_fields_is_refused() {
    let select = |cause: Value| json!({ "select": { "admitted": [], "undecided": [cause] } });
    refused(
        &rule(),
        select(json!({ "line": 1, "element": "e", "message": "m" })),
        "an undecided cause with no `file`",
    );
    refused(
        &rule(),
        select(json!({ "file": "a.ts", "element": "e", "message": "m" })),
        "an undecided cause with no line",
    );
}

#[test]
fn a_condition_that_answers_no_findings_is_refused() {
    refused(
        &rule(),
        json!({ "select": { "admitted": [0], "undecided": [] }, "evaluate": { "found": [] } }),
        "the host returned no findings",
    );
}

#[test]
fn a_correspondence_without_its_sides_is_refused() {
    let mut plan = correspondence();
    plan.as_object_mut().map(|p| p.remove("right"));
    refused(&plan, json!({}), "a correspondence with no right side");
    let mut plan = correspondence();
    plan["left"].as_object_mut().map(|s| s.remove("ids"));
    refused(&plan, json!({}), "a left side with no elements");
}

#[test]
fn a_correspondences_keys_identities_and_relations_that_are_not_what_was_asked_are_refused() {
    let plan = correspondence();
    refused(
        &plan,
        json!({ "key": { "values": ["a"] } }),
        "the host answered 2 elements with something else",
    );
    refused(
        &plan,
        json!({ "key": { "values": [1, 2] } }),
        "a key that is not a string",
    );
    refused(
        &plan,
        json!({ "key:left": { "values": ["a", "b"] }, "key:right": { "values": ["c", "d"] },
                "identify": { "values": [{ "file": "a.ts" }, { "name": "b" }] } }),
        "an identify() that named no string",
    );
    let mut suggesting = correspondence();
    suggesting["suggest"]["left"] = json!(true);
    refused(
        &suggesting,
        json!({ "key:left": { "values": ["a", "b"] }, "key:right": { "values": ["c", "d"] },
                "identify": { "values": [{ "name": "a" }, { "name": "b" }] }, "suggest": { "value": 3 } }),
        "a suggest() that answered no string",
    );
    let mut related = correspondence();
    related["checks"] = json!([{ "check": "relations", "fn": 0 }]);
    refused(
        &related,
        json!({ "key": { "values": ["a", "b"] }, "relations": { "values": ["x", "y"] } }),
        "relations that are not a list",
    );
}

/// A correspondence as a host that keeps a rule as its steps asks it (plan 1075): its request, the
/// plan's steps `steps` and whatever else `more` holds.
fn asked(steps: Value, more: Value) -> serde_json::Map<String, Value> {
    let mut plan = correspondence();
    if let Some(members) = plan.as_object_mut() {
        members.remove("checks");
        members.remove("describe");
        members.insert("steps".into(), steps);
    }
    let mut request = serde_json::Map::new();
    request.insert("context".into(), true.into());
    for (key, value) in more.as_object().into_iter().flatten() {
        match key.strip_prefix("plan.") {
            Some(of_plan) => plan[of_plan] = value.clone(),
            None => drop(request.insert(key.clone(), value.clone())),
        }
    }
    request.insert("plan".into(), plan);
    request
}

fn step(name: &str, args: Value) -> Value {
    json!({ "name": name, "args": args })
}

/// Two sides keyed alike but for the left's second element.
fn sides() -> Value {
    json!({
        "key:left": { "values": ["a", "b"] }, "key:right": { "values": ["a", "c"] },
        "identify:left": { "values": [{ "name": "b", "file": "l.md", "line": 4 }] },
        "identify:right": { "values": [{ "name": "c", "file": "r.md", "line": 9 }] },
    })
}

/// `answer`'s line is a refusal whose reason holds `why`.
fn not_answered(request: &serde_json::Map<String, Value>, why: &str) {
    let said = answer(request, &mut host(sides()));
    assert!(
        said["judged"] == false && said["reason"].as_str().is_some_and(|r| r.contains(why)),
        "not refused by {why:?}: {said}"
    );
}

/// The steps say what a plan of TypeScript's says as facts, read as `TerminalBuilder` keeps them: a
/// later `rule()` replaces the id and takes the reason only from a `because` that is not empty, and
/// each check is numbered by its place. The receipt is the one the plan of facts is answered with.
#[test]
fn a_correspondence_written_as_steps_is_judged_as_the_one_written_as_facts() {
    let steps = json!([
        step(
            "rule",
            json!([{ "id": "first", "docs": "https://gone", "because": "at first" }])
        ),
        step("should", json!([])),
        step("beComplete", json!([{ "direction": "left-to-right" }])),
        step("andShould", json!([])),
        step("beComplete", json!([{ "direction": "right-to-left" }])),
        step(
            "rule",
            json!([{ "id": "pairs/agree", "suggestion": "pair them", "because": "" }])
        ),
        step("expectNonEmpty", json!([])),
    ]);
    let said = answer(&asked(steps, json!({})), &mut host(sides()));
    let mut facts = correspondence();
    facts["describe"] = json!({ "rule": "pairs/agree", "id": "pairs/agree" });
    facts["id"] = json!("pairs/agree");
    facts["reason"] = json!("at first");
    facts["suggestion"] = json!("pair them");
    facts["expectEmpty"] = json!(false);
    facts["checks"] = json!([
        { "check": "complete", "direction": "left-to-right", "fn": 0 },
        { "check": "complete", "direction": "right-to-left", "fn": 1 },
    ]);
    let as_facts = judge(&facts, &mut host(sides()));
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(said["receipt"]["evidence"], as_facts["evidence"], "{said}");
    let found = said["receipt"]["violations"].as_array().unwrap();
    let theirs = as_facts["violations"].as_array().unwrap();
    assert_eq!(found.len(), 2, "{said}");
    for (mine, theirs) in found.iter().zip(theirs) {
        for member in ["rule", "ruleId", "element", "file", "line", "message"] {
            assert_eq!(
                mine[member], theirs["violation"][member],
                "{member}: {said}"
            );
        }
    }
    assert_eq!(found[0]["ruleId"], "pairs/agree");
    assert_eq!(
        said["rule"],
        json!({
            "id": "pairs/agree", "reason": "at first", "suggestion": "pair them",
            "describe": "pairs/agree", "exclusions": [], "expectAllExcluded": false,
        })
    );
    // A finding of the kernel's own about the rule is under its id as well.
    let empty = json!({ "plan.left": { "label": "Left", "ids": [] }, "plan.right": { "label": "Right", "ids": [] } });
    let steps = json!([
        step("rule", json!([{ "id": "pairs/agree" }])),
        step("beComplete", json!([])),
        step("expectNonEmpty", json!([])),
    ]);
    let said = answer(
        &asked(steps, empty),
        &mut host(json!({ "key": { "values": [] } })),
    );
    assert_eq!(
        said["receipt"]["violations"][0]["ruleId"], "pairs/agree",
        "{said}"
    );
}

/// The checks are the steps': a correspondence with none asserts nothing yet, and one whose only
/// check runs right to left compares no left relation, as the plan of facts has it.
#[test]
fn a_correspondences_checks_are_read_from_its_steps() {
    let none = answer(
        &asked(json!([step("should", json!([]))]), json!({})),
        &mut host(sides()),
    );
    assert_eq!(none["receipt"]["evidence"]["examined"], 0, "{none}");
    assert_eq!(
        none["receipt"]["violations"].as_array().map(Vec::len),
        Some(1),
        "{none}"
    );
    let relations = |direction: &str| {
        let spec = json!({ "left": { "host": 0, "as": "function", "description": "" },
                           "right": { "host": 1, "as": "function", "description": "" },
                           "direction": direction });
        let steps = json!([step("preserveRelations", json!([spec]))]);
        let mut answers = sides();
        answers["relations:left"] = json!({ "values": [["x"]] });
        answers["relations:right"] = json!({ "values": [[]] });
        answer(&asked(steps, json!({})), &mut host(answers))
    };
    let both = relations("both");
    assert_eq!(both["receipt"]["evidence"]["examined"], 1, "{both}");
    assert_eq!(
        both["receipt"]["violations"].as_array().map(Vec::len),
        Some(1),
        "{both}"
    );
    let one_way = relations("right-to-left");
    assert_eq!(one_way["receipt"]["evidence"]["examined"], 0, "{one_way}");
    // A check is numbered by its place among the checks, which is what the host is asked its
    // relations by.
    let function = json!({ "host": 0, "as": "function", "description": "" });
    let steps = json!([
        step("beComplete", json!([])),
        step("should", json!([])),
        step(
            "preserveRelations",
            json!([{ "left": function, "right": function }])
        ),
    ]);
    let mut answers = sides();
    answers["relations"] = json!({ "values": [[]] });
    let (mut answering, mut numbered) = (host(answers), Vec::new());
    let said = answer(&asked(steps, json!({})), &mut |call: Value| {
        if call["call"] == "relations" {
            numbered.push(call["fn"].clone());
        }
        answering(call)
    });
    assert_eq!(said["judged"], true, "{said}");
    assert_eq!(numbered, [json!(1), json!(1)]);
}

/// What the rule is filtered by is the steps' too, and is answered whole: each exclusion in its
/// order, which of them stand in `silent()`, and the declaration that they may waive everything.
#[test]
fn what_a_rule_is_filtered_by_is_answered_from_its_steps() {
    let silent = |given: Value| json!({ "chain": [{ "name": "silent", "from": "@nielspeter/eess", "args": [given, "one of the sides has it"] }] });
    let steps = json!([
        step("beComplete", json!([])),
        step("excluding", json!([silent(json!("b")), "c"])),
        // A correspondence's `should()` is a marker: it takes no reason back from `rule()`.
        step("rule", json!([{ "because": "of the rule" }])),
        step("because", json!(["they are pairs"])),
        step("should", json!([])),
        step(
            "excluding",
            json!([silent(json!({ "regex": "^z", "flags": "i" }))])
        ),
        step("expectAllExcluded", json!([])),
    ]);
    let said = answer(&asked(steps, json!({})), &mut host(sides()));
    assert_eq!(
        said["rule"],
        json!({
            "reason": "they are pairs", "describe": "unnamed",
            "exclusions": [{ "text": "b" }, { "text": "c" }, { "regex": "^z", "flags": "i" }],
            "silent": [0, 2], "expectAllExcluded": true,
        }),
        "{said}"
    );
    // The receipt is the one before the filters: what is excluded is still in it.
    assert_eq!(
        said["receipt"]["violations"].as_array().map(Vec::len),
        Some(2),
        "{said}"
    );
}

/// A finding of the kernel's own names a step as the request's host writes it; with no host, as the
/// plan does.
#[test]
fn a_finding_of_the_kernels_own_is_said_in_the_hosts_words() {
    let empty = json!({ "plan.left": { "label": "Left", "ids": [] }, "plan.right": { "label": "Right", "ids": [] } });
    let steps = json!([
        step("beComplete", json!([])),
        step("expectNonEmpty", json!([]))
    ]);
    let said = |host_of: Option<Value>| {
        let mut request = asked(steps.clone(), empty.clone());
        request.extend(host_of.map(|host| ("host".to_owned(), host)));
        let said = answer(&request, &mut host(json!({ "key": { "values": [] } })));
        said["receipt"]["violations"][0]["message"]
            .as_str()
            .unwrap_or_else(|| panic!("no finding: {said}"))
            .to_owned()
    };
    let python =
        json!({ "language": "python", "spelling": { "expectNonEmpty": "expect_non_empty" } });
    assert!(said(Some(python)).contains("declared .expect_non_empty()"));
    assert!(said(None).contains("declared .expectNonEmpty()"));
    let mut cobol = asked(steps.clone(), json!({}));
    cobol.insert("host".into(), json!({ "language": "cobol" }));
    not_answered(&cobol, "a `host` whose `language`");
    // A plan of facts is said in the host's words as well.
    let mut facts = correspondence();
    facts["left"]["ids"] = json!([]);
    facts["right"]["ids"] = json!([]);
    facts["expectEmpty"] = json!(false);
    let python =
        json!({ "language": "python", "spelling": { "expectNonEmpty": "expect_non_empty" } });
    let request = json!({ "plan": facts, "host": python });
    let said = answer(
        request.as_object().unwrap(),
        &mut host(json!({ "key": { "values": [] } })),
    );
    let message = said["violations"][0]["violation"]["message"]
        .as_str()
        .unwrap();
    assert!(message.contains("declared .expect_non_empty()"), "{said}");
    // And so is what it says of a subject that a predicate could not judge.
    let cause = json!({ "file": "a.py", "line": 3, "element": "e", "message": "cannot say" });
    let undecided = || host(json!({ "select": { "admitted": [], "undecided": [cause] } }));
    let python = json!({ "language": "python", "spelling": {} });
    let request = json!({ "plan": rule(), "host": python });
    let said = answer(request.as_object().unwrap(), &mut undecided());
    let advice = said["violations"][0]["violation"]["suggestion"]
        .as_str()
        .unwrap();
    assert!(advice.ends_with("No waiver applies to this."), "{said}");
    let request = json!({ "plan": rule() });
    let said = answer(request.as_object().unwrap(), &mut undecided());
    let advice = said["violations"][0]["violation"]["suggestion"]
        .as_str()
        .unwrap();
    assert!(
        advice.contains("This finding cannot be suppressed"),
        "{said}"
    );
}

/// The steps and the context go together, and a fact is said once: a request that would leave a
/// step, or an exclusion, to no reader is refused by name.
#[test]
fn steps_and_the_context_they_are_answered_with_go_together() {
    let complete = || json!([step("beComplete", json!([]))]);
    let mut no_steps = asked(complete(), json!({}));
    no_steps["plan"].as_object_mut().unwrap().remove("steps");
    not_answered(&no_steps, "whose plan holds no `steps`");
    for unasked in [json!({ "context": false }), json!({ "context": "true" })] {
        not_answered(&asked(complete(), unasked), "asked without its context");
    }
    let mut none = asked(complete(), json!({}));
    none.remove("context");
    not_answered(&none, "asked without its context");
    not_answered(
        &asked(json!({ "name": "beComplete" }), json!({})),
        "`steps` that are no list",
    );
    for kind in ["rule", "collected"] {
        let other = asked(complete(), json!({ "plan.kind": kind }));
        not_answered(&other, "read of a correspondence alone");
    }
    for door in ["select", "collect"] {
        let through = asked(complete(), json!({ format!("plan.{door}"): true }));
        not_answered(&through, &format!("`steps` and `{door}`"));
    }
    for (fact, value) in [
        ("reason", json!("why")),
        ("id", json!("a/b")),
        ("suggestion", json!("do")),
        ("docs", json!("https://d")),
        ("expectEmpty", json!(true)),
        ("checks", json!([])),
        // Its sentence and its id among them: the kernel's own findings are named by these, and the
        // context by the steps', so two that differ would be one rule under two names.
        ("describe", json!({ "rule": "x", "id": "x" })),
    ] {
        let twice = asked(complete(), json!({ format!("plan.{fact}"): value }));
        not_answered(&twice, &format!("says `{fact}` beside the `steps`"));
    }
}

/// A step that is none of a correspondence's, or that was given what nothing reads, is refused by
/// its name: read as nothing, it would be a check, or a direction, that the rule's author wrote and
/// the kernel did not judge.
#[test]
fn a_step_that_is_not_read_of_a_correspondence_is_refused() {
    let function = || json!({ "host": 0, "as": "function", "description": "" });
    for (steps, why) in [
        (
            json!([step("that", json!([]))]),
            "the step `that()` is not read",
        ),
        (
            json!([step("and", json!([]))]),
            "the step `and()` is not read",
        ),
        (
            json!([step("satisfy", json!([function()]))]),
            "the step `satisfy()` is not read",
        ),
        (
            json!([step("beComplete", json!(["both"]))]),
            "beComplete() takes one object",
        ),
        (
            json!([step("beComplete", json!([{}, {}]))]),
            "beComplete() takes one object",
        ),
        (
            json!([step("beComplete", json!([{ "direction": 1 }]))]),
            "the direction 1, which is no text",
        ),
        (
            json!([step("beComplete", json!([{ "left": function() }]))]),
            "was given `left`",
        ),
        (
            json!([step(
                "preserveRelations",
                json!([{ "left": function(), "right": function(), "strict": true }])
            )]),
            "was given `strict`",
        ),
        (
            json!([step("preserveRelations", json!([]))]),
            "without a function of the host's for its left side",
        ),
        (
            json!([step("preserveRelations", json!([{ "left": function() }]))]),
            "for its right side",
        ),
        (
            json!([step(
                "preserveRelations",
                json!([{ "left": function(), "right": "name" }])
            )]),
            "for its right side",
        ),
        (
            json!([step("excluding", json!([7]))]),
            "excluding() was given 7",
        ),
        (
            json!([step("rule", json!([{ "severity": "warn" }]))]),
            "the rule() field `severity`",
        ),
    ] {
        not_answered(&asked(steps, json!({})), why);
    }
}

/// A plan of TypeScript's is answered as it was: `answer` of a request with no steps, no context
/// and no host is `judge` of its plan.
#[test]
fn a_request_with_no_steps_is_judged_as_its_plan() {
    let request = json!({ "plan": correspondence() });
    assert_eq!(
        answer(request.as_object().unwrap(), &mut host(sides())),
        judge(&correspondence(), &mut host(sides()))
    );
    assert_eq!(
        answer(request.as_object().unwrap(), &mut host(sides()))["violations"]
            .as_array()
            .map(Vec::len),
        Some(2)
    );
}

/// A correspondence matched by a function, its only check that relations are kept: the one left
/// element is related to `x`, and its counterpart to nothing.
fn related_by_a_match(matched: Value) -> Value {
    let mut plan = correspondence();
    plan["left"]["ids"] = json!([1]);
    plan["right"]["ids"] = json!([2]);
    plan["matchBy"] = json!(true);
    plan["checks"] = json!([{ "check": "relations", "fn": 0 }]);
    judge(
        &plan,
        &mut host(json!({
            "match": { "values": [matched] },
            "relations:left": { "values": [["x"]] }, "relations:right": { "values": [[]] },
            "identify": { "values": [{ "name": "a" }] },
        })),
    )
}

/// A match is `true` or `false` (bug 1076). Read as "no match", any other answer left a rule of
/// relations alone with nothing to compare, and the rule passed, declared empty; it is refused by
/// the reason a host declines an answer of another kind by, and says what a match is. `false` is
/// still no match, and `true` still one.
#[test]
fn a_match_that_is_neither_true_nor_false_is_refused_and_never_no_match() {
    let found = related_by_a_match(json!(true));
    assert_eq!(
        found["violations"].as_array().map(Vec::len),
        Some(1),
        "{found}"
    );
    assert_eq!(found["evidence"]["examined"], 1, "{found}");
    let none = related_by_a_match(json!(false));
    assert_eq!(
        (&none["violations"], &none["evidence"]["examined"]),
        (&json!([]), &json!(0)),
        "{none}"
    );
    for (answer, shown) in [
        (json!("yes"), "the text \"yes\""),
        (json!(""), "the text \"\""),
        (json!(1), "the number 1"),
        (json!(0), "the number 0"),
        (Value::Null, "null"),
        (json!([true]), "a list"),
        (json!({ "matched": true }), "an object"),
    ] {
        let said = related_by_a_match(answer);
        let why = said["reason"].as_str().unwrap_or_default();
        assert_eq!(said["judged"], false, "{said}");
        assert!(
            why.starts_with(&format!(
                "value-not-data: a match that is neither true nor false: {shown}. In a correspondence, `matchBy` answers true or false of each pair."
            )),
            "{said}"
        );
    }
}

/// Every refusal of what a function of a correspondence answered opens with the reason a host
/// declines it by, and says what the function's place takes (bug 1077): a key, a relation and
/// relations that are no list.
#[test]
fn an_answer_of_another_kind_is_refused_by_the_reason_that_says_so() {
    let refused_by = |plan: &Value, answers: Value, said: &str| {
        let answer = judge(plan, &mut host(answers));
        let why = answer["reason"].as_str().unwrap_or_default();
        assert!(
            answer["judged"] == false && why.starts_with(&format!("value-not-data: {said}")),
            "{answer}"
        );
        assert!(why.ends_with("correct the function."), "{answer}");
    };
    refused_by(
        &correspondence(),
        json!({ "key": { "values": [null, "b"] } }),
        "a key that is not a string: null. In a correspondence, `keyBy` answers a text",
    );
    let mut related = correspondence();
    related["checks"] = json!([{ "check": "relations", "fn": 0 }]);
    for (answer, said) in [
        (
            json!("x"),
            "relations that are not a list: the text \"x\". In a correspondence, each function of `preserveRelations()` answers a list of texts",
        ),
        (Value::Null, "relations that are not a list: null."),
        (json!(5), "relations that are not a list: the number 5."),
        (json!(false), "relations that are not a list: false."),
        (json!({}), "relations that are not a list: an object."),
        (json!(["x", 5]), "a relation that is not a string: 5."),
        (json!([null]), "a relation that is not a string: null."),
    ] {
        refused_by(
            &related,
            json!({ "key": { "values": ["a", "b"] }, "relations": { "values": [answer, []] } }),
            said,
        );
    }
}
