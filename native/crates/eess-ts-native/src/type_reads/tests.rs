use super::*;
use serde_json::json;

fn matcher(name: &str, args: Value) -> Value {
    json!({ "chain": [{ "name": name, "args": args }] })
}

fn m(value: Value) -> TypeMatch {
    TypeMatch::of(&value).unwrap()
}

/// A type's facts: its text, and its non-nullable type's text with the flags given.
fn facts(text: &str, nn: &str) -> Facts {
    Facts {
        text: text.to_string(),
        non_nullable: NonNullable {
            text: nn.to_string(),
            string: nn == "string",
            number: nn == "number",
            boolean: nn == "boolean",
            array: false,
            union: None,
            string_literal: None,
            element: None,
        },
    }
}

fn array_of(element: Facts) -> Facts {
    let mut f = facts(
        &format!("{}[]", element.text),
        &format!("{}[]", element.text),
    );
    f.non_nullable.array = true;
    f.non_nullable.element = Some(Box::new(element));
    f
}

fn function(start: u32, end: u32) -> FunctionFact {
    FunctionFact {
        start,
        end,
        ..FunctionFact::default()
    }
}

#[test]
fn each_type_matcher_reads_the_facts_eess_ts_s_matcher_reads() {
    let string = facts("string | undefined", "string");
    let number = facts("number", "number");
    assert!(m(matcher("isString", json!([]))).holds(&string));
    assert!(!m(matcher("isString", json!([]))).holds(&number));
    assert!(m(matcher("isNumber", json!([]))).holds(&number));
    assert!(m(matcher("isBoolean", json!([]))).holds(&facts("boolean", "boolean")));
    // `matching` and `exactly` read the non-nullable type's text.
    let collection = matcher("matching", json!([{ "regex": "^string$", "flags": "" }]));
    assert!(m(collection).holds(&string));
    assert!(m(matcher("exactly", json!(["string"]))).holds(&string));
    assert!(!m(matcher("exactly", json!(["string | undefined"]))).holds(&string));
    let mut literals = facts("\"a\" | \"b\"", "\"a\" | \"b\"");
    literals.non_nullable.union = Some(Union {
        members: 2,
        literals: 2,
    });
    let union = m(matcher("isUnionOfLiterals", json!([])));
    assert!(union.holds(&literals));
    literals.non_nullable.union = Some(Union {
        members: 2,
        literals: 1,
    });
    assert!(!union.holds(&literals));
    literals.non_nullable.union = Some(Union {
        members: 1,
        literals: 1,
    });
    assert!(!union.holds(&literals) && !union.holds(&string));
    let mut created = facts("\"created_at\"", "\"created_at\"");
    created.non_nullable.string_literal = Some("created_at".to_string());
    assert!(m(matcher("isStringLiteral", json!([]))).holds(&created));
    assert!(m(matcher("isStringLiteral", json!(["created_at"]))).holds(&created));
    assert!(!m(matcher("isStringLiteral", json!(["id"]))).holds(&created));
    assert!(!m(matcher("isStringLiteral", json!([]))).holds(&string));
    // `arrayOf` reads the element type, as deep as it nests.
    let strings = array_of(facts("string", "string"));
    let of_strings = m(matcher("arrayOf", json!([matcher("isString", json!([]))])));
    assert_eq!(of_strings.depth(), 1);
    assert!(of_strings.holds(&strings) && !of_strings.holds(&string));
    let nested = m(matcher(
        "not",
        json!([matcher(
            "arrayOf",
            json!([matcher("arrayOf", json!([matcher("isNumber", json!([]))]))])
        )]),
    ));
    assert_eq!(nested.depth(), 2);
    assert!(!nested.holds(&array_of(array_of(facts("number", "number")))));
    assert!(nested.holds(&strings));
    let both = m(matcher(
        "and",
        json!([
            matcher("isString", json!([])),
            matcher("exactly", json!(["string"]))
        ]),
    ));
    assert!(both.holds(&string) && !both.holds(&number));
    let either = m(matcher(
        "or",
        json!([
            matcher("isString", json!([])),
            matcher("isNumber", json!([]))
        ]),
    ));
    assert!(either.holds(&number) && !either.holds(&facts("void", "void")));
    assert!(m(matcher("and", json!([]))).holds(&number));
    assert!(!m(matcher("or", json!([]))).holds(&number));
    assert_eq!(m(matcher("or", json!([]))).depth(), 0);
}

#[test]
fn a_type_matcher_this_engine_cannot_read_is_declined_by_name() {
    for (value, says) in [
        (
            matcher("matching", json!([{ "regex": "x", "flags": "g" }])),
            "keeps its place",
        ),
        (matcher("matching", json!([])), "takes a regular expression"),
        (
            matcher("matching", json!([{ "flags": "" }])),
            "takes a regular expression",
        ),
        (matcher("exactly", json!([3])), "takes the type's text"),
        (
            matcher("isStringLiteral", json!([3])),
            "takes the literal's text",
        ),
        (matcher("not", json!([])), "takes a matcher"),
        (
            matcher("isFancy", json!([])),
            "type matcher `isFancy` is not ported",
        ),
        (json!({ "opaque": "function" }), "written as a function"),
        (json!("text"), "a type matcher was expected"),
        (json!({ "chain": [] }), "a type matcher was expected"),
    ] {
        let err = TypeMatch::of(&value).err().unwrap();
        assert!(err.contains(says), "{says}: {err}");
    }
    assert!(stateless_regex(&json!({ "regex": "(", "flags": "" }), "x").is_err());
}

#[test]
fn a_pattern_s_properties_are_read_in_object_entries_order() {
    let shape = json!({ "total": "number", "2": "string", "items": "T[]", "10": {"chain": [{ "name": "isNumber" }]}, "01": "x" });
    let defined = json!({ "chain": [{ "name": "definePattern", "args": ["paged", { "returnShape": shape }] }] });
    let Cond::Pattern { name, shape } = pattern_of(&defined).unwrap() else {
        panic!("not a pattern")
    };
    assert_eq!(name, "paged");
    let order: Vec<&str> = shape.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(order, ["2", "10", "total", "items", "01"]);
    assert!(matches!(shape[3].1, Constraint::AnyArray));
    assert!(matches!(shape[1].1, Constraint::Matcher(_)));
    assert!(matches!(&shape[0].1, Constraint::Text(t) if t == "string"));
    // An `ArchPattern` written as data reads the same.
    let literal = json!({ "name": "p", "returnShape": { "a": "number" } });
    assert!(matches!(pattern_of(&literal), Ok(Cond::Pattern { .. })));
    for (value, says) in [
        (json!({ "opaque": "x" }), "written as a function"),
        (json!({ "chain": [{ "name": "other" }] }), "made by `other`"),
        (json!({ "name": 3, "returnShape": {} }), "name is not text"),
        (json!({ "name": "p" }), "without a returnShape"),
        (
            json!({ "name": "p", "returnShape": { "a": { "opaque": "f" } } }),
            "written as a function",
        ),
    ] {
        let err = pattern_of(&value).err().unwrap();
        assert!(err.contains(says), "{says}: {err}");
    }
    assert_eq!(array_index("4294967294"), Some(4_294_967_294));
    assert_eq!(array_index("4294967295"), None);
}

/// The findings of `cond` for a function the host answered `answer` for.
fn said(cond: &TypedCond, answer: Answer) -> Vec<String> {
    let f = function(1, 9);
    let mut answers: Answers = HashMap::new();
    answers
        .entry("a.ts".to_string())
        .or_default()
        .insert((1, 9), answer);
    cond.read.answers.set(answers).unwrap();
    let mut out = Vec::new();
    cond.judge("a.ts", &f, "f", &mut |m| out.push(m));
    out
}

#[test]
fn each_condition_words_its_findings_as_eess_ts_does() {
    let is_string = || m(matcher("isString", json!([])));
    let returns = TypedCond::new(Cond::ReturnMatching(is_string()));
    assert_eq!(
        returns.describe(),
        "have return type matching the expected type constraint"
    );
    assert_eq!(
        said(
            &returns,
            Answer::Type(facts("number | undefined", "number"))
        ),
        [
            "f has return type 'number | undefined' which does not match the expected type constraint"
        ]
    );
    let returns = TypedCond::new(Cond::ReturnMatching(is_string()));
    assert!(said(&returns, Answer::Type(facts("string", "string"))).is_empty());
    let params = || {
        Answer::Parameters(vec![
            ("db".to_string(), facts("string", "string")),
            ("{ a }".to_string(), facts("string | null", "string")),
            ("n".to_string(), facts("number", "number")),
        ])
    };
    let accept = TypedCond::new(Cond::AcceptParameter(m(matcher("isBoolean", json!([])))));
    assert_eq!(accept.describe(), "accept parameter of matching type");
    assert_eq!(
        said(&accept, params()),
        ["f has no parameter with matching type"]
    );
    let accept = TypedCond::new(Cond::AcceptParameter(is_string()));
    assert!(said(&accept, params()).is_empty());
    let refuse = TypedCond::new(Cond::NotAcceptParameter(is_string()));
    assert_eq!(refuse.describe(), "not accept parameter of matching type");
    assert_eq!(
        said(&refuse, params()),
        [
            "f parameter \"db\" has type \"string\"",
            "f parameter \"{ a }\" has type \"string | null\""
        ]
    );
    let pattern = || {
        pattern_of(&json!({ "name": "paged", "returnShape": {
            "total": "number", "items": "T[]", "skip": "number", "limit": { "chain": [{ "name": "isNumber" }] }, "next": "string"
        } }))
        .unwrap()
    };
    let follows = TypedCond::new(pattern());
    assert_eq!(follows.describe(), "follow pattern \"paged\"");
    assert_eq!(
        follows.read.marker(vec![]),
        json!({ "types": 0, "read": { "of": "returnShape", "depth": 0, "properties": ["total", "items", "skip", "limit", "next"] }, "elements": [] })
    );
    assert_eq!(
        said(
            &follows,
            Answer::Shape(vec![
                Property::Typed(facts("string", "string")),
                Property::Typed(facts("number", "number")),
                Property::Missing,
                Property::Typed(facts("string", "string")),
                Property::Undeclared,
            ])
        ),
        [
            "\"f\" does not follow pattern \"paged\": property \"total\" has type 'string', expected 'number'; property \"items\" has type 'number', expected 'T[]'; missing property \"skip\"; property \"limit\" has type 'string', expected '<custom matcher>'; property \"next\" has no resolvable declaration"
        ]
    );
    let follows = TypedCond::new(pattern());
    assert!(
        said(
            &follows,
            Answer::Shape(vec![
                Property::Typed(facts("number", "number")),
                Property::Typed(array_of(facts("string", "string"))),
                Property::Typed(facts("number", "number")),
                Property::Typed(facts("number", "number")),
                Property::Typed(facts("string | undefined", "string")),
            ])
        )
        .is_empty()
    );
    // An answer of another read, or none, is said, never passed.
    let returns = TypedCond::new(Cond::ReturnMatching(is_string()));
    assert!(said(&returns, params())[0].contains("another read"));
    let unasked = TypedCond::new(Cond::ReturnMatching(is_string()));
    let mut out = Vec::new();
    unasked.judge("a.ts", &function(1, 9), "f", &mut |m| out.push(m));
    assert_eq!(
        out,
        ["f: its types were not asked of TypeScript's checker, so it is not judged"]
    );
    assert_eq!(
        TypedCond::new(Cond::AcceptParameter(m(matcher(
            "arrayOf",
            json!([is_string_value()])
        ))))
        .read
        .marker(vec![json!(1)]),
        json!({ "types": 0, "read": { "of": "parameters", "depth": 1 }, "elements": [1] })
    );
}

fn is_string_value() -> Value {
    matcher("isString", json!([]))
}

#[test]
fn a_predicate_holds_for_every_candidate_until_the_checker_answers() {
    let pred = |kind: PredKind| TypedPred::new("p", kind);
    let answered = |p: &TypedPred, answer: Answer| {
        let mut answers: Answers = HashMap::new();
        answers
            .entry("a.ts".to_string())
            .or_default()
            .insert((1, 9), answer);
        p.read.answers.set(answers).unwrap();
    };
    let f = function(1, 9);
    let other = function(20, 30);
    let returns = pred(PredKind::ReturnText(JsRegex::new("^Promise<", "").unwrap()));
    assert!(returns.holds("a.ts", &f) && returns.holds("b.ts", &other));
    answered(
        &returns,
        Answer::Type(facts("Promise<number>", "Promise<number>")),
    );
    assert!(returns.holds("a.ts", &f));
    assert!(!returns.holds("a.ts", &other));
    let includes = pred(PredKind::ReturnIncludes("User".to_string()));
    answered(
        &includes,
        Answer::Type(facts("Promise<User | null>", "Promise<User | null>")),
    );
    assert!(includes.holds("a.ts", &f));
    let at = |i: Option<usize>| {
        let p = pred(PredKind::ParameterAt(i, m(is_string_value())));
        answered(
            &p,
            Answer::Parameters(vec![
                ("a".to_string(), facts("number", "number")),
                ("b".to_string(), facts("string | undefined", "string")),
            ]),
        );
        p.holds("a.ts", &f)
    };
    assert!(at(Some(1)) && !at(Some(0)) && !at(Some(2)) && !at(None));
    // The other read's answer holds for nothing.
    let mismatched = pred(PredKind::ReturnText(JsRegex::new("", "").unwrap()));
    answered(&mismatched, Answer::Parameters(Vec::new()));
    assert!(!mismatched.holds("a.ts", &f));
}

#[test]
fn a_predicate_that_reads_types_is_numbered_or_declined_where_no_checker_answers() {
    let typed = || {
        Pred::Fn(crate::fn_eval::FnPred::Typed(TypedPred::new(
            "haveReturnType",
            PredKind::ReturnIncludes(String::new()),
        )))
    };
    let mut list = vec![
        typed(),
        Pred::Not(Box::new(typed())),
        Pred::Or(vec![typed(), Pred::And(vec![typed()])]),
    ];
    let mut next = 3;
    assert_eq!(
        number_preds(&mut list, &mut next, false),
        Err("predicate `haveReturnType` needs the type checker".to_string())
    );
    number_preds(&mut list, &mut next, true).unwrap();
    assert_eq!(next, 7);
    let ids: Vec<u64> = preds(&list).iter().map(|t| t.read.id).collect();
    assert_eq!(ids, [3, 4, 5, 6]);
    assert!(waits(&list[1]));
    let Pred::Not(inner) = &list[1] else {
        panic!("not a not")
    };
    let Pred::Fn(crate::fn_eval::FnPred::Typed(t)) = inner.as_ref() else {
        panic!("not typed")
    };
    t.read.answers.set(HashMap::new()).unwrap();
    assert!(!waits(&list[1]) && waits(&list[0]));
}

#[test]
fn the_host_s_answers_are_read_as_the_read_asked_them() {
    let fact = json!({ "text": "string[]", "nonNullable": { "text": "string[]", "string": false, "number": false, "boolean": false, "array": true, "union": null, "stringLiteral": null,
        "element": { "text": "string", "nonNullable": { "text": "string", "string": true, "number": false, "boolean": false, "array": false, "union": { "members": 2, "literals": 0 }, "stringLiteral": "s", "element": null } } } });
    let Answer::Type(t) = answer_of("return", &fact).unwrap() else {
        panic!("not a type")
    };
    assert!(m(matcher("arrayOf", json!([is_string_value()]))).holds(&t));
    let Answer::Parameters(p) =
        answer_of("parameters", &json!([{ "name": "x", "type": fact }])).unwrap()
    else {
        panic!("not parameters")
    };
    assert_eq!(p[0].0, "x");
    assert_eq!(
        answer_of(
            "returnShape",
            &json!([{ "missing": true }, { "undeclared": true }, { "type": fact }])
        )
        .unwrap(),
        Answer::Shape(vec![
            Property::Missing,
            Property::Undeclared,
            Property::Typed(t)
        ])
    );
    for (of, value, says) in [
        ("return", json!({ "text": "x" }), "missing field"),
        ("parameters", json!({}), "not a list"),
        ("parameters", json!([{ "type": fact }]), "without its name"),
        ("returnShape", json!(3), "not a list"),
        ("returnShape", json!([{}]), "expected struct Facts"),
        ("other", json!([]), "a read `other`"),
    ] {
        let err = answer_of(of, &value).err().unwrap();
        assert!(err.contains(says), "{says}: {err}");
    }
}

/// A type read is answered once: a second answer is refused, never merged.
#[test]
fn a_type_read_is_answered_once() {
    let read = TypeRead::new(Of::Return, 0);
    assert!(!read.answered());
    assert_eq!(read.set(HashMap::new()), Ok(()));
    assert!(read.answered());
    assert_eq!(
        read.set(HashMap::new()).err().as_deref(),
        Some("a type read answered twice")
    );
}
