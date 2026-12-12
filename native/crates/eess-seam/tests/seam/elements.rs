//! What a caller asks of eess-ts's own predicates, conditions, matchers and builders in
//! JavaScript, answered by the engine (findings 5203 and 5204): a builder's facts read off its plan
//! (`describeRule()`, `globs()`, the assertion facts), and a token's `test`, `evaluate`, `matches`
//! and description on the elements the caller holds, in a project on the disk or built by hand.
use std::path::Path;

use eess_seam::Engine;
use serde_json::{Value, json};

use crate::support::schema::Schema;
use crate::support::{request, scratch};

fn schema() -> Schema {
    Schema::read(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/eess-plan-1.schema.json"),
    )
}

/// The line of a judged answer to `op` with `body`, the request checked against the schema.
fn line(engine: &Engine, schema: &Schema, dir: &Path, op: &str, body: Value) -> Value {
    let r = request("eess-ts", op, Some(dir), body);
    schema
        .check("request", &r)
        .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
    let answer: Value = serde_json::from_str(&engine.judge(&r.to_string())).unwrap();
    schema.check("answer", &answer).unwrap();
    assert!(answer.get("stdout").is_some(), "not judged: {answer}");
    serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap()
}

const SOURCE: &str = "export async function f() {}\nexport function g() {}\n";

fn step(name: &str, args: Value) -> Value {
    json!({ "name": name, "from": "@nielspeter/eess-ts", "args": args })
}

#[test]
fn a_builders_facts_are_read_off_its_plan() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("ts-facts");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("tsconfig.json"), r#"{"include":["src"]}"#).unwrap();
    std::fs::write(dir.join("src/a.ts"), SOURCE).unwrap();
    let project = json!({ "chain": [step("project", json!(["tsconfig.json"]))] });
    let plan = |rest: Vec<Value>| {
        let mut chain = vec![step("functions", json!([project]))];
        chain.extend(rest);
        json!({ "chain": chain })
    };
    let facts = json!([
        "describeRule",
        "globs",
        "assertsSomething",
        "assertionAdvice",
        "assertsCardinality",
        "declaresEmpty"
    ]);
    let asserted = line(
        &engine,
        &schema,
        &dir,
        "rule",
        json!({ "id": "facts", "plan": plan(vec![
        json!({ "name": "that", "args": [] }), json!({ "name": "areAsync", "args": [] }),
        json!({ "name": "resideInFolder", "args": ["**/src/**"] }),
        json!({ "name": "should", "args": [] }), json!({ "name": "notExist", "args": [] }),
        json!({ "name": "rule", "args": [{ "id": "no-async" }] }),
    ]), "facts": facts }),
    );
    let f = &asserted["facts"];
    assert_eq!(asserted["judged"], true, "{asserted}");
    assert_eq!(f["describeRule"]["value"]["id"], "no-async", "{f}");
    assert!(
        f["describeRule"]["value"]["rule"]
            .as_str()
            .unwrap()
            .contains("are async"),
        "{f}"
    );
    assert_eq!(f["assertsSomething"]["value"], true, "{f}");
    // A rule that asserts still has its class's advice, as eess-ts's builder gives it (finding
    // 5330; stock 8595143's `assertionAdvice-of-rules-that-assert` host case).
    assert!(
        f["assertionAdvice"]["value"]
            .as_str()
            .is_some_and(|a| a.starts_with("this rule reached .should() but no condition follows")),
        "{f}"
    );
    // eess-ts's functions `notExist()` asserts cardinality (finding 5206: it was refused).
    assert_eq!(f["assertsCardinality"]["value"], true, "{f}");
    // Any other functions condition does not.
    let exported = line(
        &engine,
        &schema,
        &dir,
        "rule",
        json!({ "id": "exported", "plan": plan(vec![
        json!({ "name": "should", "args": [] }), json!({ "name": "beExported", "args": [] }),
    ]), "facts": ["assertsCardinality"] }),
    );
    assert_eq!(
        exported["facts"]["assertsCardinality"]["value"], false,
        "{exported}"
    );
    assert_eq!(f["declaresEmpty"]["value"], false, "{f}");
    assert!(f["globs"]["value"].to_string().contains("**/src/**"), "{f}");
    // A selection with no condition asserts nothing, and says what to do.
    let bare = line(
        &engine,
        &schema,
        &dir,
        "rule",
        json!({ "id": "bare", "plan": plan(vec![
        json!({ "name": "that", "args": [] }), json!({ "name": "areAsync", "args": [] }),
    ]), "facts": ["assertsSomething", "assertionAdvice"] }),
    );
    assert_eq!(bare["facts"]["assertsSomething"]["value"], false, "{bare}");
    assert!(
        bare["facts"]["assertionAdvice"]["value"].is_string(),
        "{bare}"
    );
}

#[test]
fn a_tokens_test_evaluate_matches_and_description_are_the_engines() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("ts-elements");
    // A project built by hand, sent as its texts.
    let held = json!({ "files": [{ "path": "/m/a.ts", "text": SOURCE }], "also": [], "options": {}, "tsConfigPath": null, "disk": false });
    let function = |name: &str, line: u32, start: u32, end: u32| json!({ "wrapper": "function", "name": name, "line": line, "node": { "kind": "FunctionDeclaration", "file": "/m/a.ts", "start": start, "end": end, "line": line, "name": name } });
    let f = function("f", 1, 0, 28);
    let g = function("g", 2, 29, 51);
    let ask = |method: &str, plan: Value, elements: Value| {
        line(
            &engine,
            &schema,
            &dir,
            "elements",
            json!({ "method": method, "plan": plan, "elements": elements, "tsconfig": [], "held": held, "context": { "rule": "a rule" } }),
        )
    };
    let are_async = json!({ "chain": [step("areAsync", json!([]))] });
    assert_eq!(ask("test", are_async.clone(), json!([f]))["value"], true);
    assert_eq!(ask("test", are_async.clone(), json!([g]))["value"], false);
    let not_exist = json!({ "chain": [step("notExist", json!([]))] });
    let found = ask("evaluate", not_exist, json!([f, g]));
    assert_eq!(found["violations"].as_array().unwrap().len(), 2, "{found}");
    // A metric's finding carries its unit, as eess-ts's does (finding 5210: the JSON shape left it out).
    let complexity = json!({ "chain": [step("maxFunctionComplexity", json!([0]))] });
    let measured = ask("evaluate", complexity, json!([f]));
    assert_eq!(
        measured["violations"][0]["measuredUnit"], "complexity",
        "{measured}"
    );
    let described = line(
        &engine,
        &schema,
        &dir,
        "elements",
        json!({ "method": "describe", "describe": "test", "plan": are_async, "elements": [], "tsconfig": [] }),
    );
    assert_eq!(described["description"], "are async", "{described}");
    let call = json!({ "chain": [step("call", json!(["parseInt"]))] });
    let matcher = line(
        &engine,
        &schema,
        &dir,
        "elements",
        json!({ "method": "describe", "describe": "matches", "plan": call, "elements": [], "tsconfig": [] }),
    );
    assert_eq!(matcher["description"], "call to 'parseInt'", "{matcher}");
    assert_eq!(
        matcher["syntaxKinds"],
        json!(["CallExpression"]),
        "{matcher}"
    );
}

/// Finding 5211, each expectation stock eess 8595143's answer (eess-ts's own functions run on the
/// same values): a token's declared globs, a hand-written predicate's declared globs in a rule's
/// `globs()`, `expression()`'s broad-matcher warning, and a comment matcher's trivia positions.
#[test]
fn a_tokens_globs_warning_and_trivia_are_the_engines() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("ts-elements-5211");
    let describe = |plan: Value| {
        line(
            &engine,
            &schema,
            &dir,
            "elements",
            json!({ "method": "describe", "describe": "globs", "plan": plan, "elements": [], "tsconfig": [] }),
        )
    };
    let token = |name: &str, args: Value| json!({ "chain": [step(name, args)] });
    // `resideInFolder('**/x/**').globs`, `conditionNotImportFrom('**/banned/**').globs`,
    // `areExported().globs`.
    assert_eq!(
        describe(token("resideInFolder", json!(["**/x/**"])))["globs"],
        json!({"op":"any","children":[{"glob":"**/x/**","kind":"parent-dir","base":"absolute"}]})
    );
    assert_eq!(
        describe(token("conditionNotImportFrom", json!(["**/banned/**"])))["globs"],
        json!({"op":"any","children":[{"glob":"**/banned/**","kind":"import-target"}]})
    );
    assert_eq!(
        describe(token("areExported", json!([])))["globs"],
        Value::Null
    );

    // `modules(p).that().satisfy(definePredicate(…, globNode(…))).should().notImportFrom(…)`:
    // the predicate the caller wrote declares its glob, which `globs()` stamps as a selector's.
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("tsconfig.json"), r#"{"include":["src"]}"#).unwrap();
    std::fs::write(dir.join("src/a.ts"), "export const a = 1\n").unwrap();
    let project = json!({ "chain": [step("project", json!(["tsconfig.json"]))] });
    let written = json!({ "host": 0, "description": "reside in '**/nowhere/**'", "predicate": true,
        "globs": { "op": "any", "children": [{ "glob": "**/nowhere/**", "kind": "file-path" }] } });
    let plan = json!({ "chain": [
        step("modules", json!([project])), json!({ "name": "that", "args": [] }),
        json!({ "name": "satisfy", "args": [written] }), json!({ "name": "should", "args": [] }),
        json!({ "name": "notImportFrom", "args": ["**/banned/**"] }),
    ] });
    let facts = line(
        &engine,
        &schema,
        &dir,
        "rule",
        json!({ "id": "written", "plan": plan, "facts": ["globs"] }),
    );
    assert_eq!(
        facts["facts"]["globs"]["value"],
        json!([{"op":"any","children":[{"glob":"**/nowhere/**","kind":"file-path","position":"selector","origin":"reside in '**/nowhere/**'"}]},{"op":"any","children":[{"glob":"**/banned/**","kind":"import-target","position":"condition","origin":"not import from \"**/banned/**\""}]}]),
        "{facts}"
    );

    // A project built by hand: `// lead TODO one\n/* TODO two */ export function f() {} // TODO trail\n…`.
    let source = "// lead TODO one\n/* TODO two */ export function f() {} // TODO trail\nexport function g() {} /* other */\n";
    let held = json!({ "files": [{ "path": "/m/a.ts", "text": source }], "also": [], "options": {}, "tsConfigPath": null, "disk": false });
    let node = |pos: u32, start: u32, end: u32, line: u32, name: &str| json!({ "node": { "kind": "FunctionDeclaration", "file": "/m/a.ts", "pos": pos, "start": start, "end": end, "line": line, "name": name } });
    let (f, g) = (node(0, 32, 54, 2, "f"), node(54, 69, 91, 3, "g"));
    let file = json!({ "node": { "kind": "SourceFile", "file": "/m/a.ts", "pos": 0, "start": 0, "end": 104, "line": 1 } });
    let ask = |method: &str, plan: &Value, element: &Value| {
        line(
            &engine,
            &schema,
            &dir,
            "elements",
            json!({ "method": method, "plan": plan, "elements": [element], "tsconfig": [], "held": held }),
        )
    };
    // `comment('TODO')`: `matchedTriviaPositions(f)` is [0, 17, 55], of g and of the file [];
    // `matches(f)` true, `matches(g)` false.
    let comment = token("comment", json!(["TODO"]));
    assert_eq!(ask("trivia", &comment, &f)["positions"], json!([0, 17, 55]));
    assert_eq!(ask("trivia", &comment, &g)["positions"], json!([]));
    assert_eq!(ask("trivia", &comment, &file)["positions"], json!([]));
    assert_eq!(ask("matches", &comment, &f)["value"], true);
    assert_eq!(ask("matches", &comment, &g)["value"], false);
    // `expression(/par/i).matches(node)` writes its warning (the host, once per matcher).
    let broad = token("expression", json!([{ "regex": "par", "flags": "i" }]));
    let said = ask("matches", &broad, &f);
    assert_eq!(
        said["stderr"],
        "[eess] expression(/par/i) is a broad matcher. Prefer call(), access(), or newExpr() for precise matching.\n",
        "{said}"
    );
    // Any other matcher writes none.
    assert!(ask("matches", &comment, &f).get("stderr").is_none());
}

/// Finding 5206, each expectation stock eess 8595143's answer for the same call (eess-ts's own
/// functions, `s5206.mjs`): a type matcher asked of a type's facts, an identity predicate asked of
/// an element the caller made, a function's type reads answered by the caller's checker, and
/// `describeRule()` of a `crossProject()` rule.
#[test]
fn a_token_asked_outside_a_rule_is_answered_by_the_engine() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("ts-elements-5206");
    let token = |name: &str, args: Value| json!({ "chain": [step(name, args)] });
    // The facts of `string`, `number | undefined`, `'x' | 'y'` and `string[][]` as the host's
    // checker reads them (`factsOf`).
    let plain = |text: &str, string: bool, number: bool| {
        json!({ "text": text, "nonNullable": { "text": text,
        "string": string, "number": number, "boolean": false, "array": false, "union": null, "stringLiteral": null, "element": null } })
    };
    let string = plain("string", true, false);
    let number = json!({ "text": "number | undefined", "nonNullable": plain("number", false, true)["nonNullable"] });
    let literals = json!({ "text": "\"x\" | \"y\"", "nonNullable": { "text": "\"x\" | \"y\"", "string": false, "number": false,
        "boolean": false, "array": false, "union": { "members": 2, "literals": 2 }, "stringLiteral": null, "element": null } });
    let array = |of: &Value, text: &str| {
        json!({ "text": text, "nonNullable": { "text": text, "string": false, "number": false,
        "boolean": false, "array": true, "union": null, "stringLiteral": null, "element": of } })
    };
    let nested = array(&array(&string, "string[]"), "string[][]");
    let types = [&string, &number, &literals, &nested];
    let matched = |matcher: Value| -> Vec<bool> {
        types
            .iter()
            .map(|t| {
                line(&engine, &schema, &dir, "elements", json!({ "method": "type", "plan": matcher, "elements": [], "type": t, "tsconfig": [] }))["value"]
                    .as_bool()
                    .unwrap()
            })
            .collect()
    };
    assert_eq!(
        matched(token("isString", json!([]))),
        [true, false, false, false]
    );
    assert_eq!(
        matched(token("isNumber", json!([]))),
        [false, true, false, false]
    );
    assert_eq!(
        matched(token("isUnionOfLiterals", json!([]))),
        [false, false, true, false]
    );
    let is_string = token("isString", json!([]));
    let of_string = token("arrayOf", json!([is_string]));
    assert_eq!(
        matched(token("arrayOf", json!([of_string]))),
        [false, false, false, true]
    );
    assert_eq!(
        matched(token("matching", json!([{ "regex": "str", "flags": "" }]))),
        [true, false, false, true]
    );
    assert_eq!(
        matched(token("exactly", json!(["number"]))),
        [false, true, false, false]
    );

    // `haveNameMatching(/Serv/)` of `{ getName: () => 'OrderService' }`, `haveNameMatching('^x')` of
    // an element with no name, `areExported()` and `areNotExported()` of `{ isExported: () => false }`.
    let tested = |plan: Value, identity: Value| {
        line(&engine, &schema, &dir, "elements", json!({ "method": "test", "plan": plan, "elements": [{ "identity": identity }], "tsconfig": [] }))["value"].clone()
    };
    assert_eq!(
        tested(
            token(
                "haveNameMatching",
                json!([{ "regex": "Serv", "flags": "" }])
            ),
            json!({ "name": "OrderService" })
        ),
        true
    );
    assert_eq!(
        tested(
            token("haveNameMatching", json!(["^x"])),
            json!({ "name": null })
        ),
        false
    );
    assert_eq!(
        tested(
            token("haveNameEndingWith", json!(["Error"])),
            json!({ "name": "DomainError" })
        ),
        true
    );
    assert_eq!(
        tested(
            token("areExported", json!([])),
            json!({ "exported": false })
        ),
        false
    );
    assert_eq!(
        tested(
            token("areNotExported", json!([])),
            json!({ "exported": false })
        ),
        true
    );

    // `haveParameterOfType(i, isString())` and `haveReturnType(/Promise/)` of a function the caller
    // holds, its types read by the caller's checker: `f(a: string, b: number | undefined, …)`.
    let source = "export async function f(a: string, b: number | undefined): Promise<void> {}\n";
    let held = json!({ "files": [{ "path": "/m/a.ts", "text": source }], "also": [], "options": {}, "tsConfigPath": null, "disk": false });
    let f = json!({ "wrapper": "function", "name": "f", "line": 1, "node": { "kind": "FunctionDeclaration", "file": "/m/a.ts", "pos": 0, "start": 0, "end": 75, "line": 1, "name": "f" } });
    let promise = plain("Promise<void>", false, false);
    let mut asked = Vec::new();
    let mut checked = |plan: Value| -> Value {
        let r = request(
            "eess-ts",
            "elements",
            Some(&dir),
            json!({ "method": "test", "plan": plan, "elements": [f], "tsconfig": [], "held": held }),
        );
        schema.check("request", &r).unwrap();
        let said: Value = serde_json::from_str(&engine.judge_with(&r.to_string(), &mut |text: String| {
            let call: Value = serde_json::from_str(&text).unwrap();
            asked.push(call["read"]["of"].as_str().unwrap().to_string());
            assert_eq!(call["elements"], json!([0]), "{call}");
            Ok(match call["read"]["of"].as_str().unwrap() {
                "parameters" => json!({ "results": [[{ "name": "a", "type": string }, { "name": "b", "type": number }]] }),
                _ => json!({ "results": [promise] }),
            }
            .to_string())
        }))
        .unwrap();
        serde_json::from_str::<Value>(
            said["stdout"]
                .as_str()
                .unwrap_or_else(|| panic!("not judged: {said}")),
        )
        .unwrap()["value"]
            .clone()
    };
    assert_eq!(
        checked(token("haveParameterOfType", json!([0, is_string]))),
        true
    );
    assert_eq!(
        checked(token("haveParameterOfType", json!([1, is_string]))),
        false
    );
    assert_eq!(
        checked(token(
            "haveReturnType",
            json!([{ "regex": "Promise", "flags": "" }])
        )),
        true
    );
    assert_eq!(asked, ["parameters", "parameters", "return"]);

    // Finding 5250: eess-ts's generic `beExported()`, `notExist()` and `conditionHaveNameMatching()`
    // of bare declarations, as `createViolation(node, …)` writes them (`sbare.mjs`).
    let bare_source = "function foo() {}\nconst bar = () => {}\nexport function baz() {}\n";
    let bare_held = json!({ "files": [{ "path": "/m/t.ts", "text": bare_source }], "also": [], "options": {}, "tsConfigPath": null, "disk": false });
    let foo = json!({ "node": { "kind": "FunctionDeclaration", "file": "/m/t.ts", "pos": 0, "start": 0, "end": 17, "line": 1, "name": "foo" } });
    let bar = json!({ "node": { "kind": "VariableDeclaration", "file": "/m/t.ts", "pos": 23, "start": 24, "end": 38, "line": 2, "name": "bar" } });
    let evaluated = |plan: Value, element: &Value| {
        line(&engine, &schema, &dir, "elements", json!({ "method": "evaluate", "plan": plan, "elements": [element], "tsconfig": [], "held": bare_held, "context": { "rule": "test" } }))["violations"].clone()
    };
    let frame = "  > 1 | function foo() {}\n    2 | const bar = () => {}\n    3 | export function baz() {}\n    4 | ";
    assert_eq!(
        evaluated(token("beExported", json!([])), &foo),
        json!([{ "rule": "test", "ruleId": null, "element": "foo", "file": "/m/t.ts", "line": 1, "kind": "violation", "message": "foo is not exported",
            "because": null, "suggestion": null, "docs": null, "codeFrame": frame, "measured": null, "relatedFiles": null }])
    );
    assert_eq!(
        evaluated(token("beExported", json!([])), &bar)[0]["message"],
        "bar is not exported"
    );
    assert_eq!(
        evaluated(token("notExist", json!([])), &foo)[0]["message"],
        "foo should not exist"
    );
    assert_eq!(
        evaluated(
            token(
                "conditionHaveNameMatching",
                json!([{ "regex": "^x", "flags": "" }])
            ),
            &foo
        )[0]["message"],
        "foo does not have a name matching /^x/"
    );

    // A cross-layer pair condition's `evaluate(pairs, context)` (`spairs.mjs`): too few layers, an
    // empty layer, a left file with no pair, and a symbol the right file lacks.
    let context = json!({ "rule": "r", "ruleId": "id/x", "because": "why", "suggestion": "fix it", "docs": "d" });
    let layer = |name: &str, files: Value| json!({ "name": name, "pattern": format!("**/{name}/**"), "files": files });
    let paired = |name: &str, layers: Value, pairs: Value| {
        line(
            &engine,
            &schema,
            &dir,
            "elements",
            json!({ "method": "pairs", "plan": token(name, json!([])), "elements": [], "context": context, "tsconfig": [], "layers": layers, "pairs": pairs }),
        )
    };
    let only = paired(
        "haveMatchingCounterpart",
        json!([layer("only", json!([]))]),
        json!([]),
    );
    assert_eq!(
        only["violations"][0]["message"],
        "A pair condition was evaluated against 0 layer(s) — it needs two, so it judged nothing.",
        "{only}"
    );
    assert_eq!(only["violations"][0]["kind"], "configuration");
    let satisfy = paired(
        "satisfyPairCondition",
        json!([layer("only", json!([]))]),
        json!([]),
    );
    assert_eq!(
        satisfy["violations"][0]["message"],
        "A pair condition was evaluated against 1 layer(s) — it needs two, so it judged nothing."
    );
    let empty = paired(
        "haveMatchingCounterpart",
        json!([layer("e", json!([])), layer("b", json!(["/m/b/y.ts"]))]),
        json!([]),
    );
    assert_eq!(
        empty["violations"][0]["message"],
        "Layer \"e\" matched 0 files — a pairing over an empty layer enforces nothing. Fix the layer glob."
    );
    let two = json!([
        layer("a", json!(["/m/a/x.ts", "/m/a/z.ts"])),
        layer("b", json!(["/m/b/y.ts"]))
    ]);
    let pair =
        json!({ "leftLayer": "a", "rightLayer": "b", "left": "/m/a/x.ts", "right": "/m/b/y.ts" });
    let missing = paired("haveMatchingCounterpart", two.clone(), json!([pair]));
    assert_eq!(
        (
            &missing["violations"][0]["element"],
            &missing["violations"][0]["message"]
        ),
        (
            &json!("z.ts"),
            &json!("File \"z.ts\" in layer \"a\" has no matching counterpart in layer \"b\"")
        )
    );
    assert_eq!(
        paired("haveConsistentExports", two.clone(), json!([pair]))["wants"],
        "symbols"
    );
    let mut with = pair.clone();
    with["leftSymbols"] = json!(["x", "q"]);
    with["rightSymbols"] = json!(["x"]);
    let exports = paired("haveConsistentExports", two, json!([with]));
    assert_eq!(
        exports["violations"][0]["message"],
        "Symbol \"q\" in \"x.ts\" (a) has no counterpart in \"y.ts\" (b)",
        "{exports}"
    );

    // `crossProject(p).side('a', ['x']).side('b', ['y']).describeRule()`, and with `.rule({ id, because })`.
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("tsconfig.json"), r#"{"include":["src"]}"#).unwrap();
    std::fs::write(dir.join("src/a.ts"), "export const a = 1\n").unwrap();
    let project = json!({ "chain": [step("project", json!(["tsconfig.json"]))] });
    let cross = |rest: Vec<Value>| {
        let mut chain = vec![
            step("crossProject", json!([project])),
            json!({ "name": "side", "args": ["a", ["x"]] }),
            json!({ "name": "side", "args": ["b", ["y"]] }),
        ];
        chain.extend(rest);
        json!({ "chain": chain })
    };
    let described = |plan: Value| {
        line(
            &engine,
            &schema,
            &dir,
            "rule",
            json!({ "id": "d", "plan": plan, "facts": ["describeRule"] }),
        )["facts"]["describeRule"]["value"]
            .clone()
    };
    assert_eq!(described(cross(vec![]))["rule"], "crossProject [a <-> b]");
    // Its `globs()` and `assertsCardinality()` are `TerminalBuilder`'s defaults: `[]` and `false`.
    let defaults = line(
        &engine,
        &schema,
        &dir,
        "rule",
        json!({ "id": "d", "plan": cross(vec![]), "facts": ["globs", "assertsCardinality"] }),
    );
    assert_eq!(defaults["facts"]["globs"]["value"], json!([]), "{defaults}");
    assert_eq!(
        defaults["facts"]["assertsCardinality"]["value"], false,
        "{defaults}"
    );
    let named = described(cross(vec![
        json!({ "name": "rule", "args": [{ "id": "r/x", "because": "why" }] }),
    ]));
    assert_eq!(
        (
            &named["rule"],
            &named["id"],
            &named["because"],
            &named["imperative"]
        ),
        (&json!("r/x"), &json!("r/x"), &json!("why"), &json!("why"))
    );
}
