//! What the rule kinds beyond the first 22 need from a file: matchers written with eess-ts's own
//! matcher functions, the shape of each class, interface, type alias and JSX element, and the
//! name graph that follows `extends` and `implements` across files.
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};
use serde::Serialize;

use crate::computed_key::{member_named, name_as_written};
use crate::jsre::JsRegex;
use crate::project::{File, ModuleEdge, Project};
use crate::reader::Facts;
use crate::reader::leads::{Namespaces, Start};

/// A name followed to the class or the interface it is.
mod followed;
pub use followed::Meaning;

// ─── Matchers ────────────────────────────────────────────────────────────────

pub enum TextTest {
    Exact(String),
    Contains(String),
    Regex(JsRegex),
}

impl TextTest {
    pub fn holds(&self, text: &str) -> bool {
        match self {
            TextTest::Exact(wanted) => text == wanted,
            TextTest::Contains(wanted) => text.contains(wanted.as_str()),
            TextTest::Regex(regex) => regex.is_match(text),
        }
    }
}

pub enum ValueTest {
    Bool(bool),
    Number(f64),
    Text(String),
    Regex(JsRegex),
}

/// One of eess-ts's matcher functions, as the rule wrote it.
pub enum Builtin {
    Call(TextTest),
    Access(TextTest),
    New(TextTest),
    Property {
        name: TextTest,
        value: Option<ValueTest>,
    },
    JsxElement(TextTest),
    JsxText,
    TypeAssertion {
        allow_const: bool,
    },
    NonNull,
    /// Any node whose text holds: the one matcher with no node kind, kept innermost only.
    Expression(crate::functions::TextPat, crate::functions::Prune),
    Comment(TextTest),
}

pub enum PropertyValue {
    True,
    False,
    Number(f64),
    Text(String),
    Other,
}

/// A node the walk is at, in the terms a matcher asks about.
pub enum Seen<'t> {
    Call(&'t str),
    Access(&'t str),
    New(&'t str),
    Property {
        name: &'t str,
        value: &'t PropertyValue,
        value_text: &'t str,
    },
    JsxElement {
        tag: &'t str,
        self_closing: bool,
    },
    JsxText,
    JsxStringChild,
    As {
        is_const: bool,
    },
    AngleAssertion,
    NonNull,
}

/// `a?.b` reads as `a.b`.
pub fn normalized(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains("?.") {
        std::borrow::Cow::Owned(text.replace("?.", "."))
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

impl Builtin {
    /// Whether the matcher takes this node, and where its kind comes among the matcher's kinds.
    pub fn takes(&self, seen: &Seen) -> Option<u8> {
        match (self, seen) {
            (Builtin::Call(test), Seen::Call(text))
            | (Builtin::Access(test), Seen::Access(text)) => {
                test.holds(&normalized(text)).then_some(0)
            }
            (Builtin::New(test), Seen::New(text)) => test.holds(text).then_some(0),
            (
                Builtin::Property { name, value },
                Seen::Property {
                    name: written,
                    value: found,
                    value_text,
                },
            ) => {
                if !name.holds(written) {
                    return None;
                }
                let fits = match (value, found) {
                    (None, _) => true,
                    (Some(ValueTest::Bool(true)), PropertyValue::True)
                    | (Some(ValueTest::Bool(false)), PropertyValue::False) => true,
                    (Some(ValueTest::Number(wanted)), PropertyValue::Number(n)) => wanted == n,
                    (Some(ValueTest::Text(wanted)), PropertyValue::Text(t)) => wanted == t,
                    (Some(ValueTest::Regex(regex)), _) => regex.is_match(value_text),
                    _ => false,
                };
                fits.then_some(0)
            }
            (Builtin::JsxElement(test), Seen::JsxElement { tag, self_closing }) => {
                test.holds(tag).then_some(u8::from(*self_closing))
            }
            (Builtin::JsxText, Seen::JsxText) => Some(0),
            (Builtin::JsxText, Seen::JsxStringChild) => Some(1),
            (Builtin::TypeAssertion { allow_const }, Seen::As { is_const }) => {
                (!(*allow_const && *is_const)).then_some(0)
            }
            (Builtin::TypeAssertion { .. }, Seen::AngleAssertion) => Some(1),
            (Builtin::NonNull, Seen::NonNull) => Some(0),
            _ => None,
        }
    }
}

// ─── Facts ───────────────────────────────────────────────────────────────────

/// A name in an `extends` or `implements` clause: as written, and how to follow it.
#[derive(Serialize, Clone, Default, Debug)]
pub struct Heritage {
    /// The expression without type arguments, as `getExpression().getText()` gives it.
    pub text: String,
    /// The whole clause, type arguments included.
    pub clause: String,
    /// The leftmost identifier, when the expression is a plain dotted name.
    pub root: Option<String>,
    /// The names after the root.
    pub path: Vec<String>,
    /// What the root is: a name of the file, or the module of an `import('s').Name`.
    #[serde(skip)]
    pub start: Option<Start>,
    /// For a base written as a call (`extends Scoped(Base)`): the names handed to it, at any depth.
    #[serde(skip)]
    pub mixin: Vec<Heritage>,
}

#[derive(Serialize, Clone, Default)]
pub struct Region {
    pub start: u32,
    pub end: u32,
    /// The region is an expression: the node itself can match, and comes first.
    pub expression: bool,
    /// Searched only when all of the class's code is: decorators, computed names, the base.
    pub wiring: bool,
}

/// A property of an instance, as declared.
#[derive(Serialize, Clone, Default)]
pub struct Member {
    pub name: String,
    pub readonly: bool,
    pub optional: bool,
    /// The annotation as written, where there is one.
    pub type_text: Option<String>,
    pub method: bool,
}

#[derive(Serialize, Clone, Default)]
pub struct Parameter {
    pub member: String,
    pub name: String,
    pub type_text: Option<String>,
    pub optional: bool,
    pub rest: bool,
    pub initialised: bool,
}

#[derive(Serialize, Clone, Default)]
pub struct ClassExtra {
    pub start: u32,
    pub symbol: Option<u32>,
    pub export_keyword: bool,
    pub is_abstract: bool,
    pub extends: Option<Heritage>,
    pub implements: Vec<Heritage>,
    /// Each decorator's name, and the identifier it is when it is one.
    pub decorators: Vec<(String, Option<String>)>,
    /// `getProperties()`: the property declarations, static or not.
    pub properties: Vec<String>,
    /// The same declarations, each with where it starts and what its declared form says of
    /// `getType().getText() === 'any'` (`noAnyProperties()`).
    #[serde(skip)]
    pub declared: Vec<DeclaredProperty>,
    /// `getMembers().length`.
    pub member_count: u32,
    pub regions: Vec<Region>,
    /// Each callable member's parameter list, between its parentheses: a comment matcher reads
    /// the comments placed there, after everything else.
    pub parameter_lists: Vec<(u32, u32)>,
    /// What of those lists is wiring: each parameter decorator, from the end of what precedes it.
    pub parameter_wiring: Vec<(u32, u32)>,
    /// The instance's own properties as declared: what `getType().getProperties()` starts from.
    pub instance: Vec<Member>,
    pub parameters: Vec<Parameter>,
    /// The enclosing declaration's name, for a class with none of its own.
    pub scope: Option<String>,
}

/// A class's property declaration, for `noAnyProperties()`.
#[derive(Clone)]
pub struct DeclaredProperty {
    /// `getName()`: the name as written.
    pub name: String,
    /// Where `getStart()` is: its first decorator or modifier.
    pub start: u32,
    /// Where it ends, by which the host's checker types it (finding 5983).
    pub end: u32,
    pub any: AnyNess,
}

/// Whether the checker types a property `any`, as far as its declared form tells without one.
#[derive(Clone)]
pub enum AnyNess {
    Any,
    NotAny,
    /// Not `any` when every one of these names is a class or an interface (or a library type),
    /// and none is an alias or a name this engine cannot follow: the checker types an unresolved
    /// name `any`.
    Names(Vec<Heritage>),
    /// What only the checker can say, and why.
    Unknown(&'static str),
}

const UNREAD_TYPE: &str = "a property type whose `any` only the type checker can tell";

/// What a declared type says of `any`: a union or intersection with `any` in it is `any`.
fn any_of_type(source: &str, names: &Namespaces, ty: &TSType) -> AnyNess {
    match ty {
        TSType::TSAnyKeyword(_) => AnyNess::Any,
        TSType::TSParenthesizedType(inner) => any_of_type(source, names, &inner.type_annotation),
        TSType::TSUnionType(it) => any_of_parts(source, names, &it.types),
        TSType::TSIntersectionType(it) => any_of_parts(source, names, &it.types),
        TSType::TSStringKeyword(_)
        | TSType::TSNumberKeyword(_)
        | TSType::TSBooleanKeyword(_)
        | TSType::TSBigIntKeyword(_)
        | TSType::TSSymbolKeyword(_)
        | TSType::TSObjectKeyword(_)
        | TSType::TSUnknownKeyword(_)
        | TSType::TSNeverKeyword(_)
        | TSType::TSVoidKeyword(_)
        | TSType::TSUndefinedKeyword(_)
        | TSType::TSNullKeyword(_)
        | TSType::TSLiteralType(_)
        | TSType::TSTemplateLiteralType(_)
        | TSType::TSArrayType(_)
        | TSType::TSTupleType(_)
        | TSType::TSFunctionType(_)
        | TSType::TSConstructorType(_)
        | TSType::TSTypeLiteral(_) => AnyNess::NotAny,
        TSType::TSTypeOperatorType(it) if it.operator == TSTypeOperatorOperator::Readonly => {
            AnyNess::NotAny
        }
        TSType::TSTypeReference(it) => {
            AnyNess::Names(vec![type_heritage(source, names, &it.type_name, it.span)])
        }
        _ => AnyNess::Unknown(UNREAD_TYPE),
    }
}

fn any_of_parts(source: &str, names: &Namespaces, parts: &[TSType]) -> AnyNess {
    let mut named = Vec::new();
    let mut unknown = None;
    for part in parts {
        match any_of_type(source, names, part) {
            AnyNess::Any => return AnyNess::Any,
            AnyNess::NotAny => {}
            AnyNess::Names(more) => named.extend(more),
            AnyNess::Unknown(why) => unknown = Some(why),
        }
    }
    match unknown {
        Some(why) => AnyNess::Unknown(why),
        None if named.is_empty() => AnyNess::NotAny,
        None => AnyNess::Names(named),
    }
}

/// What an initializer says of `any`, for a property with no annotation: only forms whose type
/// is never `any` whatever the compiler options (`null`, `undefined` and `void` widen to `any`
/// without `strictNullChecks`).
fn any_of_initializer(source: &str, names: &Namespaces, value: &Expression) -> AnyNess {
    match value {
        Expression::StringLiteral(_)
        | Expression::NumericLiteral(_)
        | Expression::BigIntLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::RegExpLiteral(_)
        | Expression::TemplateLiteral(_)
        | Expression::ArrayExpression(_)
        | Expression::ObjectExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::FunctionExpression(_)
        | Expression::ClassExpression(_) => AnyNess::NotAny,
        Expression::UnaryExpression(it) if it.operator != UnaryOperator::Void => AnyNess::NotAny,
        Expression::ParenthesizedExpression(it) => {
            any_of_initializer(source, names, &it.expression)
        }
        Expression::TSAsExpression(it) => match &it.type_annotation {
            TSType::TSTypeReference(r) if slice(source, r.type_name.span()) == "const" => {
                AnyNess::NotAny
            }
            other => any_of_type(source, names, other),
        },
        _ => AnyNess::Unknown(
            "an untyped property whose type the checker infers from its initializer",
        ),
    }
}

#[derive(Serialize, Clone)]
pub enum Shape {
    Literal(Vec<Member>),
    Reference(Heritage),
    Intersection(Vec<Shape>),
    /// A union: like an object literal, the checker prints its alias by the alias's own name.
    Union,
    /// `Partial<T>`, `Required<T>`, `Readonly<T>`, `Pick<T, K>`, `Omit<T, K>` with literal keys: the
    /// checker's properties are T's, kept, dropped or re-marked.
    Utility(String, Box<Shape>, Vec<String>),
    Other,
}

#[derive(Serialize, Clone, Default)]
pub struct TypeFact {
    pub name: String,
    pub interface: bool,
    pub line: u32,
    pub symbol: u32,
    pub export_keyword: bool,
    pub extends: Vec<Heritage>,
    pub members: Vec<Member>,
    /// A type alias's right-hand side.
    pub shape: Option<Shape>,
    /// The type that an alias is another name of, with its type arguments left out.
    #[serde(skip)]
    pub named: Option<Heritage>,
    pub type_text: String,
    /// Its statement's span in bytes, as the compiler's node has it (`getStart()`, `getEnd()`): an
    /// `export` and a closing `;` included. A frozen population names the type by it where the
    /// walk is not built (finding 4910).
    #[serde(skip)]
    pub span: (u32, u32),
}

#[derive(Serialize, Clone)]
pub struct JsxFact {
    pub name: String,
    pub line: u32,
    /// The element's span in bytes: from its `<` to the end of its closing tag, or of `/>`.
    pub start: u32,
    pub end: u32,
    /// `<X />` (TypeScript's `JsxSelfClosingElement`) rather than `<X>…</X>`.
    pub self_closing: bool,
    /// Each named attribute and its value: `None` for one with no value.
    pub attributes: Vec<(String, Option<String>)>,
}

impl JsxFact {
    /// What eess-ts's `ArchJsxElement` answers of the element, as the host wraps the caller's node
    /// in it (findings 5320, 5630): its tag, whether it is HTML, its named attributes (the value of
    /// a string, the text of any other value, `null` for none) and whether it can hold children.
    pub fn handed(&self) -> serde_json::Value {
        serde_json::json!({
            "name": self.name,
            "html": html_tag(&self.name),
            "attributes": self.attributes,
            "children": !self.self_closing,
        })
    }
}

/// Whether a JSX tag names an HTML element (`isHtmlTag`): no dot, and a first character (its first
/// UTF-16 unit, as JavaScript indexes) that lowercasing leaves as it is.
pub(crate) fn html_tag(tag: &str) -> bool {
    if tag.contains('.') {
        return false;
    }
    match tag.chars().next() {
        None => false,
        // Half of a surrogate pair: `toLowerCase()` leaves it as it is.
        Some(c) if c.len_utf16() > 1 => true,
        Some(c) => c.to_lowercase().eq(std::iter::once(c)),
    }
}

#[derive(Serialize, Clone)]
pub struct Aliased {
    pub line: u32,
    pub name: String,
    pub alias: String,
}

#[derive(Serialize, Clone)]
pub struct ImportLocal {
    pub local: String,
    pub specifier: String,
    /// `None` for a default import.
    pub imported: Option<String>,
    pub namespace: bool,
}

/// A top-level statement, as a module-scoped body search treats it.
#[derive(Serialize, Clone)]
pub struct TopStatement {
    pub start: u32,
    pub end: u32,
    /// 0: a class or function, not searched. 1: searched whole. 2: a variable statement.
    pub kind: u8,
    pub initialisers: Vec<(u32, u32)>,
}

#[derive(Serialize, Clone)]
pub struct FrameSpan {
    pub start: u32,
    pub end: u32,
    pub name: Option<String>,
    pub top: bool,
}

#[derive(Serialize, Default)]
pub struct RestFacts {
    /// `SourceFile.getStartLineNumber()`: the line of the first token.
    pub start_line: u32,
    pub aliased: Vec<Aliased>,
    pub imports: Vec<ImportLocal>,
    pub exported_starts: Vec<u32>,
    pub types: Vec<TypeFact>,
    /// Those inside a namespace or a function, which no rule selects and a name can lead to: without their
    /// members (bug 1191).
    #[serde(skip)]
    pub inner_types: Vec<TypeFact>,
    pub jsx: Vec<JsxFact>,
    pub top: Vec<TopStatement>,
    pub frames: Vec<FrameSpan>,
}

fn slice(source: &str, span: Span) -> &str {
    &source[span.start as usize..span.end as usize]
}

/// A property name as the checker's symbol carries it.
fn symbol_name(source: &str, key: &PropertyKey) -> String {
    match key {
        PropertyKey::StaticStringLiteral(s) => s.value.as_str().unwrap_or_default().to_string(),
        _ => member_named(source, key),
    }
}

/// The names of a dotted type name after its root, which it gives.
fn type_name_path<'e, 'a>(
    name: &'e TSTypeName<'a>,
    out: &mut Vec<String>,
) -> Option<&'e IdentifierReference<'a>> {
    match name {
        TSTypeName::IdentifierReference(root) => Some(root),
        TSTypeName::QualifiedName(q) => {
            let root = type_name_path(&q.left, out)?;
            out.push(q.right.name.as_str().to_string());
            Some(root)
        }
        TSTypeName::ThisExpression(_) => None,
    }
}

/// The names of `import('s').N.Name` after the module.
fn qualifier_path(qualifier: &TSImportTypeQualifier, out: &mut Vec<String>) {
    match qualifier {
        TSImportTypeQualifier::Identifier(name) => out.push(name.name.as_str().to_string()),
        TSImportTypeQualifier::QualifiedName(name) => {
            qualifier_path(&name.left, out);
            out.push(name.right.name.as_str().to_string());
        }
    }
}

/// The same of an expression, where it is a plain dotted name.
fn expression_path<'e, 'a>(
    expression: &'e Expression<'a>,
    out: &mut Vec<String>,
) -> Option<&'e IdentifierReference<'a>> {
    match expression {
        Expression::Identifier(root) => Some(root),
        Expression::StaticMemberExpression(m) => {
            let root = expression_path(&m.object, out)?;
            out.push(m.property.name.as_str().to_string());
            Some(root)
        }
        _ => None,
    }
}

/// The plain names among a call's arguments, through calls nested in them.
fn mixin_names(expression: &Expression, source: &str, names: &Namespaces, out: &mut Vec<Heritage>) {
    match expression {
        Expression::ParenthesizedExpression(inner) => {
            mixin_names(&inner.expression, source, names, out);
        }
        Expression::CallExpression(call) => {
            for argument in &call.arguments {
                let Some(argument) = argument.as_expression() else {
                    continue;
                };
                let named = expression_heritage(source, names, argument);
                if named.root.is_some() {
                    out.push(named);
                } else {
                    mixin_names(argument, source, names, out);
                }
            }
        }
        _ => {}
    }
}

fn heritage_of(
    text: &str,
    clause: &str,
    names: &Namespaces,
    root: Option<&IdentifierReference>,
    path: Vec<String>,
) -> Heritage {
    Heritage {
        text: text.to_string(),
        clause: clause.to_string(),
        root: root.map(|id| id.name.as_str().to_string()),
        path: if root.is_some() { path } else { Vec::new() },
        start: root.and_then(|id| names.symbol(id)).map(Start::Symbol),
        mixin: Vec::new(),
    }
}

fn type_heritage(source: &str, names: &Namespaces, name: &TSTypeName, whole: Span) -> Heritage {
    let mut path = Vec::new();
    let root = type_name_path(name, &mut path);
    let text = slice(source, name.span());
    heritage_of(text, slice(source, whole), names, root, path)
}

fn expression_heritage(source: &str, names: &Namespaces, expression: &Expression) -> Heritage {
    let mut path = Vec::new();
    let root = expression_path(expression, &mut path);
    let text = slice(source, expression.span());
    heritage_of(text, text, names, root, path)
}

fn members_of(source: &str, signatures: &[TSSignature]) -> Vec<Member> {
    let mut out: Vec<Member> = Vec::new();
    for signature in signatures {
        match signature {
            TSSignature::TSPropertySignature(p) => {
                let name = symbol_name(source, &p.key);
                if !out.iter().any(|m| m.name == name) {
                    out.push(Member {
                        name,
                        readonly: p.readonly,
                        optional: p.optional,
                        type_text: p
                            .type_annotation
                            .as_ref()
                            .map(|t| slice(source, t.type_annotation.span()).to_string()),
                        method: false,
                    });
                }
            }
            TSSignature::TSMethodSignature(m) => {
                let name = symbol_name(source, &m.key);
                if !out.iter().any(|x| x.name == name) {
                    out.push(Member {
                        name,
                        readonly: false,
                        optional: m.optional,
                        type_text: None,
                        method: true,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// The keys a `Pick`/`Omit` names, when they are written out: a string literal or a union of them.
fn literal_keys(ty: &TSType) -> Option<Vec<String>> {
    match ty {
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::StringLiteral(text) => Some(vec![text.value.as_str()?.to_string()]),
            _ => None,
        },
        TSType::TSUnionType(union) => {
            let mut out = Vec::new();
            for member in &union.types {
                out.extend(literal_keys(member)?);
            }
            Some(out)
        }
        TSType::TSParenthesizedType(inner) => literal_keys(&inner.type_annotation),
        _ => None,
    }
}

fn shape_of(source: &str, names: &Namespaces, ty: &TSType) -> Shape {
    match ty {
        TSType::TSTypeLiteral(literal) => Shape::Literal(members_of(source, &literal.members)),
        TSType::TSParenthesizedType(inner) => shape_of(source, names, &inner.type_annotation),
        TSType::TSUnionType(_) => Shape::Union,
        TSType::TSIntersectionType(intersection) => Shape::Intersection(
            intersection
                .types
                .iter()
                .map(|t| shape_of(source, names, t))
                .collect(),
        ),
        TSType::TSTypeReference(reference) if reference.type_arguments.is_none() => {
            Shape::Reference(type_heritage(
                source,
                names,
                &reference.type_name,
                reference.span,
            ))
        }
        TSType::TSTypeReference(reference) => {
            let name = slice(source, reference.type_name.span());
            let arguments = reference.type_arguments.as_ref().map(|a| &a.params);
            let first = arguments.and_then(|a| a.first());
            let second = arguments.and_then(|a| a.get(1));
            match (name, first, second, arguments.map_or(0, |a| a.len())) {
                ("Partial" | "Required" | "Readonly", Some(inner), None, 1) => Shape::Utility(
                    name.to_string(),
                    Box::new(shape_of(source, names, inner)),
                    Vec::new(),
                ),
                ("Pick" | "Omit", Some(inner), Some(keys), 2) => match literal_keys(keys) {
                    Some(keys) => Shape::Utility(
                        name.to_string(),
                        Box::new(shape_of(source, names, inner)),
                        keys,
                    ),
                    None => Shape::Other,
                },
                _ => Shape::Other,
            }
        }
        _ => Shape::Other,
    }
}

fn pattern_regions(pattern: &BindingPattern, out: &mut Vec<Region>) {
    match pattern {
        BindingPattern::BindingIdentifier(_) => {}
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                let computed = !matches!(
                    property.key,
                    PropertyKey::StaticIdentifier(_)
                        | PropertyKey::PrivateIdentifier(_)
                        | PropertyKey::StaticStringLiteral(_)
                        | PropertyKey::StaticNumericLiteral(_)
                        | PropertyKey::StaticBigIntLiteral(_)
                );
                if computed {
                    let span = property.key.span();
                    out.push(Region {
                        start: span.start,
                        end: span.end,
                        expression: true,
                        wiring: false,
                    });
                }
                pattern_regions(&property.value, out);
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for element in array.elements.iter().flatten() {
                pattern_regions(element, out);
            }
        }
        BindingPattern::AssignmentPattern(assignment) => {
            let span = assignment.right.span();
            out.push(Region {
                start: span.start,
                end: span.end,
                expression: true,
                wiring: false,
            });
            pattern_regions(&assignment.left, out);
        }
    }
}

fn is_static_key(key: &PropertyKey) -> bool {
    matches!(
        key,
        PropertyKey::StaticIdentifier(_)
            | PropertyKey::PrivateIdentifier(_)
            | PropertyKey::StaticStringLiteral(_)
            | PropertyKey::StaticNumericLiteral(_)
            | PropertyKey::StaticBigIntLiteral(_)
    )
}

/// The shape of one class `classes()` selects.
pub(crate) fn class_extra(
    it: &Class,
    source: &str,
    names: &Namespaces,
    ambient: bool,
    scope: Option<String>,
) -> ClassExtra {
    let mut extra = ClassExtra {
        start: it.span.start,
        symbol: it
            .id
            .as_ref()
            .map(|id| oxc_index::Idx::index(id.symbol_id()) as u32),
        is_abstract: it.r#abstract,
        scope,
        ..ClassExtra::default()
    };
    heritage_and_decorators(it, source, names, &mut extra);
    let members = Members::of(it, source, ambient);
    let runnable = members.runnable();
    regions(it, source, &runnable, &mut extra);
    parameter_lists(&runnable, &mut extra);
    declared(it, source, names, ambient, &mut extra);
    parameters(&members, source, &mut extra);
    extra
}

/// What the class extends and implements, and its decorators.
fn heritage_and_decorators(it: &Class, source: &str, names: &Namespaces, extra: &mut ClassExtra) {
    if let Some(heritage) = &it.heritage {
        let mut clause = expression_heritage(source, names, &heritage.expression);
        if clause.root.is_none() {
            mixin_names(&heritage.expression, source, names, &mut clause.mixin);
        }
        extra.extends = Some(clause);
    }
    for clause in &it.implements {
        extra.implements.push(type_heritage(
            source,
            names,
            &clause.expression,
            clause.span,
        ));
    }
    for decorator in &it.decorators {
        let mut target = &decorator.expression;
        if let Expression::CallExpression(call) = target {
            target = &call.callee;
        }
        match target {
            Expression::Identifier(id) => extra.decorators.push((
                id.name.as_str().to_string(),
                Some(id.name.as_str().to_string()),
            )),
            Expression::StaticMemberExpression(m) => extra
                .decorators
                .push((m.property.name.as_str().to_string(), None)),
            other => extra
                .decorators
                .push((slice(source, other.span()).to_string(), None)),
        }
    }
}

/// The class's members as the class lists them (methods, constructors, getters, setters): which
/// of its method definitions count.
struct Members<'c, 'a> {
    class: &'c Class<'a>,
    source: &'c str,
    ambient: bool,
    /// The names of the methods with a body, which an overload signature of the same name does
    /// not add to.
    implemented: HashSet<String>,
}

impl<'c, 'a> Members<'c, 'a> {
    fn of(class: &'c Class<'a>, source: &'c str, ambient: bool) -> Self {
        let implemented: HashSet<String> = class
            .body
            .body
            .iter()
            .filter_map(|e| match e {
                ClassElement::MethodDefinition(m)
                    if m.kind == MethodDefinitionKind::Method && m.value.body.is_some() =>
                {
                    Some(member_named(source, &m.key))
                }
                _ => None,
            })
            .collect();
        Members {
            class,
            source,
            ambient,
            implemented,
        }
    }

    fn listed(&self, m: &MethodDefinition) -> bool {
        if m.value.body.is_some() || self.ambient {
            return true;
        }
        match m.kind {
            MethodDefinitionKind::Method => {
                m.r#type == MethodDefinitionType::TSAbstractMethodDefinition
                    || !self
                        .implemented
                        .contains(&member_named(self.source, &m.key))
            }
            MethodDefinitionKind::Constructor => false,
            _ => true,
        }
    }

    /// The listed members of one kind, in the class's order.
    fn of_kind(&self, kind: MethodDefinitionKind) -> Vec<&'c MethodDefinition<'a>> {
        self.class
            .body
            .body
            .iter()
            .filter_map(|e| match e {
                ClassElement::MethodDefinition(m) if m.kind == kind && self.listed(m) => Some(&**m),
                _ => None,
            })
            .collect()
    }

    /// The members that run: methods, then constructors, getters and setters.
    fn runnable(&self) -> Vec<&'c MethodDefinition<'a>> {
        let mut runnable = Vec::new();
        for kind in [
            MethodDefinitionKind::Method,
            MethodDefinitionKind::Constructor,
            MethodDefinitionKind::Get,
            MethodDefinitionKind::Set,
        ] {
            runnable.extend(self.of_kind(kind));
        }
        runnable
    }
}

/// Where a static block's `{` is: past `static` and the whitespace and comments after it.
fn static_block_open(source: &str, span: Span) -> u32 {
    let mut at = span.start as usize + "static".len();
    loop {
        let rest = source.get(at..).unwrap_or_default();
        let code = rest.trim_start_matches(crate::ts_kinds::is_js_whitespace);
        at += rest.len() - code.len();
        if let Some(line) = code.strip_prefix("//") {
            at += 2 + line
                .find(['\n', '\r', '\u{2028}', '\u{2029}'])
                .unwrap_or(line.len());
        } else if let Some(block) = code.strip_prefix("/*") {
            at += 2 + block.find("*/").map_or(block.len(), |i| i + 2);
        } else {
            return at as u32;
        }
    }
}

/// An expression's region: where a matcher searches the class, and whether it is wiring.
fn expression(span: Span, wiring: bool) -> Region {
    Region {
        start: span.start,
        end: span.end,
        expression: true,
        wiring,
    }
}

/// A block's region: searched below itself.
fn block(span: Span) -> Region {
    Region {
        start: span.start,
        end: span.end,
        expression: false,
        wiring: false,
    }
}

/// The class's regions, in the order its search reads them: bodies, parameter defaults, property
/// values, static blocks, then the wiring (decorators, computed keys, heritage), then the
/// parameters' patterns.
fn regions(it: &Class, source: &str, runnable: &[&MethodDefinition], extra: &mut ClassExtra) {
    for member in runnable {
        if let Some(body) = &member.value.body {
            extra.regions.push(block(body.span));
        }
    }
    for member in runnable {
        for parameter in &member.value.params.items {
            if let Some(initializer) = &parameter.initializer {
                extra.regions.push(expression(initializer.span(), false));
            }
        }
    }
    for element in &it.body.body {
        let value = match element {
            ClassElement::PropertyDefinition(p) => p.value.as_ref(),
            ClassElement::AccessorProperty(p) => p.value.as_ref(),
            _ => None,
        };
        if let Some(value) = value {
            extra.regions.push(expression(value.span(), false));
        }
    }
    for element in &it.body.body {
        if let ClassElement::StaticBlock(static_block) = element {
            // `getBody()`: the block after `static`, whose own comments are the search's
            // (finding 4050).
            let open = static_block_open(source, static_block.span);
            extra
                .regions
                .push(block(Span::new(open, static_block.span.end)));
        }
    }
    for member in runnable {
        for parameter in &member.value.params.items {
            for decorator in &parameter.decorators {
                extra
                    .regions
                    .push(expression(decorator.expression.span(), true));
            }
        }
        if member.kind != MethodDefinitionKind::Constructor {
            for decorator in &member.decorators {
                extra
                    .regions
                    .push(expression(decorator.expression.span(), true));
            }
            if !is_static_key(&member.key) {
                extra.regions.push(expression(member.key.span(), true));
            }
        }
    }
    for element in &it.body.body {
        let (decorators, key) = match element {
            ClassElement::PropertyDefinition(p) => (&p.decorators, &p.key),
            ClassElement::AccessorProperty(p) => (&p.decorators, &p.key),
            _ => continue,
        };
        for decorator in decorators {
            extra
                .regions
                .push(expression(decorator.expression.span(), true));
        }
        if !is_static_key(key) {
            extra.regions.push(expression(key.span(), true));
        }
    }
    for decorator in &it.decorators {
        extra
            .regions
            .push(expression(decorator.expression.span(), true));
    }
    if let Some(heritage) = &it.heritage {
        extra
            .regions
            .push(expression(heritage.expression.span(), true));
    }
    for member in runnable {
        for parameter in &member.value.params.items {
            pattern_regions(&parameter.pattern, &mut extra.regions);
        }
    }
}

/// Each runnable member's parameter list between its parentheses, and the parameter decorators in
/// it, each from the end of what precedes it.
fn parameter_lists(runnable: &[&MethodDefinition], extra: &mut ClassExtra) {
    for member in runnable {
        let list = member.value.params.span;
        if list.end > list.start + 1 {
            extra.parameter_lists.push((list.start + 1, list.end - 1));
        }
        let mut before = list.start + 1;
        for parameter in &member.value.params.items {
            for decorator in &parameter.decorators {
                extra.parameter_wiring.push((before, decorator.span.end));
                before = decorator.span.end;
            }
            before = parameter.span.end;
        }
    }
}

/// What the class declares: its properties (with what their declared form says of `any`), its
/// members' count, and the instance's own properties.
fn declared(it: &Class, source: &str, names: &Namespaces, ambient: bool, extra: &mut ClassExtra) {
    let constructed = it.body.body.iter().any(|e| {
        matches!(e, ClassElement::MethodDefinition(m) if m.kind == MethodDefinitionKind::Constructor && m.value.body.is_some())
    });
    let declared = |key: &PropertyKey,
                    span: Span,
                    decorators: &[Decorator],
                    annotation: Option<&TSTypeAnnotation>,
                    value: Option<&Expression>| {
        let any = match (annotation, value) {
            (Some(t), _) => any_of_type(source, names, &t.type_annotation),
            (None, Some(value)) => any_of_initializer(source, names, value),
            // With no constructor nothing assigns it: implicitly `any`.
            (None, None) if !constructed => AnyNess::Any,
            (None, None) => AnyNess::Unknown(
                "an untyped property a constructor may assign (the checker infers its type)",
            ),
        };
        DeclaredProperty {
            name: name_as_written(source, key),
            start: decorators
                .iter()
                .map(|d| d.span.start)
                .chain([span.start])
                .min()
                .unwrap_or(span.start),
            end: span.end,
            any,
        }
    };
    for element in &it.body.body {
        match element {
            ClassElement::PropertyDefinition(p) => {
                extra.declared.push(declared(
                    &p.key,
                    p.span,
                    &p.decorators,
                    p.type_annotation.as_deref(),
                    p.value.as_ref(),
                ));
                extra.properties.push(name_as_written(source, &p.key));
                extra.member_count += 1;
                if !p.r#static {
                    extra.instance.push(Member {
                        name: symbol_name(source, &p.key),
                        readonly: p.readonly,
                        optional: p.optional,
                        type_text: p
                            .type_annotation
                            .as_ref()
                            .map(|t| slice(source, t.type_annotation.span()).to_string()),
                        method: false,
                    });
                }
            }
            ClassElement::AccessorProperty(p) => {
                extra.declared.push(declared(
                    &p.key,
                    p.span,
                    &p.decorators,
                    p.type_annotation.as_deref(),
                    p.value.as_ref(),
                ));
                extra.properties.push(name_as_written(source, &p.key));
                extra.member_count += 1;
                if !p.r#static {
                    extra.instance.push(Member {
                        name: symbol_name(source, &p.key),
                        readonly: false,
                        optional: false,
                        type_text: None,
                        method: false,
                    });
                }
            }
            ClassElement::StaticBlock(_) => extra.member_count += 1,
            ClassElement::MethodDefinition(m) => declared_method(m, source, ambient, extra),
            ClassElement::TSIndexSignature(_) => {}
        }
    }
}

/// A method definition's count among the members, and (a constructor's parameter properties, or
/// an instance method or accessor) the instance's own properties it declares.
fn declared_method(m: &MethodDefinition, source: &str, ambient: bool, extra: &mut ClassExtra) {
    let counted = match m.kind {
        MethodDefinitionKind::Method => {
            m.value.body.is_some()
                || ambient
                || m.r#type == MethodDefinitionType::TSAbstractMethodDefinition
        }
        MethodDefinitionKind::Constructor => m.value.body.is_some() || ambient,
        _ => true,
    };
    if counted {
        extra.member_count += 1;
    }
    if m.kind == MethodDefinitionKind::Constructor {
        for parameter in &m.value.params.items {
            if (parameter.accessibility.is_some() || parameter.readonly)
                && let BindingPattern::BindingIdentifier(id) = &parameter.pattern
            {
                extra.instance.push(Member {
                    name: id.name.as_str().to_string(),
                    readonly: parameter.readonly,
                    optional: parameter.optional,
                    type_text: parameter
                        .type_annotation
                        .as_ref()
                        .map(|t| slice(source, t.type_annotation.span()).to_string()),
                    method: false,
                });
            }
        }
    } else if !m.r#static {
        let name = symbol_name(source, &m.key);
        if !extra.instance.iter().any(|x| x.name == name) {
            // An accessor with no setter cannot be assigned: the checker calls it readonly.
            extra.instance.push(Member {
                name,
                readonly: false,
                optional: m.optional,
                type_text: None,
                method: m.kind == MethodDefinitionKind::Method,
            });
        }
    }
}

/// Each parameter of the class's constructors, methods and setters, in that order, the rest
/// parameter last in each.
fn parameters(members: &Members, source: &str, extra: &mut ClassExtra) {
    let name_of = |m: &MethodDefinition| {
        if m.kind == MethodDefinitionKind::Constructor {
            "constructor".to_string()
        } else {
            name_as_written(source, &m.key)
        }
    };
    for kind in [
        MethodDefinitionKind::Constructor,
        MethodDefinitionKind::Method,
        MethodDefinitionKind::Set,
    ] {
        for member in members.of_kind(kind) {
            for parameter in &member.value.params.items {
                extra.parameters.push(Parameter {
                    member: name_of(member),
                    name: slice(source, parameter.pattern.span()).to_string(),
                    type_text: parameter
                        .type_annotation
                        .as_ref()
                        .map(|t| slice(source, t.type_annotation.span()).to_string()),
                    optional: parameter.optional,
                    rest: false,
                    initialised: parameter.initializer.is_some(),
                });
            }
            if let Some(rest) = &member.value.params.rest {
                extra.parameters.push(Parameter {
                    member: name_of(member),
                    name: slice(source, rest.rest.argument.span()).to_string(),
                    type_text: rest
                        .type_annotation
                        .as_ref()
                        .map(|t| slice(source, t.type_annotation.span()).to_string()),
                    optional: false,
                    rest: true,
                    initialised: false,
                });
            }
        }
    }
}

struct Collector<'s> {
    source: &'s str,
    names: &'s Namespaces<'s>,
    line_starts: &'s [u32],
    facts: RestFacts,
    jsx: bool,
    declaration_file: bool,
    depth: u32,
}

impl Collector<'_> {
    fn line(&self, offset: u32) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }
    fn interface(&mut self, it: &TSInterfaceDeclaration, span: Span, exported: bool) {
        self.facts.types.push(TypeFact {
            name: it.id.name.as_str().to_string(),
            interface: true,
            line: self.line(span.start),
            symbol: oxc_index::Idx::index(it.id.symbol_id()) as u32,
            export_keyword: exported,
            extends: it
                .extends
                .iter()
                .map(|h| type_heritage(self.source, self.names, &h.type_name, h.span))
                .collect(),
            members: members_of(self.source, &it.body.body),
            shape: None,
            named: None,
            type_text: String::new(),
            span: (span.start, span.end),
        });
    }
    /// The type that `ty` names, with or without type arguments.
    fn named(&self, ty: &TSType) -> Option<Heritage> {
        match ty {
            TSType::TSParenthesizedType(inner) => self.named(&inner.type_annotation),
            TSType::TSTypeReference(it) => Some(type_heritage(
                self.source,
                self.names,
                &it.type_name,
                it.span,
            )),
            TSType::TSImportType(it) => {
                let mut path = Vec::new();
                qualifier_path(it.qualifier.as_ref()?, &mut path);
                Some(Heritage {
                    text: slice(self.source, it.span).to_string(),
                    root: Some("import".to_string()),
                    path,
                    start: Some(Start::Module(it.source.value.as_str()?.to_string())),
                    ..Heritage::default()
                })
            }
            _ => None,
        }
    }
    /// A type inside a namespace or a function.
    fn inner(&mut self, id: &BindingIdentifier, extends: Vec<Heritage>, named: Option<Heritage>) {
        self.facts.inner_types.push(TypeFact {
            name: id.name.as_str().to_string(),
            interface: named.is_none(),
            line: self.line(id.span.start),
            symbol: Namespaces::declared(id),
            extends,
            named,
            ..TypeFact::default()
        });
    }
    fn alias(&mut self, it: &TSTypeAliasDeclaration, span: Span, exported: bool) {
        let shape = shape_of(self.source, self.names, &it.type_annotation);
        let members = match &shape {
            Shape::Literal(members) => members.clone(),
            _ => Vec::new(),
        };
        self.facts.types.push(TypeFact {
            name: it.id.name.as_str().to_string(),
            interface: false,
            line: self.line(span.start),
            symbol: oxc_index::Idx::index(it.id.symbol_id()) as u32,
            export_keyword: exported,
            extends: Vec::new(),
            members,
            shape: Some(shape),
            named: self.named(&it.type_annotation),
            type_text: slice(self.source, it.type_annotation.span()).to_string(),
            span: (span.start, span.end),
        });
    }
    fn top(&mut self, statement: &Statement) {
        let span = statement.span();
        let mut entry = TopStatement {
            start: span.start,
            end: span.end,
            kind: 1,
            initialisers: Vec::new(),
        };
        let variables = |declaration: &VariableDeclaration, entry: &mut TopStatement| {
            entry.kind = 2;
            for declarator in &declaration.declarations {
                match &declarator.init {
                    None
                    | Some(Expression::ArrowFunctionExpression(_))
                    | Some(Expression::FunctionExpression(_)) => {}
                    Some(init) => entry
                        .initialisers
                        .push((init.span().start, init.span().end)),
                }
            }
        };
        match statement {
            Statement::ClassDeclaration(_) | Statement::FunctionDeclaration(_) => entry.kind = 0,
            Statement::VariableDeclaration(v) => variables(v, &mut entry),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::ClassDeclaration(_) | Declaration::FunctionDeclaration(_) => {
                    entry.kind = 0
                }
                Declaration::VariableDeclaration(v) => variables(v, &mut entry),
                _ => {}
            },
            Statement::ExportDefaultDeclaration(export) => {
                if matches!(
                    export.declaration,
                    ExportDefaultDeclarationKind::ClassDeclaration(_)
                        | ExportDefaultDeclarationKind::FunctionDeclaration(_)
                ) {
                    entry.kind = 0;
                }
            }
            _ => {}
        }
        self.facts.top.push(entry);
    }
}

/// A JSX element as `jsxElements()` and `collectJsxElements()` read it, on line `line`: its tag, its
/// span, whether it closes itself, and each named attribute with its value (a string's text inside
/// its quotes, any other value's text, `None` for none).
pub fn jsx_fact(source: &str, it: &JSXElement, line: u32) -> JsxFact {
    let opening = &it.opening_element;
    let mut attributes = Vec::new();
    for item in &opening.attributes {
        if let JSXAttributeItem::Attribute(attribute) = item {
            let name = slice(source, attribute.name.span()).to_string();
            let value = attribute.value.as_ref().map(|value| match value {
                JSXAttributeValue::StringLiteral(s) => {
                    let raw = slice(source, s.span);
                    raw[1..raw.len().saturating_sub(1).max(1)].to_string()
                }
                other => slice(source, other.span()).to_string(),
            });
            attributes.push((name, value));
        }
    }
    JsxFact {
        name: jsx_name(source, &opening.name),
        line,
        start: it.span.start,
        end: it.span.end,
        self_closing: it.closing_element.is_none(),
        attributes,
    }
}

fn jsx_name(source: &str, name: &JSXElementName) -> String {
    slice(source, name.span()).to_string()
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_program(&mut self, it: &Program<'a>) {
        let first = it
            .directives
            .first()
            .map(|d| d.span.start)
            .into_iter()
            .chain(it.body.first().map(|s| s.span().start))
            .min();
        // A file of no statement starts at its first token all the same: a JSON module, which
        // is no script (finding 5701), and one of comments alone, whose first token is its end.
        let first = first.unwrap_or_else(|| {
            u32::try_from(crate::eval::queries::first_token(self.source)).unwrap_or(u32::MAX)
        });
        self.facts.start_line = self.line(first);
        let bare = crate::reader::exports_what_it_declares(self.declaration_file, it);
        for statement in &it.body {
            self.top(statement);
            match statement {
                Statement::TSInterfaceDeclaration(i) => self.interface(i, i.span, bare),
                Statement::TSTypeAliasDeclaration(a) => self.alias(a, a.span, bare),
                Statement::ClassDeclaration(class) if bare => {
                    self.facts.exported_starts.push(class.span.start);
                }
                Statement::ExportDeclaration(export) => match &export.declaration {
                    Declaration::TSInterfaceDeclaration(i) => self.interface(i, export.span, true),
                    Declaration::TSTypeAliasDeclaration(a) => self.alias(a, export.span, true),
                    _ => {}
                },
                Statement::ExportDefaultDeclaration(export) => {
                    if let ExportDefaultDeclarationKind::TSInterfaceDeclaration(i) =
                        &export.declaration
                    {
                        self.interface(i, export.span, true);
                    }
                }
                Statement::ImportDeclaration(import) => {
                    let line = self.line(import.span.start);
                    let specifier = import.source.value.as_str().unwrap_or_default().to_string();
                    for item in import.specifiers.iter().flatten() {
                        match item {
                            ImportDeclarationSpecifier::ImportSpecifier(s) => {
                                let imported = match &s.imported {
                                    ModuleExportName::IdentifierName(n) => {
                                        n.name.as_str().to_string()
                                    }
                                    ModuleExportName::IdentifierReference(n) => {
                                        n.name.as_str().to_string()
                                    }
                                    ModuleExportName::StringLiteral(n) => {
                                        n.value.as_str().unwrap_or_default().to_string()
                                    }
                                };
                                if s.imported.span() != s.local.span {
                                    self.facts.aliased.push(Aliased {
                                        line,
                                        name: slice(self.source, s.imported.span()).to_string(),
                                        alias: s.local.name.as_str().to_string(),
                                    });
                                }
                                self.facts.imports.push(ImportLocal {
                                    local: s.local.name.as_str().to_string(),
                                    specifier: specifier.clone(),
                                    imported: Some(imported),
                                    namespace: false,
                                });
                            }
                            ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                                self.facts.imports.push(ImportLocal {
                                    local: s.local.name.as_str().to_string(),
                                    specifier: specifier.clone(),
                                    imported: None,
                                    namespace: false,
                                });
                            }
                            ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                                self.facts.imports.push(ImportLocal {
                                    local: s.local.name.as_str().to_string(),
                                    specifier: specifier.clone(),
                                    imported: None,
                                    namespace: true,
                                });
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        walk::walk_program(self, it);
    }
    fn visit_ts_interface_declaration(&mut self, it: &TSInterfaceDeclaration<'a>) {
        if !self.names.at_top(&it.id) {
            let clauses = it.extends.iter();
            let extends = clauses
                .map(|h| type_heritage(self.source, self.names, &h.type_name, h.span))
                .collect();
            self.inner(&it.id, extends, None);
        }
        walk::walk_ts_interface_declaration(self, it);
    }
    fn visit_ts_type_alias_declaration(&mut self, it: &TSTypeAliasDeclaration<'a>) {
        if !self.names.at_top(&it.id)
            && let Some(named) = self.named(&it.type_annotation)
        {
            self.inner(&it.id, Vec::new(), Some(named));
        }
        walk::walk_ts_type_alias_declaration(self, it);
    }
    fn visit_export_declaration(&mut self, it: &ExportDeclaration<'a>) {
        self.facts.exported_starts.push(it.declaration.span().start);
        if let Declaration::ClassDeclaration(class) = &it.declaration {
            self.facts.exported_starts.push(class.span.start);
        }
        walk::walk_export_declaration(self, it);
    }
    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        if let ExportDefaultDeclarationKind::ClassDeclaration(class) = &it.declaration {
            self.facts.exported_starts.push(class.span.start);
        }
        walk::walk_export_default_declaration(self, it);
    }
    fn visit_jsx_element(&mut self, it: &JSXElement<'a>) {
        if self.jsx {
            let fact = jsx_fact(self.source, it, self.line(it.span.start));
            self.facts.jsx.push(fact);
        }
        self.depth += 1;
        walk::walk_jsx_element(self, it);
        self.depth -= 1;
    }
}

pub(crate) fn collect(
    program: &Program,
    source: &str,
    names: &Namespaces,
    line_starts: &[u32],
    path: &str,
) -> RestFacts {
    let mut collector = Collector {
        source,
        names,
        line_starts,
        facts: RestFacts::default(),
        jsx: path.ends_with(".tsx") || path.ends_with(".jsx"),
        declaration_file: crate::project::is_declaration_file(path),
        depth: 0,
    };
    collector.visit_program(program);
    // `getInterfaces()` first, then `getTypeAliases()`.
    collector.facts.types.sort_by_key(|t| !t.interface);
    collector.facts
}

// ─── The name graph ──────────────────────────────────────────────────────────

/// A file the graph can stand in: one of the project's, or one read because a name led to it.
#[derive(Clone)]
pub enum At<'p> {
    In(&'p File),
    Out(Arc<Outside>),
}

pub struct Outside {
    pub path: String,
    pub facts: Facts,
}

impl At<'_> {
    pub fn facts(&self) -> &Facts {
        match self {
            At::In(file) => &file.facts,
            At::Out(outside) => &outside.facts,
        }
    }
    pub fn path(&self) -> &str {
        match self {
            At::In(file) => &file.path,
            At::Out(outside) => &outside.path,
        }
    }
}

pub struct World<'p> {
    pub project: &'p Project,
    index: HashMap<&'p str, usize>,
    resolver: crate::project::Resolver,
    outside: Mutex<HashMap<String, Option<Arc<Outside>>>>,
    none: crate::reader::Matchers,
    /// What a rule's globs are read against when its selector matches nothing: built when asked.
    ground: std::sync::OnceLock<crate::vacuity::Ground>,
    /// How often a name could not be followed, by why.
    pub lost: Mutex<HashMap<&'static str, u32>>,
    /// A condition searched code with its matchers during the judgement in progress: what an
    /// `expression()` matcher's first match attempt is (eess-ts warns on it).
    pub broad_asked: std::sync::atomic::AtomicBool,
    /// The compiler options of a project the host holds (`crate::held`), as its ts-morph project
    /// resolved them: what `tsconfig()` reads in place of a tsconfig file.
    pub held_options: Option<serde_json::Map<String, serde_json::Value>>,
    /// What the judgement in progress tested of the edges its dependency conditions read
    /// (`recordEdgeCoverage`), for the terminal to record in its run's session.
    pub coverage: Mutex<Vec<eess_kernel::session::EdgeCoverage>>,
    /// What eess-ts's own run throws judging the rule in progress, the first: the rule's answer in
    /// place of its findings (finding 5513).
    pub thrown: std::sync::OnceLock<Thrown>,
    /// The repository root found on the disk for a project root (`eval::context_of`), the last
    /// asked: one search per world (finding 5691).
    identity_root: Mutex<Option<(String, Option<String>)>>,
    /// What was asked of bases, with the answers ([`World::follow`], [`World::base_class`]).
    followed: followed::Followed,
    /// Why the rule in progress cannot be judged ([`World::ran_out`]).
    ran_out: std::sync::OnceLock<String>,
    /// The names that a path of the project begins with ([`World::begins_a_path`]).
    first_names: std::sync::OnceLock<HashSet<String>>,
}

/// An error eess-ts's own code throws where the rule is judged (a stock defect its users see as
/// "This rule file could not be evaluated"), or a rule the engine refuses by name: the host throws
/// it as eess-ts threw it, or as the `ArchConfigError` it names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thrown {
    /// The error's class: `TypeError`, or `ArchConfigError` for a refusal.
    pub name: &'static str,
    pub message: &'static str,
    /// What an `ArchConfigError` names as misconfigured (its `subject`); `None` for any other.
    pub subject: Option<&'static str>,
}

/// The class, the interfaces or the alias that a name turned out to be: a symbol of a file, whose
/// declarations of one name are one (a class and the interfaces it merges with).
pub struct Found<'p> {
    pub at: At<'p>,
    pub symbol: u32,
}

impl Found<'_> {
    /// The class it is, by its number in the file.
    pub fn class(&self) -> Option<usize> {
        let mut classes = self.at.facts().classes.iter();
        classes.position(|c| c.extra.symbol == Some(self.symbol))
    }
}

/// The edge that names `specifier` in a file: a declaration's or a `require()`'s, else another's.
fn edge_of<'f>(file: &'f File, specifier: &str) -> Option<&'f ModuleEdge> {
    let mut named = file.edges.iter().filter(|e| e.specifier == specifier);
    let declared = |e: &&ModuleEdge| matches!(e.kind, "import" | "reexport" | "require");
    named.clone().find(declared).or_else(|| named.next())
}

/// What a lock holds, once no one else can: a panic is caught inside a request, never while a
/// world's lock is held; were it poisoned, what it holds is still whole.
fn inner<T>(lock: Mutex<T>) -> T {
    lock.into_inner()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// What a world reads once of its project and of the disk around it: its resolver, the files it
/// read outside the project, its ground and the repository root it found. A later world over the
/// same read takes it over ([`World::keeping`]), where building it again was most of a token's
/// request asked of one element (finding 5691); what a judgement records (`lost`, `coverage`,
/// `thrown`, `broad_asked`) is each world's own.
pub struct WorldKept {
    resolver: crate::project::Resolver,
    outside: HashMap<String, Option<Arc<Outside>>>,
    ground: std::sync::OnceLock<crate::vacuity::Ground>,
    identity_root: Option<(String, Option<String>)>,
}

impl<'p> World<'p> {
    pub fn new(project: &'p Project) -> World<'p> {
        World::keeping(project, None)
    }
    /// A world of `project`, taking over what an earlier world of the same read kept (`kept`):
    /// the caller keeps it only while the read and the disk under it are what they were.
    pub fn keeping(project: &'p Project, kept: Option<WorldKept>) -> World<'p> {
        let kept = kept.unwrap_or_else(|| WorldKept {
            resolver: crate::judging::resolver(
                &project.custom_conditions,
                project.maps_paths.then_some(project.config_path.as_str()),
            ),
            outside: HashMap::new(),
            ground: std::sync::OnceLock::new(),
            identity_root: None,
        });
        World {
            project,
            index: project
                .files
                .iter()
                .enumerate()
                .map(|(i, f)| (f.path.as_str(), i))
                .collect(),
            resolver: kept.resolver,
            outside: Mutex::new(kept.outside),
            none: crate::reader::Matchers::none(),
            lost: Mutex::new(HashMap::new()),
            ground: kept.ground,
            broad_asked: std::sync::atomic::AtomicBool::new(false),
            held_options: None,
            coverage: Mutex::new(Vec::new()),
            thrown: std::sync::OnceLock::new(),
            identity_root: Mutex::new(kept.identity_root),
            followed: followed::Followed::default(),
            ran_out: std::sync::OnceLock::new(),
            first_names: std::sync::OnceLock::new(),
        }
    }
    /// What this world read once, for a later world of the same read ([`World::keeping`]).
    pub fn kept(self) -> WorldKept {
        WorldKept {
            resolver: self.resolver,
            outside: inner(self.outside),
            ground: self.ground,
            identity_root: inner(self.identity_root),
        }
    }
    /// The repository root of the project root `root`, `found` on the disk the first time this
    /// world is asked for it.
    pub(crate) fn identity_root_of(
        &self,
        root: &str,
        found: impl FnOnce() -> Option<String>,
    ) -> Option<String> {
        let mut held = self
            .identity_root
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match held.as_ref() {
            Some((asked, answer)) if asked == root => answer.clone(),
            _ => {
                let answer = found();
                *held = Some((root.to_string(), answer.clone()));
                answer
            }
        }
    }
    pub fn ground(&self) -> &crate::vacuity::Ground {
        self.ground
            .get_or_init(|| crate::vacuity::Ground::new(self.project))
    }
    /// This world, its disk walked with `budget` (`setDiskWalkBudgetForTests`): eess-ts's own
    /// tests set it, and a case recorded from one says so (`walkBudget`, finding 5775).
    pub fn with_walk_budget(self, budget: i64) -> World<'p> {
        let ground = crate::vacuity::Ground::new(self.project).with_walk_budget(budget);
        let _ = self.ground.set(ground);
        self
    }
    fn lose(&self, why: &'static str) {
        *self
            .lost
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry(why)
            .or_default() += 1;
    }
    pub fn at(&self, path: &str) -> Option<At<'p>> {
        if let Some(&i) = self.index.get(path) {
            return Some(At::In(&self.project.files[i]));
        }
        let mut outside = self
            .outside
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = outside.entry(path.to_string()).or_insert_with(|| {
            if !std::path::Path::new(path).is_file() {
                return None;
            }
            Some(Arc::new(Outside {
                path: path.to_string(),
                facts: crate::reader::read(path, &self.none),
            }))
        });
        entry.clone().map(At::Out)
    }
    /// The keys of the tsconfig's `paths`, and its `baseUrl`: as the host resolved them for a project it holds.
    fn names_by_options(&self) -> (Vec<String>, Option<String>) {
        let Some(options) = &self.held_options else {
            return crate::project::names_by_options(&self.resolver);
        };
        let keys = options.get("paths").and_then(|paths| paths.as_object());
        let base = options.get("baseUrl").and_then(|base| base.as_str());
        (
            keys.into_iter()
                .flat_map(|paths| paths.keys().cloned())
                .collect(),
            base.map(str::to_string),
        )
    }
    /// The keys of the tsconfig's `paths`.
    pub fn paths_keys(&self) -> Vec<String> {
        self.names_by_options().0
    }
    /// Whether a path in the project begins with a name that `first` holds for: that of a folder in a project's own folder or in
    /// the tsconfig's `baseUrl`, one that is read or one that is on the disk, or that of a key of the tsconfig's `paths`.
    pub(crate) fn begins_a_path(&self, first: &eess_kernel::path_universe::PathGlob) -> bool {
        let names = self
            .first_names
            .get_or_init(|| self.names_that_begin_a_path());
        let mut names = names.iter();
        names.any(|name| first.target(None, [name.as_str()]).is_some())
    }
    fn names_that_begin_a_path(&self) -> HashSet<String> {
        let folder = |path: &str| path.split_once('/').map(|(first, _)| first.to_string());
        let (keys, base) = self.names_by_options();
        let of_keys = keys.iter().map(|key| folder(key).unwrap_or(key.clone()));
        let mut names: HashSet<String> = of_keys.collect();
        let on_disk = self.project.held.as_ref().is_none_or(|held| held.on_disk());
        for root in self.project.roots.iter().chain(&base) {
            let files = self.project.files.iter();
            names.extend(files.filter_map(|file| folder(crate::eval::under(root, &file.path)?)));
            let there = on_disk.then(|| std::fs::read_dir(root).ok()).flatten();
            let folders = there.into_iter().flatten().flatten();
            let folders = folders.filter(|entry| entry.path().is_dir());
            names.extend(folders.map(|entry| entry.file_name().to_string_lossy().into_owned()));
        }
        names
    }
    /// `folder` as an import names it from the tsconfig's `baseUrl`, where that leads to a file.
    pub fn from_base(&self, folder: &str) -> Option<String> {
        let base = self.names_by_options().1?;
        let name = crate::eval::under(&base, folder)?;
        let from = self.project.files.first()?;
        let leads = match &self.project.held {
            None => self.target(&At::In(from), name).is_some(),
            // Its resolver has no `baseUrl` without `paths`: the folder is asked by its own path.
            Some(held) => {
                let resolver = held.resolver(self.project);
                held.resolve(&resolver, &from.path, folder).is_some()
            }
        };
        leads.then(|| name.to_string())
    }
    pub fn target(&self, from: &At<'p>, specifier: &str) -> Option<At<'p>> {
        let resolved = match from {
            // A name comes by an import or re-export declaration, or a `require()`: by its edge, before an
            // `import()` call's of the same specifier, whose mode may find another file (finding
            // 5747).
            At::In(file) => match edge_of(file, specifier) {
                Some(edge) => edge.resolved_path.clone(),
                None => crate::judging::resolve(
                    &self.resolver,
                    &file.path,
                    specifier,
                    &self.project.takes_js,
                    &|to| self.index.contains_key(to),
                ),
            },
            At::Out(outside) => crate::judging::resolve(
                &self.resolver,
                &outside.path,
                specifier,
                &self.project.takes_js,
                &|to| self.index.contains_key(to),
            ),
        }?;
        self.at(&resolved)
    }
    /// The class an `extends` clause names, read without the checker.
    fn clause_class(&self, at: &At<'p>, class: usize) -> Option<(At<'p>, usize)> {
        let key = (at.address(), class);
        self.once(&self.followed.clauses, key, || self.clause_read(at, class))
    }
    fn clause_read(&self, at: &At<'p>, class: usize) -> Option<(At<'p>, usize)> {
        let clause = at.facts().classes[class].extra.extends.as_ref()?;
        if clause.root.is_some() {
            return match self.follow(at, clause, Meaning::Value) {
                Some(found) => found.class().map(|class| (found.at.clone(), class)),
                None => None,
            };
        }
        // A mixin call: the checker's base is an intersection of what the call makes and what it
        // was handed, and `getBaseClass()` answers when exactly one class declaration is in it.
        // Read here as: exactly one of the names handed to the call is a class.
        let mut found: Vec<(At<'p>, usize)> = Vec::new();
        for name in &clause.mixin {
            let base = self.follow(at, name, Meaning::Value);
            found.extend(base.and_then(|base| Some((base.at.clone(), base.class()?))));
        }
        if found.len() == 1 { found.pop() } else { None }
    }
    /// `getBaseClass()`. A class whose `extends` chain comes back to itself has none (the checker
    /// breaks a circular base); a class with no clause has the one class an interface of its own
    /// name extends (declaration merging).
    pub fn base_class(&self, at: &At<'p>, class: usize) -> Option<(At<'p>, usize)> {
        let key = (at.address(), class);
        self.once(&self.followed.bases, key, || self.base_read(at, class))
    }
    fn base_read(&self, at: &At<'p>, class: usize) -> Option<(At<'p>, usize)> {
        let facts = at.facts();
        if facts.classes[class].extra.extends.is_none() {
            let symbol = facts.classes[class].extra.symbol?;
            let mut found: Vec<(At<'p>, usize)> = Vec::new();
            for clause in facts.rest.declared(symbol).flat_map(|t| &t.extends) {
                let base = self.follow(at, clause, Meaning::Type);
                found.extend(base.and_then(|base| Some((base.at.clone(), base.class()?))));
            }
            return if found.len() == 1 { found.pop() } else { None };
        }
        let next = self.clause_class(at, class)?;
        let mut cursor = next.clone();
        let mut seen = HashSet::new();
        while seen.insert((cursor.0.address(), cursor.1)) {
            if cursor.0.path() == at.path() && cursor.1 == class {
                return None;
            }
            match self.clause_class(&cursor.0, cursor.1) {
                Some(step) => cursor = step,
                None => break,
            }
        }
        Some(next)
    }
    /// `extendsByName`: the name is the base as written, or as resolved, at any depth.
    pub fn extends(&self, at: &At<'p>, class: usize, name: &str) -> bool {
        let (mut at, mut class) = (at.clone(), class);
        let mut met = HashSet::new();
        while met.insert((at.address(), class)) {
            let base = self.base_class(&at, class);
            if let Some(clause) = &at.facts().classes[class].extra.extends {
                if clause.text == name {
                    return true;
                }
                if base.as_ref().is_some_and(|(base_at, base)| {
                    base_at.facts().classes[*base].name.as_deref() == Some(name)
                }) {
                    return true;
                }
            }
            match base {
                Some((base_at, base)) => {
                    at = base_at;
                    class = base;
                }
                None => return false,
            }
        }
        false
    }
    fn clauses_reach(
        &self,
        at: &At<'p>,
        clauses: &[Heritage],
        name: &str,
        seen: &mut HashSet<(usize, u32)>,
    ) -> bool {
        for clause in clauses {
            if clause.text == name {
                return true;
            }
            let found = match self.unaliased(at, clause) {
                Ok(found) => found,
                Err(unfollowed) if unfollowed == name => return true,
                Err(_) => continue,
            };
            let facts = found.at.facts();
            if found
                .class()
                .is_some_and(|class| facts.classes[class].name.as_deref() == Some(name))
            {
                return true;
            }
            let interfaces = || facts.rest.declared(found.symbol).filter(|t| t.interface);
            if interfaces().any(|t| t.name == name) {
                return true;
            }
            let parents: Vec<Heritage> = interfaces().flat_map(|t| &t.extends).cloned().collect();
            if seen.insert((found.at.address(), found.symbol))
                && self.clauses_reach(&found.at, &parents, name, seen)
            {
                return true;
            }
        }
        false
    }
    /// `implementsByName`.
    pub fn implements(&self, at: &At<'p>, class: usize, name: &str) -> bool {
        let mut seen = HashSet::new();
        let (mut at, mut class) = (at.clone(), class);
        let mut met = HashSet::new();
        while met.insert((at.address(), class)) {
            let clauses = at.facts().classes[class].extra.implements.clone();
            if self.clauses_reach(&at, &clauses, name, &mut seen) {
                return true;
            }
            match self.base_class(&at, class) {
                Some((base_at, base)) => {
                    at = base_at;
                    class = base;
                }
                None => return false,
            }
        }
        false
    }
    /// The names a file exports: the keys of `getExportedDeclarations()`.
    pub fn export_names(&self, at: &At<'p>, seen: &mut HashSet<String>, out: &mut Vec<String>) {
        self.exports_of(at, seen, out, false);
    }
    /// [`World::export_names`]; `forwarded`: the module is read through an `export *`, which
    /// the checker resolves to the module merged with its augmentations.
    fn exports_of(
        &self,
        at: &At<'p>,
        seen: &mut HashSet<String>,
        out: &mut Vec<String>,
        forwarded: bool,
    ) {
        if !seen.insert(at.path().to_string()) {
            return;
        }
        for export in &at.facts().exports {
            if export.name == "*" {
                if let Some(target) = export.from.as_deref().and_then(|s| self.target(at, s)) {
                    let mut names = Vec::new();
                    self.exports_of(&target, seen, &mut names, true);
                    for name in names {
                        if name != "default" && !out.contains(&name) {
                            out.push(name);
                        }
                    }
                }
            } else if !out.contains(&export.name) {
                out.push(export.name.clone());
            }
        }
        for (name, _) in at.facts().names_without_export(!forwarded) {
            if !out.iter().any(|n| n == name) {
                out.push(name.to_string());
            }
        }
        if !forwarded {
            return;
        }
        // What a module of the project augments this one with (`declare module "./x" { … }`):
        // the checker merges it into the module an `export *` resolves to, after its own names
        // (the module's own symbol, which `getExportedDeclarations()` reads of it, holds none).
        for file in &self.project.files {
            for (specifier, names) in &file.facts.augments {
                if crate::judging::resolve(
                    &self.resolver,
                    &file.path,
                    specifier,
                    &self.project.takes_js,
                    &|to| self.index.contains_key(to),
                )
                .as_deref()
                    == Some(at.path())
                {
                    for name in names {
                        if !out.contains(name) {
                            out.push(name.clone());
                        }
                    }
                }
            }
        }
    }
}
