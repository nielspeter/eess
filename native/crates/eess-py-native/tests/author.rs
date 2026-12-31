//! What the author of a rule wrote by hand (`satisfy()`; plan 0686, task 58), through the seam's rule request with a host written here:
//! what it is asked, how often and of what, and what each answer it gives makes of the rule. The builder that writes such a rule in Python
//! is task 117's, and its tests run the author's own functions.
#![expect(
    clippy::unwrap_used,
    reason = "a case runner: it stops on what it cannot read"
)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use eess_py_native::judge::{Held, rule_request_with};
use serde_json::{Value, json};

/// A project of the test's own, removed when it ends.
struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn project(name: &str, files: &[(&str, &str)]) -> Project {
    let dir = std::env::temp_dir().join(format!("eess-py-author-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    Project(dir.canonicalize().unwrap())
}

/// Four functions in two files: `one`, whose parameter is a flag, `_two`, `K.three`, and `four`, decorated by what no name says.
const APP: [(&str, &str); 2] = [
    (
        "app/a.py",
        "def one(flag: bool): ...\n\n\ndef _two(): ...\n\n\nclass K:\n    async def three(self): ...\n",
    ),
    (
        "app/b.py",
        "from gone import marks\n\n\n@marks[0]\ndef four(): ...\n",
    ),
];

fn step(name: &str, args: Value) -> Value {
    json!({ "name": name, "args": args })
}

fn predicate(host: u64, description: &str) -> Value {
    let written = json!({ "host": host, "as": "predicate", "description": description });
    step("satisfy", json!([written]))
}

fn condition(host: u64, description: &str, each: &str) -> Value {
    let written =
        json!({ "host": host, "as": "condition", "description": description, "each": each });
    step("satisfy", json!([written]))
}

fn should() -> Value {
    step("should", json!([]))
}

/// The request of a rule over the functions of a project.
fn request(steps: &[Value]) -> Value {
    request_over("functions", steps)
}

fn request_over(subject: &str, steps: &[Value]) -> Value {
    let project = json!({ "chain": [{ "name": "project", "args": [{ "root": "." }] }] });
    let mut chain = vec![step(subject, json!([project]))];
    chain.extend(steps.iter().cloned());
    json!({
        "plan": { "chain": chain },
        "environment": {
            "version_info": [3, 12, 0], "sys_path": [], "builtin_module_names": [], "frozen_module_names": [],
            "frozen_package_names": [], "stdlib_module_names": ["functools", "subprocess"], "extension_suffixes": [], "meta_path_finders": [],
            "pth_import_lines": [], "builtin_names": [], "named_stdlib_modules": { "functools": ["cache"], "subprocess": ["run"] },
        },
        "roots": [{ "path": ".", "reason": "the test's" }],
    })
}

/// What the rule of `request` says over `project`, each call it makes answered by `host`; with no host, none.
fn said(
    project: &Project,
    request: &Value,
    select: bool,
    host: Option<&mut dyn FnMut(Value) -> Result<Value, String>>,
) -> Value {
    let (request, cwd) = (request.as_object().unwrap(), project.0.to_string_lossy());
    let mut held = Held::default();
    let mut host = host;
    rule_request_with(request, select, &cwd, &mut held, &mut host)
        .unwrap()
        .said
}

/// The rule of `steps`, each function answered by its number and the qualified name it is asked about.
fn judged(project: &Project, steps: &[Value], answer: &dyn Fn(u64, &str) -> Value) -> Value {
    let mut host = |call: Value| Ok(json!({ "values": values(&call, answer) }));
    said(project, &request(steps), false, Some(&mut host))
}

fn values(call: &Value, answer: &dyn Fn(u64, &str) -> Value) -> Vec<Value> {
    let id = call["fn"].as_u64().unwrap();
    names(call).iter().map(|name| answer(id, name)).collect()
}

/// The functions a call asks about, by their qualified names.
fn names(call: &Value) -> Vec<String> {
    let elements = call["elements"].as_array().unwrap().iter();
    elements
        .map(|element| element["qualname"].as_str().unwrap().to_owned())
        .collect()
}

/// A cause as a host writes it.
fn cause(message: &str) -> Value {
    json!({ "file": "/x/app/a.py", "line": 7, "element": "one", "message": message })
}

/// Each finding of `said`, by the element it names and what it says.
fn found(said: &Value) -> Vec<(String, String)> {
    assert!(said["findings"].is_array(), "not judged: {said}");
    let findings = said["findings"].as_array().unwrap();
    let text = |finding: &Value, key: &str| finding[key].as_str().unwrap().to_owned();
    findings
        .iter()
        .map(|finding| (text(finding, "element"), text(finding, "message")))
        .collect()
}

fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
    of.iter()
        .map(|(element, message)| ((*element).to_owned(), (*message).to_owned()))
        .collect()
}

/// A predicate selects, a condition asserts, and each is asked by the records of what it is asked about: a `false` of the condition is a
/// finding on the function's line, in the author's words, with no advice of eess-py's own. The rule's sentence says both.
#[test]
fn what_an_author_wrote_selects_and_asserts() {
    let app = project("both", &APP);
    let steps = [
        step("that", json!([])),
        predicate(0, "are public"),
        should(),
        condition(1, "take no flag", "takes a `bool`; by place"),
    ];
    let mut calls = Vec::new();
    let mut host = |call: Value| {
        calls.push(call.clone());
        let answer = |id: u64, name: &str| {
            json!(if id == 0 {
                name != "_two"
            } else {
                name != "one"
            })
        };
        Ok(json!({ "values": values(&call, &answer) }))
    };
    let answer = said(&app, &request(&steps), false, Some(&mut host));
    assert_eq!(answer["examined"], 3, "{answer}");
    let finding = &answer["findings"][0];
    let file = app.0.join("app/a.py");
    assert_eq!(
        json!([
            finding["rule"],
            finding["element"],
            finding["file"],
            finding["line"],
            finding["message"],
            finding["suggestion"]
        ]),
        json!([
            "functions that are public should take no flag",
            "one",
            file,
            1,
            "takes a `bool`; by place",
            null
        ]),
    );
    assert_eq!(answer["findings"].as_array().unwrap().len(), 1, "{answer}");
    assert_eq!(
        calls.iter().map(names).collect::<Vec<_>>(),
        [
            vec!["one", "_two", "K.three", "four"],
            vec!["one", "K.three", "four"]
        ],
        "each once, and the condition of what the predicate keeps"
    );
    assert_eq!(calls[0]["call"], "test");
    let one = json!({
        "name": "one", "qualname": "one", "isAsync": false, "inClass": false, "returns": null, "file": file, "path": "app/a.py", "line": 1,
        "params": [{ "name": "flag", "kind": "positional-or-keyword", "annotation": "bool", "hasDefault": false }],
    });
    assert_eq!(calls[0]["elements"][0], one);
}

/// An answer that is missing, one too many, or none of the three refuses the rule by name, of a predicate as of a condition and of a selection:
/// never read as a "no", which would leave the element out unseen.
#[test]
fn an_answer_that_is_none_refuses_the_rule() {
    let app = project("none", &APP);
    let with = |value: Value| move |n: usize| json!({ "values": (0..n).map(|i| if i == 1 { value.clone() } else { json!(true) }).collect::<Vec<_>>() });
    let more = json!({ "file": "/x", "line": 1, "element": "e", "message": "m", "kind": "k" });
    let place = json!({ "file": "/x", "line": -1, "element": "e", "message": "m" });
    type Answer = Box<dyn Fn(usize) -> Value>;
    let none: Vec<(&str, Answer)> = vec![
        (
            "one value is missing",
            Box::new(|n| json!({ "values": vec![true; n - 1] })),
        ),
        (
            "one value too many",
            Box::new(|n| json!({ "values": vec![true; n + 1] })),
        ),
        ("no list of values", Box::new(|_| json!({ "values": true }))),
        ("no values", Box::new(|_| json!({}))),
        ("null", Box::new(with(json!(null)))),
        ("a number", Box::new(with(json!(1)))),
        ("a text", Box::new(with(json!("yes")))),
        ("no cause in the list", Box::new(with(json!([])))),
        ("a cause that is a text", Box::new(with(json!(["why"])))),
        (
            "a cause that says nothing",
            Box::new(with(json!([cause(" ")]))),
        ),
        ("a cause with more to it", Box::new(with(json!([more])))),
        ("a cause at no line", Box::new(with(json!([place])))),
    ];
    let of_a_predicate = [
        predicate(0, "are public"),
        should(),
        step("haveTypeHints", json!([])),
    ];
    let of_a_condition = [should(), condition(0, "are public", "is not public")];
    let mut wrong = Vec::new();
    for (what, answer) in &none {
        for (steps, select) in [
            (&of_a_predicate[..], false),
            (&of_a_predicate[..1], true),
            (&of_a_condition[..], false),
        ] {
            let mut host = |call: Value| Ok(answer(names(&call).len()));
            let said = said(&app, &request(steps), select, Some(&mut host));
            let reason = said["reason"].as_str().unwrap_or_default();
            if said["judged"] != false
                || !reason.starts_with("satisfy(): what \"are public\" answered cannot be read: ")
            {
                wrong.push(format!("{what}, select {select}: {said}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Each element is asked about once for a function and a rule, wherever the function stands in it: one that remembers what it saw selects as one
/// that does not.
#[test]
fn a_function_is_asked_once_of_each_element() {
    let app = project("once", &APP);
    let mut seen = BTreeSet::new();
    let mut asked = Vec::new();
    let mut host = |call: Value| {
        asked.extend(names(&call));
        let new: Vec<bool> = names(&call)
            .into_iter()
            .map(|name| seen.insert(name))
            .collect();
        Ok(json!({ "values": new }))
    };
    let steps = [
        predicate(0, "are new"),
        predicate(0, "are new"),
        should(),
        condition(0, "be new", "was seen before"),
    ];
    let answer = said(&app, &request(&steps), false, Some(&mut host));
    assert_eq!(
        (found(&answer), &answer["examined"]),
        (vec![], &json!(4)),
        "{answer}"
    );
    assert_eq!(asked, ["one", "_two", "K.three", "four"]);
}

/// The engine's filters come first, wherever they stand in the rule, and each of the author's is asked of what those before it keep.
#[test]
fn an_authors_function_is_asked_of_what_the_other_filters_keep() {
    let app = project("order", &APP);
    let mut asked = Vec::new();
    let mut host = |call: Value| {
        asked.push((call["fn"].as_u64().unwrap(), names(&call)));
        let answer = |id: u64, name: &str| json!(id != 0 || name != "one");
        Ok(json!({ "values": values(&call, &answer) }))
    };
    let steps = [
        predicate(0, "are not one"),
        predicate(1, "are any"),
        step("resideIn", json!(["app/a.py"])),
        should(),
        condition(2, "be any", "is none"),
    ];
    let answer = said(&app, &request(&steps), false, Some(&mut host));
    assert_eq!(answer["examined"], 2, "{answer}");
    let two = |of: [&str; 2]| of.map(str::to_owned).to_vec();
    assert_eq!(
        asked,
        [
            (
                0,
                vec!["one".to_owned(), "_two".to_owned(), "K.three".to_owned()]
            ),
            (1, two(["_two", "K.three"])),
            (2, two(["_two", "K.three"])),
        ]
    );
}

/// `@marks[0]` may be `functools.cache`: whether `four` is decorated by it is not known. The author's predicate is asked all the same, for a
/// "no" decides it (ADR-021 clause 4); a "yes" leaves the cause, and what it cannot judge itself is one more. A condition is not asked of
/// what is not known to be selected.
#[test]
fn an_element_that_a_filter_cannot_judge_is_asked_about_too() {
    let app = project("open", &APP);
    let over = |answer: Value| {
        let steps = [
            predicate(0, "are ours"),
            step("haveDecorator", json!(["functools.cache"])),
            should(),
            condition(1, "be fine", "is not fine"),
        ];
        let mut asked = Vec::new();
        let mut host = |call: Value| {
            asked.push((call["fn"].as_u64().unwrap(), names(&call)));
            Ok(json!({ "values": values(&call, &|_, _| answer.clone()) }))
        };
        let answer = said(&app, &request(&steps), false, Some(&mut host));
        assert_eq!(asked, [(0, vec!["four".to_owned()])]);
        let causes: Vec<bool> = answer["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| !finding["file"].as_str().unwrap().is_empty())
            .map(|finding| {
                finding["message"]
                    .as_str()
                    .unwrap()
                    .contains("a decorator of `four`")
            })
            .collect();
        (
            causes,
            answer["evidence"]["undecided"].clone(),
            answer["undecided"].clone(),
        )
    };
    let (no, ..) = over(json!(false));
    let (yes, ..) = over(json!(true));
    let (unknown, ..) = over(json!([cause("no idea")]));
    assert_eq!((no, yes, unknown), (vec![], vec![true], vec![false, true]));
}

/// What an author's function cannot judge is a finding that nothing suppresses, the author's sentence whole: eess-py's own causes part at a
/// `; ` into why and what to do.
#[test]
fn a_cause_of_the_authors_is_said_whole() {
    let app = project("whole", &APP);
    let answer = |of: u64| {
        move |id: u64, name: &str| {
            if id == of && name == "one" {
                json!([cause("it has no docstring; or an odd one")])
            } else {
                json!(true)
            }
        }
    };
    for (of, examined) in [(0, 3), (1, 4)] {
        let steps = [
            predicate(0, "are documented"),
            should(),
            condition(1, "be fine", "is not fine"),
        ];
        let said = judged(&app, &steps, &answer(of));
        assert_eq!(said["examined"], examined, "{said}");
        assert_eq!(
            found(&said),
            pairs(&[("one", "it has no docstring; or an odd one")]),
            "{said}"
        );
        // The host's cause says line 7 of another file (`cause`): the finding stands where the engine found the function.
        let finding = &said["findings"][0];
        let file = app.0.join("app/a.py").to_string_lossy().into_owned();
        assert_eq!(finding["bypassFilters"], true, "{said}");
        assert_eq!(
            (&finding["file"], &finding["line"]),
            (&json!(file), &json!(1))
        );
    }
}

/// Calls in two files, the second with a byte order mark and `\r\n` lines: a runner given each kind of argument, another function under the
/// runner's name, a decorator that is a name alone, and a call of what no name says.
const CALLS: [(&str, &str); 2] = [
    (
        "app/a.py",
        "import subprocess\n\nsubprocess.run(\"ls\", check=True)\nsubprocess.run(\"ls\")\nsubprocess.run(\"ls\", **more)\nstore.run(\"ls\")\n",
    ),
    (
        "app/b.py",
        "\u{feff}from subprocess import run\r\nimport functools\r\n\r\nrun([\r\n    \"é\"], *rest)\r\n\r\n\r\n@functools.cache\r\ndef f(): ...\r\n\r\n\r\nmake()(1)\r\n",
    ),
];

/// What the call at each line asked about is given, `name=value` with its stars.
fn given(call: &Value) -> Vec<(u64, Vec<String>)> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let one = |argument: &Value| match argument["kind"].as_str().unwrap() {
        "keyword" => format!("{}={}", text(&argument["name"]), text(&argument["value"])),
        "var-positional" => format!("*{}", text(&argument["value"])),
        "var-keyword" => format!("**{}", text(&argument["value"])),
        _ => text(&argument["value"]),
    };
    let elements = call["elements"].as_array().unwrap().iter();
    elements
        .map(|element| {
            let arguments = element["arguments"].as_array().unwrap();
            let line = element["line"].as_u64().unwrap();
            (line, arguments.iter().map(one).collect())
        })
        .collect()
}

/// Plan 1069: a rule over `calls` asks an author's function about what each call is given. `call()` answers which function each one is of,
/// through the file's imports and first; what the author cannot judge is a finding by the call's own name and at its own line, whatever
/// the host wrote of either.
#[test]
fn a_rule_asks_what_a_call_is_given() {
    let app = project("given", &CALLS);
    let mut asked = Vec::new();
    let mut host = |call: Value| {
        let calls = given(&call);
        let said = |(_, given): &(u64, Vec<String>)| {
            if given.iter().any(|one| one.starts_with("check=")) {
                json!(true)
            } else if given.iter().any(|one| one.starts_with("**")) {
                json!([cause("it hands on `**more`")])
            } else {
                json!(false)
            }
        };
        let values: Vec<Value> = calls.iter().map(said).collect();
        asked.extend(calls);
        Ok(json!({ "values": values }))
    };
    let steps = [
        step("call", json!(["subprocess.run"])),
        should(),
        condition(0, "say `check=`", "does not say `check=`"),
    ];
    let answer = said(&app, &request_over("calls", &steps), false, Some(&mut host));
    let of =
        |line: u64, given: &[&str]| (line, given.iter().map(|one| (*one).to_owned()).collect());
    assert_eq!(
        asked,
        [
            of(3, &["\"ls\"", "check=True"]),
            of(4, &["\"ls\""]),
            of(5, &["\"ls\"", "**more"]),
            of(4, &["[\r\n    \"é\"]", "*rest"]),
        ]
    );
    let findings = answer["findings"].as_array().unwrap().iter();
    let mut found: Vec<Value> = findings
        .map(|one| {
            json!([
                one["file"],
                one["line"],
                one["element"],
                one["message"],
                one["bypassFilters"]
            ])
        })
        .collect();
    found.sort_by_key(ToString::to_string);
    let at = |file: &str| app.0.join(file).to_string_lossy().into_owned();
    assert_eq!(
        found,
        [
            json!([
                at("app/a.py"),
                4,
                "subprocess.run",
                "does not say `check=`",
                null
            ]),
            json!([
                at("app/a.py"),
                5,
                "subprocess.run",
                "it hands on `**more`",
                true
            ]),
            json!([at("app/b.py"), 4, "run", "does not say `check=`", null]),
        ],
        "{answer}"
    );
    assert_eq!(answer["examined"], 4, "{answer}");
}

/// A predicate keeps calls by what they are given, a decorator that is a name alone being given nothing, and an answer that is none names
/// the call by its place, for it may have no name.
#[test]
fn a_predicate_keeps_calls_by_what_they_are_given() {
    let app = project("given-kept", &CALLS);
    let judged = |answer: &dyn Fn(&[String]) -> Value| {
        let mut host = |call: Value| {
            let calls = given(&call);
            let values: Vec<Value> = calls.iter().map(|(_, given)| answer(given)).collect();
            Ok(json!({ "values": values }))
        };
        let steps = [
            predicate(0, "are given nothing"),
            should(),
            step("notExist", json!([])),
        ];
        said(&app, &request_over("calls", &steps), false, Some(&mut host))
    };
    let nothing = judged(&|given| json!(given.is_empty()));
    let elements: Vec<String> = found(&nothing)
        .into_iter()
        .map(|(element, _)| element)
        .collect();
    assert_eq!(elements, ["functools.cache", "make"], "{nothing}");
    let one = judged(&|given| {
        if given == ["1"] {
            json!(1)
        } else {
            json!(false)
        }
    });
    assert_eq!(
        one["reason"],
        "satisfy(): what \"are given nothing\" answered cannot be read: 1 for the call at app/b.py:12, which is not true, false or why it cannot judge",
        "{one}"
    );
}

/// The likeliest false green of an author's own predicate: one that keeps nothing, and one that says "no" to everything beside what it cannot
/// judge. The rule is red for having examined nothing, as with a filter of the engine's, and the finding names the author's description.
#[test]
fn a_rule_whose_predicate_keeps_nothing_is_red() {
    let app = project("nothing", &APP);
    let of = |filter: Value| [filter, should(), step("haveTypeHints", json!([]))];
    let nothing = |id: u64, _: &str| json!(id != 0);
    let of_the_engine = judged(&app, &of(step("resideIn", json!(["app/a.py"]))), &nothing);
    assert_ne!(of_the_engine["examined"], 0, "{of_the_engine}");
    // `areMethods` over `app/b.py` keeps nothing.
    let in_b = |filter: Value| {
        [
            step("resideIn", json!(["app/b.py"])),
            filter,
            should(),
            step("haveTypeHints", json!([])),
        ]
    };
    let engine = judged(&app, &in_b(step("areMethods", json!([]))), &nothing);
    let author = judged(&app, &in_b(predicate(0, "are methods")), &nothing);
    assert_eq!(engine["examined"], 0, "{engine}");
    let rule = "functions that reside in 'app/b.py' and are methods should have type hints";
    let left = "the only function left by `resideIn('app/b.py')` is not one that passes";
    for (said, filter) in [
        (&engine, "`areMethods()`"),
        (&author, "the predicate `are methods`"),
    ] {
        let why = format!("{left} {filter}, so this rule checked nothing");
        assert_eq!(found(said), pairs(&[(rule, &why)]), "{said}");
    }
    let mend = author.to_string();
    assert!(mend.contains("correct the predicate"), "{author}");
    // What an author wrote is asked last, wherever it is written: a filter of the engine's that keeps nothing is the one named.
    let (short, methods) = (predicate(0, "are short"), step("areMethods", json!([])));
    let in_b = step("resideIn", json!(["app/b.py"]));
    let first = [
        short,
        in_b,
        methods,
        should(),
        step("haveTypeHints", json!([])),
    ];
    let never = |_: u64, name: &str| -> Value { panic!("asked of {name}") };
    let said = judged(&app, &first, &never);
    let why = format!("{left} `areMethods()`, so this rule checked nothing");
    assert_eq!(found(&said).len(), 1, "{said}");
    assert_eq!(found(&said)[0].1, why, "{said}");
    // Of the author's own, the one that leaves nothing of what those before it left: of two, and of one written before a filter.
    let in_b = step("resideIn", json!(["app/b.py"]));
    let have = [should(), step("haveTypeHints", json!([]))];
    let two = [
        in_b.clone(),
        predicate(1, "are new"),
        predicate(0, "are short"),
    ];
    let early = [predicate(0, "are short"), in_b];
    for (filters, left) in [
        (&two[..], "the predicate `are new`"),
        (&early[..], "`resideIn('app/b.py')`"),
    ] {
        let said = judged(&app, &[filters, &have].concat(), &nothing);
        let why = format!(
            "the only function left by {left} is not one that passes the predicate `are short`, so this rule checked nothing"
        );
        assert_eq!(found(&said).len(), 1, "{said}");
        assert_eq!(found(&said)[0].1, why, "{said}");
    }
    assert!(
        author
            .to_string()
            .contains("that reside in 'app/b.py' and are methods"),
        "{author}"
    );
    let but_one = |_: u64, name: &str| {
        if name == "one" {
            json!([cause("no idea")])
        } else {
            json!(false)
        }
    };
    let said = judged(&app, &of(predicate(0, "are methods")), &but_one);
    let findings = found(&said);
    assert_eq!(said["examined"], 0, "{said}");
    assert!(
        findings.iter().any(|(_, message)| message == "no idea"),
        "{said}"
    );
    assert!(
        said.to_string().contains("functions that are methods"),
        "{said}"
    );
}

/// What a function threw is the rule's, for the host to raise; and a function with no host to ask is refused by name.
#[test]
fn what_a_function_throws_is_what_the_rule_throws() {
    let app = project("threw", &APP);
    let steps = [
        predicate(0, "are public"),
        should(),
        step("haveTypeHints", json!([])),
    ];
    let mut throws = |_: Value| Ok(json!({ "threw": "KeyError: 'x'" }));
    let threw = said(&app, &request(&steps), false, Some(&mut throws));
    assert_eq!(threw, json!({ "judged": false, "threw": "KeyError: 'x'" }));
    let alone = said(&app, &request(&steps), false, None);
    assert_eq!(
        alone,
        json!({ "judged": false, "reason": "a function the caller wrote, and no host to call it on" })
    );
    let mut gone = |_: Value| Err("the host is gone".to_owned());
    let gone = said(&app, &request(&steps), false, Some(&mut gone));
    assert_eq!(
        gone,
        json!({ "judged": false, "reason": "the host is gone" })
    );
}

/// A call asks about 2,048 elements at most.
#[test]
fn a_large_project_is_asked_about_in_parts() {
    let text: String = (0..2050).map(|at| format!("def f{at}(): ...\n")).collect();
    let app = project("parts", &[("app.py", &text)]);
    let mut parts = Vec::new();
    let mut host = |call: Value| {
        let names = names(&call);
        parts.push(names.len());
        let values: Vec<bool> = names.iter().map(|name| name != "f2049").collect();
        Ok(json!({ "values": values }))
    };
    let steps = [should(), condition(0, "be small", "is large")];
    let answer = said(&app, &request(&steps), false, Some(&mut host));
    assert_eq!(parts, [2048, 2]);
    assert_eq!(answer["examined"], 2050, "{answer}");
    assert_eq!(found(&answer), pairs(&[("f2049", "is large")]));
}

/// A selection holds what the author's predicate keeps, and refuses what it cannot judge, as of the engine's.
#[test]
fn a_selection_is_made_by_an_authors_predicate_too() {
    let app = project("select", &APP);
    let select = |answer: &dyn Fn(u64, &str) -> Value| {
        let mut host = |call: Value| Ok(json!({ "values": values(&call, answer) }));
        said(
            &app,
            &request(&[predicate(0, "are one")]),
            true,
            Some(&mut host),
        )
    };
    let one = select(&|_, name| json!(name == "one"));
    assert_eq!(
        one["elements"],
        json!([{ "element": "one", "file": app.0.join("app/a.py").to_string_lossy(), "line": 1 }]),
        "{one}"
    );
    let unknown = select(&|_, name| {
        if name == "one" {
            json!([cause("no idea")])
        } else {
            json!(true)
        }
    });
    assert_eq!(unknown["judged"], false, "{unknown}");
    assert!(
        unknown["reason"].as_str().unwrap().contains("one: no idea"),
        "{unknown}"
    );
}

/// A file with no facts is a cause that no function of the author's is asked about; a rule that asserts nothing asks no condition.
#[test]
fn what_has_no_record_is_not_asked_about() {
    let app = project(
        "unread",
        &[
            ("app/a.py", "def one(): ...\n"),
            ("app/broken.py", "def f(:\n"),
        ],
    );
    let mut asked = Vec::new();
    let mut host = |call: Value| {
        asked.extend(names(&call));
        Ok(json!({ "values": values(&call, &|_, _| json!(false)) }))
    };
    let steps = [
        predicate(0, "are any"),
        should(),
        condition(1, "be fine", "is not"),
    ];
    let answer = said(&app, &request(&steps), false, Some(&mut host));
    assert_eq!(asked, ["one"]);
    assert!(
        found(&answer)
            .iter()
            .any(|(element, _)| element == "app/broken.py"),
        "{answer}"
    );
    // A predicate after `.should()` narrows, so the condition before it asserts nothing (`_misplaced`).
    let mut conditions = 0;
    let mut host = |call: Value| {
        conditions += usize::from(call["fn"] == 1);
        Ok(json!({ "values": values(&call, &|_, _| json!(true)) }))
    };
    let steps = [
        should(),
        condition(1, "be fine", "is not"),
        predicate(0, "are any"),
    ];
    let answer = said(&app, &request(&steps), false, Some(&mut host));
    assert_eq!(
        (conditions, &answer["examined"]),
        (0, &json!(1)),
        "{answer}"
    );
    assert!(!found(&answer).is_empty(), "{answer}");
}

/// Two runs of pytest that both judge a file ask about its functions once; what each finds is said once.
#[test]
fn the_runs_of_a_workspace_ask_once() {
    let app = project(
        "runs",
        &[
            ("a/test_a.py", "def of_a(): ...\n"),
            ("b/test_b.py", "def of_b(): ...\n"),
            ("shared.py", "def of_both(): ...\n"),
        ],
    );
    let steps = [
        predicate(0, "are any"),
        should(),
        condition(1, "be fine", "is not fine"),
    ];
    let mut request = request(&steps);
    request["runs"] = json!([
        { "folder": ".", "reason": "the test's", "roots": [] },
        { "folder": "a", "reason": "the test's", "roots": [] },
        { "folder": "b", "reason": "the test's", "roots": [] },
    ]);
    request["declared"] = json!({ "runs": "members" });
    let mut asked = Vec::new();
    let mut host = |call: Value| {
        asked.push((call["fn"].as_u64().unwrap(), names(&call)));
        Ok(json!({ "values": values(&call, &|id, _| json!(id == 0)) }))
    };
    let answer = said(&app, &request, false, Some(&mut host));
    let all = ["of_a", "of_b", "of_both"].map(str::to_owned).to_vec();
    let mut of = asked;
    for (_, names) in &mut of {
        names.sort();
    }
    assert_eq!(of, [(0, all.clone()), (1, all)], "{answer}");
    assert_eq!(answer["examined"], 3, "{answer}");
    assert_eq!(found(&answer).len(), 3, "{answer}");
}

/// A member nested in another, whose helper is on the outer run's path alone: its function is known to be decorated by `functools.cache`
/// in that run, which judges the file beside its own. The condition is asked of it all the same, once. The run that owns the file does not
/// find the helper, and says that it cannot know (bug 0969).
#[test]
fn a_function_that_only_a_run_beside_its_own_selects_is_asked_about() {
    let app = project(
        "beside",
        &[
            (
                "a/tests/marks_x.py",
                "from functools import cache as mark\n",
            ),
            (
                "a/p/tests/test_p.py",
                "from marks_x import mark\n\n\n@mark\ndef of_p(): ...\n",
            ),
        ],
    );
    let steps = [
        step("haveDecorator", json!(["functools.cache"])),
        should(),
        condition(0, "be fine", "is not fine"),
    ];
    let mut request = request(&steps);
    let root = |path: &str| json!({ "path": path, "reason": "the test's" });
    let (outer, inner) = (root("a/tests"), root("a/p/tests"));
    request["roots"] = json!([]);
    request["runs"] = json!([
        { "folder": ".", "reason": "the test's", "roots": [] },
        { "folder": "a", "reason": "the test's", "roots": [outer, inner] },
        { "folder": "a/p", "reason": "the test's", "roots": [inner] },
    ]);
    request["declared"] = json!({ "runs": "members" });
    let mut asked = Vec::new();
    let mut host = |call: Value| {
        asked.extend(names(&call));
        Ok(json!({ "values": values(&call, &|_, _| json!(false)) }))
    };
    let answer = said(&app, &request, false, Some(&mut host));
    assert_eq!(asked, ["of_p"], "{answer}");
    let found = found(&answer);
    let [(first, said), (second, cause)] = found.as_slice() else {
        panic!("one finding and one cause: {answer}")
    };
    assert_eq!([first, second], ["of_p", "of_p"], "{answer}");
    assert_eq!(said, "is not fine", "{answer}");
    let not_known = "whether a decorator of `of_p` is `functools.cache` is not known: it comes from `marks_x`, and only another run of pytest finds `marks_x`";
    assert!(cause.starts_with(not_known), "{answer}");
    assert_eq!(
        (&answer["examined"], &answer["undecided"]),
        (&json!(1), &json!(1)),
        "{answer}"
    );
}

/// The same member, where both runs select the function: each of its author's functions is asked of it once, so one that remembers what it
/// saw has seen nothing before, and a `false` is not lost under a later `true`.
#[test]
fn a_function_that_two_runs_select_is_asked_about_once() {
    let app = project("two-runs", &[("a/p/tests/test_p.py", "def of_p(): ...\n")]);
    let steps = [
        predicate(0, "are old"),
        should(),
        condition(1, "be new", "was seen before"),
    ];
    let mut request = request(&steps);
    let root = |path: &str| json!({ "path": path, "reason": "the test's" });
    request["roots"] = json!([]);
    request["runs"] = json!([
        { "folder": ".", "reason": "the test's", "roots": [] },
        { "folder": "a", "reason": "the test's", "roots": [root("a/p/tests")] },
        { "folder": "a/p", "reason": "the test's", "roots": [root("a/p/tests")] },
    ]);
    request["declared"] = json!({ "runs": "members" });
    for first in [true, false] {
        let (mut asked, mut seen) = (Vec::new(), BTreeSet::new());
        let mut host = |call: Value| {
            let id = call["fn"].as_u64().unwrap();
            asked.push((id, names(&call)));
            let answers = names(&call)
                .into_iter()
                .map(|name| json!(id == 0 || seen.insert(name) == first));
            Ok(json!({ "values": answers.collect::<Vec<Value>>() }))
        };
        let answer = said(&app, &request, false, Some(&mut host));
        let once = |id| (id, vec!["of_p".to_owned()]);
        assert_eq!(asked, [once(0), once(1)], "{answer}");
        let wanted: &[(&str, &str)] = if first {
            &[]
        } else {
            &[("of_p", "was seen before")]
        };
        assert_eq!(found(&answer), pairs(wanted), "{answer}");
        assert_eq!(answer["examined"], 1, "{answer}");
    }
}

/// What `satisfy()` was given is read or refused by name, before anything is asked.
#[test]
fn what_is_no_function_of_an_authors_is_refused() {
    let app = project("refused", &APP);
    let asks = |given: Value| {
        let mut host = |_: Value| Err("asked".to_owned());
        let steps = [should(), step("satisfy", given)];
        let said = said(&app, &request(&steps), false, Some(&mut host));
        assert_eq!(said["judged"], false, "{said}");
        said["reason"].as_str().unwrap().to_owned()
    };
    let whole = json!({ "host": 1, "as": "condition", "description": "d", "each": "m" });
    let but = |key: &str, value: Value| {
        let mut given = whole.clone();
        given[key] = value;
        json!([given])
    };
    let without = |key: &str| {
        let mut given = whole.clone();
        given.as_object_mut().unwrap().remove(key);
        json!([given])
    };
    assert_eq!(asks(json!([whole])), "asked");
    assert_eq!(asks(but("source", json!(null))), "asked");
    let refused = [
        (json!([]), "takes one predicate or condition of your own"),
        (
            json!([whole, whole]),
            "takes one predicate or condition of your own",
        ),
        (
            json!(["are public"]),
            "takes one predicate or condition of your own",
        ),
        (without("host"), "by its number on the host"),
        (but("host", json!("1")), "by its number on the host"),
        (without("description"), "says in words what it asks"),
        (
            but("description", json!("  ")),
            "says in words what it asks",
        ),
        (
            without("each"),
            "a condition over all that the rule selects (\"d\")",
        ),
        (
            but("each", json!("")),
            "a condition over all that the rule selects",
        ),
        (
            without("as"),
            "takes a predicate, or a condition with what a finding says",
        ),
        (
            but("as", json!("predicate")),
            "takes a predicate, or a condition with what a finding says",
        ),
        (
            but("cardinality", json!(true)),
            "with `cardinality`, which eess-py does not read",
        ),
    ];
    let mut wrong = Vec::new();
    for (given, says) in refused {
        let reason = asks(given.clone());
        if !reason.starts_with("satisfy() ") || !reason.contains(says) {
            wrong.push(format!("{given}: {reason}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // A subject whose elements have no record, and a condition where nothing asserts yet.
    let of_modules = request_over("modules", &[predicate(0, "are public"), should()]);
    let of_modules = said(&app, &of_modules, false, None);
    assert_eq!(
        of_modules["reason"], "satisfy() reads on functions(), calls(), not on modules()",
        "{of_modules}"
    );
    let before = said(&app, &request(&[condition(0, "d", "m")]), false, None);
    let before = before["reason"].as_str().unwrap();
    assert!(
        before.starts_with("`satisfy()` is a condition, written before .should()"),
        "{before}"
    );
}
