//! Of which list it is told that a `!…` in it takes nothing out, and of which it is not, over a project held in memory
//! (bug 1260).
use serde_json::{Value, json};

use super::super::held::{Held, step};
use super::{Thing, covers, read};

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
        (&["**"], &["!src/infra/*"], &["src/infra/*"], &INFRA[..2]),
        // With a star beside letters, wherever it is in the glob.
        (&["**"], &["!src/infra/d*"], &["src/infra/d*"], &INFRA[..1]),
        (&["**"], &["!**/*b.ts"], &["**/*b.ts"], &INFRA[..1]),
        (&["**"], &["!**/i*a/**"], &["**/i*a/**"], &INFRA),
        (&["**"], &["!@ac*/kit"], &["@ac*/kit"], &["@acme/kit"]),
        (&["**"], &["!node:*"], &["node:*"], &["node:fs"]),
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
        // One name alone is a package's, though a folder has it, and stays as it is.
        (&["**"], &["!src"], &["src"], &[]),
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
        // One in braces is allowed by as the glob that it is by itself, wherever its star and its beginning are (bug 1225).
        (
            &["{src/,lib/}**", "@acme/*", "zod", "node:*"],
            &["!src/infra/**"],
            &["src/infra/**"],
            &INFRA,
        ),
        (
            &["{**/p/**,x}", "@acme/*", "zod", "node:*"],
            &["!**/p/src/infra/**"],
            &["**/p/src/infra/**"],
            &INFRA,
        ),
        (
            &["{src/i*/x,{src/**,lib/**}}", "{@acme/*,zod}", "node:*"],
            &["!{src/infra,src/gone}/**"],
            &["{src/infra,src/gone}/**"],
            &INFRA,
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
        // Each half allows what it does by itself, and none of these all that the `!…` names (bug 1225).
        (&["{src/i,lib/}**", "!src/infra/**"], &INFRA),
        (&["{src/*,lib/**}", "!src/infra/**"], &INFRA),
        (&["{../src/**,x}", "!src/infra/**"], &INFRA),
        // Of braces in a `!…` with a star or more in them it is not known what they name as they are written.
        (&["src/**", "!{src/infra/**,gone/**}"], &[]),
        (&["src/**", "!{src/infra/*,src/infra/*}"], &[]),
        (&["src/**", "!src/{infra,{old,gone}}/**"], &[]),
        // And of a glob with a letter that is not read here, though each of these can find none.
        (&["src/i*/**", "!src/i*/**"], &[]),
        (&["**", "!**/.*"], &[]),
        (&["**", "!**/*{b,x}.ts"], &[]),
        (&["src/@(infra|old)/**", "!src/@(infra|old)/**"], &[]),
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

/// `src/app/order.ts` alone, with `text`: what the rule with `globs` says.
fn said_of(text: &str, globs: &[&str]) -> Vec<String> {
    let steps = vec![
        step("should", &json!([])),
        step("onlyImportFrom", &json!(globs)),
    ];
    let found = Held::in_memory(&[("/p/src/app/order.ts", text)], &json!({})).found(steps, Err);
    let message = |v: &Value| v["message"].as_str().unwrap().to_string();
    found.iter().map(message).collect()
}

/// Whether it says that it can find nothing.
fn told_of(text: &str, globs: &[&str]) -> bool {
    let mut said = said_of(text, globs).into_iter();
    said.any(|message| message.contains("takes nothing out"))
}

/// No `**` holds a line break, and `*` does. A rule that finds an import says so, whatever is known of its text.
#[test]
fn a_rule_that_finds_an_import_is_not_told_that_it_can_find_none() {
    let globs = ["zod/**", "!zod/*"];
    assert!(told_of("export const b = 1\n", &globs));
    assert!(!told_of(
        "import { a } from 'zod/a\\nb'\nexport const b = a\n",
        &globs
    ));
}

/// A module of Node's is asked by the name that nobody wrote of a glob that names it, and not of `**/fs/**` (bug 1279). So a `!…` may name
/// one that a folder beside it does not allow, and such a rule is told in no project. One that is told finds none where it is imported.
#[test]
fn a_module_of_node_that_no_folder_allows_is_found_and_the_rule_is_not_told() {
    for (globs, import, told) in [
        (["**/fs/**", "!fs/p*"], "node:fs/promises", false),
        (["**/fs/**", "!f*/promises"], "node:fs/promises", false),
        (["**/fs/**", "!node:f*"], "node:fs", false),
        (["**/fs", "!f*"], "node:fs", false),
        (["**/events/**", "!event*"], "node:events", false),
        (["fs/**", "!fs/p*"], "node:fs/promises", true),
        (["node:fs/**", "!node:fs/p*"], "fs/promises", true),
        (["**", "!event*"], "node:events", true),
    ] {
        let without = said_of("export const b = 1\n", &globs);
        let with = said_of(&format!("import '{import}'\n"), &globs);
        if told {
            assert!(without[0].contains("takes nothing out"), "{globs:?}");
            assert_eq!(with, without, "{globs:?}");
        } else {
            assert_eq!(without, [""; 0], "{globs:?}");
            assert!(with[0].contains(&format!("imports \"{import}\"")));
        }
    }
}

/// And one that finds a file that imports says so: here the line break is in the name of the file.
#[test]
fn a_rule_that_finds_an_importer_is_not_told_that_it_can_find_none() {
    let imports = "import { db } from '/p/src/infra/db.js'\nexport const it = db\n";
    let found = |file: &str, text: &str| {
        let files = [
            ("/p/src/infra/db.ts", "export const db = 1\n"),
            (file, text),
        ];
        let steps = vec![
            step("should", &json!([])),
            step("onlyBeImportedVia", &json!(["src/**", "!src/old/*"])),
        ];
        let found = Held::in_memory(&files, &json!({})).found(steps, Err);
        let [only] = found.as_slice() else {
            panic!("{found:?}");
        };
        only["message"].as_str().unwrap().to_string()
    };
    assert!(found("/p/src/old/a\nb.ts", imports).contains("is imported by src/old/a\nb.ts "));
    for (file, text) in [
        ("/p/src/old/way.ts", imports),
        ("/p/src/old/a\nb.ts", "export const it = 1\n"),
    ] {
        assert!(found(file, text).contains("takes nothing out"), "{file:?}");
    }
}

/// A right rule is as green in a project that does as it says, where no import shows that it can find one.
#[test]
fn a_right_rule_is_not_told_where_there_is_nothing_to_find() {
    for globs in [
        ["{src/i,lib/}**", "!src/infra/**"],
        ["src/{i,x/}**", "!src/infra/**"],
        ["src/{infra,x}**", "!src/infra/**"],
        ["src/(a)**", "!src/(a)/b"],
        ["src/**", "!src/../lib/**"],
    ] {
        assert!(!told_of("export const b = 1\n", &globs), "{globs:?}");
    }
    // Each of these is `src/**` by one half (bug 1225).
    for allowed in ["{src/,lib/}**", "src/{,x/}**"] {
        let globs = [allowed, "!src/infra/**"];
        assert!(told_of("export const b = 1\n", &globs), "{globs:?}");
    }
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

/// Who imports `src/infra/db.ts`. No star of a glob matches `.gen`, for the path of a file is what is asked.
const IMPORTERS: [&str; 5] = [
    "src/app/order.ts",
    "src/old/.gen/made.ts",
    "src/old/index.ts",
    "src/old/way.ts",
    "tools/run.ts",
];

/// `.should()` of `src/infra/db.ts`, then an `onlyBeImportedVia()` of each of `chain`: who is found, or what it says to do.
fn via(chain: &[&[&str]]) -> Result<Vec<&'static str>, String> {
    let paths = IMPORTERS.map(|name| format!("/p/{name}"));
    let text = "import { db } from '/p/src/infra/db.js'\nexport const it = db\n";
    let mut files = vec![("/p/src/infra/db.ts", "export const db = 1\n")];
    files.extend(paths.iter().map(|path| (path.as_str(), text)));
    let mut steps = Vec::new();
    for (at, globs) in chain.iter().enumerate() {
        let word = if at == 0 { "should" } else { "andShould" };
        steps.extend([
            step(word, &json!([])),
            step("onlyBeImportedVia", &json!(globs)),
        ]);
    }
    // No preset has the step, whatever the id of the rule.
    steps.push(step(
        "rule",
        &json!([{ "id": "preset/layered/innermost-isolation" }]),
    ));
    let found = Held::in_memory(&files, &json!({})).found(steps, Err);
    if let [one] = found.as_slice()
        && one["bypassFilters"] == true
    {
        let message = one["message"].as_str().unwrap();
        let remedy = one["suggestion"].as_str().unwrap().to_string();
        assert!(message.contains(&remedy), "{message}");
        assert!(message.contains("importer condition takes nothing out: an importer is allowed"));
        return Err(remedy);
    }
    let of = |v: &Value| {
        let message = v["message"].as_str().unwrap();
        let mut every = IMPORTERS.into_iter();
        every
            .find(|name| message.contains(&format!("is imported by {name} ")))
            .unwrap()
    };
    let mut found: Vec<&str> = found.iter().map(of).collect();
    found.sort_unstable();
    Ok(found)
}

/// Of the files that import too (bug 1222), and each `!…` has a step of its own there.
#[test]
fn a_negated_glob_of_who_may_import_is_told_and_the_steps_find_who_passed() {
    let old = &IMPORTERS[2..4];
    let run = &IMPORTERS[4..];
    for (allowed, negated, steps, finds) in [
        (&["**"][..], &["!src/old/**"][..], &["!src/old/**"][..], old),
        (&["!!**"], &["!!!src/old/**"], &["!src/old/**"], old),
        (&["**"], &["!/p/src/old/**"], &["!/p/src/old/**"], old),
        (&["**"], &["!**/old/**"], &["!**/old/**"], old),
        (
            &["src/**", "tools/*"],
            &["!src/old/*"],
            &["!src/old/*"],
            old,
        ),
        (&["**"], &["!**/*n.ts"], &["!**/*n.ts"], run),
        // The path of a file is no folder's own.
        (&["**"], &["!src/old"], &["!src/old/**"], old),
        (&["**"], &["!src/old/"], &["!src/old/**"], old),
        (&["**"], &["!**/old"], &["!**/old/**"], old),
        // No path of a project is matched by `*/old/**`.
        (&["**"], &["!*/old"], &["!src/old/**"], old),
        (&["**"], &["!tools"], &["!tools/**"], run),
        (&["**"], &["!tools/run.ts"], &["!tools/run.ts"], run),
        (&["**"], &["!@acme"], &["!@acme"], &[]),
        // A step for each, covered or not.
        (
            &["src/**", "**/run.ts"],
            &["!tools/**", "!src/old/**", "!src/old"],
            &["!tools/**", "!src/old/**"],
            &IMPORTERS[2..],
        ),
    ] {
        let each = steps.iter().map(std::slice::from_ref);
        let chain: Vec<&[&str]> = std::iter::once(allowed).chain(each).collect();
        let written: Vec<String> = chain
            .iter()
            .map(|globs| call(&("onlyBeImportedVia", globs)))
            .collect();
        let many = ["two", "3"][steps.len() - 1];
        let says = format!("Write {many} steps: {}.", written.join(".andShould()"));
        let told = via(&[&[allowed, negated].concat()]).unwrap_err();
        let keeps = told.strip_prefix(&says).unwrap_or_else(|| panic!("{told}"));
        assert_eq!(keeps.is_empty(), allowed.len() == 1, "{keeps}");
        assert!(keeps.is_empty() || keeps.starts_with(" A step with a \"!\" keeps out all"));
        // No star matches `.gen`, so the first step of each finds the file there.
        let mut found = via(&chain).unwrap();
        found.retain(|name| *name != IMPORTERS[1]);
        let finds = finds.iter().filter(|name| **name != IMPORTERS[1]);
        assert_eq!(found, finds.copied().collect::<Vec<_>>(), "{negated:?}");
    }
}

/// And of these nothing is told: each is as it was.
#[test]
fn nothing_is_told_of_who_may_import_without_proof() {
    for (globs, finds) in [
        (&["!src/old/**"][..], &IMPORTERS[2..4]),
        (&["!src/old/**", "!src/old/**"], &IMPORTERS[2..4]),
        (&["!src/old/**", "src/old/index.ts"], &IMPORTERS[3..4]),
        (&["!src/old/**", "**/index.ts"], &IMPORTERS[3..4]),
        (&["!src/**", "!src/old/**"], &IMPORTERS[2..4]),
        // A folder with a dot before its name is matched by no star, so none allows it.
        (&["src/**", "!src/old/.gen/**"], &IMPORTERS[1..2]),
        // Known limits, as of `onlyImportFrom()`.
        (&["!src/old/**", "!src/app/**"], &[]),
        (&["src/app/**", "!src/old/**"], &IMPORTERS[2..4]),
        (&["src/**", "!**/way.ts"], &[]),
        (&["src/**", "!./src/old/**"], &[]),
    ] {
        assert_eq!(via(&[globs]).unwrap(), finds, "{globs:?}");
    }
}

/// A glob in `/**` matches what goes on from it. What the words before that match is the same in both.
#[test]
fn what_covers_a_glob() {
    for (glob, of, holds) in [
        ("src/**", "src/infra/**", true),
        ("src/**", "src/**", true),
        ("src/*/**", "src/*/db.ts", true),
        ("**/src/**", "**/src/infra/*", true),
        ("**", "zod", true),
        ("**", "/p/src/**", true),
        ("/p/src/**", "/p/src/a", true),
        ("**", "**/*.test.ts", true),
        ("src/**", "src/d*/*b.ts", true),
        ("src/**", "src*/db.ts", false),
        ("src/**", "src", false),
        ("src/**", "lib/infra/**", false),
        ("src/**", "/src/infra/**", false),
        ("src/*/**", "src/infra/**", false),
        ("src/**/*", "src/infra/a.ts", false),
        ("src/infra", "src/infra", false),
    ] {
        let ([glob], [of]) = (
            read(glob, false).try_into().unwrap(),
            read(of, true).try_into().unwrap(),
        );
        let import = Thing::Import { types: true };
        assert_eq!(covers(import, &glob, &of), holds, "{glob:?} {of:?}");
        assert_eq!(
            covers(Thing::Importer, &glob, &of),
            holds,
            "{glob:?} {of:?}"
        );
    }
    // Of a file that imports no star matches a name with a dot before it. What both begin with is the same all the same.
    for (of, holds) in [
        ("src/.gen/a/**", true),
        ("src/.gen/.a/**", false),
        ("src/.gen/a/.b", false),
    ] {
        let ([glob], [of]) = (
            read("src/.gen/**", false).try_into().unwrap(),
            read(of, true).try_into().unwrap(),
        );
        assert_eq!(covers(Thing::Importer, &glob, &of), holds, "{of:?}");
        assert!(covers(Thing::Import { types: true }, &glob, &of));
    }
}

/// What is let in, and by the names it is read as.
#[test]
fn what_is_read_of_a_glob() {
    let read = |glob: &str| -> Vec<String> {
        read(glob, false)
            .iter()
            .map(|names| names.join("|"))
            .collect()
    };
    for (glob, names) in [
        ("**", "**"),
        ("src/.gen/**/*/db.test.ts", "src|.gen|**|*|db.test.ts"),
        ("/p/src", "|p|src"),
        ("C:/p/src", "C:|p|src"),
        ("@acme/kit-2", "@acme|kit-2"),
        ("node:fs", "node:fs"),
        ("$lib/_a", "$lib|_a"),
        ("~/#in/\u{e6}", "~|#in|\u{e6}"),
    ] {
        assert_eq!(read(glob), [names]);
    }
    assert_eq!(read("{a,b}"), ["a", "b"]);
    assert_eq!(read("/p/{a/b,c}/**"), ["|p|a|b|**", "|p|c|**"]);
    assert_eq!(read("**/{a,b,c}/*"), ["**|a|*", "**|b|*", "**|c|*"]);
}

/// Of these nothing is made, so nothing is told by them. Each has a letter with a meaning beside another, or is no name.
#[test]
fn what_is_not_read_of_a_glob() {
    for glob in [
        "",
        "/",
        "src/",
        "src//a",
        "//a",
        ".",
        "./src",
        "../src",
        "src/..",
        "a..b",
        "**a",
        "a**b",
        "*a**",
        ".*",
        ".a*",
        "*..",
        "*[a]",
        "*(a)",
        "a*?",
        "a\\*",
        "a**",
        "***",
        "a?",
        "?",
        "[ab]",
        "src/[id]/**",
        "(a)",
        "@(a|b)",
        "+(a)",
        "!(a)",
        "!a",
        "a b",
        "\\(a\\)",
        "a\\b",
        "a+b",
        "a,b",
        // What is no braces, for it has no comma, or no end, or is escaped.
        "{a..c}",
        "{a}",
        "{}",
        "{a,b",
        "a,b}",
        "\\{a,b\\}/**",
        "src/{a,b\\}/**",
        "{a,b}*",
        "{a,b}**",
    ] {
        assert!(
            read(glob, true).is_empty() && read(glob, false).is_empty(),
            "{glob}"
        );
    }
}

/// Braces with a glob in them, a half of one, one in another, two of them, and what is not whole between two slashes: as written
/// they may match more or less than their halves, so of a `!…` nothing is made of them. What allows by them allows what each
/// half does that is read, whatever the others are (bug 1225).
#[test]
fn what_is_read_of_braces_that_are_no_plain_names() {
    for (glob, names) in [
        ("{*,a}", &["*", "a"][..]),
        ("{a/**,b}", &["a|**", "b"]),
        ("{a?,b}", &["b"]),
        ("{[a],b}", &["b"]),
        ("{a..c,d}", &["d"]),
        ("{a,}", &["a"]),
        ("{,a}", &["a"]),
        ("{a,,b}", &["a", "b"]),
        ("{a/,b/}**", &["a|**", "b|**"]),
        ("{/p,a}", &["|p", "a"]),
        ("{./a,b}", &["b"]),
        ("{../a,b}", &["b"]),
        ("{C:/p,a}", &["C:|p", "a"]),
        ("{a,{b,c}}", &["a", "b", "c"]),
        ("{a,b}/{c,d}", &["a|c", "a|d", "b|c", "b|d"]),
        ("{a,b}c", &["ac", "bc"]),
        ("a{b,c}", &["ab", "ac"]),
        ("a{/b,/c}", &["a|b", "a|c"]),
        ("{a,!b}", &["a"]),
        ("{a*,a*}", &[]),
        ("*.{a,b}", &[]),
        ("{*.a,b}", &["b"]),
    ] {
        let read_as = |negated| -> Vec<String> {
            let globs = read(glob, negated);
            globs.iter().map(|names| names.join("|")).collect()
        };
        assert_eq!(read_as(false), names, "{glob}");
        assert_eq!(read_as(true), [""; 0], "!{glob}");
    }
}

/// A star beside letters is read in a `!…` alone.
#[test]
fn a_star_beside_letters_is_read_of_a_negated_glob() {
    for glob in [
        "a*",
        "*a",
        "*.test.ts",
        "a*b*",
        "@ac*",
        "node:*",
        "*.*",
        "/p/*a/**",
        "{a,b}/c*",
        "**/i*",
    ] {
        assert!(!read(glob, true).is_empty(), "{glob}");
        assert!(read(glob, false).is_empty(), "{glob}");
    }
}

/// Each module of `src/app` is named by what it imports (bug 1223).
const APP: [(&str, &str); 9] = [
    ("/p/src/app/nothing.ts", "export const it = 1\n"),
    ("/p/src/app/log.ts", "import '../log/log.js'\n"),
    ("/p/src/app/old.ts", "import '../log/old/way.js'\n"),
    (
        "/p/src/app/both.ts",
        "import '../log/log.js'\nimport '../log/old/way.js'\n",
    ),
    ("/p/src/app/zod.ts", "import 'zod'\n"),
    (
        "/p/src/app/type.ts",
        "import type { C } from '../log/log.js'\nexport type A = C\n",
    ),
    ("/p/src/log/log.ts", "export type C = number\n"),
    ("/p/src/log/index.ts", "export const c = 1\n"),
    ("/p/src/log/old/way.ts", "export const c = 1\n"),
];

/// A predicate or a condition that is handed to a step, `not(importFrom("a"))`.
fn handed(name: &str, args: &Value) -> Value {
    json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": args }] })
}

/// `modules(p).that().resideInFolder('src/app/**')`, then `steps` over the files of `APP`: the modules found, or the message and the
/// remedy of each finding of the rule itself.
fn of_app(steps: Vec<Value>) -> Result<Vec<String>, Vec<(String, String)>> {
    let mut chain = vec![
        step("that", &json!([])),
        step("resideInFolder", &json!(["src/app/**"])),
    ];
    chain.extend(steps);
    let found = Held::in_memory(&APP, &json!({})).found(chain, Err);
    let text = |v: &Value, name: &str| v[name].as_str().unwrap().to_string();
    if found.iter().any(|v| v["bypassFilters"] == true) {
        let own = |v: &Value| (text(v, "message"), text(v, "suggestion"));
        return Err(found.iter().map(own).collect());
    }
    let of = |v: &Value| {
        let file = text(v, "file");
        file.trim_start_matches("/p/src/app/").replace(".ts", "")
    };
    let mut found: Vec<String> = found.iter().map(of).collect();
    found.sort_unstable();
    found.dedup();
    Ok(found)
}

/// The modules without each of `conditions`.
fn needing(conditions: &[Value]) -> Result<Vec<String>, Vec<(String, String)>> {
    let mut steps = Vec::new();
    for (at, condition) in conditions.iter().enumerate() {
        let word = if at == 0 { "should" } else { "andShould" };
        steps.extend([step(word, &json!([])), step("satisfy", &json!([condition]))]);
    }
    of_app(steps)
}

/// The modules that `predicate` selects, by a condition that each of them fails.
fn selected(predicate: &Value) -> Result<Vec<String>, Vec<(String, String)>> {
    of_app(vec![
        step("and", &json!([])),
        step("satisfy", &json!([predicate])),
        step("should", &json!([])),
        step("haveDefaultExport", &json!([])),
    ])
}

/// The one finding of the rule itself.
fn one(said: Result<Vec<String>, Vec<(String, String)>>) -> (String, String) {
    let Ok([only]) = <[_; 1]>::try_from(said.unwrap_err()) else {
        panic!("not one finding");
    };
    assert!(only.0.contains(&only.1) && only.0.contains("cannot be suppressed"));
    only
}

/// Any import meets such a list. The finding stands beside a module that imports nothing, which the rule does find, and the steps
/// that it says to write find the module that the rule passed over, and one that imports both.
#[test]
fn a_need_that_every_import_meets_is_told() {
    let depend = |args: Value| handed("dependOn", &args);
    for (args, first, second, but) in [
        (
            json!(["src/log/**", "!src/log/old/**"]),
            r#".satisfy(dependOn("src/log/**"))"#,
            r#".notImportFrom("src/log/old/**")"#,
            "",
        ),
        (
            json!([["src/log/**", "!src/log/old"], { "ignoreTypeImports": true }]),
            r#".satisfy(dependOn(["src/log/**"], { ignoreTypeImports: true }))"#,
            r#".notImportFromWithOptions(["src/log/old/**"], { ignoreTypeImports: true })"#,
            " but types",
        ),
    ] {
        let (message, remedy) = one(needing(&[depend(args)]));
        assert!(
            message.starts_with(
                "A glob of this rule's dependOn() takes nothing out: an import meets it"
            )
        );
        let so = format!(
            "Each import that \"!src/log/old/**\" names is matched by \"src/log/**\", and it matches every other, so every import meets it, and it finds only a module that imports nothing{but}. "
        );
        assert!(message.contains(&so), "{message}");
        assert_eq!(
            remedy,
            format!(
                "Write two steps: {first}.andShould(){second}. They also find a module that imports both: something that counts, and something that a \"!\" names."
            )
        );
    }
    let steps = |of: fn(&str) -> Value| {
        [
            handed("dependOn", &of("src/log/**")),
            handed("conditionNotImportFrom", &of("src/log/old/**")),
        ]
    };
    let any = needing(&steps(|glob| json!([glob])));
    assert_eq!(any.unwrap(), ["both", "nothing", "old", "zod"]);
    let runs = needing(&steps(
        |glob| json!([[glob], { "ignoreTypeImports": true }]),
    ));
    assert_eq!(runs.unwrap(), ["both", "nothing", "old", "type", "zod"]);
    // Beside an exception, the way to keep one is of a step that forbids.
    let (_, remedy) = one(needing(&[depend(json!([
        "src/log/**",
        "!src/log/old/**",
        "src/log/old/index.ts"
    ]))]));
    assert!(
        remedy.ends_with(
            "for each \"!\", .onlyImportFrom(\"!src/log/old/**\", \"<the exception>\")."
        )
    );
}

/// Any import leaves a module out of such a selection.
#[test]
fn a_selection_that_every_import_leaves_is_told() {
    let globs = json!(["src/log/**", "!src/log/old/**"]);
    let without = handed("predicateNotImportFrom", &globs);
    let with = handed("importFrom", &globs);
    let any = handed("importFrom", &json!(["**"]));
    let steps = r#"Write .satisfy(or(predicateNotImportFrom("src/log/**"), importFrom("src/log/old/**"))) in its place. It also selects a module that imports both: something that a "!" names, and something that is left out."#;
    for (predicate, word) in [
        (without.clone(), "notImportFrom()"),
        (handed("not", &json!([with])), "not(importFrom())"),
        (handed("and", &json!([any, without])), "notImportFrom()"),
        (handed("or", &json!([without, any])), "notImportFrom()"),
    ] {
        let (message, remedy) = one(selected(&predicate));
        let said = format!(
            "A glob of this rule's selection by {word} takes nothing out: a module is left out where any one of the globs matches an import of it. Each import that \"!src/log/old/**\" names is matched by \"src/log/**\", and it matches every other, so every import leaves its module out, and it keeps only the modules that import nothing. "
        );
        assert!(message.starts_with(&said), "{message}");
        assert_eq!(remedy, steps);
    }
    let options = json!({ "ignoreTypeImports": true });
    let typed = json!([["src/log/**", "!src/log/old/**"], options]);
    let (message, remedy) = one(selected(&handed("predicateNotImportFrom", &typed)));
    assert!(message.contains("the modules that import nothing but types. "));
    assert!(remedy.starts_with(
        r#"Write .satisfy(or(predicateNotImportFrom(["src/log/**"], { ignoreTypeImports: true }), importFrom(["src/log/old/**"], { ignoreTypeImports: true }))) "#
    ));
    let written = |of: fn(&str) -> Value| {
        let without = handed("predicateNotImportFrom", &of("src/log/**"));
        let with = handed("importFrom", &of("src/log/old/**"));
        selected(&handed("or", &json!([without, with]))).unwrap()
    };
    assert_eq!(
        written(|glob| json!([glob])),
        ["both", "nothing", "old", "zod"]
    );
    assert_eq!(
        written(|glob| json!([[glob], { "ignoreTypeImports": true }])),
        ["both", "nothing", "old", "type", "zod"]
    );
    // One that takes in what imports a thing takes in too much by such a list, which is seen.
    for (predicate, takes) in [
        (with.clone(), &["both", "log", "old", "type", "zod"][..]),
        (
            handed("not", &json!([without])),
            &["both", "log", "old", "type", "zod"],
        ),
        (
            handed("not", &json!([handed("and", &json!([with, any]))])),
            &["nothing"],
        ),
    ] {
        assert_eq!(selected(&predicate).unwrap(), takes, "{predicate}");
    }
}

/// Both of one rule are told, the selection first, and neither of an import that no glob matches.
#[test]
fn a_need_and_a_selection_are_told_of_each_where_every_import_is_matched() {
    let rule = |globs: Value| {
        vec![
            step("that", &json!([])),
            step("notImportFrom", &globs),
            step("should", &json!([])),
            step("satisfy", &json!([handed("dependOn", &globs)])),
        ]
    };
    let said = |text: &str| -> Vec<String> {
        let files = [("/p/src/app/order.ts", text)];
        let found =
            Held::in_memory(&files, &json!({})).found(rule(json!(["zod/**", "!zod/*"])), Err);
        let message = |v: &Value| v["message"].as_str().unwrap().to_string();
        found.iter().map(message).collect()
    };
    let told = said("export const b = 1\n");
    let [selection, need] = told.as_slice() else {
        panic!("{told:?}");
    };
    assert!(
        selection
            .starts_with("A glob of this rule's selection by notImportFrom() takes nothing out")
    );
    assert!(need.starts_with("A glob of this rule's dependOn() takes nothing out"));
    // No `**` holds a line break: this import is matched by neither, and it is what the rule selects and finds.
    let found = said("import { a } from 'zod/a\\nb'\nexport const b = a\n");
    let [only] = found.as_slice() else {
        panic!("{found:?}");
    };
    assert!(
        only.contains("does not import from any path matching"),
        "{only}"
    );
}
