//! Whether TypeScript reads a file as a module (finding 5790).
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};

/// Whether TypeScript reads the file as a module: the checker gives an import of it the file's
/// symbol (`resolveExternalModule`), and eess-ts's edge names the file only then; a script has no
/// symbol, and an import of it names no file (finding 5790). ts-morph makes its files with no
/// `setExternalModuleIndicator`, so the compiler's own detection decides, whatever
/// `moduleDetection` and the file's extension say (`isFileProbablyExternalModule`, measured): a
/// top-level import, export, `export =`, `import x = require()` or declaration with `export`, or
/// `import.meta`; in a JavaScript file a CommonJS form too (`commonJsModuleIndicator`): an
/// assignment to `exports.x` or `module.exports`, `Object.defineProperty(exports, …)`, or a call of
/// `require` with one argument, anywhere in the file. A JSON file is a module.
pub(crate) fn is_external_module(
    path: &str,
    program: &Program,
    import_meta: bool,
    javascript: bool,
) -> bool {
    if path.ends_with(".json") || import_meta {
        return true;
    }
    let indicated = program.body.iter().any(indicates_module);
    if indicated || !javascript {
        return indicated;
    }
    let mut common = CommonJs(false);
    common.visit_program(program);
    common.0
}

/// A top-level statement that makes the file an ES module (`isAnExternalModuleIndicatorNode`): an
/// import, an export, `export =`, `import x = require()`.
pub(super) fn indicates_module(statement: &Statement) -> bool {
    match statement {
        Statement::ImportDeclaration(_)
        | Statement::ExportAllDeclaration(_)
        | Statement::ExportDefaultDeclaration(_)
        | Statement::ExportDeclaration(_)
        | Statement::ExportNamedDeclaration(_)
        | Statement::ExportFromDeclaration(_)
        | Statement::TSExportAssignment(_) => true,
        Statement::TSImportEqualsDeclaration(import) => matches!(
            import.module_reference,
            TSModuleReference::ExternalModuleReference(_)
        ),
        _ => false,
    }
}

/// Whether a declaration file exports each declaration at its top as if `export` stood before it (bug
/// 1165), as TypeScript's binder has it (`setExportContextFlag`): the file is a module, and has no
/// `export { … }`, no `export * from`, no `export =` and no `export default` of an expression. An
/// `import x = N.y` is an alias, which only its own `export` exports.
pub(crate) fn exports_what_it_declares(declaration_file: bool, program: &Program) -> bool {
    declaration_file
        && program.body.iter().any(indicates_module)
        && !program.body.iter().any(says_what_is_exported)
}

/// An export declaration or an export assignment, as the binder tells them
/// (`hasExportDeclarations`): not a declaration with `export` or `export default` before it.
pub(super) fn says_what_is_exported(statement: &Statement) -> bool {
    match statement {
        Statement::ExportNamedDeclaration(_)
        | Statement::ExportFromDeclaration(_)
        | Statement::ExportAllDeclaration(_)
        | Statement::TSExportAssignment(_) => true,
        Statement::ExportDefaultDeclaration(export) => !matches!(
            export.declaration,
            ExportDefaultDeclarationKind::FunctionDeclaration(_)
                | ExportDefaultDeclarationKind::ClassDeclaration(_)
                | ExportDefaultDeclarationKind::TSInterfaceDeclaration(_)
        ),
        _ => false,
    }
}

/// Whether a JavaScript file has a CommonJS form (the binder's `setCommonJsModuleIndicator`).
struct CommonJs(bool);

/// `exports`, or `module.exports`.
fn is_exports(expression: &Expression) -> bool {
    match expression.without_parentheses() {
        Expression::Identifier(id) => id.name == "exports",
        Expression::StaticMemberExpression(member) => {
            member.property.name == "exports"
                && matches!(&member.object, Expression::Identifier(id) if id.name == "module")
        }
        _ => false,
    }
}

impl<'a> Visit<'a> for CommonJs {
    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        if it.operator == AssignmentOperator::Assign {
            // `exports.x =`, `module.exports.x =`, `exports['x'] =`, and `module.exports =`.
            let object = match &it.left {
                AssignmentTarget::StaticMemberExpression(member) => {
                    if member.property.name == "exports"
                        && matches!(&member.object, Expression::Identifier(id) if id.name == "module")
                    {
                        self.0 = true;
                    }
                    Some(&member.object)
                }
                AssignmentTarget::ComputedMemberExpression(member) => Some(&member.object),
                _ => None,
            };
            if object.is_some_and(is_exports) {
                self.0 = true;
            }
        }
        walk::walk_assignment_expression(self, it);
    }
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        match &it.callee {
            Expression::Identifier(callee)
                if callee.name == "require" && it.arguments.len() == 1 =>
            {
                self.0 = true;
            }
            Expression::StaticMemberExpression(callee)
                if callee.property.name == "defineProperty"
                    && matches!(&callee.object, Expression::Identifier(id) if id.name == "Object")
                    && it.arguments.len() == 3
                    && matches!(
                        it.arguments.get(1),
                        Some(Argument::StringLiteral(_) | Argument::NumericLiteral(_))
                    )
                    && it
                        .arguments
                        .first()
                        .and_then(Argument::as_expression)
                        .is_some_and(is_exports) =>
            {
                self.0 = true;
            }
            _ => {}
        }
        walk::walk_call_expression(self, it);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn module(path: &str, text: &str) -> bool {
        let allocator = oxc_allocator::Allocator::default();
        let kind = oxc_span::SourceType::from_path(path).unwrap_or_default();
        let parsed = oxc_parser::Parser::new(&allocator, text, kind).parse();
        is_external_module(
            path,
            &parsed.program,
            !parsed.module_record.import_metas.is_empty(),
            kind.is_javascript(),
        )
    }

    /// The forms finding 5790 measured against stock eess 8595143 (`.harness-data/l8/p5790.mjs`):
    /// a module where stock's edge names the file, a script where it names none.
    #[test]
    fn a_file_is_a_module_as_typescript_s_own_detection_reads_it() {
        for (path, text) in [
            ("a.ts", "const u = import.meta.url\n"),
            ("a.ts", "import q = require('./rels')\n"),
            ("a.ts", "const e = 1\nexport = e\n"),
            ("a.ts", "export {}\n"),
            ("a.ts", "export const a = 1\n"),
            ("a.d.ts", "export declare const d: number\n"),
            ("a.ts", "export { a } from './a'\n"),
            ("a.ts", "export * from './a'\n"),
            ("a.ts", "export default 1\n"),
            ("a.ts", "export import A = B.C\n"),
            ("a.js", "exports.x = 1\n"),
            ("a.js", "const q = require('./rels')\n"),
            (
                "a.js",
                "Object.defineProperty(exports, 'x', { value: 1 })\n",
            ),
            ("a.js", "module.exports = 1\n"),
            ("a.json", "{ \"a\": 1 }\n"),
        ] {
            assert!(module(path, text), "{path}: {text}");
        }
        for (path, text) in [
            ("a.d.ts", "declare const rel: number\n"),
            ("a.ts", "const rels = 1\n"),
            (
                "a.ts",
                "declare function require(s: string): unknown\nconst r = require('./rels')\n",
            ),
            ("a.mts", "const m = 1\n"),
            ("a.d.mts", "declare const dm: number\n"),
            ("a.cts", "const c = 1\n"),
            (
                "a.d.ts",
                "export as namespace Foo\ndeclare const y: number\n",
            ),
            ("a.d.ts", "declare module 'zz' { export const z: number }\n"),
            ("a.ts", "namespace K { export const k = 1 }\n"),
            ("a.ts", ""),
            ("a.js", "const p = 1\n"),
            ("a.js", "this.x = 1\n"),
        ] {
            assert!(!module(path, text), "{path}: {text}");
        }
    }

    /// Bug 1165: the forms asked of TypeScript's checker (`getExportsOfModule`), each beside a
    /// declaration without `export`.
    #[test]
    fn a_declaration_file_exports_what_it_declares_unless_it_says_what() {
        let exports = |declaration_file: bool, text: &str| {
            let allocator = oxc_allocator::Allocator::default();
            let text = format!("{text}\ndeclare function g(): void\n");
            let kind = oxc_span::SourceType::d_ts();
            let parsed = oxc_parser::Parser::new(&allocator, &text, kind).parse();
            exports_what_it_declares(declaration_file, &parsed.program)
        };
        for text in [
            "export declare const z: 1",
            "import { x } from './b.js'",
            "import type { x } from './b.js'",
            "import './b.js'",
            "import b = require('./b.js')",
            "export import q = N.x",
            "export default function f(): void",
            "export default class {}",
            "export default interface I {}",
            "export as namespace Lib\nexport declare const z: 1",
        ] {
            assert!(exports(true, text), "{text}");
            assert!(!exports(false, text), "{text}");
        }
        for text in [
            "",
            "import q = N.x",
            "export as namespace Lib",
            "declare module 'x' { export const z: 1 }",
            "export {}",
            "export { g }",
            "export { x } from './b.js'",
            "export type { x } from './b.js'",
            "export * from './b.js'",
            "export * as ns from './b.js'",
            "export = g",
            "export default g",
            "export declare const z: 1\nexport {}",
        ] {
            assert!(!exports(true, text), "{text}");
        }
    }
}
