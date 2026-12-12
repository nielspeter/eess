//! What eess-ts's `{"op": "call"}` answers when a host hands arguments that are not the data the
//! function reads (finding 5954): refused by name, the function and why in the reason, never an
//! answer guessed. This is the engine's own protocol with its hosts, which stock eess does not have
//! (its functions are typed), so the refusals are written here, not recorded.
//!
//!   cargo test --offline -p eess-ts-native --test called_refusals
use eess_ts_native::called::answer;
use serde_json::{Value, json};

/// A node the caller holds, as the host sends it: its file's text, its kind and its span.
fn node(text: &str, kind: &str, start: usize, end: usize) -> Value {
    json!({ "$node": { "file": "/m/a.ts", "text": text, "kind": kind, "start": start, "end": end } })
}

#[test]
fn an_argument_that_is_not_the_data_a_call_reads_is_refused_by_name() {
    let run = eess_kernel::Invocation::at("/");
    let site = |extra: Value| {
        let mut s = json!({ "glob": "src/**", "kind": "file-path" });
        if let (Some(s), Some(extra)) = (s.as_object_mut(), extra.as_object()) {
            s.extend(extra.clone());
        }
        s
    };
    let function = node("export function f() {}\n", "FunctionDeclaration", 0, 22);
    let not_a_call = node("f(1)\n", "CallExpression", 0, 1);
    let cases: Vec<(&str, Value, &str)> = vec![
        (
            "diskSet",
            json!(["/nowhere/tsconfig.json", [5]]),
            "diskSet: a glob that is not a text",
        ),
        (
            "hashViolation",
            json!([{ "rule": "r", "element": "e", "file": "a.ts", "line": 1, "message": "m" }, 5]),
            "hashViolation: argument 1 is not a text: 5",
        ),
        (
            "emptyProjectAdvice",
            json!([5]),
            "emptyProjectAdvice: argument 0 is not a text",
        ),
        (
            "syntacticFault",
            json!(["a", "file-path", 5]),
            "syntacticFault: argument 2 is not a text: 5",
        ),
        (
            "syntacticFault",
            json!(["a", "no-kind"]),
            "syntacticFault: not a glob kind: no-kind",
        ),
        (
            "syntacticFault",
            json!(["a", "file-path", "no-base"]),
            "syntacticFault: not a glob base: no-base",
        ),
        (
            "attributeToRuleFile",
            json!(["x", "f.ts"]),
            "attributeToRuleFile: violations that are not a list",
        ),
        (
            "attributeToRuleFile",
            json!([["x"], "f.ts"]),
            "attributeToRuleFile: not a violation",
        ),
        (
            "ruleFileFailure",
            json!(["f.ts", { "error": "m" }, "one"]),
            "ruleFileFailure: a count of rule files that is not a number",
        ),
        (
            "ruleFileFailure",
            json!(["f.ts", { "rule": { "message": "m", "violations": 5 } }, 1]),
            "ruleFileFailure: violations that are not a list",
        ),
        (
            "failureOrViolations",
            json!(["f.ts", { "rule": { "message": 5, "violations": [] } }, 1]),
            "value-not-data: a thrown message that is not text",
        ),
        (
            "formatBaselineDelta",
            json!([{ "after": "x" }]),
            "formatBaselineDelta: a after that is not a count",
        ),
        (
            "createViolation",
            json!([function, "x"]),
            "createViolation: a line that is not a number",
        ),
        (
            "extractCallbacks",
            json!([not_a_call]),
            "no call at the node's span in /m/a.ts",
        ),
        (
            "matchingPaths",
            json!(["src/**", 5]),
            "matchingPaths: paths that are not a list",
        ),
        (
            "matchingPaths",
            json!(["src/**", [{ "path": 5 }]]),
            "a path that is not a text",
        ),
        (
            "isDeadSite",
            json!([site(json!({})), 5]),
            "isDeadSite: not a path universe",
        ),
        (
            "isDeadSite",
            json!([site(json!({ "kind": "no-kind" })), {}]),
            "a site of kind \"no-kind\"",
        ),
        (
            "isDeadSite",
            json!([site(json!({ "base": "no-base" })), {}]),
            "a site of base no-base",
        ),
        (
            "pathUniverse",
            json!([5, "/r"]),
            "pathUniverse: paths that are not a list",
        ),
        (
            "pathUniverse",
            json!([[5], "/r"]),
            "pathUniverse: a path that is not a text",
        ),
        (
            "strictBoundariesDiscovery",
            json!([5, "src/*"]),
            "strictBoundaries: paths that are not a list",
        ),
        (
            "strictBoundariesDiscovery",
            json!([[{ "path": 5 }], "src/*"]),
            "strictBoundaries: a path that is not a text",
        ),
        (
            "strictBoundariesDiscovery",
            json!([[], "src/*", [5]]),
            "strictBoundaries: a shared glob that is not a text",
        ),
        (
            "ruleFilesFindings",
            json!([5, {}]),
            "ruleFilesFindings: entries that are not a list",
        ),
        (
            "ruleFilesFindings",
            json!([[5], {}]),
            "ruleFilesFindings: an entry that is not a text",
        ),
        (
            "ruleFilesFindings",
            json!([["a"], 5]),
            "ruleFilesFindings: not a path universe",
        ),
        (
            "resolverFiles",
            json!([5, "**", "/r"]),
            "resolvers: paths that are not a list",
        ),
        (
            "resolverFiles",
            json!([[5], "**", "/r"]),
            "resolvers: a path that is not a text",
        ),
        (
            "deferredWarningAdvice",
            json!([{}, null, 1, 5]),
            "deferredWarningAdvice: findings that are not a list",
        ),
        (
            "deferredWarningAdvice",
            json!([{}, null, 1, ["x"]]),
            "deferredWarningAdvice: findings holding one that is not a finding",
        ),
    ];
    let mut wrong = Vec::new();
    for (function, args, why) in &cases {
        let args = args.as_array().cloned().unwrap_or_default();
        match answer(function, &args, &run) {
            Err(said) if said.contains(why) => {}
            Err(said) => wrong.push(format!(
                "{function} {args:?}: refused as {said:?}, not {why:?}"
            )),
            Ok(called) => wrong.push(format!("{function} {args:?}: answered {called:?}")),
        }
    }
    if !wrong.is_empty() {
        panic!(
            "{} of {} not refused by name:\n{}",
            wrong.len(),
            cases.len(),
            wrong.join("\n")
        );
    }
}

/// What eess-ts's element calls (`condition.evaluate(elements, context)`, `predicate.test(element)`,
/// a matcher's `matches`, a pair condition asked of pairs) answer when the host hands a recipe, an
/// element, a type's facts or a pair that is not the data they read: refused by name.
#[test]
fn an_element_call_whose_recipe_or_data_is_not_what_it_reads_is_refused_by_name() {
    use eess_ts_native::elements_only::{self as only, Call};
    let call = |method: &'static str,
                plan: &'static Value,
                elements: &'static [Value],
                context: &'static Value| Call {
        method,
        plan,
        elements,
        context,
        tsconfig: &[],
        workspace: false,
        held: None,
        viewed: false,
    };
    let leak = |v: Value| -> &'static Value { Box::leak(Box::new(v)) };
    let leak_list = |v: Vec<Value>| -> &'static [Value] { Box::leak(v.into_boxed_slice()) };
    let none = leak(json!({}));
    let no_step = leak(json!({ "chain": [] }));
    let is_string = leak(json!({ "chain": [{ "name": "isString", "args": [] }] }));
    let are_exported = leak(json!({ "chain": [{ "name": "areExported", "args": [] }] }));
    let counterpart = leak(json!({ "chain": [{ "name": "haveMatchingCounterpart", "args": [] }] }));
    let consistent = leak(json!({ "chain": [{ "name": "haveConsistentExports", "args": [] }] }));
    let layers = json!([
        { "name": "a", "pattern": "a/**", "files": ["a/x.ts"] },
        { "name": "b", "pattern": "b/**", "files": ["b/x.ts"] },
    ]);
    let named_only = leak_list(vec![json!({ "identity": { "name": "a" } })]);
    let mut wrong = Vec::new();
    let mut expect = |what: &str, said: Result<String, String>, why: &str| match said {
        Err(said) if said.contains(why) => {}
        Err(said) => wrong.push(format!("{what}: refused as {said:?}, not {why:?}")),
        Ok(answered) => wrong.push(format!("{what}: answered {answered}")),
    };
    expect(
        "a matcher with no step",
        only::describe(&call("matches", no_step, &[], none)).map(|d| format!("{d:?}")),
        "a matcher not made by one eess-ts function",
    );
    expect(
        "a token with no step",
        only::declared_globs(&call("evaluate", no_step, &[], none)).map(|d| format!("{d:?}")),
        "a token not made by one eess-ts function",
    );
    expect(
        "a type's facts that are not facts",
        only::type_matches(&call("test", is_string, &[], none), &json!("x"))
            .map(|d| format!("{d:?}")),
        "a type's facts this engine does not read",
    );
    expect(
        "areExported() of an element that says nothing of its export",
        only::judge(&call("test", are_exported, named_only, none)).map(|d| format!("{d:?}")),
        "`areExported()` of an element that says nothing of its export",
    );
    let paired = |plan: &'static Value, request: Value| {
        only::pairs(&call("evaluate", plan, &[], none), &request).map(|p| match p {
            only::Paired::Found(found) => format!("found {found:?}"),
            only::Paired::WantsSymbols => "wants symbols".to_string(),
        })
    };
    expect(
        "a pair without its left layer",
        paired(
            counterpart,
            json!({ "layers": layers, "pairs": [{ "rightLayer": "b", "left": "a/x.ts", "right": "b/x.ts" }] }),
        ),
        "a pair without its leftLayer",
    );
    expect(
        "an extractor's symbol that is not text",
        paired(
            consistent,
            json!({ "layers": layers, "pairs": [{ "leftLayer": "a", "rightLayer": "b", "left": "a/x.ts", "right": "b/x.ts", "leftSymbols": [5], "rightSymbols": [] }] }),
        ),
        "an extractor that gave a symbol that is not text",
    );
    if !wrong.is_empty() {
        panic!("{} not refused by name:\n{}", wrong.len(), wrong.join("\n"));
    }
}

/// A GraphQL schema token whose recipe does not hand its function what it takes: refused by name
/// when its words are asked.
#[test]
fn a_schema_token_whose_recipe_lacks_its_argument_is_refused_by_name() {
    use eess_ts_native::elements_only::{Call, describe};
    let from = "@nielspeter/eess-ts/graphql";
    for (step, why) in [
        (
            json!({ "name": "typesNamed", "from": from, "args": [] }),
            "typesNamed() takes a pattern",
        ),
        (
            json!({ "name": "haveFields", "from": from, "args": [5] }),
            "haveFields() with an argument that is not a string",
        ),
    ] {
        let plan = json!({ "chain": [step] });
        let context = json!({});
        let call = Call {
            method: "test",
            plan: &plan,
            elements: &[],
            context: &context,
            tsconfig: &[],
            workspace: false,
            held: None,
            viewed: false,
        };
        match describe(&call) {
            Err(said) => assert!(said.contains(why), "{said:?}, not {why:?}"),
            Ok(words) => panic!("{plan}: described as {words:?}"),
        }
    }
}

/// A recorded call of a builder written outside eess (`check`'s and `baseline`'s mocked entries)
/// whose answer is not the data a receipt or a throw is: refused by name.
#[test]
fn a_recorded_builder_call_that_is_not_a_receipt_or_a_throw_is_refused_by_name() {
    use eess_ts_native::check::mocked::violations;
    let entry = |call: Value| json!({ "kind": "object", "violations": [call] });
    for (call, why) in [
        (
            json!({ "returned": { "violations": 5, "fields": {} } }),
            "the violations it returned",
        ),
        (
            json!({ "returned": { "violations": [], "fields": { "examined": 1, "sourceEmpty": "x" } } }),
            "the receipt's evidence",
        ),
        (
            json!({ "threw": { "error": true, "class": "ArchRuleError", "name": "ArchRuleError", "message": "m", "violations": 5 } }),
            "the ArchRuleError's violations",
        ),
    ] {
        match violations(&entry(call.clone())) {
            Err(said) => assert!(said.contains(why), "{said:?}, not {why:?}"),
            Ok(_) => panic!("{call}: read as a receipt or a throw"),
        }
    }
}
