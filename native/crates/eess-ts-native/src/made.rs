//! What an eess-ts function that makes a matcher, a condition or a predicate hands back
//! (`call('parseInt')`, `notExist()`, `areAsync()`), said as data: the object's own fields
//! (`description`, `syntaxKinds`, `globs`), the names of its functions, and whether eess-ts froze
//! it. The functions themselves are judged where a test calls them (`matches`, `evaluate`, `test`).
//!
//! The answer is in the recorder's words (`proto/conformance/trace/setup.mjs`, finding 3400):
//! `{ "$members": { field: value, function: { "$fn": true } }, "frozen": true? }`. The recipe
//! arrives as a step of a plan (`{ name, args }`, eess-made arguments as `{ chain }`), the module
//! that exports it as eess-ts names it (`helpers/matchers`, `conditions/function`,
//! `predicates/class`, `rules/security`). What this engine does not read is declined by a reason.
use std::collections::HashMap;

use serde_json::{Map, Value, json};

use crate::elements_only::{HEADS, expanded, kinds_of};
use crate::eval::{self, NO_ID, Registry};

/// What the made object is, by the module that exports its maker.
enum Shape {
    /// `{ description, syntaxKinds?, matches }` (`helpers/matchers`).
    Matcher,
    /// `{ description, globs?, evaluate }` (`conditions/*`, `rules/*`).
    Condition,
    /// `{ description, globs?, test }` (`predicates/*`; `core/combinators`' `and`, `or`, `not` of
    /// predicates).
    Predicate,
}

fn shape_of(module: &str) -> Option<Shape> {
    if module == "helpers/matchers" {
        Some(Shape::Matcher)
    } else if module.starts_with("conditions/") || module.starts_with("rules/") {
        Some(Shape::Condition)
    } else if module.starts_with("predicates/") || module == "core/combinators" {
        Some(Shape::Predicate)
    } else {
        None
    }
}

/// The object `function(...args)` hands back, from the module `module` of eess-ts.
pub fn made(function: &str, module: &str, args: &[Value]) -> Result<Value, String> {
    let shape = shape_of(module)
        .ok_or_else(|| format!("what `{function}` of `{module}` makes is not ported"))?;
    let step = json!({ "name": function, "from": "@nielspeter/eess-ts", "args": args });
    let mut fields = Map::new();
    let mut frozen = false;
    match shape {
        Shape::Matcher => {
            let (_, description) = crate::eval_rest::builtin_of(&step)?;
            fields.insert("description".into(), Value::String(description));
            if let Some(kinds) = kinds_of(function) {
                let numbers = kinds
                    .iter()
                    .map(|k| {
                        crate::syntax_kinds::number(k)
                            .ok_or_else(|| format!("the syntax kind {k} has no number"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                fields.insert("syntaxKinds".into(), json!(numbers));
            }
            fields.insert("matches".into(), json!({ "$fn": true }));
            // A trivia matcher (`comment`) says where in the trivia it matched.
            if function == "comment" {
                fields.insert("matchedTriviaPositions".into(), json!({ "$fn": true }));
            }
        }
        Shape::Condition | Shape::Predicate => {
            let condition = matches!(shape, Shape::Condition);
            let (rule, description) = read_as_one_step(&step, module, condition)?;
            fields.insert("description".into(), Value::String(description));
            if let Some(globs) = eval::queries::declared_globs(&eval::canonical(&step)) {
                fields.insert("globs".into(), globs);
            }
            let member = if condition { "evaluate" } else { "test" };
            fields.insert(member.into(), json!({ "$fn": true }));
            // eess-ts freezes a condition an empty selection satisfies (`marksAssertsCardinality`).
            frozen = condition && eval::asserts_absence(&rule);
        }
    }
    Ok(json!({ "$members": fields, "frozen": frozen }))
}

/// The kind of element the module's makers are for (`conditions/function` makes conditions on
/// functions), tried first.
fn head_of_module(module: &str) -> Option<&'static str> {
    let file = module.rsplit('/').next().unwrap_or_default();
    Some(match file {
        "function" | "body-analysis-function" | "function-params" => "functions",
        "class" | "body-analysis" | "members" | "naming" | "security" | "typescript" | "errors" => {
            "classes"
        }
        "dependency" | "dependencies" | "module" | "module-variadic" => "modules",
        "call" => "calls",
        "jsx" => "jsxElements",
        "type" => "types",
        _ => return None,
    })
}

/// The step read as the one condition (`<head>().should().step`) or predicate
/// (`<head>().that().step`) of a rule: over the kind of element its module is for, else over the
/// first kind that reads it as one step. The rule, and that step in the rule's words.
fn read_as_one_step(
    step: &Value,
    module: &str,
    condition: bool,
) -> Result<(eval::Rule, String), String> {
    let sidecar: HashMap<String, usize> = HashMap::new();
    let step = expanded(step).unwrap_or_else(|| step.clone());
    let preferred = head_of_module(module);
    let mut first = None;
    for head in preferred
        .into_iter()
        .chain(HEADS.into_iter().filter(|h| Some(*h) != preferred))
    {
        let plan = json!({ "chain": [
            { "name": head, "args": [Value::Null] },
            { "name": if condition { "should" } else { "that" }, "args": [] },
            step,
        ] });
        let mut registry = Registry::new(0);
        // What it is made as reads no type: a step that reads one through the host's checker
        // (`notHavePropertyNamed`, `haveReturnType`, …) is read as a rule with a checker reads it,
        // and nothing is asked of one, as `elements_only::describe` reads it (findings 5501, 5806).
        registry.functions.checker = true;
        match eval::rule_of(NO_ID, &plan, &sidecar, &mut registry) {
            Ok(rule) => {
                let (selecting, asserting) = rule.words();
                let words = if condition { asserting } else { selecting };
                if let [one] = words {
                    let one = one.clone();
                    return Ok((rule, one));
                }
                first.get_or_insert(format!(
                    "{head}() reads it as {} steps, not one",
                    words.len()
                ));
            }
            Err(why) => {
                first.get_or_insert(why);
            }
        }
    }
    Err(first.unwrap_or_else(|| "no rule over elements reads it".to_string()))
}

#[cfg(test)]
mod tests {
    use super::made;
    use serde_json::json;

    #[test]
    fn a_matcher_says_its_description_and_kinds() {
        let call = made("call", "helpers/matchers", &[json!("parseInt")]);
        assert_eq!(
            call,
            Ok(
                json!({ "$members": { "description": "call to 'parseInt'", "syntaxKinds": [214], "matches": { "$fn": true } }, "frozen": false })
            )
        );
    }

    #[test]
    fn a_module_that_makes_none_of_the_three_is_declined() {
        assert!(made("project", "core/project", &[]).is_err());
    }
}
