//! The facts cases (plan 0686, tasks 12 to 19): Python modules and the facts CPython 3.12, 3.13,
//! 3.14 and 3.15 give them (`conformance/cases/py-facts/<set>/cases.json`, recorded by
//! `conformance/record/py/facts.py` from `ast`, `symtable`, `tokenize` and the compiled code),
//! replayed through `facts` for each version, each on a thread of 512 KiB. The lists (imports,
//! definitions, type aliases, variables, calls, references, `except` handlers, changes of
//! `__all__`, comments) are compared fact for fact, in order, and the scopes whole; a case that
//! differs fails unless `known-differences.json` names it, with its cause.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use eess_py_native::{Parse, PyVersion, facts, text};
use serde_json::{Value, json};

/// The known list (finding 0014) and decided answers, shared with the other crates' case runners.
#[path = "../../../conformance/replay/known.rs"]
#[expect(
    dead_code,
    reason = "shared with the other runners; this one has no decided answers"
)]
mod known;

mod common;
use common::{Kind, STACK, json_file, place, version};

const FACTS: Kind = Kind {
    folder: "py-facts",
    recorder: "record/py/facts.py",
};

/// The sets the tests below replay.
const SETS: [&str; 1] = ["facts"];

/// The lists, as CPython's recorder names them.
const LISTS: [&str; 13] = [
    "imports",
    "defs",
    "type_aliases",
    "variables",
    "calls",
    "references",
    "handlers",
    "all",
    "lazy_modules",
    "aliases",
    "imported",
    "values",
    "comments",
];

/// The facts of `source`, read on a thread of [`STACK`], as compared: the lists and the scopes, the
/// syntax error it has in their place, by its words and place, or why there are neither.
fn facts_on_small_stack(source: Vec<u8>, version: PyVersion) -> Value {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            match text(&source, version).map(|source| (source, facts(source, version))) {
                Ok((source, Ok(facts))) => facts.recorded(source).unwrap(),
                Ok((source, Err(Parse::SyntaxError { message, offset }))) => {
                    let (line, column) = place(source, offset);
                    json!({ "message": message, "lineno": line, "offset": column })
                }
                Ok((_, Err(answer))) | Err(answer) => {
                    json!({ "not read": format!("{answer:?}") })
                }
            }
        })
        .unwrap()
        .join()
        .unwrap()
}

/// Where native's facts first differ from CPython's: the list and the fact.
fn first_difference(want: &Value, got: &Value) -> String {
    if want["message"].is_string() {
        return format!("CPython's syntax error {want}, native {got}");
    }
    for list in LISTS {
        let (Some(want), Some(got)) = (want[list].as_array(), got[list].as_array()) else {
            return format!("{list}: native {}", got.get(list).unwrap_or(got));
        };
        if let Some((at, (w, g))) = want.iter().zip(got).enumerate().find(|(_, (w, g))| w != g) {
            return format!("{list}[{at}]: CPython {w}, native {g}");
        }
        if want.len() != got.len() {
            return format!("{list}: CPython {} facts, native {}", want.len(), got.len());
        }
    }
    scope_difference(&want["scopes"], &got["scopes"], "scopes")
        .unwrap_or_else(|| "the lists agree, and the answer has more".to_owned())
}

/// Where two scope trees first differ: the scope, by its path, and the symbol or child.
fn scope_difference(want: &Value, got: &Value, at: &str) -> Option<String> {
    let path = format!("{at}/{}", want["name"].as_str().unwrap_or("?"));
    for field in ["kind", "name", "line"] {
        if want[field] != got[field] {
            return Some(format!(
                "{path}: {field} CPython {}, native {}",
                want[field], got[field]
            ));
        }
    }
    if want["symbols"] != got["symbols"] {
        let names = |scope: &Value| -> Vec<Value> {
            scope["symbols"].as_array().cloned().unwrap_or_default()
        };
        let (w, g) = (names(want), names(got));
        let only_cpython: Vec<&Value> = w.iter().filter(|s| !g.contains(s)).collect();
        let only_native: Vec<&Value> = g.iter().filter(|s| !w.contains(s)).collect();
        return Some(format!(
            "{path}: symbols CPython {only_cpython:?}, native {only_native:?}"
        ));
    }
    let empty = Vec::new();
    let (w, g) = (
        want["children"].as_array().unwrap_or(&empty),
        got["children"].as_array().unwrap_or(&empty),
    );
    for (w, g) in w.iter().zip(g) {
        if let Some(difference) = scope_difference(w, g, &path) {
            return Some(difference);
        }
    }
    (w.len() != g.len()).then(|| format!("{path}: {} scopes in it, native {}", w.len(), g.len()))
}

/// Replays the set `name`; a set with no `known-differences.json` lists none.
fn replay(name: &str) {
    let dir = FACTS.set(name);
    let doc = json_file(&dir.join("cases.json"));
    FACTS.check_the_set_is_whole(name, &dir, &doc);
    check_the_set_reaches_each_kind(name, &doc);
    check_each_version_reaches_each_resolution(name, &doc);
    let list = dir.join("known-differences.json");
    let known_list = if list.exists() {
        json_file(&list)
    } else {
        json!({ "cases": {} })
    };
    let listed = known_list["cases"].as_object().unwrap();
    let mut known = known::KnownUse::new(
        &format!("cases/py-facts/{name}/known-differences.json"),
        listed.keys().cloned(),
        &dir,
        &["cases"],
    );
    let (mut failures, mut compared, mut facts, mut symbols) = (Vec::new(), 0, 0, 0);
    for case in doc["cases"].as_array().unwrap() {
        let file = case["file"].as_str().unwrap();
        let source = FACTS.input(&dir, case);
        for (name, want) in case["answers"].as_object().unwrap() {
            let mut got = facts_on_small_stack(source.clone(), version(name));
            let want = &if want["error"].is_string() {
                // The error's class is no part of eess-py's answer.
                json!({ "message": want["message"], "lineno": want["lineno"], "offset": want["offset"] })
            } else {
                without_removed(want, &mut got)
            };
            let key = format!("{file} · {name}");
            let differs = *want != got;
            known.saw(&key, Ok(differs), &|| got.clone());
            if differs && !listed.contains_key(&key) {
                failures.push(format!("  {key}: {}", first_difference(want, &got)));
            }
            compared += 1;
            facts += LISTS
                .iter()
                .map(|list| want[list].as_array().map_or(0, Vec::len))
                .sum::<usize>();
            symbols += scope_symbols(&want["scopes"]);
        }
    }
    eprintln!(
        "py-facts/{name}: {compared} comparisons of {facts} facts and {symbols} scope symbols"
    );
    assert!(
        failures.is_empty(),
        "{} of {compared} differ from CPython:\n{}",
        failures.len(),
        failures.join("\n")
    );
    known.check(true);
}

/// CPython's answer without its lists of what it leaves no answer for, and `got` with CPython's
/// answer there, so it is not compared: the lookup of a name in code the compiler removed (after a
/// `return`, under `if False:`), as eess-py-native does not model what the compiler removes (spike
/// 0693; its binding is compared); and whether a comment is `type: ignore` on a line whose type
/// comment CPython cannot read (`type_ignores_unknown`: those lines, or `true` for all).
fn without_removed(want: &Value, got: &mut Value) -> Value {
    let mut want = want.clone();
    let removed = want
        .as_object_mut()
        .and_then(|answer| answer.remove("removed"))
        .unwrap_or_default();
    let places = removed.as_array().map_or(&[][..], Vec::as_slice);
    for list in ["calls", "references"] {
        let theirs = want[list].as_array().map_or(&[][..], Vec::as_slice);
        let mine = got[list]
            .as_array_mut()
            .map_or(&mut [][..], Vec::as_mut_slice);
        for (mine, theirs) in mine.iter_mut().zip(theirs) {
            if places.contains(&json!([theirs["line"], theirs["col"]])) {
                mine["lookup"] = theirs["lookup"].clone();
            }
        }
    }
    let unknown = want
        .as_object_mut()
        .and_then(|answer| answer.remove("type_ignores_unknown"));
    if let Some(unknown) = unknown
        && let Some(comments) = got["comments"].as_array_mut()
    {
        comments.retain(|comment| {
            comment["kind"] != "type_ignore"
                || unknown
                    .as_array()
                    .is_some_and(|lines| !lines.contains(&comment["line"]))
        });
    }
    want
}

/// A test of a call or a reference, the scope it is in, and that scope's flags for its first name.
type Within<'a> = dyn Fn(&Value, &Value, &[Value]) -> bool + 'a;

/// The symbols of a scope and of the scopes in it.
fn scope_symbols(scope: &Value) -> usize {
    scope["symbols"].as_array().map_or(0, Vec::len)
        + scope["children"]
            .as_array()
            .map_or(0, |children| children.iter().map(scope_symbols).sum())
}

/// The scopes of `scope` and in it, depth first.
fn all_scopes(scope: &Value) -> Vec<&Value> {
    let mut out = vec![scope];
    for child in scope["children"].as_array().map_or(&[][..], Vec::as_slice) {
        out.extend(all_scopes(child));
    }
    out
}

/// What each version's recorded answers must reach, version by version, so a kind one version
/// alone reaches never counts for another (task 19, spike 0693): each lookup of a call's or a
/// reference's first name, each outcome of a resolution on a reference and on a call, each flag of
/// a scope's symbol, a name passed through, and each kind of scope, a lambda's and a generator
/// expression's by the version's names.
fn check_each_version_reaches_each_resolution(name: &str, doc: &Value) {
    let mut missing = Vec::new();
    for version in ["3.12", "3.13", "3.14", "3.15"] {
        let answers: Vec<&Value> = doc["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|case| case["answers"].get(version))
            .collect();
        let list = |list: &str| -> Vec<&Value> {
            answers
                .iter()
                .flat_map(|answer| answer[list].as_array().map_or(&[][..], Vec::as_slice))
                .collect()
        };
        let (calls, references) = (list("calls"), list("references"));
        let named: Vec<&Value> = calls.iter().chain(&references).copied().collect();
        let imported = |fact: &&Value| fact["bound"] == "import" && fact["qualified"].is_string();
        let unbound = |fact: &&Value| fact["bound"] == "none" && fact["qualified"].is_string();
        let local = |fact: &&Value| fact["bound"] == "local";
        // The scope a fact is in, by its path.
        let scope_of = |answer: &Value, fact: &Value| -> Option<Value> {
            let path = fact["scope"].as_str()?;
            let mut scope = &answer["scopes"];
            for name in path.split('/').skip(1) {
                scope = scope["children"]
                    .as_array()?
                    .iter()
                    .find(|child| child["name"] == name)?;
            }
            Some(scope.clone())
        };
        // A scope's flags for a fact's first name.
        let flags = |scope: &Value, fact: &Value| -> Vec<Value> {
            scope["symbols"]
                .as_array()
                .and_then(|symbols| {
                    symbols
                        .iter()
                        .find(|symbol| symbol["name"] == fact["parts"][0])
                })
                .and_then(|symbol| symbol["flags"].as_array().cloned())
                .unwrap_or_default()
        };
        let in_scope = |test: &Within<'_>| {
            answers.iter().any(|answer| {
                ["calls", "references"].iter().any(|list| {
                    answer[*list].as_array().is_some_and(|facts| {
                        facts.iter().any(|fact| {
                            scope_of(answer, fact)
                                .is_some_and(|scope| test(fact, &scope, &flags(&scope, fact)))
                        })
                    })
                })
            })
        };
        let has = |flags: &[Value], flag: &str| flags.contains(&json!(flag));
        let mut reached: Vec<(String, bool)> = Vec::new();
        for lookup in [
            "fast",
            "cell",
            "free",
            "global",
            "name",
            "class_or_global",
            "class_or_free",
        ] {
            reached.push((
                format!("a `{lookup}` lookup"),
                named.iter().any(|fact| fact["lookup"] == lookup),
            ));
        }
        reached.push((
            "a name never evaluated".to_owned(),
            named
                .iter()
                .any(|fact| fact["parts"].is_array() && fact["lookup"].is_null()),
        ));
        for (list, facts) in [("reference", &references), ("call", &calls)] {
            reached.push((
                format!("a {list} qualified through an import"),
                facts.iter().any(imported),
            ));
            reached.push((
                format!("a {list} no scope binds"),
                facts.iter().any(unbound),
            ));
            reached.push((format!("a {list} a local binds"), facts.iter().any(local)));
            for reason in ["star-import", "relative-import", "imported-twice"] {
                reached.push((
                    format!("a {list} declined as {reason}"),
                    facts.iter().any(|fact| fact["declined"] == reason),
                ));
            }
        }
        reached.push((
            "an import read through a closure".to_owned(),
            named
                .iter()
                .any(|fact| fact["lookup"] == "free" && imported(fact)),
        ));
        // Spike 0693's decisions, each reached: an import read where its scope binds the name
        // otherwise too; through a class's fallback; under `global`; under `nonlocal`; a
        // comprehension's own name in a module or a class; a `*` import a class rebinds.
        let decisions: [(&str, &Within<'_>); 6] = [
            (
                "an import its scope also binds otherwise",
                &|fact, _, flags| {
                    imported(&fact)
                        && has(flags, "imported")
                        && (has(flags, "assigned") || has(flags, "parameter"))
                },
            ),
            (
                "an import read through a class's fallback",
                &|fact, scope, flags| {
                    imported(&fact)
                        && scope["kind"] == "class"
                        && has(flags, "assigned")
                        && !has(flags, "imported")
                },
            ),
            ("an import under `global`", &|fact, scope, flags| {
                imported(&fact)
                    && fact["lookup"] == "global"
                    && scope["kind"] != "module"
                    && !has(flags, "imported")
            }),
            ("an import under `nonlocal`", &|fact, _, flags| {
                imported(&fact)
                    && (fact["lookup"] == "cell" || fact["lookup"] == "fast")
                    && !has(flags, "imported")
            }),
            (
                "a comprehension's own name in a module or a class",
                &|fact, scope, _| fact["lookup"] == "fast" && scope["kind"] != "function",
            ),
            ("a `*` import a class rebinds", &|fact, scope, _| {
                fact["declined"] == "star-import" && scope["kind"] == "class"
            }),
        ];
        for (what, test) in decisions {
            reached.push((what.to_owned(), in_scope(test)));
        }
        reached.push((
            "a name in code the compiler removed".to_owned(),
            answers.iter().any(|answer| answer["removed"].is_array()),
        ));
        let scopes: Vec<&Value> = answers
            .iter()
            .flat_map(|answer| all_scopes(&answer["scopes"]))
            .collect();
        let symbols: Vec<&Value> = scopes
            .iter()
            .flat_map(|scope| scope["symbols"].as_array().map_or(&[][..], Vec::as_slice))
            .collect();
        for flag in [
            "parameter",
            "imported",
            "assigned",
            "referenced",
            "local",
            "global",
            "declared_global",
            "nonlocal",
            "free",
        ] {
            reached.push((
                format!("a symbol {flag}"),
                symbols.iter().any(|symbol| {
                    symbol["flags"]
                        .as_array()
                        .is_some_and(|flags| flags.contains(&json!(flag)))
                }),
            ));
        }
        reached.push((
            "a private name mangled".to_owned(),
            symbols.iter().any(|symbol| {
                symbol["name"].as_str().is_some_and(|name| {
                    name.starts_with('_') && !name.starts_with("__") && name.contains("__")
                })
            }),
        ));
        reached.push((
            "a name passed through".to_owned(),
            symbols
                .iter()
                .any(|symbol| symbol["flags"] == json!(["free"])),
        ));
        let (lambda, genexpr) = if version == "3.15" {
            ("<lambda>", "<genexpr>")
        } else {
            ("lambda", "genexpr")
        };
        for (what, kind, scope_name) in [
            ("a class scope", "class", None),
            ("a function scope", "function", None),
            ("a lambda's scope", "function", Some(lambda)),
            ("a generator expression's scope", "function", Some(genexpr)),
        ] {
            reached.push((
                what.to_owned(),
                scopes.iter().any(|scope| {
                    scope["kind"] == kind && scope_name.is_none_or(|n| scope["name"] == n)
                }),
            ));
        }
        missing.extend(
            reached
                .into_iter()
                .filter(|(_, reached)| !reached)
                .map(|(what, _)| format!("{what} on {version}")),
        );
    }
    assert!(
        missing.is_empty(),
        "py-facts/{name} reaches none of: {}",
        missing.join(", ")
    );
}

/// What a set must reach, each at least once in CPython's recorded answers: each list, each
/// context of an import, both kinds of definition and `in_class`, each kind of parameter, each
/// kind of change of `__all__`, and both kinds of comment. A set that stops reaching one, by an
/// input removed or re-recorded, fails, so "the facts agree" never covers a kind it compared none
/// of.
fn check_the_set_reaches_each_kind(name: &str, doc: &Value) {
    let answers: Vec<&Value> = doc["cases"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|case| case["answers"].as_object().unwrap().values())
        .collect();
    let facts = |list: &str| -> Vec<&Value> {
        answers
            .iter()
            // A version that cannot parse the source answers its syntax error, and has no facts.
            .flat_map(|answer| answer[list].as_array().map_or(&[][..], Vec::as_slice))
            .collect()
    };
    let mut missing = Vec::new();
    for (what, list, field, value) in [
        ("an import", "imports", "kind", json!("import")),
        ("a from-import", "imports", "kind", json!("from")),
        ("a lazy import", "imports", "lazy", json!(true)),
        (
            "a TYPE_CHECKING import",
            "imports",
            "type_checking",
            json!(true),
        ),
        (
            "an ImportError import",
            "imports",
            "try_import_error",
            json!(true),
        ),
        (
            "an import in a function",
            "imports",
            "function",
            json!(true),
        ),
        ("an import made at once", "imports", "eager", json!(true)),
        (
            "an import that may be lazy",
            "imports",
            "eager",
            json!(false),
        ),
        ("a call given one text", "calls", "text", json!("a.b")),
        (
            "a list of __lazy_modules__",
            "lazy_modules",
            "names",
            json!(["csv"]),
        ),
        (
            "a change of __lazy_modules__ not read",
            "lazy_modules",
            "op",
            json!("other"),
        ),
        (
            "a text of pytest_plugins",
            "pytest_plugins",
            "names",
            json!(["a.five", "a.six"]),
        ),
        (
            "a change of pytest_plugins not read",
            "pytest_plugins",
            "op",
            json!("other"),
        ),
        ("a class", "defs", "kind", json!("class")),
        ("a function", "defs", "kind", json!("function")),
        ("a definition in a class", "defs", "in_class", json!(true)),
        ("an async function", "defs", "async", json!(true)),
        ("a class field", "variables", "in_class", json!(true)),
        ("a module variable", "variables", "in_class", json!(false)),
        (
            "a variable annotated alone",
            "variables",
            "has_value",
            json!(false),
        ),
        ("a bare handler", "handlers", "type", Value::Null),
        ("an except* handler", "handlers", "star", json!(true)),
        ("a handler that raises", "handlers", "raises", json!(true)),
        ("a handler that calls", "handlers", "calls", json!(true)),
        (
            "a handler that uses what it caught",
            "handlers",
            "uses",
            json!(true),
        ),
        (
            "a handler at a module's top",
            "handlers",
            "within",
            Value::Null,
        ),
        (
            "a handler in a function",
            "handlers",
            "within",
            json!("Loader.load"),
        ),
        (
            "a name annotated elsewhere in its scope",
            "variables",
            "annotated",
            json!(true),
        ),
        ("a name bound again", "variables", "first", json!(false)),
        ("a handler that passes", "handlers", "body", json!("pass")),
        (
            "a handler that continues",
            "handlers",
            "body",
            json!("continue"),
        ),
        ("a handler that breaks", "handlers", "body", json!("break")),
        (
            "a handler that returns a constant",
            "handlers",
            "body",
            json!("return_constant"),
        ),
        ("an `=` of __all__", "all", "op", json!("=")),
        ("a `+=` of __all__", "all", "op", json!("+=")),
        ("an extend of __all__", "all", "op", json!("extend")),
        ("an append to __all__", "all", "op", json!("append")),
        ("a change of __all__ not read", "all", "op", json!("other")),
        ("a type: ignore", "comments", "kind", json!("type_ignore")),
        (
            "an eess-exclude comment",
            "comments",
            "kind",
            json!("eess_exclude"),
        ),
    ] {
        if !facts(list).iter().any(|fact| fact[field] == value) {
            missing.push(what.to_owned());
        }
    }
    for kind in ["posonly", "arg", "vararg", "kwonly", "kwarg"] {
        let params = facts("defs");
        let reached = params.iter().any(|def| {
            def["params"]
                .as_array()
                .is_some_and(|params| params.iter().any(|param| param["kind"] == kind))
        });
        if !reached {
            missing.push(format!("a {kind} parameter"));
        }
    }
    for kind in ["positional", "keyword", "var-positional", "var-keyword"] {
        let given = |call: &Value| call["arguments"].as_array().cloned().unwrap_or_default();
        let is = |argument: &Value| argument["kind"] == kind;
        if !facts("calls").into_iter().flat_map(given).any(|a| is(&a)) {
            missing.push(format!("a {kind} argument"));
        }
    }
    let any = |list: &str, test: &dyn Fn(&Value) -> bool| facts(list).into_iter().any(test);
    let params = |fact: &Value| fact["type_params"].as_array().cloned().unwrap_or_default();
    for (what, reached) in [
        (
            "a dotted reference",
            any("references", &|r| {
                r["parts"].as_array().is_some_and(|p| p.len() > 1)
            }),
        ),
        (
            "a handler catching no dotted name",
            any("handlers", &|h| {
                h["catches"]
                    .as_array()
                    .is_some_and(|c| c.contains(&Value::Null))
            }),
        ),
        (
            "a type parameter's bound",
            any("defs", &|d| params(d).iter().any(|p| !p["bound"].is_null())),
        ),
        (
            "a name qualified through an import",
            any("references", &|r| {
                r["qualified"].is_string()
                    && r["qualified"]
                        != r["parts"]
                            .as_array()
                            .map(|p| {
                                Value::from(
                                    p.iter()
                                        .filter_map(Value::as_str)
                                        .collect::<Vec<_>>()
                                        .join("."),
                                )
                            })
                            .unwrap_or_default()
            }),
        ),
        (
            "a dotted name a local binding shadows",
            any("references", &|r| {
                r["parts"].as_array().is_some_and(|p| p.len() > 1)
                    && r["qualified"].is_null()
                    && r["declined"].is_null()
            }),
        ),
        (
            "a star-import decline",
            any("references", &|r| r["declined"] == "star-import"),
        ),
        (
            "a relative-import decline",
            any("references", &|r| r["declined"] == "relative-import"),
        ),
        (
            "an imported-twice decline",
            any("references", &|r| r["declined"] == "imported-twice"),
        ),
        (
            "a type parameter's default",
            any("defs", &|d| {
                params(d).iter().any(|p| !p["default"].is_null())
            }),
        ),
    ] {
        if !reached {
            missing.push(what.to_owned());
        }
    }
    for kind in ["typevar", "typevartuple", "paramspec"] {
        let reached = facts("defs")
            .into_iter()
            .chain(facts("type_aliases"))
            .any(|fact| {
                fact["type_params"]
                    .as_array()
                    .is_some_and(|params| params.iter().any(|param| param["kind"] == kind))
            });
        if !reached {
            missing.push(format!("a {kind} type parameter"));
        }
    }
    for (what, list) in [
        ("a call", "calls"),
        ("a reference", "references"),
        ("a type alias", "type_aliases"),
    ] {
        if facts(list).is_empty() {
            missing.push(what.to_owned());
        }
    }
    assert!(
        missing.is_empty(),
        "py-facts/{name} reaches none of: {}",
        missing.join(", ")
    );
}

/// Every set recorded under `cases/py-facts` is one the tests replay.
#[test]
fn every_recorded_set_is_replayed() {
    assert_eq!(FACTS.recorded_sets(), SETS);
}

#[test]
fn the_facts_cases_answer_as_cpython_does() {
    replay(SETS[0]);
}

/// What the comparison does not compare is pinned, case by case (the review of task 21): the
/// places of removed code and the unreadable type comments of the cases written for them, and none
/// in the cases whose every fact must be compared. A rule of the recorder that widens or narrows
/// what it leaves out goes red here.
#[test]
fn what_the_comparison_leaves_out_is_pinned() {
    let doc = json_file(&FACTS.set(SETS[0]).join("cases.json"));
    let answer = |file: &str, version: &str| -> Value {
        doc["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|case| case["file"] == file)
            .map(|case| case["answers"][version].clone())
            .unwrap_or_default()
    };
    let recorder_limits = json!([
        [10, 30],
        [10, 55],
        [23, 11],
        [24, 11],
        [27, 10],
        [28, 10],
        [28, 11]
    ]);
    let dead_code = json!([
        [7, 4],
        [12, 4],
        [18, 8],
        [18, 18],
        [22, 4],
        [25, 4],
        [28, 4],
        [30, 26],
        [31, 12],
        [36, 23]
    ]);
    assert_eq!(
        answer("recorder-limits.py", "3.12")["removed"],
        recorder_limits
    );
    assert_eq!(answer("dead-code.py", "3.12")["removed"], dead_code);
    assert_eq!(
        answer("bad-type-comment.py", "3.12")["type_ignores_unknown"],
        json!([3])
    );
    for version in ["3.12", "3.13", "3.14", "3.15"] {
        for file in [
            "future-annotations.py",
            "future-annotation-lambdas.py",
            "scope-body-annotation-scopes.py",
            "resolution-lookups.py",
        ] {
            let answer = answer(file, version);
            assert!(
                answer["removed"].is_null() && answer["type_ignores_unknown"].is_null(),
                "{file} · {version} leaves facts out of the comparison"
            );
        }
    }
}

/// A name in removed code has its lookup left out of the comparison, and only that: its binding is
/// compared.
#[test]
fn a_removed_names_binding_is_compared() {
    let fact = |lookup: Value, qualified: &str| {
        json!({ "line": 1, "col": 0, "lookup": lookup, "bound": "import", "qualified": qualified,
            "declined": null, "imports": [0] })
    };
    let want =
        json!({ "removed": [[1, 0]], "calls": [], "references": [fact(Value::Null, "os.getenv")] });
    let mut got = json!({ "calls": [], "references": [fact(json!("global"), "os.getenv")] });
    assert_eq!(
        without_removed(&want, &mut got)["references"],
        got["references"]
    );
    let mut wrong = json!({ "calls": [], "references": [fact(json!("global"), "os.environ")] });
    assert_ne!(
        without_removed(&want, &mut wrong)["references"],
        wrong["references"]
    );
}
