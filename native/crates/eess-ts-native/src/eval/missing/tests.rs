//! `.expectMissing()` (plan 1248), over a project held in memory.
use serde_json::{Value, json};

use super::super::held::{Held, step};

const FILES: [(&str, &str); 5] = [
    (
        "/p/src/app/order.ts",
        "import { db } from '../infra/db.js'\nimport { k } from '@acme/kit'\nimport type { t } from './v2/t.js'\nexport const order = [db, k]\n",
    ),
    ("/p/src/app/v2/t.ts", "export type t = 1\n"),
    ("/p/src/infra/db.ts", "export const db = 1\n"),
    ("/p/src/infra/v2/db.ts", "export const db = 1\n"),
    ("/p/src/store/a.ts", "export const a = 1\n"),
];

fn answered(head: &str, steps: Vec<Value>) -> Value {
    let held = Held {
        on_disk: false,
        root: "/p",
        options: &json!({}),
        files: FILES.map(|(path, text)| (path.to_string(), text)).to_vec(),
    };
    held.answered(head, steps, |_| Err("nothing is asked".to_string()))
}

/// The findings of a rule: the messages of those about the rule itself, and of those about the code.
#[track_caller]
fn found(head: &str, steps: Vec<Value>) -> (Vec<String>, Vec<String>) {
    let said = answered(head, steps);
    assert_eq!(said["judged"], true, "{said}");
    let found = said["receipt"]["violations"].as_array().unwrap();
    let (own, code) = found.iter().partition(|v| v["bypassFilters"] == true);
    let messages = |found: Vec<&Value>| -> Vec<String> {
        let messages = found.into_iter().map(|v| v["message"].as_str().unwrap());
        messages.map(str::to_string).collect()
    };
    (messages(own), messages(code))
}

/// A rule over the modules that forbids `globs`, and declares `missing`.
#[track_caller]
fn forbids(globs: &Value, missing: &Value) -> (Vec<String>, Vec<String>) {
    let steps = vec![
        step("should", &json!([])),
        step("notImportFrom", globs),
        step("expectMissing", missing),
    ];
    found("modules", steps)
}

/// That `own` is one finding, which starts so, and that nothing lowers.
#[track_caller]
fn one(own: &[String], starts: &str) {
    let [message] = own else {
        panic!("one finding: {own:?}")
    };
    assert!(message.starts_with(starts), "{message}");
    assert!(message.contains("This finding cannot be suppressed"));
}

#[test]
fn a_text_that_nothing_meets_is_declared_and_quiet() {
    let quiet = (vec![], vec![]);
    for (globs, missing) in [
        (json!(["src/legacy/**"]), json!(["src/legacy/**"])),
        (
            json!(["src/old/**", "knex", "@old/**"]),
            json!(["knex", "@old/**"]),
        ),
        (json!(["src/old/**"]), json!(["src/old/**", "src/old/**"])),
    ] {
        assert_eq!(forbids(&globs, &missing), quiet, "{missing}");
    }
    let types = vec![
        step("should", &json!([])),
        step("onlyHaveTypeImportsFrom", &json!(["src/old/**"])),
        step("expectMissing", &json!(["src/old/**"])),
    ];
    assert_eq!(found("modules", types), quiet);
}

#[test]
fn a_text_that_the_rule_does_not_forbid_is_stale() {
    let (own, _) = forbids(&json!(["src/legacy/**", "knex"]), &json!(["src/legcy/**"]));
    one(
        &own,
        "This rule's .expectMissing('src/legcy/**') is stale: the rule names 'src/legacy/**', 'knex', and not 'src/legcy/**'. Write the text as the rule has it, or remove the declaration. ",
    );
    // What a rule selects by, and what it allows, are no targets of it.
    for (step_of, name) in [("that", "importFrom"), ("should", "onlyImportFrom")] {
        let mut steps = vec![step("that", &json!([]))];
        if step_of == "should" {
            steps.push(step("should", &json!([])));
        }
        steps.push(step(
            name,
            &json!(["**/order.ts", "src/**", "@acme/**", "src/old/**"]),
        ));
        if step_of == "that" {
            steps.extend([
                step("should", &json!([])),
                step("notImportFrom", &json!(["!x"])),
            ]);
        }
        steps.push(step("expectMissing", &json!(["src/old/**"])));
        let (own, _) = found("modules", steps);
        let stale = "This rule's .expectMissing('src/old/**') is stale: the rule names nothing that can be declared missing";
        assert!(own.iter().any(|m| m.starts_with(stale)), "{name}: {own:?}");
    }
}

/// It never turns the ban off: what the project imports of a declared target is found, and the declaration has expired.
#[test]
fn a_text_that_a_file_or_an_import_meets_has_expired() {
    let (own, code) = forbids(&json!(["src/infra/**"]), &json!(["src/infra/**"]));
    one(
        &own,
        "This rule's .expectMissing('src/infra/**') has expired: src/infra/db.ts is there. Remove the declaration. ",
    );
    assert!(
        code[0].contains("matches forbidden [src/infra/**]"),
        "{code:?}"
    );
    let (own, code) = forbids(&json!(["src/store/**"]), &json!(["src/store/**"]));
    one(
        &own,
        "This rule's .expectMissing('src/store/**') has expired: src/store/a.ts is there.",
    );
    assert!(code.is_empty());
    let (own, code) = forbids(&json!(["@acme/**"]), &json!(["@acme/**"]));
    one(
        &own,
        "This rule's .expectMissing('@acme/**') has expired: \"@acme/kit\", which src/app/order.ts:2 imports, is there.",
    );
    assert_eq!(code.len(), 1);
}

#[test]
fn a_name_one_slip_away_is_told_until_the_declaration_answers_it() {
    let told = |glob: &str, not: Option<Value>| {
        let mut missing = vec![json!(glob)];
        missing.extend(not.map(|not| json!({ "not": not })));
        forbids(&json!([glob]), &json!(missing)).0
    };
    one(
        &told("src/infar/**", None),
        "This rule's .expectMissing('src/infar/**') has a near name: 'src/infra' is there (src/infra), with two letters the other way round. If 'src/infra' is meant, write it in the rule and remove the declaration. If 'src/infar/**' is right as it is, say that the other is something else: .expectMissing('src/infar/**', { not: 'src/infra' }). ",
    );
    for not in [json!("src/infra"), json!(["src/infra", "src/gone"])] {
        assert_eq!(
            told("src/infar/**", Some(not.clone())),
            Vec::<String>::new(),
            "{not}"
        );
    }
    one(
        &told("src/infar/**", Some(json!("src/gone"))),
        "This rule's .expectMissing('src/infar/**') has a near name: 'src/infra'",
    );
    // One answer for the name, in however many folders it is.
    one(
        &told("**/v1/**", None),
        "This rule's .expectMissing('**/v1/**') has a near name: '**/v2' is there (src/app/v2)",
    );
    assert_eq!(told("**/v1/**", Some(json!("**/v2"))), Vec::<String>::new());
    // The text of an import, and no folder of a package.
    one(
        &told("@acmes/**", None),
        "This rule's .expectMissing('@acmes/**') has a near name: '@acme' is there (@acme)",
    );
}

/// The key of a layer, which stands for its glob.
#[test]
fn a_layer_with_no_file_is_declared_by_its_name() {
    let of = |missing: Value| {
        let layers = json!([{
            "app": "src/app/**", "data": "src/data/**", "sore": "src/sore/**", "kit": "@acme/**", "kits": "@acmes/**",
        }]);
        let steps = vec![
            step("assignedFrom", &layers),
            step("should", &json!([])),
            step("respectLayerOrder", &json!(["app", "data"])),
            step("expectMissing", &missing),
        ];
        found("slices", steps)
    };
    // A layer holds files, so an import of a package is none of it, nor near it.
    for quiet in ["data", "kit", "kits"] {
        assert_eq!(of(json!([quiet])), (vec![], vec![]), "{quiet}");
    }
    one(
        &of(json!(["app"])).0,
        "This rule's .expectMissing('app') has expired: src/app/order.ts is there.",
    );
    one(
        &of(json!(["src/data/**"])).0,
        "This rule's .expectMissing('src/data/**') is stale: the rule names 'app', 'data', 'sore', 'kit', 'kits', and not 'src/data/**'.",
    );
    one(
        &of(json!(["sore"])).0,
        "This rule's .expectMissing('sore') has a near name: 'src/store' is there (src/store), one letter off.",
    );
    assert_eq!(
        of(json!(["sore", { "not": "src/store" }])),
        (vec![], vec![])
    );
}

/// After `matching()` a name stands for the folder that the glob would find by it.
#[test]
fn a_slice_that_is_not_there_is_declared_by_its_name() {
    let of = |missing: Value| {
        let steps = vec![
            step("matching", &json!(["src/*/"])),
            step("should", &json!([])),
            step("notDependOn", &json!(["legacy", "infra", "stoer"])),
            step("expectMissing", &missing),
        ];
        found("slices", steps)
    };
    let (own, code) = of(json!(["legacy"]));
    assert_eq!((own.len(), code.len()), (0, 1), "{code:?}");
    one(
        &of(json!(["infra"])).0,
        "This rule's .expectMissing('infra') has expired: \"infra\" is there.",
    );
    one(
        &of(json!(["stoer"])).0,
        "This rule's .expectMissing('stoer') has a near name: 'store' is there (store)",
    );
    one(
        &of(json!(["app"])).0,
        "This rule's .expectMissing('app') is stale: the rule names 'legacy', 'infra', 'stoer', and not 'app'.",
    );
}

/// A condition that the rule file writes itself is asked of the host, and the rule is judged again with what it answers: the
/// declaration is judged there too.
#[test]
fn a_declaration_is_judged_beside_a_condition_of_the_hosts() {
    let of = |missing: &str| {
        let held = Held {
            on_disk: false,
            root: "/p",
            options: &json!({}),
            files: FILES.map(|(path, text)| (path.to_string(), text)).to_vec(),
        };
        let steps = vec![
            step("should", &json!([])),
            step("notImportFrom", &json!(["src/old/**"])),
            step("andShould", &json!([])),
            step("satisfy", &json!([{ "host": 1, "description": "be fine" }])),
            step("expectMissing", &json!([missing])),
        ];
        let mut asked = 0;
        let found = held.found(steps, |_| {
            asked += 1;
            Ok(json!({ "violations": [] }).to_string())
        });
        let found: Vec<String> = found
            .iter()
            .map(|v| v["message"].as_str().unwrap().to_string())
            .collect();
        (found, asked)
    };
    assert_eq!(of("src/old/**"), (vec![], 1));
    let (found, asked) = of("src/odl/**");
    one(
        &found,
        "This rule's .expectMissing('src/odl/**') is stale: the rule names 'src/old/**'",
    );
    assert_eq!(asked, 1);
}

/// What lies on disk decides nothing: a folder that is there and that the project does not read is declared, and so is a layer
/// that has no folder; and a name in an installed package is near nothing.
#[test]
fn the_disk_is_not_asked() {
    let root = std::env::temp_dir().join(format!("eess-ts-1248-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for folder in [".git", "src/old", "src/app", "node_modules/kit/dist"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let kit = [
        (
            "package.json",
            r#"{ "name": "kit", "types": "dist/index.d.ts" }"#,
        ),
        ("dist/index.d.ts", "export declare const k: 1\n"),
    ];
    for (name, text) in kit {
        std::fs::write(root.join("node_modules/kit").join(name), text).unwrap();
    }
    std::fs::write(root.join("src/old/a.ts"), "export const a = 1\n").unwrap();
    let place = std::fs::canonicalize(&root).unwrap().display().to_string();
    let judged = |head: &str, steps: Vec<Value>| -> Vec<String> {
        let held = Held {
            on_disk: true,
            root: &place,
            options: &json!({ "module": "esnext", "moduleResolution": "bundler" }),
            files: vec![(
                format!("{place}/src/app/a.ts"),
                "import { k } from 'kit'\nexport const a = k\n",
            )],
        };
        let said = held.answered(head, steps, |_| Ok(json!({ "violations": [] }).to_string()));
        let found = said["receipt"]["violations"].as_array();
        let found = found.unwrap_or_else(|| panic!("{said}")).iter();
        found
            .map(|v| v["message"].as_str().unwrap().to_string())
            .collect()
    };
    let forbids = |glob: &str| {
        let steps = [("should", json!([])), ("notImportFrom", json!([glob]))];
        let steps = steps.iter().map(|(name, args)| step(name, args));
        steps
            .chain([step("expectMissing", &json!([glob]))])
            .collect::<Vec<_>>()
    };
    // A condition that the rule file writes itself, before which a layer that is nowhere is told.
    let layers = |missing: Option<Value>| {
        let own = json!({ "host": 1, "description": "pair up" });
        pairs_of(
            &[("app", "src/app/**"), ("data", "src/data/**")],
            &own,
            missing,
        )
    };
    let quiet = [
        judged("modules", forbids("src/old/**")),
        judged("modules", forbids("**/dists/**")),
        judged("crossLayer", layers(Some(json!(["data"])))),
    ];
    let told = judged("crossLayer", layers(None));
    std::fs::remove_dir_all(&root).unwrap();
    assert_eq!(quiet, [const { Vec::<String>::new() }; 3]);
    assert!(told[0].contains("src/data/**"), "{told:?}");
}

/// `crossLayer(p)` over `layers`, whose files are never a pair, with the condition `pairs`.
fn pairs_of(layers: &[(&str, &str)], pairs: &Value, missing: Option<Value>) -> Vec<Value> {
    let layers = layers.iter();
    let mut steps: Vec<Value> = layers
        .map(|(name, glob)| step("layer", &json!([name, glob])))
        .collect();
    let never = json!([{ "opaque": "function", "source": "() => false" }]);
    steps.extend([
        step("mapping", &never),
        step("forEachPair", &json!([])),
        step("should", &json!([pairs])),
    ]);
    steps.extend(missing.map(|missing| step("expectMissing", &missing)));
    steps
}

/// A pair condition of eess-ts's own.
fn own_pairs(name: &str, args: &Value) -> Value {
    json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": args }] })
}

/// A pair of layers with one that is declared compares nothing, and the receipt says so; the other pairs are compared.
#[test]
fn a_pair_with_a_layer_that_is_declared_compares_nothing() {
    let of = |layers: &[(&str, &str)], missing: Option<Value>| {
        let own = own_pairs("haveMatchingCounterpart", &json!([]));
        let steps = pairs_of(layers, &own, missing);
        let receipt = answered("crossLayer", steps)["receipt"].clone();
        let messages = receipt["violations"].as_array().unwrap().iter();
        let messages: Vec<String> = messages
            .map(|v| v["message"].as_str().unwrap().to_string())
            .collect();
        (messages, receipt["declaredEmpty"] == true)
    };
    let (store, infra, data) = (
        ("store", "src/store/**"),
        ("infra", "src/infra/*"),
        ("data", "src/data/**"),
    );
    let (told, declared) = of(&[store, data], None);
    assert!(told[0].contains("data") && told.len() == 1, "{told:?}");
    assert!(!declared);
    assert_eq!(of(&[store, data], Some(json!(["data"]))), (vec![], true));
    let (told, declared) = of(&[store, infra, data], Some(json!(["data"])));
    assert_eq!(
        (told, declared),
        (
            vec![
                "File \"a.ts\" in layer \"store\" has no matching counterpart in layer \"infra\""
                    .to_string()
            ],
            true
        )
    );
    let (told, _) = of(&[store, infra], Some(json!(["infra"])));
    assert!(
        told.iter()
            .any(|m| m.contains("has expired: src/infra/db.ts is there")),
        "{told:?}"
    );
}

/// A layer with no file is a finding, which answers before a condition that this engine cannot ask; declared, it is none, and
/// the rule is refused as it is with files in each layer.
#[test]
fn a_layer_that_is_declared_answers_for_no_function() {
    let of = |missing: Option<Value>| {
        let layers = [
            ("store", "src/store/**"),
            ("infra", "src/infra/*"),
            ("data", "src/data/**"),
        ];
        let function = json!({ "opaque": "function", "source": "() => []" });
        let own = own_pairs("satisfyPairCondition", &json!(["pair up", function]));
        answered("crossLayer", pairs_of(&layers, &own, missing))
    };
    assert_eq!(of(None)["judged"], true);
    let said = of(Some(json!(["data"])));
    assert!(
        said["judged"] != true
            && said["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("a pair condition written as a function")),
        "{said}"
    );
}

/// A rule of another kind has nothing that it forbids or a layer by, and one step that is none of the ways to write it.
#[test]
fn another_rule_or_another_way_to_write_it_is_refused() {
    for (head, steps, why) in [
        (
            "classes",
            vec![step("should", &json!([])), step("notExist", &json!([]))],
            "expectMissing",
        ),
        (
            "tsconfig",
            vec![step("requires", &json!([{ "strict": true }]))],
            "expectMissing",
        ),
    ] {
        let mut steps = steps;
        steps.push(step("expectMissing", &json!(["src/old/**"])));
        let said = answered(head, steps);
        let reason = said["reason"].as_str().unwrap_or_default();
        assert!(
            said["judged"] != true && reason.contains(why),
            "{head}: {said}"
        );
    }
    let steps = vec![
        step("should", &json!([])),
        step("notImportFrom", &json!(["a", "b"])),
        step("expectMissing", &json!(["a", "b", { "not": "c" }])),
    ];
    let said = answered("modules", steps);
    assert!(
        said["reason"]
            .as_str()
            .unwrap()
            .contains("expectMissing() takes the texts"),
        "{said}"
    );
}
