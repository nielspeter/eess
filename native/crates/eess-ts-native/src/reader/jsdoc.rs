//! The modules a JavaScript file's JSDoc comments name, as TypeScript collects them
//! (`collectDynamicImportOrRequireOrJsDocImportCalls`, finding 5777): an `import('s')` type and an
//! `@import … from 's'` tag, in a JSDoc comment the parser attaches to a node, in a tag whose type
//! it parses.
//!
//! Measured against TypeScript 5.9.3 (`createSourceFile`, a program's `imports`): a JSDoc comment
//! (`/**`, not `/**/`) is a node's where it is among the leading comments of the node's first
//! token (`getJSDocCommentRanges`): after a line break that follows the token before it, or at the
//! file's start (`getLeadingCommentRanges`); for a parameter, a function or arrow function, a
//! parenthesized expression, a variable's declaration and an export's name, also on the line of
//! the token before (`getTrailingCommentRanges`). The nodes the parser gives JSDoc are statements,
//! class and object literal members, `case` clauses, class expressions and the end of the file, and
//! those five; never an identifier, a literal, a call or any other expression.
use std::collections::{HashMap, HashSet};

use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};

/// A module a JSDoc comment names.
pub(super) struct Named {
    pub specifier: String,
    /// The offset of the string literal: the module's place among the file's imports.
    pub literal: u32,
    /// Where the import type starts (`typeof`, else `import`), or the `@import` tag.
    pub start: u32,
    /// An import type (`Some`, with the first name after it: `import('s').A.B` is `A`), or an
    /// `@import` tag (`None`).
    pub import_type: Option<Option<String>>,
    /// The names an `@import` tag imports (`default` for a default import).
    pub names: Vec<String>,
    /// An import type's options as written after its specifier (`{ with: { 'resolution-mode':
    /// 'import' } }`), whose mode TypeScript reads (finding 5793).
    pub options: Option<String>,
}

/// A type a JSDoc `@typedef` or `@callback` tag of a JavaScript module declares at the top of the
/// file, which the module exports (finding 5793).
pub(super) struct Typedef {
    pub name: String,
    /// Where its tag's `@` is: the line a finding about it is anchored at.
    pub at: u32,
    /// The order the binder binds it in ([`typedefs`]).
    order: (bool, u32),
}

/// The first tokens of the nodes a JSDoc comment may lead: `leading` takes only a comment after a
/// line break, `any` one on the line before too.
#[derive(Default)]
struct Starts {
    leading: HashSet<u32>,
    any: HashSet<u32>,
    /// How many block scopes (`isBlockScope`) the walk is in.
    scopes: u32,
    /// The nodes in no block scope, by where they start: the end of the outermost, and whether it
    /// is a function declaration, whose JSDoc the binder binds first (finding 5793).
    top: HashMap<u32, (u32, bool)>,
}

impl Starts {
    fn leads(&mut self, span: oxc_span::Span, function: bool) {
        self.leading.insert(span.start);
        self.at_top(span, function);
    }
    fn any_line(&mut self, span: oxc_span::Span) {
        self.any.insert(span.start);
        self.at_top(span, false);
    }
    fn at_top(&mut self, span: oxc_span::Span, function: bool) {
        if self.scopes == 0 {
            let entry = self.top.entry(span.start).or_insert((span.end, function));
            if span.end > entry.0 {
                *entry = (span.end, function || entry.1);
            }
        }
    }
    /// `walk` a node that is a block scope: its children are in it.
    fn scoped(&mut self, walk: impl FnOnce(&mut Self)) {
        self.scopes += 1;
        walk(self);
        self.scopes -= 1;
    }
}

/// Whether a statement declares a function (`bindEachFunctionsFirst` binds it first).
fn is_function(statement: &Statement) -> bool {
    match statement {
        Statement::FunctionDeclaration(_) => true,
        Statement::ExportDeclaration(export) => {
            matches!(export.declaration, Declaration::FunctionDeclaration(_))
        }
        Statement::ExportDefaultDeclaration(export) => matches!(
            export.declaration,
            ExportDefaultDeclarationKind::FunctionDeclaration(_)
        ),
        _ => false,
    }
}

impl<'a> Visit<'a> for Starts {
    fn visit_statement(&mut self, it: &Statement<'a>) {
        self.leads(oxc_span::GetSpan::span(it), is_function(it));
        walk::walk_statement(self, it);
    }
    fn visit_class_element(&mut self, it: &ClassElement<'a>) {
        self.leads(oxc_span::GetSpan::span(it), false);
        walk::walk_class_element(self, it);
    }
    fn visit_object_property_kind(&mut self, it: &ObjectPropertyKind<'a>) {
        self.leads(oxc_span::GetSpan::span(it), false);
        walk::walk_object_property_kind(self, it);
    }
    fn visit_switch_case(&mut self, it: &SwitchCase<'a>) {
        if it.test.is_some() {
            self.leads(it.span, false);
        }
        walk::walk_switch_case(self, it);
    }
    fn visit_expression(&mut self, it: &Expression<'a>) {
        match it {
            Expression::ClassExpression(class) => self.leads(class.span, false),
            Expression::FunctionExpression(function) => self.any_line(function.span),
            Expression::ArrowFunctionExpression(arrow) => self.any_line(arrow.span),
            Expression::ParenthesizedExpression(parenthesized) => {
                self.any_line(parenthesized.span);
            }
            _ => {}
        }
        walk::walk_expression(self, it);
    }
    fn visit_formal_parameter(&mut self, it: &FormalParameter<'a>) {
        self.any_line(it.span);
        walk::walk_formal_parameter(self, it);
    }
    fn visit_catch_parameter(&mut self, it: &CatchParameter<'a>) {
        self.any_line(it.span);
        walk::walk_catch_parameter(self, it);
    }
    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        self.any_line(it.span);
        walk::walk_variable_declarator(self, it);
    }
    fn visit_export_specifier(&mut self, it: &ExportSpecifier<'a>) {
        self.any_line(it.span);
        walk::walk_export_specifier(self, it);
    }
    // The block scopes (`isBlockScope`): what is in them is no top-level declaration's.
    fn visit_function(&mut self, it: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        self.scoped(|s| walk::walk_function(s, it, flags));
    }
    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        self.scoped(|s| walk::walk_arrow_function_expression(s, it));
    }
    fn visit_block_statement(&mut self, it: &BlockStatement<'a>) {
        self.scoped(|s| walk::walk_block_statement(s, it));
    }
    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        self.scoped(|s| walk::walk_for_statement(s, it));
    }
    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.scoped(|s| walk::walk_for_in_statement(s, it));
    }
    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        self.scoped(|s| walk::walk_for_of_statement(s, it));
    }
    fn visit_catch_clause(&mut self, it: &CatchClause<'a>) {
        self.scoped(|s| walk::walk_catch_clause(s, it));
    }
    fn visit_switch_statement(&mut self, it: &SwitchStatement<'a>) {
        self.scoped(|s| walk::walk_switch_statement(s, it));
    }
    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        self.scoped(|s| walk::walk_property_definition(s, it));
    }
    fn visit_static_block(&mut self, it: &StaticBlock<'a>) {
        self.scoped(|s| walk::walk_static_block(s, it));
    }
}

/// The modules the JSDoc comments the parser attaches to a node in `program` name, in the order
/// they are written.
pub(super) fn named(program: &Program, source: &str) -> Vec<Named> {
    let comments = &program.comments;
    if !comments
        .iter()
        .any(|c| text_of(source, c.span).is_some_and(is_jsdoc))
    {
        return Vec::new();
    }
    let mut starts = Starts::default();
    starts.visit_program(program);
    let bytes = source.as_bytes();
    let mut found = Vec::new();
    for (at, comment) in comments.iter().enumerate() {
        let Some(text) = text_of(source, comment.span).filter(|t| is_jsdoc(t)) else {
            continue;
        };
        let next = next_token(bytes, comments, at);
        let attached = starts.any.contains(&next)
            || (after_line_break(bytes, comments, at)
                && (starts.leading.contains(&next) || next as usize >= bytes.len()));
        if attached {
            tags(text, comment.span.start, &mut found);
        }
    }
    found
}

/// The types the `@typedef` and `@callback` tags of a JavaScript module declare where the binder
/// binds them in the file's scope (`delayedBindJSDocTypedefTag`: the node the comment is attached
/// to is in no block scope, `getEnclosingBlockScopeContainer`), which the module exports
/// (`jsdocTreatAsExported`), in the order it binds them: a function declaration's first
/// (`bindEachFunctionsFirst`), a node's after those of the nodes in it, the file end's last. Only
/// one with a name (`@typedef {T} Name`, `@typedef Name`, `@callback Name`; a dotted name declares
/// a namespace, left out). Measured against stock eess 8595143 (`.harness-data/l8/p5793.mjs`).
pub(super) fn typedefs(program: &Program, source: &str) -> Vec<Typedef> {
    let comments = &program.comments;
    if !source.contains("@typedef") && !source.contains("@callback") {
        return Vec::new();
    }
    let mut starts = Starts::default();
    starts.visit_program(program);
    let bytes = source.as_bytes();
    let end = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
    let mut found = Vec::new();
    for (at, comment) in comments.iter().enumerate() {
        let Some(text) = text_of(source, comment.span).filter(|t| is_jsdoc(t)) else {
            continue;
        };
        let next = next_token(bytes, comments, at);
        let eof = next as usize >= bytes.len();
        let attached = starts.any.contains(&next)
            || (after_line_break(bytes, comments, at) && (starts.leading.contains(&next) || eof));
        let host = if eof {
            Some((end, false))
        } else {
            starts.top.get(&next).copied()
        };
        let (true, Some((host_end, function))) = (attached, host) else {
            continue;
        };
        for (name, offset) in declared_types(text) {
            found.push(Typedef {
                name,
                at: comment
                    .span
                    .start
                    .saturating_add(u32::try_from(offset).unwrap_or(u32::MAX)),
                order: (!function, host_end),
            });
        }
    }
    found.sort_by_key(|t| t.order);
    found
}

/// The names a comment's `@typedef` and `@callback` tags declare, each with the offset of its `@`.
fn declared_types(text: &str) -> Vec<(String, usize)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    for (i, _) in text.match_indices('@') {
        let tag_start = i == 3
            || bytes
                .get(i.wrapping_sub(1))
                .is_some_and(|b| b.is_ascii_whitespace() || *b == b'*');
        let rest = text.get(i + 1..).unwrap_or_default();
        let tag = ["typedef", "callback"].into_iter().find(|t| {
            rest.starts_with(t) && !rest[t.len()..].starts_with(|c: char| is_name_byte(c as u8))
        });
        let (true, Some(tag)) = (tag_start, tag) else {
            continue;
        };
        let mut from = skip_space(bytes, i + 1 + tag.len(), bytes.len());
        if tag == "typedef"
            && let Some((_, close)) = braced(bytes, from, bytes.len())
        {
            from = skip_space(bytes, close + 1, bytes.len());
        }
        let name_end = (from..bytes.len())
            .find(|&k| !is_name_byte(bytes[k]))
            .unwrap_or(bytes.len());
        let dotted = bytes.get(name_end) == Some(&b'.');
        if let Some(name) = text.get(from..name_end).filter(|n| !n.is_empty())
            && !dotted
            && !name.starts_with(|c: char| c.is_ascii_digit())
        {
            out.push((name.to_string(), i));
        }
    }
    out
}

fn text_of(source: &str, span: oxc_span::Span) -> Option<&str> {
    source.get(span.start as usize..span.end as usize)
}

/// A JSDoc comment as the scanner tells one: `/**` not followed by `/`.
fn is_jsdoc(text: &str) -> bool {
    text.starts_with("/**") && !text.starts_with("/**/")
}

/// The start of the first token after comment `at`: past white space and the comments after it.
fn next_token(bytes: &[u8], comments: &[oxc_ast::Comment], at: usize) -> u32 {
    let mut position = comments[at].span.end as usize;
    let mut next = at + 1;
    loop {
        while bytes.get(position).is_some_and(u8::is_ascii_whitespace) {
            position += 1;
        }
        match comments.get(next) {
            Some(comment) if comment.span.start as usize == position => {
                position = comment.span.end as usize;
                next += 1;
            }
            _ => return u32::try_from(position).unwrap_or(u32::MAX),
        }
    }
}

/// Whether a line break separates comment `at` from the token before it (white space and the
/// comments between them read), or no token is before it: TypeScript's leading comments of the
/// next token (`iterateCommentRanges`).
fn after_line_break(bytes: &[u8], comments: &[oxc_ast::Comment], at: usize) -> bool {
    let mut position = comments[at].span.start as usize;
    let mut before = at;
    loop {
        while position > 0 && bytes.get(position - 1).is_some_and(u8::is_ascii_whitespace) {
            position -= 1;
            if matches!(bytes.get(position), Some(b'\n' | b'\r')) {
                return true;
            }
        }
        if position == 0 {
            return true;
        }
        match before.checked_sub(1).and_then(|b| comments.get(b)) {
            Some(comment) if comment.span.end as usize == position => {
                position = comment.span.start as usize;
                before -= 1;
            }
            _ => return false,
        }
    }
}

/// The tags whose type TypeScript parses between braces.
const BRACED: &[&str] = &[
    "type",
    "satisfies",
    "this",
    "enum",
    "param",
    "arg",
    "argument",
    "returns",
    "return",
    "throws",
    "exception",
    "template",
    "typedef",
];

/// The tags whose type TypeScript also parses written without braces.
const BARE: &[&str] = &["type", "satisfies", "this", "enum"];

/// The modules the tags of one attached comment name: each type a tag takes (a parameter's
/// before or after its name; a property's only after a `@typedef` of an object, whose members
/// they are, in a comment with no `@type` tag, as measured) and each `@import` tag.
fn tags(text: &str, offset: u32, found: &mut Vec<Named>) {
    let bytes = text.as_bytes();
    let starts: Vec<usize> = (0..bytes.len())
        .filter(|&i| {
            bytes[i] == b'@'
                && (i == 3
                    || bytes
                        .get(i - 1)
                        .is_some_and(|b| b.is_ascii_whitespace() || *b == b'*'))
        })
        .collect();
    let tag_name = |start: usize| {
        let end = (start + 1..bytes.len())
            .find(|&i| !(bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_'))
            .unwrap_or(bytes.len());
        text.get(start + 1..end).unwrap_or_default()
    };
    let typed = starts.iter().any(|&start| tag_name(start) == "type");
    let mut in_typedef = false;
    for (n, &start) in starts.iter().enumerate() {
        let end = starts.get(n + 1).copied().unwrap_or(bytes.len());
        let name_end = (start + 1..end)
            .find(|&i| !(bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_'))
            .unwrap_or(end);
        let Some(name) = text.get(start + 1..name_end) else {
            continue;
        };
        let at = |i: usize| offset.saturating_add(u32::try_from(i).unwrap_or(u32::MAX));
        if name == "import" {
            if let Some(named) = import_tag(text, name_end, end, &at) {
                found.push(named);
            }
            continue;
        }
        if name == "typedef" {
            // `@typedef {object} T` or `@typedef T`: an object whose members its properties are.
            let from = skip_space(bytes, name_end, end);
            let object = match braced(bytes, from, end) {
                Some((from, to)) => matches!(
                    text.get(from..to).map(str::trim),
                    Some("object" | "Object" | "object[]" | "Object[]")
                ),
                None => true,
            };
            in_typedef = object && !typed;
        }
        let takes =
            BRACED.contains(&name) || (in_typedef && (name == "property" || name == "prop"));
        if !takes {
            continue;
        }
        let mut from = skip_space(bytes, name_end, end);
        let parameter = matches!(name, "param" | "arg" | "argument");
        if parameter && bytes.get(from) != Some(&b'{') {
            // `@param name {type}`.
            let name_end = (from..end)
                .find(|&i| bytes[i].is_ascii_whitespace())
                .unwrap_or(end);
            from = skip_space(bytes, name_end, end);
        }
        let range = braced(bytes, from, end).or_else(|| {
            (bytes.get(from) != Some(&b'{') && BARE.contains(&name))
                .then(|| bare(bytes, from, end))
                .flatten()
        });
        if let Some((from, to)) = range {
            import_types(text, from, to, &at, found);
        }
    }
}

fn skip_space(bytes: &[u8], mut at: usize, end: usize) -> usize {
    while at < end && bytes[at].is_ascii_whitespace() {
        at += 1;
    }
    at
}

/// The type between the brace at `from` and its match (nested braces counted), before `end`.
fn braced(bytes: &[u8], from: usize, end: usize) -> Option<(usize, usize)> {
    if bytes.get(from) != Some(&b'{') {
        return None;
    }
    let mut depth = 0usize;
    for (i, b) in bytes.iter().enumerate().take(end).skip(from) {
        match b {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some((from + 1, i));
                }
            }
            _ => {}
        }
    }
    None
}

/// A type written without braces: up to white space outside brackets (`typeof` read with what
/// follows it).
fn bare(bytes: &[u8], from: usize, end: usize) -> Option<(usize, usize)> {
    let mut at = from;
    if bytes.get(from..from + 7) == Some(b"typeof ".as_slice()) {
        at = skip_space(bytes, from + 7, end);
    }
    let mut depth = 0usize;
    while at < end {
        match bytes[at] {
            b'(' | b'[' | b'<' | b'{' => depth += 1,
            b')' | b']' | b'>' | b'}' => depth = depth.saturating_sub(1),
            b if b.is_ascii_whitespace() && depth == 0 => break,
            _ => {}
        }
        at += 1;
    }
    (at > from).then_some((from, at))
}

/// Each `import('s')` type in `text[from..to]`, with the first name after it.
fn import_types(
    text: &str,
    from: usize,
    to: usize,
    at: &dyn Fn(usize) -> u32,
    found: &mut Vec<Named>,
) {
    let bytes = text.as_bytes();
    let mut i = from;
    while i + 6 <= to {
        let word = text.get(i..i + 6) == Some("import")
            && (i == 0 || !is_name_byte(bytes[i - 1]))
            && !bytes.get(i + 6).is_some_and(|b| is_name_byte(*b));
        if !word {
            i += 1;
            continue;
        }
        let open = skip_space(bytes, i + 6, to);
        if bytes.get(open) != Some(&b'(') {
            i += 6;
            continue;
        }
        let quote_at = skip_space(bytes, open + 1, to);
        let Some((specifier, close)) = quoted(text, quote_at, to) else {
            i += 6;
            continue;
        };
        // Past the arguments (an attributes object may follow the name).
        let mut depth = 1usize;
        let mut j = open + 1;
        while j < to && depth > 0 {
            match bytes[j] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            j += 1;
        }
        let member = (bytes.get(j) == Some(&b'.'))
            .then(|| {
                let name_end = (j + 1..to).find(|&k| !is_name_byte(bytes[k])).unwrap_or(to);
                text.get(j + 1..name_end)
                    .filter(|n| !n.is_empty())
                    .map(str::to_string)
            })
            .flatten();
        let start = typeof_before(text, i).unwrap_or(i);
        // What follows the specifier inside the parentheses: `, { with: … }`.
        let options = text
            .get(close..j.saturating_sub(1))
            .map(str::trim)
            .and_then(|o| o.strip_prefix(','))
            .map(str::trim)
            .filter(|o| !o.is_empty())
            .map(str::to_string);
        found.push(Named {
            specifier,
            literal: at(quote_at),
            start: at(start),
            import_type: Some(member),
            names: Vec::new(),
            options,
        });
        i = close.max(i + 6);
    }
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

/// Where `typeof` stands right before the `import` at `i`.
fn typeof_before(text: &str, i: usize) -> Option<usize> {
    let before = text.get(..i)?.trim_end();
    let start = before.len().checked_sub(6)?;
    (before.get(start..) == Some("typeof")
        && (start == 0 || !is_name_byte(text.as_bytes()[start - 1])))
    .then_some(start)
}

/// The string literal (single or double quoted, on one line) at `at`, and the offset after it.
fn quoted(text: &str, at: usize, to: usize) -> Option<(String, usize)> {
    let quote = *text.as_bytes().get(at)?;
    if quote != b'\'' && quote != b'"' {
        return None;
    }
    let rest = text.get(at + 1..to)?;
    let close = rest.find([quote as char, '\n'])?;
    if rest.as_bytes().get(close) != Some(&quote) {
        return None;
    }
    Some((rest[..close].to_string(), at + 1 + close + 1))
}

/// An `@import` tag: `@import { a, b as c } from 's'`, `@import d from 's'`, `@import * as ns
/// from 's'` (the clause may span lines; never `@import type`).
fn import_tag(text: &str, from: usize, end: usize, at: &dyn Fn(usize) -> u32) -> Option<Named> {
    let body = text.get(from..end)?;
    let clause_end = body.find(" from")?;
    let clause = body[..clause_end].trim();
    if clause.is_empty() || clause.starts_with("type ") || clause == "type" {
        return None;
    }
    let mut names = Vec::new();
    let (default, braces) = match clause.find('{') {
        Some(open) => (
            clause[..open].trim().trim_end_matches(',').trim(),
            Some(&clause[open..]),
        ),
        None => (clause, None),
    };
    if !default.is_empty() && !default.starts_with('*') {
        names.push("default".to_string());
    }
    if let Some(braces) = braces {
        let inner = braces
            .trim_start_matches('{')
            .split('}')
            .next()
            .unwrap_or_default();
        for item in inner.split(',') {
            let item = item.trim().trim_start_matches('*').trim();
            if let Some(imported) = item.split_whitespace().next() {
                names.push(imported.to_string());
            }
        }
    }
    let quote_at = from + clause_end + " from".len();
    let quote_at = skip_space(text.as_bytes(), quote_at, end);
    let (specifier, _) = quoted(text, quote_at, end)?;
    Some(Named {
        specifier,
        literal: at(quote_at),
        start: at(from),
        import_type: None,
        names,
        options: None,
    })
}

#[cfg(test)]
mod tests {
    /// The types a JavaScript module's `@typedef` and `@callback` tags declare at its top, in the
    /// order the binder binds them, as stock eess 8595143 lists them (finding 5793,
    /// `.harness-data/l8/p5793.mjs`): a function declaration's first, then the others, the file
    /// end's last, each at its tag's line; none in a function body, none in a comment the parser
    /// attaches to nothing. Before, none was read.
    #[test]
    fn a_module_s_top_level_typedefs_are_read_in_the_binder_s_order() {
        let text = [
            "/** @typedef {import('../lib/td').TD} TD */",
            "/** @typedef {number} Used */",
            "/**",
            " * @typedef {object} Shape",
            " * @property {number} p",
            " */",
            "/**",
            " * @callback Cb",
            " * @param {number} x",
            " */",
            "export const d = 1",
            "/** @typedef {string} Late */",
            "export function f() { /** @typedef {number} Inner */ return 1 }",
            "export const e = 1 /** @typedef {number} NotAttached */",
            "export const g = 2",
            "/** text first",
            " * @typedef {number} Second",
            " */",
            "export const h = 3",
            "/** @typedef {number} AtEnd */",
            "",
        ]
        .join("\n");
        let allocator = oxc_allocator::Allocator::default();
        let kind = oxc_span::SourceType::from_path("main.js").unwrap();
        let parsed = oxc_parser::Parser::new(&allocator, &text, kind).parse();
        let lines: Vec<(String, usize)> = super::typedefs(&parsed.program, &text)
            .into_iter()
            .map(|t| (t.name, text[..t.at as usize].matches('\n').count() + 1))
            .collect();
        let expected = [
            ("Late", 12),
            ("TD", 1),
            ("Used", 2),
            ("Shape", 4),
            ("Cb", 8),
            ("Second", 17),
            ("AtEnd", 20),
        ];
        assert_eq!(lines, expected.map(|(n, l)| (n.to_string(), l)).to_vec());
    }

    /// The specifiers [`super::named`] reads of a JavaScript file's text.
    fn named(text: &str) -> Vec<String> {
        let allocator = oxc_allocator::Allocator::default();
        let kind = oxc_span::SourceType::from_path("main.js").unwrap();
        let parsed = oxc_parser::Parser::new(&allocator, text, kind).parse();
        super::named(&parsed.program, text)
            .into_iter()
            .map(|n| n.specifier)
            .collect()
    }

    /// Where TypeScript 5.9.3's parser attaches a JSDoc comment, as measured: a statement's, a
    /// member's, a `case`'s and the file end's only after a line break; a parameter's, a
    /// function's, a parenthesized expression's and a declaration's on the line before too; never
    /// an identifier's, a literal's or a call's.
    #[test]
    fn a_jsdoc_comment_names_a_module_where_typescript_attaches_it() {
        let j = |n: u32| format!("/** @type {{import('./m{n}').T}} */");
        let nl = |n: u32| format!("\n{}\n", j(n));
        let cases = [
            (format!("{} const a = 1", j(1)), true),
            (format!("function f() {{ {} const a = 1 }}", j(2)), false),
            (format!("function f() {{{}const a = 1 }}", nl(3)), true),
            (format!("const o = {{ {} a: 1 }}", j(4)), false),
            (format!("const o = {{{}a: 1 }}", nl(5)), true),
            (format!("class C {{{}m() {{}} }}", nl(6)), true),
            (format!("const v = {} (1)", j(7)), true),
            (format!("const v = [{} () => 1]", j(8)), true),
            (format!("function f({} p) {{}}", j(9)), true),
            (format!("let a = 1, {} b = 2", j(10)), true),
            (format!("foo({}x)", nl(11)), false),
            (format!("const v = {}1", nl(12)), false),
            (format!("switch (1) {{{}case 1: break }}", nl(13)), true),
            (format!("switch (1) {{{}default: break }}", nl(14)), false),
            (format!("const a = 1{}", nl(15)), true),
            (format!("const a = 1 {}", j(16)), false),
            (format!("function f() {{ const q = 1; {} }}", j(17)), false),
        ];
        for (text, attached) in cases {
            let found = named(&text);
            assert_eq!(!found.is_empty(), attached, "{text}");
        }
    }

    /// The tags whose type TypeScript parses, as measured: a type between braces after a type tag
    /// (a parameter's before or after its name; a property's only in a `@typedef` of an object in a
    /// comment with no `@type`: `m11` is not, as TypeScript 5.9.3 reads it), without braces
    /// after `@type`, `@satisfies`, `@this` and `@enum`; an `@import` tag's module; never a
    /// description's text, an unknown tag's, `@extends`'s or a template literal.
    #[test]
    fn the_tags_typescript_parses_a_type_of_name_their_modules() {
        let text = [
            "/** @param {import('./m1').A} a @returns {import('./m2').B} */",
            "/**",
            " * text @type {import('./m3').C} calls import('./m4') later",
            " * @param a {import('./m5').D}",
            " * @type import('./m6').E",
            " * @returns import('./m7').F",
            " * @extends {import('./m8').G}",
            " * @foo {import('./m9').H}",
            " * @property {import('./m10').I} p",
            " * @typedef {object} T",
            " * @property {import('./m11').J} q",
            " * @type {import(`./m12`).K}",
            " * @import { L, M as N } from './m13'",
            " * @import * as ns from './m14'",
            " * @import type { O } from './m15'",
            " */",
            "function f(a) {}",
            "",
        ]
        .join("\n");
        assert_eq!(
            named(&text),
            ["./m1", "./m2", "./m3", "./m5", "./m6", "./m13", "./m14"]
        );
        let allocator = oxc_allocator::Allocator::default();
        let kind = oxc_span::SourceType::from_path("main.js").unwrap();
        let parsed = oxc_parser::Parser::new(&allocator, &text, kind).parse();
        let found = super::named(&parsed.program, &text);
        let of = |specifier: &str| found.iter().find(|n| n.specifier == specifier).unwrap();
        assert_eq!(of("./m1").import_type, Some(Some("A".to_string())));
        assert_eq!(of("./m13").import_type, None);
        assert_eq!(of("./m13").names, ["L", "M"]);
        assert!(of("./m14").names.is_empty());
    }

    /// A `@typedef` of an object takes its `@property` tags' types, where its comment has no
    /// `@type` tag, as TypeScript 5.9.3 reads them.
    #[test]
    fn a_typedef_s_properties_name_their_modules_as_typescript_reads_them() {
        let text = [
            "/** @typedef {object} T1\n * @property {import('./m1').A} p */",
            "const a1 = 1",
            "/**\n * @typedef {object} T4\n * @property {import('./m4').A} p\n * @type {number}\n */",
            "const a4 = 1",
            "/**\n * @typedef T6\n * @property {import('./m6').A} p\n */",
            "const a6 = 1",
            "/**\n * @typedef {string} T7\n * @property {import('./m7').A} p\n */",
            "const a7 = 1",
            "/**\n * @typedef {object} T8\n * @prop {import('./m8').A} p\n */",
            "const a8 = 1",
            "",
        ]
        .join("\n");
        assert_eq!(named(&text), ["./m1", "./m6", "./m8"]);
    }
}
