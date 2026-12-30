//! What a file exports with no `export` before it: the declarations it names (bug 1180), and the names of
//! its export table that no `export` writes (bug 1186).
use std::collections::HashSet;

use oxc_ast::ast::*;
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolId;

impl super::Facts {
    /// The names the file exports that no `export` or `import` declaration of it writes, each with its
    /// line, in the order TypeScript's binder enters them: a CommonJS module's (finding 5826), a
    /// JavaScript module's JSDoc types (finding 5793), and the members of the namespace it is by
    /// `export =` (finding 5792).
    ///
    /// `members`: with those of the one value the module is (`export = N`, `module.exports = f`). An
    /// `export *` hands none of them on (TypeScript refuses it, TS2498; 0.16.0 hands on the name
    /// `export=`, finding 5857, which nothing can import), and none is the module's default export.
    pub(crate) fn names_without_export(&self, members: bool) -> impl Iterator<Item = (&str, u32)> {
        let commonjs = self
            .commonjs
            .iter()
            .filter(move |export| {
                members
                    || !matches!(
                        export.form,
                        super::CommonJsForm::Expando | super::CommonJsForm::Static { .. }
                    )
            })
            .map(|export| (export.name.as_str(), export.line));
        let typedefs = self
            .typedefs
            .iter()
            .map(|(name, line)| (name.as_str(), *line));
        let assigned = self
            .assigned_members
            .iter()
            .filter(move |_| members)
            .map(|(name, _, line)| (name.as_str(), *line));
        commonjs.chain(typedefs).chain(assigned)
    }
}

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

#[cfg(test)]
mod tests {
    /// Bug 1186: the names no `export` writes, with the members of the one value the module is and
    /// without them, as 0.16.0's `getExportedDeclarations()` has them.
    #[test]
    fn the_names_no_export_writes_are_a_module_s_own_and_its_value_s() {
        let names = |file: &str, text: &str| {
            let facts =
                super::super::read_held(file, text.to_string(), &super::super::Matchers::none());
            let of = |members| {
                facts
                    .names_without_export(members)
                    .map(|(name, line)| format!("{name}@{line}"))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            (of(true), of(false))
        };
        for (file, text, all, handed_on) in [
            (
                "/a.js",
                "exports.a = 1\nexports.default = 2\n",
                "a@1 default@2",
                "a@1 default@2",
            ),
            (
                "/a.js",
                "class K { static s = 1 }\nmodule.exports = K\nexports.a = 1\n",
                "s@1 a@3",
                "a@3",
            ),
            (
                "/a.js",
                "/** @typedef {{ a: 1 }} T */\nexport const q = 1\n",
                "T@1",
                "T@1",
            ),
            (
                "/a.ts",
                "declare namespace N {\n  type T = 1\n  function f(): void\n}\nexport = N\n",
                "f@3 T@2",
                "",
            ),
            (
                "/a.ts",
                "namespace N {\n  export enum E { A }\n  const b = 1\n}\nexport = N\n",
                "E@2",
                "",
            ),
            (
                "/a.ts",
                "declare namespace N {\n  export { a, b as x }\n  const a: 1, b: 1\n}\nexport = N\n",
                "a@2 x@2",
                "",
            ),
            (
                "/a.ts",
                "declare namespace N {\n  const a: 1, b: 2\n  class C {}\n  namespace M {}\n}\nexport = N\n",
                "a@2 b@2 C@3 M@4",
                "",
            ),
            ("/a.ts", "exports.a = 1\nexport const q = 1\n", "", ""),
        ] {
            assert_eq!(
                names(file, text),
                (all.to_string(), handed_on.to_string()),
                "{text}"
            );
        }
    }
}
