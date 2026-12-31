//! What each rule over documents says it looked at, and of how many (plan 1285, phase 5): the entry beside its verdict.
use serde_json::{Value, json};

use super::tests_reads::{link_of, rule};
use crate::rule_ids::ledger::{DEFERRED_NONE_LIE, NO_READABLE_STATE, SILENT_OPEN_BOX};

const A: &str = "# A\n\n**State:** Done\n\nSee [b](b.md), [it](https://example.com) and bug 12; `src/a.ts:1`.\n\n## Rows\n\n| Name | Type |\n| --- | --- |\n| id | UUID |\n| at | Date |\n\n- [x] built\n- [ ] told: deferred\u{2192}next\n";
const B: &str = "# B\n\n**State:** Draft\n\nSee [a](a.md), bug 13 and bug 14.\n\n| Other | Table |\n| --- | --- |\n| x | y |\n\n- [ ] build\n";
const TEXTS: [(&str, &str); 2] = [("docs/a.md", A), ("docs/b.md", B)];

/// Each entry beside the verdict of the rule or preset asked for, which examined as much as they do together.
#[track_caller]
fn entries(request: &Value) -> Vec<Value> {
    let answer = link_of(&TEXTS).answer(request);
    assert_eq!(answer["judged"], true, "{answer}");
    let entries = answer["looked"].as_array().cloned().unwrap_or_default();
    let examined = entries.iter().filter_map(|one| one["examined"].as_u64());
    assert_eq!(answer["examined"], examined.sum::<u64>(), "{answer}");
    entries
}

fn regex(source: &str) -> Value {
    json!({ "regex": source, "flags": "" })
}

/// "Of how many" is all that the head of the rule names, whatever its predicates leave: and for rows, whose head names a table by
/// a section and a header, all rows there are.
#[test]
fn a_rule_says_how_many_of_all_it_looked_at() {
    let corpus = json!({ "corpus": "t1" });
    let table = json!({ "columns": { "name": regex("^Name$") }, "section": "Rows" });
    let step = |name: &str, args: Value| json!([{ "name": name, "args": args }]);
    let of_a = step("resideInFile", json!(["docs/a.md"]));
    for (head, more, selects, examined, of, unit) in [
        ("docs", None, of_a.clone(), 1, 2, "documents"),
        ("links", None, step("areInternal", json!([])), 2, 3, "links"),
        ("pointers", None, json!([]), 1, 1, "pointers"),
        (
            "sections",
            None,
            step("areNamed", json!(["Rows"])),
            1,
            3,
            "sections",
        ),
        (
            "taskItems",
            None,
            step("areOpen", json!([])),
            2,
            3,
            "task items",
        ),
        ("rows", Some(table), json!([]), 2, 3, "rows"),
        (
            "mentions",
            Some(json!({ "pattern": { "regex": "bug \\d+", "flags": "g" } })),
            of_a,
            1,
            3,
            "mentions",
        ),
        (
            "fields",
            Some(json!({ "label": "State", "forms": ["bold"] })),
            json!([]),
            2,
            2,
            "fields",
        ),
    ] {
        let mut args = vec![corpus.clone()];
        args.extend(more);
        let mut chain = vec![json!({ "name": head, "args": args })];
        let selects = selects.as_array().cloned().unwrap_or_default();
        if !selects.is_empty() {
            chain.push(json!({ "name": "that", "args": [] }));
        }
        chain.extend(selects);
        chain.push(json!({ "name": "should", "args": [] }));
        chain.push(match head {
            "fields" => json!({ "name": "resolveAgainst", "args": [regex("^(Done|Draft)$")] }),
            "links" | "pointers" => json!({ "name": "resolve", "args": [] }),
            _ => json!({ "name": "notExist", "args": [] }),
        });
        chain.push(json!({ "name": "rule", "args": [{ "id": "t/looked" }] }));
        let entries = entries(&rule(json!(chain)));
        let [entry] = &entries[..] else {
            panic!("{head}: one entry of one rule: {entries:?}")
        };
        assert_eq!(
            (
                &entry["ruleId"],
                &entry["examined"],
                &entry["of"],
                &entry["unit"]
            ),
            (
                &json!("t/looked"),
                &json!(examined),
                &json!(of),
                &json!(unit)
            ),
            "{head}: {entry}"
        );
        assert!(
            entry["rule"]
                .as_str()
                .is_some_and(|words| words.contains("should ")),
            "{entry}"
        );
    }
}

/// Each rule of a preset has an entry of its own, by the id that its findings are known by.
#[test]
fn each_rule_of_a_preset_has_its_own() {
    let preset = json!({ "op": "judge", "kind": "preset", "unfiltered": true, "plan": { "chain": [
        { "name": "honestyAtClose", "args": [{ "corpus": "t1" }, { "closeInPlace": true }] }] } });
    let entries = entries(&preset);
    let said: Vec<Value> = entries
        .iter()
        .map(|one| json!([one["ruleId"], one["examined"], one["of"], one["unit"]]))
        .collect();
    assert_eq!(
        said,
        [
            json!([NO_READABLE_STATE, 2, 2, "documents"]),
            json!([SILENT_OPEN_BOX, 1, 3, "task items"]),
            json!([DEFERRED_NONE_LIE, 1, 2, "documents"]),
        ]
    );
}
