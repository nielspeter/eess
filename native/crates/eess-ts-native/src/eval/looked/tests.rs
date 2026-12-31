//! How much a rule's receipt says it looked at (plan 1285), over a project held in memory.
use std::cell::Cell;
use std::collections::HashMap;

use serde_json::{Value, json};

use super::super::held::{Held, step};
use super::super::{Counted, NO_ID, Registry, context_of, judge, rule_of};
use super::named;
use crate::reader::Matchers;

const FILES: [(&str, &str); 3] = [
    (
        "/p/src/app/a.tsx",
        "import { b } from './b.js'\nexport class Cache {\n  read() {\n    return b()\n  }\n}\nexport const all = { made: () => 1 }\nexport const V = () => <b>{[1].map((one) => one)}</b>\n",
    ),
    (
        "/p/src/app/b.ts",
        "export function b() {\n  return 1\n}\nexport type B = 1\nexport class Store {}\n",
    ),
    ("/p/src/infra/c.ts", "export interface C {}\n"),
];

/// What the receipt of the rule `id` over `head` says of it, and how much it examined.
#[track_caller]
fn looked(id: &str, terminal: Option<&str>, head: &str, steps: Vec<Value>) -> Value {
    looked_of(id, terminal, (head, None), steps)
}

/// The same, of a rule whose head takes `more` after the project.
#[track_caller]
fn looked_of(
    id: &str,
    terminal: Option<&str>,
    (head, more): (&str, Option<Value>),
    steps: Vec<Value>,
) -> Value {
    let options = json!({ "jsx": 4 });
    let held = Held::in_memory(&FILES, &options);
    let said = held.answered_with((id, terminal), (head, more), steps, |_| {
        Err("nothing is asked".to_string())
    });
    let receipt = match terminal {
        None => &said["receipt"],
        Some(_) => &said["terminal"]["result"],
    };
    let entries = receipt["looked"].as_array().cloned().unwrap_or_default();
    let [entry] = &entries[..] else {
        panic!("one entry of one rule: {said}")
    };
    assert_eq!(entry["examined"], receipt["examined"], "{said}");
    entry.clone()
}

/// How much, of how many, of what: of a rule that `selects` and says that nothing is there.
#[track_caller]
fn counted(head: (&str, Option<Value>), selects: &[(&str, Value)]) -> (u64, Option<u64>, String) {
    let mut steps: Vec<Value> = selects
        .iter()
        .map(|(name, args)| step(name, args))
        .collect();
    if !selects.is_empty() {
        steps.insert(0, step("that", &json!([])));
    }
    steps.extend([step("should", &json!([])), step("notExist", &json!([]))]);
    let entry = looked_of("a/rule", None, head, steps);
    let unit = entry["unit"].as_str().unwrap().to_owned();
    (
        entry["examined"].as_u64().unwrap(),
        entry["of"].as_u64(),
        unit,
    )
}

/// A rule of each selection says how many of the kind there are, whatever its filters leave: as many as a rule with no filter
/// examines, which is what the number is held to.
#[test]
fn a_selection_is_of_all_of_its_kind() {
    let functions = |methods: bool, literals: bool| json!({ "includeMethods": methods, "includeObjectLiteralFunctions": literals });
    for (head, more, all, unit) in [
        ("modules", None, 3, "modules"),
        ("classes", None, 2, "classes"),
        ("types", None, 2, "types"),
        ("calls", None, 2, "calls"),
        ("jsxElements", None, 1, "JSX elements"),
        ("functions", None, 3, "functions"),
        ("functions", Some(functions(false, false)), 2, "functions"),
        ("functions", Some(functions(true, true)), 4, "functions"),
        ("functions", Some(functions(false, true)), 3, "functions"),
    ] {
        let of = |selects: &[(&str, Value)]| counted((head, more.clone()), selects);
        assert_eq!(
            of(&[]),
            (all, Some(all), unit.to_owned()),
            "{head} {more:?}"
        );
        let (name, args) = match head {
            "modules" => ("resideInFolder", json!(["src/none/**"])),
            "calls" => ("onObject", json!(["eval"])),
            "jsxElements" => ("areHtmlElements", json!(["p"])),
            _ => (
                "haveNameMatching",
                json!([{ "regex": "^none$", "flags": "" }]),
            ),
        };
        assert_eq!(
            of(&[(name, args)]),
            (0, Some(all), unit.to_owned()),
            "{head} {more:?}"
        );
    }
    let steps = |glob: &str| {
        vec![
            step("that", &json!([])),
            step("resideInFolder", &json!([glob])),
            step("should", &json!([])),
            step("notImportFrom", &json!(["express"])),
        ]
    };
    let entry = looked("a/rule", None, "modules", steps("src/app/**"));
    let words = "that reside in folder matching \"src/app/**\" should not import from \"express\"";
    assert_eq!(
        entry,
        json!({ "rule": words, "ruleId": "a/rule", "examined": 2, "of": 3, "unit": "modules", "project": "p/tsconfig.json" })
    );
    // By its words alone where it has no id, and past the filters the same.
    let unnamed = looked(NO_ID, Some("violations"), "modules", steps("src/app/**"));
    let mut same = entry.clone();
    same["ruleId"] = Value::Null;
    assert_eq!(unnamed, same);
}

/// What is no part of a whole says so by saying none.
#[test]
fn what_is_no_part_of_a_whole_has_none() {
    let steps = vec![
        step("matching", &json!(["src/*/"])),
        step("should", &json!([])),
        step("beFreeOfCycles", &json!([])),
    ];
    let slices = looked("no/cycles", None, "slices", steps);
    assert_eq!(
        slices,
        json!({ "rule": "slices [app, infra] should be free of cycles", "ruleId": "no/cycles", "examined": 2, "unit": "slices", "project": "p/tsconfig.json" })
    );
}

/// A rule of two sides says how many each holds, by the label its author gave it: their sum does not say that one has come to one.
#[test]
fn a_rule_of_two_sides_says_how_many_each_holds() {
    let steps = vec![
        step("side", &json!(["services", ["a", "b", "c"]])),
        step("side", &json!(["registry", ["a"]])),
        step("should", &json!([])),
        step("beBijective", &json!([])),
    ];
    let entry = looked("x/sides", None, "crossProject", steps);
    assert_eq!(
        (&entry["examined"], &entry["unit"], entry.get("of")),
        (&json!(4), &json!("subjects"), None),
        "{entry}"
    );
    assert_eq!(
        entry["sides"],
        json!([{ "label": "services", "count": 3 }, { "label": "registry", "count": 1 }])
    );
}

/// A slice rule's words name the slices found, and judging it makes them. To find the slices again for its entry took a tenth of a run
/// over 3,000 modules.
#[test]
fn the_words_that_judging_a_slice_rule_made_are_taken() {
    let project = json!({ "held": { "tsConfigPath": "/p/tsconfig.json", "options": {}, "files": [
        { "path": "/p/src/app/a.ts", "text": "export const a = 1\n" },
        { "path": "/p/src/infra/b.ts", "text": "export const b = 1\n" },
    ] } });
    let plan = json!({ "chain": [
        { "name": "slices", "from": "@nielspeter/eess-ts", "args": [project] },
        step("matching", &json!(["src/*/"])),
        step("should", &json!([])),
        step("beFreeOfCycles", &json!([])),
    ] });
    let mut registry = Registry::new(0);
    let rule = rule_of("s", &plan, &HashMap::new(), &mut registry).unwrap();
    let project = crate::loading::load(&project, &Matchers::none(), "/").unwrap();
    let world = crate::rest::World::new(&project);
    let counted = Cell::new(Counted::default());
    judge(&rule, &project, &world, &HashMap::new(), &counted);
    let made = counted.take().words;
    assert_eq!(
        made.as_deref(),
        Some("slices [app, infra] should be free of cycles")
    );
    let named = named(&rule, Some("as made".into()), &context_of(&project, &world));
    assert_eq!(named, ("as made".into(), Some("s".into())));
}

/// What a rule declares missing stands in its entry too, with how often it let something by: never, for nothing meets it.
#[test]
fn what_is_declared_missing_is_in_the_entry() {
    let steps = vec![
        step("should", &json!([])),
        step("notImportFrom", &json!(["src/old/**"])),
        step("expectMissing", &json!(["src/old/**"])),
    ];
    let entry = looked("no/old", None, "modules", steps);
    assert_eq!(entry["declaredMissing"], json!({ "src/old/**": 0 }));
    assert_eq!((&entry["examined"], &entry["of"]), (&json!(3), &json!(3)));
}
