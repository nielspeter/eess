//! eess-ts's GraphQL schema tokens asked by their caller (finding 5960): `queries()`, `mutations()`,
//! `typesNamed(pattern)` and `returnListOf(type)` asked `test(element)`, `haveFields(…names)`,
//! `acceptArgs(…names)` and `haveMatchingResolver(texts)` asked `evaluate(elements, context)`, and
//! what each says it is (`description`), as `graphql/schema-predicates.ts` and
//! `schema-conditions.ts` answer them (eess 8595143).
//!
//! The elements are the caller's `SchemaElement`s, which hold `graphql`'s own objects. The host sends
//! each element's plain members as the tokens read them (`typeName`, `fieldName`, `filePath`, and
//! whether `field` is `undefined`, another falsy value or present), and answers what a token reads by
//! calling those objects when the engine asks for it (`{"call": "schemaReads", "read", "elements":
//! [<index>…]}`): `fields`, the names `objectType.getFields()` has; `args`, the names of
//! `field.args` (`null` for one that is not a text); `type`, `field.type.toString()`; `name`,
//! `field.name` (`null` where it is not a text). So a caller's object is asked only what eess-ts's
//! token asks of it; what that throws is the caller's error, thrown as the token threw it. The reads
//! of one call are asked element by element in the elements' order, one kind of read at a time.
use serde_json::{Map, Value, json};

use super::{Pattern, list_inner, names_resolver, pattern_of, strings};
use crate::elements_only::{Answer, Call, Checker};
use crate::eval::{args, name};

/// The entry eess-ts's GraphQL tokens are exported from, which their recipes name.
const FROM: &str = "@nielspeter/eess-ts/graphql";

/// The one step of a GraphQL schema token's recipe, where the call asks one.
pub(crate) fn token(plan: &Value) -> Option<&Value> {
    let chain = plan.get("chain")?.as_array()?;
    let [step] = chain.as_slice() else {
        return None;
    };
    let schema = matches!(
        name(step),
        "queries"
            | "mutations"
            | "typesNamed"
            | "returnListOf"
            | "haveFields"
            | "acceptArgs"
            | "haveMatchingResolver"
    );
    (schema && step.get("from").and_then(Value::as_str) == Some(FROM)).then_some(step)
}

/// The words the token says it is (its `description`).
pub(crate) fn words(step: &Value) -> Result<String, String> {
    let quoted = || -> Result<String, String> {
        Ok(strings(step)?
            .iter()
            .map(|n| format!("\"{n}\""))
            .collect::<Vec<_>>()
            .join(", "))
    };
    let shown = |what: &str| -> Result<String, String> {
        let given = args(step)
            .first()
            .ok_or_else(|| format!("{}() takes {what}", name(step)))?;
        Ok(pattern_of(given)?.0)
    };
    Ok(match name(step) {
        "queries" => "are queries".to_string(),
        "mutations" => "are mutations".to_string(),
        "typesNamed" => format!("types named {}", shown("a pattern")?),
        "returnListOf" => format!("return list of {}", shown("a type name")?),
        "haveFields" => format!("have fields {}", quoted()?),
        "acceptArgs" => format!("accept args {}", quoted()?),
        _ => "have matching resolver".to_string(),
    })
}

/// Whether an element's `field` is `undefined`, another falsy value, or present.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Absent,
    Falsy,
    Present,
}

/// One `SchemaElement` as the host sends it.
struct Element<'a> {
    type_name: &'a str,
    /// `fieldName`, where it is not `undefined` or `null`.
    field_name: Option<&'a str>,
    /// `filePath`, where it is not `undefined` or `null`.
    file_path: Option<&'a str>,
    field: Field,
}

/// A member the host sends as a text, `null` (`undefined` or `null`), or `{"notText": <typeof>}`.
fn member<'a>(schema: &'a Value, key: &str) -> Result<Option<&'a str>, String> {
    match &schema[key] {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s)),
        other => Err(format!(
            "a schema element whose {key} is a {}, not a text",
            other["notText"].as_str().unwrap_or("value")
        )),
    }
}

fn element_of(v: &Value) -> Result<Element<'_>, String> {
    let schema = v
        .get("schema")
        .filter(|s| s.is_object())
        .ok_or("an element that is not a schema element")?;
    Ok(Element {
        type_name: member(schema, "typeName")?.ok_or("a schema element with no typeName")?,
        field_name: member(schema, "fieldName")?,
        file_path: member(schema, "filePath")?,
        field: match schema["field"].as_str() {
            Some("absent") => Field::Absent,
            Some("falsy") => Field::Falsy,
            Some("present") => Field::Present,
            _ => return Err("a schema element whose field is not said".to_string()),
        },
    })
}

/// What the host answered of `read` for the elements at `indices`, one result each.
fn read(checker: &mut Checker<'_>, what: &str, indices: &[usize]) -> Result<Vec<Value>, String> {
    if indices.is_empty() {
        return Ok(Vec::new());
    }
    let mut answer = checker(json!({ "call": "schemaReads", "read": what, "elements": indices }))?;
    if let Some(why) = answer.get("declined").and_then(Value::as_str) {
        return Err(format!("the host did not read a schema element: {why}"));
    }
    match answer["results"].take() {
        Value::Array(results) if results.len() == indices.len() => Ok(results),
        _ => Err("the host's answer has no result for each schema element".to_string()),
    }
}

/// A read whose result is a text.
fn text(v: &Value, what: &str) -> Result<String, String> {
    v.as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("a schema element whose {what} is not a text"))
}

/// A read whose result is a list of names (a name that is not a text, `null`, matches none).
fn names(v: &Value, what: &str) -> Result<Vec<Option<String>>, String> {
    Ok(v.as_array()
        .ok_or_else(|| format!("a schema element whose {what} are not a list"))?
        .iter()
        .map(|n| n.as_str().map(str::to_string))
        .collect())
}

/// The call answered: `test(element)` of a predicate, `evaluate(elements, context)` of a condition.
pub(crate) fn judge(
    call: &Call,
    step: &Value,
    checker: Option<&mut Checker<'_>>,
) -> Result<Answer, String> {
    let elements: Vec<Element> = call
        .elements
        .iter()
        .map(element_of)
        .collect::<Result<_, _>>()?;
    let checker = checker.ok_or("a GraphQL token asked with no host to read its elements")?;
    match call.method {
        "test" => {
            let element = elements.first().ok_or("test() of no element")?;
            tested(step, element, checker).map(Answer::Value)
        }
        "evaluate" => evaluated(step, &elements, call.context, checker).map(Answer::Violations),
        other => Err(format!("{other}() of a GraphQL token")),
    }
}

/// A predicate's `test(element)`.
fn tested(step: &Value, element: &Element, checker: &mut Checker<'_>) -> Result<bool, String> {
    let pattern = || -> Result<Pattern, String> {
        let given = args(step)
            .first()
            .ok_or_else(|| format!("{}() takes a pattern", name(step)))?;
        Ok(pattern_of(given)?.1)
    };
    let matched = |pattern: &Pattern, text: &str| match pattern {
        Pattern::Text(t) => t == text,
        Pattern::Regex(r) => r.test(text),
    };
    Ok(match name(step) {
        "queries" => element.type_name == "Query" && element.field != Field::Absent,
        "mutations" => element.type_name == "Mutation" && element.field != Field::Absent,
        "typesNamed" => {
            let pattern = pattern()?;
            element.field == Field::Absent && matched(&pattern, element.type_name)
        }
        "returnListOf" => {
            let pattern = pattern()?;
            if element.field != Field::Present {
                return Ok(false);
            }
            let printed = read(checker, "type", &[0])?;
            let printed = text(printed.first().unwrap_or(&Value::Null), "field type")?;
            list_inner(&printed).is_some_and(|inner| matched(&pattern, inner))
        }
        other => return Err(format!("test() of {other}(), which is a condition")),
    })
}

/// A finding as the condition writes it: the context's members it copies, in its order, those the
/// context does not have left out (as `undefined` is).
fn violation(context: &Value, element: String, file: Option<&str>, message: String) -> Value {
    let mut v = Map::new();
    let copy = |v: &mut Map<String, Value>, key: &str| {
        if let Some(value) = context.get(key) {
            v.insert(key.to_string(), value.clone());
        }
    };
    copy(&mut v, "rule");
    copy(&mut v, "ruleId");
    v.insert("element".to_string(), Value::String(element));
    v.insert("file".to_string(), json!(file.unwrap_or("<schema>")));
    v.insert("line".to_string(), json!(1));
    v.insert("message".to_string(), Value::String(message));
    for key in ["because", "suggestion", "docs"] {
        copy(&mut v, key);
    }
    Value::Object(v)
}

/// The elements whose `field` is present (`if (!element.field) continue`), by index.
fn with_field(elements: &[Element]) -> Vec<usize> {
    (0..elements.len())
        .filter(|&i| elements[i].field == Field::Present)
        .collect()
}

/// `fieldName ?? field.name` of the elements at `indices`, `field.name` read only where `fieldName`
/// is `undefined` or `null`.
fn field_names(
    elements: &[Element],
    indices: &[usize],
    checker: &mut Checker<'_>,
) -> Result<Vec<String>, String> {
    let unnamed: Vec<usize> = indices
        .iter()
        .copied()
        .filter(|&i| elements[i].field_name.is_none())
        .collect();
    let mut read_names = read(checker, "name", &unnamed)?.into_iter();
    indices
        .iter()
        .map(|&i| match elements[i].field_name {
            Some(n) => Ok(n.to_string()),
            None => text(&read_names.next().unwrap_or(Value::Null), "field's name"),
        })
        .collect()
}

/// A condition's `evaluate(elements, context)`.
fn evaluated(
    step: &Value,
    elements: &[Element],
    context: &Value,
    checker: &mut Checker<'_>,
) -> Result<Vec<Value>, String> {
    let mut found = Vec::new();
    match name(step) {
        "haveFields" => {
            let wanted = strings(step)?;
            let all: Vec<usize> = (0..elements.len()).collect();
            let fields = read(checker, "fields", &all)?;
            for (element, has) in elements.iter().zip(&fields) {
                let has = names(has, "fields")?;
                for missing in wanted.iter().filter(|n| !has.contains(&Some((*n).clone()))) {
                    found.push(violation(
                        context,
                        element.type_name.to_string(),
                        element.file_path,
                        format!(
                            "Type \"{}\" is missing field \"{missing}\"",
                            element.type_name
                        ),
                    ));
                }
            }
        }
        "acceptArgs" => {
            let wanted = strings(step)?;
            let present = with_field(elements);
            let given = read(checker, "args", &present)?;
            let mut lacking: Vec<(usize, Vec<&String>)> = Vec::new();
            for (&i, given) in present.iter().zip(&given) {
                let given = names(given, "arguments")?;
                let missing: Vec<&String> = wanted
                    .iter()
                    .filter(|n| !given.contains(&Some((*n).clone())))
                    .collect();
                if !missing.is_empty() {
                    lacking.push((i, missing));
                }
            }
            let at: Vec<usize> = lacking.iter().map(|(i, _)| *i).collect();
            let shown = field_names(elements, &at, checker)?;
            for ((i, missing), field) in lacking.iter().zip(&shown) {
                let element = &elements[*i];
                let shown = format!("{}.{field}", element.type_name);
                for name in missing {
                    found.push(violation(
                        context,
                        shown.clone(),
                        element.file_path,
                        format!("Field \"{shown}\" is missing argument \"{name}\""),
                    ));
                }
            }
        }
        "haveMatchingResolver" => {
            let text = resolver_texts(step)?;
            let present = with_field(elements);
            let shown = field_names(elements, &present, checker)?;
            for (&i, field) in present.iter().zip(&shown) {
                let element = &elements[i];
                // eess-ts builds a regular expression of each name: one that is no GraphQL name
                // (a caller's own) reads as a pattern, which this engine does not.
                if !graphql_name(field) || !graphql_name(element.type_name) {
                    return Err(format!(
                        "haveMatchingResolver() of a field {}.{field} that is not a GraphQL name, which eess-ts reads as a regular expression",
                        element.type_name
                    ));
                }
                if !names_resolver(&text, element.type_name, field) {
                    let shown = format!("{}.{field}", element.type_name);
                    found.push(violation(
                        context,
                        shown.clone(),
                        element.file_path,
                        format!("Field \"{shown}\" has no matching resolver"),
                    ));
                }
            }
        }
        other => return Err(format!("evaluate() of {other}(), which is a predicate")),
    }
    if !found.is_empty() && !context.is_object() {
        return Err("evaluate() with a context that is not an object".to_string());
    }
    Ok(found)
}

/// `[...resolverFileTexts.values()].join('\n')` of the `Map` the recipe carries as its entries.
fn resolver_texts(step: &Value) -> Result<String, String> {
    let entries = args(step)
        .first()
        .and_then(|m| m.get("map"))
        .and_then(Value::as_array)
        .ok_or("haveMatchingResolver() takes a Map of resolver file texts")?;
    let texts = entries
        .iter()
        .map(|e| e.get(1).and_then(Value::as_str))
        .collect::<Option<Vec<&str>>>()
        .ok_or("haveMatchingResolver() over a Map whose values are not all texts")?;
    Ok(texts.join("\n"))
}

/// A GraphQL name: `/^[_A-Za-z][_0-9A-Za-z]*$/`.
fn graphql_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(name: &str, args: Value) -> Value {
        json!({ "name": name, "from": FROM, "args": args })
    }

    fn element(type_name: &str, field_name: Value, field: &str) -> Value {
        json!({ "schema": { "typeName": type_name, "fieldName": field_name, "filePath": null, "field": field } })
    }

    fn asked(
        step: &Value,
        method: &str,
        elements: &[Value],
        reads: Value,
    ) -> Result<Answer, String> {
        let plan = json!({ "chain": [step] });
        let context = json!({ "rule": "r" });
        let call = Call {
            method,
            plan: &plan,
            elements,
            context: &context,
            tsconfig: &[],
            workspace: false,
            held: None,
            viewed: false,
        };
        let mut checker = |asked: Value| -> Result<Value, String> {
            let what = asked["read"].as_str().unwrap_or_default();
            let n = asked["elements"].as_array().map_or(0, Vec::len);
            Ok(json!({ "results": vec![reads[what].clone(); n] }))
        };
        judge(&call, token(&plan).unwrap(), Some(&mut checker))
    }

    #[test]
    fn a_token_is_one_step_from_the_graphql_entry() {
        assert!(token(&json!({ "chain": [step("queries", json!([]))] })).is_some());
        let elsewhere =
            json!({ "chain": [{ "name": "queries", "from": "@nielspeter/eess-ts", "args": [] }] });
        assert!(token(&elsewhere).is_none());
        let two = json!({ "chain": [step("queries", json!([])), step("mutations", json!([]))] });
        assert!(token(&two).is_none());
    }

    #[test]
    fn a_root_field_is_any_field_not_undefined_and_a_type_has_none() {
        let queries = step("queries", json!([]));
        for (field, expected) in [("present", true), ("falsy", true), ("absent", false)] {
            let e = [element("Query", Value::Null, field)];
            assert_eq!(
                asked(&queries, "test", &e, json!({})),
                Ok(Answer::Value(expected))
            );
        }
        let named = step("typesNamed", json!(["Query"]));
        let e = [element("Query", Value::Null, "falsy")];
        assert_eq!(
            asked(&named, "test", &e, json!({})),
            Ok(Answer::Value(false))
        );
    }

    #[test]
    fn a_field_name_read_from_the_field_names_the_finding() {
        let accept = step("acceptArgs", json!(["limit"]));
        let e = [
            element("Query", Value::Null, "present"),
            element("Query", json!("given"), "falsy"),
        ];
        let Ok(Answer::Violations(found)) = asked(
            &accept,
            "evaluate",
            &e,
            json!({ "args": ["skip"], "name": "users" }),
        ) else {
            panic!("not violations");
        };
        assert_eq!(found.len(), 1);
        assert_eq!(found[0]["element"], json!("Query.users"));
        assert_eq!(found[0]["file"], json!("<schema>"));
    }

    #[test]
    fn a_resolver_name_that_is_no_graphql_name_is_declined() {
        let resolver = step(
            "haveMatchingResolver",
            json!([{ "map": [["a.ts", "a.b"]] }]),
        );
        let e = [element("Query", json!("a.b"), "present")];
        assert!(asked(&resolver, "evaluate", &e, json!({})).is_err());
        assert!(!graphql_name("") && !graphql_name("1a") && graphql_name("_a1"));
    }

    #[test]
    fn a_type_name_that_is_not_a_text_is_declined() {
        let e = [json!({ "schema": { "typeName": { "notText": "number" }, "field": "absent" } })];
        let Err(why) = asked(&step("queries", json!([])), "test", &e, json!({})) else {
            panic!("judged");
        };
        assert!(why.contains("typeName is a number"));
    }
}
