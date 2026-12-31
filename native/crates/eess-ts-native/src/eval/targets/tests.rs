//! What meets a forbidden target, a ground at a time: each has one that is alive by it alone.
use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::eval::diagnose::{Diagnosis, Subject, Target, diagnose};

/// A repository on disk with one package in it that the project reads a part of.
fn repository(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eess-ts-targets-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let written = [
        (
            "package.json",
            r#"{ "name": "x", "workspaces": ["a"], "dependencies": { "asked-for": "1" } }"#,
        ),
        ("a/tsconfig.json", r#"{ "include": ["src"] }"#),
        (
            "a/src/app.ts",
            "import { db } from '#db'\nimport { k } from './infra/k.js'\nexport const app = [db, k]\n",
        ),
        ("a/src/infra/k.ts", "export const k = 1\n"),
        // On disk, and none of the project's.
        ("a/generated/api.ts", "export const api = 1\n"),
        ("a/tools/gen/api.ts", "export const api = 1\n"),
        ("b/src/other.ts", "export const other = 1\n"),
        ("a/dist/out.js", ""),
        ("node_modules/lodash/package.json", "{}"),
        ("node_modules/@acme/kit/package.json", "{}"),
        ("node_modules/@types/typed/package.json", "{}"),
    ];
    for (file, text) in written {
        let file = dir.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    std::fs::canonicalize(&dir).unwrap()
}

/// What `diagnose()` says of a rule over the modules of `dir`'s project with `steps`.
fn said_of(dir: &std::path::Path, steps: Vec<Value>) -> Diagnosis {
    said_within(dir, steps, None)
}

/// [`said_of`], the walk of the disk reading `budget` entries at most.
fn said_within(dir: &std::path::Path, steps: Vec<Value>, budget: Option<i64>) -> Diagnosis {
    of_a_rule(dir, vec![], steps, budget)
}

/// [`said_within`], of a rule that `selects` its modules too.
fn of_a_rule(
    dir: &std::path::Path,
    selects: Vec<Value>,
    steps: Vec<Value>,
    budget: Option<i64>,
) -> Diagnosis {
    let mut chain = vec![
        json!({ "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": [dir.join("a/tsconfig.json")] },
        ] }] }),
    ];
    chain.extend(selects);
    chain.push(json!({ "name": "should", "args": [] }));
    chain.extend(steps);
    let plan = json!({ "chain": chain });
    let mut registry = crate::eval::Registry::new(0);
    let rule = crate::eval::rule_of("no/target", &plan, &HashMap::new(), &mut registry).unwrap();
    let project = json!({ "chain": plan["chain"][0]["args"][0]["chain"] });
    let project = crate::loading::shared(&project, &dir.to_string_lossy()).unwrap();
    let world = crate::rest::World::new(&project);
    let world = match budget {
        Some(budget) => world.with_walk_budget(budget),
        None => world,
    };
    let none = HashMap::new();
    let target = || Target {
        key: "k",
        project: &project,
        world: &world,
        unused: &none,
    };
    let subject = Subject {
        rule: &rule,
        plan: &plan,
        target: Some(target()),
        own: Some(target()),
    };
    diagnose(&[subject], false).unwrap()
}

fn forbids(globs: Value) -> Vec<Value> {
    vec![json!({ "name": "notImportFrom", "args": globs })]
}

/// The ground of each of `globs`, and what stands on it.
fn grounds(dir: &std::path::Path, globs: &[&str]) -> Vec<(String, String)> {
    let said = said_of(dir, forbids(json!(globs)));
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let targets = said.targets.iter();
    targets
        .map(|of| (text(&of["ground"]), text(&of["at"])))
        .collect()
}

const LEFT_OUT: &str = "a folder that eess does not look into";
const IN_LEFT_OUT: &str = "in a folder that eess does not look into";
const NOT_INSTALLED: &str =
    "the folder of a package that is not installed: an import of it is found by its name alone";

#[test]
fn each_ground_keeps_a_target_alive_by_itself() {
    let dir = repository("grounds");
    let asked = [
        ("src/infra/**", "project", "src/infra/k.ts"),
        // From the repository's folder behind a `**/` alone, as a rule reads it.
        ("**/a/src/infra/**", "project", "src/infra/k.ts"),
        ("a/src/infra/**", "none", ""),
        ("#db", "import", "\"#db\", which src/app.ts:1 imports"),
        ("lodash/fp/**", "package", "lodash"),
        ("@acme/**", "package", "@acme/kit"),
        // A package of a scope is named by both of its names.
        ("@acme/kit/internal/**", "package", "@acme/kit"),
        ("typed/**", "package", "typed"),
        ("asked-for/**", "package", "asked-for"),
        // By its folder, a package that is installed, from any folder and from the project's own (bug 1281).
        ("**/node_modules/lodash/**", "package", "lodash"),
        ("node_modules/lodash/**", "package", "lodash"),
        ("**/node_modules/@acme/**", "package", "@acme/kit"),
        ("**/node_modules/typed/**", "package", "typed"),
        ("**/node_modules/lodash/fp/**", "not-asked", LEFT_OUT),
        ("**/a/node_modules/lodash/**", "not-asked", IN_LEFT_OUT),
        ("a/node_modules/lodash/**", "none", ""),
        // One that is not is found by its name alone, one that is asked for and one of Node's own too.
        ("**/node_modules/moment/**", "not-asked", NOT_INSTALLED),
        ("**/node_modules/asked-for/**", "not-asked", NOT_INSTALLED),
        ("**/node_modules/events/**", "not-asked", NOT_INSTALLED),
        ("**/events", "package", "events"),
        ("generated/**", "disk", "generated/api.ts"),
        ("**/b/**", "disk", "b/src/other.ts"),
        ("knex", "not-asked", "a package's name"),
        (
            "../**",
            "not-asked",
            "a path that goes up, which an import's text alone can meet",
        ),
        ("**/out/**", "not-asked", LEFT_OUT),
        ("dist/**", "not-asked", LEFT_OUT),
        ("generated/dist/**", "not-asked", IN_LEFT_OUT),
        ("tools/gne/dist/**", "none", ""),
        ("src/infar/**", "none", ""),
        // A path in a package that is not installed, and a slip in the first folder is read so too.
        (
            "moment/locale/**",
            "not-asked",
            "a package that is not installed, for no folder is of the name",
        ),
        (
            "@old/kit/internal/**",
            "not-asked",
            "a package that is not installed, for no folder is of the name",
        ),
        (
            "scr/infra/**",
            "not-asked",
            "a package that is not installed, for no folder is of the name",
        ),
        (
            "@old/**",
            "not-asked",
            "a package that is not installed, for no folder is of the name",
        ),
        (
            "eslint-*",
            "not-asked",
            "one name, which a package may have that is not installed",
        ),
        (
            "eslint-*/lib/**",
            "not-asked",
            "a package that is not installed, for no folder is of the name",
        ),
        // A folder is of the name, or of a part of it.
        ("gen*/infar/**", "none", ""),
        ("node:*", "package", "node:_http_agent"),
        // What one half of the first name may be, the glob may be; and it is dead where each is.
        (
            "{infra,redis}/infar/**",
            "not-asked",
            "a package that is not installed, for no folder is of the name",
        ),
        ("{src/infar,src/gone}/**", "none", ""),
        // The folder is in `src`.
        ("infra/k.ts", "none", ""),
        // A folder is no file, so nothing in it is met.
        ("**/infra", "none", ""),
        // The first name is a set, so it is no package's.
        ("*/infar/**", "none", ""),
        // The text holds the name of a folder that is left out, and names none.
        ("src/outing/**", "none", ""),
    ];
    let globs: Vec<&str> = asked.iter().map(|(glob, ..)| *glob).collect();
    let found = grounds(&dir, &globs);
    std::fs::remove_dir_all(&dir).unwrap();
    let found: Vec<(&str, &str, &str)> = globs
        .iter()
        .zip(&found)
        .map(|(glob, (ground, at))| (*glob, ground.as_str(), at.as_str()))
        .collect();
    assert_eq!(found, asked);
}

/// What is said of the one dead target of a rule that forbids `glob`.
#[track_caller]
fn advice(dir: &std::path::Path, glob: &str) -> (String, String) {
    let said = said_of(dir, forbids(json!([glob])));
    let [finding] = &said.findings[..] else {
        panic!("{glob}: {} findings", said.findings.len());
    };
    let found = finding.to_json();
    let root = dir.to_string_lossy().into_owned();
    assert_eq!(
        (
            &found["kind"],
            &found["position"],
            &found["fault"],
            &found["onDisk"]
        ),
        (
            &json!("dead-glob"),
            &json!("condition"),
            &json!("no-match"),
            &json!("absent")
        )
    );
    let advice = finding.advice.replace(&root, "<root>");
    (found["glob"].as_str().unwrap().to_string(), advice)
}

const NOTHING: &str = "so the rule forbids nothing by it: no file that the project reads, no import of it, no installed package, and no file on disk under <root>.";
const DECLARE: &str = "If it is right that nothing is there, not yet or no longer, declare it:";

#[test]
fn a_dead_target_says_what_to_write_and_how_to_declare_it() {
    let dir = repository("advice");
    let told: Vec<(&str, String)> = vec![
        (
            "src/infar/**",
            format!(
                "nothing meets \"src/infar/**\", {NOTHING} \"src/infra\" is there (src/infra): if it is meant, write \"src/infra/**\". {DECLARE} .expectMissing('src/infar/**', {{ not: 'src/infra' }})."
            ),
        ),
        // A folder one slip away, in which nothing is of the rest: it is no glob to write, and a declaration has to answer it.
        (
            "src/infar/v9/**",
            format!(
                "nothing meets \"src/infar/v9/**\", {NOTHING} {DECLARE} .expectMissing('src/infar/v9/**', {{ not: 'src/infra' }})."
            ),
        ),
        // Two letters off is near and no slip: it may be meant, and a declaration stands beside it.
        (
            "src/infos/**",
            format!(
                "nothing meets \"src/infos/**\", {NOTHING} \"src/infra\" is there (src/infra): if it is meant, write \"src/infra/**\". {DECLARE} .expectMissing('src/infos/**')."
            ),
        ),
        (
            "src/persistence/**",
            format!(
                "nothing meets \"src/persistence/**\", {NOTHING} {DECLARE} .expectMissing('src/persistence/**')."
            ),
        ),
        (
            "src/infra",
            format!(
                "nothing meets \"src/infra\", {NOTHING} The folder src/infra is there, and the glob matches it and nothing in it: write \"src/infra/**\"."
            ),
        ),
        (
            "**/infra",
            format!(
                "nothing meets \"**/infra\", {NOTHING} The folder a/src/infra is there, and the glob matches it and nothing in it: write \"**/infra/**\"."
            ),
        ),
        // A path from the repository's folder.
        (
            "a/src/infra/**",
            format!(
                "nothing meets \"a/src/infra/**\", {NOTHING} A glob is read from the project's folder, and \"**/a/src/infra/**\" reaches a/src/infra/k.ts: if that is meant, write it. {DECLARE} .expectMissing('a/src/infra/**', {{ not: '**/a/src/infra/**' }})."
            ),
        ),
        // A path from `src`, and one of what the project does not read.
        (
            "infra/**",
            format!(
                "nothing meets \"infra/**\", {NOTHING} A glob is read from the project's folder, and \"src/infra/**\" reaches src/infra/k.ts: if that is meant, write it. {DECLARE} .expectMissing('infra/**', {{ not: 'src/infra/**' }})."
            ),
        ),
        (
            "gen/**",
            format!(
                "nothing meets \"gen/**\", {NOTHING} A glob is read from the project's folder, and \"**/gen/**\" from any: if that is meant, write it. {DECLARE} .expectMissing('gen/**')."
            ),
        ),
        // On the disk alone.
        (
            "tools/gne/**",
            format!(
                "nothing meets \"tools/gne/**\", {NOTHING} \"tools/gen\" is there (tools/gen): if it is meant, write \"tools/gen/**\". {DECLARE} .expectMissing('tools/gne/**', {{ not: 'tools/gen' }})."
            ),
        ),
    ];
    let found = told.iter().map(|(glob, _)| advice(&dir, glob));
    let found: Vec<(String, String)> = found.collect();
    let half = advice(&dir, "src/{infra,infar}/**");
    std::fs::remove_dir_all(&dir).unwrap();
    for ((glob, said), (of, by)) in told.iter().zip(&found) {
        assert_eq!((*glob, said), (&**of, by));
    }
    let whole = "one of the globs that the braces of \"src/{infra,infar}/**\" make";
    let apart = "write the globs that the braces make as globs of their own, and declare that one:";
    assert_eq!(half.0, "src/infar/**");
    assert_eq!(
        half.1,
        format!(
            "nothing meets \"src/infar/**\", {whole}, {NOTHING} \"src/infra\" is there (src/infra), and the rule forbids \"src/infra/**\" too: if it is meant, this half can go. {} .expectMissing('src/infar/**', {{ not: 'src/infra' }}).",
            DECLARE.replace("declare it:", apart)
        )
    );
}

/// A half that is a path is told beside one that may be a package's, and a half that is not known makes the glob not known.
#[test]
fn a_first_name_with_braces_is_as_many_as_it_has_halves() {
    let dir = repository("first");
    let glob = "{redis,src/infar}/**";
    let (half, said) = advice(&dir, glob);
    // One half is a package's name, and the disk has to say of the other.
    let within = said_within(&dir, forbids(json!(["{knex,src/infar/x}"])), Some(1));
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(half, "src/infar/**");
    assert!(
        said.contains("one of the globs that the braces of \"{redis,src/infar}/**\" make"),
        "{said}"
    );
    assert_eq!(within.targets[0]["ground"], "not-determined");
    assert_eq!(within.findings.len(), 1);
}

#[test]
fn a_target_that_is_declared_is_not_asked() {
    let dir = repository("declared");
    let mut steps = forbids(json!(["src/old/**", "src/infra/**"]));
    steps.push(json!({ "name": "expectMissing", "args": ["src/old/**"] }));
    let said = said_of(&dir, steps);
    let types = json!({ "name": "onlyHaveTypeImportsFrom", "args": ["src/old/**"] });
    let of_types = said_of(&dir, vec![types]);
    // What is let through, and what a selection names, is not asked.
    let others = [
        json!({ "name": "onlyImportFrom", "args": ["src/**", "src/old/**"] }),
        json!({ "name": "notImportFrom", "args": ["!src/old/**"] }),
    ];
    let others = others.map(|step| said_of(&dir, vec![step]).targets.len());
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(said.findings.is_empty());
    let named: Vec<(&Value, &Value)> = said
        .targets
        .iter()
        .map(|of| (&of["glob"], &of["ground"]))
        .collect();
    assert_eq!(
        named,
        [
            (&json!("src/old/**"), &json!("declared")),
            (&json!("src/infra/**"), &json!("project"))
        ]
    );
    assert_eq!((of_types.findings.len(), others), (1, [0, 0]));
}

/// Where the walk of the disk gave up, what was not read is not known, and that is told (ADR-016); what the project itself answers
/// needs no walk.
#[test]
fn a_disk_that_was_not_read_to_the_end_is_no_answer() {
    let dir = repository("budget");
    let globs = json!([
        "src/infra/**",
        "generated/**",
        // No package is of the name, so the disk alone is asked.
        "**/generated/**",
        "generated/dist/**",
        "**/dist/**"
    ]);
    let said = said_within(&dir, forbids(globs), Some(1));
    let root = dir.to_string_lossy().into_owned();
    std::fs::remove_dir_all(&dir).unwrap();
    let grounds: Vec<&Value> = said.targets.iter().map(|of| &of["ground"]).collect();
    assert_eq!(
        grounds,
        [
            "project",
            "not-determined",
            "not-determined",
            "not-determined",
            "not-asked"
        ]
    );
    let [first, _, _] = &said.findings[..] else {
        panic!("{} findings", said.findings.len());
    };
    assert_eq!(first.to_json()["onDisk"], "not-determined");
    let advice = first.advice.replace(&root, "<root>");
    assert!(
        advice.starts_with("whether anything meets \"generated/**\" is not known: no file that the project reads does, no import of it and no installed package, and the walk of the disk under <root> gave up after 1 entries (the largest first: "),
        "{advice}"
    );
    assert!(
        advice.ends_with("declare it: .expectMissing('generated/**')."),
        "{advice}"
    );
}

/// A dead ban is not why a rule examined nothing: both are told.
#[test]
fn a_dead_target_hides_no_rule_that_examined_nothing() {
    let dir = repository("nothing");
    let selects = json!([{ "name": "that", "args": [] }, { "name": "exportSymbolNamed", "args": ["no_such"] }]);
    let selects = selects.as_array().unwrap().clone();
    // The folder by itself makes the rule red, which says why it examined nothing. Beside what is in it, it does not (bug 1278).
    let rows = [json!(["src/old/**"]), json!(["src/infra", "src/infra/**"])];
    let told = rows.map(|globs| of_a_rule(&dir, selects.clone(), forbids(globs), None).findings);
    std::fs::remove_dir_all(&dir).unwrap();
    for findings in told {
        let kinds = findings.iter().map(|found| found.to_json()["kind"].clone());
        let kinds: Vec<Value> = kinds.collect();
        assert_eq!(kinds, ["dead-glob", "zero-subjects"]);
    }
}
