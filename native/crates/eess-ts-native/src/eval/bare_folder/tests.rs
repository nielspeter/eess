//! What is told of an import glob that is a folder's own path or a scope alone (bug 1207), and of which it
//! is not, over a project held in memory.
use serde_json::{Value, json};

use super::super::held::{Held, step};
use super::{Asked, Silent, Thing};

const FILES: [(&str, &str); 6] = [
    (
        "/p/src/app/order.ts",
        "import { db } from '../infra/db.js'\nimport { k } from '@acme/kit'\nimport { l } from 'lib/lone'\nexport const order = [db, k, l]\n",
    ),
    ("/p/src/app/(staff)/rota.ts", "export const rota = 1\n"),
    ("/p/src/deep/db.ts", "export const db = 1\n"),
    ("/p/src/infra/db.ts", "export const db = 1\n"),
    ("/p/src/lone/a.ts", "export const a = 1\n"),
    ("/p/src/infra/index.ts", "export * from './db.js'\n"),
];

/// The messages of `modules(p)` with `steps`, each with whether it is about the rule itself.
fn judged(options: &Value, steps: Vec<Value>) -> Vec<(bool, String, String)> {
    judged_at("/p", &FILES, options, steps)
}

fn judged_at(
    root: &str,
    files: &[(&str, &str)],
    options: &Value,
    steps: Vec<Value>,
) -> Vec<(bool, String, String)> {
    judged_in(false, root, files, options, steps)
}

fn judged_in(
    on_disk: bool,
    root: &str,
    files: &[(&str, &str)],
    options: &Value,
    steps: Vec<Value>,
) -> Vec<(bool, String, String)> {
    let files = files
        .iter()
        .map(|(path, text)| (path.replacen("/p", root, 1), *text));
    let held = Held {
        on_disk,
        root,
        options,
        files: files.collect(),
    };
    let found = held.found(steps, Err);
    let text = |of: &Value| of.as_str().unwrap_or_default().to_string();
    found
        .iter()
        .map(|v| {
            let own = v["bypassFilters"] == true;
            (own, text(&v["message"]), text(&v["suggestion"]))
        })
        .collect()
}

/// `.should().<condition>(…globs)` over every module.
fn each_module(condition: &str, globs: &Value) -> Vec<(bool, String, String)> {
    let steps = vec![step("should", &json!([])), step(condition, globs)];
    judged(&json!({}), steps)
}

/// The glob its one finding, about the rule itself, says to write: none where it says that there is none.
#[track_caller]
fn told(found: &[(bool, String, String)], what: &str) -> Option<String> {
    let [(true, message, remedy)] = found else {
        panic!("one finding of the rule itself: {found:?}");
    };
    assert!(message.contains(&format!("names a {what}, and an import ")));
    assert!(message.contains(remedy) && message.contains("cannot be suppressed"));
    let way = remedy.strip_prefix("To name ")?.split_once(", write ")?.1;
    let end = way.find(" (as it is")?;
    Some(serde_json::from_str(&way[..end]).unwrap())
}

/// Whether anything is told of a glob of the rule.
fn said(found: &[(bool, String, String)]) -> bool {
    found
        .iter()
        .any(|(own, message, _)| *own && message.contains(" names a "))
}

/// The glob of the step that its one finding says to add, in the place of one that is to go.
fn added(found: &[(bool, String, String)], glob: &str) -> Option<String> {
    let remedy = &found.first()?.2;
    let way = remedy.strip_prefix(&format!(
        "Take \"{glob}\" out of the step, and add .andShould()"
    ))?;
    let way = way.strip_prefix(".notImportFrom(")?.strip_suffix(").")?;
    Some(serde_json::from_str(way).unwrap())
}

/// What is said where nothing that is tried finds the thing.
#[test]
fn a_step_with_nothing_to_write_says_so() {
    let all = ["**".to_string()];
    let types = true;
    let need = Thing::Needed { types };
    for passes in [Some(Thing::Import { types }), Some(need), None] {
        let step = Silent {
            all: &all,
            passes,
            beside: Vec::new(),
            of: "condition",
        };
        let (ways, things) = (["src/x/**".to_string()], ["src/x/a.ts".to_string()]);
        let asked = Asked {
            glob: "src/x",
            pattern: "src/x",
            is_half: false,
        };
        let said = step.remedy(&asked, &ways, "it", &things, |one, _| one == "**");
        let none = "It would find none with \"/**\" either.".to_string();
        assert_eq!(said, (None, none), "{passes:?}");
    }
}

/// Each form is told, and what it says to write finds the import that passed: a glob in the place of the one that is
/// there, or another step where with `/**` too it finds nothing.
#[test]
fn each_form_is_told_and_what_it_says_to_write_finds_the_import() {
    let all = |glob: &str| vec![glob.to_string()];
    let beside = |glob: &str| vec!["src/**/*".to_string(), glob.to_string()];
    for (condition, globs, what, way) in [
        (
            "notImportFrom",
            all("src/infra"),
            "folder",
            Some("src/infra/**"),
        ),
        (
            "notImportFrom",
            all("src/infra/"),
            "folder",
            Some("src/infra/**"),
        ),
        ("notImportFrom", all("src/"), "folder", Some("src/**")),
        (
            "notImportFrom",
            all("./src/infra"),
            "folder",
            Some("./src/infra/**"),
        ),
        (
            "notImportFrom",
            all("src/{infra,deep}"),
            "folder",
            Some("src/{infra,deep}/**"),
        ),
        (
            "notImportFrom",
            all("{src,lib}/infra"),
            "folder",
            Some("{src,lib}/infra/**"),
        ),
        (
            "notImportFrom",
            all("src/**/infra"),
            "folder",
            Some("src/**/infra/**"),
        ),
        (
            "onlyHaveTypeImportsFrom",
            all("src/infra"),
            "folder",
            Some("src/infra/**"),
        ),
        (
            "onlyImportFrom",
            all("!src/infra"),
            "folder",
            Some("!src/infra/**"),
        ),
        // A `!` beside another glob takes nothing out of what that one allows. One of `'src/**'` is told by the text (bug 1260).
        ("onlyImportFrom", beside("!src/infra"), "folder", None),
        // With `/**` it takes out the one folder and not the other.
        (
            "onlyImportFrom",
            vec!["src/infra/**".to_string(), "!src/{infra,deep}".to_string()],
            "folder",
            None,
        ),
        ("notImportFrom", all("@acme"), "scope", Some("@acme/**")),
        ("notImportFrom", all("@acme/"), "scope", Some("@acme/**")),
        (
            "onlyHaveTypeImportsFrom",
            all("@acme"),
            "scope",
            Some("@acme/**"),
        ),
        ("onlyImportFrom", all("!@acme"), "scope", Some("!@acme/**")),
        (
            "onlyImportFrom",
            beside("!@acme"),
            "scope",
            Some("!@acme/**"),
        ),
        (
            "onlyImportFrom",
            vec!["**/*".to_string(), "!@acme".to_string()],
            "scope",
            None,
        ),
    ] {
        let found = each_module(condition, &json!(globs));
        assert_eq!(told(&found, what).as_deref(), way, "{condition} {globs:?}");
        let glob = globs.last().unwrap();
        let written = way.map_or_else(|| format!("{glob}/**"), str::to_string);
        let mut read = globs.clone();
        *read.last_mut().unwrap() = written;
        let found = each_module(condition, &json!(read));
        let import = if what == "scope" {
            "@acme/kit"
        } else {
            "infra/db"
        };
        let bites = found.iter().any(|(own, m, _)| !own && m.contains(import));
        assert_eq!(bites, way.is_some(), "{condition} {read:?}: {found:?}");
        if way.is_none() {
            let added = added(&each_module(condition, &json!(globs)), glob).unwrap();
            let steps = vec![
                step("should", &json!([])),
                step(condition, &json!(globs[..globs.len() - 1])),
                step("andShould", &json!([])),
                step("notImportFrom", &json!([added])),
            ];
            let found = judged(&json!({}), steps);
            let bites = found.iter().any(|(own, m, _)| !own && m.contains(import));
            assert!(bites && !said(&found), "{added}: {found:?}");
        }
    }
}

/// What no folder has the path of, is a group, or names a file or a package; and a name anywhere, `**/infra`, which an
/// import may have.
#[test]
fn nothing_is_told_of_another_glob() {
    for glob in [
        "infra",
        "src",
        "zed",
        "@acme/zed",
        "@",
        "@/infra",
        "@(a|b)",
        "@a*",
        "**/@acme",
        "**/infra",
        "**/src/infra",
        "*/infra",
        "src/gone",
        "src/{gone,infra/index.ts}",
        "src/deep/**",
        "src/*",
        "src/dee?",
        "?rc/deep",
        "./?rc/deep",
        "src/[d]eep",
        "src/@(deep)",
        "src/deep/gone.ts",
        "/",
        "",
        "../src/deep",
        "!src/deep",
    ] {
        let found = each_module("notImportFrom", &json!(["zed", glob]));
        assert!(!said(&found), "{glob}: {found:?}");
    }
}

/// A predicate is asked where a glob that finds nothing leaves modules out of the rule.
#[test]
fn a_predicate_is_asked_where_it_would_select_less() {
    let one = |name: &str, glob: &str| json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": [glob] }] });
    let of = |name: &str, args: &[&Value]| json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": args }] });
    let (imports, does_not) = (
        one("importFrom", "src/deep"),
        one("notImportFrom", "src/deep"),
    );
    for (predicate, asked) in [
        (imports.clone(), true),
        (of("not", &[&imports]), false),
        (of("not", &[&of("not", &[&imports])]), true),
        (does_not.clone(), false),
        (of("not", &[&does_not]), true),
        (of("or", &[&does_not, &imports]), true),
        // The other half finds what is in the folder.
        (
            of("or", &[&imports, &one("importFrom", "src/deep/**")]),
            false,
        ),
    ] {
        let found = judged(
            &json!({}),
            vec![
                step("that", &json!([])),
                step("satisfy", &json!([predicate])),
                step("expectEmpty", &json!([])),
                step("should", &json!([])),
                step("notImportFrom", &json!(["zed"])),
            ],
        );
        let told = found
            .iter()
            .any(|(own, m, _)| *own && m.contains("import predicate names a folder"));
        assert_eq!(told, asked, "{predicate}: {found:?}");
    }
}

/// Where an import may be written as the glob is, the ban is live: by a key of `paths`, by the path from `baseUrl`
/// where that leads to a file (`src/infra` has an index, and `src/deep` has none), or as a module that is declared. Or one
/// is written so, and leads nowhere (`lib/six`).
#[test]
fn a_glob_that_an_import_can_be_written_as_is_not_told() {
    let paths = |key: &str| json!({ "pathsBasePath": "/p", "paths": { key: ["./src/*"] } });
    for (options, glob, told) in [
        (json!({ "baseUrl": "/p" }), "src/infra", false),
        (json!({ "baseUrl": "/p" }), "src/deep", true),
        // From there it is `infra`, which the glob does not find.
        (json!({ "baseUrl": "/p/src" }), "src/infra", true),
        (paths("@*"), "@acme", false),
        (paths("@acme"), "@acme", false),
        (paths("@acme/*"), "@acme", true),
        (paths("@/*"), "@acme", true),
        (paths("@/*"), "src/infra", true),
        (paths("*"), "src/infra", false),
        (paths("src/*"), "src/infra", false),
        (paths("src/*/x"), "src/infra", true),
        (paths("src/infra/*"), "src/infra", true),
        // Of two in braces the other is told: no import can be written as `src/infra`.
        (paths("src/deep"), "src/{deep,infra}", true),
        (paths("src/de*"), "src/{deep,infra}", true),
        (paths("src/*"), "src/{deep,infra}", false),
        (paths("lib/*"), "src/{deep,infra}", true),
        (json!({}), "@env", false),
        (json!({}), "@envs", true),
        (json!({}), "src/lone", false),
        (json!({}), "src/{lone,deep}", true),
        (json!({}), "src/{lone,gone}", false),
        (json!({}), "lib/one", false),
        (json!({}), "lib/two", true),
        (json!({}), "lib/six", false),
        (json!({}), "@odd", false),
    ] {
        let steps = vec![
            step("should", &json!([])),
            step("notImportFrom", &json!([glob])),
        ];
        let mut files = FILES.to_vec();
        files.push((
            "/p/src/env.d.ts",
            "declare module '@env' {\n  export const k: string\n}\ndeclare module \"src/lone\"\ndeclare module  'lib/on*'\ndeclare module '*.css'\n",
        ));
        files.push(("/p/lib/one/a.ts", "export const a = 1\n"));
        files.push(("/p/lib/two/a.ts", "export const a = 1\n"));
        files.push(("/p/lib/six/a.ts", "import 'lib/six'\nimport '@odd'\n"));
        let found = judged_at("/p", &files, &options, steps);
        assert_eq!(said(&found), told, "{glob} by {options}: {found:?}");
    }
}

/// In braces each glob is asked by itself, whatever the others name (bug 1225): it is named with its braces, and the
/// others are not.
#[test]
fn one_in_braces_is_told_with_its_braces() {
    for (glob, halves, not) in [
        ("@{a,b/c}", vec!["@a"], "\"@b/c\""),
        (
            "src/{deep,infra/index.ts}",
            vec!["src/deep"],
            "\"src/infra/index.ts\"",
        ),
        ("{zed,src/deep}", vec!["src/deep"], "\"zed\""),
    ] {
        let found = each_module("notImportFrom", &json!([glob]));
        assert_eq!(
            found.iter().filter(|(own, ..)| *own).count(),
            halves.len(),
            "{found:?}"
        );
        let about = |half: &str| format!("\"{half}\" (in the braces of \"{glob}\")");
        for half in halves {
            assert!(
                found.iter().any(|(_, m, _)| m.contains(&about(half))),
                "{half}: {found:?}"
            );
        }
        assert!(
            !found.iter().any(|(_, m, _)| m.contains(not)),
            "{not}: {found:?}"
        );
    }
}

/// The folder of a path that starts as one of Node's modules does, or a package.
#[test]
fn a_path_that_starts_as_a_module_of_node_is_not_told() {
    let files = [
        ("/p/events/a.ts", "export const a = 1\n"),
        ("/p/stream/web/a.ts", "export const a = 1\n"),
        ("/p/streams/web/a.ts", "export const a = 1\n"),
    ];
    for (glob, told) in [
        ("events/", false),
        ("stream/web", false),
        ("{stream,none}/web", false),
        ("{stream,streams}/web", true),
        ("streams/web", true),
    ] {
        let steps = vec![
            step("should", &json!([])),
            step("notImportFrom", &json!([glob])),
        ];
        let found = judged_at("/p", &files, &json!({}), steps);
        assert_eq!(said(&found), told, "{glob}: {found:?}");
    }
}

/// A rule whose other globs find what is in the folder is green for a right reason; one they find a part
/// of is not. They may be in another step of the kind.
#[test]
fn a_glob_beside_one_that_finds_the_same_is_not_told() {
    for (condition, globs, told) in [
        ("notImportFrom", json!(["src/deep", "src/deep/**"]), false),
        ("notImportFrom", json!(["src/deep", "**/deep/*.ts"]), false),
        ("notImportFrom", json!(["src/app", "src/app/*"]), true),
        // The folder's index alone may be meant, with what is behind it allowed.
        (
            "notImportFrom",
            json!(["src/infra", "src/infra/index.ts"]),
            false,
        ),
        ("notImportFrom", json!(["src/infra", "**/index.*"]), false),
        (
            "notImportFrom",
            json!(["src/infra", "src/infra/db.ts"]),
            true,
        ),
        (
            "notImportFrom",
            json!(["src/{infra,deep}", "src/infra/index.ts"]),
            true,
        ),
        (
            "notImportFrom",
            json!(["src/app", "src/app/order.ts"]),
            true,
        ),
        // It forbids each import from elsewhere, and none from there.
        ("notImportFrom", json!(["src/deep", "!src/deep/**"]), true),
        // Two folders have that path, and the other glob is for one of them.
        (
            "notImportFrom",
            json!(["src/{deep,infra}", "src/deep/**"]),
            true,
        ),
        (
            "notImportFrom",
            json!(["src/{deep,infra}", "src/deep/**", "**/infra/*"]),
            false,
        ),
        ("notImportFrom", json!(["@zed", "@zed/*"]), false),
        ("notImportFrom", json!(["@zed", "@acm/**"]), true),
        (
            "onlyImportFrom",
            json!(["**/*", "!src/deep", "!src/deep/**"]),
            false,
        ),
        (
            "onlyImportFrom",
            json!(["**/*", "src/d*/**", "!src/deep"]),
            true,
        ),
    ] {
        let found = each_module(condition, &globs);
        assert_eq!(said(&found), told, "{globs}: {found:?}");
    }
    let only_values = json!({ "ignoreTypeImports": true });
    let with = "notImportFromWithOptions";
    for (first, second, told) in [
        (
            ("notImportFrom", json!(["@zed"])),
            ("notImportFrom", json!(["@zed/**"])),
            false,
        ),
        (
            ("notImportFrom", json!(["src/deep"])),
            ("notImportFrom", json!(["src/deep/**"])),
            false,
        ),
        (
            ("onlyHaveTypeImportsFrom", json!(["@zed"])),
            ("notImportFrom", json!(["@zed/**"])),
            false,
        ),
        // The other step lets a type through, and this one was to let nothing.
        (
            ("notImportFrom", json!(["@zed"])),
            ("onlyHaveTypeImportsFrom", json!(["@zed/**"])),
            true,
        ),
        (
            ("notImportFrom", json!(["@zed"])),
            (with, json!([["@zed/**"], only_values])),
            true,
        ),
        (
            (with, json!([["@zed"], only_values])),
            (with, json!([["@zed/**"], only_values])),
            false,
        ),
        (
            ("notImportFrom", json!(["@zed"])),
            ("onlyImportFrom", json!(["@zed/**", "**"])),
            true,
        ),
    ] {
        for (one, other) in [(&first, &second), (&second, &first)] {
            let steps = vec![
                step("should", &json!([])),
                step(one.0, &one.1),
                step("andShould", &json!([])),
                step(other.0, &other.1),
            ];
            let found = judged(&json!({}), steps);
            assert_eq!(said(&found), told, "{one:?} and {other:?}: {found:?}");
        }
    }
    let twice = each_module(
        "notImportFrom",
        &json!(["src/deep", "src/infra", "src/deep"]),
    );
    assert_eq!(twice.len(), 2, "{twice:?}");
}

/// `layeredArchitecture()` makes a rule of each restricted package, which cannot know what the next one says.
#[test]
fn a_rule_of_the_preset_that_makes_one_for_each_package_is_not_told() {
    for (id, told) in [
        ("preset/layered/restricted-packages", false),
        ("no/acme", true),
    ] {
        let found = judged(
            &json!({}),
            vec![
                step("should", &json!([])),
                step("notImportFrom", &json!(["@acme"])),
                step("rule", &json!([{ "id": id }])),
            ],
        );
        assert_eq!(said(&found), told, "{id}: {found:?}");
    }
}

/// What is read of the disk: the one place that a glob with no wildcard names, and the packages that are
/// installed for a file of the project, beside it or above. For a project in memory the place is not asked for.
#[test]
fn the_disk_is_asked_for_one_place_and_for_the_names_of_packages() {
    let name = format!("eess-ts-1207-{}", std::process::id());
    let above = std::env::temp_dir().join(&name);
    let _ = std::fs::remove_dir_all(&above);
    let repo = above.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    for folder in [
        "../node_modules/above",
        ".git",
        "app/tools/gen",
        "app/tools/(x)",
        "app/near/main",
        "app/far/main",
        "app/none/main",
        "app/above/main",
        "app/asked/main",
        "app/tested/main",
        "app/its/main",
        "app/may/main",
        "app/one/main",
        "app/@asked/one/main",
        "app/scripts/main",
        "app/typed/main",
        "app/deeper/main",
        "app/@acme/far/main",
        "app/@acme/main",
        "app/@typed/one/main",
        "app/node_modules/near",
        "app/packages/api/node_modules/deeper",
        "node_modules/far",
        "node_modules/@acme/far",
        "node_modules/@types/typed",
        "node_modules/@types/typed__one",
    ] {
        std::fs::create_dir_all(repo.join(folder)).unwrap();
    }
    std::fs::write(repo.join("app/tools/note"), "").unwrap();
    // What a `package.json` asks for and no `node_modules` has; one that is not read asks for nothing.
    let asks = json!({
        "dependencies": { "asked": "1", "@asked/one": "1" },
        "devDependencies": { "tested": "1" },
        "peerDependencies": { "its": "1" },
        "optionalDependencies": { "may": "1" },
        "scripts": { "scripts": "x" }
    });
    std::fs::write(repo.join("app/package.json"), asks.to_string()).unwrap();
    std::fs::write(repo.join("package.json"), "{").unwrap();
    let root = repo.join("app").to_string_lossy().into_owned();
    let files = [("/p/packages/api/src/a.ts", "export const a = 1\n")];
    let slashes = "tools/./gen".replace('.', "");
    for (glob, told) in [
        ("tools/\\(x\\)", Some("tools/\\(x\\)/**")),
        ("tools/gen", Some("tools/gen/**")),
        ("./tools/gen/", Some("./tools/gen/**")),
        // With `/**` these find nothing, and the folder's own path does.
        ("/tools/gen", Some("tools/gen/**")),
        (slashes.as_str(), Some("tools/gen/**")),
        ("tools/./gen", Some("tools/gen/**")),
        ("tools/gen/.", Some("tools/gen/**")),
        ("tools/gone", None),
        ("/", None),
        ("./", None),
        ("../node_modules", None),
        ("tools/note", None),
        ("near/main", None),
        ("far/main", None),
        ("deeper/main", None),
        ("typed/main", None),
        ("@typed/one/main", None),
        ("@acme/far/main", None),
        ("@acme/main", Some("@acme/main/**")),
        ("above/main", None),
        ("asked/main", None),
        ("@asked/one/main", None),
        ("tested/main", None),
        ("its/main", None),
        ("may/main", None),
        ("one/main", Some("one/main/**")),
        ("scripts/main", Some("scripts/main/**")),
        ("none/main", Some("none/main/**")),
    ] {
        for on_disk in [true, false] {
            let steps = vec![
                step("should", &json!([])),
                step("notImportFrom", &json!([glob])),
            ];
            let found = judged_in(on_disk, &root, &files, &json!({}), steps);
            let way = found
                .first()
                .and_then(|(_, _, remedy)| remedy.split('"').nth(1));
            let way = way.map(|way| way.replace("\\\\", "\\"));
            assert_eq!(
                way.as_deref(),
                told.filter(|_| on_disk),
                "{glob}: {found:?}"
            );
        }
    }
    // The step it says to add is one that finds the folder, as the glob is.
    let steps = vec![
        step("should", &json!([])),
        step("onlyImportFrom", &json!(["**/*", "!/tools/gen"])),
    ];
    let found = judged_in(true, &root, &files, &json!({}), steps);
    let added = added(&found, "!/tools/gen");
    assert_eq!(added.as_deref(), Some("tools/gen/**"), "{found:?}");
    // And the step that is told by its text (bug 1260).
    for glob in ["!/tools/gen", "!tools//gen", "!tools/gen"] {
        let steps = vec![
            step("should", &json!([])),
            step("onlyImportFrom", &json!(["**", glob])),
        ];
        let found = judged_in(true, &root, &files, &json!({}), steps);
        let says =
            "Write two steps: .onlyImportFrom(\"**\").andShould().notImportFrom(\"tools/gen/**\").";
        assert_eq!(found[0].2, says, "{glob}");
    }
    std::fs::remove_dir_all(&above).unwrap();
}

/// Who imports `src/infra/db.ts`: a file of each of three folders.
const IMPORT: &str = "import { db } from '/p/src/infra/db.js'\nexport const it = db\n";
const IMPORTERS: [(&str, &str); 4] = [
    ("/p/src/infra/db.ts", "export const db = 1\n"),
    ("/p/src/app/order.ts", IMPORT),
    ("/p/src/old/way.ts", IMPORT),
    ("/p/tools/run.ts", IMPORT),
];

/// What `onlyBeImportedVia()` finds with each of `chain`, a step of its own.
fn via(chain: &[&[&str]]) -> Vec<(bool, String, String)> {
    let of = |globs: &&[&str]| step("onlyBeImportedVia", &json!(globs));
    let steps = std::iter::once(step("should", &json!([])));
    let steps = steps.chain(chain.iter().map(of)).collect();
    judged_at("/p", &IMPORTERS, &json!({}), steps)
}

/// Whether the rule finds an import by `file`, and is told nothing.
fn finds(found: &[(bool, String, String)], file: &str) -> bool {
    let by = format!("is imported by {file} ");
    found.iter().all(|(own, ..)| !own) && found.iter().any(|(_, said, _)| said.contains(&by))
}

/// A folder that may not import is told, and with what is to be written the importer that passed is found (bug 1224).
#[test]
fn a_folder_of_who_may_import_is_told_and_what_it_says_to_write_finds_the_importer() {
    let way = "src/old/way.ts";
    for (globs, glob, written, by) in [
        (&["!src/old"][..], "!src/old", "!src/old/**", way),
        (&["!src/old/"], "!src/old/", "!src/old/**", way),
        (&["!./src/old"], "!./src/old", "!src/old/**", way),
        (&["!/p/src/old"], "!/p/src/old", "!/p/src/old/**", way),
        // The path of a file is asked, and no text: so one name is a folder's, and one behind a star.
        (&["!tools"], "!tools", "!tools/**", "tools/run.ts"),
        (&["!**/old"], "!**/old", "!**/old/**", way),
        (&["!*/old"], "!*/old", "!src/old/**", way),
        (&["!src/{old,x}"], "!src/{old,x}", "!src/{old,x}/**", way),
        // The one lets in what the other keeps out, and what the other allows is not in the folder.
        (&["src/app/**", "!src/old"], "!src/old", "!src/old/**", way),
        (&["!src/old", "!src/old/**"], "!src/old", "!src/old/**", way),
    ] {
        let found = via(&[globs]);
        let [(true, message, remedy)] = found.as_slice() else {
            panic!("{globs:?}: {found:?}");
        };
        assert!(
            message.contains(" importer condition names a folder, and an importer is a file: ")
        );
        assert!(message.contains("and no file, so it lets every importer in."));
        let write = format!(
            "To name what is in it, write \"{written}\" (as it is written in a rule file's string)."
        );
        assert_eq!(*remedy, write, "{globs:?}");
        let chain: Vec<&str> = globs
            .iter()
            .map(|one| if *one == glob { written } else { one })
            .collect();
        assert!(finds(&via(&[&chain]), by), "{chain:?}");
    }
    // With `/**` too it lets in what the other one allows: that is a step of its own.
    for beside in ["**/*.ts", "!src/app/**"] {
        let found = via(&[&[beside, "!src/old"]]);
        let [(true, message, remedy)] = found.as_slice() else {
            panic!("{found:?}");
        };
        assert!(
            message.contains("either: an importer is allowed where any one"),
            "{message}"
        );
        assert_eq!(
            remedy,
            "Take \"!src/old\" out of the step, and add .andShould().onlyBeImportedVia(\"!src/old/**\")."
        );
        assert!(finds(&via(&[&[beside], &["!src/old/**"]]), way));
    }
}

/// Nothing is told of a glob that names files, or no folder that is there, or that finds each importer.
#[test]
fn nothing_is_told_of_another_glob_of_who_may_import() {
    for globs in [
        &["!src/old/**"][..],
        &["!src/old/*"],
        &["!src/old/way.ts"],
        &["!**/way.ts"],
        // Each names the files of a folder, and there may be none today.
        &["!src/*"],
        &["!src/o*"],
        &["!src/gone"],
        &["!src/../src/old"],
        &["!."],
        &["src/old"],
        &["**/old", "tools"],
    ] {
        assert!(!said(&via(&[globs])), "{globs:?}");
    }
}

/// A rule that has the same glob of what is imported and of who imports is told of both.
#[test]
fn one_glob_of_two_conditions_is_told_of_each() {
    let steps = vec![
        step("should", &json!([])),
        step("onlyImportFrom", &json!(["!src/old"])),
        step("onlyBeImportedVia", &json!(["!src/old"])),
    ];
    let found = judged_at("/p", &IMPORTERS, &json!({}), steps);
    let of: Vec<&str> = found
        .iter()
        .filter_map(|(_, said, _)| said.split(" names a ").next())
        .collect();
    assert_eq!(
        of,
        [
            "A glob of this rule's import condition",
            "A glob of this rule's importer condition"
        ]
    );
}

/// Of more folders than one: a glob that names each that the rule's own stars reach, and no name with a dot before it is
/// reached by one. Where there is none, none is given: one that names the first would say too little.
#[test]
fn a_glob_of_two_folders_of_who_may_import_is_told_of_both() {
    let of = |other: &str, glob: &str| {
        let files = IMPORTERS.into_iter().chain([(other, IMPORT)]);
        let files: Vec<(&str, &str)> = files.collect();
        let steps = vec![
            step("should", &json!([])),
            step("onlyBeImportedVia", &json!([glob])),
        ];
        let found = judged_at("/p", &files, &json!({}), steps);
        let [(true, message, remedy)] = found.as_slice() else {
            panic!("{found:?}");
        };
        (message.clone(), remedy.clone())
    };
    for (other, glob, shown, written) in [
        ("/p/lib/old/x.ts", "!**/old", "lib/old", "!**/old/**"),
        ("/p/.gen/old/x.ts", "!**/old", "src/old", "!**/old/**"),
        (
            "/p/.gen/made/x.ts",
            "!**/made",
            ".gen/made",
            "!.gen/made/**",
        ),
    ] {
        let (message, remedy) = of(other, glob);
        assert!(
            message.contains(&format!("matches the folder \"{shown}\",")),
            "{message}"
        );
        assert!(
            remedy.contains(&format!("write \"{written}\" ")),
            "{remedy}"
        );
    }
    let (message, remedy) = of("/p/lib/old/x.ts", "!*/old");
    assert!(
        message.contains("It would find none with \"/**\" either."),
        "{message}"
    );
    assert_eq!(remedy, "");
}

/// The one place on disk that a glob names is asked too: a folder that no file of the project lies in. Of the project's own
/// folder, and of one above it or by way of one, nothing is said.
#[test]
fn a_folder_of_who_may_import_that_is_on_disk_alone_is_told() {
    let above = std::env::temp_dir().join(format!("eess-ts-1224-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&above);
    let root = above.join("repo/app");
    for folder in ["../.git", "../other/old", "src/old", "scripts"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let root = root.canonicalize().unwrap().to_str().unwrap().to_string();
    let db = format!("import {{ db }} from '{root}/src/db.js'\nexport const it = db\n");
    let files = [
        ("/p/src/db.ts", "export const db = 1\n"),
        ("/p/src/order.ts", db.as_str()),
    ];
    for (name, _) in &files {
        std::fs::write(name.replacen("/p", &root, 1), "").unwrap();
    }
    let of = |glob: &str| {
        let steps = vec![
            step("should", &json!([])),
            step("onlyBeImportedVia", &json!([glob])),
        ];
        judged_in(true, &root, &files, &json!({}), steps)
    };
    for (glob, written) in [("!scripts", "!scripts/**"), ("!src/old", "!src/old/**")] {
        assert!(
            of(glob)[0].2.contains(&format!("write \"{written}\" ")),
            "{glob}"
        );
    }
    for glob in ["!.", "!./", "!/", "!..", "!../other/old", "!src/../src/old"] {
        let found = of(glob);
        assert!(found.is_empty(), "{glob}: {found:?}");
    }
    std::fs::remove_dir_all(&above).unwrap();
}

/// `src/app/a.ts` imports `src/infra/db.ts` and nothing else, and has no default export.
fn of_one_import(steps: Vec<Value>) -> Vec<(bool, String, String)> {
    let files = [
        ("/p/src/app/a.ts", "import '../infra/db.js'\n"),
        ("/p/src/infra/db.ts", "export default 1\n"),
    ];
    judged_at("/p", &files, &json!({}), steps)
}

/// A `dependOn()` of it, or a selection by `notImportFrom()` that it is in where it passes no glob.
fn passed(word: &str, globs: &Value) -> Vec<(bool, String, String)> {
    let (that, should) = (step("that", &json!([])), step("should", &json!([])));
    of_one_import(if word == "dependOn" {
        let only = step("resideInFile", &json!(["src/app/a.ts"]));
        vec![that, only, should, step(word, globs)]
    } else {
        let end = step("haveDefaultExport", &json!([]));
        vec![that, step(word, globs), should, end]
    })
}

/// A folder's own path is met by any import where it has a `!`, in two more words, and what is said is of the word (bug 1282).
#[test]
fn a_folder_that_any_import_passes_is_told_in_the_words_that_it_passes() {
    for (word, so) in [
        ("dependOn", "any import meets it"),
        ("notImportFrom", "any import leaves its module out"),
    ] {
        for (glob, says, writes, finds) in [
            ("!src/infra", "and no file, so ", "!src/infra/**", 1),
            ("!src/infra/", "and no file, so ", "!src/infra/**", 1),
            (
                "!@acme",
                "no import is written \"!@acme\", so ",
                "!@acme/**",
                0,
            ),
        ] {
            let what = if glob == "!@acme" { "scope" } else { "folder" };
            let found = passed(word, &json!([glob]));
            assert_eq!(told(&found, what).as_deref(), Some(writes), "{word} {glob}");
            assert!(
                found[0].1.contains(&format!("{says}{so}. ")),
                "{}",
                found[0].1
            );
            let after = passed(word, &json!([writes]));
            assert_eq!(after.len(), finds, "{word} {writes}");
            assert!(!said(&after));
        }
        // Without a `!` nothing passes by it, and a `!` with its stars is as it was.
        assert!(!said(&passed(word, &json!(["src/infra"]))), "{word}");
    }
}

/// Where another glob matches what is in the folder a `!` takes nothing out, with stars or without. What is to be written then is
/// what is said of one with its stars (bug 1223), for all that the author has.
#[test]
fn a_folder_that_another_glob_matches_is_told_with_what_to_write_in_its_place() {
    let globs = json!(["!zod", "src/i*/**", "!src/infra"]);
    let typed = json!([globs, { "ignoreTypeImports": true }]);
    let why = "Its \"!\" takes nothing out with \"/**\" either: another glob matches what it names, and any one is enough. Write ";
    for (word, globs, writes) in [
        (
            "dependOn",
            &globs,
            r#"Write two steps: .satisfy(dependOn("src/i*/**")).andShould().notImportFrom("zod", "src/infra/**"). They also find "#,
        ),
        (
            "dependOn",
            &typed,
            r#"Write two steps: .satisfy(dependOn(["src/i*/**"], { ignoreTypeImports: true })).andShould().notImportFromWithOptions(["zod", "src/infra/**"], { ignoreTypeImports: true }). They also find "#,
        ),
        (
            "notImportFrom",
            &globs,
            r#"Write .satisfy(or(predicateNotImportFrom("src/i*/**"), importFrom("zod", "src/infra/**"))) in its place. It also selects "#,
        ),
        (
            "notImportFromWithOptions",
            &typed,
            r#"Write .satisfy(or(predicateNotImportFrom(["src/i*/**"], { ignoreTypeImports: true }), importFrom(["zod", "src/infra/**"], { ignoreTypeImports: true }))) in its place. It also selects "#,
        ),
    ] {
        let found = passed(word, globs);
        let [(true, message, remedy)] = found.as_slice() else {
            panic!("{word}: {found:?}");
        };
        assert!(remedy.starts_with(writes), "{remedy}");
        assert!(
            message.contains(why) && message.contains(remedy),
            "{message}"
        );
    }
}

/// One in the braces of a `!` takes nothing out, and the others may: that is what is said of it, and what is to be written is
/// for it alone (bug 1225).
#[test]
fn one_in_the_braces_of_a_negated_glob_is_told_by_itself() {
    let written = |found: &[(bool, String, String)], half: &str, whole: &str, so: &str| {
        let [(true, message, remedy)] = found else {
            panic!("{whole}: {found:?}");
        };
        let of = format!("\"{half}\" (in the braces of \"{whole}\") ");
        assert!(message.contains(&of) && message.contains(so), "{message}");
        remedy.clone()
    };
    let in_place = |way: &str, half: &str| {
        format!(
            "To name what is in it, write \"{way}\", in the place of \"{half}\" in the braces (as it is written in a rule file's string)."
        )
    };
    let whole = "!{src/old,src/x/*}";
    let so = "and no file, so it keeps no importer out.";
    let remedy = written(&via(&[&[whole]]), "src/old", whole, so);
    assert_eq!(remedy, in_place("src/old/**", "src/old"));
    assert!(finds(&via(&[&["!{src/old/**,src/x/*}"]]), "src/old/way.ts"));
    // Beside a glob that lets the folder in, the step is one of its own.
    let remedy = written(&via(&[&["**/*.ts", whole]]), "src/old", whole, so);
    assert_eq!(
        remedy,
        "Take \"src/old\" out of the braces of \"!{src/old,src/x/*}\", and add .andShould().onlyBeImportedVia(\"!src/old/**\")."
    );
    let whole = "!{src/infra,zod/*}";
    let so = "and no file, so it takes nothing out.";
    for (word, writes) in [
        (
            "dependOn",
            ".andShould().notImportFrom(\"src/infra/**\", \"zod/*\")",
        ),
        ("notImportFrom", "importFrom(\"src/infra/**\", \"zod/*\")"),
    ] {
        let remedy = written(&passed(word, &json!([whole])), "src/infra", whole, so);
        let way = in_place("src/infra/**", "src/infra") + " If a package is meant, write its name.";
        assert_eq!(remedy, way, "{word}");
        let after = passed(word, &json!(["!{src/infra/**,zod/*}"]));
        assert!(after.len() == 1 && !said(&after), "{word}: {after:?}");
        let found = passed(word, &json!(["src/i*/**", whole]));
        assert!(
            written(&found, "src/infra", whole, so).contains(writes),
            "{found:?}"
        );
    }
}

/// One glob in three words is told of each, and twice in one word it is told once.
#[test]
fn a_folder_is_told_once_for_each_word() {
    let globs = json!(["!src/infra"]);
    let typed = json!([globs, { "ignoreTypeImports": true }]);
    let found = of_one_import(vec![
        step("that", &json!([])),
        step("notImportFrom", &globs),
        step("should", &json!([])),
        step("dependOn", &globs),
        step("andShould", &json!([])),
        step("dependOn", &typed),
        step("andShould", &json!([])),
        step("onlyImportFrom", &globs),
        step("andShould", &json!([])),
        step("onlyImportFromWithOptions", &typed),
    ]);
    let says = [
        "import predicate names a folder",
        "any import meets it",
        "it finds no import of what is in it",
    ];
    assert_eq!(found.len(), says.len(), "{found:?}");
    for ((_, message, _), says) in found.iter().zip(says) {
        assert!(message.contains(says), "{message}");
    }
}
