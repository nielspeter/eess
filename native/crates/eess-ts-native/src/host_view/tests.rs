use super::*;

fn node(view: &Value, kind: &str, nth: usize) -> usize {
    let id = view["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .position(|k| k == kind)
        .unwrap();
    view["k"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter(|(_, k)| k.as_u64() == Some(id as u64))
        .nth(nth)
        .unwrap()
        .0
}

fn role(view: &Value, i: usize) -> &str {
    let r = view["role"][i].as_u64().unwrap() as usize;
    ROLES[r]
}

#[test]
fn a_call_names_its_callee_and_its_arguments() {
    let view = file_view("f.ts", "foo.bar(1, 'a\\n', `x${y}z`)\n").unwrap();
    let callee = node(&view, "PropertyAccessExpression", 0);
    assert_eq!(role(&view, callee), "expression");
    assert_eq!(role(&view, node(&view, "NumericLiteral", 0)), "arguments");
    let s = node(&view, "StringLiteral", 0);
    assert_eq!(role(&view, s), "arguments");
    assert_eq!(view["lit"][s.to_string()], "a\n");
    let head = node(&view, "TemplateHead", 0);
    assert_eq!(view["lit"][head.to_string()], "x");
    assert_eq!(role(&view, node(&view, "Identifier", 1)), "name");
}

#[test]
fn statements_name_their_parts() {
    let text = "function f(a: number) {\n  try { if (a) throw a; else return 1 } catch (e) { g(e) } finally { h() }\n}\n";
    let view = file_view("f.ts", text).unwrap();
    assert_eq!(role(&view, node(&view, "Block", 1)), "tryBlock");
    assert_eq!(role(&view, node(&view, "CatchClause", 0)), "catchClause");
    assert_eq!(role(&view, node(&view, "Block", 2)), "block");
    assert_eq!(role(&view, node(&view, "Block", 3)), "finallyBlock");
    assert_eq!(
        role(&view, node(&view, "VariableDeclaration", 0)),
        "variableDeclaration"
    );
    assert_eq!(
        role(&view, node(&view, "ThrowStatement", 0)),
        "thenStatement"
    );
    assert_eq!(
        role(&view, node(&view, "ReturnStatement", 0)),
        "elseStatement"
    );
    assert_eq!(role(&view, node(&view, "CallExpression", 0)), "expression");
}

/// An export declaration's specifier is its `moduleSpecifier`, as an import declaration's is, and
/// an export with no `from` has none (finding 4791: eess's `check:family` reads both).
#[test]
fn an_export_declaration_names_its_module_specifier() {
    let text = "export { a } from './a.js'\nexport * from \"./b.js\"\nexport { c }\nconst c = 1\n";
    let view = file_view("f.ts", text).unwrap();
    assert_eq!(
        role(&view, node(&view, "StringLiteral", 0)),
        "moduleSpecifier"
    );
    assert_eq!(
        role(&view, node(&view, "StringLiteral", 1)),
        "moduleSpecifier"
    );
    let covered = &view["covered"]["ExportDeclaration"];
    assert_eq!(
        covered,
        &serde_json::json!(["moduleSpecifier"]),
        "{covered}"
    );
}

/// An interface's, a type alias's and an enum's name is the identifier after its keyword, modifiers
/// or none before it (finding 4791: `getName()` of a module's exported declarations).
#[test]
fn an_interface_a_type_alias_and_an_enum_name_their_name() {
    let text = "export interface I { a: number }\ntype T = string\ndeclare const enum E { A }\n";
    let view = file_view("f.d.ts", text).unwrap();
    for (nth, name) in [(0, "I"), (2, "T"), (3, "E")] {
        let n = node(&view, "Identifier", nth);
        assert_eq!(role(&view, n), "name", "{name}");
    }
}

#[test]
fn positions_are_utf16_code_units() {
    // `é` is two bytes and one unit; `😀` four bytes and two units.
    let view = file_view("f.ts", "const é = '😀'; x\n").unwrap();
    let x = node(&view, "Identifier", 1);
    assert_eq!(view["start"][x], 16);
    let s = node(&view, "StringLiteral", 0);
    assert_eq!(view["end"][s], 14);
    assert_eq!(view["lit"][s.to_string()], "😀");
}

#[test]
fn a_class_is_the_kth_outside_any_other_class() {
    let text = "class A { m() { class Inner {} } }\nconst e = class { }\nexport class B {}\n";
    let tree = file_tree("f.ts", text).unwrap();
    let a = class_node(&tree, 0).unwrap();
    let b = class_node(&tree, 1).unwrap();
    assert_eq!(tree.nodes[a].start, 0);
    assert_eq!(tree.nodes[b].kind, "ClassDeclaration");
    assert_eq!(
        &text[tree.nodes[b].start as usize..][..14],
        "export class B"
    );
    assert_eq!(class_node(&tree, 2), None);
}

#[test]
fn a_file_is_sent_once_per_text() {
    let mut sent = Sent::default();
    assert!(sent.wants("a.ts", "x").is_some());
    let key = sent.wants("a.ts", "x").unwrap();
    sent.0.insert("a.ts".into(), key);
    assert_eq!(sent.wants("a.ts", "x"), None);
    assert!(
        sent.wants("a.ts", "y").is_some(),
        "a changed text is sent again"
    );
    assert_eq!(sent.len(), 1);
}

/// Each element's node is found once per file text and handle (finding 4675): the same elements
/// handed again answer the same nodes from what was kept, and a changed text finds them again.
#[test]
fn an_element_s_node_is_found_once_per_text_and_handle() {
    let a = "export class A {}\nexport class B {}\n";
    let source_a = |p: &str| (p == "a.ts").then(|| a.to_string());
    let marked = vec![
        json!({ "file": "a.ts", "class": 1 }),
        json!({ "file": "a.ts", "class": 0 }),
    ];
    let mut sent = Sent::default();
    let (first, files) = handed(&marked, &source_a, &mut sent).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(sent.1["a.ts"].1.len(), 2, "both nodes kept");
    let (again, files) = handed(&marked, &source_a, &mut sent).unwrap();
    assert_eq!(files.len(), 0, "the view is not sent again");
    assert_eq!(first, again);
    // Another text: the view is sent again, and the nodes found in it.
    let b = "class Z {}\nexport class A {}\nexport class B {}\n";
    let source_b = |p: &str| (p == "a.ts").then(|| b.to_string());
    let (moved, files) = handed(&marked, &source_b, &mut sent).unwrap();
    assert_eq!(files.len(), 1);
    assert_ne!(
        moved, first,
        "found in the new walk, not kept from the old one"
    );
    let tree = file_tree("a.ts", b).unwrap();
    assert_eq!(moved[0]["node"], json!(class_node(&tree, 1).unwrap()));
}

#[test]
fn a_refusal_or_a_throw_declines_by_what_it_says() {
    let declined = violations(r#"{"declined": "EessViewError: getType() on a Identifier"}"#);
    assert!(
        declined
            .unwrap_err()
            .contains("does not answer: EessViewError: getType()")
    );
    let threw = violations(r#"{"threw": "boom"}"#).unwrap_err();
    assert_eq!(threw, "the hand-written condition threw: boom");
    assert!(violations("not json").is_err());
    assert!(violations("{}").is_err());
    let found = violations(
        r#"{"violations": [{"rule": "r", "element": "e", "file": "/f.ts", "line": 2, "message": "m"}]}"#,
    )
    .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].line, 2);
}

#[test]
fn a_hand_written_condition_outside_modules_classes_types_and_functions_is_declined_by_name() {
    for head in ["calls", "jsxElements"] {
        let plan = serde_json::json!({ "chain": [
            { "name": head, "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
            ] }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "by hand" }] },
        ] });
        let refused = crate::eval::rule_of(
            "r",
            &plan,
            &HashMap::new(),
            &mut crate::eval::Registry::new(0),
        )
        .err()
        .unwrap();
        assert_eq!(
            refused,
            format!(
                "a condition written as a function, over {head}(): the native view is built for modules(), classes(), types() and functions() only"
            )
        );
    }
    for head in ["modules", "classes", "types", "functions"] {
        let plan = serde_json::json!({ "chain": [
            { "name": head, "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
            ] }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "by hand" }] },
        ] });
        let rule = crate::eval::rule_of(
            "r",
            &plan,
            &HashMap::new(),
            &mut crate::eval::Registry::new(0),
        )
        .unwrap();
        assert!(crate::eval::needs_host(&rule));
    }
}

/// A call back with no project.
fn asking<'a, 'h>(
    source: &'a dyn Fn(&str) -> Option<String>,
    host: &'a mut HostFn<'h>,
    sent: &'a mut Sent,
) -> Asking<'a, 'h> {
    Asking {
        host,
        source,
        sent,
        project: Value::Null,
        content: serde_json::Value::Null,
        own_nodes: false,
    }
}

/// The text of `files` by path, as a project would give it.
fn sources(files: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    let files = files.to_vec();
    move |path: &str| {
        files
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, t)| t.to_string())
    }
}

/// A host that gives `answer` to every call, and the calls it was given.
fn host_giving<'a>(
    answer: &'static str,
    calls: &'a mut Vec<Value>,
) -> impl FnMut(String) -> Result<String, String> + 'a {
    move |text: String| {
        calls.push(serde_json::from_str(&text).unwrap());
        Ok(answer.to_string())
    }
}

const F: &str = "export function f(a: number) { return a }\nexport const g = (b: string) => b\ndeclare function h(): void\ncall({ x: 1 })\n";

fn element(source: &str, kind: &str, nth: usize) -> (u32, u32) {
    let tree = file_tree("f.ts", source).unwrap();
    let n = tree
        .nodes
        .iter()
        .filter(|n| n.kind == kind)
        .nth(nth)
        .unwrap();
    (n.start, n.end)
}

#[test]
fn a_predicate_s_answers_are_kept_by_function_and_unreadable_ones_decline() {
    let source = sources(&[("f.ts", F)]);
    let (fs, fe) = element(F, "FunctionDeclaration", 0);
    let (bs, be) = element(F, "Block", 0);
    let (hs, he) = element(F, "FunctionDeclaration", 1);
    let marker = json!({ "test": 4, "read": "two", "elements": [
        { "file": "f.ts", "function": [fs, fe], "body": [bs, be], "name": "f", "exported": true, "async": false, "scope": "public" },
        { "file": "f.ts", "function": [hs, he], "body": null, "name": "h", "exported": false, "async": false, "scope": "public" },
    ] })
    .to_string();
    let mut calls = Vec::new();
    let (id, kept, _) = tested(
        &marker,
        &mut asking(
            &source,
            &mut host_giving(r#"{"results": [true, false]}"#, &mut calls),
            &mut Sent::default(),
        ),
        None,
    )
    .unwrap();
    assert_eq!(id, 4);
    assert_eq!(kept["f.ts"], std::collections::HashSet::from([(fs, fe)]));
    let handed = &calls[0]["elements"];
    // A declaration with no body is its own function-like node; the engine's facts go along.
    assert_eq!(handed[1]["node"], handed[1]["fn"]);
    assert_eq!(
        (handed[0]["exported"].clone(), handed[0]["scope"].clone()),
        (json!(true), json!("public"))
    );
    assert_eq!(calls[0]["files"].as_array().unwrap().len(), 1);
    // No candidates: the host is not asked.
    let mut none = Vec::new();
    let (_, kept, _) = tested(
        &json!({ "test": 1, "read": "two", "elements": [] }).to_string(),
        &mut asking(
            &source,
            &mut host_giving("{}", &mut none),
            &mut Sent::default(),
        ),
        None,
    )
    .unwrap();
    assert!(kept.is_empty() && none.is_empty());
    for (answer, says) in [
        (r#"{"results": [true]}"#, "no result for each element"),
        (r#"{"results": [1, 2]}"#, "not a boolean"),
        (r#"{"threw": "x"}"#, "threw: x"),
        ("not json", "not JSON"),
    ] {
        let err = tested(
            &marker,
            &mut asking(
                &source,
                &mut host_giving(answer, &mut Vec::new()),
                &mut Sent::default(),
            ),
            None,
        )
        .unwrap_err();
        assert!(err.contains(says), "{says}: {err}");
    }
    // A marker no context said its reading for, or one it does not know: not asked (finding 5738).
    for read in [json!(null), json!("unsaid")] {
        let mut asked = Vec::new();
        let unsaid =
            json!({ "test": 4, "read": read, "elements": [{ "file": "f.ts", "jsx": [] }] });
        let err = tested(
            &unsaid.to_string(),
            &mut asking(
                &source,
                &mut host_giving(r#"{"results": [true]}"#, &mut asked),
                &mut Sent::default(),
            ),
            None,
        )
        .unwrap_err();
        assert!(err.contains("did not say how it reads"), "{err}");
        assert!(asked.is_empty(), "{asked:?}");
    }
    let unspanned =
        json!({ "test": 4, "read": "two", "elements": [{ "file": "f.ts", "jsx": [] }] })
            .to_string();
    assert!(
        tested(
            &unspanned,
            &mut asking(
                &source,
                &mut host_giving(r#"{"results": [true]}"#, &mut Vec::new()),
                &mut Sent::default()
            ),
            None
        )
        .is_err()
    );
}

#[test]
fn a_matcher_s_and_a_key_function_s_answers_are_kept_and_unreadable_ones_decline() {
    let source = sources(&[("f.ts", F)]);
    let tree = file_tree("f.ts", F).unwrap();
    let object = tree
        .nodes
        .iter()
        .position(|n| n.kind == "ObjectLiteralExpression")
        .unwrap();
    let marker =
        json!({ "match": 2, "elements": [{ "file": "f.ts", "node": object }] }).to_string();
    let mut calls = Vec::new();
    let (id, kept) = matched(
        &marker,
        &mut asking(
            &source,
            &mut host_giving(r#"{"results": [true]}"#, &mut calls),
            &mut Sent::default(),
        ),
    )
    .unwrap();
    assert_eq!((id, kept["f.ts"].contains(&object)), (2, true));
    assert_eq!(
        (
            calls[0]["call"].as_str(),
            calls[0]["elements"][0]["node"].as_u64()
        ),
        (Some("matches"), Some(object as u64))
    );
    let (_, kept) = matched(
        &json!({ "match": 2, "elements": [] }).to_string(),
        &mut asking(
            &source,
            &mut host_giving("{}", &mut Vec::new()),
            &mut Sent::default(),
        ),
    )
    .unwrap();
    assert!(kept.is_empty());
    let declined =
        json!({ "match": 2, "declined": "the native view of f.ts is not built" }).to_string();
    assert_eq!(
        matched(
            &declined,
            &mut asking(
                &source,
                &mut host_giving("{}", &mut Vec::new()),
                &mut Sent::default()
            )
        )
        .unwrap_err(),
        "the native view of f.ts is not built"
    );
    assert!(
        matched(
            &marker,
            &mut asking(
                &source,
                &mut host_giving(r#"{"results": ["x"]}"#, &mut Vec::new()),
                &mut Sent::default()
            )
        )
        .unwrap_err()
        .contains("not a boolean")
    );
    assert_eq!(
        (marker_kind(&marker), marker_kind("{}"), marker_kind("no")),
        (Some("match"), None, None)
    );
    // A key function: a key, or a list of keys, per call.
    let (cs, ce) = element(F, "CallExpression", 0);
    let keys = json!({ "key": 3, "elements": [{ "file": "f.ts", "call": [cs, ce] }] }).to_string();
    let mut calls = Vec::new();
    let (id, kept) = keyed(
        &keys,
        &mut asking(
            &source,
            &mut host_giving(r#"{"results": [["a", "b"]]}"#, &mut calls),
            &mut Sent::default(),
        ),
    )
    .unwrap();
    assert_eq!(
        (id, kept["f.ts"][&(cs, ce)].clone()),
        (3, vec!["a".to_string(), "b".to_string()])
    );
    assert_eq!(calls[0]["elements"][0]["call"], true);
    let (_, kept) = keyed(
        &json!({ "key": 3, "elements": [] }).to_string(),
        &mut asking(
            &source,
            &mut host_giving("{}", &mut Vec::new()),
            &mut Sent::default(),
        ),
    )
    .unwrap();
    assert!(kept.is_empty());
    for (answer, says) in [
        (r#"{"results": [7]}"#, "not a key"),
        (r#"{"results": [[7]]}"#, "not text"),
        (r#"{"results": []}"#, "no result for each element"),
    ] {
        let err = keyed(
            &keys,
            &mut asking(
                &source,
                &mut host_giving(answer, &mut Vec::new()),
                &mut Sent::default(),
            ),
        )
        .unwrap_err();
        assert!(err.contains(says), "{says}: {err}");
    }
    let unspanned = json!({ "key": 3, "elements": [{ "file": "f.ts", "call": [cs, ce], "x": 1 }] });
    assert!(
        keyed(
            &unspanned.to_string(),
            &mut asking(
                &source,
                &mut host_giving(r#"{"results": ["k"]}"#, &mut Vec::new()),
                &mut Sent::default()
            )
        )
        .is_ok()
    );
}

#[test]
fn an_element_with_no_node_of_its_span_declines_never_a_guess() {
    let source = sources(&[("f.ts", F), ("bad.ts", "let = ;\n")]);
    for (e, says) in [
        (json!({ "file": "f.ts", "call": [0, 1] }), "the call at"),
        (
            json!({ "file": "f.ts", "jsx": [0, 1] }),
            "the JSX element at",
        ),
        (json!({ "file": "f.ts", "class": 9 }), "class 9 has no node"),
        (
            json!({ "file": "f.ts", "function": [0, 1], "body": null }),
            "the function at",
        ),
        (
            json!({ "file": "gone.ts" }),
            "a file the project does not hold",
        ),
        (
            json!({ "file": "bad.ts", "node": 1 }),
            "the native view of bad.ts is not built",
        ),
    ] {
        let err = handed(std::slice::from_ref(&e), &source, &mut Sent::default()).unwrap_err();
        assert!(err.contains(says), "{e}: {err}");
    }
    // A file whose view is not built hands its module by span (finding 4931), and no view.
    let (elements, files) = handed(
        &[json!({ "file": "bad.ts" })],
        &source,
        &mut Sent::default(),
    )
    .unwrap();
    assert_eq!(elements, [json!({ "file": "bad.ts", "at": null })]);
    assert!(files.is_empty());
    // A file sent before is not sent again; a plain node is handed as it is.
    let mut sent = Sent::default();
    assert!(sent.is_empty());
    let (_, files) = handed(&[json!({ "file": "f.ts", "node": 3 })], &source, &mut sent).unwrap();
    assert_eq!(files.len(), 1);
    let (elements, files) =
        handed(&[json!({ "file": "f.ts", "node": 3 })], &source, &mut sent).unwrap();
    assert_eq!((files.len(), elements[0]["node"].as_u64()), (0, Some(3)));
    assert_eq!(sent.len(), 1);
}

#[test]
fn a_subjects_request_is_a_functions_selection_with_the_stand_in_after_it() {
    let plan =
        json!({ "chain": [{ "name": "functions", "args": [] }, { "name": "that", "args": [] }] });
    let with = selection_plan(&plan).unwrap();
    let chain = with["chain"].as_array().unwrap();
    assert_eq!(chain.len(), 4);
    assert_eq!(chain[3]["args"][0]["host"], json!(SUBJECTS));
    for bad in [
        json!({}),
        json!({ "chain": [{ "name": "modules", "args": [] }] }),
    ] {
        assert!(selection_plan(&bad).is_err(), "{bad}");
    }
    // A selection's own conditions stay in the plan, the stand-in after them; the request runs only
    // the stand-in (`eval::selection_only`).
    let conditioned = json!({ "chain": [
        { "name": "functions", "args": [] },
        { "name": "should", "args": [] },
        { "name": "beAsync", "args": [] },
    ] });
    let cut = selection_plan(&conditioned).unwrap();
    let names: Vec<&str> = cut["chain"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        ["functions", "should", "beAsync", "should", "satisfy"]
    );
    // No marker of the stand-in (nothing selected): no subjects.
    let other = json!({ "fn": 0, "elements": [] }).to_string();
    let source = sources(&[]);
    let (elements, files) = selected(&[other], &source, &mut Sent::default()).unwrap();
    assert!(elements.is_empty() && files.is_empty());
    let ours = json!({ "fn": SUBJECTS, "elements": [] }).to_string();
    assert_eq!(
        selected(&[ours], &source, &mut Sent::default())
            .unwrap()
            .0
            .len(),
        0
    );
}

/// A host that gives each call the next of `answers`, and the calls it was given.
fn host_saying<'a>(
    answers: &'a [&'static str],
    calls: &'a mut Vec<Value>,
) -> impl FnMut(String) -> Result<String, String> + 'a {
    move |text: String| {
        calls.push(serde_json::from_str(&text).unwrap());
        Ok(answers[calls.len() - 1].to_string())
    }
}

const G: &str = "export class Base {}\n";

/// The paths of the views a call was sent.
fn views_sent(c: &Value) -> Vec<String> {
    c["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_call_names_the_project_and_a_wanted_file_is_sent_before_the_call_is_asked_again() {
    let source = sources(&[("f.ts", F), ("g.ts", G)]);
    let mut calls = Vec::new();
    let mut sent = Sent::default();
    {
        let mut host = host_saying(
            &[r#"{"wants": ["g.ts"]}"#, r#"{"results": [true]}"#],
            &mut calls,
        );
        let mut ask = Asking {
            host: &mut host,
            source: &source,
            sent: &mut sent,
            project: json!({ "tsconfig": "/p/tsconfig.json" }),
            content: serde_json::Value::Null,
            own_nodes: false,
        };
        let marker = json!({ "match": 1, "elements": [{ "file": "f.ts", "node": 1 }] }).to_string();
        let (_, kept) = matched(&marker, &mut ask).unwrap();
        assert!(kept["f.ts"].contains(&1));
    }
    assert_eq!(sent.len(), 2, "both files' views are held");
    assert_eq!(calls.len(), 2);
    for call in &calls {
        assert_eq!(call["project"]["tsconfig"], "/p/tsconfig.json");
        assert_eq!(call["call"], "matches");
    }
    let paths = views_sent;
    // The second asking sends only the file the host wanted.
    assert_eq!(
        (paths(&calls[0]), paths(&calls[1])),
        (vec!["f.ts".to_string()], vec!["g.ts".to_string()])
    );
}

#[test]
fn a_want_the_engine_cannot_answer_declines_never_a_loop() {
    let source = sources(&[("f.ts", F), ("g.ts", G), ("bad.ts", "let = ;\n")]);
    let marker = json!({ "match": 1, "elements": [{ "file": "f.ts", "node": 1 }] }).to_string();
    for (answers, says) in [
        (
            &[r#"{"wants": ["f.ts"]}"#][..],
            "asked again for the view of f.ts",
        ),
        (
            &[r#"{"wants": ["/nowhere/gone.ts"]}"#][..],
            "neither the project, the disk nor the host's answer holds",
        ),
        (&[r#"{"wants": []}"#][..], "names no files"),
        (&[r#"{"wants": "g.ts"}"#][..], "names no files"),
        (&[r#"{"wants": [7]}"#][..], "does not name"),
        (&[r#"{"wants" "#][..], "not JSON"),
        (
            &[r#"{"wants": ["bad.ts"]}"#][..],
            "the native view of bad.ts is not built",
        ),
    ] {
        let mut calls = Vec::new();
        let mut host = host_saying(answers, &mut calls);
        let mut sent = Sent::default();
        let err = matched(&marker, &mut asking(&source, &mut host, &mut sent)).unwrap_err();
        assert!(err.contains(says), "{says}: {err}");
    }
}

#[test]
fn a_wanted_file_the_checker_reads_from_memory_is_built_from_the_text_the_host_sent() {
    // ts-morph's lib files are served from memory at `/node_modules/typescript/lib` (finding 5610):
    // no project or disk holds them, so the host sends their text with what it wants.
    let source = sources(&[("f.ts", F)]);
    let lib = "/node_modules/typescript/lib/lib.es5.d.ts";
    let marker = json!({ "match": 1, "elements": [{ "file": "f.ts", "node": 1 }] }).to_string();
    let wants = json!({ "wants": [lib], "texts": { lib: "interface Array<T> { push(...items: T[]): number; }\n" } }).to_string();
    let answers: Vec<&'static str> =
        vec![Box::leak(wants.into_boxed_str()), r#"{"results": [true]}"#];
    let mut calls = Vec::new();
    {
        let mut host = host_saying(&answers, &mut calls);
        let (_, kept) = matched(
            &marker,
            &mut Asking {
                host: &mut host,
                source: &source,
                sent: &mut Sent::default(),
                project: Value::Null,
                content: serde_json::Value::Null,
                own_nodes: false,
            },
        )
        .unwrap();
        assert!(kept["f.ts"].contains(&1));
    }
    let again = &calls[1]["files"];
    assert_eq!(again.as_array().map(Vec::len), Some(1));
    assert_eq!(again[0]["path"], lib);
    // Without its text, the same want declines by name.
    let mut calls = Vec::new();
    let bare = format!(r#"{{"wants": ["{lib}"]}}"#);
    let answers: Vec<&'static str> = vec![Box::leak(bare.into_boxed_str())];
    let mut host = host_saying(&answers, &mut calls);
    let err = matched(
        &marker,
        &mut Asking {
            host: &mut host,
            source: &source,
            sent: &mut Sent::default(),
            project: Value::Null,
            content: serde_json::Value::Null,
            own_nodes: false,
        },
    )
    .unwrap_err();
    assert!(
        err.contains("neither the project, the disk nor the host's answer holds"),
        "{err}"
    );
}

#[test]
fn a_declaration_outside_the_project_is_read_from_the_disk_as_typescript_reads_it() {
    let dir = std::env::temp_dir().join(format!("eess-host-view-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("lib.d.ts");
    std::fs::write(&file, "\u{feff}export declare class Lib {}\n").unwrap();
    let path = file.to_str().unwrap();
    assert_eq!(
        declared(path).as_deref(),
        Some("export declare class Lib {}\n")
    );
    let other = dir.join("notes.txt");
    std::fs::write(&other, "x").unwrap();
    assert_eq!(
        declared(other.to_str().unwrap()),
        None,
        "not a TypeScript file"
    );
    assert_eq!(declared("relative.ts"), None, "not an absolute path");
    assert_eq!(declared(&format!("{path}.missing.ts")), None);
    // Asked for by the host, it is sent.
    let source = sources(&[("f.ts", F)]);
    let wants = format!(r#"{{"wants": ["{path}"]}}"#);
    let answers: Vec<&'static str> =
        vec![Box::leak(wants.into_boxed_str()), r#"{"results": [false]}"#];
    let mut calls = Vec::new();
    {
        let mut host = host_saying(&answers, &mut calls);
        let mut sent = Sent::default();
        let marker = json!({ "match": 1, "elements": [{ "file": "f.ts", "node": 1 }] }).to_string();
        matched(&marker, &mut asking(&source, &mut host, &mut sent)).unwrap();
    }
    assert_eq!(calls[1]["files"][0]["path"], path);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_project_is_named_by_its_tsconfig_s_absolute_path() {
    let project = |chain: Value| project_field(&json!({ "chain": chain }), "/work/app");
    assert_eq!(
        project(json!([{ "name": "project", "args": ["./config/../tsconfig.json"] }])),
        json!({ "tsconfig": "/work/app/tsconfig.json" })
    );
    assert_eq!(
        project(json!([{ "name": "project", "args": ["/abs/./tsconfig.json"] }])),
        json!({ "tsconfig": "/abs/tsconfig.json" })
    );
    assert_eq!(
        project(json!([{ "name": "workspace", "args": [["a/tsconfig.json", "b/tsconfig.json"]] }])),
        json!({ "tsconfigs": ["/work/app/a/tsconfig.json", "/work/app/b/tsconfig.json"] })
    );
    assert_eq!(
        project(json!([{ "name": "project", "args": [7] }])),
        Value::Null
    );
    assert_eq!(project_field(&Value::Null, "/work"), Value::Null);
    assert_eq!(normalized("a/./b/../c"), "a/c");
}

/// One type's facts as the host answers them.
fn facts_json(text: &str, nn: &str) -> String {
    format!(
        r#"{{"text": "{text}", "nonNullable": {{"text": "{nn}", "string": false, "number": true, "boolean": false, "array": false, "union": null, "stringLiteral": null, "element": null}}}}"#
    )
}

#[test]
fn type_reads_are_kept_by_function_and_unreadable_answers_decline() {
    use crate::type_reads::{Answer, asked};
    let source = sources(&[("f.ts", F)]);
    let (fs, fe) = element(F, "FunctionDeclaration", 0);
    let (bs, be) = element(F, "Block", 0);
    let marker = json!({ "types": 0, "read": { "of": "return", "depth": 0 }, "elements": [
        { "file": "f.ts", "function": [fs, fe], "body": [bs, be], "name": "f", "exported": true, "async": false, "scope": "public" },
    ] })
    .to_string();
    let mut calls = Vec::new();
    let answer: &'static str = format!(
        r#"{{"results": [{}]}}"#,
        facts_json("number | undefined", "number")
    )
    .leak();
    let (id, typed) = asked(
        &marker,
        &mut asking(
            &source,
            &mut host_giving(answer, &mut calls),
            &mut Sent::default(),
        ),
    )
    .unwrap();
    assert_eq!(id, 0);
    let Answer::Type(t) = &typed["f.ts"][&(fs, fe)] else {
        panic!("not a type")
    };
    assert_eq!(
        (t.text.as_str(), t.non_nullable.text.as_str()),
        ("number | undefined", "number")
    );
    assert_eq!(calls[0]["call"], "typeReads");
    assert_eq!(calls[0]["read"], json!({ "of": "return", "depth": 0 }));
    assert!(calls[0].get("fn").is_none());
    // No functions: the checker is not asked.
    let mut none = Vec::new();
    let (_, typed_none) = asked(
        &json!({ "types": 2, "elements": [] }).to_string(),
        &mut asking(
            &source,
            &mut host_giving("{}", &mut none),
            &mut Sent::default(),
        ),
    )
    .unwrap();
    assert!(typed_none.is_empty() && none.is_empty());
    for (answer, says) in [
        (r#"{"results": []}"#, "no result for each element"),
        (r#"{"results": [{"text": 1}]}"#, "not one"),
        (
            r#"{"declined": "no checker"}"#,
            "did not answer a type read: no checker",
        ),
        (r#"{"threw": "boom"}"#, "threw: boom"),
        ("not json", "not JSON"),
    ] {
        let err = asked(
            &marker,
            &mut asking(
                &source,
                &mut host_giving(answer, &mut Vec::new()),
                &mut Sent::default(),
            ),
        )
        .unwrap_err();
        assert!(err.contains(says), "{says}: {err}");
    }
    assert!(
        asked(
            "{}",
            &mut asking(
                &source,
                &mut host_giving("{}", &mut Vec::new()),
                &mut Sent::default()
            )
        )
        .is_err()
    );
    let mut odd: Value = serde_json::from_str(&marker).unwrap();
    odd["elements"][0]["function"] = json!([fs]);
    assert!(
        asked(
            &odd.to_string(),
            &mut asking(
                &source,
                &mut host_giving(answer, &mut Vec::new()),
                &mut Sent::default()
            )
        )
        .is_err()
    );
}

#[test]
fn a_return_type_rule_needs_a_host_and_takes_each_answer_once() {
    let plan = json!({ "chain": [
        { "name": "functions", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] }] },
        { "name": "should", "args": [] },
        { "name": "haveReturnTypeMatching", "args": [{ "chain": [{ "name": "matching", "args": [{ "regex": "x", "flags": "" }] }] }] },
    ] });
    let mut registry = crate::eval::Registry::new(0);
    registry.functions.checker = true;
    let rule = crate::eval::rule_of("r", &plan, &HashMap::new(), &mut registry).unwrap();
    assert!(crate::eval::needs_host(&rule));
    assert!(
        crate::eval::set_typed(&rule, 1, crate::type_reads::Answers::new()).is_err(),
        "no such condition"
    );
    crate::eval::set_typed(&rule, 0, crate::type_reads::Answers::new()).unwrap();
    assert!(
        crate::eval::set_typed(&rule, 0, crate::type_reads::Answers::new()).is_err(),
        "answered once"
    );
}

#[test]
fn a_marker_or_an_answer_that_cannot_be_read_declines_never_a_guess() {
    let source = sources(&[("f.ts", F)]);
    let ask = |answer: &'static str, run: &mut dyn FnMut(&mut Asking) -> Result<(), String>| {
        run(&mut asking(
            &source,
            &mut host_giving(answer, &mut Vec::new()),
            &mut Sent::default(),
        ))
    };
    // A marker that is not JSON (never the engine's own): each kind says so.
    assert!(ask("{}", &mut |a| tested("{", a, None).map(|_| ())).is_err());
    assert!(ask("{}", &mut |a| matched("{", a).map(|_| ())).is_err());
    assert!(ask("{}", &mut |a| keyed("{", a).map(|_| ())).is_err());
    assert!(ask("{}", &mut |a| crate::type_reads::asked("{", a).map(|_| ())).is_err());
    assert!(selected(&["{".to_string()], &source, &mut Sent::default()).is_err());
    // A matcher's or a key function's answer that is not JSON.
    let node = json!({ "match": 1, "elements": [{ "file": "f.ts", "node": 1 }] }).to_string();
    let err = ask("not json", &mut |a| matched(&node, a).map(|_| ())).unwrap_err();
    assert!(err.contains("not JSON"), "{err}");
    let (cs, ce) = element(F, "CallExpression", 0);
    let keys = json!({ "key": 3, "elements": [{ "file": "f.ts", "call": [cs, ce] }] }).to_string();
    let err = ask("not json", &mut |a| keyed(&keys, a).map(|_| ())).unwrap_err();
    assert!(err.contains("not JSON"), "{err}");
    // A condition's answer whose findings are not violations.
    let err = violations(r#"{"violations": [{"rule": 1}]}"#).unwrap_err();
    assert!(err.contains("not a violation"), "{err}");
    // A condition's marker that is not JSON.
    let plan = json!({ "chain": [
        { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] }] },
        { "name": "should", "args": [] },
        { "name": "satisfy", "args": [{ "host": 0, "description": "by hand" }] },
    ] });
    let rule = crate::eval::rule_of(
        "r",
        &plan,
        &HashMap::new(),
        &mut crate::eval::Registry::new(0),
    )
    .unwrap();
    assert!(
        ask("{}", &mut |a| answer(&rule, &["{".to_string()], a)
            .map(|_| ()))
        .is_err()
    );
}

/// Finding 4520: a view is sent as text written field by field, never built as values first; the
/// text is the values' text, byte for byte, and so is a request that carries views.
#[test]
fn a_view_written_as_text_is_the_text_of_its_values() {
    let sources = [
        ("f.ts", "foo.bar(1, 'a\\n', `x${y}z`)\n"),
        (
            "g.ts",
            "const é = '😀'; x\n/** doc */\nexport class A extends B { m(): void {} }\n",
        ),
        (
            "h.tsx",
            "export const C = () => <div title=\"t\">{`a${b}c${d}e`}</div>;\n",
        ),
        ("i.ts", "const s = '\\ud800';\nconst t = \"\\\"q\\\\\";\n"),
        ("e.ts", ""),
    ];
    let mut texts = Vec::new();
    let mut values = Vec::new();
    for (path, source) in sources {
        let text = file_view_text(path, source).unwrap();
        let value = file_view(path, source).unwrap();
        assert_eq!(text, value.to_string(), "{path}");
        texts.push(text);
        values.push(value);
    }
    let request = json!({ "call": "evaluate", "fn": 0, "elements": [{ "file": "f.ts", "node": 3 }],
        "context": { "rule": "r" }, "project": { "tsconfig": "/p/tsconfig.json" } });
    // Finding 4523: the views are written into one text, and the request before them.
    let written = || {
        let mut written = Written::default();
        for (path, source) in sources {
            written.add(path, source).unwrap();
        }
        written
    };
    assert_eq!(written().text, texts.join(","));
    let mut whole = request.clone();
    whole["files"] = Value::Array(values.clone());
    assert_eq!(
        with_files(&request.to_string(), written()),
        whole.to_string()
    );
    whole["files"] = Value::Array(Vec::new());
    assert_eq!(
        with_files(&request.to_string(), Written::default()),
        whole.to_string()
    );
    let mut empty = json!({});
    empty["files"] = Value::Array(values);
    assert_eq!(with_files("{}", written()), empty.to_string());
}

/// Finding 4910: a class's and a type's facts carry the span of the compiler's node, the one the
/// walk gives (`getStart()` and `getEnd()`): decorators, modifiers and `export` included, a type
/// alias's `;` too. Where the walk is not built, a frozen population names them by it.
#[test]
fn a_class_s_and_a_type_s_facts_span_the_walk_s_node() {
    let files = [
        (
            "a.ts",
            "/** doc */\n@dec() export class A { m() {} }\nexport default class {}\n\
             abstract class B {}\nexport abstract class C<T> extends B {}\n\
             function f() { class D {} return D }\nnamespace N { export class E {} }\n\
             const x = class {}\n@a @b class F {}\n",
        ),
        (
            "t.ts",
            "// lead\nexport interface I { a: 1 }\ninterface J extends I {}\n\
             export type T = { b: 2 };\ntype U = I | J\nexport default interface K {}\n\
             declare type V = string;\nexport declare interface W {}\n",
        ),
        (
            "d.d.ts",
            "declare class G { m(): void }\nexport declare class H {}\ndeclare interface L {}\n",
        ),
        (
            "u.tsx",
            "// é 😀\nexport class X { r() { return <div/> } }\ntype Y = 'é'\n",
        ),
    ];
    for (path, source) in files {
        let facts =
            crate::reader::read_held(path, source.to_string(), &crate::reader::Matchers::none());
        let tree = crate::ts_kinds::file_tree(path, source).unwrap();
        let counted = (facts.classes.len(), facts.rest.types.len());
        let expected = match path {
            "a.ts" => (7, 0),
            "t.ts" => (0, 7),
            "d.d.ts" => (2, 1),
            _ => (1, 1),
        };
        assert_eq!(counted, expected, "{path}");
        for (k, class) in facts.classes.iter().enumerate() {
            let n = &tree.nodes[class_node(&tree, k).unwrap()];
            assert_eq!(class.span, (n.start, n.end), "{path}: class {k}");
        }
        for (k, ty) in facts.rest.types.iter().enumerate() {
            let n = &tree.nodes[type_node(&tree, k).unwrap()];
            assert_eq!(ty.span, (n.start, n.end), "{path}: type {k}");
        }
    }
}

/// The node the host finds for a spanned element (finding 4923), found in the walk as the host finds
/// it in its own source file: the innermost node with that span and one of its kinds (any but a
/// syntax list for none), and for a function its function-like node.
fn spanned_in(tree: &Tree, utf16: &[u32], s: &Value) -> (usize, Option<usize>) {
    let byte = |u: &Value| {
        utf16
            .iter()
            .position(|x| u64::from(*x) == u.as_u64().unwrap())
            .unwrap() as u32
    };
    let find = |at: &Value| -> usize {
        let kinds: Vec<&str> = at["kinds"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k.as_str().unwrap())
            .collect();
        spanned(tree, byte(&at["start"]), byte(&at["end"]), &kinds).unwrap()
    };
    if s["at"].is_null() {
        return (0, None);
    }
    let node = find(&s["at"]);
    let Some(f) = s.get("fn") else {
        return (node, None);
    };
    let like: Vec<&str> = f["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_str().unwrap())
        .collect();
    if f["body"].is_null() {
        return (node, like.contains(&tree.nodes[node].kind).then_some(node));
    }
    let mut up = tree.nodes[find(&f["body"])].parent;
    while let Some(p) = up {
        if like.contains(&tree.nodes[p].kind) {
            break;
        }
        up = tree.nodes[p].parent;
    }
    (node, up)
}

/// An element of a file whose view is not built is handed by its span (finding 4923). In every file
/// the walk does rebuild, the span and kinds [`spanned_element`] hands name the node [`node_in`]
/// finds for the view, and for a function its function-like node: modules, classes, types, calls,
/// JSX elements and functions of every form `getNode()` names, in UTF-16 text.
#[test]
fn a_spanned_element_names_the_node_the_view_hands() {
    let files = [
        (
            "a.ts",
            "// é 😀\n/** doc */\n@dec() export class A { m() { return f(1) } get g() { return 2 }\n\
             constructor() {} p = () => 3; static s = function () {} }\n\
             export function f(x: number) { return x }\nconst v = async () => { await f(2) }\n\
             const o = { k: () => 1, n() {} }\nexport default class {}\ndeclare function d(): void\n\
             function over(a: string): void\nfunction over(a: unknown) {}\n\
             export interface I { a: 1 }\ntype T = { b: 2 };\nnamespace N { export class E {} }\n",
        ),
        (
            "u.tsx",
            "// é\nexport const C = () => <div a={x(1)}><span/></div>\nexport type Y = 'é'\n",
        ),
    ];
    let mut handed = 0;
    for (path, source) in files {
        let facts =
            crate::reader::read_held(path, source.to_string(), &crate::reader::Matchers::none());
        let tree = crate::ts_kinds::file_tree(path, source).unwrap();
        let utf16 = utf16_offsets(source);
        let mut marked = vec![json!({ "file": path })];
        for (k, c) in facts.classes.iter().enumerate() {
            marked.push(json!({ "file": path, "class": k, "span": [c.span.0, c.span.1] }));
        }
        for (k, t) in facts.rest.types.iter().enumerate() {
            marked.push(json!({ "file": path, "type": k, "span": [t.span.0, t.span.1] }));
        }
        for c in &facts.call_list {
            marked.push(json!({ "file": path, "call": [c.start, c.end] }));
        }
        for j in &facts.rest.jsx {
            marked.push(json!({ "file": path, "jsx": [j.start, j.end] }));
        }
        for f in &facts.functions {
            marked.push(function_element(path, f));
        }
        for e in &marked {
            let s = spanned_element(path, e, &utf16, "").unwrap();
            let viewed = if s["at"].is_null() {
                (0, None)
            } else {
                node_in(&tree, path, e).unwrap()
            };
            assert_eq!(spanned_in(&tree, &utf16, &s), viewed, "{path}: {e} as {s}");
            handed += 1;
        }
    }
    // Not vacuous: 2 modules, 4 classes (one nested in a namespace is no class `classes()` counts),
    // types, calls, JSX elements and functions of every form.
    assert!(handed >= 25, "{handed}");
}

/// `select()` and `subjects()` of elements in a file the walk does not rebuild (a directive in a
/// namespace inside a function, finding 4940) hand them by span, and send no view of that file;
/// another file's elements are its view's nodes, as before (finding 4923). The call back of a hand-written function still declines
/// by why the view is not built (finding 4931).
#[test]
fn a_selection_in_a_file_the_walk_does_not_rebuild_is_handed_by_span() {
    let unbuilt =
        "export function outer() { namespace N { 'use strict'; y; z } h() }\nexport class K {}\n";
    let files = [("/p/n.ts", unbuilt), ("/p/a.ts", "g()\n")];
    let source = sources(&files);
    let marker = json!({ "fn": SUBJECTS, "elements": [
        { "file": "/p/n.ts" },
        { "file": "/p/n.ts", "call": [61, 64] },
        { "file": "/p/n.ts", "class": 0, "span": [67, 84] },
        { "file": "/p/a.ts", "call": [0, 3] },
    ] })
    .to_string();
    let mut sent = Sent::default();
    let (elements, files) = selected(std::slice::from_ref(&marker), &source, &mut sent).unwrap();
    assert_eq!(
        Value::Array(elements),
        json!([
            { "file": "/p/n.ts", "at": null },
            { "file": "/p/n.ts", "at": { "start": 61, "end": 64, "kinds": ["CallExpression"] }, "call": true },
            { "file": "/p/n.ts", "at": { "start": 67, "end": 84, "kinds": ["ClassDeclaration"] } },
            { "file": "/p/a.ts", "node": 3, "call": true },
        ])
    );
    assert_eq!(files.len(), 1);
    assert_eq!(sent.len(), 1);
    // A call back's element is handed as a selection's is (finding 4931).
    let call = json!({ "fn": SUBJECTS, "elements": [{ "file": "/p/n.ts", "call": [61, 64] }] });
    let marked = call["elements"].as_array().unwrap();
    let (back, files) = handed(marked, &source, &mut Sent::default()).unwrap();
    assert_eq!(
        Value::Array(back),
        json!([{ "file": "/p/n.ts", "at": { "start": 61, "end": 64, "kinds": ["CallExpression"] }, "call": true }])
    );
    assert!(files.is_empty());
    // A matcher's candidate is a node of the walk, which such a file has none of: it declines by why.
    let candidate = [json!({ "file": "/p/n.ts", "node": 3 })];
    let declined = handed(&candidate, &source, &mut Sent::default()).unwrap_err();
    assert_eq!(
        declined,
        not_viewed("/p/n.ts", "a directive in a module block")
    );
    assert!(declined.starts_with(
        "the native view of /p/n.ts is not built: a directive in a module block\nFix: "
    ));
    // A body search, which asks for the file's walk itself, is refused by the same words.
    assert_eq!(unwalked("/p/n.ts", unbuilt), declined);
}

/// A hand-written function called back with an element of a file whose view is not built (a
/// directive in a namespace inside a function, finding 4940) is handed that element by its span,
/// as a selection hands it (finding 4931): a condition's `evaluate`, a predicate's `test`, a key function and the
/// checker's type reads, each beside an element of a file the walk rebuilds, handed as its view's
/// node.
#[test]
fn a_call_back_with_an_element_in_a_file_the_walk_does_not_rebuild_is_handed_by_span() {
    let files = [
        (
            "/p/n.ts",
            "export function outer() { namespace N { 'use strict'; y; z } h() }\nexport class K { p = 1 }\n",
        ),
        ("/p/a.ts", "export class A {}\n"),
    ];
    let source = sources(&files);
    let facts = crate::reader::read_held(
        "/p/n.ts",
        files[0].1.to_string(),
        &crate::reader::Matchers::none(),
    );
    let outer = facts.functions.first().unwrap();
    let k = facts.classes.first().unwrap().span;
    let function = function_element("/p/n.ts", outer);
    let class = json!({ "file": "/p/n.ts", "class": 0, "span": [k.0, k.1] });
    let built = json!({ "file": "/p/a.ts", "class": 0, "span": [0, 17] });
    let spanned_class = json!({ "file": "/p/n.ts", "at": { "start": k.0, "end": k.1, "kinds": ["ClassDeclaration"] } });
    let spanned_function = json!({
        "file": "/p/n.ts",
        "at": { "start": outer.start, "end": outer.end, "kinds": FUNCTION_NODES },
        "fn": { "body": { "start": outer.body.unwrap().0, "end": outer.body.unwrap().1, "kinds": [] }, "kinds": FUNCTION_LIKE },
        "name": "outer",
        "exported": true,
        "async": false,
        "scope": "public",
    });
    let built_class = json!({ "file": "/p/a.ts", "node": class_node(&file_tree("/p/a.ts", "export class A {}\n").unwrap(), 0).unwrap() });

    // A predicate's `test`: a module, a function and a class of n.ts, a class of a.ts.
    let mut calls = Vec::new();
    let marker = json!({ "test": 2, "read": "two", "elements": [{ "file": "/p/n.ts" }, function, class, built] })
        .to_string();
    let (_, kept, _) = tested(
        &marker,
        &mut asking(
            &source,
            &mut host_giving(r#"{"results": [true, true, true, false]}"#, &mut calls),
            &mut Sent::default(),
        ),
        None,
    )
    .unwrap();
    assert_eq!(kept["/p/n.ts"].len(), 3);
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0]["elements"],
        json!([{ "file": "/p/n.ts", "at": null }, spanned_function, spanned_class, built_class])
    );
    let sent: Vec<&str> = calls[0]["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap())
        .collect();
    assert_eq!(sent, ["/p/a.ts"], "no view of n.ts is sent");

    // A condition's `evaluate`, over the module and the class.
    let plan = json!({ "chain": [
        { "name": "classes", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] }] },
        { "name": "should", "args": [] },
        { "name": "satisfy", "args": [{ "host": 0, "description": "by hand" }] },
    ] });
    let rule = crate::eval::rule_of(
        "r",
        &plan,
        &HashMap::new(),
        &mut crate::eval::Registry::new(0),
    )
    .unwrap();
    let mut calls = Vec::new();
    let marker = json!({ "fn": 0, "elements": [class, built] }).to_string();
    answer(
        &rule,
        &[marker],
        &mut asking(
            &source,
            &mut host_giving(r#"{"violations": []}"#, &mut calls),
            &mut Sent::default(),
        ),
    )
    .unwrap();
    assert_eq!(calls[0]["call"], "evaluate");
    assert_eq!(calls[0]["elements"], json!([spanned_class, built_class]));

    // `noAnyProperties()`'s type read of a class.
    let mut calls = Vec::new();
    let marker = json!({ "props": 0, "elements": [class] }).to_string();
    let read = property_types(
        &marker,
        &mut asking(
            &source,
            &mut host_giving(r#"{"results": [["number"]]}"#, &mut calls),
            &mut Sent::default(),
        ),
    )
    .unwrap();
    assert_eq!(read[&("/p/n.ts".to_string(), 0)], ["number"]);
    assert_eq!(calls[0]["call"], "typeReads");
    assert_eq!(calls[0]["elements"], json!([spanned_class]));

    // A key function, with the call in n.ts.
    let (cs, ce) = (61, 64);
    let mut calls = Vec::new();
    let marker =
        json!({ "key": 1, "elements": [{ "file": "/p/n.ts", "call": [cs, ce] }] }).to_string();
    let (_, keys) = keyed(
        &marker,
        &mut asking(
            &source,
            &mut host_giving(r#"{"results": ["k"]}"#, &mut calls),
            &mut Sent::default(),
        ),
    )
    .unwrap();
    assert_eq!(keys["/p/n.ts"][&(cs, ce)], ["k"]);
    assert_eq!(
        calls[0]["elements"],
        json!([{ "file": "/p/n.ts", "at": { "start": cs, "end": ce, "kinds": ["CallExpression"] }, "call": true }])
    );
}

/// A checker naming a node in a file holding a form the walk declined until finding 4940 (an
/// import attribute, an import alias of a name, a dotted namespace name, a namespace inside a
/// function): the host wants that file's view, and it is sent, the call asked again. HEAD declined
/// each: `the native view of <path> is not built: <reason>`.
#[test]
fn a_wanted_file_holding_a_form_the_walk_now_rebuilds_is_sent() {
    let forms: [(&'static str, &'static str); 4] = [
        (
            "attr.ts",
            "import data from './d.json' with { type: 'json' }\nexport class Base {}\n",
        ),
        (
            "alias.ts",
            "namespace L { export const v = 1 }\nimport v = L.v\nexport class Base {}\n",
        ),
        (
            "dotted.ts",
            "namespace A.B { export const c = 1 }\nexport class Base {}\n",
        ),
        (
            "inner.ts",
            "export function outer() { namespace N { export const x = 1 } }\nexport class Base {}\n",
        ),
    ];
    for (path, text) in forms {
        let files = [("f.ts", F), (path, text)];
        let source = sources(&files);
        let wants = format!(r#"{{"wants": ["{path}"]}}"#);
        let answers: Vec<&'static str> =
            vec![Box::leak(wants.into_boxed_str()), r#"{"results": [true]}"#];
        let mut calls = Vec::new();
        let mut sent = Sent::default();
        {
            let mut host = host_saying(&answers, &mut calls);
            let marker =
                json!({ "match": 1, "elements": [{ "file": "f.ts", "node": 1 }] }).to_string();
            let (_, kept) = matched(&marker, &mut asking(&source, &mut host, &mut sent))
                .unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(kept["f.ts"].contains(&1), "{path}");
        }
        assert_eq!(calls.len(), 2, "{path}");
        assert_eq!(calls[1]["files"][0]["path"], path);
        assert_eq!(sent.len(), 2, "{path}: both views are held");
    }
}

/// The markers of a trivia matcher, a cross-layer mapping and `noAnyProperties()`'s type reads,
/// and an undecided cause: what cannot be read declines, by what it is, never a guess; what can
/// is kept by file and element.
#[test]
fn trivia_pairs_property_types_and_causes_that_cannot_be_read_decline() {
    let source = sources(&[
        ("f.ts", F),
        ("g.ts", F),
        ("c.ts", "export class C { p: any }\n"),
    ]);
    let ask = |answer: &'static str, run: &mut dyn FnMut(&mut Asking) -> Result<(), String>| {
        run(&mut asking(
            &source,
            &mut host_giving(answer, &mut Vec::new()),
            &mut Sent::default(),
        ))
    };
    let declines = |answer: &'static str,
                    says: &str,
                    run: &mut dyn FnMut(&mut Asking) -> Result<(), String>| {
        let err = ask(answer, run).unwrap_err();
        assert!(err.contains(says), "{says}: {err}");
    };
    // Markers that are not JSON.
    assert!(ask("{}", &mut |a| trivia("{", a).map(|_| ())).is_err());
    assert!(ask("{}", &mut |a| paired("{", a).map(|_| ())).is_err());
    assert!(ask("{}", &mut |a| property_types("{", a).map(|_| ())).is_err());
    assert!(subjects_marked(&["{".to_string()]).is_err());
    // A trivia marker the engine declined says why; its answer that is not JSON.
    let declined = json!({ "trivia": 2, "declined": "no comments here" }).to_string();
    declines("{}", "no comments here", &mut |a| {
        trivia(&declined, a).map(|_| ())
    });
    let node = json!({ "trivia": 2, "elements": [{ "file": "f.ts", "node": 1 }] }).to_string();
    declines("not json", "not JSON", &mut |a| {
        trivia(&node, a).map(|_| ())
    });
    // A mapping: each pair's boolean, by its files.
    let pairs = json!({ "pairs": 5, "elements": [{ "file": "f.ts" }, { "file": "g.ts" }, { "file": "g.ts" }, { "file": "f.ts" }] })
        .to_string();
    let mut kept = None;
    ask(r#"{"results": [true, false]}"#, &mut |a| {
        kept = Some(paired(&pairs, a)?);
        Ok(())
    })
    .unwrap();
    let (id, kept) = kept.unwrap();
    assert_eq!(id, 5);
    assert_eq!(
        kept,
        std::collections::HashSet::from([("f.ts".to_string(), "g.ts".to_string())])
    );
    for (answer, says) in [
        ("not json", "not JSON"),
        (r#"{"results": [true]}"#, "no result for each pair"),
        (r#"{"results": [1, true]}"#, "not a boolean"),
        (r#"{"threw": "x"}"#, "threw: x"),
    ] {
        declines(answer, says, &mut |a| paired(&pairs, a).map(|_| ()));
    }
    let numberless = json!({ "elements": [] }).to_string();
    declines("{}", "without its number", &mut |a| {
        paired(&numberless, a).map(|_| ())
    });
    let (_, none) = {
        let mut out = None;
        ask("{}", &mut |a| {
            out = Some(paired(&json!({ "pairs": 1 }).to_string(), a)?);
            Ok(())
        })
        .unwrap();
        out.unwrap()
    };
    assert!(none.is_empty());
    // Property types: a list of texts per class.
    let props = json!({ "props": 0, "elements": [{ "file": "c.ts", "class": 0 }] }).to_string();
    for (answer, says) in [
        ("not json", "not JSON"),
        (r#"{"results": []}"#, "no result for each element"),
        (r#"{"results": [[1]]}"#, "not texts"),
    ] {
        declines(answer, says, &mut |a| property_types(&props, a).map(|_| ()));
    }
    let unclassed = json!({ "props": 0, "elements": [{ "file": "c.ts" }] }).to_string();
    declines(r#"{"results": [["any"]]}"#, "not a class", &mut |a| {
        property_types(&unclassed, a).map(|_| ())
    });
    // A cause whose `element` or `message` is not a primitive (a file or a line it lacks is read as
    // stock's door reads it: not at all).
    let (fs, fe) = element(F, "FunctionDeclaration", 0);
    let test =
        json!({ "test": 4, "read": "two", "elements": [{ "file": "f.ts", "function": [fs, fe] }] })
            .to_string();
    for (answer, says) in [
        (
            r#"{"results": [[{"line": 1, "element": {"x": 1}, "message": "m"}]]}"#,
            "a cause whose `element` is not text",
        ),
        (
            r#"{"results": [[{"file": "f.ts", "element": "e", "message": [1]}]]}"#,
            "a cause whose `message` is not text",
        ),
    ] {
        declines(answer, says, &mut |a| tested(&test, a, None).map(|_| ()));
    }
}

/// Finding 5152: a marker that names nodes is written as its text, without a value per element;
/// the text is what `json!` of the values writes, byte for byte.
#[test]
fn a_node_marker_is_the_text_of_its_values() {
    let mut marker = NodeMarker::new("match", 7);
    marker.file("src/a \"b\".ts", [1, 5]);
    marker.file("src/c.ts", Vec::new());
    marker.file("src/ü\\d.ts", [3]);
    let values = json!({ "match": 7, "elements": [
        { "file": "src/a \"b\".ts", "node": 1 },
        { "file": "src/a \"b\".ts", "node": 5 },
        { "file": "src/ü\\d.ts", "node": 3 },
    ] });
    assert_eq!(marker.written(), values.to_string());
    assert_eq!(
        NodeMarker::new("trivia", 2).written(),
        json!({ "trivia": 2, "elements": [] }).to_string()
    );
}

/// Finding 5152: a marker that names more nodes than one call holds is asked in calls of whole
/// files, each with the views of its files not sent before, and its answers are kept as one
/// call's would be.
#[test]
fn a_marker_naming_more_nodes_than_a_call_holds_is_asked_in_calls_of_whole_files() {
    let source = sources(&[
        ("a.ts", "export const a = 1\n"),
        ("b.ts", "export const b = 2\n"),
        ("c.ts", "export const c = 3\n"),
        ("d.ts", "export const d = 4\n"),
    ]);
    let files = [
        ("a.ts", 6_000),
        ("b.ts", 6_000),
        ("c.ts", 20_000),
        ("d.ts", 5),
    ];
    let mut marker = NodeMarker::new("match", 4);
    for (path, n) in files {
        marker.file(path, 0..n);
    }
    let marker = marker.written();
    // The host keeps the even nodes, and says which files each call sent views of.
    let mut calls: Vec<(usize, Vec<String>)> = Vec::new();
    let mut host = |text: String| -> Result<String, String> {
        let call: Value = serde_json::from_str(&text).unwrap();
        let elements = call["elements"].as_array().unwrap();
        let sent = call["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["path"].as_str().unwrap().to_string())
            .collect();
        calls.push((elements.len(), sent));
        let results: Vec<bool> = elements
            .iter()
            .map(|e| e["node"].as_u64().unwrap() % 2 == 0)
            .collect();
        Ok(json!({ "results": results }).to_string())
    };
    let (id, kept) = matched(
        &marker,
        &mut asking(&source, &mut host, &mut Sent::default()),
    )
    .unwrap();
    assert_eq!(id, 4);
    for (path, n) in files {
        assert_eq!(kept[path].len(), n.div_ceil(2), "{path}");
        assert!(kept[path].iter().all(|node| node % 2 == 0));
    }
    let by = |paths: &[&str]| paths.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(
        calls,
        vec![
            (12_000, by(&["a.ts", "b.ts"])),
            (20_000, by(&["c.ts"])),
            (5, by(&["d.ts"])),
        ]
    );
    // An answer short of one call's elements declines the rule, as one call's would.
    let short = matched(
        &marker,
        &mut asking(
            &source,
            &mut host_giving(r#"{"results": [true]}"#, &mut Vec::new()),
            &mut Sent::default(),
        ),
    )
    .unwrap_err();
    assert_eq!(short, "the host's answer has no result for each element");
}

/// Finding 5152: the elements of one file are handed with its text read once, not once each.
#[test]
fn a_file_s_elements_are_handed_with_its_text_read_once() {
    let reads = std::cell::Cell::new(0);
    let source = |path: &str| {
        reads.set(reads.get() + 1);
        (path == "f.ts").then(|| F.to_string())
    };
    let marked: Vec<Value> = (0..1_000)
        .map(|node| json!({ "file": "f.ts", "node": node }))
        .collect();
    let (elements, files) = handed(&marked, &source, &mut Sent::default()).unwrap();
    assert_eq!((elements.len(), files.len(), reads.get()), (1_000, 1, 1));
}

/// A predicate's `marker` called back over the project numbered 1 built by hand, the host giving
/// each call the next of `answers`: what the rule keeps, and the calls the host was given.
fn tested_by_hand(
    source: &dyn Fn(&str) -> Option<String>,
    marker: &str,
    answers: &[&'static str],
    own_nodes: bool,
    sent: &mut Sent,
) -> (Result<Kept, String>, Vec<Value>) {
    let mut calls = Vec::new();
    let kept = {
        let mut host = host_saying(answers, &mut calls);
        let mut ask = Asking {
            host: &mut host,
            source,
            sent,
            project: json!({ "held": 1 }),
            content: serde_json::Value::Null,
            own_nodes,
        };
        tested(marker, &mut ask, None).map(|(_, kept, _)| kept)
    };
    (kept, calls)
}

/// Finding 5690: where the host hands the caller its own nodes (a project it built by hand and
/// holds), a predicate's modules are handed as the caller's source files of their paths, with no
/// view written; the host is sent the view of a file only when it asks for it (the caller's project
/// holds no such file), and a file whose view is not built is named back as `unbuilt`, never a
/// decline. Without `own_nodes`, every module's view is sent, as before.
#[test]
fn a_module_of_a_project_the_caller_holds_is_handed_as_its_own_source_file() {
    let source = sources(&[("f.ts", F), ("g.ts", G), ("bad.ts", "let = ;\n")]);
    let marker = json!({ "test": 2, "read": "two", "elements": [{ "file": "f.ts" }, { "file": "g.ts" }, { "file": "bad.ts" }] })
        .to_string();
    let views = views_sent;
    let ask = |answers: &[&'static str], own_nodes: bool, sent: &mut Sent| {
        tested_by_hand(&source, &marker, answers, own_nodes, sent)
    };
    // Held by the caller: one call, no view, each module its own source file.
    let mut sent = Sent::default();
    let (kept, calls) = ask(&[r#"{"results": [true, false, true]}"#], true, &mut sent);
    let kept = kept.unwrap();
    assert!(kept["f.ts"].contains(&MODULE_KEY) && kept["bad.ts"].contains(&MODULE_KEY));
    assert!(!kept.contains_key("g.ts"));
    assert_eq!(calls.len(), 1);
    assert!(views(&calls[0]).is_empty());
    assert!(sent.is_empty(), "no view is held: none was sent");
    for (e, path) in calls[0]["elements"]
        .as_array()
        .unwrap()
        .iter()
        .zip(["f.ts", "g.ts", "bad.ts"])
    {
        assert_eq!(
            e,
            &json!({ "file": path, "node": 0, "own": true, "viewless": true })
        );
    }
    // A module the caller's project does not hold: its view is sent when the host asks for it, and
    // one whose view is not built is named back; then the same call is asked again.
    let mut sent = Sent::default();
    let (kept, calls) = ask(
        &[
            r#"{"wants": ["g.ts", "bad.ts"]}"#,
            r#"{"results": [false, true, false]}"#,
        ],
        true,
        &mut sent,
    );
    assert!(kept.unwrap()["g.ts"].contains(&MODULE_KEY));
    assert_eq!(calls.len(), 2);
    assert_eq!(views(&calls[1]), vec!["g.ts".to_string()]);
    assert_eq!(calls[1]["unbuilt"], json!(["bad.ts"]));
    assert_eq!(calls[0]["elements"], calls[1]["elements"]);
    assert_eq!(sent.len(), 1, "the view sent is held");
    // A view the host holds already: the module says so (no `viewless`), and nothing is sent.
    let (_, calls) = ask(&[r#"{"results": [false, false, false]}"#], true, &mut sent);
    assert_eq!(
        calls[0]["elements"][1],
        json!({ "file": "g.ts", "node": 0, "own": true })
    );
    assert!(views(&calls[0]).is_empty());
    // Asked for again, a view not built declines, never a loop.
    let (kept, _) = ask(
        &[r#"{"wants": ["bad.ts"]}"#, r#"{"wants": ["bad.ts"]}"#],
        true,
        &mut Sent::default(),
    );
    assert!(kept.unwrap_err().contains("bad.ts"));
    // Not held by the caller: the views, as before.
    let (_, calls) = ask(
        &[r#"{"results": [true, true, true]}"#],
        false,
        &mut Sent::default(),
    );
    assert_eq!(
        views(&calls[0]),
        vec!["f.ts".to_string(), "g.ts".to_string()]
    );
    assert!(calls[0]["elements"][0].get("own").is_none());
}

/// Finding 5695: where the host hands the caller its own nodes, a function, a call and a class are
/// handed by their spans as the caller's own nodes (`"own": true`, as [`spanned_element`] hands an
/// element of a file whose view is not built), and no view is written. A file the host asks for
/// (the caller's project holds no node there) has those elements handed again by their nodes in its
/// view, sent with it, and the call is asked again. A marker that names a node of the walk, or a
/// host that does not hand its own nodes, is handed the views as before. A frozen population names
/// each by its span and kinds, and builds no walk.
#[test]
fn other_elements_of_a_project_the_caller_holds_are_handed_by_their_spans_as_its_own() {
    let source = sources(&[("f.ts", F), ("g.ts", G)]);
    let none = crate::reader::Matchers::none();
    let f = crate::reader::read_held("f.ts", F.to_string(), &none);
    let g = crate::reader::read_held("g.ts", G.to_string(), &none);
    let mut marked: Vec<Value> = f
        .functions
        .iter()
        .map(|fun| function_element("f.ts", fun))
        .collect();
    marked.extend(
        f.call_list
            .iter()
            .map(|c| json!({ "file": "f.ts", "call": [c.start, c.end], "facts": [] })),
    );
    let span = g.classes[0].span;
    marked.push(json!({ "file": "g.ts", "class": 0, "span": [span.0, span.1] }));
    assert_eq!(marked.len(), 5, "three functions, a call and a class");
    let marker = json!({ "test": 3, "read": "two", "elements": marked }).to_string();
    let ask = |answers: &[&'static str], own_nodes: bool, sent: &mut Sent, marker: &str| {
        tested_by_hand(&source, marker, answers, own_nodes, sent)
    };
    let all = r#"{"results": [true, true, true, true, true]}"#;
    // Held by the caller: one call, no view, each element by its span as the caller's own node.
    let mut sent = Sent::default();
    let (kept, calls) = ask(&[all], true, &mut sent, &marker);
    let kept = kept.unwrap();
    assert_eq!((kept["f.ts"].len(), kept["g.ts"].len()), (4, 1));
    assert_eq!(calls.len(), 1);
    assert!(views_sent(&calls[0]).is_empty());
    assert!(sent.is_empty(), "no view is held: none was sent");
    let utf16 = |text: &str| utf16_offsets(text);
    for (e, m) in calls[0]["elements"].as_array().unwrap().iter().zip(&marked) {
        let text = if m["file"] == "f.ts" { F } else { G };
        let mut own = spanned_element(m["file"].as_str().unwrap(), m, &utf16(text), "").unwrap();
        own["own"] = json!(true);
        assert_eq!(e, &own);
    }
    // The caller's project holds no node in g.ts: its class is handed again by its node in the
    // view, which is sent; f.ts's elements stay the caller's own.
    let mut sent = Sent::default();
    let (kept, calls) = ask(&[r#"{"wants": ["g.ts"]}"#, all], true, &mut sent, &marker);
    assert_eq!(kept.unwrap()["g.ts"].len(), 1);
    assert_eq!(calls.len(), 2);
    assert_eq!(views_sent(&calls[1]), vec!["g.ts".to_string()]);
    assert_eq!(
        calls[1]["elements"][4],
        json!({ "file": "g.ts", "node": node_in(&file_tree("g.ts", G).unwrap(), "g.ts", &marked[4]).unwrap().0 })
    );
    assert_eq!(
        calls[0]["elements"].as_array().unwrap()[..4],
        calls[1]["elements"].as_array().unwrap()[..4]
    );
    assert_eq!(sent.len(), 1, "the view sent is held");
    // Asked for again, it is the view's node the host holds: a want of it declines, never a loop.
    let (kept, calls) = ask(
        &[r#"{"wants": ["g.ts"]}"#, r#"{"wants": ["g.ts"]}"#],
        true,
        &mut Sent::default(),
        &marker,
    );
    assert!(kept.unwrap_err().contains("g.ts"));
    assert_eq!(calls.len(), 2);
    // Not held by the caller, or a marker naming a node of the walk: the views, as before.
    let (_, calls) = ask(&[all], false, &mut Sent::default(), &marker);
    assert_eq!(
        views_sent(&calls[0]),
        vec!["f.ts".to_string(), "g.ts".to_string()]
    );
    assert!(calls[0]["elements"][0].get("own").is_none());
    let nodes = json!({ "test": 3, "read": "two", "elements": [{ "file": "f.ts", "node": 1 }] })
        .to_string();
    let (_, calls) = ask(
        &[r#"{"results": [true]}"#],
        true,
        &mut Sent::default(),
        &nodes,
    );
    assert_eq!(views_sent(&calls[0]), vec!["f.ts".to_string()]);
    // A population: each by its span and kinds, as the call back hands it.
    let named = population(&marked, &source).unwrap();
    let mut k = 0;
    for file in named.as_array().unwrap() {
        for node in file[1].as_array().unwrap() {
            let m = &marked[k];
            let text = if m["file"] == "f.ts" { F } else { G };
            let at =
                &spanned_element(m["file"].as_str().unwrap(), m, &utf16(text), "").unwrap()["at"];
            assert_eq!(node, &json!([null, at["start"], at["end"], at["kinds"]]));
            k += 1;
        }
    }
    assert_eq!(k, 5);
}

/// Finding 5767: a predicate's calls or JSX elements of a project the caller holds are named in its
/// marker by file and span alone, and handed to the host by file, each path once, each element by
/// its UTF-16 span and the facts the host wraps it in (a call's as `collectCallsOfFiles` lays them
/// out), with no view and no element object. Where the host wants a file, they are handed again one
/// by one as before, each with its facts read from the project; without `own_nodes`, by their views.
#[test]
fn calls_and_jsx_elements_of_a_project_the_caller_holds_are_handed_by_file() {
    const C: &str = "const s = 'é'\na.b('x', y)\nf(g())\n";
    const J: &str = "export const v = <Box id=\"é\"><Row w=\"1\" /></Box>\n";
    let none = crate::reader::Matchers::none();
    let mut project = crate::graphql::no_project();
    for (path, text) in [("c.ts", C), ("v.tsx", J)] {
        let facts = crate::reader::read_held(path, text.to_string(), &none);
        project.files.push(crate::project::File::read(
            path.to_string(),
            Vec::new(),
            facts,
        ));
    }
    let source = sources(&[("c.ts", C), ("v.tsx", J)]);
    let calls = &project.files[0].facts.call_list;
    let jsx = &project.files[1].facts.rest.jsx;
    assert_eq!((calls.len(), jsx.len()), (3, 2));
    let marker = |of: &str, path: &str, spans: Vec<(u32, u32)>| {
        let spans = span_marker(of, [(path, spans), ("empty.ts", Vec::new())]);
        format!(r#"{{"test":3,"read":"two","spans":{spans}}}"#)
    };
    let of_calls = marker(
        "call",
        "c.ts",
        calls.iter().map(|c| (c.start, c.end)).collect(),
    );
    let of_jsx = marker(
        "jsx",
        "v.tsx",
        jsx.iter().map(|j| (j.start, j.end)).collect(),
    );
    let ask = |marker: &str, answers: &[&'static str], own_nodes: bool| {
        let mut asked = Vec::new();
        let kept = {
            let mut host = host_saying(answers, &mut asked);
            let mut sent = Sent::default();
            let mut ask = Asking {
                host: &mut host,
                source: &source,
                sent: &mut sent,
                project: json!({ "held": 1 }),
                content: serde_json::Value::Null,
                own_nodes,
            };
            tested(marker, &mut ask, Some(&project)).map(|(_, kept, _)| kept)
        };
        (kept.unwrap(), asked)
    };
    // By file: each call's UTF-16 span (`é` is one unit and two bytes), then its facts.
    let (kept, asked) = ask(&of_calls, &[r#"{"results": [true, false, true]}"#], true);
    let utf16 = |byte: u32| byte - 1;
    let (ab, f, g) = (&calls[0], &calls[1], &calls[2]);
    assert_eq!(
        asked[0]["own"],
        json!({ "of": "call", "files": [["c.ts", [
            utf16(ab.start), utf16(ab.end), "a", "b", 2, "'x'", null,
            utf16(f.start), utf16(f.end), null, "f", 1, null,
            utf16(g.start), utf16(g.end), null, "g", 0,
        ]]] })
    );
    assert!(asked[0].get("elements").is_none() && asked[0].get("files").is_none());
    assert_eq!(asked[0]["project"], json!({ "held": 1 }));
    let spans: std::collections::HashSet<(u32, u32)> =
        [(ab.start, ab.end), (g.start, g.end)].into();
    assert_eq!(kept["c.ts"], spans, "kept by their byte spans");
    // The host wants the file: each call handed again by its span as the caller's own node, with
    // its facts.
    let (again, asked) = ask(
        &of_calls,
        &[
            r#"{"wants": ["c.ts"]}"#,
            r#"{"results": [true, false, true]}"#,
        ],
        true,
    );
    assert_eq!(again, kept);
    let text = utf16_offsets(C);
    for (e, c) in asked[1]["elements"].as_array().unwrap().iter().zip(calls) {
        let named = json!({ "file": "c.ts", "call": [c.start, c.end], "facts": c.handed(C) });
        let mut own = spanned_element("c.ts", &named, &text, "").unwrap();
        own["own"] = json!(true);
        assert_eq!(e, &own);
    }
    // Not held by the caller: by their views, each with its facts.
    let (_, asked) = ask(&of_calls, &[r#"{"results": [true, true, true]}"#], false);
    assert_eq!(views_sent(&asked[0]), vec!["c.ts".to_string()]);
    assert_eq!(asked[0]["elements"][0]["facts"], ab.handed(C));
    // JSX elements: each one's span and facts.
    let (kept, asked) = ask(&of_jsx, &[r#"{"results": [false, true]}"#], true);
    let (outer, row) = (&jsx[0], &jsx[1]);
    let text = utf16_offsets(J);
    let at = |byte: u32| text[byte as usize];
    assert_eq!(
        asked[0]["own"],
        json!({ "of": "jsx", "files": [["v.tsx", [
            at(outer.start), at(outer.end), outer.handed(),
            at(row.start), at(row.end), row.handed(),
        ]]] })
    );
    assert_eq!(kept["v.tsx"], [(row.start, row.end)].into());
}

/// The sparse UTF-16 offsets give, for every byte of a text and one past it, what the table of
/// every byte gives: ASCII, two-, three- and four-byte characters, a byte inside one, the end
/// (finding 5796); past the end, nothing, and the whole text's units.
#[test]
fn utf16_at_gives_the_table_s_offset_of_every_byte() {
    for text in [
        "",
        "plain ascii",
        "é",
        "a — b 😀 c é\u{10FFFF}d",
        "😀😀",
        "—start and end—",
    ] {
        let table = utf16_offsets(text);
        let sparse = Utf16At::of(text);
        for (byte, units) in table.iter().enumerate() {
            let byte = u32::try_from(byte).unwrap();
            assert_eq!(sparse.at(byte), Some(*units), "{text:?} at byte {byte}");
        }
        let len = u32::try_from(text.len()).unwrap();
        assert_eq!(sparse.at(len + 1), None, "{text:?}");
        assert_eq!(sparse.units(), table.last().copied(), "{text:?}");
    }
}

/// Spike 0726: a project whose read holds another text of a file the host was sent makes the host
/// forget every view, told once; one whose texts are those sent, or that holds no file sent, does
/// not.
#[test]
fn a_read_of_another_text_of_a_file_sent_makes_the_host_forget_its_views() {
    let dir = std::env::temp_dir().join(format!("eess-ts-meet-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
    std::fs::write(dir.join("src/a.ts"), "export const a = 1\n").unwrap();
    std::fs::write(dir.join("src/b.ts"), "export const b = 2\n").unwrap();
    let tsconfigs = vec![dir.join("tsconfig.json").to_string_lossy().into_owned()];
    let read = || {
        crate::loading::read(&tsconfigs, false, &crate::reader::Matchers::none())
            .unwrap()
            .0
    };
    let first = read();
    let b = first
        .files
        .iter()
        .find(|f| f.path.ends_with("/b.ts"))
        .unwrap();
    let mut sent = Sent::default();
    sent.0.insert(b.path.clone(), text_key(&b.facts.source));
    sent.0.insert("/elsewhere/c.ts".to_string(), 7);
    sent.meet(&first);
    assert!(!sent.take_forget(), "the texts sent");
    assert_eq!(sent.len(), 2);
    std::fs::write(dir.join("src/b.ts"), "export const b = 3\n").unwrap();
    sent.meet(&read());
    assert!(sent.take_forget(), "another text of b.ts");
    assert!(!sent.take_forget(), "told once");
    assert!(sent.is_empty(), "every view sent again");
    sent.meet(&read());
    assert!(!sent.take_forget(), "nothing held to forget");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Bug 1144: a project that holds a file no view is built of is handed whole from the host's own
/// tree, so no file is a view beside ts-morph's node. Every element goes by its span, a matcher's
/// candidate by its place in the walk, no view is sent, and each call names the file and why.
#[test]
fn a_project_with_a_file_no_view_is_built_of_is_handed_by_spans_alone() {
    // UTF-16 text (`é`) before the nodes, so their places are not their bytes; a comment, whose own
    // `getPos()` is its start; two syntax lists at one place (the type arguments, and the union).
    const TEXT: &str = "// é\n// b\nexport class K {}\nnew Array<string | undefined>(1);\n";
    let source = sources(&[("f.ts", F), ("k.ts", TEXT)]);
    let tree = file_tree("k.ts", TEXT).unwrap();
    let nodes = |kind: &str| -> Vec<usize> {
        (0..tree.nodes.len())
            .filter(|&i| tree.nodes[i].kind == kind)
            .collect()
    };
    let comment = nodes("SingleLineCommentTrivia")[1];
    let union = nodes("UnionType")[0];
    let lists: Vec<usize> = nodes("SyntaxList")
        .into_iter()
        .filter(|&i| {
            (tree.nodes[i].start, tree.nodes[i].end)
                == (tree.nodes[union].start, tree.nodes[union].end)
        })
        .collect();
    assert_eq!(lists.len(), 2, "two lists at the union's place");
    let elements: Vec<Value> = [comment, lists[0], lists[1]]
        .iter()
        .map(|n| json!({ "file": "k.ts", "node": n }))
        .chain([json!({ "file": "f.ts", "node": 1 })])
        .collect();
    let unviewed = crate::project::Unviewed {
        path: "/p/t.js".to_string(),
        reason: "a form".to_string(),
    };
    let mut calls = Vec::new();
    let mut sent = Sent::default();
    sent.from_own_tree(Some(&unviewed));
    {
        let mut host = host_saying(
            &[
                r#"{"results": [true, false, true, false]}"#,
                r#"{"results": ["a"]}"#,
            ],
            &mut calls,
        );
        let mut ask = asking(&source, &mut host, &mut sent);
        let (_, kept) = matched(
            &json!({ "match": 1, "elements": elements }).to_string(),
            &mut ask,
        )
        .unwrap();
        assert_eq!(
            kept["k.ts"],
            std::collections::HashSet::from([comment, lists[1]])
        );
        let class = json!({ "file": "k.ts", "class": 0, "span": [12, 29] });
        keyed(
            &json!({ "key": 2, "elements": [class] }).to_string(),
            &mut ask,
        )
        .unwrap();
    }
    assert!(sent.is_empty(), "no view was sent");
    for call in &calls {
        assert_eq!(call["files"], json!([]));
        assert_eq!(
            call["unviewed"],
            json!({ "file": "/p/t.js", "reason": "a form" })
        );
    }
    let at = |i: usize| calls[0]["elements"][i]["at"].clone();
    assert_eq!(
        at(0),
        json!({ "walk": comment, "pos": 5, "start": 5, "end": 9, "kinds": ["SingleLineCommentTrivia"] })
    );
    assert_eq!(
        (at(1)["nth"].clone(), at(2)["nth"].clone()),
        (Value::Null, json!(1))
    );
    assert_eq!(at(1)["pos"], at(2)["pos"]);
    assert_eq!(
        calls[1]["elements"],
        json!([{ "file": "k.ts", "at": { "start": 11, "end": 28, "kinds": ["ClassDeclaration"] } }])
    );
    // The next project's every file has a view: handed as before.
    sent.from_own_tree(None);
    let mut calls = Vec::new();
    {
        let mut host = host_saying(&[r#"{"results": [true]}"#], &mut calls);
        let marker = json!({ "match": 1, "elements": [{ "file": "f.ts", "node": 1 }] }).to_string();
        matched(&marker, &mut asking(&source, &mut host, &mut sent)).unwrap();
    }
    assert_eq!(views_sent(&calls[0]), ["f.ts"]);
    assert_eq!(calls[0].get("unviewed"), None);
}

/// A candidate of the file no view is built of has no node to be named by: refused by that reason.
#[test]
fn a_candidate_in_the_file_no_view_is_built_of_is_refused_by_name() {
    let source = sources(&[("bad.ts", "let = ;\n"), ("f.ts", F)]);
    let mut sent = Sent::default();
    sent.from_own_tree(Some(&crate::project::Unviewed {
        path: "bad.ts".to_string(),
        reason: "a form".to_string(),
    }));
    for (file, node, says) in [
        ("bad.ts", 1, "the native view of bad.ts is not built"),
        ("f.ts", 9999, "node 9999 is none of the walk's"),
    ] {
        let mut calls = Vec::new();
        let mut host = host_saying(&[], &mut calls);
        let marker = json!({ "match": 1, "elements": [{ "file": file, "node": node }] });
        let err = matched(
            &marker.to_string(),
            &mut asking(&source, &mut host, &mut sent),
        )
        .unwrap_err();
        assert!(err.contains(says), "{err}");
    }
}
