use super::*;
use std::collections::HashMap;

use crate::eval::{Registry, rule_of, set_element_read};

fn regex(source: &str) -> JsRegex {
    JsRegex::new(source, "").unwrap()
}

/// `extendType(name)`'s two patterns, as the predicate makes them.
fn patterns(name: &str) -> (JsRegex, JsRegex) {
    (
        regex(&format!("^{name}(\\b|$|<)")),
        regex(&format!("\\b{name}\\b")),
    )
}

fn clause(text: &str, resolved: Option<&str>) -> Clause {
    Clause {
        text: text.to_string(),
        resolved: resolved.map(str::to_string),
    }
}

#[test]
fn extend_type_reads_what_the_checker_resolved_as_eess_ts_does() {
    let (c, w) = patterns("Base");
    // An interface: a clause written `Base<T>`, or one that resolves to `Base` (an aliased import).
    let written = Heritage::Interface {
        clauses: vec![clause("Base<string>", None)],
    };
    let aliased = Heritage::Interface {
        clauses: vec![clause("Renamed", Some("Base"))],
    };
    let other = Heritage::Interface {
        clauses: vec![clause("BaseLike", Some("BaseLike"))],
    };
    assert!(extends(&written, "Base", &c, &w));
    assert!(extends(&aliased, "Base", &c, &w));
    assert!(!extends(&other, "Base", &c, &w));
    // An alias: its printed type names it as a word, or a member of its intersection does.
    let printed = Heritage::Alias {
        text: "Partial<Base>".to_string(),
        intersection: vec![],
    };
    let literal = Heritage::Alias {
        text: "{ a: BaseLike; }".to_string(),
        intersection: vec![],
    };
    let part = |name: &str, symbol: Option<&str>, clauses: Vec<Clause>| Heritage::Alias {
        text: "X".to_string(),
        intersection: vec![Part {
            name: name.to_string(),
            symbol: symbol.map(str::to_string),
            clauses,
        }],
    };
    assert!(extends(&printed, "Base", &c, &w));
    assert!(!extends(&literal, "Base", &c, &w));
    assert!(extends(&part("Base", None, vec![]), "Base", &c, &w));
    assert!(extends(&part("B", Some("Base"), vec![]), "Base", &c, &w));
    assert!(extends(
        &part("Mid", Some("Mid"), vec![clause("Base", None)]),
        "Base",
        &c,
        &w
    ));
    assert!(!extends(&part("Mid", Some("Mid"), vec![]), "Base", &c, &w));
}

#[test]
fn the_host_s_answers_are_read_as_each_read_asked_them() {
    let facts = json!({ "text": "string", "nonNullable": { "text": "string", "string": true,
        "number": false, "boolean": false, "array": false, "union": null, "stringLiteral": null,
        "element": null } });
    let props = answer_of(
        "typeProperties",
        &json!([{ "name": "a", "readonly": true }, { "name": "b", "readonly": false }]),
    )
    .unwrap();
    assert_eq!(
        props,
        Answer::Properties(vec![
            Prop {
                name: "a".into(),
                readonly: true
            },
            Prop {
                name: "b".into(),
                readonly: false
            },
        ])
    );
    assert_eq!(
        answer_of("propertyType", &Value::Null).unwrap(),
        Answer::Property(None)
    );
    assert!(matches!(
        answer_of("propertyType", &facts).unwrap(),
        Answer::Property(Some(f)) if f.non_nullable.string
    ));
    let params = answer_of(
        "classParameters",
        &json!([{ "member": "constructor", "name": "x", "type": facts }]),
    )
    .unwrap();
    assert!(matches!(&params, Answer::Parameters(list) if list[0].member == "constructor"));
    assert!(matches!(
        answer_of(
            "heritage",
            &json!({ "clauses": [{ "text": "A", "resolved": null }] })
        )
        .unwrap(),
        Answer::Heritage(Heritage::Interface { .. })
    ));
    assert!(matches!(
        answer_of("heritage", &json!({ "text": "A & B", "intersection": [] })).unwrap(),
        Answer::Heritage(Heritage::Alias { .. })
    ));
    // What is not the read's answer is refused, never read as something else.
    assert!(answer_of("typeProperties", &json!([{ "name": "a" }])).is_err());
    assert!(
        answer_of(
            "typeProperties",
            &json!([{ "name": "a", "readonly": true, "x": 1 }])
        )
        .is_err()
    );
    assert!(answer_of("classParameters", &json!({})).is_err());
    assert!(answer_of("heritage", &json!({ "clauses": [], "text": "A" })).is_err());
    assert!(answer_of("returnShape", &json!([])).is_err());
}

#[test]
fn a_predicate_holds_for_every_element_until_answered_and_then_only_where_it_was_asked() {
    let read = ElementRead::predicate("haveProperty", Of::Property("id".into()), 0);
    assert!(read.holds("a.ts", 0, |_| false));
    let mut answers = HashMap::new();
    answers.insert(("a.ts".to_string(), 0), Answer::Property(None));
    read.set(answers).unwrap();
    assert!(read.holds("a.ts", 0, |a| *a == Answer::Property(None)));
    assert!(!read.holds("a.ts", 1, |_| true));
    assert_eq!(
        read.set(HashMap::new()).err().as_deref(),
        Some("a type read answered twice")
    );
    assert_eq!(
        read.marker(&[json!({ "file": "a.ts", "type": 0, "span": [0, 9] })]),
        json!({ "reads": 0, "read": { "of": "propertyType", "property": "id", "depth": 0 },
            "elements": [{ "file": "a.ts", "type": 0, "span": [0, 9] }] })
    );
}

fn plan(head: &str, steps: Value) -> Value {
    let mut chain = vec![
        json!({ "name": head, "args": [{ "chain": [{ "name": "project", "args": ["tsconfig.json"] }] }] }),
    ];
    chain.extend(steps.as_array().unwrap().iter().cloned());
    json!({ "chain": chain })
}

#[test]
fn a_rule_that_reads_a_type_of_a_class_or_type_is_declined_by_name_without_a_checker() {
    let cases = [
        (
            plan(
                "types",
                json!([{ "name": "should", "args": [] }, { "name": "haveOnlyReadonlyProperties", "args": [] }]),
            ),
            "condition `haveOnlyReadonlyProperties` needs the type checker",
        ),
        (
            plan(
                "classes",
                json!([{ "name": "should", "args": [] }, { "name": "acceptParameterOfType", "args": [{ "chain": [{ "name": "isString", "args": [] }] }] }]),
            ),
            "condition `acceptParameterOfType` needs the type checker",
        ),
        (
            plan(
                "types",
                json!([{ "name": "that", "args": [] }, { "name": "haveProperty", "args": ["id"] }, { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
            ),
            "predicate `haveProperty` needs the type checker",
        ),
        (
            plan(
                "types",
                json!([{ "name": "that", "args": [] }, { "name": "extendType", "args": ["Error"] }, { "name": "should", "args": [] }, { "name": "notExist", "args": [] }]),
            ),
            "predicate `extendType` needs the type checker",
        ),
    ];
    for (plan, why) in cases {
        assert_eq!(
            rule_of("t/r", &plan, &HashMap::new(), &mut Registry::new(0))
                .err()
                .as_deref(),
            Some(why)
        );
        // With a checker, the rule is read, each read numbered and answered once.
        let mut registry = Registry::new(0);
        registry.functions.checker = true;
        let rule = rule_of("t/r", &plan, &HashMap::new(), &mut registry).unwrap();
        assert!(crate::eval::needs_host(&rule));
        assert_eq!(set_element_read(&rule, 0, HashMap::new()), Ok(()));
        assert_eq!(
            set_element_read(&rule, 0, HashMap::new()).err().as_deref(),
            Some("the host answered a type read the rule does not wait on")
        );
    }
}
