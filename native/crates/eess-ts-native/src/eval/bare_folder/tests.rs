//! What is told of an import glob that is a folder's own path or a scope alone (bug 1207), of a `!…` beside another glob of
//! `onlyImportFrom()` (bug 1260), and of which it is not, over a project held in memory.
use serde_json::{Value, json};

use super::super::held::{Held, step};
use super::Silent;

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

/// What is said where nothing that is tried finds the thing.
#[test]
fn a_step_with_nothing_to_write_says_so() {
    let step = Silent::finding(["src/x"].into_iter(), Vec::new(), "condition");
    let (ways, things) = (["src/x/**".to_string()], ["src/x/a.ts".to_string()]);
    let said = step.remedy(&ways, "it", &things, |one, _| one == "**");
    let none = "It would find none with \"/**\" either.".to_string();
    assert_eq!(said, (None, none));
}

/// What its one finding says to write, where that is of a `!…` that keeps nothing out.
fn steps_for(found: &[(bool, String, String)]) -> Option<&str> {
    let [(true, message, remedy)] = found else {
        return None;
    };
    assert!(message.contains(remedy) && message.contains("cannot be suppressed"));
    let told = message.contains("condition takes nothing out: an import is allowed where any one");
    told.then_some(remedy)
}

/// The imports that are found, by name.
fn imports_of(found: &[(bool, String, String)]) -> Vec<&str> {
    let of = |message: &str| {
        let mut every = ["infra/db", "@acme/kit", "lib/lone"].into_iter();
        every.find(|name| message.contains(name))
    };
    let named = found.iter().filter(|(own, ..)| !own);
    named.filter_map(|(_, message, _)| of(message)).collect()
}

/// `!…` beside another glob of `onlyImportFrom()` allows what it does not name, and the other allows what it does. The steps that the
/// finding says to write are right, and find what passed.
#[test]
fn a_negated_glob_beside_another_is_told_and_the_steps_it_says_to_write_are_right() {
    let list = |globs: &[&str]| {
        let globs: Vec<String> = globs.iter().map(|glob| format!("\"{glob}\"")).collect();
        globs.join(", ")
    };
    let folder: &[&str] = &["src/infra/**"];
    for (globs, only, not) in [
        (&["src/**", "!src/infra/**"][..], &["src/**"][..], folder),
        (
            &["!src/infra/**", "src/**", "@acme/*"],
            &["src/**", "@acme/*"],
            folder,
        ),
        (&["**", "!src/infra/**"], &["**"], folder),
        (&["!!src/**", "!!!src/infra/**"], &["!!src/**"], folder),
        // The names that a step that forbids is to have (bug 1207).
        (&["src/**", "!src/infra"], &["src/**"], folder),
        (&["src/**", "!@acme"], &["src/**"], &["@acme/**"]),
        // A glob with no part in what the `!…` names: all else is allowed with it.
        (&["@acme/kit", "!src/infra/**"], &["@acme/kit"], folder),
        // One is an exception, and one is not.
        (
            &["!src/infra/**", "src/infra/index.ts", "src/app/**"],
            &["src/infra/index.ts", "src/app/**"],
            folder,
        ),
        // The whole of what it names is no exception.
        (
            &["!src/infra/**", "src/infra/**"],
            &["src/infra/**"],
            folder,
        ),
        (
            &["!src/infra/**", "src/infra/**/*"],
            &["src/infra/**/*"],
            folder,
        ),
        (
            &["!src/infra/**", "/p/src/infra/**"],
            &["/p/src/infra/**"],
            folder,
        ),
        // Two of them: each allows what the other names. Said once.
        (
            &["!src/infra/**", "!@acme/**", "!src/infra/**"],
            &[],
            &["src/infra/**", "@acme/**"],
        ),
        (
            &["!src/infra/**", "!src/infra/index.ts"],
            &[],
            &["src/infra/**", "src/infra/index.ts"],
        ),
        (
            &["src/**", "!src/infra", "!src/app/**"],
            &["src/**"],
            &["src/infra/**", "src/app/**"],
        ),
    ] {
        let found = each_module("onlyImportFrom", &json!(globs));
        let forbid = format!(".notImportFrom({})", list(not));
        let says = if only.is_empty() {
            format!("Write {forbid} in the place of the step.")
        } else {
            format!(
                "Write two steps: .onlyImportFrom({}).andShould(){forbid}.",
                list(only)
            )
        };
        assert_eq!(
            steps_for(&found),
            Some(says.as_str()),
            "{globs:?}: {found:?}"
        );
        let mut steps = vec![step("should", &json!([]))];
        if !only.is_empty() {
            steps.extend([
                step("onlyImportFrom", &json!(only)),
                step("andShould", &json!([])),
            ]);
        }
        steps.push(step("notImportFrom", &json!(not)));
        let found = judged(&json!({}), steps);
        let passed = if not == ["@acme/**"] {
            "@acme/kit"
        } else {
            "infra/db"
        };
        assert!(imports_of(&found).contains(&passed), "{globs:?}: {found:?}");
        assert!(found.iter().all(|(own, ..)| !own), "{globs:?}: {found:?}");
    }
}

/// The step's own option is in both of the steps to write, and a preset's globs are not in a step that its user wrote.
#[test]
fn what_it_says_to_write_is_of_the_step_as_it_is_written() {
    let only = json!({ "ignoreTypeImports": true });
    let with = |globs: Value| step("onlyImportFromWithOptions", &json!([globs, only]));
    let should = || step("should", &json!([]));
    let found = judged(
        &json!({}),
        vec![should(), with(json!(["src/**", "!src/infra"]))],
    );
    let says = "Write two steps: .onlyImportFromWithOptions([\"src/**\"], { ignoreTypeImports: true }).andShould().notImportFromWithOptions([\"src/infra/**\"], { ignoreTypeImports: true }).";
    assert_eq!(steps_for(&found), Some(says), "{found:?}");
    let of = |id: &str| {
        let steps = vec![
            should(),
            step("onlyImportFrom", &json!(["src/**", "!src/infra"])),
            step("rule", &json!([{ "id": id }])),
        ];
        steps_for(&judged(&json!({}), steps)).unwrap().to_string()
    };
    let says = "Take each glob with a \"!\" out of the preset's options, and write a rule beside it of the same modules, with .notImportFrom(\"src/infra/**\").";
    assert_eq!(of("preset/layered/innermost-isolation"), says);
    assert!(of("app/no-infra").starts_with("Write two steps: .onlyImportFrom("));
}

/// A `!…` alone, twice, or beside a part of what it names, is right as it is: it finds what it is for.
#[test]
fn a_negated_glob_that_keeps_something_out_is_not_told() {
    for (globs, found_in_app) in [
        (json!(["!src/infra/**"]), true),
        (json!(["!src/infra/**", "!src/infra/**"]), true),
        (json!(["!src/infra/**", "src/infra/index.ts"]), true),
        (
            json!(["!src/infra/**", "src/infra/index.ts", "src/infra/sql/**"]),
            true,
        ),
        // What is directly in the folder, and nothing deeper.
        (json!(["!src/infra/**", "src/infra/*"]), false),
        // What is one folder deeper, and nothing else.
        (json!(["!src/infra/**", "src/infra/*/*"]), true),
        (json!(["!src/infra/**", "!!src/infra/db.ts"]), false),
        // A path from the disk's root, as `strictBoundaries()` writes a boundary's.
        (json!(["!src/infra/**", "/p/src/infra/index.ts"]), true),
        (json!(["!/p/src/infra/**", "src/infra/db.ts"]), false),
        (json!(["!**/infra/**", "src/infra/d*.ts"]), false),
        (json!(["!**", "src/**"]), false),
    ] {
        let found = each_module("onlyImportFrom", &globs);
        assert!(found.iter().all(|(own, ..)| !own), "{globs}: {found:?}");
        assert_eq!(
            imports_of(&found).contains(&"infra/db"),
            found_in_app,
            "{globs}: {found:?}"
        );
    }
    let found = each_module("onlyImportFrom", &json!(["!@acme/**", "@acme/kit"]));
    assert!(found.is_empty(), "{found:?}");
    // The folder's own path is told as it is alone, and what to write has the exception beside it.
    let found = each_module(
        "onlyImportFrom",
        &json!(["!src/infra", "src/infra/index.ts"]),
    );
    assert_eq!(told(&found, "folder").as_deref(), Some("!src/infra/**"));
    // Two steps are two rules of an import.
    let steps = vec![
        step("should", &json!([])),
        step("onlyImportFrom", &json!(["!src/infra/**"])),
        step("andShould", &json!([])),
        step("onlyImportFrom", &json!(["src/**", "@acme/*", "lib/*"])),
    ];
    let found = judged(&json!({}), steps);
    assert_eq!(imports_of(&found), ["infra/db", "infra/db"], "{found:?}");
}

/// Each form is told, and what it says to write finds the import that passed: a glob in the place of the one that is there.
#[test]
fn each_form_is_told_and_what_it_says_to_write_finds_the_import() {
    for (condition, glob, what, way) in [
        ("notImportFrom", "src/infra", "folder", "src/infra/**"),
        ("notImportFrom", "src/infra/", "folder", "src/infra/**"),
        ("notImportFrom", "src/", "folder", "src/**"),
        ("notImportFrom", "./src/infra", "folder", "./src/infra/**"),
        (
            "notImportFrom",
            "src/{infra,deep}",
            "folder",
            "src/{infra,deep}/**",
        ),
        (
            "notImportFrom",
            "{src,lib}/infra",
            "folder",
            "{src,lib}/infra/**",
        ),
        ("notImportFrom", "src/**/infra", "folder", "src/**/infra/**"),
        (
            "onlyHaveTypeImportsFrom",
            "src/infra",
            "folder",
            "src/infra/**",
        ),
        ("onlyImportFrom", "!src/infra", "folder", "!src/infra/**"),
        ("notImportFrom", "@acme", "scope", "@acme/**"),
        ("notImportFrom", "@acme/", "scope", "@acme/**"),
        ("onlyHaveTypeImportsFrom", "@acme", "scope", "@acme/**"),
        ("onlyImportFrom", "!@acme", "scope", "!@acme/**"),
    ] {
        let found = each_module(condition, &json!([glob]));
        assert_eq!(
            told(&found, what).as_deref(),
            Some(way),
            "{condition} {glob}"
        );
        let found = each_module(condition, &json!([way]));
        let import = if what == "scope" {
            "@acme/kit"
        } else {
            "infra/db"
        };
        let bites = found.iter().any(|(own, m, _)| !own && m.contains(import));
        assert!(bites, "{condition} {way}: {found:?}");
    }
}

/// What no folder has the path of, is a set, or names a file or a package; and a name anywhere, `**/infra`, which an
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
        "@{a,b}",
        "@a*",
        "**/@acme",
        "**/infra",
        "**/src/infra",
        "*/infra",
        "src/gone",
        "src/{deep,infra/index.ts}",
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
        (paths("src/deep"), "src/{deep,infra}", false),
        (paths("src/de*"), "src/{deep,infra}", false),
        (paths("lib/*"), "src/{deep,infra}", true),
        (json!({}), "@env", false),
        (json!({}), "@envs", true),
        (json!({}), "src/lone", false),
        (json!({}), "src/{lone,deep}", false),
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
        ("{stream,streams}/web", false),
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
        step("onlyImportFrom", &json!(["**", "!/tools/gen"])),
    ];
    let found = judged_in(true, &root, &files, &json!({}), steps);
    let says =
        "Write two steps: .onlyImportFrom(\"**\").andShould().notImportFrom(\"tools/gen/**\").";
    assert_eq!(steps_for(&found), Some(says), "{found:?}");
    std::fs::remove_dir_all(&above).unwrap();
}
