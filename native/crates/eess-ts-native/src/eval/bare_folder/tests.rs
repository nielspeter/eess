//! What is told of an import glob that is a folder's own path or a scope alone (bug 1207), and of which it
//! is not, over a project held in memory.
use serde_json::{Value, json};

use super::super::held::{Held, step};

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
    let files = files
        .iter()
        .map(|(path, text)| (path.replacen("/p", root, 1), *text));
    let held = Held {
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

/// The glob its one finding, about the rule itself, says to write.
#[track_caller]
fn told(found: &[(bool, String, String)], what: &str) -> String {
    let [(true, message, remedy)] = found else {
        panic!("one finding of the rule itself: {found:?}");
    };
    assert!(message.contains(&format!("names a {what}, and an import ")));
    assert!(message.contains(remedy) && message.contains("cannot be suppressed"));
    remedy.split('"').nth(1).unwrap().to_string()
}

#[test]
fn a_folder_s_own_path_and_a_scope_alone_say_what_to_write() {
    for (glob, way) in [
        ("src/infra", "src/infra/**"),
        ("src/infra/", "src/infra/**"),
        ("./src/infra", "./src/infra/**"),
        ("**/infra", "**/infra/**"),
        ("src/", "src/**"),
        ("src/*/\\(staff\\)", "src/*/\\\\(staff\\\\)/**"),
    ] {
        let found = each_module("notImportFrom", &json!([glob]));
        assert_eq!(told(&found, "folder"), way, "{glob}");
        assert_eq!(
            told(
                &each_module("onlyHaveTypeImportsFrom", &json!([glob])),
                "folder"
            ),
            way
        );
    }
    let allowed = each_module("onlyImportFrom", &json!(["!src/infra"]));
    assert_eq!(told(&allowed, "folder"), "!src/infra/**");
    for (glob, way) in [
        ("@acme", "@acme/**"),
        ("**/@acme/", "**/@acme/**"),
        ("@a*", "@a*/**"),
    ] {
        assert_eq!(
            told(&each_module("notImportFrom", &json!([glob])), "scope"),
            way
        );
    }
}

/// What no folder has the path of, or is written so that it names files, a package or a set of either.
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
        "src/gone",
        "**/gone",
        "src/{deep,infra/index.ts}",
        "**/lone",
        "src/deep/**",
        "src/*",
        "src/dee?",
        "src/[d]eep",
        "src/@(deep)",
        "src/deep/gone.ts",
        "/",
        "",
        "../src/deep",
        "!src/deep",
    ] {
        let found = each_module("notImportFrom", &json!(["**/zed", glob]));
        assert!(
            found.iter().all(|(_, m, _)| !m.contains("names a ")),
            "{glob}: {found:?}"
        );
    }
}

/// A predicate is asked where a glob that finds nothing leaves modules out of the rule.
#[test]
fn a_predicate_is_asked_where_it_would_select_less() {
    let one = |name: &str| json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": ["src/deep"] }] });
    let not = |of: &Value| json!({ "chain": [{ "name": "not", "from": "@nielspeter/eess-ts", "args": [of] }] });
    let either = |of: &[&Value]| json!({ "chain": [{ "name": "or", "from": "@nielspeter/eess-ts", "args": of }] });
    let (imports, does_not) = (one("importFrom"), one("notImportFrom"));
    for (predicate, asked) in [
        (imports.clone(), true),
        (not(&imports), false),
        (not(&not(&imports)), true),
        (does_not.clone(), false),
        (not(&does_not), true),
        (either(&[&does_not, &imports]), true),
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
        let said = found
            .iter()
            .any(|(own, m, _)| *own && m.contains("import predicate names a folder"));
        assert_eq!(said, asked, "{predicate}: {found:?}");
    }
}

/// Where `paths` or `baseUrl` give the folder a name, an import may be written that the glob finds, if that
/// name leads to a file: `src/infra` has an index, and `src/deep` has none.
#[test]
fn a_folder_that_an_import_can_name_is_not_told() {
    let options = json!({ "pathsBasePath": "/p", "baseUrl": "/p", "paths": {
        "@/*": ["./src/*"], "@only": ["./src/infra/index.ts"], "@gone": ["./src/gone.ts"],
    } });
    let base = json!({ "baseUrl": "/p" });
    let alias = json!({ "pathsBasePath": "/p", "paths": { "@/*": ["./src/*"] } });
    for (options, glob, told) in [
        (&options, "**/infra", false),
        (&options, "@only", false),
        (&options, "src/infra", false),
        (&options, "**/deep", true),
        (&options, "@gone", true),
        (&options, "@other", true),
        (&alias, "**/infra", false),
        (&alias, "**/deep", true),
        (&base, "src/infra", false),
        (&base, "src/deep", true),
    ] {
        let steps = vec![
            step("should", &json!([])),
            step("notImportFrom", &json!([glob])),
        ];
        let found = judged(options, steps);
        assert_eq!(!found.is_empty(), told, "{glob} by {options}: {found:?}");
    }
}

/// A rule whose other globs find what is in the folder is green for a right reason; one they find a part
/// of is not.
#[test]
fn a_glob_beside_one_that_finds_the_same_is_not_told() {
    for (condition, globs, told) in [
        ("notImportFrom", json!(["**/deep", "**/deep/**"]), false),
        ("notImportFrom", json!(["src/deep", "src/deep/*.ts"]), false),
        ("notImportFrom", json!(["**/app", "src/app/*"]), true),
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
        ("notImportFrom", json!(["**/@acme", "@acme/**"]), false),
        ("notImportFrom", json!(["**/@z*", "@zx/**"]), false),
        ("notImportFrom", json!(["@zed", "@acm/**"]), true),
        (
            "onlyImportFrom",
            json!(["**", "!**/deep", "!**/deep/**"]),
            false,
        ),
        (
            "onlyImportFrom",
            json!(["**", "**/deep/**", "!**/deep"]),
            true,
        ),
    ] {
        let found = each_module(condition, &globs);
        let said = found
            .iter()
            .any(|(own, message, _)| *own && message.contains("names a "));
        assert_eq!(said, told, "{globs}: {found:?}");
    }
    let twice = each_module(
        "notImportFrom",
        &json!(["src/deep", "src/infra", "src/deep"]),
    );
    assert_eq!(twice.len(), 2, "{twice:?}");
}

/// What is read of the disk: the one place that a glob with no wildcard names, and the packages that are
/// installed from the project's folder up to the repository's.
#[test]
fn the_disk_is_asked_for_one_place_and_for_the_names_of_packages() {
    let name = format!("eess-ts-1207-{}", std::process::id());
    let above = std::env::temp_dir().join(&name);
    let _ = std::fs::remove_dir_all(&above);
    let repo = above.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    for folder in [
        "../node_modules/none",
        ".git",
        "app/src",
        "app/tools/gen",
        "app/tools/(x)",
        "app/node_modules/near",
        "node_modules/kit",
        "node_modules/@acme/far",
        "node_modules/@a",
    ] {
        std::fs::create_dir_all(repo.join(folder)).unwrap();
    }
    std::fs::write(repo.join("app/tools/note"), "").unwrap();
    let root = repo.join("app").to_string_lossy().into_owned();
    let files = [
        ("/p/src/near/a.ts", "export const a = 1\n"),
        ("/p/src/far/a.ts", "export const a = 1\n"),
        ("/p/src/none/a.ts", "export const a = 1\n"),
    ];
    let beside_the_repository = format!("**/{name}");
    for (glob, told) in [
        (beside_the_repository.as_str(), None),
        ("tools/\\(x\\)", Some("tools/\\\\(x\\\\)/**")),
        ("tools/gen", Some("tools/gen/**")),
        ("./tools/gen/", Some("./tools/gen/**")),
        ("tools/gone", None),
        ("/", None),
        ("./", None),
        ("../node_modules", None),
        ("tools/note", None),
        ("**/gen", None),
        ("**/none", Some("**/none/**")),
        ("**/near", None),
        ("**/far", None),
        ("**/@a", Some("**/@a/**")),
        ("@acme", Some("@acme/**")),
    ] {
        let steps = vec![
            step("should", &json!([])),
            step("notImportFrom", &json!([glob])),
        ];
        let found = judged_at(&root, &files, &json!({}), steps);
        let way = found
            .first()
            .and_then(|(_, _, remedy)| remedy.split('"').nth(1));
        assert_eq!(way, told, "{glob}: {found:?}");
    }
    std::fs::remove_dir_all(&above).unwrap();
}
