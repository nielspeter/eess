use super::*;

fn node(file: &str, text: &str, kind: &str, start: usize, end: usize) -> Value {
    json!({ "$node": {
        "file": file,
        "text": text,
        "kind": kind,
        "start": start,
        "end": end,
    } })
}

fn value_of(called: Result<Called, String>) -> Value {
    match called {
        Ok(Called::Value(v, _)) => v,
        other => panic!("not a value: {other:?}"),
    }
}

#[test]
fn a_node_is_read_from_the_text_the_host_sends() {
    let text = "export function f(a: number) {\n  if (a && a > 1) return 1\n  return a ?? 2\n}\n";
    let end = text.trim_end().len();
    let f = node("/m/a.ts", text, "FunctionDeclaration", 0, end);
    let run = eess_kernel::Invocation::at("/");
    assert_eq!(
        value_of(answer("getElementName", std::slice::from_ref(&f), &run)),
        json!("f")
    );
    // 1, the `if`, its `&&` and the `??`.
    assert_eq!(
        value_of(answer(
            "cyclomaticComplexity",
            std::slice::from_ref(&f),
            &run
        )),
        json!(4)
    );
    assert_eq!(
        value_of(answer("cyclomaticComplexity", &[Value::Null], &run)),
        json!(1)
    );
    assert_eq!(value_of(answer("linesOfCode", &[f], &run)), json!(4));
}

#[test]
fn a_node_the_walk_does_not_have_is_refused() {
    let f = node("/m/a.ts", "const a = 1\n", "ClassDeclaration", 0, 11);
    let run = eess_kernel::Invocation::at("/");
    assert!(answer("getElementName", &[f], &run).is_err());
    assert!(answer("noSuchFunction", &[], &run).is_err());
}

#[test]
fn a_node_an_adapter_wraps_is_answered_with_its_facts() {
    // Finding 5630: what `fromMethodDeclaration`, `fromFunctionDeclaration` and
    // `fromFunctionInitializerDeclaration` answer of a caller's node, by its kind and span.
    let text = "export class C { protected async m(): Promise<void> {} }\nconst K = class { k(): void {} }\nfunction f(): void {}\nexport { f }\nexport const a = (async () => 1) as F\n";
    let run = eess_kernel::Invocation::at("/");
    let sf = node("/m/a.ts", text, "SourceFile", 0, text.len());
    let facts = value_of(answer("functionFactsOf", &[sf], &run));
    let of = |kind: &str| -> Vec<Value> {
        facts
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["kind"] == kind)
            .map(|f| json!([f["name"], f["exported"], f["async"], f["scope"]]))
            .collect()
    };
    assert_eq!(
        of("MethodDeclaration"),
        [
            json!(["C.m", true, true, "protected"]),
            json!(["K.k", false, false, "public"])
        ]
    );
    assert_eq!(
        of("FunctionDeclaration"),
        [json!(["f", true, false, "public"])]
    );
    assert_eq!(
        of("VariableDeclaration"),
        [json!(["a", true, true, "public"])]
    );
    // `C.m` at its modifiers, as the compiler's node starts.
    let m = facts
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["name"] == "C.m")
        .unwrap();
    assert_eq!(
        (m["start"].as_u64(), m["end"].as_u64()),
        (Some(17), Some(54))
    );
}

#[test]
fn a_call_is_answered_with_what_its_arch_call_names() {
    // Finding 5630: `fromCallExpression`'s object and method names and the argument folded into
    // `getName({ withArgument })`, as written and elided past 80 UTF-16 units.
    let long = "x".repeat(90);
    let text = format!("app.get('/a', h)\ng(`{long}`)\nvoid import('./m')\n");
    let run = eess_kernel::Invocation::at("/");
    let sf = node("/m/a.ts", &text, "SourceFile", 0, text.len());
    let calls = value_of(answer("collectCalls", std::slice::from_ref(&sf), &run));
    let calls = calls.as_array().unwrap();
    assert_eq!(calls[0]["object"], "app");
    assert_eq!(calls[0]["method"], "get");
    assert_eq!(calls[0]["args"], json!([["'/a'", "'/a'"], null]));
    assert_eq!(calls[1]["object"], Value::Null);
    let elided = format!("`{}…{}`", "x".repeat(37), "x".repeat(37));
    assert_eq!(calls[1]["args"][0][1], json!(elided));
    assert_eq!(calls[2]["method"], "import");
}

#[test]
fn the_calls_of_many_files_are_each_file_s_calls_as_one_flat_list() {
    // Finding 5705: one request for the files of a project, each file's calls `collectCalls`'
    // entries in order; a node that is no source file `null`, which the host asks alone. Finding
    // 5725: each file's calls one flat list, `start, end, object, method, n` and the `n`
    // arguments, each `null`, the text written and elided where the two are the same, else both.
    let run = eess_kernel::Invocation::at("/");
    let texts = [
        "app.get('/a', h)\ng(`x`)\nvoid import('./m')\n".to_string(),
        String::new(),
        "const \u{e9} = f(\"\u{1f600}\".repeat(2), `x${1}`)\n".to_string(),
        format!("f('{}')\n", "y".repeat(100)),
    ];
    let files: Vec<Value> = texts
        .iter()
        .enumerate()
        .map(|(i, t)| node(&format!("/m/{i}.ts"), t, "SourceFile", 0, t.len()))
        .chain([node("/m/c.ts", "f()\n", "CallExpression", 0, 3)])
        .collect();
    let batch = value_of(answer("collectCallsOfFiles", &[json!(files)], &run));
    let batch = batch.as_array().unwrap();
    assert_eq!(batch.len(), 5);
    assert_eq!(batch[4], Value::Null);
    for (i, file) in files.iter().take(4).enumerate() {
        let one = value_of(answer("collectCalls", std::slice::from_ref(file), &run));
        let mut flat = Vec::new();
        for e in one.as_array().unwrap() {
            let args = e["args"].as_array().unwrap();
            flat.extend([
                e["start"].clone(),
                e["end"].clone(),
                e["object"].clone(),
                e["method"].clone(),
                json!(args.len()),
            ]);
            flat.extend(args.iter().map(|a| {
                if !a.is_null() && a[0] == a[1] {
                    a[0].clone()
                } else {
                    a.clone()
                }
            }));
        }
        assert_eq!(batch[i], json!(flat), "file {i}");
    }
    assert_eq!(
        batch[0].as_array().unwrap()[..7],
        [
            json!(0),
            json!(16),
            json!("app"),
            json!("get"),
            json!(2),
            json!("'/a'"),
            Value::Null
        ]
    );
    let long = batch[3].as_array().unwrap();
    assert!(
        long[5].is_array(),
        "a long text is written and elided: {}",
        long[5]
    );
    assert!(answer("collectCallsOfFiles", &[json!(null)], &run).is_err());
}

#[test]
fn an_import_call_is_asked_for_its_callbacks_as_a_call() {
    // `import()` is a call to TypeScript, so a caller hands it to `extractCallbacks` too, and stock
    // answers none (finding 5685).
    let text = "void import('./m', { with: { type: 'json' } })\n";
    let run = eess_kernel::Invocation::at("/");
    let start = text.find("import").unwrap();
    let end = text.find(')').unwrap() + 1;
    let import = node("/m/a.ts", text, "CallExpression", start, end);
    assert_eq!(
        value_of(answer("extractCallbacks", &[import], &run)),
        json!([])
    );
}
