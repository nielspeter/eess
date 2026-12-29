//! The declarations at a file's top that it exports by naming them, with no `export` before each
//! (bug 1180).
use std::collections::HashSet;

use oxc_ast::ast::*;
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;

/// The names in `export { a }`, `export default a` and `export = a`, and of `commonjs`: what
/// `module.exports = a` and `exports.a = a` name ([`super::commonjs::Read::named`]).
pub(super) fn names(
    program: &Program,
    scoping: &Scoping,
    commonjs: &[SymbolId],
) -> HashSet<String> {
    let mut names = written(program);
    names.extend(
        commonjs
            .iter()
            .filter(|symbol| scoping.symbol_scope_id(**symbol) == scoping.root_scope_id())
            .map(|symbol| scoping.symbol_name(*symbol).to_string()),
    );
    names
}

/// [`names`] of a program read with no semantic model, which a CommonJS module's are read by.
pub(crate) fn exported_names(program: &Program, path: &str) -> HashSet<String> {
    let commonjs = crate::project::is_javascript(path)
        && !program
            .body
            .iter()
            .any(super::module_kind::indicates_module);
    if !commonjs {
        return written(program);
    }
    let scoping = oxc_semantic::SemanticBuilder::new()
        .build(program)
        .semantic
        .into_scoping();
    let named = super::commonjs::exports(program, &scoping, &[]).named;
    names(program, &scoping, &named)
}

/// The symbols an `export = a` names, and those of `commonjs`.
pub(super) fn assigned(program: &Program, scoping: &Scoping, commonjs: &[SymbolId]) -> Vec<u32> {
    let written = program.body.iter().filter_map(|statement| match statement {
        Statement::TSExportAssignment(e) => match &e.expression {
            Expression::Identifier(local) => {
                scoping.get_reference(local.reference_id()).symbol_id()
            }
            _ => None,
        },
        _ => None,
    });
    written
        .chain(commonjs.iter().copied())
        .map(super::exports::symbol_number)
        .collect()
}

fn written(program: &Program) -> HashSet<String> {
    let mut names = HashSet::new();
    for statement in &program.body {
        match statement {
            Statement::ExportNamedDeclaration(e) => {
                for specifier in &e.specifiers {
                    if let ModuleExportName::IdentifierReference(local) = &specifier.local {
                        names.insert(local.name.as_str().to_string());
                    }
                }
            }
            Statement::ExportDefaultDeclaration(e) => {
                if let ExportDefaultDeclarationKind::Identifier(local) = &e.declaration {
                    names.insert(local.name.as_str().to_string());
                }
            }
            Statement::TSExportAssignment(e) => {
                if let Expression::Identifier(local) = &e.expression {
                    names.insert(local.name.as_str().to_string());
                }
            }
            _ => {}
        }
    }
    names
}
