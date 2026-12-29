//! `importsTestRunner(file)` of eess-ts's `cli/commands/doctor.ts` (finding 6004): whether a rule
//! file that could not be loaded imports a test runner, which decides `doctor`'s test-runner
//! sentence. Stock builds a ts-morph project of the file's text alone (as a `.ts` file, whatever its
//! extension) and asks `getImportStringLiterals()`, TypeScript's `sourceFile.imports`: the module
//! name of each top-level import, `export … from` and `import x = require(…)` (and of those in the
//! body of a `declare module '…'` or `declare global` of a file that is not a module), and, anywhere,
//! a dynamic `import()` whose first argument is a string or a template with no substitution, and an
//! import type (`typeof import('…')`). A name that is a runner (or a subpath of one) counts unless
//! its declaration is a type-only `import type` or `export type`. TypeScript reads no `require()`
//! of a `.ts` file. A file it cannot read answers no.
//!
//! The same, of oxc's parse of the text. Where oxc stops at a syntax error, TypeScript's recovery
//! decides what it parsed, which this does not mirror: a file whose text cannot name a runner (no
//! runner's name in it, escapes read) answers no; one whose statements before the error import one
//! answers yes; any other is declined by why (finding 6049).
#![expect(
    clippy::disallowed_types,
    reason = "it reads a rule file up to its syntax error, and asks `fatal_error` for each"
)]
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Declaration, Expression, ImportMeta, ImportOrExportKind, ModuleDeclaration, Program, Statement,
    TSImportType, TSModuleReference,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::SourceType;

/// `TEST_RUNNERS` of `doctor.ts`: the runners whose import makes a test runtime own the process.
const TEST_RUNNERS: [&str; 9] = [
    "vitest",
    "jest",
    "@jest/globals",
    "node:test",
    "mocha",
    "bun:test",
    "ava",
    "uvu",
    "tap",
];

/// `isTestRunner(specifier)`: a runner's name, or a subpath of one (`vitest/config`). Read of the
/// value's WTF-8 bytes, so a lone surrogate after `vitest/` is still a subpath, as in JavaScript.
fn is_test_runner(specifier: &[u8]) -> bool {
    TEST_RUNNERS.into_iter().any(|name| {
        specifier
            .strip_prefix(name.as_bytes())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(b"/"))
    })
}

/// `importsTestRunner(file)` of the file at `path`: `fs.readFileSync(file, 'utf8')` (a file it
/// cannot read answers no; bytes that are not UTF-8 read as U+FFFD, as Node decodes them).
/// `Err`: why it is not answered (finding 6049).
pub fn file_imports_test_runner(path: &Path) -> Result<bool, String> {
    let Ok(bytes) = std::fs::read(path) else {
        return Ok(false);
    };
    imports_test_runner(&String::from_utf8_lossy(&bytes))
}

/// `importsTestRunner` of a rule file's text. `Err`: why it is not answered.
pub fn imports_test_runner(text: &str) -> Result<bool, String> {
    if !may_name_a_runner(text) {
        return Ok(false);
    }
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, text, SourceType::ts()).parse();
    if !parsed.fatal_error {
        // An error oxc recovers from is a check of what it parsed (`with` in a module, `import x =
        // require` in a namespace, `module '…'` without `declare`): the tree is TypeScript's.
        return Ok(imports_one(&parsed.program, true));
    }
    let error_at = parsed
        .diagnostics
        .errors()
        .flat_map(|e| e.labels.iter().map(oxc_span::LabeledSpan::offset))
        .min()
        .map_or(text.len(), |at| usize::try_from(at).unwrap_or(text.len()));
    if statements_before(text, error_at) {
        return Ok(true);
    }
    Err(
        "a rule file that does not parse names a test runner after the statements before its \
         syntax error: whether it imports one is TypeScript's recovery, which this engine does not \
         make (finding 6049)"
            .to_string(),
    )
}

/// Whether the statements of `text` before the line that holds `error_at` import a runner: the
/// longest prefix that ends at a line's start at or before it and oxc parses whole (what a
/// TypeScript parse of the whole text parses of those statements too). Imports in a `declare
/// module` body are not counted: whether the file is a module depends on what follows.
fn statements_before(text: &str, error_at: usize) -> bool {
    let mut end = text[..error_at.min(text.len())]
        .rfind('\n')
        .map_or(0, |at| at + 1);
    while end > 0 {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &text[..end], SourceType::ts()).parse();
        if !parsed.fatal_error {
            return imports_one(&parsed.program, false);
        }
        end = text[..end - 1].rfind('\n').map_or(0, |at| at + 1);
    }
    false
}

/// Whether the text, its escapes read (`\u…`, `\x…`, an octal escape, a line continuation, any
/// other escaped character), holds a runner's name: a string or a template whose value is one holds
/// it, so a text without one imports no runner whatever TypeScript parses of it.
fn may_name_a_runner(text: &str) -> bool {
    let named = |t: &str| TEST_RUNNERS.into_iter().any(|name| t.contains(name));
    named(text) || (text.contains('\\') && named(&unescaped(text)))
}

/// The text with every escape sequence read as a string literal reads it, left to right.
fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(e) = chars.next() else { break };
        match e {
            'u' => {
                let mut digits = String::new();
                if chars.peek() == Some(&'{') {
                    chars.next();
                    while let Some(d) = chars.next_if(char::is_ascii_hexdigit) {
                        digits.push(d);
                    }
                    chars.next_if_eq(&'}');
                } else {
                    for _ in 0..4 {
                        if let Some(d) = chars.next_if(char::is_ascii_hexdigit) {
                            digits.push(d);
                        }
                    }
                }
                let read = u32::from_str_radix(&digits, 16)
                    .ok()
                    .and_then(char::from_u32);
                out.push(read.unwrap_or('\u{FFFD}'));
            }
            'x' => {
                let mut digits = String::new();
                for _ in 0..2 {
                    if let Some(d) = chars.next_if(char::is_ascii_hexdigit) {
                        digits.push(d);
                    }
                }
                let read = u32::from_str_radix(&digits, 16)
                    .ok()
                    .and_then(char::from_u32);
                out.push(read.unwrap_or('x'));
            }
            '0'..='7' => {
                let mut value = e.to_digit(8).unwrap_or_default();
                let most = if e <= '3' { 2 } else { 1 };
                for _ in 0..most {
                    if let Some(d) = chars.next_if(|d| ('0'..='7').contains(d)) {
                        value = value * 8 + d.to_digit(8).unwrap_or_default();
                    }
                }
                out.push(char::from_u32(value).unwrap_or('\u{FFFD}'));
            }
            '\r' => {
                chars.next_if_eq(&'\n');
            }
            '\n' | '\u{2028}' | '\u{2029}' => {}
            other => out.push(other),
        }
    }
    out
}

/// Whether the program imports a runner, as `getImportStringLiterals()` and the declaration's
/// `isTypeOnly()` read it; `ambient`: the bodies of a `declare module '…'` and a `declare global`
/// of a file that is not a module are read too.
fn imports_one(program: &Program, ambient: bool) -> bool {
    let mut found = Found::default();
    found.visit_program(program);
    if found.runner {
        return true;
    }
    let module = found.import_meta || program.body.iter().any(is_module_indicator);
    program.body.iter().any(|statement| match statement {
        Statement::TSExternalModuleDeclaration(m) if ambient && m.declare && !module => m
            .body
            .as_ref()
            .is_some_and(|body| body.body.iter().any(module_reference)),
        Statement::TSGlobalDeclaration(g) if ambient && g.declare && !module => {
            g.body.body.iter().any(module_reference)
        }
        other => module_reference(other),
    })
}

/// `collectModuleReferences` of one statement: an import or `export … from` that is not type-only,
/// or an `import x = require(…)` (type-only or not), of a runner.
fn module_reference(statement: &Statement) -> bool {
    let runner = |kind: ImportOrExportKind, name: &[u8]| {
        kind != ImportOrExportKind::Type && is_test_runner(name)
    };
    match statement {
        Statement::ImportDeclaration(d) => runner(d.import_kind, d.source.value.as_bytes()),
        Statement::ExportAllDeclaration(d) => runner(d.export_kind, d.source.value.as_bytes()),
        Statement::ExportFromDeclaration(d) => runner(d.export_kind, d.source.value.as_bytes()),
        Statement::TSImportEqualsDeclaration(d) => required(&d.module_reference),
        Statement::ExportDeclaration(d) => match &d.declaration {
            Declaration::TSImportEqualsDeclaration(d) => required(&d.module_reference),
            _ => false,
        },
        _ => false,
    }
}

/// `import x = require('…')` of a runner.
fn required(reference: &TSModuleReference) -> bool {
    match reference {
        TSModuleReference::ExternalModuleReference(r) => {
            is_test_runner(r.expression.value.as_bytes())
        }
        _ => false,
    }
}

/// `isAnExternalModuleIndicatorNode`: a top-level import, export or `import x = require(…)`.
fn is_module_indicator(statement: &Statement) -> bool {
    match statement {
        Statement::TSImportEqualsDeclaration(d) => {
            matches!(
                d.module_reference,
                TSModuleReference::ExternalModuleReference(_)
            )
        }
        other => other
            .as_module_declaration()
            .is_some_and(|m| !matches!(m, ModuleDeclaration::TSNamespaceExportDeclaration(_))),
    }
}

/// What is read of the whole tree: a dynamic `import()` or an import type of a runner, and whether
/// it holds `import.meta` (which makes the file a module).
#[derive(Default)]
struct Found {
    runner: bool,
    import_meta: bool,
}

impl<'a> Visit<'a> for Found {
    fn visit_import_expression(&mut self, it: &oxc_ast::ast::ImportExpression<'a>) {
        let named = match &it.source {
            Expression::StringLiteral(s) => is_test_runner(s.value.as_bytes()),
            Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
                .quasis
                .first()
                .and_then(|q| q.value.cooked)
                .is_some_and(|cooked| is_test_runner(cooked.as_bytes())),
            _ => false,
        };
        self.runner |= named;
        walk::walk_import_expression(self, it);
    }

    fn visit_ts_import_type(&mut self, it: &TSImportType<'a>) {
        self.runner |= is_test_runner(it.source.value.as_bytes());
        walk::walk_ts_import_type(self, it);
    }

    fn visit_import_meta(&mut self, _: &ImportMeta) {
        self.import_meta = true;
    }
}

#[cfg(test)]
mod tests;
