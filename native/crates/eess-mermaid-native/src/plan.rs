//! A class rule as the host's builder recorded it (`eess-plan/1`, ADR-025 clause 4): the chain
//! `classes(diagram(input))…` as the seam carries it (plain objects and arrays, as the host's
//! recorder writes them), read by [`Rule::from_chain`] in the command line's plan shape, and the
//! answers the seam gives: a diagram loaded (`diagram()`), and a rule's evidenced receipt before the
//! filters (the kernel's terminal filters and reports it). What this crate does not read is refused
//! by name; nothing is guessed.
use serde_json::{Map, Value, json};

use crate::model;
use crate::rules::{Refused, Rule, load_diagram_in};
use eess_kernel::jsre::why_refused;
use eess_kernel::recorded_rule::{
    Host, Stopped, receipt_answer, selection_answer, stopped_answer, terminal_answer,
};
use eess_kernel::words::{TYPESCRIPT, Words};

/// A value as the seam's plans write it, in the shape the command line's plans have
/// (`harness/eess-mermaid-native/recorder.mjs`): an array is `{ array }`, an object literal
/// `{ object }`, a made value `{ chain }`, a pattern `{ regex, flags }`.
fn cli_value(v: &Value) -> Value {
    match v {
        Value::Array(a) => json!({ "array": a.iter().map(cli_value).collect::<Vec<_>>() }),
        Value::Object(o) if o.contains_key("regex") || o.contains_key("host") => v.clone(),
        Value::Object(o) if o.contains_key("chain") => json!({ "chain": o["chain"]
            .as_array()
            .into_iter()
            .flatten()
            .map(cli_step)
            .collect::<Vec<_>>() }),
        Value::Object(o) => Value::Object(Map::from_iter([(
            "object".to_string(),
            Value::Object(o.iter().map(|(k, x)| (k.clone(), cli_value(x))).collect()),
        )])),
        other => other.clone(),
    }
}

fn cli_step(s: &Value) -> Value {
    let mut step = json!({ "name": s["name"], "args": s["args"].as_array().into_iter().flatten().map(cli_value).collect::<Vec<_>>() });
    if let Some(from) = s.get("from") {
        step["from"] = from.clone();
    }
    step
}

/// The input of the one `diagram()` call a value was made by.
fn diagram_input(arg: &Value) -> Result<String, Refused> {
    match arg["chain"].as_array().map(Vec::as_slice) {
        Some([d]) if d["name"] == "diagram" => {
            d["args"][0].as_str().map(str::to_string).ok_or_else(|| {
                Refused("diagram() was given something other than a string".to_string())
            })
        }
        _ => Err(Refused(
            "classes() over something other than one diagram() call".to_string(),
        )),
    }
}

/// The seam's answer to `{"op":"diagram","input"}` in the working directory `cwd`: the diagram
/// loaded (its text, and its file when the input named one), or the parse errors
/// `MermaidParseError` carries.
pub fn diagram_answer(input: &str, cwd: &str) -> Value {
    match load_diagram_in(input, cwd) {
        Ok(p) => {
            json!({ "ok": true, "source": p.source, "filePath": p.file_path, "classes": p.classes.len() })
        }
        Err(errors) => json!({ "ok": false, "errors": errors }),
    }
}

/// The seam's answer to `{"op":"function","name","text"}`: a function of the package that reads a
/// diagram's text and answers data (`diagramKind`, `diagramPreamble`, `frontmatterYaml`,
/// `hasTrailingComment`, `mermaidLineMap`'s table), as `{"value"}`; any other is refused by name,
/// `{"refused"}`.
pub fn function_answer(name: &str, text: &str) -> Value {
    match name {
        "diagramKind" => json!({ "value": crate::kind::diagram_kind(text) }),
        "diagramPreamble" => json!({ "value": crate::kind::diagram_preamble(text) }),
        "frontmatterYaml" => json!({ "value": crate::kind::frontmatter_yaml(text) }),
        "hasTrailingComment" => json!({ "value": crate::kind::has_trailing_comment(text) }),
        // `mermaidLineMap(text)`'s table: the block's line of each of Mermaid's lines, in order.
        "mermaidLineMap" => {
            json!({ "value": crate::kind::line_starts(&crate::kind::preprocessed(text)) })
        }
        other => json!({ "refused": format!("{other}() is not judged natively") }),
    }
}

/// The seam's answer to `{"op":"parse","grammar","text"}`: `parseClassDiagram(text)` (`"class"`)
/// or `parseErDiagram(text)` (`"er"`) as data (finding 4591), `{"ok": true, "ast"}`, or the parse
/// errors `MermaidParseError` carries.
pub fn parse_answer(grammar: &str, text: &str) -> Value {
    let parsed = if grammar == "er" {
        model::er_data(text)
    } else {
        model::class_data(text)
    };
    match parsed {
        Ok(ast) => json!({ "ok": true, "ast": ast }),
        Err(errors) => json!({ "ok": false, "errors": errors }),
    }
}

/// The reads of a class diagram, by `what`.
fn class_reads(d: &model::Diagram) -> Value {
    json!({
        "classes": classes_of(d),
        "relationships": relationships_of(d),
        "directives": model::parse_directives(d),
        "references": model::validate_references(d),
    })
}

/// The reads of an ER diagram, by `what`.
fn er_reads(d: &model::ErDiagram) -> Value {
    json!({
        "entities": model::collect_entities(d),
        "erRelationships": model::collect_er_relationships(d),
    })
}

/// `collectClasses`' reading, less each class's node and project, which the host has.
fn classes_of(d: &model::Diagram) -> Value {
    Value::Array(
        model::collect_classes(d)
            .into_iter()
            .map(|c| json!({ "name": c.name, "stereotypes": c.stereotypes, "memberNames": c.member_names, "methodNames": c.method_names }))
            .collect(),
    )
}

/// `collectRelationships`' reading.
fn relationships_of(d: &model::Diagram) -> Value {
    Value::Array(
        d.relationships
            .iter()
            .map(
                |r| json!({ "source": r.lhs, "target": r.rhs, "arrow": r.arrow, "label": r.label }),
            )
            .collect(),
    )
}

/// The seam's answer to `{"op":"read","what","text"}`: what a function of the package reads of a
/// diagram's text (finding 4591): `classes` (`collectClasses`, less each class's node and project,
/// which the host has), `relationships` (`collectRelationships`), `directives`
/// (`parseDirectives`), `references` (`validateReferences`), `entities` (`collectEntities`),
/// `erRelationships` (`collectErRelationships`); and every read of one grammar at once,
/// `classReads` and `erReads`, by `what`, which the host keeps with its tree so a read after the
/// first asks nothing (bug 0708: each read parsed the diagram again). `{"ok": true, "value"}`, or the
/// parse errors.
pub fn read_answer(what: &str, text: &str) -> Value {
    let class = |read: &dyn Fn(&model::Diagram) -> Value| match model::parse_class(text) {
        Ok(d) => json!({ "ok": true, "value": read(&d) }),
        Err(errors) => json!({ "ok": false, "errors": errors }),
    };
    let er = |read: &dyn Fn(&model::ErDiagram) -> Value| match model::parse_er(text) {
        Ok(d) => json!({ "ok": true, "value": read(&d) }),
        Err(errors) => json!({ "ok": false, "errors": errors }),
    };
    match what {
        "classes" => class(&classes_of),
        "relationships" => class(&relationships_of),
        "directives" => class(&model::parse_directives),
        "references" => class(&model::validate_references),
        "classReads" => class(&class_reads),
        "erReads" => er(&er_reads),
        "entities" => er(&model::collect_entities),
        "erRelationships" => er(&model::collect_er_relationships),
        other => json!({ "ok": false, "refused": format!("{other} is not read natively") }),
    }
}

/// The seam's answer to the `request` `{"op":"rule","plan":{"chain"},"select"?,"context"?,"host"?}`
/// in the working directory `cwd`, its hand-written functions called back on `host`:
/// `{"judged": true, "findings", "examined", …}`, the evidenced receipt before the filters, each
/// finding the host's object with `keys`; with `context`, the receipt and the rule as the kernel's
/// `terminal` takes them ([`terminal_answer`]); with `select`, `{"judged": true, "elements", "sourceEmpty"}`, the indices of the classes every
/// predicate admits; `{"judged": false, "reason"}` for a rule this crate does not read; or
/// `{"judged": false, "threw"}`, what a hand-written function threw.
/// What it says is in the words of the request's `host`.
pub fn answer(
    request: &Map<String, Value>,
    select: bool,
    cwd: &str,
    host: Option<&mut Host<'_>>,
) -> Value {
    let mut host = host;
    let plan = request.get("plan").unwrap_or(&Value::Null);
    let mut judged = || -> Result<Value, Stopped> {
        let words = Words::of_host(request.get("host")).map_err(Stopped::Refused)?;
        let refused = |Refused(why): Refused| Stopped::Refused(why_refused(plan, &words, why));
        let chain: Vec<Value> = plan["chain"]
            .as_array()
            .ok_or_else(|| Stopped::Refused("a plan with no chain".to_string()))?
            .iter()
            .map(cli_step)
            .collect();
        let input = diagram_input(&plan["chain"][0]["args"][0]).map_err(refused)?;
        // The one project is the diagram `diagram_input` read of the same argument.
        let rule = Rule {
            words: words.clone(),
            ..Rule::from_chain(&chain, &|_| Ok(0)).map_err(refused)?
        };
        let project = load_diagram_in(&input, cwd).map_err(|errors| {
            Stopped::Refused(format!("the diagram does not parse: {}", errors.join("; ")))
        })?;
        if select {
            return Ok(selection_answer(
                &rule.selected(&project, &mut host)?,
                false,
            ));
        }
        let receipt = rule.evidenced(&project, &mut host)?;
        Ok(if request.get("context") == Some(&Value::Bool(true)) {
            terminal_answer(&receipt, &rule.filtered_by())
        } else {
            receipt_answer(&receipt)
        })
    };
    judged().unwrap_or_else(stopped_answer)
}

/// The seam's answer to `{"op":"rule","plan":{"chain"},"describe":true}`: `describeRule()` of the
/// builder the host recorded, read off its plan as the rule is read to judge it (finding 6053),
/// `{"judged": true, "described": {"rule", "id"?, "because"?, "suggestion"?, "docs"?,
/// "imperative"?}}`; `{"judged": false, "reason"}` for a chain this crate does not read. It loads
/// no diagram: stock's `describeRule()` reads none.
pub fn describe_answer(plan: &Value) -> Value {
    let Some(chain) = plan["chain"].as_array() else {
        return stopped_answer(Stopped::Refused("a plan with no chain".to_string()));
    };
    let chain: Vec<Value> = chain.iter().map(cli_step).collect();
    match Rule::from_chain(&chain, &|_| Ok(0)) {
        Ok(rule) => json!({ "judged": true, "described": rule.describe() }),
        Err(Refused(why)) => stopped_answer(Stopped::Refused(why_refused(plan, &TYPESCRIPT, why))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// [`super::answer`] of a request that says no more than its plan.
    fn answer(plan: &Value, select: bool, cwd: &str, host: Option<&mut Host<'_>>) -> Value {
        let request = Map::from_iter([("plan".to_owned(), plan.clone())]);
        super::answer(&request, select, cwd, host)
    }

    fn plan(steps: Value) -> Value {
        let mut chain = vec![
            json!({ "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [
            { "chain": [{ "name": "diagram", "from": "@nielspeter/eess-mermaid", "args": ["classDiagram\nclass A\nclass B\n<<repository>> B"] }] }
        ] }),
        ];
        chain.extend(steps.as_array().cloned().unwrap_or_default());
        json!({ "chain": chain })
    }

    #[test]
    fn a_rule_is_judged_before_the_filters_and_keeps_its_metadata() {
        let a = answer(
            &plan(json!([
                { "name": "that", "args": [] },
                { "name": "haveStereotype", "args": ["repository"] },
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
                { "name": "rule", "args": [{ "id": "m/no-repo", "because": null }] },
                { "name": "excluding", "args": ["B"] },
            ])),
            false,
            "/",
            None,
        );
        assert_eq!(a["judged"], true, "{a}");
        assert_eq!(a["examined"], 1, "{a}");
        // The exclusion is the kernel terminal's to apply: the receipt still holds the finding.
        assert_eq!(a["findings"][0]["element"], "B", "{a}");
        assert_eq!(a["findings"][0]["ruleId"], "m/no-repo", "{a}");
        assert_eq!(a["findings"][0]["keys"][0], "rule", "{a}");
    }

    /// A pattern is carried to the reader as written, and `.select()` answers the indices of the
    /// classes it admits.
    #[test]
    fn a_pattern_is_read_and_select_answers_the_classes_admitted() {
        let a = answer(
            &plan(json!([
                { "name": "that", "args": [] },
                { "name": "haveNameMatching", "args": [{ "regex": "^B", "flags": "" }] },
            ])),
            true,
            "/",
            None,
        );
        assert_eq!(
            a,
            json!({ "judged": true, "elements": [1], "sourceEmpty": false })
        );
    }

    #[test]
    fn a_step_not_read_and_a_diagram_that_does_not_parse_are_refused_by_name() {
        let a = answer(
            &plan(json!([{ "name": "satisfy", "args": [{ "opaque": "function" }] }])),
            false,
            "/",
            None,
        );
        assert_eq!(a["judged"], false, "{a}");
        assert!(
            a["reason"].as_str().unwrap_or("").contains("satisfy()"),
            "{a}"
        );
        let broken = json!({ "chain": [{ "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [
            { "chain": [{ "name": "diagram", "args": ["classDiagram\nclass {"] }] }
        ] }, { "name": "should", "args": [] }, { "name": "notExist", "args": [] }] });
        let a = answer(&broken, false, "/", None);
        assert!(
            a["reason"]
                .as_str()
                .unwrap_or("")
                .starts_with("the diagram does not parse"),
            "{a}"
        );
        let reason = |plan: Value| answer(&plan, false, "/", None)["reason"].clone();
        assert_eq!(reason(json!({})), "a plan with no chain");
        let given = |arg: Value| {
            reason(
                json!({ "chain": [{ "name": "classes", "from": "@nielspeter/eess-mermaid", "args": [arg] }] }),
            )
        };
        assert_eq!(
            given(json!({ "chain": [{ "name": "diagram", "args": [5] }] })),
            "diagram() was given something other than a string"
        );
        assert_eq!(
            given(json!("classDiagram")),
            "classes() over something other than one diagram() call"
        );
        let d = diagram_answer("classDiagram\nclass {", "/");
        assert_eq!(d["ok"], false, "{d}");
        assert!(d["errors"].as_array().is_some_and(|e| !e.is_empty()), "{d}");
    }

    /// A predicate and a condition the adopter wrote are called back: the predicate over the
    /// classes the ones before it admitted, the condition over the selection, its findings kept
    /// with their own keys; what a function threw stops the rule (ADR-025 clause 6).
    #[test]
    fn hand_written_functions_are_called_back_and_what_they_throw_stops_the_rule() {
        let steps = json!([
            { "name": "that", "args": [] },
            { "name": "haveNameStartingWith", "args": ["B"] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "are odd", "as": "predicate" }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 1, "description": "be fine", "as": "condition" }] },
        ]);
        let mut calls = Vec::new();
        let mut host = |call: Value| -> Result<Value, String> {
            calls.push(call.clone());
            Ok(if call["call"] == "test" {
                json!({ "values": [true] })
            } else {
                json!({
                    "violations": [{ "rule": call["context"]["rule"], "element": "B", "file": "<inline>", "line": 3, "message": "not fine" }],
                    "keys": [["rule", "element", "file", "line", "message"]],
                })
            })
        };
        let a = answer(&plan(steps.clone()), false, "/", Some(&mut host));
        assert_eq!(a["judged"], true, "{a}");
        assert_eq!(
            calls[0]["elements"],
            json!([1]),
            "the predicate sees only what B... admitted"
        );
        assert_eq!(
            calls[1]["context"]["rule"],
            "that have name starting with 'B' and are odd should be fine"
        );
        assert_eq!(a["findings"][0]["message"], "not fine", "{a}");
        assert_eq!(
            a["findings"][0]["keys"],
            json!(["rule", "element", "file", "line", "message"]),
            "{a}"
        );
        let mut throws = |_: Value| -> Result<Value, String> { Ok(json!({ "threw": "no" })) };
        let a = answer(&plan(steps), false, "/", Some(&mut throws));
        assert_eq!(a, json!({ "judged": false, "threw": "no" }));
    }

    /// The parser's value as data, in langium's member order, its own members left out.
    #[test]
    fn a_diagram_parses_to_data_in_langiums_member_order() {
        let a = parse_answer(
            "class",
            "classDiagram\nFoo <|-- Bar\nclass Foo {\n  +int x\n}\n<<service>> Foo\n",
        );
        let ast = &a["ast"];
        let keys = |v: &Value| {
            v.as_object()
                .map(|o| o.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        };
        assert_eq!(
            keys(ast),
            [
                "$type",
                "relationships",
                "classes",
                "stereotypeAssignments",
                "directives",
                "notes"
            ]
        );
        assert_eq!(
            keys(&ast["classes"][0]),
            ["$type", "name", "members", "stereotypes"]
        );
        assert_eq!(
            keys(&ast["stereotypeAssignments"][0]),
            ["$type", "stereotype", "classRef"]
        );
        assert_eq!(ast["relationships"][0]["lhs"], json!({ "$refText": "Foo" }));
        assert_eq!(
            read_answer("classes", "classDiagram\nclass Foo\n<<service>> Foo\n")["value"][0]["stereotypes"],
            json!(["service"])
        );
        assert_eq!(parse_answer("class", "classDiagram\nclass {")["ok"], false);
    }

    /// Bug 0708: a grammar's reads at once answer each read as the read itself answers it.
    #[test]
    fn a_grammars_reads_answer_each_read_as_the_read_does() {
        let class = "%%{init: {'theme':'dark'}}%%\nclassDiagram\nFoo <|-- Bar : extends\nclass Foo {\n  +int x\n  +run() void\n}\n<<service>> Foo\nBaz --> Qux\n";
        let a = read_answer("classReads", class);
        for what in ["classes", "relationships", "directives", "references"] {
            assert_eq!(
                a["value"][what],
                read_answer(what, class)["value"],
                "{what}"
            );
        }
        let er = "erDiagram\nCUSTOMER ||--o{ ORDER : places\nCUSTOMER {\n  string name PK\n}\n";
        let e = read_answer("erReads", er);
        for what in ["entities", "erRelationships"] {
            assert_eq!(e["value"][what], read_answer(what, er)["value"], "{what}");
        }
        assert!(
            a["value"]["classes"]
                .as_array()
                .is_some_and(|c| !c.is_empty())
        );
        assert!(
            e["value"]["entities"]
                .as_array()
                .is_some_and(|c| !c.is_empty())
        );
        assert_eq!(
            read_answer("classReads", "classDiagram\nclass {")["ok"],
            false
        );
    }
}
