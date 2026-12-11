//! What `functions()` selects in one file — eess-ts's `collectFunctions` — and, for each function,
//! the plain facts a function rule reads. What a body matcher finds is recorded once per file, as
//! spans; a function's own matches are those that lie in its body and in what its parameters run.
use std::collections::HashSet;

use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};
use serde::Serialize;

use crate::jsre::JsRegex;
use crate::words::{Lowered, Words};

/// eess-ts's `STUB_PATTERNS`, as its source text.
pub const STUB_SOURCE: &str = include_str!("stub_patterns.txt");

/// A string compared exactly (or looked for, where the matcher says so), or a JavaScript pattern
/// and the words every text it matches holds.
pub enum TextPat {
    Exact(String),
    Regex(JsRegex, Words),
}

impl TextPat {
    fn is(&self, text: &str) -> bool {
        match self {
            TextPat::Exact(wanted) => wanted == text,
            TextPat::Regex(regex, _) => regex.is_match(text),
        }
    }
    pub(crate) fn within(&self, text: &str) -> bool {
        match self {
            TextPat::Exact(wanted) => text.contains(wanted.as_str()),
            TextPat::Regex(regex, _) => regex.is_match(text),
        }
    }
    /// Whether the file's source lacks a word every text the pattern matches holds: then no node's
    /// text there matches (finding 4722).
    pub(crate) fn absent_from(&self, source: &str, lower: &Lowered) -> bool {
        match self {
            TextPat::Exact(wanted) => !Words::of_text(wanted).all_in(source, lower),
            TextPat::Regex(_, words) => !words.all_in(source, lower),
        }
    }
}

impl FnMatcher {
    /// Whether the matcher may match something in a file whose text is `source`: `false` only for
    /// a matcher of a node's own text (a callee, an access, a `new`, a JSX tag, an `expression()`)
    /// whose pattern needs a word the text lacks.
    pub(crate) fn may_match_in(&self, source: &str, lower: &Lowered) -> bool {
        match self {
            FnMatcher::Call(pattern)
            | FnMatcher::Access(pattern)
            | FnMatcher::New(pattern)
            | FnMatcher::JsxElement(pattern)
            | FnMatcher::Expression(pattern, _) => !pattern.absent_from(source, lower),
            _ => true,
        }
    }
}

pub enum PropValue {
    Bool(bool),
    Num(f64),
    Str(String),
    Regex(JsRegex),
}

/// How the search for an `expression()` pattern's innermost matches may skip spans. A pattern
/// with no anchor and no lookaround reads only its match, so a match inside a span is a match in
/// every span around it, and a span that does not match holds none. A pattern that has them is
/// first asked without them: what that looser pattern does not match, the pattern does not either.
pub enum Prune {
    Never,
    Own,
    Looser(JsRegex),
}

/// A body matcher of eess-ts, as data.
pub enum FnMatcher {
    Call(TextPat),
    Access(TextPat),
    New(TextPat),
    Expression(TextPat, Prune),
    Property(TextPat, Option<PropValue>),
    Comment(TextPat),
    JsxElement(TextPat),
    JsxText,
    TypeAssertion { allow_const: bool },
    NonNull,
}

#[derive(Serialize, Clone, Default)]
pub struct ParamFact {
    pub name: String,
    /// Where TypeScript's parameter node is (its first decorator or modifier to its end), by
    /// which the host's checker types it (finding 5983).
    #[serde(skip)]
    pub span: (u32, u32),
    pub rest: bool,
    /// `?`, a rest parameter, or a default: ts-morph's `isOptional()`.
    pub optional: bool,
    pub defaulted: bool,
}

pub const FUNCTION: u8 = 0;
pub const METHOD: u8 = 1;
pub const CONSTRUCTOR: u8 = 2;
pub const GETTER: u8 = 3;
pub const SETTER: u8 = 4;
pub const PROPERTY: u8 = 5;

#[derive(Serialize, Clone, Default)]
pub struct FunctionFact {
    pub name: Option<String>,
    /// The span of the node a finding anchors at (`ArchFunction.getNode()`).
    pub start: u32,
    pub end: u32,
    pub line: u32,
    pub end_line: u32,
    pub kind: u8,
    /// A class member: left out by `includeMethods: false`.
    pub member: bool,
    /// A function value in an object literal: collected only with `includeObjectLiteralFunctions`.
    pub objlit: bool,
    pub exported: bool,
    pub is_async: bool,
    /// 0 public, 1 protected, 2 private.
    pub scope: u8,
    pub params: Vec<ParamFact>,
    /// The written return type, if there is one.
    pub return_type: Option<String>,
    pub body: Option<(u32, u32)>,
    pub block: bool,
    pub empty: bool,
    /// What the parameters run: defaults, and a destructured parameter's defaults and computed keys.
    pub code: Vec<(u32, u32)>,
    /// Per comment matcher, the comments in the function or directly on it: line, start, end.
    pub comments: Vec<Vec<(u32, u32, u32)>>,
    /// The span of the node a comment search starts from (`triviaRoot(fn.getNode())`: the
    /// declaration, or the variable statement that holds the function).
    #[serde(skip)]
    pub trivia_root: (u32, u32),
}

/// One node a matcher matched.
#[derive(Serialize, Clone)]
pub struct Hit {
    pub matcher: u32,
    /// Where the node's kind comes among the kinds the matcher searches.
    pub rank: u8,
    pub start: u32,
    pub end: u32,
    pub line: u32,
    /// Where the match comes among a function's matches: by position, an enclosing node before
    /// what it encloses, except where the compiler's tree visits a node out of position.
    pub order: (u32, u32, u8),
}

pub(crate) fn unwrapped<'e, 'a>(expression: &'e Expression<'a>) -> &'e Expression<'a> {
    match expression {
        Expression::ParenthesizedExpression(e) => unwrapped(&e.expression),
        Expression::TSAsExpression(e) => unwrapped(&e.expression),
        Expression::TSSatisfiesExpression(e) => unwrapped(&e.expression),
        Expression::TSNonNullExpression(e) => unwrapped(&e.expression),
        Expression::TSTypeAssertion(e) => unwrapped(&e.expression),
        other => other,
    }
}

fn empty_body(body: Option<&FunctionBody>) -> bool {
    body.is_some_and(|b| b.statements.is_empty() && b.directives.is_empty())
}

pub(crate) fn plain_key(key: &PropertyKey) -> bool {
    matches!(
        key,
        PropertyKey::StaticIdentifier(_)
            | PropertyKey::PrivateIdentifier(_)
            | PropertyKey::StaticStringLiteral(_)
            | PropertyKey::StaticNumericLiteral(_)
            | PropertyKey::StaticBigIntLiteral(_)
    )
}

fn pair(span: Span) -> (u32, u32) {
    (span.start, span.end)
}

/// The parts of a callable every kind of function shares.
struct Callable<'e, 'a> {
    is_async: bool,
    this_param: Option<Span>,
    params: &'e FormalParameters<'a>,
    return_type: Option<&'e TSTypeAnnotation<'a>>,
    body: Option<Span>,
    block: bool,
    empty: bool,
}

fn of_function<'e, 'a>(f: &'e Function<'a>) -> Callable<'e, 'a> {
    Callable {
        is_async: f.r#async,
        this_param: f.this_param.as_ref().map(|t| t.span),
        params: &f.params,
        return_type: f.return_type.as_deref(),
        body: f.body.as_ref().map(|b| b.span),
        block: f.body.is_some(),
        empty: empty_body(f.body.as_deref()),
    }
}

fn of_arrow<'e, 'a>(arrow: &'e ArrowFunctionExpression<'a>) -> Callable<'e, 'a> {
    // A concise body is the expression itself; a block may be empty.
    let (body, block, empty) = match &arrow.body {
        ArrowFunctionBody::FunctionBody(body) => (body.span, true, empty_body(Some(body))),
        concise => (concise.span(), false, false),
    };
    Callable {
        is_async: arrow.r#async,
        this_param: None,
        params: &arrow.params,
        return_type: arrow.return_type.as_deref(),
        body: Some(body),
        block,
        empty,
    }
}

fn of_value<'e, 'a>(value: &'e Expression<'a>) -> Option<Callable<'e, 'a>> {
    match unwrapped(value) {
        Expression::ArrowFunctionExpression(arrow) => Some(of_arrow(arrow)),
        Expression::FunctionExpression(f) => Some(of_function(f)),
        _ => None,
    }
}

fn pattern_code(pattern: &BindingPattern, out: &mut Vec<(u32, u32)>) {
    let element = |value: &BindingPattern, out: &mut Vec<(u32, u32)>| match value {
        BindingPattern::AssignmentPattern(assignment) => {
            out.push(pair(assignment.right.span()));
            pattern_code(&assignment.left, out);
        }
        other => pattern_code(other, out),
    };
    match pattern {
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                if !plain_key(&property.key) {
                    out.push(pair(property.key.span()));
                }
                element(&property.value, out);
            }
            if let Some(rest) = &object.rest {
                pattern_code(&rest.argument, out);
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for item in array.elements.iter().flatten() {
                element(item, out);
            }
            if let Some(rest) = &array.rest {
                pattern_code(&rest.argument, out);
            }
        }
        BindingPattern::AssignmentPattern(assignment) => {
            out.push(pair(assignment.right.span()));
            pattern_code(&assignment.left, out);
        }
        BindingPattern::BindingIdentifier(_) => {}
    }
}

struct Member {
    name: Option<String>,
    start: u32,
    end: u32,
    root: Span,
    kind: u8,
    member: bool,
    objlit: bool,
    exported: bool,
    scope: u8,
    /// A constructor that is empty on purpose is not an empty body.
    purposeful: bool,
    /// An accessor or a constructor is never async, whatever its function says.
    never_async: bool,
}

struct Collector<'s> {
    source: &'s str,
    line_starts: &'s [u32],
    comments: &'s [Comment],
    declaration_file: bool,
    /// The comment matchers, in the order their lines are kept per function.
    comment_matchers: Vec<&'s TextPat>,
    /// Top-level names the file exports by a separate `export { a }` or `export default a`.
    exported_names: HashSet<String>,
    out: Vec<FunctionFact>,
}

enum Item<'e, 'a> {
    Function(&'e Function<'a>, u32, bool),
    Variables(&'e VariableDeclaration<'a>, Span, bool),
    Class(&'e Class<'a>, bool),
}

fn access(accessibility: Option<TSAccessibility>) -> u8 {
    match accessibility {
        Some(TSAccessibility::Protected) => 1,
        Some(TSAccessibility::Private) => 2,
        _ => 0,
    }
}

impl<'s> Collector<'s> {
    fn line(&self, offset: u32) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }
    fn text(&self, span: Span) -> &'s str {
        &self.source[span.start as usize..span.end as usize]
    }
    fn key(&self, key: &PropertyKey) -> String {
        let text = self.text(key.span());
        if plain_key(key) {
            text.to_string()
        } else {
            format!("[{text}]")
        }
    }
    /// The comments a function owns that a matcher matches: those inside the root, those leading
    /// it, and one trailing it on its last line.
    fn comment_lines(&self, root: Span, pattern: &TextPat) -> Vec<(u32, u32, u32)> {
        let mut found: Vec<(u32, u32)> = Vec::new();
        for comment in self.comments {
            let span = comment.span;
            let inside = span.start >= root.start && span.end <= root.end;
            let line_start = self.line_starts[self.line(span.start) as usize - 1] as usize;
            let after_code = !self.source[line_start..span.start as usize]
                .trim()
                .is_empty();
            let leading =
                comment.attached_to == root.start && span.end <= root.start && !after_code;
            let trailing = span.start >= root.end
                && self.line(span.start) == self.line(root.end.saturating_sub(1))
                && self.source[root.end as usize..span.start as usize]
                    .trim()
                    .is_empty();
            if !(inside || leading || trailing) {
                continue;
            }
            if pattern.within(self.text(span)) {
                found.push((span.start, span.end));
            }
        }
        found.sort_unstable();
        found.dedup();
        found
            .into_iter()
            .map(|(start, end)| (self.line(start), start, end))
            .collect()
    }
    fn add(&mut self, member: Member, callable: Option<Callable>) {
        let mut fact = FunctionFact {
            name: member.name,
            start: member.start,
            end: member.end,
            line: self.line(member.start),
            end_line: self.line(member.end.saturating_sub(1).max(member.start)),
            kind: member.kind,
            member: member.member,
            objlit: member.objlit,
            exported: member.exported,
            scope: member.scope,
            ..FunctionFact::default()
        };
        if let Some(callable) = callable {
            fact.is_async = callable.is_async && !member.never_async;
            if let Some(this) = callable.this_param {
                fact.params.push(ParamFact {
                    name: "this".to_string(),
                    span: pair(this),
                    ..ParamFact::default()
                });
            }
            for parameter in &callable.params.items {
                let defaulted = parameter.initializer.is_some();
                fact.params.push(ParamFact {
                    name: self.text(parameter.pattern.span()).to_string(),
                    span: crate::class_params::parameter_span(parameter),
                    rest: false,
                    optional: parameter.optional || defaulted,
                    defaulted,
                });
                if let Some(initializer) = &parameter.initializer {
                    fact.code.push(pair(initializer.span()));
                }
                pattern_code(&parameter.pattern, &mut fact.code);
            }
            if let Some(rest) = &callable.params.rest {
                fact.params.push(ParamFact {
                    name: self.text(rest.rest.argument.span()).to_string(),
                    span: crate::class_params::rest_span(rest),
                    rest: true,
                    optional: true,
                    defaulted: false,
                });
                pattern_code(&rest.rest.argument, &mut fact.code);
            }
            fact.return_type = callable
                .return_type
                .map(|t| self.text(t.type_annotation.span()).to_string());
            fact.body = callable.body.map(pair);
            fact.block = callable.block;
            fact.empty = callable.empty && !member.purposeful;
        }
        fact.trivia_root = pair(member.root);
        fact.comments = self
            .comment_matchers
            .iter()
            .map(|pattern| self.comment_lines(member.root, pattern))
            .collect();
        self.out.push(fact);
    }
    fn qualified(prefix: Option<&str>, name: Option<String>) -> Option<String> {
        match (prefix, name) {
            (Some(prefix), Some(name)) => Some(format!("{prefix}.{name}")),
            (_, name) => name,
        }
    }
    fn class(
        &mut self,
        class: &Class,
        binding: Option<&str>,
        exported: bool,
        prefix: Option<&str>,
        ambient: bool,
    ) {
        let owner = class
            .id
            .as_ref()
            .map(|id| id.name.as_str().to_string())
            .or_else(|| binding.map(str::to_string))
            .unwrap_or_else(|| "<anonymous>".to_string());
        let ambient = ambient || class.declare;
        let start_of = |decorators: &[Decorator], span: Span| {
            decorators
                .iter()
                .map(|d| d.span.start)
                .min()
                .map_or(span.start, |d| d.min(span.start))
        };
        let named =
            |_me: &Self, name: String| Self::qualified(prefix, Some(format!("{owner}.{name}")));
        // Methods first, then constructors, getters, setters, and properties that hold a function.
        for pass in [
            MethodDefinitionKind::Method,
            MethodDefinitionKind::Constructor,
            MethodDefinitionKind::Get,
            MethodDefinitionKind::Set,
        ] {
            for element in &class.body.body {
                let ClassElement::MethodDefinition(m) = element else {
                    continue;
                };
                if m.kind != pass {
                    continue;
                }
                let start = start_of(&m.decorators, m.span);
                let root = Span::new(start, m.span.end);
                let key = self.key(&m.key);
                let has_body = m.value.body.is_some();
                let callable = of_function(&m.value);
                let base = Member {
                    name: None,
                    start,
                    end: m.span.end,
                    root,
                    kind: METHOD,
                    member: true,
                    objlit: false,
                    exported,
                    scope: access(m.accessibility),
                    purposeful: false,
                    never_async: false,
                };
                match pass {
                    MethodDefinitionKind::Method => {
                        let is_abstract =
                            m.r#type == MethodDefinitionType::TSAbstractMethodDefinition;
                        if has_body || ambient || is_abstract {
                            self.add(
                                Member {
                                    name: named(self, key),
                                    ..base
                                },
                                Some(callable),
                            );
                        }
                    }
                    MethodDefinitionKind::Constructor => {
                        if !has_body {
                            continue;
                        }
                        // A constructor that only declares its parameters as properties, or that
                        // exists to be private, is empty on purpose.
                        let parameters = &m.value.params.items;
                        let purposeful = if parameters.is_empty() && m.value.params.rest.is_none() {
                            matches!(
                                m.accessibility,
                                Some(TSAccessibility::Private | TSAccessibility::Protected)
                            )
                        } else {
                            m.value.params.rest.is_none()
                                && parameters.iter().all(|p| {
                                    p.accessibility.is_some() || p.readonly || p.r#override
                                })
                        };
                        self.add(
                            Member {
                                name: named(self, "constructor".to_string()),
                                kind: CONSTRUCTOR,
                                purposeful,
                                never_async: true,
                                ..base
                            },
                            Some(callable),
                        );
                    }
                    MethodDefinitionKind::Get => {
                        self.add(
                            Member {
                                name: named(self, format!("get {key}")),
                                kind: GETTER,
                                never_async: true,
                                ..base
                            },
                            Some(callable),
                        );
                    }
                    MethodDefinitionKind::Set => {
                        self.add(
                            Member {
                                name: named(self, format!("set {key}")),
                                kind: SETTER,
                                never_async: true,
                                ..base
                            },
                            Some(callable),
                        );
                    }
                }
            }
        }
        for element in &class.body.body {
            let (key, value, decorators, span, accessibility) = match element {
                ClassElement::PropertyDefinition(p) => (
                    &p.key,
                    p.value.as_ref(),
                    &p.decorators,
                    p.span,
                    p.accessibility,
                ),
                ClassElement::AccessorProperty(p) => (
                    &p.key,
                    p.value.as_ref(),
                    &p.decorators,
                    p.span,
                    p.accessibility,
                ),
                _ => continue,
            };
            let Some(callable) = value.and_then(of_value) else {
                continue;
            };
            let start = start_of(decorators, span);
            let name = named(self, self.key(key));
            self.add(
                Member {
                    name,
                    start,
                    end: span.end,
                    root: Span::new(start, span.end),
                    kind: PROPERTY,
                    member: true,
                    objlit: false,
                    exported,
                    scope: access(accessibility),
                    purposeful: false,
                    never_async: false,
                },
                Some(callable),
            );
        }
    }
    /// eess-ts's `collectFromScope`: a file's own statements, or a namespace's.
    fn scope(&mut self, statements: &[Statement], prefix: Option<&str>, ambient: bool, top: bool) {
        let mut items: Vec<Item> = Vec::new();
        for statement in statements {
            match statement {
                Statement::FunctionDeclaration(f) => {
                    items.push(Item::Function(f, f.span.start, false))
                }
                Statement::VariableDeclaration(v) => items.push(Item::Variables(v, v.span, false)),
                Statement::ClassDeclaration(c) => items.push(Item::Class(c, false)),
                Statement::ExportDeclaration(e) => match &e.declaration {
                    Declaration::FunctionDeclaration(f) => {
                        items.push(Item::Function(f, e.span.start, true))
                    }
                    Declaration::VariableDeclaration(v) => {
                        items.push(Item::Variables(v, e.span, true))
                    }
                    Declaration::ClassDeclaration(c) => items.push(Item::Class(c, true)),
                    _ => {}
                },
                Statement::ExportDefaultDeclaration(e) => match &e.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        items.push(Item::Function(f, e.span.start, true))
                    }
                    ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                        items.push(Item::Class(c, true))
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        let listed = |me: &Self, name: Option<&str>| {
            top && name.is_some_and(|n| me.exported_names.contains(n))
        };
        for item in &items {
            let Item::Function(f, start, keyword) = item else {
                continue;
            };
            // An overload signature is not a function of its own; a declared one is.
            if f.body.is_none() && !(ambient || f.declare) {
                continue;
            }
            let name = f.id.as_ref().map(|id| id.name.as_str().to_string());
            let exported = *keyword || listed(self, name.as_deref());
            self.add(
                Member {
                    name: Self::qualified(prefix, name),
                    start: *start,
                    end: f.span.end,
                    root: Span::new(*start, f.span.end),
                    kind: FUNCTION,
                    member: false,
                    objlit: false,
                    exported,
                    scope: 0,
                    purposeful: false,
                    never_async: false,
                },
                Some(of_function(f)),
            );
        }
        for item in &items {
            let Item::Variables(v, statement, keyword) = item else {
                continue;
            };
            for declarator in &v.declarations {
                let Some(callable) = declarator.init.as_ref().and_then(of_value) else {
                    continue;
                };
                let name = self.text(declarator.id.span()).to_string();
                self.add(
                    Member {
                        name: Self::qualified(prefix, Some(name)),
                        start: declarator.span.start,
                        end: declarator.span.end,
                        root: *statement,
                        kind: FUNCTION,
                        member: false,
                        objlit: false,
                        exported: *keyword,
                        scope: 0,
                        purposeful: false,
                        never_async: false,
                    },
                    Some(callable),
                );
            }
        }
        for item in &items {
            let Item::Class(class, keyword) = item else {
                continue;
            };
            let name = class.id.as_ref().map(|id| id.name.as_str());
            let exported = *keyword || listed(self, name);
            self.class(class, None, exported, prefix, ambient);
        }
        for item in &items {
            let Item::Variables(v, _, _) = item else {
                continue;
            };
            for declarator in &v.declarations {
                if let Some(Expression::ClassExpression(class)) =
                    declarator.init.as_ref().map(unwrapped)
                {
                    // The binding names the class only where it holds the class directly.
                    let direct = matches!(declarator.init, Some(Expression::ClassExpression(_)));
                    let binding = direct.then(|| self.text(declarator.id.span()));
                    self.class(class, binding, false, prefix, ambient);
                }
            }
        }
    }
    /// Every namespace body that holds code, innermost ones included, outermost first.
    fn namespaces(&mut self, statements: &[Statement], path: &mut Vec<String>, ambient: bool) {
        for statement in statements {
            let declaration = match statement {
                Statement::ExportDeclaration(e) => Some(&e.declaration),
                _ => None,
            };
            let namespace = match (statement, declaration) {
                (Statement::TSNamespaceDeclaration(n), _) => Some(&**n),
                (_, Some(Declaration::TSNamespaceDeclaration(n))) => Some(&**n),
                _ => None,
            };
            if let Some(namespace) = namespace {
                self.namespace(namespace, path, ambient);
                continue;
            }
            // `declare module 'x' {}` and `declare global {}` describe; a namespace inside one
            // that does not say `declare` itself is still read, as eess-ts reads it.
            let (name, block) = match (statement, declaration) {
                (Statement::TSExternalModuleDeclaration(m), _) => {
                    (self.text(m.id.span).to_string(), m.body.as_deref())
                }
                (_, Some(Declaration::TSExternalModuleDeclaration(m))) => {
                    (self.text(m.id.span).to_string(), m.body.as_deref())
                }
                (Statement::TSGlobalDeclaration(g), _) => ("global".to_string(), Some(&g.body)),
                (_, Some(Declaration::TSGlobalDeclaration(g))) => {
                    ("global".to_string(), Some(&g.body))
                }
                _ => continue,
            };
            if let Some(block) = block {
                path.push(name);
                self.namespaces(&block.body, path, true);
                path.pop();
            }
        }
    }
    fn namespace(
        &mut self,
        namespace: &TSNamespaceDeclaration,
        path: &mut Vec<String>,
        ambient: bool,
    ) {
        // `namespace A.B.C {}` is three declarations to the compiler, one inside the other, and
        // ts-morph names each by what is left of the dotted name and gives each the innermost
        // body. So eess-ts reads that body once per declaration, under `A.B.C`, `A.B.C.B.C` and
        // `A.B.C.B.C.C`; only the outermost can say `declare`.
        let mut names = vec![namespace.id.name.as_str().to_string()];
        let mut innermost = namespace;
        while let TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) = &innermost.body {
            names.push(inner.id.name.as_str().to_string());
            innermost = inner;
        }
        let TSNamespaceDeclarationBody::TSModuleBlock(block) = &innermost.body else {
            return;
        };
        let ambient = ambient || namespace.declare;
        let before = path.len();
        for index in 0..names.len() {
            path.push(names[index..].join("."));
            if index > 0 || !namespace.declare {
                let prefix = path.join(".");
                self.scope(&block.body, Some(&prefix), ambient, false);
            }
        }
        self.namespaces(&block.body, path, ambient);
        path.truncate(before);
    }
}

/// The function values in object literals, eess-ts's `collectObjectLiteralFunctions` from each
/// literal that is not itself inside one.
struct Literals<'c, 's> {
    collector: &'c mut Collector<'s>,
    depth: u32,
    /// The object literal a variable or a class property holds directly, and that binding's name.
    owner: Option<(Span, String)>,
    /// Reading a call's argument for its callbacks: accessors are left out, and each function is
    /// noted with whether a value wrapper (`as`, parentheses …) stands between it and the argument.
    callbacks: Option<Vec<bool>>,
    wrapped: u32,
}

pub(crate) fn key_path_name(path: &[String]) -> String {
    if path.is_empty() {
        return "<anonymous>".to_string();
    }
    let identifier = |key: &str| {
        let mut chars = key.chars();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
    };
    let mut out = String::new();
    for (index, key) in path.iter().enumerate() {
        if index == 0 {
            out.push_str(key);
        } else if identifier(key) {
            out.push('.');
            out.push_str(key);
        } else {
            out.push('[');
            out.push_str(&serde_json::to_string(key).unwrap_or_default());
            out.push(']');
        }
    }
    out
}

impl Literals<'_, '_> {
    fn literal(&mut self, object: &ObjectExpression, path: &mut Vec<String>, depth: u32) {
        if depth >= 3 {
            return;
        }
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(p) = property else {
                continue;
            };
            let key_of = |me: &Self| match &p.key {
                PropertyKey::StaticStringLiteral(s) => {
                    s.value.as_str().unwrap_or_default().to_string()
                }
                key if plain_key(key) => me.collector.text(key.span()).to_string(),
                _ => "<computed>".to_string(),
            };
            let base = |name: String, span: Span, kind: u8, never_async: bool| Member {
                name: Some(name),
                start: span.start,
                end: span.end,
                root: span,
                kind,
                member: false,
                objlit: true,
                exported: false,
                scope: 0,
                purposeful: false,
                never_async,
            };
            if p.method || p.kind != PropertyKind::Init {
                if self.callbacks.is_some() && p.kind != PropertyKind::Init {
                    continue;
                }
                let Expression::FunctionExpression(f) = &p.value else {
                    continue;
                };
                let (key, kind) = match p.kind {
                    PropertyKind::Get => (format!("get {}", self.collector.key(&p.key)), GETTER),
                    PropertyKind::Set => (format!("set {}", self.collector.key(&p.key)), SETTER),
                    PropertyKind::Init => (key_of(self), METHOD),
                };
                path.push(key);
                let name = key_path_name(path);
                path.pop();
                self.collector.add(
                    base(name, p.span, kind, kind != METHOD),
                    Some(of_function(f)),
                );
                let behind = self.wrapped > 0;
                if let Some(log) = &mut self.callbacks {
                    log.push(behind);
                }
                continue;
            }
            if p.shorthand {
                continue;
            }
            let through = u32::from(!std::ptr::eq(unwrapped(&p.value), &p.value));
            match unwrapped(&p.value) {
                value @ (Expression::ArrowFunctionExpression(_)
                | Expression::FunctionExpression(_)) => {
                    path.push(key_of(self));
                    let name = key_path_name(path);
                    path.pop();
                    self.collector
                        .add(base(name, value.span(), FUNCTION, false), of_value(value));
                    let behind = self.wrapped + through > 0;
                    if let Some(log) = &mut self.callbacks {
                        log.push(behind);
                    }
                }
                Expression::ObjectExpression(inner) => {
                    path.push(key_of(self));
                    self.wrapped += through;
                    self.literal(inner, path, depth + 1);
                    self.wrapped -= through;
                    path.pop();
                }
                _ => {}
            }
        }
    }
}

impl<'a> Visit<'a> for Literals<'_, '_> {
    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        if let Some(Expression::ObjectExpression(object)) = &it.init {
            self.owner = Some((object.span, self.collector.text(it.id.span()).to_string()));
        }
        walk::walk_variable_declarator(self, it);
    }
    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        if let Some(Expression::ObjectExpression(object)) = &it.value {
            self.owner = Some((object.span, self.collector.key(&it.key)));
        }
        walk::walk_property_definition(self, it);
    }
    fn visit_object_expression(&mut self, it: &ObjectExpression<'a>) {
        if self.depth == 0 {
            let mut path: Vec<String> = self
                .owner
                .take()
                .filter(|(span, _)| *span == it.span)
                .map(|(_, name)| name)
                .into_iter()
                .collect();
            self.literal(it, &mut path, 0);
        }
        self.depth += 1;
        walk::walk_object_expression(self, it);
        self.depth -= 1;
    }
}

/// The functions `functions()` can select in one file, in eess-ts's order: the file's own, then
/// each namespace's, then (marked `objlit`) the function values in object literals.
pub fn collect(
    program: &Program,
    source: &str,
    line_starts: &[u32],
    declaration_file: bool,
    matchers: &[FnMatcher],
) -> Vec<FunctionFact> {
    let mut exported_names = HashSet::new();
    for statement in &program.body {
        match statement {
            Statement::ExportNamedDeclaration(e) => {
                for specifier in &e.specifiers {
                    if let ModuleExportName::IdentifierReference(local) = &specifier.local {
                        exported_names.insert(local.name.as_str().to_string());
                    }
                }
            }
            Statement::ExportDefaultDeclaration(e) => {
                if let ExportDefaultDeclarationKind::Identifier(local) = &e.declaration {
                    exported_names.insert(local.name.as_str().to_string());
                }
            }
            _ => {}
        }
    }
    let comment_matchers = matchers
        .iter()
        .filter_map(|m| match m {
            FnMatcher::Comment(pattern) => Some(pattern),
            _ => None,
        })
        .collect();
    let mut collector = Collector {
        source,
        line_starts,
        comments: &program.comments,
        declaration_file,
        comment_matchers,
        exported_names,
        out: Vec::new(),
    };
    collector.scope(&program.body, None, declaration_file, true);
    if !collector.declaration_file {
        collector.namespaces(&program.body, &mut Vec::new(), false);
    }
    let mut literals = Literals {
        collector: &mut collector,
        depth: 0,
        owner: None,
        callbacks: None,
        wrapped: 0,
    };
    literals.visit_program(program);
    collector.out
}

/// A function handed to a call: eess-ts's `extractCallbacks(call)`, which `within()` judges.
#[derive(Serialize, Clone)]
pub struct Callback {
    /// The call's span.
    pub call: (u32, u32),
    /// Which argument of the call holds it (`ExtractedCallback.argIndex`).
    pub arg: u32,
    pub function: FunctionFact,
}

struct Callbacks<'s> {
    collector: Collector<'s>,
    out: Vec<Callback>,
}

impl<'a> Visit<'a> for Callbacks<'_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        // The functions written as arguments, and those in an object literal argument; the ones
        // reached through a value wrapper come after the others.
        // Each callback with the index of the argument it was written in.
        let mut plain: Vec<(FunctionFact, u32)> = Vec::new();
        let mut behind: Vec<(FunctionFact, u32)> = Vec::new();
        for (index, argument) in (0u32..).zip(&it.arguments) {
            let Some(raw) = argument.as_expression() else {
                continue;
            };
            let value = unwrapped(raw);
            let through = !std::ptr::eq(value, raw);
            let before = self.collector.out.len();
            let mut flags: Vec<bool> = Vec::new();
            match value {
                Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                    let name = match value {
                        Expression::FunctionExpression(f) => {
                            f.id.as_ref().map(|id| id.name.as_str().to_string())
                        }
                        _ => None,
                    };
                    let span = value.span();
                    let member = Member {
                        name,
                        start: span.start,
                        end: span.end,
                        root: span,
                        kind: FUNCTION,
                        member: false,
                        objlit: false,
                        exported: false,
                        scope: 0,
                        purposeful: false,
                        never_async: false,
                    };
                    self.collector.add(member, of_value(value));
                    flags.push(through);
                }
                Expression::ObjectExpression(object) => {
                    let mut literals = Literals {
                        collector: &mut self.collector,
                        depth: 0,
                        owner: None,
                        callbacks: Some(Vec::new()),
                        wrapped: u32::from(through),
                    };
                    literals.literal(object, &mut Vec::new(), 0);
                    flags = literals.callbacks.take().unwrap_or_default();
                }
                _ => {}
            }
            let made: Vec<FunctionFact> = self.collector.out.drain(before..).collect();
            for (function, wrapped) in made.into_iter().zip(flags) {
                if wrapped {
                    behind.push((function, index))
                } else {
                    plain.push((function, index))
                }
            }
        }
        for (function, arg) in plain.into_iter().chain(behind) {
            self.out.push(Callback {
                call: (it.span.start, it.span.end),
                arg,
                function,
            });
        }
        walk::walk_call_expression(self, it);
    }
}

/// Every call's callbacks, call by call in source order.
pub fn callbacks(
    program: &Program,
    source: &str,
    line_starts: &[u32],
    matchers: &[FnMatcher],
) -> Vec<Callback> {
    let comment_matchers = matchers
        .iter()
        .filter_map(|m| match m {
            FnMatcher::Comment(pattern) => Some(pattern),
            _ => None,
        })
        .collect();
    let collector = Collector {
        source,
        line_starts,
        comments: &program.comments,
        declaration_file: false,
        comment_matchers,
        exported_names: HashSet::new(),
        out: Vec::new(),
    };
    let mut finder = Callbacks {
        collector,
        out: Vec::new(),
    };
    finder.visit_program(program);
    finder.out
}

/// One walk of a file for what the body matchers match and where its decision points are.
struct Scan<'s> {
    source: &'s str,
    line_starts: &'s [u32],
    matchers: &'s [FnMatcher],
    hits: Vec<Hit>,
    decisions: Vec<(u32, u32)>,
}

impl<'s> Scan<'s> {
    fn text(&self, span: Span) -> &'s str {
        &self.source[span.start as usize..span.end as usize]
    }
    fn hit(&mut self, matcher: usize, rank: u8, start: u32, end: u32) {
        let line = self.line_starts.partition_point(|&s| s <= start) as u32;
        self.hits.push(Hit {
            matcher: matcher as u32,
            rank,
            start,
            end,
            line,
            order: (start, u32::MAX - end, 0),
        });
    }
    /// A call's callee or a property access, with optional chaining written as plain access.
    fn offer_text(&mut self, kind: u8, text: &str, span: Span) {
        let matchers = self.matchers;
        let mut normal: Option<String> = None;
        for (index, matcher) in matchers.iter().enumerate() {
            let pattern = match (kind, matcher) {
                (0, FnMatcher::Call(p)) | (1, FnMatcher::Access(p)) | (2, FnMatcher::New(p)) => p,
                _ => continue,
            };
            let subject: &str = if kind == 2 {
                text
            } else {
                normal.get_or_insert_with(|| text.replace("?.", "."))
            };
            if pattern.is(subject) {
                self.hit(index, 0, span.start, span.end);
            }
        }
    }
    fn children(&mut self, children: &[JSXChild]) {
        let matchers = self.matchers;
        for (index, matcher) in matchers.iter().enumerate() {
            if !matches!(matcher, FnMatcher::JsxText) {
                continue;
            }
            for child in children {
                match child {
                    JSXChild::Text(text) => {
                        let raw = self.text(text.span);
                        let trimmed = raw.trim_start();
                        if !trimmed.is_empty() {
                            let start = text.span.end - trimmed.len() as u32;
                            self.hit(index, 0, start, text.span.end);
                        }
                    }
                    JSXChild::ExpressionContainer(container) => {
                        let literal = match &container.expression {
                            JSXExpression::StringLiteral(_) => true,
                            JSXExpression::TemplateLiteral(t) => t.expressions.is_empty(),
                            _ => false,
                        };
                        if literal {
                            self.hit(index, 1, container.span.start, container.span.end);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    fn qualified(&mut self, name: &TSQualifiedName) {
        self.offer_text(1, self.text(name.span), name.span);
        if let TSTypeName::QualifiedName(left) = &name.left {
            self.qualified(left);
        }
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        self.offer_text(0, self.text(it.callee.span()), it.span);
        walk::walk_call_expression(self, it);
    }
    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        self.offer_text(0, "import", it.span);
        walk::walk_import_expression(self, it);
    }
    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        self.offer_text(1, self.text(it.span), it.span);
        walk::walk_static_member_expression(self, it);
    }
    fn visit_private_field_expression(&mut self, it: &PrivateFieldExpression<'a>) {
        self.offer_text(1, self.text(it.span), it.span);
        walk::walk_private_field_expression(self, it);
    }
    fn visit_jsx_member_expression(&mut self, it: &JSXMemberExpression<'a>) {
        self.offer_text(1, self.text(it.span), it.span);
        walk::walk_jsx_member_expression(self, it);
    }
    fn visit_ts_class_implements(&mut self, it: &TSClassImplements<'a>) {
        // `implements A.B` is a property access to the compiler.
        if let TSTypeName::QualifiedName(name) = &it.expression {
            self.qualified(name);
        }
        walk::walk_ts_class_implements(self, it);
    }
    fn visit_ts_interface_heritage(&mut self, it: &TSInterfaceHeritage<'a>) {
        if let TSTypeName::QualifiedName(name) = &it.type_name {
            self.qualified(name);
        }
        walk::walk_ts_interface_heritage(self, it);
    }
    fn visit_new_expression(&mut self, it: &NewExpression<'a>) {
        self.offer_text(2, self.text(it.callee.span()), it.span);
        walk::walk_new_expression(self, it);
    }
    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        if !it.method && !it.shorthand && it.kind == PropertyKind::Init && plain_key(&it.key) {
            let name: &str = match &it.key {
                PropertyKey::StaticStringLiteral(s) => s.value.as_str().unwrap_or_default(),
                key => self.text(key.span()),
            };
            let matchers = self.matchers;
            for (index, matcher) in matchers.iter().enumerate() {
                let FnMatcher::Property(pattern, value) = matcher else {
                    continue;
                };
                if !pattern.is(name) {
                    continue;
                }
                let holds = match value {
                    None => true,
                    Some(PropValue::Bool(wanted)) => {
                        matches!(&it.value, Expression::BooleanLiteral(b) if b.value == *wanted)
                    }
                    Some(PropValue::Num(wanted)) => {
                        matches!(&it.value, Expression::NumericLiteral(n) if n.value == *wanted)
                    }
                    Some(PropValue::Str(wanted)) => {
                        matches!(&it.value, Expression::StringLiteral(s) if s.value.as_str() == Some(wanted.as_str()))
                    }
                    Some(PropValue::Regex(regex)) => regex.is_match(self.text(it.value.span())),
                };
                if holds {
                    self.hit(index, 0, it.span.start, it.span.end);
                }
            }
        }
        walk::walk_object_property(self, it);
    }
    fn visit_jsx_element(&mut self, it: &JSXElement<'a>) {
        let tag = self.text(it.opening_element.name.span());
        let rank = u8::from(it.closing_element.is_none());
        let matchers = self.matchers;
        for (index, matcher) in matchers.iter().enumerate() {
            if let FnMatcher::JsxElement(pattern) = matcher
                && pattern.is(tag)
            {
                self.hit(index, rank, it.span.start, it.span.end);
            }
        }
        self.children(&it.children);
        walk::walk_jsx_element(self, it);
    }
    fn visit_jsx_fragment(&mut self, it: &JSXFragment<'a>) {
        self.children(&it.children);
        walk::walk_jsx_fragment(self, it);
    }
    fn visit_ts_as_expression(&mut self, it: &TSAsExpression<'a>) {
        let is_const = matches!(&it.type_annotation, TSType::TSTypeReference(r) if matches!(&r.type_name, TSTypeName::IdentifierReference(id) if id.name.as_str() == "const"));
        let matchers = self.matchers;
        for (index, matcher) in matchers.iter().enumerate() {
            if let FnMatcher::TypeAssertion { allow_const } = matcher
                && !(is_const && *allow_const)
            {
                self.hit(index, 0, it.span.start, it.span.end);
            }
        }
        walk::walk_ts_as_expression(self, it);
    }
    fn visit_ts_type_assertion(&mut self, it: &TSTypeAssertion<'a>) {
        let matchers = self.matchers;
        for (index, matcher) in matchers.iter().enumerate() {
            if matches!(matcher, FnMatcher::TypeAssertion { .. }) {
                self.hit(index, 1, it.span.start, it.span.end);
            }
        }
        walk::walk_ts_type_assertion(self, it);
    }
    fn visit_ts_non_null_expression(&mut self, it: &TSNonNullExpression<'a>) {
        let matchers = self.matchers;
        for (index, matcher) in matchers.iter().enumerate() {
            if matches!(matcher, FnMatcher::NonNull) {
                self.hit(index, 0, it.span.start, it.span.end);
            }
        }
        walk::walk_ts_non_null_expression(self, it);
    }
    fn visit_if_statement(&mut self, it: &IfStatement<'a>) {
        self.decisions.push(pair(it.span));
        walk::walk_if_statement(self, it);
    }
    fn visit_conditional_expression(&mut self, it: &ConditionalExpression<'a>) {
        self.decisions.push(pair(it.span));
        walk::walk_conditional_expression(self, it);
    }
    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        self.decisions.push(pair(it.span));
        walk::walk_for_statement(self, it);
    }
    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.decisions.push(pair(it.span));
        walk::walk_for_in_statement(self, it);
    }
    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        self.decisions.push(pair(it.span));
        walk::walk_for_of_statement(self, it);
    }
    fn visit_while_statement(&mut self, it: &WhileStatement<'a>) {
        self.decisions.push(pair(it.span));
        walk::walk_while_statement(self, it);
    }
    fn visit_do_while_statement(&mut self, it: &DoWhileStatement<'a>) {
        self.decisions.push(pair(it.span));
        walk::walk_do_while_statement(self, it);
    }
    fn visit_catch_clause(&mut self, it: &CatchClause<'a>) {
        self.decisions.push(pair(it.span));
        walk::walk_catch_clause(self, it);
    }
    fn visit_switch_case(&mut self, it: &SwitchCase<'a>) {
        if it.test.is_some() {
            self.decisions.push(pair(it.span));
        }
        walk::walk_switch_case(self, it);
    }
    fn visit_logical_expression(&mut self, it: &LogicalExpression<'a>) {
        self.decisions.push(pair(it.span));
        walk::walk_logical_expression(self, it);
    }
}

/// Every span the compiler's own tree holds, as nearly as this tree can say: its nodes, the
/// tokens between them, the lists the compiler wraps children in, and the pieces of a template.
/// `expression()` tests the text of each and keeps the innermost.
struct Spans<'s> {
    source: &'s str,
    comments: &'s [Comment],
    stack: Vec<(u32, u32, bool)>,
    out: Vec<(u32, u32)>,
    /// The next function is a method's value: the compiler has one node for the method.
    method_value: bool,
    /// A comment node written before a container's first child, and the list of those children:
    /// the tree visits the list (which starts at the first child) before the comment.
    late: Vec<((u32, u32), (u32, u32))>,
}

const OPERATORS: [&str; 34] = [
    ">>>=", "...", "===", "!==", "**=", "<<=", ">>=", ">>>", "&&=", "||=", "??=", "=>", "==", "!=",
    "<=", ">=", "&&", "||", "??", "?.", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
    "<<", ">>", "**", "</",
];

impl Spans<'_> {
    fn comment_at(&self, offset: u32) -> Option<u32> {
        let index = self.comments.partition_point(|c| c.span.start < offset);
        self.comments
            .get(index)
            .filter(|c| c.span.start == offset)
            .map(|c| c.span.end)
    }
    /// The tokens written between two nodes: keywords and punctuation.
    fn lex(&mut self, from: u32, to: u32) {
        let bytes = self.source.as_bytes();
        let mut i = from as usize;
        let to = to as usize;
        while i < to {
            let byte = bytes[i];
            if byte.is_ascii_whitespace() {
                i += 1;
            } else if let Some(end) = self.comment_at(i as u32) {
                i = end as usize;
            } else if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$' || byte >= 0x80 {
                let start = i;
                while i < to
                    && (bytes[i].is_ascii_alphanumeric()
                        || bytes[i] == b'_'
                        || bytes[i] == b'$'
                        || bytes[i] >= 0x80)
                {
                    i += 1;
                }
                self.out.push((start as u32, i as u32));
            } else {
                let rest = &self.source[i..to];
                let length = OPERATORS
                    .iter()
                    .find(|op| rest.starts_with(**op))
                    .map_or(1, |op| op.len());
                self.out.push((i as u32, (i + length) as u32));
                i += length;
            }
        }
    }
    /// The end of a comma-separated list: its last element, or the comma that trails it.
    fn list_end(&self, last: u32) -> u32 {
        let bytes = self.source.as_bytes();
        let mut i = last as usize;
        while i < bytes.len() {
            if bytes[i].is_ascii_whitespace() {
                i += 1;
            } else if let Some(end) = self.comment_at(i as u32) {
                i = end as usize;
            } else {
                break;
            }
        }
        if bytes.get(i) == Some(&b',') {
            i as u32 + 1
        } else {
            last
        }
    }
    fn list(&mut self, first: Option<Span>, last: Option<Span>, comma: bool) {
        if let (Some(first), Some(last)) = (first, last) {
            let end = if comma {
                self.list_end(last.end)
            } else {
                last.end
            };
            self.out.push((first.start, end));
        }
    }
    /// ts-morph's comment nodes: a comment on a line of its own among a container's children is a
    /// child of that container. `start` is where a child's leading trivia begins.
    fn comment_nodes(&mut self, start: u32, stop_at_doc: bool) {
        let text = self.source.as_bytes();
        let len = text.len();
        let newline = |i: usize| text[i] == b'\n' || text[i] == b'\r';
        let line_end = |mut i: usize| {
            while i < len && !newline(i) {
                i += 1;
            }
            i
        };
        // 1 a line comment, 2 a block comment, 3 a doc comment.
        let kind = |i: usize| match (text.get(i), text.get(i + 1), text.get(i + 2)) {
            (Some(b'/'), Some(b'/'), _) => 1,
            (Some(b'/'), Some(b'*'), Some(b'*')) => 3,
            (Some(b'/'), Some(b'*'), _) => 2,
            _ => 0,
        };
        let skip = |mut i: usize, kind: u8| {
            if kind == 1 {
                i += 2;
                return line_end(i);
            }
            i += if kind == 3 { 3 } else { 2 };
            while i < len {
                if text[i] == b'*' && text.get(i + 1) == Some(&b'/') {
                    return i + 2;
                }
                i += 1;
            }
            i
        };
        let trailing_line = |mut pos: usize| {
            if pos == 0 {
                return pos;
            }
            let mut end = line_end(pos);
            while pos < end {
                let found = kind(pos);
                if found != 0 {
                    pos = skip(pos, found);
                    if found == 1 {
                        return pos;
                    }
                    end = line_end(pos);
                } else if !text[pos].is_ascii_whitespace() && text[pos] != b',' {
                    return pos;
                } else {
                    pos += 1;
                }
            }
            while pos < len && newline(pos) {
                pos += 1;
            }
            pos
        };
        let mut pos = trailing_line(start as usize);
        let mut found: Vec<(u32, u32)> = Vec::new();
        while pos < len {
            let comment = kind(pos);
            if comment != 0 {
                if comment == 3 && stop_at_doc {
                    break;
                }
                let begin = pos;
                pos = skip(pos, comment);
                found.push((begin as u32, pos as u32));
                pos = trailing_line(pos);
            } else if !text[pos].is_ascii_whitespace() {
                break;
            } else {
                pos += 1;
            }
        }
        let max_end = if pos == len || text[pos] == b'}' {
            pos
        } else {
            let mut i = pos;
            while i > 0 && !newline(i - 1) {
                i -= 1;
            }
            i
        };
        self.out
            .extend(found.into_iter().filter(|c| c.1 as usize <= max_end));
    }
    /// The comment nodes of a container: before each child, and after the last.
    fn container(&mut self, open: u32, children: &[Span]) {
        let mut pos = open;
        for (index, child) in children.iter().enumerate() {
            let before = self.out.len();
            self.comment_nodes(pos, true);
            if index == 0 && children.len() > 1 {
                let list = (child.start, children[children.len() - 1].end);
                let found: Vec<(u32, u32)> = self.out[before..].to_vec();
                self.late
                    .extend(found.into_iter().map(|comment| (comment, list)));
            }
            pos = child.end;
        }
        self.comment_nodes(pos, false);
    }
    /// `[key]`: the compiler's computed property name, brackets included.
    fn computed(&mut self, key: &PropertyKey) {
        if plain_key(key) {
            return;
        }
        let span = key.span();
        let before = self.source[..span.start as usize].trim_end();
        let after = &self.source[span.end as usize..];
        if before.ends_with('[')
            && let Some(close) = after.find(']')
        {
            self.out
                .push((before.len() as u32 - 1, span.end + close as u32 + 1));
        }
    }
    fn template(&mut self, span: Span, quasis: &[TemplateElement], holes: &[Span]) {
        if holes.is_empty() || quasis.len() != holes.len() + 1 {
            return;
        }
        self.out.push((span.start, quasis[0].span.end + 2));
        for (index, hole) in holes.iter().enumerate() {
            let quasi = quasis[index + 1].span;
            let end = if index + 1 == holes.len() {
                span.end
            } else {
                quasi.end + 2
            };
            self.out.push((quasi.start - 1, end));
            self.out.push((hole.start, end));
        }
        self.out.push((holes[0].start, span.end));
    }
}

impl<'a> Visit<'a> for Spans<'_> {
    fn enter_node(&mut self, kind: oxc_ast::AstKind<'a>) {
        let span = kind.span();
        if let Some(&(_, cursor, lex)) = self.stack.last() {
            if lex && span.start >= cursor {
                self.lex(cursor, span.start);
            }
            if let Some(parent) = self.stack.last_mut() {
                parent.1 = parent.1.max(span.end);
            }
        }
        use oxc_ast::AstKind as K;
        let mut emit = true;
        let mut lex = true;
        match kind {
            K::Program(_)
            | K::TSTypeAnnotation(_)
            | K::TSTypeParameterDeclaration(_)
            | K::TSEnumBody(_) => emit = false,
            // A token of its own: nothing inside it is a token.
            K::StringLiteral(_)
            | K::NumericLiteral(_)
            | K::BigIntLiteral(_)
            | K::RegExpLiteral(_)
            | K::PrivateIdentifier(_)
            | K::JSXIdentifier(_)
            | K::IdentifierName(_)
            | K::IdentifierReference(_)
            | K::BindingIdentifier(_)
            | K::LabelIdentifier(_) => lex = false,
            K::TemplateElement(_) => {
                emit = false;
                lex = false;
            }
            K::JSXText(text) => {
                emit = false;
                lex = false;
                let raw = &self.source[span.start as usize..span.end as usize];
                let trimmed = raw.trim_start();
                self.out
                    .push((text.span.end - trimmed.len() as u32, text.span.end));
            }
            K::TemplateLiteral(t) => {
                lex = false;
                self.template(
                    t.span,
                    &t.quasis,
                    &t.expressions.iter().map(GetSpan::span).collect::<Vec<_>>(),
                );
            }
            K::TSTemplateLiteralType(t) => {
                lex = false;
                self.template(
                    t.span,
                    &t.quasis,
                    &t.types.iter().map(GetSpan::span).collect::<Vec<_>>(),
                );
            }
            K::FormalParameters(p) => {
                emit = false;
                let first = p
                    .items
                    .first()
                    .map(|i| i.span)
                    .or(p.rest.as_ref().map(|r| r.span));
                let last = p
                    .rest
                    .as_ref()
                    .map(|r| r.span)
                    .or(p.items.last().map(|i| i.span));
                self.list(first, last, true);
            }
            K::TSTypeParameterInstantiation(t) => {
                emit = false;
                self.list(
                    t.params.first().map(GetSpan::span),
                    t.params.last().map(GetSpan::span),
                    true,
                );
            }
            K::ClassBody(body) => {
                emit = false;
                self.container(
                    span.start + 1,
                    &body.body.iter().map(GetSpan::span).collect::<Vec<_>>(),
                );
                self.list(
                    body.body.first().map(GetSpan::span),
                    body.body.last().map(GetSpan::span),
                    false,
                );
            }
            K::Class(class) => {
                if let Some(heritage) = &class.heritage {
                    let parent = &heritage.expression;
                    let start = parent.span().start;
                    let end = heritage
                        .type_arguments
                        .as_ref()
                        .map_or(parent.span().end, |t| t.span.end);
                    self.out.push((start, end));
                    let before = self.source[..start as usize].trim_end();
                    if before.ends_with("extends") {
                        self.out.push((before.len() as u32 - 7, end));
                    }
                }
            }
            K::Function(_) => {
                if std::mem::take(&mut self.method_value) {
                    emit = false;
                }
            }
            K::MethodDefinition(m) => {
                self.method_value = true;
                self.computed(&m.key);
            }
            K::PropertyDefinition(p) => self.computed(&p.key),
            K::ObjectProperty(p) => {
                self.method_value = p.method || p.kind != PropertyKind::Init;
                self.computed(&p.key);
            }
            K::CallExpression(c) => self.list(
                c.arguments.first().map(GetSpan::span),
                c.arguments.last().map(GetSpan::span),
                true,
            ),
            K::NewExpression(c) => self.list(
                c.arguments.first().map(GetSpan::span),
                c.arguments.last().map(GetSpan::span),
                true,
            ),
            K::ArrayExpression(a) => self.list(
                a.elements.first().map(GetSpan::span),
                a.elements.last().map(GetSpan::span),
                true,
            ),
            K::ObjectExpression(o) => {
                self.list(
                    o.properties.first().map(GetSpan::span),
                    o.properties.last().map(GetSpan::span),
                    true,
                );
                self.container(
                    span.start + 1,
                    &o.properties.iter().map(GetSpan::span).collect::<Vec<_>>(),
                );
            }
            // A type literal is a container of comment nodes to ts-morph, and its members a list.
            K::TSTypeLiteral(literal) => {
                self.container(
                    span.start + 1,
                    &literal
                        .members
                        .iter()
                        .map(GetSpan::span)
                        .collect::<Vec<_>>(),
                );
                self.list(
                    literal.members.first().map(GetSpan::span),
                    literal.members.last().map(GetSpan::span),
                    false,
                );
            }
            K::TSInterfaceBody(body) => {
                emit = false;
                self.container(
                    span.start + 1,
                    &body.body.iter().map(GetSpan::span).collect::<Vec<_>>(),
                );
                // The members are a list of their own to eess-ts, as a class's are.
                self.list(
                    body.body.first().map(GetSpan::span),
                    body.body.last().map(GetSpan::span),
                    false,
                );
            }
            K::FunctionBody(b) => {
                let first = b
                    .directives
                    .first()
                    .map(|d| d.span)
                    .or(b.statements.first().map(GetSpan::span));
                let last = b
                    .statements
                    .last()
                    .map(GetSpan::span)
                    .or(b.directives.last().map(|d| d.span));
                self.list(first, last, false);
                let children: Vec<Span> = b
                    .directives
                    .iter()
                    .map(|d| d.span)
                    .chain(b.statements.iter().map(GetSpan::span))
                    .collect();
                // A concise arrow body is wrapped in a body of the expression's own span.
                if self.source.as_bytes().get(span.start as usize) == Some(&b'{') {
                    self.container(span.start + 1, &children);
                }
            }
            K::BlockStatement(b) => {
                self.list(
                    b.body.first().map(GetSpan::span),
                    b.body.last().map(GetSpan::span),
                    false,
                );
                self.container(
                    span.start + 1,
                    &b.body.iter().map(GetSpan::span).collect::<Vec<_>>(),
                );
            }
            K::TSModuleBlock(b) => {
                self.list(
                    b.body.first().map(GetSpan::span),
                    b.body.last().map(GetSpan::span),
                    false,
                );
                self.container(
                    span.start + 1,
                    &b.body.iter().map(GetSpan::span).collect::<Vec<_>>(),
                );
            }
            K::StaticBlock(b) => {
                self.list(
                    b.body.first().map(GetSpan::span),
                    b.body.last().map(GetSpan::span),
                    false,
                );
                if let Some(open) = self.source[span.start as usize..span.end as usize].find('{') {
                    self.container(
                        span.start + open as u32 + 1,
                        &b.body.iter().map(GetSpan::span).collect::<Vec<_>>(),
                    );
                }
                if let Some(open) = self.source[span.start as usize..span.end as usize].find('{') {
                    self.out.push((span.start + open as u32, span.end));
                }
            }
            K::SwitchStatement(s) => {
                self.list(
                    s.cases.first().map(|c| c.span),
                    s.cases.last().map(|c| c.span),
                    false,
                );
                let from = s.discriminant.span().end as usize;
                if let Some(open) = self.source[from..span.end as usize].find('{') {
                    self.out.push(((from + open) as u32, span.end));
                }
            }
            K::SwitchCase(c) => {
                self.list(
                    c.consequent.first().map(GetSpan::span),
                    c.consequent.last().map(GetSpan::span),
                    false,
                );
                let from = c.test.as_ref().map_or(span.start, |t| t.span().end) as usize;
                if let Some(colon) = self.source[from..span.end as usize].find(':') {
                    self.container(
                        (from + colon) as u32 + 1,
                        &c.consequent.iter().map(GetSpan::span).collect::<Vec<_>>(),
                    );
                }
            }
            K::VariableDeclaration(v) => {
                self.list(
                    v.declarations.first().map(|d| d.span),
                    v.declarations.last().map(|d| d.span),
                    false,
                );
                if let Some(last) = v.declarations.last() {
                    self.out.push((span.start, last.span.end));
                }
            }
            K::SequenceExpression(sequence) => {
                // `a, b, c` is `(a, b), c` to the compiler.
                for expression in sequence.expressions.iter().skip(1) {
                    self.out.push((span.start, expression.span().end));
                }
            }
            _ => {}
        }
        if emit {
            self.out.push((span.start, span.end));
        }
        self.stack.push((span.end, span.start, lex));
    }
    fn leave_node(&mut self, _kind: oxc_ast::AstKind<'a>) {
        if let Some((end, cursor, lex)) = self.stack.pop()
            && lex
            && cursor < end
        {
            self.lex(cursor, end);
        }
    }
}

/// A pattern's source with what reads past a match taken out: `^`, `$`, `\\B` and lookarounds.
/// Each of those only narrows what matches, so the result matches wherever the pattern does.
/// (`\\b` stays: every span starts and ends where a token does.) `None` where taking them out
/// could change the meaning of what is left: a back-reference, or a quantified lookaround.
pub fn without_assertions(source: &str) -> Option<String> {
    let chars: Vec<char> = source.chars().collect();
    let quantifier = |i: usize| matches!(chars.get(i), Some('*' | '+' | '?' | '{'));
    let mut out = String::new();
    let (mut i, mut in_class) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let next = chars.get(i + 1).copied();
            if next.is_some_and(|n| n.is_ascii_digit() && n != '0') || next == Some('k') {
                return None;
            }
            if next == Some('B') && !in_class {
                i += 2;
                continue;
            }
            out.push(c);
            out.extend(next);
            i += 2;
            continue;
        }
        if in_class {
            in_class = c != ']';
            out.push(c);
            i += 1;
            continue;
        }
        let lookaround = c == '('
            && chars.get(i + 1) == Some(&'?')
            && (matches!(chars.get(i + 2), Some('=' | '!'))
                || (chars.get(i + 2) == Some(&'<') && matches!(chars.get(i + 3), Some('=' | '!'))));
        if lookaround {
            let (mut depth, mut class, mut j) = (0, false, i);
            while j < chars.len() {
                match chars[j] {
                    '\\' => j += 1,
                    ']' if class => class = false,
                    '[' if !class => class = true,
                    '(' if !class => depth += 1,
                    ')' if !class => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            if j >= chars.len() || quantifier(j + 1) {
                return None;
            }
            i = j + 1;
            continue;
        }
        match c {
            '[' => {
                in_class = true;
                out.push(c);
            }
            '^' | '$' => {
                if quantifier(i + 1) {
                    return None;
                }
            }
            _ => out.push(c),
        }
        i += 1;
    }
    Some(out)
}

/// Where `wanted` (not empty) starts in `text`, overlapping occurrences included.
fn occurrences_of(text: &str, wanted: &str) -> Vec<u32> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(wanted) {
        found.push((from + at) as u32);
        from += at + 1;
        while !text.is_char_boundary(from) {
            from += 1;
        }
    }
    found
}

/// The innermost spans whose text an `expression()` pattern matches.
pub(crate) fn innermost(
    spans: &[(u32, u32)],
    source: &str,
    pattern: &TextPat,
    prune: &Prune,
) -> Vec<(u32, u32)> {
    let occurrences: Vec<u32> = match pattern {
        TextPat::Exact(wanted) if !wanted.is_empty() => occurrences_of(source, wanted),
        _ => Vec::new(),
    };
    // A pattern's longest word, where it has one, and where it occurs: a span that holds none of
    // the occurrences cannot match, and its text is not tested (finding 4722).
    let gate = match pattern {
        TextPat::Regex(_, words) => words.longest().map(|word| {
            let found = if words.ignore_case() {
                occurrences_of(&source.to_ascii_lowercase(), &word.to_ascii_lowercase())
            } else {
                occurrences_of(source, word)
            };
            (found, word.len() as u32)
        }),
        TextPat::Exact(_) => None,
    };
    let holds = |span: &(u32, u32)| match pattern {
        TextPat::Exact(wanted) if !wanted.is_empty() => {
            let first = occurrences.partition_point(|&o| o < span.0);
            occurrences
                .get(first)
                .is_some_and(|&o| o + wanted.len() as u32 <= span.1)
        }
        _ => {
            gate.as_ref().is_none_or(|(found, length)| {
                found
                    .get(found.partition_point(|&o| o < span.0))
                    .is_some_and(|&o| o + length <= span.1)
            }) && pattern.within(&source[span.0 as usize..span.1 as usize])
        }
    };
    // Sorted with an enclosing span before what it encloses.
    let mut open: Vec<usize> = Vec::new();
    let mut matched = vec![false; spans.len()];
    let mut inner = vec![false; spans.len()];
    // The last span that did not match, where that rules out everything inside it.
    let mut dead = (0u32, 0u32);
    for (index, span) in spans.iter().enumerate() {
        if span.0 >= dead.0 && span.1 <= dead.1 {
            continue;
        }
        while open
            .last()
            .is_some_and(|&o| spans[o].1 <= span.0 || spans[o].1 < span.1)
        {
            open.pop();
        }
        let alive = match prune {
            Prune::Looser(looser) => looser.is_match(&source[span.0 as usize..span.1 as usize]),
            _ => true,
        };
        let matches = alive && holds(span);
        if !alive || (!matches && matches!(prune, Prune::Own)) {
            dead = *span;
        }
        if matches {
            matched[index] = true;
            for &outer in &open {
                inner[outer] = true;
            }
        }
        open.push(index);
    }
    spans
        .iter()
        .enumerate()
        .filter(|(i, _)| matched[*i] && !inner[*i])
        .map(|(_, s)| *s)
        .collect()
}

/// A comment node eess-ts walks right after the list it leads, with that list: by its span.
pub type Late = Vec<((u32, u32), (u32, u32))>;

/// Every span `expression()` would test in a file (`eess-rs spans <file>` lists them), and the
/// comment nodes eess-ts walks after the list they lead, not where they start.
pub fn all_spans(program: &Program, source: &str) -> (Vec<(u32, u32)>, Late) {
    let mut spans = Spans {
        source,
        comments: &program.comments,
        stack: Vec::new(),
        out: Vec::new(),
        method_value: false,
        late: Vec::new(),
    };
    spans.visit_program(program);
    // A comment on its own among the file's statements is a node of the file: no function holds
    // one, so only a search of the whole module asks for them.
    let start = program.hashbang.as_ref().map_or(0, |h| h.span.end);
    spans.container(
        start,
        &program.body.iter().map(GetSpan::span).collect::<Vec<_>>(),
    );
    doc_comment_spans(program, source, &mut spans.out);
    spans.out.retain(|s| s.0 < s.1);
    spans.out.sort_by_key(|s| (s.0, std::cmp::Reverse(s.1)));
    spans.out.dedup();
    (spans.out, spans.late)
}

/// A doc comment is a node of the declaration it documents, and each of its tags a node inside
/// it: `@name` opening a line, up to the next tag, with the tag's name, a `{type}` and (for a
/// tag that names something) that name as nodes of their own.
fn doc_comment_spans(program: &Program, source: &str, out: &mut Vec<(u32, u32)>) {
    for comment in program
        .comments
        .iter()
        .filter(|c| source[c.span.start as usize..].starts_with("/**"))
    {
        out.push((comment.span.start, comment.span.end));
        let after = source[comment.span.end as usize..].trim_start();
        if comment.span.end - comment.span.start < 5
            || after.is_empty()
            || after.starts_with(['}', ')', ']', ','])
        {
            continue;
        }
        let (from, to) = (
            comment.span.start as usize + 3,
            comment.span.end as usize - 2,
        );
        let mut tags: Vec<usize> = Vec::new();
        let mut offset = from;
        for line in source[from..to].split_inclusive('\n') {
            let body = line.trim_start_matches(|c: char| c.is_whitespace() || c == '*');
            if body.starts_with('@') && body[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
                tags.push(offset + line.len() - body.len());
            }
            offset += line.len();
        }
        let word = |at: usize, end: usize, dash: bool| {
            source[at..end]
                .find(|c: char| {
                    !(c.is_ascii_alphanumeric() || c == '_' || c == '$' || (dash && c == '-'))
                })
                .map_or(end, |i| at + i)
        };
        let blank = |at: usize, end: usize| {
            source[at..end]
                .find(|c: char| c != ' ' && c != '\t')
                .map_or(end, |i| at + i)
        };
        for (index, &tag) in tags.iter().enumerate() {
            let end = tags.get(index + 1).copied().unwrap_or(to);
            out.push((tag as u32, end as u32));
            let name_end = word(tag + 1, end, true);
            out.push((tag as u32 + 1, name_end as u32));
            let mut at = blank(name_end, end);
            if source[at..end].starts_with('{')
                && let Some(close) = source[at..end].find('}')
            {
                out.push((at as u32, (at + close + 1) as u32));
                out.push((at as u32, at as u32 + 1));
                out.push(((at + close) as u32, (at + close + 1) as u32));
                out.push((at as u32 + 1, (at + close) as u32));
                at = blank(at + close + 1, end);
            }
            let names = [
                "param", "arg", "argument", "property", "prop", "template", "typedef", "callback",
            ];
            if names.contains(&&source[tag + 1..name_end]) {
                out.push((at as u32, word(at, end, false) as u32));
            }
        }
    }
}

/// What the matchers match in a file, sorted by matcher then position, and the file's decision
/// points, sorted by position.
pub fn scan(
    program: &Program,
    source: &str,
    line_starts: &[u32],
    matchers: &[FnMatcher],
) -> (Vec<Hit>, Vec<(u32, u32)>) {
    let mut scan = Scan {
        source,
        line_starts,
        matchers,
        hits: Vec::new(),
        decisions: Vec::new(),
    };
    scan.visit_program(program);
    if matchers
        .iter()
        .any(|m| matches!(m, FnMatcher::Expression(..)))
    {
        let mut spans = Spans {
            source,
            comments: &program.comments,
            stack: Vec::new(),
            out: Vec::new(),
            method_value: false,
            late: Vec::new(),
        };
        spans.visit_program(program);
        doc_comment_spans(program, source, &mut spans.out);
        spans.out.retain(|s| s.0 < s.1);
        spans.out.sort_by_key(|s| (s.0, std::cmp::Reverse(s.1)));
        spans.out.dedup();
        for (index, matcher) in matchers.iter().enumerate() {
            if let FnMatcher::Expression(pattern, prune) = matcher {
                for (start, end) in innermost(&spans.out, source, pattern, prune) {
                    scan.hit(index, 0, start, end);
                    if let Some((_, list)) = spans
                        .late
                        .iter()
                        .find(|(comment, _)| *comment == (start, end))
                        && let Some(hit) = scan.hits.last_mut()
                    {
                        hit.order = (list.0, u32::MAX - list.1, 1);
                    }
                }
            }
        }
    }
    scan.hits
        .sort_by_key(|h| (h.matcher, h.start, std::cmp::Reverse(h.end)));
    scan.decisions
        .sort_by_key(|d| (d.0, std::cmp::Reverse(d.1)));
    (scan.hits, scan.decisions)
}
