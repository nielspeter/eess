//! Of which `onlyImportFrom()` it is told that it can find nothing, and of which it is not, over a project held in memory
//! (bug 1260).
use serde_json::{Value, json};

use super::super::held::{Held, step};
use super::{covers, read};

/// `src/app/order.ts` imports each thing that a rule here is about, once.
const ORDER: &str = "import { a } from '../infra/db.js'
import { b } from '../infra/index.js'
import { c } from '../infra/sql/row.js'
import { d } from '../old/way.js'
import { e } from '@/old/api.js'
import { f } from '@acme/kit'
import { g } from 'zod'
import { h } from 'node:fs'
export const order = [a, b, c, d, e, f, g, h]
";
const FILES: [(&str, &str); 7] = [
    ("/p/src/app/order.ts", ORDER),
    ("/p/src/infra/db.ts", "export const a = 1\n"),
    ("/p/src/infra/index.ts", "export const b = 1\n"),
    ("/p/src/infra/sql/row.ts", "export const c = 1\n"),
    ("/p/src/old/way.ts", "export const d = 1\n"),
    ("/p/src/old/api.ts", "export const e = 1\n"),
    ("/p/src/one/more.ts", "export const m = 1\n"),
];
/// The import by which each line of `ORDER` is known in a finding.
const IMPORTS: [&str; 8] = [
    "src/infra/db.ts",
    "src/infra/index.ts",
    "src/infra/sql/row.ts",
    "src/old/way.ts",
    "src/old/api.ts",
    "@acme/kit",
    "zod",
    "node:fs",
];
const INFRA: [&str; 3] = [IMPORTS[0], IMPORTS[1], IMPORTS[2]];

/// What the rule finds: the imports by their places in `IMPORTS`, or what the finding of the rule itself says to do.
fn judged(options: &Value, steps: Vec<Value>) -> Result<Vec<&'static str>, String> {
    let found = Held::in_memory(&FILES, options).found(steps, Err);
    if let [one] = found.as_slice()
        && one["bypassFilters"] == true
    {
        let text = |name: &str| one[name].as_str().unwrap().to_string();
        let (message, remedy) = (text("message"), text("suggestion"));
        assert!(
            message.contains("import condition takes nothing out"),
            "{message}"
        );
        // What allows it is said once.
        let by = message.split_once(" is allowed by ").unwrap().1;
        let by = by.split_once(", and it allows every other").unwrap().0;
        assert!(
            !by.split(" or ").skip(1).any(|again| by.starts_with(again)),
            "{message}"
        );
        assert!(message.contains(&remedy) && message.contains("cannot be suppressed"));
        return Err(remedy);
    }
    let of = |v: &Value| {
        let message = v["message"].as_str().unwrap();
        assert_ne!(v["bypassFilters"], true, "{message}");
        // `imports "/p/src/infra/db.ts" which does not match any of […]`, or "@/old/api.js": the globs may have the names of others.
        let import = message.split('"').nth(1).unwrap();
        let import = import.replace("@/", "src/").replace(".js", ".ts");
        let mut every = IMPORTS.into_iter();
        every.find(|name| import.ends_with(name)).unwrap()
    };
    Ok(found.iter().map(of).collect())
}

fn aliased() -> Value {
    json!({ "baseUrl": ".", "paths": { "@/*": ["src/*"] } })
}

/// `.should()` of `src/app`, then `chain`, each a step and its globs.
fn rule(chain: &[(&str, &[&str])]) -> Result<Vec<&'static str>, String> {
    let mut steps = vec![
        step("that", &json!([])),
        step("resideInFolder", &json!(["src/app/**"])),
    ];
    for (at, (name, globs)) in chain.iter().enumerate() {
        let word = if at == 0 { "should" } else { "andShould" };
        steps.extend([step(word, &json!([])), step(name, &json!(globs))]);
    }
    judged(&aliased(), steps)
}

fn only(globs: &[&str]) -> Result<Vec<&'static str>, String> {
    rule(&[("onlyImportFrom", globs)])
}

/// `.name("a", "b")`, as a finding writes it.
fn call((name, globs): &(&str, &[&str])) -> String {
    let globs: Vec<String> = globs.iter().map(|glob| format!("\"{glob}\"")).collect();
    format!(".{name}({})", globs.join(", "))
}

/// Where another glob allows what a `!…` names. Each finding is taken at its word: the steps that it says to write find what
/// the rule passed over, whatever the `!…` begins with.
#[test]
fn a_negated_glob_under_another_is_told_and_the_two_steps_find_what_passed() {
    let all: &[&str] = &["src/**", "@acme/*", "zod", "node:*"];
    let old: &[&str] = &["src/old/way.ts", "src/old/api.ts"];
    for (allowed, negated, forbids, finds) in [
        (
            all,
            &["!src/infra/**"][..],
            &["src/infra/**"][..],
            &INFRA[..],
        ),
        (&["!!**"], &["!!!src/infra/**"], &["src/infra/**"], &INFRA),
        (&["**"], &["!src/infra/d*"], &["src/infra/d*"], &INFRA[..1]),
        (&["**"], &["!**/infra/**"], &["**/infra/**"], &INFRA),
        (
            &["/p/src/**", "**"],
            &["!/p/src/old/**"],
            &["/p/src/old/**"],
            old,
        ),
        (&["**"], &["!@/old/**"], &["@/old/**"], &old[1..]),
        (&["**"], &["!@acme/kit"], &["@acme/kit"], &["@acme/kit"]),
        (&["**"], &["!fs"], &["fs"], &["node:fs"]),
        // A folder's own path and a scope are written with their stars, though the folder has an index (bug 1207), and once.
        (&["**"], &["!src/infra"], &["src/infra/**"], &INFRA),
        (
            &["**"],
            &["!src/infra/", "!src/infra/**"],
            &["src/infra/**"],
            &INFRA,
        ),
        (&["**"], &["!src/one"], &["src/one/**"], &[]),
        (&["**"], &["!@acme"], &["@acme/**"], &["@acme/kit"]),
        (
            &["**"],
            &["!src/{infra,one}"],
            &["src/{infra,one}/**"],
            &INFRA,
        ),
        // One that is covered is enough, and all are forbidden, each as it was written.
        (
            &["**"],
            &["!zod", "!./src/infra/**", "!**/old/**"],
            &["zod", "./src/infra/**", "**/old/**"],
            &[INFRA[0], INFRA[1], INFRA[2], old[0], old[1], "zod"],
        ),
        // The globs that cover it between them.
        (
            &[
                "src/infra/**",
                "src/old/**",
                "@acme/*",
                "zod",
                "node:*",
                "@/old/*",
            ],
            &["!src/{infra,old}/**"],
            &["src/{infra,old}/**"],
            &IMPORTS[..5],
        ),
    ] {
        let steps = [("onlyImportFrom", allowed), ("notImportFrom", forbids)];
        let says = format!(
            "Write two steps: {}.andShould(){}.",
            call(&steps[0]),
            call(&steps[1])
        );
        for globs in [[allowed, negated].concat(), [negated, allowed].concat()] {
            let told = only(&globs).unwrap_err();
            let keeps = told
                .strip_prefix(&says)
                .unwrap_or_else(|| panic!("{globs:?}: {told}"));
            let more = " The last step forbids all that it names. To keep an exception, write in its place, for each \"!\", .onlyImportFrom(\"!";
            let one_is_enough = allowed.len() == 1;
            assert_eq!(keeps.is_empty(), one_is_enough, "{globs:?}: {keeps}");
            assert!(one_is_enough || keeps.starts_with(more), "{keeps}");
        }
        assert_eq!(rule(&steps).unwrap(), finds, "{forbids:?}");
    }
}

/// The second step forbids an exception too, which is seen, and the finding says how to keep one.
#[test]
fn an_exception_is_forbidden_by_the_step_and_kept_by_the_one_in_its_place() {
    let told = only(&["**", "!src/infra", "src/infra/index.ts"]).unwrap_err();
    assert_eq!(
        told,
        "Write two steps: .onlyImportFrom(\"**\", \"src/infra/index.ts\").andShould().notImportFrom(\"src/infra/**\"). The last step forbids all that it names. To keep an exception, write in its place, for each \"!\", .onlyImportFrom(\"!src/infra/**\", \"<the exception>\")."
    );
    let first = ("onlyImportFrom", &["**", "src/infra/index.ts"][..]);
    let forbids = ("notImportFrom", &["src/infra/**"][..]);
    let keeps = (
        "onlyImportFrom",
        &["!src/infra/**", "src/infra/index.ts"][..],
    );
    assert_eq!(rule(&[first, forbids]).unwrap(), INFRA);
    assert_eq!(rule(&[first, keeps]).unwrap(), [INFRA[0], INFRA[2]]);
}

/// A rule that can find an import is none of these, and nor is one of which it is not proved that it cannot.
#[test]
fn nothing_is_told_without_proof() {
    for (globs, finds) in [
        (&["!src/infra/**"][..], &INFRA[..]),
        (&["!src/infra/**", "!src/infra/**"], &INFRA),
        (
            &["!src/infra/**", "src/infra/index.ts"],
            &[INFRA[0], INFRA[2]],
        ),
        (&["!src/infra/**", "**/index.ts"], &[INFRA[0], INFRA[2]]),
        (&["!src/infra/**", "zod"], &INFRA),
        (&["!src/old/**", "@/old/api.js"], &["src/old/way.ts"]),
        // A half of the braces is of no other glob, though nothing is imported from there now.
        (&["src/**", "!{src/infra,gone}/**"], &[]),
        // Two of them: an import has two names, and may be in both.
        (&["!src/old/**", "!@/old/**"], &["src/old/api.ts"]),
        (&["!fs", "!node:fs"], &["node:fs"]),
        (&["!src/**", "!src/infra/**"], &INFRA),
        (&["!src/infra/**", "!src/old/**"], &[]),
        (&["!zod", "!@acme/kit"], &[]),
        // Known limits: a rule that finds fewer than it reads as.
        (&["src/shared/**", "!src/infra/**"], &INFRA),
        (&["src/app/**", "!**/*.ts"], &IMPORTS[..5]),
        (&["src/**/*", "!src/infra/**"], &[]),
        (&["src/**", "!./src/infra/**"], &[]),
        // With a brace first a glob is one from the project's folder, and `**/p` is no name of what is in that: it allows none.
        (&["{**/p/**,x}", "!**/p/src/infra/**"], &INFRA),
        (&["{**/p/**,x}", "!**/p/src/gone/**"], &[]),
        // And what is escaped is none of the globs that the braces are read as.
        (&["src/**", "!src/\\{infra,x\\}/**"], &[]),
    ] {
        assert_eq!(only(globs).unwrap(), finds, "{globs:?}");
    }
    // Two steps are two rules of an import.
    let chain = [
        ("onlyImportFrom", &["!src/infra/**"][..]),
        ("onlyImportFrom", &["**"]),
    ];
    assert_eq!(rule(&chain).unwrap(), INFRA);
}

/// It is told in the place of what the conditions find, and beside a condition that asks nothing (bug 1271).
#[test]
fn it_is_told_beside_a_condition_with_an_empty_list() {
    let steps = vec![
        step("should", &json!([])),
        step("notImportFrom", &json!([])),
        step("andShould", &json!([])),
        step("notImportFrom", &json!(["zod"])),
        step("andShould", &json!([])),
        step("onlyImportFrom", &json!(["**", "!src/infra/**"])),
    ];
    let found = Held::in_memory(&FILES, &aliased()).found(steps, Err);
    let messages: Vec<&str> = found
        .iter()
        .map(|v| v["message"].as_str().unwrap())
        .collect();
    let [covered, empty] = messages.as_slice() else {
        panic!("{messages:?}");
    };
    assert!(covered.contains("takes nothing out"), "{covered}");
    assert!(empty.contains("names no glob"), "{empty}");
}

/// `**` matches no `..`, and `?.` does: `"zod/**"` does not allow `zod/../lodash`. A rule that finds an import says so.
#[test]
fn a_rule_that_finds_an_import_is_not_told_that_it_can_find_none() {
    let globs = ["zod/**", "!zod/?./lodash"];
    let told = |text: &str| {
        let steps = vec![
            step("should", &json!([])),
            step("onlyImportFrom", &json!(globs)),
        ];
        let found = Held::in_memory(&[("/p/src/app/order.ts", text)], &json!({})).found(steps, Err);
        let [only] = found.as_slice() else {
            panic!("{found:?}");
        };
        only["message"]
            .as_str()
            .unwrap()
            .contains("takes nothing out")
    };
    assert!(!told(
        "import { a } from 'zod/../lodash'\nexport const b = a\n"
    ));
    assert!(told("export const b = 1\n"));
}

/// The step's own option is in what it says to write, and a preset's rule is told of the caller's globs alone.
#[test]
fn what_it_says_to_write_is_of_the_step_as_it_is_written() {
    let with = |id: &str, globs: &[&str]| {
        let options = json!({ "ignoreTypeImports": true });
        judged(
            &aliased(),
            vec![
                step("should", &json!([])),
                step("onlyImportFromWithOptions", &json!([globs, options])),
                step("rule", &json!([{ "id": id }])),
            ],
        )
    };
    let not = ".notImportFromWithOptions([\"src/infra/**\"], { ignoreTypeImports: true }).";
    let says = format!(
        "Write two steps: .onlyImportFromWithOptions([\"**\"], {{ ignoreTypeImports: true }}).andShould(){not}"
    );
    assert_eq!(with("app/no-infra", &["**", "!src/infra"]), Err(says));
    for id in [
        "preset/layered/innermost-isolation",
        "preset/boundaries/no-cross-boundary",
    ] {
        let says = format!(
            "Take each glob with a \"!\" out of the preset's options, and write a rule beside it of the same modules, with {not}"
        );
        assert_eq!(
            with(id, &["src/app/**", "**", "!src/infra"]),
            Err(says),
            "{id}"
        );
        // The folder of the rule, which the preset writes.
        assert_eq!(
            with(id, &["src/infra/**", "!src/infra/**"]),
            Ok(Vec::new()),
            "{id}"
        );
        assert_eq!(with(id, &["src/app/**"]), Ok(IMPORTS.to_vec()), "{id}");
    }
}

/// A glob in `/**` matches what goes on from it. What the words before that match has to be the same in both.
#[test]
fn what_covers_a_glob() {
    for (glob, of, holds) in [
        ("src/**", "src/infra/**", true),
        ("src/**", "src/**", true),
        ("src/**", "src/!(infra)/**", true),
        ("src/*/**", "src/*/db.ts", true),
        ("**/src/**", "**/src/infra/*", true),
        ("**", "zod", true),
        ("src/**", "src", false),
        ("src/**", "lib/infra/**", false),
        ("src/*/**", "src/infra/**", false),
        ("src/**/*.ts", "src/infra/a.ts", false),
        ("src/infra", "src/infra", false),
        ("src/@(a|b)/**", "src/@(a|b)/c", false),
        ("**", "../infra/**", false),
        ("**", "./src/**", false),
    ] {
        let (glob, of) = (read(glob), read(of));
        assert_eq!(covers(&glob[0], &of[0]), holds, "{glob:?} {of:?}");
    }
}

/// Nothing is made of braces where a part of them may be escaped, or where the first name in them would be read otherwise.
#[test]
fn what_is_made_of_a_glob_with_braces() {
    assert_eq!(read("{a,b}/c"), [["a", "c"], ["b", "c"]]);
    assert_eq!(read("**/{a,b}"), [["**", "a"], ["**", "b"]]);
    assert_eq!(read("src/\\(a\\)/**"), [["src", "\\(a\\)", "**"]]);
    for glob in ["src/\\{a,b\\}/**", "{a,**/b}/c", "{/p/a,b}", "{a,*/b}"] {
        assert!(read(glob).is_empty(), "{glob}");
    }
}
