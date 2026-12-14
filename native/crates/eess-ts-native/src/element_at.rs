//! eess-ts's functions over one ts-morph node, read from the oxc tree of the node's file:
//! `getElementName` and `enclosingScopeName` (`core/violation.ts`), `collectObjectLiteralFunctions`
//! (`core/object-literal-functions.ts`) and `identifyMatches` (`conditions/match-identity.ts`).
//!
//! A node is named as ts-morph names it: its kind by TypeScript's name and its span. TypeScript's
//! span of a declaration starts at its first modifier (`export class A`) where oxc's starts at the
//! keyword, so a node is found by its kind and its end, and its start within TypeScript's.
use oxc_allocator::Allocator;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, Expression, MethodDefinitionKind, ObjectExpression, ObjectPropertyKind,
    PropertyKey, PropertyKind,
};
use oxc_semantic::{AstNodes, SemanticBuilder};
use oxc_span::GetSpan;
use oxc_syntax::node::NodeId;

/// A node as eess-ts hands one out: its kind by TypeScript's name, its span in bytes, and its name
/// where ts-morph's `getName()` gives one.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeRef {
    pub kind: &'static str,
    pub start: u32,
    pub end: u32,
    pub name: Option<String>,
}

/// One function an object literal holds, and the keys that lead to it.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectLiteralFunction {
    pub node: NodeRef,
    pub key_path: Vec<String>,
}

/// The node's kind by TypeScript's name; `None` for an oxc node that is no node of its own in
/// TypeScript (a method's function) or a kind not named here.
fn ts_kind(nodes: &AstNodes, id: NodeId) -> Option<&'static str> {
    Some(match nodes.kind(id) {
        AstKind::Class(c) if c.is_declaration() => "ClassDeclaration",
        AstKind::Class(_) => "ClassExpression",
        AstKind::Function(f) => {
            if is_method_function(nodes, id) {
                return None;
            }
            if f.is_declaration() {
                "FunctionDeclaration"
            } else {
                "FunctionExpression"
            }
        }
        AstKind::ArrowFunctionExpression(_) => "ArrowFunction",
        AstKind::VariableDeclarator(_) => "VariableDeclaration",
        AstKind::MethodDefinition(m) => match m.kind {
            MethodDefinitionKind::Constructor => "Constructor",
            MethodDefinitionKind::Get => "GetAccessor",
            MethodDefinitionKind::Set => "SetAccessor",
            MethodDefinitionKind::Method => "MethodDeclaration",
        },
        AstKind::ObjectProperty(p) => match p.kind {
            PropertyKind::Get => "GetAccessor",
            PropertyKind::Set => "SetAccessor",
            PropertyKind::Init if p.method => "MethodDeclaration",
            PropertyKind::Init if p.shorthand => "ShorthandPropertyAssignment",
            PropertyKind::Init => "PropertyAssignment",
        },
        AstKind::PropertyDefinition(_) => "PropertyDeclaration",
        AstKind::TSInterfaceDeclaration(_) => "InterfaceDeclaration",
        AstKind::TSTypeAliasDeclaration(_) => "TypeAliasDeclaration",
        AstKind::TSEnumDeclaration(_) => "EnumDeclaration",
        AstKind::ExpressionStatement(_) => "ExpressionStatement",
        AstKind::TSAsExpression(_) => "AsExpression",
        AstKind::TSSatisfiesExpression(_) => "SatisfiesExpression",
        AstKind::TSNonNullExpression(_) => "NonNullExpression",
        AstKind::TSTypeAssertion(_) => "TypeAssertionExpression",
        AstKind::ParenthesizedExpression(_) => "ParenthesizedExpression",
        AstKind::CallExpression(_) => "CallExpression",
        AstKind::NewExpression(_) => "NewExpression",
        AstKind::ObjectExpression(_) => "ObjectLiteralExpression",
        AstKind::BlockStatement(_) => "Block",
        AstKind::ImportDeclaration(_) => "ImportDeclaration",
        _ => return None,
    })
}

/// Whether a function is the body of a class or object-literal method, accessor or constructor:
/// in TypeScript the method node holds its body itself.
fn is_method_function(nodes: &AstNodes, id: NodeId) -> bool {
    match nodes.parent_kind(id) {
        AstKind::MethodDefinition(_) => true,
        AstKind::ObjectProperty(p) => p.method || p.kind != PropertyKind::Init,
        _ => false,
    }
}

/// `getNameNode().getText()` of a member: the key as written, brackets and all when computed.
fn key_text(key: &PropertyKey, source: &str) -> Option<String> {
    let span = key.span();
    let text = source.get(span.start as usize..span.end as usize)?;
    match key {
        PropertyKey::StaticIdentifier(_)
        | PropertyKey::StaticStringLiteral(_)
        | PropertyKey::StaticNumericLiteral(_)
        | PropertyKey::StaticBigIntLiteral(_)
        | PropertyKey::PrivateIdentifier(_) => Some(text.to_string()),
        _ => {
            // A computed name's text is `[expression]`, read out to its brackets.
            let open = source[..span.start as usize].trim_end();
            let close = source[span.end as usize..].trim_start();
            (open.ends_with('[') && close.starts_with(']')).then(|| {
                let from = open.len() - 1;
                let to = source.len() - close.len() + 1;
                source[from..to].to_string()
            })
        }
    }
}

/// `getNodeName`: a declaration's own name; `"constructor"` for a constructor.
fn node_name(nodes: &AstNodes, id: NodeId, source: &str) -> Option<String> {
    let text = |span: oxc_span::Span| source[span.start as usize..span.end as usize].to_string();
    match nodes.kind(id) {
        AstKind::MethodDefinition(m) if m.kind == MethodDefinitionKind::Constructor => {
            Some("constructor".to_string())
        }
        AstKind::Class(c) if c.is_declaration() => c.id.as_ref().map(|i| i.name.to_string()),
        AstKind::Function(f) if f.is_declaration() => f.id.as_ref().map(|i| i.name.to_string()),
        AstKind::TSInterfaceDeclaration(d) => Some(d.id.name.to_string()),
        AstKind::TSTypeAliasDeclaration(d) => Some(d.id.name.to_string()),
        AstKind::TSEnumDeclaration(d) => Some(d.id.name.to_string()),
        AstKind::MethodDefinition(m) => key_text(&m.key, source),
        AstKind::PropertyDefinition(p) => key_text(&p.key, source),
        AstKind::ObjectProperty(p) if p.method || p.kind != PropertyKind::Init => {
            key_text(&p.key, source)
        }
        AstKind::VariableDeclarator(d) => Some(match &d.id {
            BindingPattern::BindingIdentifier(i) => i.name.to_string(),
            pattern => text(pattern.span()),
        }),
        _ => None,
    }
}

/// `isTopLevelDeclaration`: where the walk to the enclosing scope stops.
fn is_top_level_declaration(nodes: &AstNodes, id: NodeId) -> bool {
    matches!(
        ts_kind(nodes, id),
        Some(
            "ClassDeclaration"
                | "InterfaceDeclaration"
                | "TypeAliasDeclaration"
                | "EnumDeclaration"
                | "FunctionDeclaration"
        )
    )
}

/// `getStructuralName`: a member's name, or a function's that a variable holds.
fn structural_name(nodes: &AstNodes, id: NodeId, source: &str) -> Option<String> {
    match ts_kind(nodes, id)? {
        "Constructor" => Some("constructor".to_string()),
        "MethodDeclaration" | "GetAccessor" | "SetAccessor" | "PropertyDeclaration" => {
            node_name(nodes, id, source)
        }
        "ArrowFunction" | "FunctionExpression" => {
            let parent = nodes.parent_id(id);
            matches!(nodes.kind(parent), AstKind::VariableDeclarator(_))
                .then(|| node_name(nodes, parent, source))
                .flatten()
        }
        _ => None,
    }
}

/// `enclosingScopeName(node)`: the dotted name of the declarations around a node, never its own.
fn enclosing_scope_name(nodes: &AstNodes, id: NodeId, source: &str) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for ancestor in nodes.ancestor_ids(id) {
        if is_top_level_declaration(nodes, ancestor) {
            if let Some(name) = node_name(nodes, ancestor, source) {
                parts.insert(0, name);
            }
            break;
        }
        if let Some(name) = structural_name(nodes, ancestor, source) {
            parts.insert(0, name);
        }
    }
    (!parts.is_empty()).then(|| parts.join("."))
}

/// The node of a kind that ends at `end` and starts at or after `start`: the outermost such.
fn find(nodes: &AstNodes, kind: &str, start: u32, end: u32) -> Result<NodeId, String> {
    nodes
        .iter()
        .filter(|n| {
            let span = n.kind().span();
            span.end == end && span.start >= start && ts_kind(nodes, n.id()) == Some(kind)
        })
        .min_by_key(|n| n.kind().span().start)
        .map(oxc_semantic::AstNode::id)
        .ok_or_else(|| format!("no {kind} at {start}..{end} in the native tree"))
}

/// Parse a file and answer from its tree.
fn with_tree<T>(
    path: &str,
    source: &str,
    answer: impl FnOnce(&AstNodes) -> Result<T, String>,
) -> Result<T, String> {
    let allocator = Allocator::default();
    let parsed = crate::reader::json::parse(&allocator, source, path);
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program)
        .semantic;
    answer(semantic.nodes())
}

/// `getElementName(node)` of the node of `kind` at `start..end` (bytes): its own name, else the
/// name of the scope around it, else its kind.
pub fn element_name(
    path: &str,
    source: &str,
    kind: &str,
    start: u32,
    end: u32,
) -> Result<String, String> {
    with_tree(path, source, |nodes| {
        let id = find(nodes, kind, start, end)?;
        Ok(element_name_of(nodes, id, source, kind))
    })
}

/// `getElementName` of the node `id` of `kind`: its own name, else the scope's around it, else
/// its kind.
fn element_name_of(nodes: &AstNodes, id: NodeId, source: &str, kind: &str) -> String {
    node_name(nodes, id, source)
        .or_else(|| enclosing_scope_name(nodes, id, source))
        .unwrap_or_else(|| kind.to_string())
}

/// What [`element_name`] names each node of one kind in a file, read in one parse for every node
/// of that kind a caller names (bug 0703): by each node's end, its start and its name, in the
/// tree's order.
pub type NameTable = std::collections::HashMap<u32, Vec<(u32, String)>>;

/// The [`NameTable`] of the nodes of `kind` in the file.
pub fn name_table(path: &str, source: &str, kind: &str) -> NameTable {
    let named = with_tree(path, source, |nodes| {
        let mut table = NameTable::new();
        for n in nodes.iter() {
            if ts_kind(nodes, n.id()) == Some(kind) {
                let span = n.kind().span();
                let name = element_name_of(nodes, n.id(), source, kind);
                table.entry(span.end).or_default().push((span.start, name));
            }
        }
        Ok::<_, String>(table)
    });
    named.unwrap_or_default()
}

/// [`element_name`] of the node of the table's kind at `start..end`, read off its [`NameTable`]:
/// the node [`find`] finds (the least start at or after `start` of those ending at `end`, the first
/// of them in the tree), its name.
pub fn name_in(table: &NameTable, kind: &str, start: u32, end: u32) -> Result<String, String> {
    table
        .get(&end)
        .and_then(|at| {
            at.iter()
                .filter(|(s, _)| *s >= start)
                .min_by_key(|(s, _)| *s)
                .map(|(_, name)| name.clone())
        })
        .ok_or_else(|| format!("no {kind} at {start}..{end} in the native tree"))
}

/// `throughWrappers`: an expression with its parentheses and type wrappers taken off.
fn through_wrappers<'e, 'a>(mut expression: &'e Expression<'a>) -> &'e Expression<'a> {
    loop {
        expression = match expression {
            Expression::ParenthesizedExpression(e) => &e.expression,
            Expression::TSAsExpression(e) => &e.expression,
            Expression::TSTypeAssertion(e) => &e.expression,
            Expression::TSSatisfiesExpression(e) => &e.expression,
            Expression::TSNonNullExpression(e) => &e.expression,
            other => return other,
        }
    }
}

/// `keyOf(prop)`: a string key's value, `<computed>` for a computed one, else the key as written.
fn key_of(key: &PropertyKey, source: &str) -> Result<String, String> {
    Ok(match key {
        PropertyKey::StaticStringLiteral(s) => s
            .value
            .as_str()
            .ok_or("a key that is not well-formed text")?
            .to_string(),
        PropertyKey::StaticIdentifier(_)
        | PropertyKey::StaticNumericLiteral(_)
        | PropertyKey::StaticBigIntLiteral(_)
        | PropertyKey::PrivateIdentifier(_) => {
            let span = key.span();
            source[span.start as usize..span.end as usize].to_string()
        }
        _ => "<computed>".to_string(),
    })
}

fn walk_object(
    object: &ObjectExpression,
    key_path: &[String],
    depth: usize,
    max_depth: usize,
    include_accessors: bool,
    source: &str,
    out: &mut Vec<ObjectLiteralFunction>,
) -> Result<(), String> {
    if depth >= max_depth {
        return Ok(());
    }
    let path_with = |key: String| {
        let mut path = key_path.to_vec();
        path.push(key);
        path
    };
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(p) = property else {
            continue;
        };
        let span = p.span;
        if p.method && p.kind == PropertyKind::Init {
            let name = key_text(&p.key, source);
            out.push(ObjectLiteralFunction {
                node: NodeRef {
                    kind: "MethodDeclaration",
                    start: span.start,
                    end: span.end,
                    name,
                },
                key_path: path_with(key_of(&p.key, source)?),
            });
            continue;
        }
        if p.kind != PropertyKind::Init {
            if include_accessors {
                let (kind, word) = if p.kind == PropertyKind::Get {
                    ("GetAccessor", "get")
                } else {
                    ("SetAccessor", "set")
                };
                let name = key_text(&p.key, source);
                out.push(ObjectLiteralFunction {
                    node: NodeRef {
                        kind,
                        start: span.start,
                        end: span.end,
                        name: name.clone(),
                    },
                    key_path: path_with(format!("{word} {}", name.unwrap_or_default())),
                });
            }
            continue;
        }
        if p.shorthand {
            continue;
        }
        let key = key_of(&p.key, source)?;
        let value = through_wrappers(&p.value);
        let at = value.span();
        match value {
            Expression::ArrowFunctionExpression(_) => out.push(ObjectLiteralFunction {
                node: NodeRef {
                    kind: "ArrowFunction",
                    start: at.start,
                    end: at.end,
                    name: None,
                },
                key_path: path_with(key),
            }),
            Expression::FunctionExpression(f) => out.push(ObjectLiteralFunction {
                node: NodeRef {
                    kind: "FunctionExpression",
                    start: at.start,
                    end: at.end,
                    name: f.id.as_ref().map(|i| i.name.to_string()),
                },
                key_path: path_with(key),
            }),
            Expression::ObjectExpression(inner) => walk_object(
                inner,
                &path_with(key),
                depth + 1,
                max_depth,
                include_accessors,
                source,
                out,
            )?,
            _ => {}
        }
    }
    Ok(())
}

/// `collectObjectLiteralFunctions(node, { includeAccessors, maxDepth })` of the node of `kind` at
/// `start..end`: every function an object literal holds, to `max_depth` literals deep (3 when not
/// given). Any node that is not an object literal holds none.
pub fn object_literal_functions(
    path: &str,
    source: &str,
    kind: &str,
    (start, end): (u32, u32),
    include_accessors: bool,
    max_depth: Option<usize>,
) -> Result<Vec<ObjectLiteralFunction>, String> {
    if kind != "ObjectLiteralExpression" {
        return Ok(Vec::new());
    }
    with_tree(path, source, |nodes| {
        let id = find(nodes, kind, start, end)?;
        let AstKind::ObjectExpression(object) = nodes.kind(id) else {
            return Err("the node found is not an object literal".to_string());
        };
        let mut out = Vec::new();
        walk_object(
            object,
            &[],
            0,
            max_depth.unwrap_or(3),
            include_accessors,
            source,
            &mut out,
        )?;
        Ok(out)
    })
}

/// The class declarations `classes()` selects in a file, in source order: every one not inside
/// another class. TypeScript's span starts at the first modifier or decorator.
pub fn class_declarations(path: &str, source: &str) -> Result<Vec<NodeRef>, String> {
    with_tree(path, source, |nodes| {
        let mut out = Vec::new();
        for node in nodes.iter() {
            let AstKind::Class(class) = node.kind() else {
                continue;
            };
            if !class.is_declaration()
                || nodes
                    .ancestor_ids(node.id())
                    .any(|a| matches!(nodes.kind(a), AstKind::Class(_)))
            {
                continue;
            }
            let mut start = class.span.start;
            // `export class`, `export default class`: TypeScript's span holds the modifiers.
            if let AstKind::ExportDeclaration(_)
            | AstKind::ExportNamedDeclaration(_)
            | AstKind::ExportDefaultDeclaration(_) = nodes.parent_kind(node.id())
            {
                start = start.min(nodes.parent_kind(node.id()).span().start);
            }
            if let Some(first) = class.decorators.first() {
                start = start.min(first.span.start);
            }
            out.push(NodeRef {
                kind: "ClassDeclaration",
                start,
                end: class.span.end,
                name: class.id.as_ref().map(|i| i.name.to_string()),
            });
        }
        out.sort_by_key(|n| n.start);
        Ok(out)
    })
}

/// `methodCount(cls)`: `cls.getMethods().length`, the class's methods, static or not. A method with
/// no body (an overload signature, an abstract method) is declined: which of those ts-morph's
/// `getMethods()` lists is not ported.
pub fn method_count(
    path: &str,
    source: &str,
    kind: &str,
    start: u32,
    end: u32,
) -> Result<usize, String> {
    with_tree(path, source, |nodes| {
        let id = find(nodes, kind, start, end)?;
        let AstKind::Class(class) = nodes.kind(id) else {
            return Err("the node found is not a class".to_string());
        };
        let mut count = 0;
        for element in &class.body.body {
            match element {
                oxc_ast::ast::ClassElement::MethodDefinition(m)
                    if m.kind == MethodDefinitionKind::Method =>
                {
                    if m.value.body.is_none() {
                        return Err("a method with no body".to_string());
                    }
                    count += 1;
                }
                _ => {}
            }
        }
        Ok(count)
    })
}

/// `identifyMatches(kind, filePath, nodes, matcherDescription)` over the nodes' element names: each
/// match known by its kind, file, element and matcher, and its place among matches of that scope.
pub fn identify_matches(
    kind: &str,
    file: &str,
    names: &[String],
    description: &str,
) -> Vec<String> {
    let mut ordinals: std::collections::HashMap<String, usize> = Default::default();
    names
        .iter()
        .map(|name| {
            let scope = format!("{name}::{description}");
            let ordinal = ordinals.entry(scope.clone()).or_insert(0);
            *ordinal += 1;
            format!("{kind}::{file}::{scope}#{ordinal}")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_member_is_named_from_its_class_and_an_expression_from_its_scope() {
        let source = "export class A {\n  get b() { return 1 as number }\n}\n";
        let start = source.find("get").unwrap() as u32;
        let end = source.find("}\n}").unwrap() as u32 + 1;
        assert_eq!(
            element_name("/a.ts", source, "GetAccessor", start, end).as_deref(),
            Ok("b")
        );
        let at = source.find("1 as").unwrap() as u32;
        assert_eq!(
            element_name("/a.ts", source, "AsExpression", at, at + 11).as_deref(),
            Ok("A.b")
        );
    }

    #[test]
    fn matches_in_one_scope_are_numbered() {
        let names = ["f".to_string(), "f".to_string(), "g".to_string()];
        assert_eq!(
            identify_matches("function-body", "/f.ts", &names, "eval"),
            [
                "function-body::/f.ts::f::eval#1",
                "function-body::/f.ts::f::eval#2",
                "function-body::/f.ts::g::eval#1"
            ]
        );
    }
}
