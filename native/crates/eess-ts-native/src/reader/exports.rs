//! What a module exports and imports, and the uses of its namespaces: one walk of the module
//! ([`module_tables`]), read into the reader's facts.
use super::*;

/// The export and import tables of one file, read at the top level only.
struct ExportCollector<'s> {
    scoping: &'s oxc_semantic::Scoping,
    line_starts: &'s [u32],
    /// The line of the export statement being read.
    statement: u32,
    exports: Vec<Export>,
    imports: Vec<ImportBinding>,
    namespaces: std::collections::HashSet<u32>,
    /// The names `import x = require()` binds: a namespace, its export anchored at the import.
    required: std::collections::HashSet<u32>,
    namespace_uses: Vec<(u32, Vec<String>)>,
    type_expression_uses: Vec<TypeUse>,
    /// Names bound to the namespace of a dynamic `import()`, with its specifier.
    dynamic_namespaces: Vec<(u32, String)>,
    /// Member reads on a name not known to be a namespace where they were read.
    deferred: Vec<(u32, Vec<String>)>,
    depth: u32,
    /// How many exported functions lead the list: the compiler lists a file's functions first.
    hoisted: usize,
    /// The declared name of each exported local symbol.
    local_names: Vec<(u32, String)>,
    /// Type aliases of a whole module (`type M = typeof import('s')`): the alias and `s`.
    module_aliases: Vec<(u32, String)>,
    /// Where an `import('s')` sits in a form read here (bound, destructured, its member read,
    /// awaited for nothing): the start of each.
    consumed: std::collections::HashSet<u32>,
    /// How many references of each symbol are the object of a member read or a destructuring.
    member_refs: std::collections::HashMap<u32, usize>,
    /// Each module whose value goes where only the checker follows it (finding 3851), and where.
    escaped: Vec<(String, u32)>,
    /// How many references of each module alias a binding's annotation is.
    alias_uses: std::collections::HashMap<u32, usize>,
    /// Imported names a pattern is annotated with (handed on where one is a module's alias).
    escaped_aliases: Vec<(u32, u32)>,
    /// Names holding modules in an object (`const mods = { a: await import('s') }`): the name, the
    /// key, `s` and where the `import` is (finding 5778).
    object_holders: Vec<(u32, String, String, u32)>,
    /// Functions returning a module (`const lazy = () => import('s')`): the name, `s` and where
    /// the `import` is (finding 5778).
    function_holders: Vec<(u32, String, u32)>,
    /// Per holder, the references read through it (`mods.a.f`, `(await lazy()).f`), by where.
    holder_reads: std::collections::HashMap<u32, std::collections::HashSet<u32>>,
    /// Names annotated with an imported type: the name and the import's symbol.
    typed_by_import: Vec<(u32, u32)>,
    /// The names a pattern annotated with an imported type takes: the import's symbol and each.
    typed_members: Vec<(u32, String)>,
    /// How many references of each imported name a binding's annotation is.
    import_annotations: std::collections::HashMap<u32, usize>,
    /// `import M = r.N`: the alias, the root's symbol and the members after it (finding 5791).
    entity_aliases: Vec<(u32, u32, Vec<String>)>,
    /// The names a destructuring of a namespace binds: each, the namespace and its members.
    destructured: Vec<(u32, u32, Vec<String>)>,
    /// A JavaScript file: a `require('s')` of the global `require` imports `s` (finding 5826).
    javascript: bool,
    /// Names bound to a `require()` by an assignment, not a declaration (finding 5857).
    assigned_requires: Vec<u32>,
    /// What each name of the file that is another leads to ([`super::leads`]).
    leads: super::leads::Leads,
    /// Whether a declaration at the file's top is exported with no `export` before it (bug 1165).
    exports_what_it_declares: bool,
}

/// The module a binding's annotation says it is: `typeof import('s')` or a local alias of it, or
/// an imported type, which is one where it is an exported alias of a module (finding 5778).
enum ModuleType {
    Named(String),
    Imported(u32),
}

pub(super) fn symbol_number(symbol: oxc_syntax::symbol::SymbolId) -> u32 {
    oxc_index::Idx::index(symbol) as u32
}

impl ExportCollector<'_> {
    fn line(&self, offset: u32) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }
    fn local(&mut self, id: &BindingIdentifier) {
        self.local_names
            .push((symbol_number(id.symbol_id()), id.name.as_str().to_string()));
        self.exports.push(Export {
            name: id.name.as_str().to_string(),
            local: Some(symbol_number(id.symbol_id())),
            from: None,
            imported: None,
            line: self.statement,
            declaration: true,
            written_mode: None,
        });
    }
    /// A declaration the file exports as its own, whose statement starts at `start`.
    fn declaration(&mut self, declaration: &Declaration, start: u32) {
        let start = match declaration {
            Declaration::ClassDeclaration(c) => c
                .decorators
                .iter()
                .map(|d| d.span.start)
                .min()
                .map_or(start, |d| d.min(start)),
            _ => start,
        };
        self.statement = self.line(start);
        match declaration {
            Declaration::VariableDeclaration(v) => {
                for declarator in &v.declarations {
                    // A variable is anchored at its own declarator.
                    self.statement = self.line(declarator.span.start);
                    self.pattern(&declarator.id);
                }
            }
            Declaration::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    self.local(id);
                    if let Some(export) = self.exports.pop() {
                        self.exports.insert(self.hoisted, export);
                        self.hoisted += 1;
                    }
                }
            }
            Declaration::ClassDeclaration(c) => {
                if let Some(id) = &c.id {
                    self.local(id);
                }
            }
            Declaration::TSTypeAliasDeclaration(t) => self.local(&t.id),
            Declaration::TSInterfaceDeclaration(t) => self.local(&t.id),
            Declaration::TSEnumDeclaration(t) => self.local(&t.id),
            Declaration::TSNamespaceDeclaration(t) => self.local(&t.id),
            Declaration::TSImportEqualsDeclaration(t) => self.local(&t.id),
            _ => {}
        }
    }
    fn pattern(&mut self, pattern: &BindingPattern) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => self.local(id),
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    self.pattern(&property.value);
                }
            }
            BindingPattern::ArrayPattern(array) => {
                for element in array.elements.iter().flatten() {
                    self.pattern(element);
                }
            }
            BindingPattern::AssignmentPattern(assignment) => self.pattern(&assignment.left),
        }
    }
    fn symbol_of(&self, reference: &IdentifierReference) -> Option<u32> {
        self.scoping
            .get_reference(reference.reference_id())
            .symbol_id()
            .map(symbol_number)
    }
    /// Whether a symbol names a module namespace: an import (which may turn out to be one), or
    /// the namespace a dynamic `import()` gives.
    fn is_namespace(&self, symbol: u32) -> bool {
        self.namespaces.contains(&symbol)
            || self.dynamic_namespaces.iter().any(|(s, _)| *s == symbol)
            || self.typed_by_import.iter().any(|(s, _)| *s == symbol)
    }
    /// The module a type annotation says a binding is (finding 3851): `typeof import('s')`, or
    /// an alias of it.
    fn module_type(&mut self, annotation: Option<&TSTypeAnnotation>) -> Option<ModuleType> {
        match &annotation?.type_annotation {
            TSType::TSTypeQuery(query) => match &query.expr_name {
                TSTypeQueryExprName::TSImportType(import)
                    if import.qualifier.is_none() && import.type_arguments.is_none() =>
                {
                    import
                        .source
                        .value
                        .as_str()
                        .map(|s| ModuleType::Named(s.to_string()))
                }
                _ => None,
            },
            TSType::TSTypeReference(reference) if reference.type_arguments.is_none() => {
                let TSTypeName::IdentifierReference(name) = &reference.type_name else {
                    return None;
                };
                let symbol = self.symbol_of(name)?;
                if let Some(source) = self
                    .module_aliases
                    .iter()
                    .find(|(alias, _)| *alias == symbol)
                    .map(|(_, source)| source.clone())
                {
                    *self.alias_uses.entry(symbol).or_default() += 1;
                    return Some(ModuleType::Named(source));
                }
                let imported = self
                    .imports
                    .iter()
                    .any(|b| b.symbol == symbol && !b.namespace && !b.require);
                imported.then(|| {
                    *self.import_annotations.entry(symbol).or_default() += 1;
                    ModuleType::Imported(symbol)
                })
            }
            _ => None,
        }
    }
    /// A binding annotated as a module ([`ModuleType`]): a name bound to it, or a pattern.
    fn bind_typed(&mut self, pattern: &BindingPattern, module: ModuleType) {
        match module {
            ModuleType::Named(source) => self.bind_namespace(pattern, &source),
            ModuleType::Imported(import) => match pattern {
                BindingPattern::BindingIdentifier(id) => {
                    self.typed_by_import
                        .push((symbol_number(id.symbol_id()), import));
                }
                // `{ a, b }: M`: each name it takes, where every one is named; else the module
                // is handed on, if it is one.
                other => {
                    let names: Option<Vec<String>> = match other {
                        BindingPattern::ObjectPattern(object) if object.rest.is_none() => object
                            .properties
                            .iter()
                            .map(|p| match &p.key {
                                PropertyKey::StaticIdentifier(key) => {
                                    Some(key.name.as_str().to_string())
                                }
                                _ => None,
                            })
                            .collect(),
                        _ => None,
                    };
                    match names {
                        Some(names) => self
                            .typed_members
                            .extend(names.into_iter().map(|n| (import, n))),
                        None => {
                            let line = self.line(oxc_span::GetSpan::span(other).start);
                            self.escaped_aliases.push((import, line));
                        }
                    }
                }
            },
        }
    }
    /// A member read of `object`: a name read so hands its module on to nothing, and
    /// `(await import('s')).a` reads the module where it is.
    fn member_read(&mut self, object: &Expression) {
        if let Expression::Identifier(root) = object
            && let Some(symbol) = self.symbol_of(root)
        {
            *self.member_refs.entry(symbol).or_default() += 1;
        }
        if let Some(import) = awaited_import(object) {
            self.consumed.insert(import.span.start);
        }
    }
    /// In a JavaScript file, `const m = require('s')` binds `m` to the module as an import of it
    /// does, and `const { a } = require('s')` reads `a` of it (finding 5826).
    fn required_declarator(&mut self, it: &VariableDeclarator) {
        if self.javascript
            && let Some(init) = &it.init
            && let Some(source) = require_source(init)
        {
            match &it.id {
                BindingPattern::BindingIdentifier(id) => {
                    self.bind_required(symbol_number(id.symbol_id()), source);
                }
                BindingPattern::ObjectPattern(object) => {
                    for property in &object.properties {
                        if let Some(key) = property.key.static_name()
                            && let Some(key) = key.as_str()
                        {
                            self.type_expression_uses.push(TypeUse {
                                specifier: source.clone(),
                                member: key.to_string(),
                                through: Through::Require,
                                written_mode: None,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
    }
    /// `require('s').a` in a JavaScript file reads `a` of `s` (finding 5826).
    fn required_read(&mut self, object: &Expression, path: &[String]) {
        if self.javascript
            && let Some(source) = require_source(object)
            && let Some(first) = path.first()
        {
            self.type_expression_uses.push(TypeUse {
                specifier: source,
                member: first.clone(),
                through: Through::Require,
                written_mode: None,
            });
        }
    }
    /// `m`, bound to what a `require('s')` gives in a JavaScript file (finding 5826).
    fn bind_required(&mut self, symbol: u32, specifier: String) {
        self.namespaces.insert(symbol);
        self.required.insert(symbol);
        self.imports.push(ImportBinding {
            symbol,
            specifier,
            imported: None,
            namespace: true,
            written_mode: None,
            require: true,
        });
    }
    /// A module value that goes where this reader does not follow it.
    fn escape(&mut self, source: &str, offset: u32) {
        let line = self.line(offset);
        self.escaped.push((source.to_string(), line));
    }
    /// A name that holds modules where the checker follows them (finding 5778): an object whose
    /// properties are awaited `import()`s (`const mods = { a: await import('s') }`), or a function
    /// that returns an `import()` (`const lazy = () => import('s')`). Each such `import()` is the
    /// holder's, read through it (`mods.a.f`, `(await lazy()).f`); a holder read otherwise hands
    /// its modules on ([`module_tables`]).
    fn holder(&mut self, symbol: u32, init: &Expression) {
        match init.without_parentheses() {
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    let ObjectPropertyKind::ObjectProperty(property) = property else {
                        continue;
                    };
                    if property.method || property.shorthand || property.kind != PropertyKind::Init
                    {
                        continue;
                    }
                    let (Some(key), Some(import)) =
                        (property.key.static_name(), awaited_import(&property.value))
                    else {
                        continue;
                    };
                    if let (Some(key), Some(source)) = (key.as_str(), import_source(import)) {
                        self.consumed.insert(import.span.start);
                        self.object_holders.push((
                            symbol,
                            key.to_string(),
                            source,
                            import.span.start,
                        ));
                    }
                }
            }
            Expression::ArrowFunctionExpression(arrow) => {
                if let Some(import) = arrow.get_expression().and_then(as_import)
                    && let Some(source) = import_source(import)
                {
                    self.consumed.insert(import.span.start);
                    self.function_holders
                        .push((symbol, source, import.span.start));
                }
            }
            _ => {}
        }
    }
    /// What a binding of the namespace `import(source)` gives uses: a name bound to all of it is
    /// a namespace whose members are read later; an object pattern uses each name it takes.
    fn bind_namespace(&mut self, pattern: &BindingPattern, source: &str) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => self
                .dynamic_namespaces
                .push((symbol_number(id.symbol_id()), source.to_string())),
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    if let PropertyKey::StaticIdentifier(key) = &property.key {
                        self.type_expression_uses.push(TypeUse {
                            specifier: source.to_string(),
                            member: key.name.as_str().to_string(),
                            through: Through::Bound,
                            written_mode: None,
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

/// The specifier of `require('s')` in a JavaScript file, `s` written as a literal: a `require` the
/// file declares itself is one too (measured, finding 5826).
pub(super) fn require_source(expression: &Expression) -> Option<String> {
    let Expression::CallExpression(call) = expression.without_parentheses() else {
        return None;
    };
    let Expression::Identifier(callee) = &call.callee else {
        return None;
    };
    if callee.name != "require" || call.arguments.len() != 1 {
        return None;
    }
    literal_text(call.arguments.first()?.as_expression()?)
}

/// The text of a string, or of a template with no substitution: what a specifier or a key is
/// written as.
pub(super) fn literal_text(expression: &Expression) -> Option<String> {
    match expression {
        Expression::StringLiteral(s) => s.value.as_str().map(str::to_string),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
            .quasis
            .first()
            .and_then(|q| q.value.cooked.as_ref())
            .and_then(|c| c.as_str())
            .map(str::to_string),
        _ => None,
    }
}

/// The specifier of `import('s')` when it is written as a literal.
pub(super) fn import_source(import: &ImportExpression) -> Option<String> {
    literal_text(&import.source)
}

/// The `import('s')` an expression is, through parentheses.
fn as_import<'e, 'a>(expression: &'e Expression<'a>) -> Option<&'e ImportExpression<'a>> {
    match expression.without_parentheses() {
        Expression::ImportExpression(import) => Some(import),
        _ => None,
    }
}

/// The `import('s')` an expression awaits, through parentheses: `await import('s')`.
pub(super) fn awaited_import<'e, 'a>(
    expression: &'e Expression<'a>,
) -> Option<&'e ImportExpression<'a>> {
    match expression.without_parentheses() {
        Expression::AwaitExpression(awaited) => as_import(&awaited.argument),
        _ => None,
    }
}

/// The key of `m['k']` or ``m[`k`]``, written as a literal: a member the checker reads as `m.k`
/// (finding 5791).
pub(super) fn literal_key(member: &ComputedMemberExpression) -> Option<String> {
    literal_text(&member.expression)
}

impl<'a> Visit<'a> for ExportCollector<'_> {
    fn visit_statement(&mut self, it: &Statement<'a>) {
        if self.depth == 0
            && self.exports_what_it_declares
            && let Some(declaration) = it.as_declaration()
            && !matches!(declaration, Declaration::TSImportEqualsDeclaration(_))
        {
            self.declaration(declaration, oxc_span::GetSpan::span(it).start);
        }
        walk::walk_statement(self, it);
    }
    fn visit_export_declaration(&mut self, it: &ExportDeclaration<'a>) {
        if self.depth == 0 {
            self.declaration(&it.declaration, it.span.start);
        }
        walk::walk_export_declaration(self, it);
    }
    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        if self.depth == 0 {
            // `export default` of a named thing is that thing; of anything else, the file's
            // own default, which `local: None` with no `from` stands for.
            let local = match &it.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                    f.id.as_ref().map(|id| symbol_number(id.symbol_id()))
                }
                ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                    c.id.as_ref().map(|id| symbol_number(id.symbol_id()))
                }
                ExportDefaultDeclarationKind::Identifier(reference) => self.symbol_of(reference),
                _ => None,
            };
            let line = self.line(it.span.start);
            // A default that is a bare expression is marked: nothing can refer to it by search.
            let declared = matches!(
                &it.declaration,
                ExportDefaultDeclarationKind::FunctionDeclaration(_)
                    | ExportDefaultDeclarationKind::ClassDeclaration(_)
                    | ExportDefaultDeclarationKind::Identifier(_)
            );
            let imported = if declared {
                None
            } else {
                Some("=".to_string())
            };
            self.exports.push(Export {
                name: "default".to_string(),
                local,
                from: None,
                imported,
                line,
                declaration: false,
                written_mode: None,
            });
        }
        walk::walk_export_default_declaration(self, it);
    }
    fn visit_export_named_declaration(&mut self, it: &ExportNamedDeclaration<'a>) {
        if self.depth == 0 {
            for specifier in &it.specifiers {
                let local = match &specifier.local {
                    ModuleExportName::IdentifierReference(reference) => self.symbol_of(reference),
                    _ => None,
                };
                if let (Some(symbol), ModuleExportName::IdentifierReference(reference)) =
                    (local, &specifier.local)
                {
                    self.local_names
                        .push((symbol, reference.name.as_str().to_string()));
                }
                // A local export is anchored where the name is declared.
                let line = match &specifier.local {
                    ModuleExportName::IdentifierReference(reference) => self
                        .scoping
                        .get_reference(reference.reference_id())
                        .symbol_id()
                        // ...unless the name is an import: then the export itself carries it
                        // (an `import x = require()` is the declaration stock finds).
                        .filter(|symbol| {
                            let symbol = symbol_number(*symbol);
                            !self.namespaces.contains(&symbol) || self.required.contains(&symbol)
                        })
                        .map_or(self.line(specifier.span.start), |symbol| {
                            self.line(self.scoping.symbol_span(symbol).start)
                        }),
                    _ => self.line(specifier.span.start),
                };
                self.exports.push(Export {
                    name: export_name(&specifier.exported),
                    local,
                    from: None,
                    imported: None,
                    line,
                    declaration: false,
                    written_mode: None,
                });
            }
        }
        walk::walk_export_named_declaration(self, it);
    }
    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        if self.depth == 0
            && let Some(source) = it.source.value.as_str()
        {
            let written_mode = type_only_mode(it.export_kind.is_type(), it.with_clause.as_deref());
            for specifier in &it.specifiers {
                self.exports.push(Export {
                    name: export_name(&specifier.exported),
                    local: None,
                    from: Some(source.to_string()),
                    imported: Some(export_name(&specifier.local)),
                    line: self.line(specifier.span.start),
                    declaration: false,
                    written_mode,
                });
            }
        }
    }
    fn visit_export_all_declaration(&mut self, it: &ExportAllDeclaration<'a>) {
        if self.depth == 0
            && let Some(source) = it.source.value.as_str()
        {
            let name = it.exported.as_ref().map_or("*".to_string(), export_name);
            let line = self.line(it.span.start);
            self.exports.push(Export {
                name,
                local: None,
                from: Some(source.to_string()),
                imported: Some("*".to_string()),
                line,
                declaration: false,
                written_mode: type_only_mode(it.export_kind.is_type(), it.with_clause.as_deref()),
            });
        }
    }
    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        // In a JavaScript file a constant is what a `require()` or an object gives (bug 1197).
        if !self.javascript {
            self.leads.declarator(it, self.scoping);
        }
        self.required_declarator(it);
        // `const m: typeof import('s')` (or an alias of it) binds `m` to that module.
        if let Some(module) = self.module_type(it.type_annotation.as_deref()) {
            self.bind_typed(&it.id, module);
        }
        if let (BindingPattern::BindingIdentifier(id), None, Some(init)) =
            (&it.id, &it.type_annotation, &it.init)
        {
            self.holder(symbol_number(id.symbol_id()), init);
            // `const m = mods.a`: `m` is the module the holder keeps under `a`.
            if let Expression::StaticMemberExpression(member) = init.without_parentheses()
                && let Expression::Identifier(root) = &member.object
                && let Some(symbol) = self.symbol_of(root)
                && let Some((_, _, source, _)) = self
                    .object_holders
                    .iter()
                    .find(|(s, key, ..)| *s == symbol && key == member.property.name.as_str())
                    .cloned()
            {
                self.dynamic_namespaces
                    .push((symbol_number(id.symbol_id()), source));
                self.holder_reads
                    .entry(symbol)
                    .or_default()
                    .insert(root.span.start);
            }
        }
        // `const { a, b } = ns`, where `ns` is imported, uses `a` and `b` of it.
        if let (Some(Expression::Identifier(root)), BindingPattern::ObjectPattern(_)) =
            (&it.init, &it.id)
            && let Some(symbol) = self.symbol_of(root)
        {
            *self.member_refs.entry(symbol).or_default() += 1;
        }
        if let (Some(Expression::Identifier(root)), BindingPattern::ObjectPattern(object)) =
            (&it.init, &it.id)
            && let Some(symbol) = self.symbol_of(root)
            && self.is_namespace(symbol)
        {
            self.destructure(symbol, &[], object);
        }
        // `const { a, b } = await import('s')` uses `a` and `b` of that module, and
        // `const m = await import('s')` binds `m` to it, unless a type annotation says what `m`
        // is. (`const { a } = import('s')` reads a promise; its old reading is kept.)
        if let Some(init) = &it.init {
            let direct = match init {
                Expression::ImportExpression(import) => Some((&**import, false)),
                _ => awaited_import(init).map(|import| (import, true)),
            };
            if let Some((import, awaited)) = direct
                && let Some(source) = import_source(import)
            {
                // A promise held in a name is not read here: it escapes.
                let held = matches!(&it.id, BindingPattern::BindingIdentifier(_))
                    && !awaited
                    && it.type_annotation.is_none();
                if !held {
                    self.consumed.insert(import.span.start);
                }
                match &it.id {
                    BindingPattern::ObjectPattern(_) => self.bind_namespace(&it.id, &source),
                    BindingPattern::BindingIdentifier(_)
                        if awaited && it.type_annotation.is_none() =>
                    {
                        self.bind_namespace(&it.id, &source)
                    }
                    _ => {}
                }
            }
            // `const [a, { B }] = await Promise.all([import('a'), import('b')])`: each
            // element binds the module at its place.
            if let BindingPattern::ArrayPattern(array) = &it.id
                && it.type_annotation.is_none()
                && let Expression::AwaitExpression(awaited) = init.without_parentheses()
                && let Expression::CallExpression(call) = awaited.argument.without_parentheses()
                && let Expression::StaticMemberExpression(callee) = &call.callee
                && callee.property.name == "all"
                && let Expression::Identifier(promise) = &callee.object
                && promise.name == "Promise"
                && self.symbol_of(promise).is_none()
                && let Some(Argument::ArrayExpression(list)) = call.arguments.first()
            {
                for (pattern, element) in array.elements.iter().zip(&list.elements) {
                    if let (Some(pattern), Some(element)) = (pattern, element.as_expression())
                        && let Some(import) = as_import(element)
                        && let Some(source) = import_source(import)
                    {
                        self.consumed.insert(import.span.start);
                        self.bind_namespace(pattern, &source);
                    }
                }
            }
        }
        walk::walk_variable_declarator(self, it);
    }
    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        // `m = require('s')` in a JavaScript file binds `m` as its declaration would (finding
        // 5826); the write is no use of the module.
        if self.javascript
            && it.operator == AssignmentOperator::Assign
            && let AssignmentTarget::AssignmentTargetIdentifier(target) = &it.left
            && let Some(symbol) = self.symbol_of(target)
            && let Some(source) = require_source(&it.right)
        {
            *self.member_refs.entry(symbol).or_default() += 1;
            if !self.imports.iter().any(|b| b.symbol == symbol) {
                self.bind_required(symbol, source);
                self.assigned_requires.push(symbol);
            }
        }
        walk::walk_assignment_expression(self, it);
    }
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        // `import('s').then((m) => m.a)` and `.then(({ a }) => a)`: the callback's first
        // parameter is the module.
        if let Expression::StaticMemberExpression(callee) = &it.callee
            && callee.property.name == "then"
            && let Some(import) = as_import(&callee.object)
            && let Some(source) = import_source(import)
        {
            let parameter = match it.arguments.first() {
                Some(Argument::ArrowFunctionExpression(f)) => Some(f.params.items.first()),
                Some(Argument::FunctionExpression(f)) => Some(f.params.items.first()),
                _ => None,
            };
            // A callback this reader reads takes the module; anything else escapes with it.
            if parameter.is_some() {
                self.consumed.insert(import.span.start);
            }
            if let Some(Some(parameter)) = parameter
                && parameter.type_annotation.is_none()
            {
                self.bind_namespace(&parameter.pattern, &source);
            }
        }
        // `lazy().then((m) => m.a)`: the module the holder `lazy` returns (finding 5778).
        if let Expression::StaticMemberExpression(callee) = &it.callee
            && callee.property.name == "then"
            && let Expression::CallExpression(call) = callee.object.without_parentheses()
            && call.arguments.is_empty()
            && let Expression::Identifier(holder) = &call.callee
            && let Some(symbol) = self.symbol_of(holder)
            && let Some((_, source, _)) = self
                .function_holders
                .iter()
                .find(|(s, ..)| *s == symbol)
                .cloned()
        {
            let parameter = match it.arguments.first() {
                Some(Argument::ArrowFunctionExpression(f)) => f.params.items.first(),
                Some(Argument::FunctionExpression(f)) => f.params.items.first(),
                _ => None,
            };
            if let Some(parameter) = parameter
                && parameter.type_annotation.is_none()
            {
                self.bind_namespace(&parameter.pattern, &source);
                self.holder_reads
                    .entry(symbol)
                    .or_default()
                    .insert(holder.span.start);
            }
        }
        walk::walk_call_expression(self, it);
    }
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        // An import inside `declare module 'x' { … }` is not resolved by the compiler here.
        if self.depth > 0 {
            return;
        }
        let Some(source) = it.source.value.as_str() else {
            return;
        };
        let written_mode = type_only_mode(it.import_kind.is_type(), it.with_clause.as_deref());
        for specifier in it.specifiers.iter().flatten() {
            let (symbol, imported, namespace) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(s) => {
                    (s.local.symbol_id(), Some(export_name(&s.imported)), false)
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                    (s.local.symbol_id(), None, false)
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                    (s.local.symbol_id(), None, true)
                }
            };
            let symbol = symbol_number(symbol);
            // Any imported name may turn out to be a module: `export * as z` imported as `z`.
            self.namespaces.insert(symbol);
            self.imports.push(ImportBinding {
                symbol,
                specifier: source.to_string(),
                imported,
                namespace,
                written_mode,
                require: false,
            });
        }
    }
    fn visit_ts_import_equals_declaration(&mut self, it: &TSImportEqualsDeclaration<'a>) {
        self.leads.import_equals(it, self.scoping);
        // `import x = require('s')` binds `x` to the module's namespace (finding 5766), resolved
        // as a `require` is; one inside `declare module 'x' { … }` is not resolved here.
        if self.depth == 0
            && let TSModuleReference::ExternalModuleReference(reference) = &it.module_reference
            && let Some(source) = reference.expression.value.as_str()
        {
            let symbol = symbol_number(it.id.symbol_id());
            self.namespaces.insert(symbol);
            self.required.insert(symbol);
            self.imports.push(ImportBinding {
                symbol,
                specifier: source.to_string(),
                imported: None,
                namespace: true,
                written_mode: None,
                require: true,
            });
        }
        // `import M = r.N` and `import M = r`: `M` is what the entity names, a module where `r` is a
        // namespace and `N` one of its modules (finding 5791).
        if self.depth == 0 {
            let mut path = Vec::new();
            let mut name = match &it.module_reference {
                TSModuleReference::IdentifierReference(root) => {
                    // The root named whole is read as its members are.
                    if let Some(symbol) = self.symbol_of(root) {
                        *self.member_refs.entry(symbol).or_default() += 1;
                    }
                    None
                }
                TSModuleReference::QualifiedName(name) => Some(&**name),
                TSModuleReference::ExternalModuleReference(_) => return,
            };
            let mut root = match &it.module_reference {
                TSModuleReference::IdentifierReference(root) => Some(&**root),
                _ => None,
            };
            while let Some(qualified) = name {
                path.insert(0, qualified.right.name.as_str().to_string());
                match &qualified.left {
                    TSTypeName::QualifiedName(inner) => name = Some(inner),
                    TSTypeName::IdentifierReference(left) => {
                        root = Some(left);
                        name = None;
                    }
                    TSTypeName::ThisExpression(_) => return,
                }
            }
            if let Some(symbol) = root.and_then(|r| self.symbol_of(r)) {
                let alias = symbol_number(it.id.symbol_id());
                self.namespaces.insert(alias);
                self.entity_aliases.push((alias, symbol, path));
            }
        }
        walk::walk_ts_import_equals_declaration(self, it);
    }
    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        self.member_read(&it.object);
        self.chain(vec![it.property.name.as_str().to_string()], &it.object);
        walk::walk_static_member_expression(self, it);
    }
    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        // `m[key]` reads a member of `m`; the checker follows a computed key no further, but for
        // one written as a literal, which it reads as `m.key` (finding 5791).
        self.member_read(&it.object);
        if let Some(key) = literal_key(it) {
            self.chain(vec![key], &it.object);
        }
        walk::walk_computed_member_expression(self, it);
    }
    fn visit_ts_type_operator(&mut self, it: &TSTypeOperator<'a>) {
        // `keyof typeof m` names the module's export names, no export: the module goes nowhere.
        if it.operator == TSTypeOperatorOperator::Keyof
            && let TSType::TSTypeQuery(query) = &it.type_annotation
            && let TSTypeQueryExprName::IdentifierReference(root) = &query.expr_name
            && let Some(symbol) = self.symbol_of(root)
        {
            *self.member_refs.entry(symbol).or_default() += 1;
        }
        walk::walk_ts_type_operator(self, it);
    }
    fn visit_ts_as_expression(&mut self, it: &TSAsExpression<'a>) {
        // `m as T` is a value of another type: the checker follows no export of `m` through it.
        if let Expression::Identifier(root) = it.expression.without_parentheses()
            && let Some(symbol) = self.symbol_of(root)
        {
            *self.member_refs.entry(symbol).or_default() += 1;
        }
        walk::walk_ts_as_expression(self, it);
    }
    fn visit_expression_statement(&mut self, it: &ExpressionStatement<'a>) {
        // `import('s')` or `await import('s')` for its effect alone: the module goes nowhere.
        let import = match it.expression.without_parentheses() {
            Expression::ImportExpression(import) => Some(&**import),
            other => awaited_import(other),
        };
        if let Some(import) = import {
            self.consumed.insert(import.span.start);
        }
        walk::walk_expression_statement(self, it);
    }
    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        if !self.consumed.contains(&it.span.start)
            && let Some(source) = import_source(it)
        {
            self.escape(&source, it.span.start);
        }
        walk::walk_import_expression(self, it);
    }
    fn visit_formal_parameter(&mut self, it: &FormalParameter<'a>) {
        // `(m: typeof import('s')) => m.a`: the parameter is that module (finding 3851).
        if let Some(module) = self.module_type(it.type_annotation.as_deref()) {
            self.bind_typed(&it.pattern, module);
        }
        walk::walk_formal_parameter(self, it);
    }
    fn visit_ts_type_alias_declaration(&mut self, it: &TSTypeAliasDeclaration<'a>) {
        if let TSType::TSTypeQuery(query) = &it.type_annotation
            && let TSTypeQueryExprName::TSImportType(import) = &query.expr_name
            && import.qualifier.is_none()
            && import.type_arguments.is_none()
            && let Some(source) = import.source.value.as_str()
        {
            let alias = symbol_number(it.id.symbol_id());
            if !self.module_aliases.iter().any(|(a, _)| *a == alias) {
                self.module_aliases.push((alias, source.to_string()));
            }
        }
        walk::walk_ts_type_alias_declaration(self, it);
    }
    fn visit_ts_qualified_name(&mut self, it: &TSQualifiedName<'a>) {
        if let TSTypeName::IdentifierReference(root) = &it.left
            && let Some(symbol) = self.symbol_of(root)
        {
            *self.member_refs.entry(symbol).or_default() += 1;
        }
        let mut path = vec![it.right.name.as_str().to_string()];
        let mut left = &it.left;
        loop {
            match left {
                TSTypeName::QualifiedName(inner) => {
                    path.insert(0, inner.right.name.as_str().to_string());
                    left = &inner.left;
                }
                TSTypeName::IdentifierReference(root) => {
                    if let Some(symbol) = self.symbol_of(root)
                        && self.namespaces.contains(&symbol)
                    {
                        self.namespace_uses.push((symbol, path));
                    }
                    break;
                }
                _ => break,
            }
        }
        walk::walk_ts_qualified_name(self, it);
    }
    fn visit_ts_import_type(&mut self, it: &TSImportType<'a>) {
        if let (Some(source), Some(qualifier)) = (it.source.value.as_str(), &it.qualifier) {
            let mut first = qualifier;
            let name = loop {
                match first {
                    TSImportTypeQualifier::Identifier(id) => break id.name.as_str().to_string(),
                    TSImportTypeQualifier::QualifiedName(q) => first = &q.left,
                }
            };
            self.type_expression_uses.push(TypeUse {
                specifier: source.to_string(),
                member: name,
                through: Through::Type,
                written_mode: import_type_mode(it.options.as_deref()),
            });
        }
        walk::walk_ts_import_type(self, it);
    }
    fn visit_ts_external_module_declaration(&mut self, it: &TSExternalModuleDeclaration<'a>) {
        self.depth += 1;
        walk::walk_ts_external_module_declaration(self, it);
        self.depth -= 1;
    }
    fn visit_ts_namespace_declaration(&mut self, it: &TSNamespaceDeclaration<'a>) {
        self.depth += 1;
        walk::walk_ts_namespace_declaration(self, it);
        self.depth -= 1;
    }
    fn visit_ts_global_declaration(&mut self, it: &TSGlobalDeclaration<'a>) {
        self.depth += 1;
        walk::walk_ts_global_declaration(self, it);
        self.depth -= 1;
    }
}

impl ExportCollector<'_> {
    /// A member chain read of `object` (`path` the members after it): the whole chain down to its
    /// root, `z.core.x` is `z` then `core`, `x`, and a key written as a literal is a member
    /// (`z['core'].x`, finding 5791).
    fn chain(&mut self, mut path: Vec<String>, object: &Expression) {
        let mut object = object;
        loop {
            match object {
                Expression::StaticMemberExpression(inner) => {
                    path.insert(0, inner.property.name.as_str().to_string());
                    object = &inner.object;
                }
                Expression::ComputedMemberExpression(inner) => {
                    let Some(key) = literal_key(inner) else {
                        break;
                    };
                    path.insert(0, key);
                    object = &inner.object;
                }
                Expression::Identifier(root) => {
                    if let Some(symbol) = self.symbol_of(root) {
                        // `mods.a.f`: `f` of the module the holder keeps under `a`.
                        let held = path.get(1).and_then(|member| {
                            self.object_holders
                                .iter()
                                .find(|(s, key, ..)| *s == symbol && Some(key) == path.first())
                                .map(|(_, _, source, _)| (source.clone(), member.clone()))
                        });
                        // `mods.n`, a key that keeps no module, hands none on.
                        let keeps = |key: &String| {
                            self.object_holders
                                .iter()
                                .any(|(s, k, ..)| *s == symbol && k == key)
                        };
                        if self.object_holders.iter().any(|(s, ..)| *s == symbol)
                            && path.first().is_some_and(|key| !keeps(key))
                        {
                            self.holder_reads
                                .entry(symbol)
                                .or_default()
                                .insert(root.span.start);
                        }
                        if let Some((specifier, member)) = held {
                            self.type_expression_uses.push(TypeUse {
                                specifier,
                                member,
                                through: Through::Bound,
                                written_mode: None,
                            });
                            self.holder_reads
                                .entry(symbol)
                                .or_default()
                                .insert(root.span.start);
                        }
                        if self.is_namespace(symbol) {
                            self.namespace_uses.push((symbol, path));
                        } else {
                            // The name may be bound further down: to a dynamic import, or by an
                            // import, which is hoisted (finding 5879).
                            self.deferred.push((symbol, path));
                        }
                    }
                    break;
                }
                // `(await import('s')).a` reads `a` of that module, and `(await lazy()).a` of
                // the one `lazy` returns.
                other => {
                    if let Expression::AwaitExpression(awaited) = other.without_parentheses()
                        && let Expression::CallExpression(call) =
                            awaited.argument.without_parentheses()
                        && call.arguments.is_empty()
                        && let Expression::Identifier(callee) = &call.callee
                        && let Some(symbol) = self.symbol_of(callee)
                        && let Some((_, source, _)) =
                            self.function_holders.iter().find(|(s, ..)| *s == symbol)
                        && let Some(first) = path.first()
                    {
                        self.type_expression_uses.push(TypeUse {
                            specifier: source.clone(),
                            member: first.clone(),
                            through: Through::Call,
                            written_mode: None,
                        });
                        self.holder_reads
                            .entry(symbol)
                            .or_default()
                            .insert(callee.span.start);
                    }
                    self.required_read(other, &path);
                    if let Some(import) = awaited_import(other)
                        && let Some(source) = import_source(import)
                        && let Some(first) = path.into_iter().next()
                    {
                        self.type_expression_uses.push(TypeUse {
                            specifier: source,
                            member: first,
                            through: Through::Call,
                            written_mode: None,
                        });
                    }
                    break;
                }
            }
        }
    }
    /// `const { a, b: { c } } = ns`, where `ns` may be a module's namespace: each member it reads
    /// (`a`, `b.c`), and each name it binds, whose references are the member's (finding 5791).
    fn destructure(&mut self, symbol: u32, prefix: &[String], object: &ObjectPattern) {
        for property in &object.properties {
            let Some(key) = property.key.static_name() else {
                continue;
            };
            let Some(key) = key.as_str() else {
                continue;
            };
            let mut path = prefix.to_vec();
            path.push(key.to_string());
            self.namespace_uses.push((symbol, path.clone()));
            match &property.value {
                BindingPattern::BindingIdentifier(id) => {
                    self.destructured
                        .push((symbol_number(id.symbol_id()), symbol, path));
                }
                BindingPattern::AssignmentPattern(assigned) => {
                    if let BindingPattern::BindingIdentifier(id) = &assigned.left {
                        self.destructured
                            .push((symbol_number(id.symbol_id()), symbol, path));
                    }
                }
                BindingPattern::ObjectPattern(inner) => self.destructure(symbol, &path, inner),
                BindingPattern::ArrayPattern(_) => {}
            }
        }
    }
}

impl ExportCollector<'_> {
    /// The modules this file hands on as values, noted as escapes ([`Facts::escaped_modules`],
    /// [`Facts::escaped_aliases`]), and what decides elsewhere: its exported aliases of a whole
    /// module used only as annotations, and the imported names read other than as one.
    fn handed_on(
        &mut self,
        scoping: &oxc_semantic::Scoping,
    ) -> (Vec<(u32, String, u32)>, Vec<u32>) {
        // A name bound to a module (a namespace import, a dynamic import's, a `typeof import`) that
        // is read other than as the object of a member read or a destructuring hands the module on:
        // only the checker follows it from there.
        let bound: Vec<(u32, String)> = self
            .imports
            .iter()
            .filter(|b| b.namespace)
            .map(|b| (b.symbol, b.specifier.clone()))
            .chain(self.dynamic_namespaces.iter().cloned())
            .collect();
        // So does a module alias exported, or named other than as a binding's annotation.
        let exported: std::collections::HashSet<u32> =
            self.exports.iter().filter_map(|e| e.local).collect();
        let references = |symbol: u32| {
            let id = <oxc_syntax::symbol::SymbolId as oxc_index::Idx>::from_usize(symbol as usize);
            (
                scoping.get_resolved_reference_ids(id).len(),
                scoping.symbol_span(id).start,
            )
        };
        let mut exported_aliases = Vec::new();
        for (alias, source) in self.module_aliases.clone() {
            let (all, offset) = references(alias);
            let read = self.alias_uses.get(&alias).copied().unwrap_or(0);
            if all > read {
                self.escape(&source, offset);
            } else if exported.contains(&alias) {
                // What a file that imports it does with it decides (finding 5778).
                exported_aliases.push((alias, source, self.line(offset)));
            }
        }
        // A holder read other than through its modules, or exported, hands them on (finding 5778).
        let holders: Vec<(u32, String, u32)> = self
            .object_holders
            .iter()
            .map(|(symbol, _, source, at)| (*symbol, source.clone(), *at))
            .chain(self.function_holders.iter().cloned())
            .collect();
        for (symbol, source, at) in holders {
            let (all, _) = references(symbol);
            let read = self
                .holder_reads
                .get(&symbol)
                .map_or(0, std::collections::HashSet::len);
            if exported.contains(&symbol) || all > read {
                self.escape(&source, at);
            }
        }
        // A name an imported type annotates, read other than as the object of a member read.
        for (symbol, import) in self.typed_by_import.clone() {
            let (all, offset) = references(symbol);
            let read = self.member_refs.get(&symbol).copied().unwrap_or(0);
            if all > read {
                let line = self.line(offset);
                self.escaped_aliases.push((import, line));
            }
        }
        let unmodeled: Vec<u32> = self
            .imports
            .iter()
            .filter(|b| !b.namespace && !b.require)
            .map(|b| b.symbol)
            .filter(|&symbol| {
                references(symbol).0 > self.import_annotations.get(&symbol).copied().unwrap_or(0)
            })
            .collect();
        for (symbol, source) in bound {
            let id = <oxc_syntax::symbol::SymbolId as oxc_index::Idx>::from_usize(symbol as usize);
            let all = scoping.get_resolved_reference_ids(id).len();
            let read = self.member_refs.get(&symbol).copied().unwrap_or(0);
            if all > read {
                let offset = scoping.symbol_span(id).start;
                self.escape(&source, offset);
            }
        }
        (exported_aliases, unmodeled)
    }
}

/// What each `declare module "x" { … }` of a module augments x with (the compiler's
/// `mergeModuleAugmentation`): the specifier as written, and the names its block exports: every
/// declaration, unless the block says what it exports (`export { … }`), as a declaration file does
/// (`exports_what_it_declares`, bug 1183). In a script such a block declares an ambient module, not an
/// augmentation.
fn augmentations(program: &Program) -> Vec<(String, Vec<String>)> {
    if !program.body.iter().any(Statement::is_module_declaration) {
        return Vec::new();
    }
    program
        .body
        .iter()
        .filter_map(|s| match s {
            Statement::TSExternalModuleDeclaration(m) => {
                let block = m.body.as_deref();
                Some((m.id.value.as_str()?.to_string(), block_exports(block)))
            }
            _ => None,
        })
        .collect()
}

fn block_exports(block: Option<&TSModuleBlock>) -> Vec<String> {
    let Some(block) = block else {
        return Vec::new();
    };
    let explicit = block
        .body
        .iter()
        .any(super::module_kind::says_what_is_exported);
    let mut names = Vec::new();
    for statement in &block.body {
        match statement {
            Statement::ExportDeclaration(e) => declared_names(&e.declaration, &mut names),
            Statement::ExportNamedDeclaration(e) => {
                names.extend(e.specifiers.iter().map(|s| export_name(&s.exported)));
            }
            other if !explicit => {
                if let Some(d) = other.as_declaration() {
                    declared_names(d, &mut names);
                }
            }
            _ => {}
        }
    }
    names
}

fn declared_names(declaration: &Declaration, out: &mut Vec<String>) {
    let mut add = |id: &BindingIdentifier| out.push(id.name.as_str().to_string());
    match declaration {
        Declaration::VariableDeclaration(v) => {
            for declarator in &v.declarations {
                declarator
                    .id
                    .get_binding_identifiers()
                    .into_iter()
                    .for_each(&mut add);
            }
        }
        Declaration::FunctionDeclaration(f) => f.id.iter().for_each(add),
        Declaration::ClassDeclaration(c) => c.id.iter().for_each(add),
        Declaration::TSTypeAliasDeclaration(t) => add(&t.id),
        Declaration::TSInterfaceDeclaration(t) => add(&t.id),
        Declaration::TSEnumDeclaration(t) => add(&t.id),
        Declaration::TSNamespaceDeclaration(t) => add(&t.id),
        _ => {}
    }
}

// ─── Matchers written as data ────────────────────────────────────────────────

/// What the references of the file's first token are ([`FirstToken`]), as stock eess 8595143
/// answers them (finding 5792, `.harness-data/l8/p5792.mjs`, 46 forms).
fn first_token(
    program: &Program,
    scoping: &oxc_semantic::Scoping,
    commonjs: bool,
    binds: bool,
) -> FirstToken {
    let first = program.body.first();
    let directive = program.directives.first();
    if directive
        .is_some_and(|d| first.is_none_or(|s| d.span.start < oxc_span::GetSpan::span(s).start))
    {
        return FirstToken::Referenced;
    }
    let Some(first) = first else {
        return FirstToken::Referenced;
    };
    let declared = |id: Option<&BindingIdentifier>| {
        id.map_or(FirstToken::Unknown("a declaration with no name"), |id| {
            FirstToken::Declared(symbol_number(id.symbol_id()))
        })
    };
    let one_or_none = |count: usize| {
        if count == 1 {
            FirstToken::Referenced
        } else {
            FirstToken::NoSymbol
        }
    };
    match first {
        // `exports['a'] = …` in a CommonJS module: `exports` is the module's own symbol (finding
        // 5826).
        Statement::ExpressionStatement(statement)
            if commonjs && assigns_exports_element(&statement.expression) =>
        {
            FirstToken::ModuleNamed
        }
        Statement::ExpressionStatement(statement) => {
            statement_token(program, scoping, &statement.expression, binds)
        }
        Statement::ImportDeclaration(import) => match &import.specifiers {
            None => FirstToken::Referenced,
            Some(specifiers) => {
                let default = specifiers
                    .iter()
                    .any(|s| matches!(s, ImportDeclarationSpecifier::ImportDefaultSpecifier(_)));
                if default && specifiers.len() > 1 {
                    FirstToken::NoSymbol
                } else {
                    one_or_none(specifiers.len())
                }
            }
        },
        Statement::TSImportEqualsDeclaration(_) | Statement::ExportAllDeclaration(_) => {
            FirstToken::Referenced
        }
        Statement::ExportFromDeclaration(export) => one_or_none(export.specifiers.len()),
        Statement::ExportNamedDeclaration(export) => one_or_none(export.specifiers.len()),
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::VariableDeclaration(_) => FirstToken::NoSymbol,
            Declaration::TSImportEqualsDeclaration(_) => FirstToken::Referenced,
            Declaration::ClassDeclaration(c) if !c.decorators.is_empty() => {
                decorated_export(c, export.span.start)
            }
            declaration => declaration_token(declaration),
        },
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => match &f.id {
                Some(id) => declared(Some(id)),
                None => FirstToken::Default,
            },
            // `@d export default class`: the `@` leads (finding 5827).
            ExportDefaultDeclarationKind::ClassDeclaration(c)
                if decorated_first(c, export.span.start) =>
            {
                FirstToken::NoSymbol
            }
            ExportDefaultDeclarationKind::ClassDeclaration(c) => match &c.id {
                Some(id) => declared(Some(id)),
                None => FirstToken::Default,
            },
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(i) => declared(Some(&i.id)),
            ExportDefaultDeclarationKind::Identifier(_) => FirstToken::Referenced,
            _ => FirstToken::NoSymbol,
        },
        Statement::TSExportAssignment(assignment) => match &assignment.expression {
            Expression::Identifier(_) => FirstToken::Referenced,
            _ => FirstToken::NoSymbol,
        },
        // `with` (finding 5858).
        Statement::WithStatement(_)
        | Statement::IfStatement(_)
        | Statement::ForStatement(_)
        | Statement::ForInStatement(_)
        | Statement::ForOfStatement(_)
        | Statement::WhileStatement(_)
        | Statement::DoWhileStatement(_)
        | Statement::SwitchStatement(_)
        | Statement::TryStatement(_)
        | Statement::ThrowStatement(_)
        | Statement::BlockStatement(_)
        | Statement::EmptyStatement(_)
        | Statement::DebuggerStatement(_)
        | Statement::TSNamespaceExportDeclaration(_) => FirstToken::NoSymbol,
        // A label is referred to by its own name (finding 5827).
        Statement::LabeledStatement(_) => FirstToken::Referenced,
        other => match other.as_declaration() {
            Some(declaration) => declaration_token(declaration),
            None => FirstToken::Unknown("a statement not measured"),
        },
    }
}

/// [`first_token`] of an expression statement ([`led_by`]): in a CommonJS module `module`,
/// `exports` and `require` are the binder's own (`module.exports = …`: the module's `export=`),
/// referred to in it (finding 5826).
fn statement_token(
    program: &Program,
    scoping: &oxc_semantic::Scoping,
    expression: &Expression,
    binds: bool,
) -> FirstToken {
    match led_by(program, scoping, expression) {
        FirstToken::Global { name }
            if binds && matches!(name.as_str(), "module" | "exports" | "require") =>
        {
            FirstToken::Referenced
        }
        other => other,
    }
}

/// [`first_token`] of a declaration (with or without `export`): the name it is adjusted to, but for
/// a variable statement, whose `declare` has no symbol, and whose `const` is its one declaration's.
fn declaration_token(declaration: &Declaration) -> FirstToken {
    let declared = |id: &BindingIdentifier| FirstToken::Declared(symbol_number(id.symbol_id()));
    match declaration {
        Declaration::VariableDeclaration(v) => {
            if v.declare
                || !matches!(
                    v.kind,
                    VariableDeclarationKind::Const
                        | VariableDeclarationKind::Let
                        | VariableDeclarationKind::Var
                )
            {
                return FirstToken::NoSymbol;
            }
            match v.declarations.as_slice() {
                [only] => match &only.id {
                    BindingPattern::BindingIdentifier(id) => declared(id),
                    _ => FirstToken::NoSymbol,
                },
                _ => FirstToken::NoSymbol,
            }
        }
        // A function or class with no name outside `export default` (a syntax error) leads with
        // its keyword, which has no symbol (finding 5858).
        Declaration::FunctionDeclaration(f) => f.id.as_ref().map_or(FirstToken::NoSymbol, declared),
        Declaration::ClassDeclaration(c) if c.decorators.is_empty() => {
            c.id.as_ref().map_or(FirstToken::NoSymbol, declared)
        }
        // `@d class C`: the `@` leads, which has no symbol (finding 5827).
        Declaration::ClassDeclaration(_) => FirstToken::NoSymbol,
        Declaration::TSTypeAliasDeclaration(t) => declared(&t.id),
        Declaration::TSInterfaceDeclaration(t) => declared(&t.id),
        Declaration::TSEnumDeclaration(t) => declared(&t.id),
        Declaration::TSNamespaceDeclaration(t) => declared(&t.id),
        Declaration::TSImportEqualsDeclaration(_) => FirstToken::Referenced,
        // `declare module 'x' {}` and `declare global {}` (finding 5827).
        Declaration::TSExternalModuleDeclaration(_) | Declaration::TSGlobalDeclaration(_) => {
            FirstToken::NoSymbol
        }
    }
}

/// The top-level classes whose declaration a decorator leads: `@d class C`, `@d export class C`
/// (finding 5827; `export @d class C` starts at `export`).
fn decorator_led(program: &Program) -> Vec<u32> {
    program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::ClassDeclaration(c) if !c.decorators.is_empty() => c.id.as_ref(),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::ClassDeclaration(c) if decorated_first(c, export.span.start) => {
                    c.id.as_ref()
                }
                _ => None,
            },
            _ => None,
        })
        .map(|id| symbol_number(id.symbol_id()))
        .collect()
}

/// `@d export class C`: the `@` leads, which has no symbol; `export @d class C`: the class's name
/// (finding 5827).
fn decorated_export(class: &Class, statement: u32) -> FirstToken {
    if decorated_first(class, statement) {
        return FirstToken::NoSymbol;
    }
    class
        .id
        .as_ref()
        .map_or(FirstToken::Unknown("a class with no name"), |id| {
            FirstToken::Declared(symbol_number(id.symbol_id()))
        })
}

/// `exports['a'] = …` (finding 5826).
fn assigns_exports_element(expression: &Expression) -> bool {
    matches!(expression, Expression::AssignmentExpression(a)
        if matches!(&a.left, AssignmentTarget::ComputedMemberExpression(m)
            if matches!(&m.object, Expression::Identifier(id) if id.name == "exports")))
}

/// Whether a class's first decorator comes before the statement that declares it (`@d export
/// class C`), and so is its first token.
fn decorated_first(class: &Class, statement: u32) -> bool {
    class.decorators.iter().any(|d| d.span.start < statement)
}

/// [`first_token`] of the operand of `void`, `typeof`, `delete` or `await` (finding 5827), its
/// parentheses, `as`, `satisfies` and `!` aside: a name's references ([`declared::name_token`]) or a
/// string's; a member's turn on whether its object's type declares it ([`declared::member_token`],
/// finding 5858); anything else has none.
///
/// [`declared::name_token`]: super::declared::name_token
/// [`declared::member_token`]: super::declared::member_token
fn operand(
    program: &Program,
    scoping: &oxc_semantic::Scoping,
    expression: &Expression,
) -> FirstToken {
    let mut at = expression;
    loop {
        at = match at {
            Expression::ParenthesizedExpression(e) => &e.expression,
            Expression::TSAsExpression(e) => &e.expression,
            Expression::TSSatisfiesExpression(e) => &e.expression,
            Expression::TSNonNullExpression(e) => &e.expression,
            Expression::Identifier(id) => return super::declared::name_token(scoping, id),
            Expression::StringLiteral(_) => return FirstToken::Referenced,
            Expression::StaticMemberExpression(_) => {
                return super::declared::member_token(program, scoping, at);
            }
            Expression::ChainExpression(chain)
                if matches!(chain.expression, ChainElement::StaticMemberExpression(_)) =>
            {
                return super::declared::member_token(program, scoping, at);
            }
            _ => return FirstToken::NoSymbol,
        };
    }
}

/// [`first_token`] of an expression statement: a name, `new` or a string leading it is referred
/// to in the module; a parenthesis has no symbol.
fn led_by(
    program: &Program,
    scoping: &oxc_semantic::Scoping,
    expression: &Expression,
) -> FirstToken {
    let mut at = expression;
    loop {
        at = match at {
            // A name: the module's value, or a global (finding 5858).
            Expression::Identifier(id) => return super::declared::name_token(scoping, id),
            // `new X()` leads with the name it constructs (finding 5858).
            Expression::NewExpression(new) if matches!(new.callee, Expression::Identifier(_)) => {
                &new.callee
            }
            Expression::StringLiteral(_)
            | Expression::NewExpression(_)
            // A library declares `true`, `false` and `null`, and a string like it (finding 5827).
            | Expression::BooleanLiteral(_)
            | Expression::NullLiteral(_) => return FirstToken::Referenced,
            Expression::TemplateLiteral(t) => {
                return if t.expressions.is_empty() {
                    FirstToken::Referenced
                } else {
                    FirstToken::NoSymbol
                };
            }
            // Measured with no symbol (finding 5827).
            Expression::ParenthesizedExpression(_)
            | Expression::NumericLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::RegExpLiteral(_)
            | Expression::ThisExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::ObjectExpression(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
            | Expression::ClassExpression(_)
            | Expression::ImportExpression(_)
            | Expression::ImportMeta(_)
            | Expression::TSTypeAssertion(_)
            | Expression::JSXElement(_)
            | Expression::JSXFragment(_) => return FirstToken::NoSymbol,
            Expression::UnaryExpression(unary) => {
                return match unary.operator {
                    UnaryOperator::Void | UnaryOperator::Typeof | UnaryOperator::Delete => {
                        operand(program, scoping, &unary.argument)
                    }
                    _ => FirstToken::NoSymbol,
                };
            }
            Expression::AwaitExpression(awaited) => {
                return operand(program, scoping, &awaited.argument);
            }
            // `++x` leads with the operator; `x++` with the name, `o.p++` with `o`.
            Expression::UpdateExpression(update) => {
                if update.prefix {
                    return FirstToken::NoSymbol;
                }
                match &update.argument {
                    SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                        return super::declared::name_token(scoping, id);
                    }
                    SimpleAssignmentTarget::StaticMemberExpression(member) => &member.object,
                    SimpleAssignmentTarget::ComputedMemberExpression(member) => &member.object,
                    _ => return FirstToken::Referenced,
                }
            }
            Expression::TSAsExpression(e) => &e.expression,
            Expression::TSSatisfiesExpression(e) => &e.expression,
            Expression::TSNonNullExpression(e) => &e.expression,
            Expression::CallExpression(call) => &call.callee,
            Expression::StaticMemberExpression(member) => &member.object,
            Expression::ComputedMemberExpression(member) => &member.object,
            Expression::TaggedTemplateExpression(tagged) => &tagged.tag,
            Expression::BinaryExpression(binary) => &binary.left,
            Expression::LogicalExpression(logical) => &logical.left,
            Expression::ConditionalExpression(conditional) => &conditional.test,
            Expression::SequenceExpression(sequence) => match sequence.expressions.first() {
                Some(first) => first,
                None => return FirstToken::Unknown("an expression not measured"),
            },
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => &call.callee,
                ChainElement::StaticMemberExpression(member) => &member.object,
                ChainElement::ComputedMemberExpression(member) => &member.object,
                _ => return FirstToken::Unknown("an expression not measured"),
            },
            Expression::AssignmentExpression(assignment) => match &assignment.left {
                AssignmentTarget::AssignmentTargetIdentifier(id) => {
                    return super::declared::name_token(scoping, id);
                }
                AssignmentTarget::StaticMemberExpression(member) => &member.object,
                AssignmentTarget::ComputedMemberExpression(member) => &member.object,
                // `[a] = [1]`: the bracket leads (finding 5827).
                AssignmentTarget::ArrayAssignmentTarget(_)
                | AssignmentTarget::ObjectAssignmentTarget(_) => return FirstToken::NoSymbol,
                _ => return FirstToken::Unknown("an expression not measured"),
            },
            _ => return FirstToken::Unknown("an expression not measured"),
        };
    }
}

/// Where the file is `export = m` and `m` a namespace it declares, the members the module exports
/// (as stock lists them, finding 5792), its functions first (`bindEachFunctionsFirst`), each at its own line.
fn assigned_members(
    program: &Program,
    scoping: &oxc_semantic::Scoping,
    line_starts: &[u32],
) -> Vec<(String, u32, u32)> {
    let Some(name) = program.body.iter().find_map(|s| match s {
        Statement::TSExportAssignment(assignment) => match &assignment.expression {
            Expression::Identifier(id) => Some(id.name.as_str()),
            _ => None,
        },
        _ => None,
    }) else {
        return Vec::new();
    };
    let blocks = program.body.iter().filter_map(|statement| match statement {
        Statement::TSNamespaceDeclaration(it) if it.id.name == name => Some(it),
        _ => None,
    });
    let (functions, others): (Vec<_>, Vec<_>) = blocks
        .flat_map(|it| namespace_members(it, it.declare, scoping, line_starts))
        .partition(|(.., function)| *function);
    let members = functions.into_iter().chain(others);
    members
        .map(|(name, symbol, line, _)| (name, symbol, line))
        .collect()
}

/// What one block of a namespace exports, each name with its symbol, its line and whether it is a
/// function's: every declaration of an ambient one, unless it says what it exports (`export { … }`) as a
/// declaration file does, the exported ones of another.
pub(super) fn namespace_members(
    namespace: &TSNamespaceDeclaration,
    ambient: bool,
    scoping: &oxc_semantic::Scoping,
    line_starts: &[u32],
) -> Vec<(String, u32, u32, bool)> {
    let line = |offset: u32| line_starts.partition_point(|&start| start <= offset) as u32;
    let member = |id: &BindingIdentifier, function: bool| {
        (
            id.name.as_str().to_string(),
            symbol_number(id.symbol_id()),
            line(id.span.start),
            function,
        )
    };
    let block = match &namespace.body {
        TSNamespaceDeclarationBody::TSModuleBlock(block) => block,
        // `namespace N.M { … }`: `N` exports `M`.
        TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) => {
            return vec![member(&inner.id, false)];
        }
    };
    let every = ambient
        && !block
            .body
            .iter()
            .any(super::module_kind::says_what_is_exported);
    let mut members = Vec::new();
    for statement in &block.body {
        let (declaration, keyword) = match statement {
            Statement::ExportDeclaration(export) => (&export.declaration, true),
            Statement::ExportNamedDeclaration(export) => {
                members.extend(export.specifiers.iter().filter_map(|specifier| {
                    let ModuleExportName::IdentifierReference(local) = &specifier.local else {
                        return None;
                    };
                    let symbol = scoping.get_reference(local.reference_id()).symbol_id()?;
                    Some((
                        export_name(&specifier.exported),
                        symbol_number(symbol),
                        line(specifier.span.start),
                        false,
                    ))
                }));
                continue;
            }
            other => match other.as_declaration() {
                Some(declaration) if every => (declaration, false),
                _ => continue,
            },
        };
        match declaration {
            Declaration::VariableDeclaration(v) => {
                for declarator in &v.declarations {
                    let ids = declarator.id.get_binding_identifiers();
                    members.extend(ids.into_iter().map(|id| member(id, false)));
                }
            }
            Declaration::FunctionDeclaration(f) => {
                members.extend(f.id.as_ref().map(|id| member(id, true)));
            }
            Declaration::ClassDeclaration(c) => {
                members.extend(c.id.as_ref().map(|id| member(id, false)));
            }
            Declaration::TSTypeAliasDeclaration(t) => members.push(member(&t.id, false)),
            Declaration::TSInterfaceDeclaration(t) => members.push(member(&t.id, false)),
            Declaration::TSEnumDeclaration(t) => members.push(member(&t.id, false)),
            Declaration::TSNamespaceDeclaration(t) => members.push(member(&t.id, false)),
            // An `import X = N.Y` is exported by its keyword alone.
            Declaration::TSImportEqualsDeclaration(t) if keyword => {
                members.push(member(&t.id, false));
            }
            _ => {}
        }
    }
    members
}

/// The module's exports, imports and the uses of its namespaces, from one walk; and the names it exports
/// by naming them ([`super::exported_names`]).
pub(super) fn module_tables(
    scoping: &oxc_semantic::Scoping,
    line_starts: &[u32],
    program: &Program,
    namespaces: &super::leads::Namespaces,
    facts: &mut Facts,
) -> std::collections::HashSet<String> {
    let javascript = crate::project::is_javascript(&facts.file);
    let mut tables = ExportCollector {
        javascript,
        scoping,
        line_starts,
        statement: 0,
        exports: Vec::new(),
        imports: Vec::new(),
        namespaces: std::collections::HashSet::new(),
        required: std::collections::HashSet::new(),
        namespace_uses: Vec::new(),
        type_expression_uses: Vec::new(),
        dynamic_namespaces: Vec::new(),
        deferred: Vec::new(),
        depth: 0,
        hoisted: 0,
        local_names: Vec::new(),
        module_aliases: Vec::new(),
        consumed: std::collections::HashSet::new(),
        member_refs: std::collections::HashMap::new(),
        escaped: Vec::new(),
        alias_uses: std::collections::HashMap::new(),
        escaped_aliases: Vec::new(),
        object_holders: Vec::new(),
        function_holders: Vec::new(),
        holder_reads: std::collections::HashMap::new(),
        typed_by_import: Vec::new(),
        typed_members: Vec::new(),
        import_annotations: std::collections::HashMap::new(),
        entity_aliases: Vec::new(),
        destructured: Vec::new(),
        assigned_requires: Vec::new(),
        leads: super::leads::Leads::default(),
        exports_what_it_declares: super::exports_what_it_declares(
            crate::project::is_declaration_file(&facts.file),
            program,
        ),
    };
    // A top-level alias of a module is known before the bindings that name it, wherever it is.
    for statement in &program.body {
        let alias = match statement {
            Statement::TSTypeAliasDeclaration(alias) => Some(&**alias),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::TSTypeAliasDeclaration(alias) => Some(&**alias),
                _ => None,
            },
            _ => None,
        };
        if let Some(alias) = alias {
            tables.visit_ts_type_alias_declaration(alias);
        }
    }
    tables.visit_program(program);
    let (exported_aliases, unmodeled) = tables.handed_on(scoping);
    for (symbol, path) in std::mem::take(&mut tables.deferred) {
        if tables.is_namespace(symbol) {
            tables.namespace_uses.push((symbol, path));
        }
    }
    facts.exports = tables.exports;
    facts.local_names = tables.local_names;
    facts.augments = augmentations(program);
    facts.import_bindings = tables.imports;
    facts.namespace_uses = tables.namespace_uses;
    facts.type_expression_uses = tables.type_expression_uses;
    facts.dynamic_namespaces = tables.dynamic_namespaces;
    facts.escaped_modules = tables.escaped;
    facts.exported_module_aliases = exported_aliases;
    facts.typed_by_import = tables.typed_by_import;
    facts.typed_members = tables.typed_members;
    // A JavaScript module's CommonJS exports (finding 5826).
    let mut binds = false;
    let mut named = Vec::new();
    if javascript {
        let read = super::commonjs::exports(program, scoping, line_starts);
        binds = read.binds;
        facts.commonjs = read.exports;
        facts.commonjs_required = read.required;
        named = read.named;
    }
    facts.assigned_exports = super::exported_names::assigned(program, scoping, &named);
    facts.first_token = first_token(program, scoping, !facts.commonjs.is_empty(), binds);
    facts.leads = tables.leads.with_module(program, scoping, namespaces);
    super::declared::read_globals(
        program,
        scoping,
        facts.module,
        javascript,
        &mut facts.globals,
    );
    facts.decorator_led = decorator_led(program);
    facts.umd = program
        .body
        .iter()
        .any(|s| matches!(s, Statement::TSNamespaceExportDeclaration(_)));
    facts.assigned_members = assigned_members(program, scoping, line_starts);
    facts.entity_aliases = tables.entity_aliases;
    facts.destructured = tables.destructured;
    facts.escaped_aliases = tables.escaped_aliases;
    facts.unmodeled_type_imports = unmodeled;
    facts.assigned_requires = tables.assigned_requires;
    super::exported_names::names(program, scoping, &named)
}
