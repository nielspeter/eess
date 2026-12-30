//! Of which `onlyImportFrom()` it is told that it can find nothing, and of which it is not, over a project held in memory
//! (bug 1260).
use serde_json::{Value, json};

use super::super::held::{Held, step};
use super::{Read, apart, covers, differ};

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
        // `imports "/p/src/infra/db.ts" which does not match any of […]`: the globs may have the names of others.
        let import = message.split('"').nth(1).unwrap();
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

/// Where another glob allows what the `!…` names. Each finding is taken at its word: the steps that it says to write find what
/// the rule passed over.
#[test]
fn a_negated_glob_under_another_is_told_and_the_two_steps_find_what_passed() {
    let not = "notImportFrom";
    let all = ["src/**", "@acme/*", "zod", "node:fs"];
    for (globs, first, second, finds) in [
        (
            &["src/**", "@acme/*", "zod", "node:fs", "!src/infra/**"][..],
            &all[..],
            (not, &["src/infra/**"][..]),
            &INFRA[..],
        ),
        (
            &["!src/infra/**", "**"],
            &["**"],
            (not, &["src/infra/**"]),
            &INFRA,
        ),
        (
            &["!!**", "!!!src/infra/**"],
            &["!!**"],
            (not, &["src/infra/**"]),
            &INFRA,
        ),
        // By a part of a path, and by the text whatever the names are.
        (
            &["**", "!src/infra/d*"],
            &["**"],
            (not, &["src/infra/d*"]),
            &INFRA[..1],
        ),
        (
            &["**", "!**/infra/**"],
            &["**"],
            (not, &["**/infra/**"]),
            &INFRA,
        ),
        (
            &["**", "!@acme/kit"],
            &["**"],
            (not, &["@acme/kit"]),
            &["@acme/kit"],
        ),
        // A folder's own path and a scope are written with their stars, though the folder has an index (bug 1207).
        (
            &["**", "!src/infra"],
            &["**"],
            (not, &["src/infra/**"]),
            &INFRA,
        ),
        (
            &["**", "!src/infra/"],
            &["**"],
            (not, &["src/infra/**"]),
            &INFRA,
        ),
        (&["**", "!src/one"], &["**"], (not, &["src/one/**"]), &[]),
        (
            &["**", "!@acme"],
            &["**"],
            (not, &["@acme/**"]),
            &["@acme/kit"],
        ),
        (
            &["**", "!src/infra", "!src/infra/**"],
            &["**"],
            (not, &["src/infra/**"]),
            &INFRA,
        ),
        // One is enough, and all are kept out.
        (
            &["src/**", "zod", "!src/infra/**", "!@acme/**"],
            &["src/**", "zod"],
            (not, &["src/infra/**", "@acme/**"]),
            &[
                INFRA[0],
                INFRA[1],
                INFRA[2],
                "@acme/kit",
                "@acme/kit",
                "node:fs",
            ],
        ),
        // `src/gone` is no folder, so nothing is known of it.
        (&["**", "!src/gone"], &["**"], (not, &["src/gone"]), &[]),
        // Braces are what they stand for, whichever globs have them.
        (
            &["**", "!src/{infra,one}"],
            &["**"],
            (not, &["src/{infra,one}/**"]),
            &INFRA,
        ),
        // A glob that names a part of what is kept out is an exception to that, and so is one that may.
        (
            &["**", "!src/infra/**", "src/infra/index.ts"],
            &["**", "src/infra/index.ts"],
            ("onlyImportFrom", &["!src/infra/**", "src/infra/index.ts"]),
            &[INFRA[0], INFRA[2]],
        ),
        (
            &[
                "**",
                "!src/infra/**",
                "!src/old/**",
                "zod",
                "**/index.ts",
                "node:*",
            ],
            &["**", "zod", "**/index.ts", "node:*"],
            (
                "onlyImportFrom",
                &["!{src/infra/**,src/old/**}", "**/index.ts", "node:*"],
            ),
            &[INFRA[0], INFRA[2], "src/old/way.ts", "src/old/api.ts"],
        ),
        // What allows all of it is no exception, in whatever words.
        (
            &["**", "**/*", "!src/infra/**"],
            &["**", "**/*"],
            (not, &["src/infra/**"]),
            &INFRA,
        ),
        // By an alias too.
        (
            &["**", "!src/old/**", "@/old/api.js", "zod"],
            &["**", "@/old/api.js", "zod"],
            ("onlyImportFrom", &["!src/old/**", "@/old/api.js"]),
            &["src/old/way.ts"],
        ),
    ] {
        let steps = [("onlyImportFrom", first), second];
        let says = format!(
            "Write two steps: {}.andShould(){}.",
            call(&steps[0]),
            call(&steps[1])
        );
        assert_eq!(only(globs), Err(says), "{globs:?}");
        let mut found = rule(&steps).unwrap();
        found.sort_unstable();
        let mut finds = finds.to_vec();
        finds.sort_unstable();
        assert_eq!(found, finds, "{globs:?}");
    }
    // Each `!…` has its own exceptions.
    let three = only(&["src/infra/**", "!src/infra/sql/**", "!src/**"]);
    let says = "Write 3 steps: .onlyImportFrom(\"src/infra/**\").andShould().notImportFrom(\"src/infra/sql/**\").andShould().onlyImportFrom(\"!src/**\", \"src/infra/**\").";
    assert_eq!(three, Err(says.to_string()));
    // The globs that cover it between them.
    let two = only(&["src/infra/**", "src/old/**", "!src/{infra,old}/*"]);
    assert!(
        two.unwrap_err()
            .ends_with(".notImportFrom(\"src/{infra,old}/*\").")
    );
}

/// Where no import has the names of two `!…`s. One glob is both, and what stands beside them is as it was.
#[test]
fn two_negated_globs_that_no_import_meets_are_told_and_the_one_glob_finds_what_passed() {
    for (globs, one, finds) in [
        (
            &["!src/infra/**", "!src/old/**"][..],
            &["!{src/infra/**,src/old/**}"][..],
            &IMPORTS[..5],
        ),
        (
            &["!src/infra/*.ts", "!src/old", "!src/infra/*.ts"],
            &["!{src/infra/*.ts,src/old/**}"],
            &[IMPORTS[0], IMPORTS[1], IMPORTS[3], IMPORTS[4]],
        ),
        (&["!zod", "!fs"], &["!{zod,fs}"], &["zod", "node:fs"]),
        (
            &["!@acme/kit", "!@acme/x"],
            &["!{@acme/kit,@acme/x}"],
            &["@acme/kit"],
        ),
        (
            &["!src/{infra,one}/**", "!src/old/**", "src/infra/index.ts"],
            &["!{src/{infra,one}/**,src/old/**}", "src/infra/index.ts"],
            &[IMPORTS[0], IMPORTS[2], IMPORTS[3], IMPORTS[4]],
        ),
        (
            &["!src/*/index.ts", "!src/*/db.ts"],
            &["!{src/*/index.ts,src/*/db.ts}"],
            &[IMPORTS[0], IMPORTS[1]],
        ),
    ] {
        let says = format!(
            "Write one glob in the place of those with a \"!\": \"{}\".",
            one[0]
        );
        assert_eq!(only(globs), Err(says), "{globs:?}");
        assert_eq!(only(one).unwrap(), finds, "{globs:?}");
    }
}

/// A rule that finds an import today is none of these, and nor is one of which it is not known.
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
        (
            &["!src/{infra,old}/**", "src/{infra,old}/{index,api}.ts"],
            &[INFRA[0], INFRA[2], "src/old/way.ts"],
        ),
        (&["!src/{infra,old}/**", "src/infra/**"], &IMPORTS[3..5]),
        (&["!src/old/**", "@/old/api.js"], &["src/old/way.ts"]),
        // One import by two names: of the package or alias, and of its file. And the two names of a module of Node's own.
        (&["!src/old/**", "!@/old/**"], &["src/old/api.ts"]),
        (&["!fs", "!node:fs"], &["node:fs"]),
        // One in the other.
        (&["!src/**", "!src/infra/**"], &INFRA),
        // One in a part of the other, and one that is not read.
        (&["!src/{infra,old}/**", "!src/old/**"], &IMPORTS[3..5]),
        (&["!src/\\{a,b\\}/**", "!src/old/**"], &[]),
        // A half of the braces is of no other glob, though nothing is imported from there now.
        (&["src/**", "!{src/infra,gone}/**"], &[]),
        (&["!src/{gone,one}/**", "!src/gone/**"], &[]),
        // Known limits: a rule that finds fewer than it reads as.
        (&["src/shared/**", "!src/infra/**"], &INFRA),
        (&["src/app/**", "!**/*.ts"], &IMPORTS[..5]),
        (&["src/**/*.ts", "!src/infra/**"], &[]),
        (&["!src/**", "!zod"], &[]),
        (&["!**/infra/**", "!**/old/**"], &[]),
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

/// The names that a tsconfig gives may make two of one import of which the text knows nothing: an import that the rule finds
/// is what counts.
#[test]
fn a_rule_that_finds_an_import_is_not_told_that_it_can_find_none() {
    let options = json!({ "baseUrl": ".", "paths": { "@/old/*": ["src/old/*"], "src/gone/*": ["src/old/*"] } });
    let steps = |not: &str| {
        let globs = json!([not, "!src/gone/**"]);
        vec![step("should", &json!([])), step("onlyImportFrom", &globs)]
    };
    let files = [
        (
            "/p/src/app/order.ts",
            "import { api } from 'src/gone/api.js'\nexport const order = api\n",
        ),
        ("/p/src/old/api.ts", "export const api = 1\n"),
    ];
    let found = |not: &str| Held::in_memory(&files, &options).found(steps(not), Err);
    let message = |not: &str| found(not)[0]["message"].as_str().unwrap().to_string();
    assert!(message("!src/old/**").contains("imports \"/p/src/old/api.ts\""));
    assert!(message("!src/one/**").contains("takes nothing out"));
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

fn names(glob: &str) -> Vec<String> {
    let read = Read::of(glob.to_string());
    assert_eq!(read.each.len(), 1, "{glob}");
    read.each.into_iter().next().unwrap()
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
        assert_eq!(covers(&names(glob), &names(of)), holds, "{glob} {of}");
    }
}

/// Two globs differ where both have a name written in letters, after names of which there are as many in both.
#[test]
fn where_two_globs_differ() {
    for (one, two, at, is_apart) in [
        ("src/a/**", "src/b/**", Some(1), true),
        ("src/*/a.ts", "src/*/b.ts", Some(2), true),
        ("/p/src/a/**", "/p/src/b/**", Some(3), true),
        ("zod", "react", Some(0), true),
        ("fs", "node:fs", Some(0), false),
        ("node:fs", "node:path", Some(0), true),
        ("src/**", "lib/**", Some(0), false),
        ("zod", "lib/**", Some(0), false),
        ("*/a/**", "*/b/**", Some(1), false),
        ("**/a/**", "**/b/**", None, false),
        ("../a/**", "../b/**", None, false),
        ("src/a/**", "src/a/b/**", None, false),
        ("src/a/**", "src/*/b", None, false),
        ("src/a/**", "src//b", None, false),
        ("src/[ab]/**", "src/c/**", None, false),
        ("src/@(a|b)/x", "src/@(a|b)/y", None, false),
        ("src/a", "src/a", None, false),
    ] {
        let (one, two) = (names(one), names(two));
        for (one, two) in [(&one, &two), (&two, &one)] {
            assert_eq!(differ(one, two), at, "{one:?} {two:?}");
            assert_eq!(apart(one, two), is_apart, "{one:?} {two:?}");
        }
    }
}

/// An escape beside braces may be of one of them.
#[test]
fn nothing_is_made_of_an_escape_in_a_glob_with_braces() {
    assert_eq!(Read::of("src/\\{a,b\\}/**".to_string()).each.len(), 0);
    assert_eq!(names("src/\\(a\\)/**"), ["src", "\\(a\\)", "**"]);
    assert_eq!(
        Read::of("{a,b}/c".to_string()).each,
        [["a", "c"], ["b", "c"]]
    );
    assert_eq!(only(&["src/**", "!src/\\{infra,x\\}/**"]), Ok(Vec::new()));
}
