//! The AST langium builds from a parse (`src/parser/generated/ast.ts`) and the models over it
//! (`src/models/`), `parseDirectives` and `validateReferences`.
use crate::engine::{Child, Node, Parser};
use crate::lex::{Grammar, Token, lex};
use crate::tables::Tables;
use serde_json::{Value, json};
use std::sync::OnceLock;

pub fn class_tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables::load(include_str!("../tables/class.json")))
}
pub fn er_tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| Tables::load(include_str!("../tables/er.json")))
}

pub struct Param {
    pub name: String,
    pub ty: Option<String>,
    pub line: u32,
}
pub struct Member {
    pub name: String,
    pub line: u32,
    pub visibility: Option<String>,
    pub method: bool,
    pub params: Vec<Param>,
    pub return_type: Option<String>,
    pub is_abstract: bool,
    pub is_static: bool,
    pub ty: Option<String>,
}
pub struct ClassDef {
    pub name: String,
    /// 0-based, as `$cstNode.range.start.line`
    pub line: u32,
    pub members: Vec<Member>,
    pub stereotypes: Vec<(String, u32)>,
}
pub struct Assignment {
    pub stereotype: String,
    /// The line of the `<<…>>` marker, as its own node's `$cstNode.range.start.line`.
    pub stereotype_line: u32,
    pub class_ref: String,
    pub line: u32,
}
pub struct Relationship {
    pub lhs: String,
    pub lhs_card: Option<String>,
    pub arrow: String,
    pub rhs_card: Option<String>,
    pub rhs: String,
    pub label: Option<String>,
    pub line: u32,
}
pub struct Note {
    pub target: Option<String>,
    pub text: String,
    pub line: u32,
}
#[derive(Default)]
pub struct Diagram {
    /// The root's `$cstNode.range.start.line`: the line of its first token.
    pub line: u32,
    pub classes: Vec<ClassDef>,
    pub assignments: Vec<Assignment>,
    pub relationships: Vec<Relationship>,
    pub notes: Vec<Note>,
    pub directives: Vec<(String, u32)>,
}

pub struct ErAttribute {
    pub ty: String,
    pub name: String,
    pub keys: Vec<String>,
    pub comment: Option<String>,
    pub line: u32,
}
pub struct ErEntity {
    pub name: String,
    pub line: u32,
    pub attributes: Vec<ErAttribute>,
}
pub struct ErRelationship {
    pub lhs: String,
    pub cardinality: String,
    pub rhs: String,
    pub label: Option<String>,
    pub line: u32,
}
#[derive(Default)]
pub struct ErDiagram {
    /// The root's `$cstNode.range.start.line`: the line of its first token.
    pub line: u32,
    pub entities: Vec<ErEntity>,
    pub relationships: Vec<ErRelationship>,
    pub notes: Vec<Note>,
}

/// langium's `convertString`: the quotes dropped, a backslash taking the unit after it.
fn convert_string(image: &str) -> String {
    let u: Vec<u16> = image.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::new();
    let mut i = 1;
    while i + 1 < u.len() {
        let c = u[i];
        if c == u16::from(b'\\') {
            i += 1;
            if let Some(&c1) = u.get(i) {
                out.push(match u8::try_from(c1) {
                    Ok(b'b') => 8,
                    Ok(b'f') => 12,
                    Ok(b'n') => 10,
                    Ok(b'r') => 13,
                    Ok(b't') => 9,
                    Ok(b'v') => 11,
                    Ok(b'0') => 0,
                    _ => c1,
                });
            }
        } else {
            out.push(c);
        }
        i += 1;
    }
    String::from_utf16_lossy(&out)
}

struct Cx<'a> {
    tokens: &'a [Token],
    t: &'a Tables,
}

impl Cx<'_> {
    fn tok(&self, n: &Node, idx: u32) -> Option<&Token> {
        n.children.iter().find_map(|c| match c {
            Child::Tok {
                idx: i,
                at: Some(at),
                ..
            } if *i == idx => Some(&self.tokens[*at]),
            _ => None,
        })
    }
    fn text(&self, n: &Node, idx: u32) -> Option<String> {
        self.tok(n, idx).map(|t| t.image.clone())
    }
    fn nodes<'n>(&self, n: &'n Node, name: &str) -> Vec<&'n Node> {
        n.children
            .iter()
            .filter_map(|c| match c {
                Child::Node { node, .. }
                    if self.t.rules[node.rule].name.trim_end_matches('\u{200b}') == name =>
                {
                    Some(node)
                }
                _ => None,
            })
            .collect()
    }
    fn first_token<'s>(&'s self, n: &Node) -> Option<&'s Token> {
        for c in &n.children {
            match c {
                Child::Tok { at: Some(at), .. } => return Some(&self.tokens[*at]),
                Child::Node { node, .. } => {
                    if let Some(t) = self.first_token(node) {
                        return Some(t);
                    }
                }
                _ => {}
            }
        }
        None
    }
    fn line(&self, n: &Node) -> u32 {
        self.first_token(n).map(|t| t.line - 1).unwrap_or(0)
    }
    fn image(&self, n: &Node) -> String {
        self.first_token(n)
            .map(|t| t.image.clone())
            .unwrap_or_default()
    }
}

pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn run(t: &Tables, g: Grammar, text: &str) -> Result<(Node, Vec<Token>), Vec<String>> {
    let lexed = lex(t, g, &units(text));
    let mut p = Parser::new(t, lexed.tokens);
    let node = p.parse();
    let mut errors = lexed.errors;
    errors.append(&mut p.errors);
    match node {
        Some(n) if errors.is_empty() => Ok((n, p.tokens)),
        _ => Err(errors),
    }
}

pub fn parse_class(text: &str) -> Result<Diagram, Vec<String>> {
    let t = class_tables();
    let (root, tokens) = run(t, Grammar::Class, text)?;
    let cx = Cx { tokens: &tokens, t };
    let mut d = Diagram {
        line: cx.line(&root),
        ..Diagram::default()
    };
    let marker = |n: &Node| (cx.text(n, 2).unwrap_or_default(), cx.line(n));
    for c in &root.children {
        let Child::Node { node, .. } = c else {
            continue;
        };
        match t.rules[node.rule].name.trim_end_matches('\u{200b}') {
            "ClassDef" => {
                let members = cx
                    .nodes(node, "ClassMember")
                    .into_iter()
                    .map(|m| Member {
                        name: cx.text(m, 1).unwrap_or_default(),
                        line: cx.line(m),
                        visibility: cx.nodes(m, "Visibility").first().map(|v| cx.image(v)),
                        method: cx.tok(m, 2).is_some(),
                        params: cx
                            .nodes(m, "Param")
                            .into_iter()
                            .map(|p| Param {
                                name: cx.text(p, 1).unwrap_or_default(),
                                ty: cx.text(p, 3),
                                line: cx.line(p),
                            })
                            .collect(),
                        return_type: cx.text(m, 5),
                        is_abstract: cx.tok(m, 6).is_some(),
                        is_static: cx.tok(m, 7).is_some(),
                        ty: cx.text(m, 9),
                    })
                    .collect();
                d.classes.push(ClassDef {
                    name: cx.text(node, 2).unwrap_or_default(),
                    line: cx.line(node),
                    members,
                    stereotypes: cx
                        .nodes(node, "StereotypeMarker")
                        .into_iter()
                        .map(marker)
                        .collect(),
                });
            }
            "StereotypeAssignment" => {
                let m = cx.nodes(node, "StereotypeMarker");
                let (stereotype, stereotype_line) = marker(m[0]);
                d.assignments.push(Assignment {
                    stereotype,
                    stereotype_line,
                    class_ref: cx.text(node, 1).unwrap_or_default(),
                    line: cx.line(node),
                });
            }
            "Relationship" => d.relationships.push(Relationship {
                lhs: cx.text(node, 1).unwrap_or_default(),
                lhs_card: cx.text(node, 2).map(|s| convert_string(&s)),
                arrow: cx
                    .nodes(node, "Arrow")
                    .first()
                    .map(|a| cx.image(a))
                    .unwrap_or_default(),
                rhs_card: cx.text(node, 3).map(|s| convert_string(&s)),
                rhs: cx.text(node, 4).unwrap_or_default(),
                label: cx.text(node, 6),
                line: cx.line(node),
            }),
            "Note" => d.notes.push(Note {
                target: cx.text(node, 3),
                text: convert_string(&cx.text(node, 4).unwrap_or_default()),
                line: cx.line(node),
            }),
            "Directive" => d
                .directives
                .push((cx.text(node, 1).unwrap_or_default(), cx.line(node))),
            other => unreachable!("{other}"),
        }
    }
    Ok(d)
}

pub fn parse_er(text: &str) -> Result<ErDiagram, Vec<String>> {
    let t = er_tables();
    let (root, tokens) = run(t, Grammar::Er, text)?;
    let cx = Cx { tokens: &tokens, t };
    let mut d = ErDiagram {
        line: cx.line(&root),
        ..ErDiagram::default()
    };
    for c in &root.children {
        let Child::Node { node, .. } = c else {
            continue;
        };
        match t.rules[node.rule].name.trim_end_matches('\u{200b}') {
            "ErEntityDef" => d.entities.push(ErEntity {
                name: cx.text(node, 1).unwrap_or_default(),
                line: cx.line(node),
                attributes: cx
                    .nodes(node, "ErAttribute")
                    .into_iter()
                    .map(|a| ErAttribute {
                        ty: cx.text(a, 1).unwrap_or_default(),
                        name: cx.text(a, 2).unwrap_or_default(),
                        keys: cx
                            .nodes(a, "ErKey")
                            .into_iter()
                            .map(|k| cx.image(k))
                            .collect(),
                        comment: cx.text(a, 4).map(|s| convert_string(&s)),
                        line: cx.line(a),
                    })
                    .collect(),
            }),
            "ErRelationship" => d.relationships.push(ErRelationship {
                lhs: cx.text(node, 1).unwrap_or_default(),
                cardinality: cx.text(node, 2).unwrap_or_default(),
                rhs: cx.text(node, 3).unwrap_or_default(),
                label: cx
                    .text(node, 5)
                    .or_else(|| cx.text(node, 6).map(|s| convert_string(&s))),
                line: cx.line(node),
            }),
            "ErNote" => d.notes.push(Note {
                target: cx.text(node, 3),
                text: convert_string(&cx.text(node, 4).unwrap_or_default()),
                line: cx.line(node),
            }),
            other => unreachable!("{other}"),
        }
    }
    Ok(d)
}

// --- the parser's value as data (finding 4591): what `parseClassDiagram` and `parseErDiagram`
// hand back, langium's own members (`$container`, `$containerProperty`, `$containerIndex`,
// `$cstNode`, `$document`, a reference's resolver) left out ---

/// A node as langium builds it, its members in langium's order: `$type`, each property in the order
/// the parse assigned it (the position of the child that set it), then the defaults of those it
/// did not (`assignMandatoryProperties`: an array `[]`, a boolean `false`), in the grammar's
/// metadata order, which is alphabetical.
fn ordered(ty: &str, mut assigned: Vec<(usize, &str, Value)>, defaults: &[(&str, Value)]) -> Value {
    assigned.sort_by_key(|(at, _, _)| *at);
    let mut out = serde_json::Map::new();
    out.insert("$type".into(), Value::String(ty.to_string()));
    for (_, key, value) in assigned {
        out.entry(key.to_string()).or_insert(value);
    }
    for (key, value) in defaults {
        out.entry((*key).to_string())
            .or_insert_with(|| value.clone());
    }
    Value::Object(out)
}

impl Cx<'_> {
    /// The position of the child token `idx` in `n`, when it matched.
    fn at_tok(&self, n: &Node, idx: u32) -> Option<usize> {
        n.children
            .iter()
            .position(|c| matches!(c, Child::Tok { idx: i, at: Some(_), .. } if *i == idx))
    }
    /// The position of the first child node of rule `name` in `n`.
    fn at_node(&self, n: &Node, name: &str) -> Option<usize> {
        n.children.iter().position(|c| match c {
            Child::Node { node, .. } => {
                self.t.rules[node.rule].name.trim_end_matches('\u{200b}') == name
            }
            Child::Tok { .. } => false,
        })
    }
    /// The token `idx` of `n` as `key`, where it matched: `(position, key, value)`.
    fn tok_member<'k>(
        &self,
        n: &Node,
        idx: u32,
        key: &'k str,
        value: impl Fn(String) -> Value,
    ) -> Option<(usize, &'k str, Value)> {
        Some((self.at_tok(n, idx)?, key, value(self.text(n, idx)?)))
    }
    /// The child nodes of rule `name` of `n` as `key`, each made by `make`, where there is one.
    fn nodes_member<'k>(
        &self,
        n: &Node,
        name: &str,
        key: &'k str,
        make: impl Fn(&Node) -> Value,
    ) -> Option<(usize, &'k str, Value)> {
        let at = self.at_node(n, name)?;
        Some((
            at,
            key,
            Value::Array(self.nodes(n, name).into_iter().map(make).collect()),
        ))
    }
}

/// A cross-reference as a user reads it: its text.
fn reference_data(text: String) -> Value {
    Value::Object(serde_json::Map::from_iter([(
        "$refText".to_string(),
        Value::String(text),
    )]))
}

/// `parseClassDiagram(text)`, as data in langium's member order; `Err`: the parse errors
/// `MermaidParseError` carries.
pub fn class_data(text: &str) -> Result<Value, Vec<String>> {
    let t = class_tables();
    let (root, tokens) = run(t, Grammar::Class, text)?;
    let cx = Cx { tokens: &tokens, t };
    let marker = |n: &Node| {
        ordered(
            "StereotypeMarker",
            cx.tok_member(n, 2, "name", Value::String)
                .into_iter()
                .collect(),
            &[],
        )
    };
    let member = |m: &Node| {
        let assigned = [
            cx.at_node(m, "Visibility").map(|at| {
                (
                    at,
                    "visibility",
                    Value::String(
                        cx.nodes(m, "Visibility")
                            .first()
                            .map(|v| cx.image(v))
                            .unwrap_or_default(),
                    ),
                )
            }),
            cx.tok_member(m, 1, "name", Value::String),
            cx.at_tok(m, 2).map(|at| (at, "method", Value::Bool(true))),
            cx.nodes_member(m, "Param", "params", |p| {
                ordered(
                    "Param",
                    [
                        cx.tok_member(p, 1, "name", Value::String),
                        cx.tok_member(p, 3, "type", Value::String),
                    ]
                    .into_iter()
                    .flatten()
                    .collect(),
                    &[],
                )
            }),
            cx.tok_member(m, 5, "returnType", Value::String),
            cx.at_tok(m, 6)
                .map(|at| (at, "abstract", Value::Bool(true))),
            cx.at_tok(m, 7).map(|at| (at, "static", Value::Bool(true))),
            cx.tok_member(m, 9, "type", Value::String),
        ];
        ordered(
            "ClassMember",
            assigned.into_iter().flatten().collect(),
            &[
                ("abstract", json!(false)),
                ("method", json!(false)),
                ("params", json!([])),
                ("static", json!(false)),
            ],
        )
    };
    let node = |n: &Node| -> Value {
        match t.rules[n.rule].name.trim_end_matches('\u{200b}') {
            "ClassDef" => ordered(
                "ClassDef",
                [
                    cx.tok_member(n, 2, "name", Value::String),
                    cx.nodes_member(n, "ClassMember", "members", member),
                    cx.nodes_member(n, "StereotypeMarker", "stereotypes", marker),
                ]
                .into_iter()
                .flatten()
                .collect(),
                &[("members", json!([])), ("stereotypes", json!([]))],
            ),
            "StereotypeAssignment" => ordered(
                "StereotypeAssignment",
                [
                    cx.at_node(n, "StereotypeMarker").map(|at| {
                        (
                            at,
                            "stereotype",
                            cx.nodes(n, "StereotypeMarker")
                                .first()
                                .map(|m| marker(m))
                                .unwrap_or(Value::Null),
                        )
                    }),
                    cx.tok_member(n, 1, "classRef", reference_data),
                ]
                .into_iter()
                .flatten()
                .collect(),
                &[],
            ),
            "Relationship" => ordered(
                "Relationship",
                [
                    cx.tok_member(n, 1, "lhs", reference_data),
                    cx.tok_member(n, 2, "lhsCard", |s| Value::String(convert_string(&s))),
                    cx.at_node(n, "Arrow").map(|at| {
                        (
                            at,
                            "arrow",
                            Value::String(
                                cx.nodes(n, "Arrow")
                                    .first()
                                    .map(|a| cx.image(a))
                                    .unwrap_or_default(),
                            ),
                        )
                    }),
                    cx.tok_member(n, 3, "rhsCard", |s| Value::String(convert_string(&s))),
                    cx.tok_member(n, 4, "rhs", reference_data),
                    cx.tok_member(n, 6, "label", Value::String),
                ]
                .into_iter()
                .flatten()
                .collect(),
                &[],
            ),
            "Note" => ordered(
                "Note",
                [
                    cx.tok_member(n, 3, "target", reference_data),
                    cx.tok_member(n, 4, "text", |s| Value::String(convert_string(&s))),
                ]
                .into_iter()
                .flatten()
                .collect(),
                &[],
            ),
            "Directive" => ordered(
                "Directive",
                cx.tok_member(n, 1, "text", Value::String)
                    .into_iter()
                    .collect(),
                &[],
            ),
            _ => Value::Null,
        }
    };
    let members: Vec<(usize, &str, Value)> = [
        ("ClassDef", "classes"),
        ("StereotypeAssignment", "stereotypeAssignments"),
        ("Relationship", "relationships"),
        ("Note", "notes"),
        ("Directive", "directives"),
    ]
    .into_iter()
    .filter_map(|(rule, key)| cx.nodes_member(&root, rule, key, node))
    .collect();
    Ok(ordered(
        "Diagram",
        members,
        &[
            ("classes", json!([])),
            ("directives", json!([])),
            ("notes", json!([])),
            ("relationships", json!([])),
            ("stereotypeAssignments", json!([])),
        ],
    ))
}

/// `parseErDiagram(text)`, as data in langium's member order; `Err`: the parse errors.
pub fn er_data(text: &str) -> Result<Value, Vec<String>> {
    let t = er_tables();
    let (root, tokens) = run(t, Grammar::Er, text)?;
    let cx = Cx { tokens: &tokens, t };
    let attribute = |a: &Node| {
        ordered(
            "ErAttribute",
            [
                cx.tok_member(a, 1, "type", Value::String),
                cx.tok_member(a, 2, "name", Value::String),
                cx.nodes_member(a, "ErKey", "keys", |k| Value::String(cx.image(k))),
                cx.tok_member(a, 4, "comment", |s| Value::String(convert_string(&s))),
            ]
            .into_iter()
            .flatten()
            .collect(),
            &[("keys", json!([]))],
        )
    };
    let node = |n: &Node| -> Value {
        match t.rules[n.rule].name.trim_end_matches('\u{200b}') {
            "ErEntityDef" => ordered(
                "ErEntityDef",
                [
                    cx.tok_member(n, 1, "name", Value::String),
                    cx.nodes_member(n, "ErAttribute", "attributes", attribute),
                ]
                .into_iter()
                .flatten()
                .collect(),
                &[("attributes", json!([]))],
            ),
            "ErRelationship" => ordered(
                "ErRelationship",
                [
                    cx.tok_member(n, 1, "lhs", Value::String),
                    cx.tok_member(n, 2, "cardinality", Value::String),
                    cx.tok_member(n, 3, "rhs", Value::String),
                    cx.tok_member(n, 5, "label", Value::String),
                    cx.tok_member(n, 6, "label", |s| Value::String(convert_string(&s))),
                ]
                .into_iter()
                .flatten()
                .collect(),
                &[],
            ),
            "ErNote" => ordered(
                "ErNote",
                [
                    cx.tok_member(n, 3, "target", Value::String),
                    cx.tok_member(n, 4, "text", |s| Value::String(convert_string(&s))),
                ]
                .into_iter()
                .flatten()
                .collect(),
                &[],
            ),
            _ => Value::Null,
        }
    };
    let members: Vec<(usize, &str, Value)> = [
        ("ErEntityDef", "entities"),
        ("ErRelationship", "relationships"),
        ("ErNote", "notes"),
    ]
    .into_iter()
    .filter_map(|(rule, key)| cx.nodes_member(&root, rule, key, node))
    .collect();
    Ok(ordered(
        "ErDiagram",
        members,
        &[
            ("entities", json!([])),
            ("notes", json!([])),
            ("relationships", json!([])),
        ],
    ))
}

// --- src/models/arch-class.ts ---

pub struct ArchClass {
    pub name: String,
    pub stereotypes: Vec<String>,
    pub member_names: Vec<String>,
    pub method_names: Vec<String>,
    pub line: u32,
}

pub fn collect_classes(d: &Diagram) -> Vec<ArchClass> {
    d.classes
        .iter()
        .map(|c| {
            let mut stereotypes: Vec<String> = c.stereotypes.iter().map(|s| s.0.clone()).collect();
            stereotypes.extend(
                d.assignments
                    .iter()
                    .filter(|a| a.class_ref == c.name)
                    .map(|a| a.stereotype.clone()),
            );
            ArchClass {
                name: c.name.clone(),
                stereotypes,
                member_names: c.members.iter().map(|m| m.name.clone()).collect(),
                method_names: c
                    .members
                    .iter()
                    .filter(|m| m.method)
                    .map(|m| m.name.clone())
                    .collect(),
                line: c.line,
            }
        })
        .collect()
}

pub fn inherits_between<'a>(
    arrow: &str,
    source: &'a str,
    target: &'a str,
) -> Option<(&'a str, &'a str)> {
    match arrow {
        "<|--" | "<|.." => Some((target, source)),
        "--|>" | "..|>" => Some((source, target)),
        _ => None,
    }
}

/// `ancestorPaths`: every class reached through inheritance edges, in the order first reached, with
/// the classes passed on the way.
pub fn ancestor_paths(d: &Diagram, class: &str) -> Vec<(String, Vec<String>)> {
    let parents = |name: &str| -> Vec<String> {
        d.relationships
            .iter()
            .filter_map(|r| inherits_between(&r.arrow, &r.lhs, &r.rhs))
            .filter(|(sub, _)| *sub == name)
            .map(|(_, sup)| sup.to_string())
            .collect()
    };
    let mut reached: Vec<(String, Vec<String>)> = Vec::new();
    let mut queue: std::collections::VecDeque<(String, Vec<String>)> = parents(class)
        .into_iter()
        .map(|n| (n, Vec::new()))
        .collect();
    while let Some((name, via)) = queue.pop_front() {
        if reached.iter().any(|r| r.0 == name) {
            continue;
        }
        let mut next = via.clone();
        next.push(name.clone());
        for p in parents(&name) {
            queue.push_back((p, next.clone()));
        }
        reached.push((name, via));
    }
    reached
}

// --- src/parser/parse-directives.ts ---

fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| crate::kind::is_js_space(c))
}

/// `/^%%\s*@(\w+)\s*(.*)$/` on the trimmed text: the name and the rest.
fn header(raw: &str) -> Option<(String, String)> {
    let s = js_trim(raw);
    let s = s.strip_prefix("%%")?;
    let s = s.trim_start_matches(crate::kind::is_js_space);
    let s = s.strip_prefix('@')?;
    let end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    let rest = s[end..].trim_start_matches(crate::kind::is_js_space);
    // `.` stops at a line terminator, and `$` needs the end of the text
    if rest.contains(['\n', '\r', '\u{2028}', '\u{2029}']) {
        return None;
    }
    Some((s[..end].to_string(), rest.to_string()))
}

pub fn parse_directives(d: &Diagram) -> Value {
    let mut directives = Vec::new();
    let mut diagnostics = Vec::new();
    let mut warn = |message: String, raw: &str| {
        diagnostics.push(json!({ "level": "warning", "message": message, "raw": raw }))
    };
    for (raw, _) in &d.directives {
        let Some((name, rest)) = header(raw) else {
            directives.push(json!({ "kind": "unknown", "name": "", "raw": raw }));
            warn(format!("malformed directive: {raw}"), raw);
            continue;
        };
        let rest = js_trim(&rest);
        match name.as_str() {
            "schema" => {
                directives.push(json!({ "kind": "schema", "path": rest, "raw": raw }));
                if rest.is_empty() {
                    warn("@schema directive requires a path".into(), raw);
                }
            }
            "stereotype" => {
                // `/^(\S+)\s*\{(.*)\}\s*$/`
                static RE: OnceLock<regress::Regex> = OnceLock::new();
                #[expect(clippy::unwrap_used, reason = "a constant pattern that compiles")]
                let re = RE.get_or_init(|| regress::Regex::new(r"^(\S+)\s*\{(.*)\}\s*$").unwrap());
                match re.find(rest) {
                    Some(m) => {
                        let g = |i: usize| m.group(i).map(|r| &rest[r]).unwrap_or("");
                        directives.push(json!({ "kind": "stereotype", "name": g(1), "body": js_trim(g(2)), "raw": raw }));
                    }
                    None => {
                        directives.push(
                            json!({ "kind": "stereotype", "name": rest, "body": "", "raw": raw }),
                        );
                        warn("@stereotype directive expects `<name> { ... }`".into(), raw);
                    }
                }
            }
            "id" => {
                let parts = split_ws(rest);
                if parts.len() < 2 {
                    directives.push(json!({ "kind": "id", "className": parts.first().cloned().unwrap_or_default(), "id": "", "raw": raw }));
                    warn(
                        "@id directive expects `<ClassName> <stable-id>`".into(),
                        raw,
                    );
                } else {
                    directives.push(json!({ "kind": "id", "className": parts[0], "id": parts[1..].join(" "), "raw": raw }));
                }
            }
            _ => {
                directives.push(json!({ "kind": "unknown", "name": name, "raw": raw }));
                warn(
                    format!("unknown directive @{name} — accepted as-is, but no semantics applied"),
                    raw,
                );
            }
        }
    }
    json!({ "directives": directives, "diagnostics": diagnostics })
}

/// `s.split(/\s+/)`
fn split_ws(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_space = false;
    for c in s.chars() {
        if crate::kind::is_js_space(c) {
            if !in_space {
                out.push(std::mem::take(&mut cur));
                in_space = true;
            }
        } else {
            in_space = false;
            cur.push(c);
        }
    }
    out.push(cur);
    out
}

/// `findDirective(result, kind)`: the directives of `parseDirectives`'s result that are of `kind`.
pub fn find_directive(result: &Value, kind: &str) -> Value {
    Value::Array(
        result["directives"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["kind"] == kind)
            .cloned()
            .collect(),
    )
}

// --- src/parser/validate-diagram.ts ---

pub fn validate_references(d: &Diagram) -> Value {
    let declared: Vec<&str> = d.classes.iter().map(|c| c.name.as_str()).collect();
    let mut out = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for c in &d.classes {
        if seen.contains(&c.name.as_str()) {
            out.push(json!({ "level": "error", "kind": "duplicate-class", "message": format!("class {} is declared more than once", c.name), "refText": c.name, "declaredOn": "relationship", "line": c.line }));
        }
        seen.push(&c.name);
    }
    let unresolved = |message: String, text: &str, on: &str, line: u32| json!({ "level": "error", "kind": "unresolved-reference", "message": message, "refText": text, "declaredOn": on, "line": line });
    for r in &d.relationships {
        for end in [&r.lhs, &r.rhs] {
            if !declared.contains(&end.as_str()) {
                out.push(unresolved(
                    format!("relationship references undeclared class '{end}'"),
                    end,
                    "relationship",
                    r.line,
                ));
            }
        }
    }
    for a in &d.assignments {
        if !declared.contains(&a.class_ref.as_str()) {
            out.push(unresolved(
                format!(
                    "stereotype <<{}>> references undeclared class '{}'",
                    a.stereotype, a.class_ref
                ),
                &a.class_ref,
                "stereotypeAssignment",
                a.line,
            ));
        }
    }
    for n in &d.notes {
        if let Some(t) = &n.target {
            // `n.target &&`: an empty name is falsy; the grammar cannot produce one
            if !declared.contains(&t.as_str()) {
                out.push(unresolved(
                    format!("note targets undeclared class '{t}'"),
                    t,
                    "note",
                    n.line,
                ));
            }
        }
    }
    Value::Array(out)
}

// --- src/models/er-entity.ts ---

/// `s.replace(/^"|"$/g, '')`
fn unquote(s: &str) -> String {
    let s = s.strip_prefix('"').unwrap_or(s);
    s.strip_suffix('"').unwrap_or(s).to_string()
}

pub fn collect_entities(d: &ErDiagram) -> Value {
    let mut by_name: Vec<(String, Value)> = Vec::new();
    let mut set =
        |name: &str, v: Value, replace: bool| match by_name.iter_mut().find(|e| e.0 == name) {
            Some(e) => {
                if replace {
                    e.1 = v;
                }
            }
            None => by_name.push((name.to_string(), v)),
        };
    for e in &d.entities {
        let attributes: Vec<Value> = e
            .attributes
            .iter()
            .map(|a| {
                let mut v = json!({ "type": a.ty, "name": a.name, "keys": a.keys });
                if let Some(c) = &a.comment {
                    v["comment"] = unquote(c).into();
                }
                v
            })
            .collect();
        set(
            &e.name,
            json!({ "name": e.name, "declared": true, "attributes": attributes }),
            true,
        );
    }
    for r in &d.relationships {
        for name in [&r.lhs, &r.rhs] {
            set(
                name,
                json!({ "name": name, "declared": false, "attributes": [] }),
                false,
            );
        }
    }
    Value::Array(by_name.into_iter().map(|e| e.1).collect())
}

pub fn collect_er_relationships(d: &ErDiagram) -> Value {
    Value::Array(
        d.relationships
            .iter()
            .map(|r| {
                let mut v = json!({ "lhs": r.lhs, "rhs": r.rhs, "cardinality": r.cardinality });
                if let Some(l) = &r.label {
                    v["label"] = unquote(l).into();
                }
                v
            })
            .collect(),
    )
}

// --- the syntax tree as data ---

/// A node of the syntax tree as the conformance recorder writes Langium's (`trace/setup.mjs`): its
/// `$type`, its own properties (an optional one that did not match is absent, an unmatched `?=` is
/// `false`), its CST node as the line it starts on, a cross-reference as `{ $refText }`.
fn node(ty: &str, line: u32, fields: Value) -> Value {
    let mut out = json!({ "$type": ty, "$cstNode": { "line": line } });
    if let (Some(o), Value::Object(f)) = (out.as_object_mut(), fields) {
        o.extend(f.into_iter().filter(|(_, v)| !v.is_null()));
    }
    out
}
fn reference(text: &str) -> Value {
    json!({ "$refText": text })
}

/// `parseClassDiagram(text)`'s value, as data.
pub fn class_ast(d: &Diagram) -> Value {
    let marker = |name: &str, line: u32| node("StereotypeMarker", line, json!({ "name": name }));
    node(
        "Diagram",
        d.line,
        json!({
            "classes": d.classes.iter().map(|c| node("ClassDef", c.line, json!({
                "name": c.name,
                "members": c.members.iter().map(|m| node("ClassMember", m.line, json!({
                    "visibility": m.visibility, "name": m.name, "method": m.method,
                    "params": m.params.iter().map(|p| node("Param", p.line, json!({ "name": p.name, "type": p.ty }))).collect::<Vec<_>>(),
                    "returnType": m.return_type, "abstract": m.is_abstract, "static": m.is_static, "type": m.ty,
                }))).collect::<Vec<_>>(),
                "stereotypes": c.stereotypes.iter().map(|s| marker(&s.0, s.1)).collect::<Vec<_>>(),
            }))).collect::<Vec<_>>(),
            "stereotypeAssignments": d.assignments.iter().map(|a| node("StereotypeAssignment", a.line, json!({
                "stereotype": marker(&a.stereotype, a.stereotype_line), "classRef": reference(&a.class_ref),
            }))).collect::<Vec<_>>(),
            "relationships": d.relationships.iter().map(|r| node("Relationship", r.line, json!({
                "lhs": reference(&r.lhs), "lhsCard": r.lhs_card, "arrow": r.arrow, "rhsCard": r.rhs_card,
                "rhs": reference(&r.rhs), "label": r.label,
            }))).collect::<Vec<_>>(),
            "notes": d.notes.iter().map(|n| node("Note", n.line, json!({
                "target": n.target.as_deref().map(reference), "text": n.text,
            }))).collect::<Vec<_>>(),
            "directives": d.directives.iter().map(|x| node("Directive", x.1, json!({ "text": x.0 }))).collect::<Vec<_>>(),
        }),
    )
}

/// `parseErDiagram(text)`'s value, as data.
pub fn er_ast(d: &ErDiagram) -> Value {
    node(
        "ErDiagram",
        d.line,
        json!({
            "entities": d.entities.iter().map(|e| node("ErEntityDef", e.line, json!({
                "name": e.name,
                "attributes": e.attributes.iter().map(|a| node("ErAttribute", a.line, json!({
                    "type": a.ty, "name": a.name, "keys": a.keys, "comment": a.comment,
                }))).collect::<Vec<_>>(),
            }))).collect::<Vec<_>>(),
            "relationships": d.relationships.iter().map(|r| node("ErRelationship", r.line, json!({
                "lhs": r.lhs, "cardinality": r.cardinality, "rhs": r.rhs, "label": r.label,
            }))).collect::<Vec<_>>(),
            "notes": d.notes.iter().map(|n| node("ErNote", n.line, json!({ "target": n.target, "text": n.text }))).collect::<Vec<_>>(),
        }),
    )
}

// --- the dump compared with `harness/model-js.mjs` ---

pub fn class_dump(text: &str) -> Value {
    let d = match parse_class(text) {
        Ok(d) => d,
        Err(e) => return json!({ "error": e }),
    };
    let classes: Vec<Value> = collect_classes(&d)
        .iter()
        .map(|c| json!({ "name": c.name, "stereotypes": c.stereotypes, "memberNames": c.member_names, "methodNames": c.method_names, "line": c.line, "ancestors": ancestor_paths(&d, &c.name).into_iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>() }))
        .collect();
    json!({
        "ast": {
            "classes": d.classes.iter().map(|c| json!({
                "name": c.name, "line": c.line,
                "members": c.members.iter().map(|m| json!({ "name": m.name, "line": m.line, "visibility": m.visibility, "method": m.method, "params": m.params.iter().map(|p| json!({ "name": p.name, "type": p.ty })).collect::<Vec<_>>(), "returnType": m.return_type, "abstract": m.is_abstract, "static": m.is_static, "type": m.ty })).collect::<Vec<_>>(),
                "stereotypes": c.stereotypes.iter().map(|s| json!({ "name": s.0, "line": s.1 })).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "stereotypeAssignments": d.assignments.iter().map(|a| json!({ "stereotype": a.stereotype, "classRef": a.class_ref, "line": a.line })).collect::<Vec<_>>(),
            "relationships": d.relationships.iter().map(|r| json!({ "lhs": r.lhs, "lhsCard": r.lhs_card, "arrow": r.arrow, "rhsCard": r.rhs_card, "rhs": r.rhs, "label": r.label, "line": r.line })).collect::<Vec<_>>(),
            "notes": d.notes.iter().map(|n| json!({ "target": n.target, "text": n.text, "line": n.line })).collect::<Vec<_>>(),
            "directives": d.directives.iter().map(|x| json!({ "text": x.0, "line": x.1 })).collect::<Vec<_>>(),
        },
        "classes": classes,
        "relationships": d.relationships.iter().map(|r| json!({ "source": r.lhs, "target": r.rhs, "arrow": r.arrow, "label": r.label })).collect::<Vec<_>>(),
        "directives": parse_directives(&d),
        "references": validate_references(&d),
    })
}

pub fn er_dump(text: &str) -> Value {
    let d = match parse_er(text) {
        Ok(d) => d,
        Err(e) => return json!({ "error": e }),
    };
    json!({
        "ast": {
            "entities": d.entities.iter().map(|e| json!({ "name": e.name, "line": e.line, "attributes": e.attributes.iter().map(|a| json!({ "type": a.ty, "name": a.name, "keys": a.keys, "comment": a.comment, "line": a.line })).collect::<Vec<_>>() })).collect::<Vec<_>>(),
            "relationships": d.relationships.iter().map(|r| json!({ "lhs": r.lhs, "cardinality": r.cardinality, "rhs": r.rhs, "label": r.label, "line": r.line })).collect::<Vec<_>>(),
            "notes": d.notes.iter().map(|n| json!({ "target": n.target, "text": n.text, "line": n.line })).collect::<Vec<_>>(),
        },
        "entities": collect_entities(&d),
        "relationships": collect_er_relationships(&d),
    })
}
