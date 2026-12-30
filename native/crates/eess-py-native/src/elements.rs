//! What an author's own function is handed (ADR-025 clause 6; plan 0686, tasks 108 and 58): a record of one element,
//! holding what its file writes and where. It holds nothing that turns on what a name means: a text to compare a
//! name with is how an author misses the same thing under another name (spike 0875), and a filter answers that.
//!
//! [`ELEMENTS`] is the one statement of the records' fields, which `steps.json` writes out. A host's records are
//! generated from the dialect's description (`native/api/eess-py.json`, `elements`), and `npm run check:api` holds the
//! two equal, both ways.
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use serde_json::json;

use crate::arguments::Argument;
use crate::facts::{self, Def, DefKind, Param, ParamKind};

/// A record: its name in the description, the subject whose elements it is, where it is one's, and its fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ElementDef {
    pub name: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subject: Option<&'static str>,
    pub fields: &'static [FieldDef],
}

/// A field, by its name, and what it holds. It is always written: a field that is not there is one the engine did not send, and a
/// host refuses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldDef(pub &'static str, pub Gives);

impl Serialize for FieldDef {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let FieldDef(name, gives) = self;
        let mut field = serializer.serialize_map(None)?;
        field.serialize_entry("name", name)?;
        field.serialize_entry("type", gives)?;
        if matches!(gives, Gives::OrNull(_)) {
            field.serialize_entry("optional", &true)?;
        }
        field.end()
    }
}

/// What a field holds, written in the words of the descriptions (`native/api/eess-api-1.schema.json`, `type`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    Text,
    Number,
    Flag,
    OneOf(&'static [&'static str]),
    /// A list of the records of this name.
    Records(&'static str),
    /// This, or `null` where the element has none.
    OrNull(&'static Gives),
}

impl Serialize for Gives {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Gives::Text => json!({ "is": "text" }).serialize(serializer),
            Gives::Number => json!({ "is": "number" }).serialize(serializer),
            Gives::Flag => json!({ "is": "flag" }).serialize(serializer),
            Gives::OneOf(texts) => json!({ "oneOf": texts }).serialize(serializer),
            Gives::Records(name) => {
                json!({ "list": { "element": { "name": name } } }).serialize(serializer)
            }
            Gives::OrNull(it) => it.serialize(serializer),
        }
    }
}

/// The kinds of a parameter, by the names Python's own `inspect.Parameter.kind` has for them.
const KINDS: &[&str] = &[
    "positional-only",
    "positional-or-keyword",
    "var-positional",
    "keyword-only",
    "var-keyword",
];

/// The records there are: each subject's whose elements an author's function is handed, then those they hold.
pub const ELEMENTS: &[ElementDef] = &[
    ElementDef {
        name: "Function",
        subject: Some("functions"),
        fields: &[
            FieldDef("name", Gives::Text),
            FieldDef("qualname", Gives::Text),
            FieldDef("isAsync", Gives::Flag),
            FieldDef("inClass", Gives::Flag),
            FieldDef("params", Gives::Records("Parameter")),
            FieldDef("returns", Gives::OrNull(&Gives::Text)),
            FieldDef("file", Gives::Text),
            FieldDef("path", Gives::Text),
            FieldDef("line", Gives::Number),
        ],
    },
    ElementDef {
        name: "Parameter",
        subject: None,
        fields: &[
            FieldDef("name", Gives::Text),
            FieldDef("kind", Gives::OneOf(KINDS)),
            FieldDef("annotation", Gives::OrNull(&Gives::Text)),
            FieldDef("hasDefault", Gives::Flag),
        ],
    },
    ElementDef {
        name: "Call",
        subject: Some("calls"),
        fields: &[
            FieldDef("arguments", Gives::Records("Argument")),
            FieldDef("file", Gives::Text),
            FieldDef("path", Gives::Text),
            FieldDef("line", Gives::Number),
        ],
    },
    ElementDef {
        name: "Argument",
        subject: None,
        fields: &[
            FieldDef("name", Gives::OrNull(&Gives::Text)),
            FieldDef("kind", Gives::OneOf(crate::arguments::KINDS)),
            FieldDef("value", Gives::Text),
        ],
    },
];

/// A record of any subject's element that an author's function is asked about, as it is sent: its fields, and no word of which it is.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum Record<'f> {
    Function(Function<'f>),
    Call(Call<'f>),
}

/// `Call`: what a call is given, as its file writes it, and where. What it calls is not on it: a text to compare a name with is how
/// an author misses the same function under another name, and `call()` answers that (spike 0875).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Call<'f> {
    arguments: Vec<Argument<'f>>,
    file: &'f str,
    path: &'f str,
    line: usize,
}

impl<'f> Call<'f> {
    /// The record of `call`, of the file whose text is `source`; `None` where that is not the text the call was read from.
    pub fn of(
        call: &'f facts::Call,
        (file, path): (&'f str, &'f str),
        source: &'f str,
    ) -> Option<Call<'f>> {
        Some(Call {
            arguments: call.arguments(source)?,
            file,
            path,
            line: call.line,
        })
    }
}

/// `Function`: a `def`, as its file writes it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Function<'f> {
    name: &'f str,
    qualname: &'f str,
    is_async: bool,
    in_class: bool,
    params: Vec<Parameter<'f>>,
    returns: Option<&'f str>,
    file: &'f str,
    path: &'f str,
    line: usize,
}

/// `Parameter`: one parameter of a `Function`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Parameter<'f> {
    name: &'f str,
    kind: &'static str,
    annotation: Option<&'f str>,
    has_default: bool,
}

impl<'f> Function<'f> {
    /// The record of `def`, whose file a finding names `file` and a glob matches as `path`; `None` for a class.
    pub fn of(def: &'f Def, file: &'f str, path: &'f str) -> Option<Function<'f>> {
        let DefKind::Function {
            is_async,
            params,
            returns,
        } = &def.kind
        else {
            return None;
        };
        Some(Function {
            name: &def.name,
            qualname: &def.qualname,
            is_async: *is_async,
            in_class: def.in_class,
            params: params.iter().map(Parameter::of).collect(),
            returns: returns.as_deref(),
            file,
            path,
            line: def.first_line,
        })
    }
}

impl<'f> Parameter<'f> {
    fn of(param: &'f Param) -> Parameter<'f> {
        Parameter {
            name: &param.name,
            kind: match param.kind {
                ParamKind::PositionalOnly => "positional-only",
                ParamKind::Positional => "positional-or-keyword",
                ParamKind::VarArgs => "var-positional",
                ParamKind::KeywordOnly => "keyword-only",
                ParamKind::VarKeywords => "var-keyword",
            },
            annotation: param.annotation.as_deref(),
            has_default: param.has_default,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::collections::BTreeSet;

    fn records(source: &str) -> Vec<Value> {
        let facts = crate::facts(source, crate::PyVersion::Py314).unwrap();
        facts
            .defs
            .iter()
            .filter_map(|def| Function::of(def, "/p/app/a.py", "app/a.py"))
            .map(|function| serde_json::to_value(function).unwrap())
            .collect()
    }

    /// Whether `value` is what a field of `gives` holds, and the records it holds are their table's.
    fn is(value: &Value, gives: Gives) -> bool {
        match gives {
            Gives::Text => value.is_string(),
            Gives::Number => value.is_u64(),
            Gives::Flag => value.is_boolean(),
            Gives::OneOf(texts) => value.as_str().is_some_and(|text| texts.contains(&text)),
            Gives::OrNull(it) => value.is_null() || is(value, *it),
            Gives::Records(name) => value.as_array().unwrap().iter().all(|one| {
                held_to_the_table(name, one);
                true
            }),
        }
    }

    fn held_to_the_table(name: &str, record: &Value) {
        let def = ELEMENTS.iter().find(|def| def.name == name).unwrap();
        let sent: BTreeSet<&str> = record
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            sent,
            def.fields.iter().map(|field| field.0).collect(),
            "{name}'s fields"
        );
        for FieldDef(field, gives) in def.fields {
            let value = &record[field];
            assert!(
                is(value, *gives),
                "{name}.{field} is {value}, and the table says {gives:?}"
            );
        }
    }

    #[test]
    fn a_function_is_what_its_file_writes_and_what_the_table_says() {
        let source = "\
import functools

class A:
    @functools.cache
    async def m(self, a: \"bool\", /, b=1, *args: int, c: bool | None = None, **kw) -> list[
        int]: ...

def plain(): ...
";
        let found = records(source);
        for record in &found {
            held_to_the_table("Function", record);
        }
        let param = |name: &str, kind: &str, annotation: Option<&str>, default: bool| json!({ "name": name, "kind": kind, "annotation": annotation, "hasDefault": default });
        assert_eq!(
            found,
            [
                json!({
                    "name": "m", "qualname": "A.m", "isAsync": true, "inClass": true,
                    "params": [
                        param("self", "positional-only", None, false),
                        param("a", "positional-only", Some("\"bool\""), false),
                        param("b", "positional-or-keyword", None, true),
                        param("args", "var-positional", Some("int"), false),
                        param("c", "keyword-only", Some("bool | None"), true),
                        param("kw", "var-keyword", None, false),
                    ],
                    "returns": "list[\n        int]",
                    // A finding about it is on its first decorator's line, as `co_firstlineno` is.
                    "file": "/p/app/a.py", "path": "app/a.py", "line": 4,
                }),
                json!({
                    "name": "plain", "qualname": "plain", "isAsync": false, "inClass": false, "params": [],
                    "returns": null, "file": "/p/app/a.py", "path": "app/a.py", "line": 8,
                }),
            ]
        );
    }

    #[test]
    fn a_call_is_what_it_is_given_and_what_the_table_says() {
        let source = "\
@functools.cache
def run(cmd, rest, more):
    return subprocess.run(
        cmd, *rest, check=not \"é\",
        **more)
";
        let facts = crate::facts(source, crate::PyVersion::Py314).unwrap();
        let record = |call| Call::of(call, ("/p/app/a.py", "app/a.py"), source);
        let found: Vec<Value> = facts.calls.iter().map(|call| json!(record(call))).collect();
        for record in &found {
            held_to_the_table("Call", record);
        }
        let given = |name: Option<&str>, kind: &str, value: &str| json!({ "name": name, "kind": kind, "value": value });
        assert_eq!(
            found,
            [
                json!({ "arguments": [], "file": "/p/app/a.py", "path": "app/a.py", "line": 1 }),
                json!({
                    "arguments": [
                        given(None, "positional", "cmd"),
                        given(None, "var-positional", "rest"),
                        given(Some("check"), "keyword", "not \"é\""),
                        given(None, "var-keyword", "more"),
                    ],
                    "file": "/p/app/a.py", "path": "app/a.py", "line": 3,
                }),
            ]
        );
        let of_another = Call::of(&facts.calls[1], ("/p/app/a.py", "app/a.py"), "x = 1\n");
        assert!(of_another.is_none(), "{of_another:?}");
    }

    #[test]
    fn a_record_is_of_a_subject_there_is_or_is_held_by_one_that_is() {
        let held: BTreeSet<&str> = ELEMENTS
            .iter()
            .flat_map(|def| def.fields)
            .filter_map(|field| match field.1 {
                Gives::Records(name) => Some(name),
                _ => None,
            })
            .collect();
        for def in ELEMENTS {
            match def.subject {
                Some(subject) => assert!(crate::plan::SUBJECTS.contains(&subject), "{}", def.name),
                None => assert!(held.contains(def.name), "{} is held by none", def.name),
            }
        }
    }
}
