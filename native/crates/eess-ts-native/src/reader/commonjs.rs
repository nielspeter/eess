//! What a CommonJS module exports, as TypeScript's binder reads a JavaScript file with no import
//! or export syntax (finding 5826, measured against stock eess 8595143 in
//! `.harness-data/l9/fx5826*.mjs`; `module.exports = f`'s members and `module.exports =
//! require()`, finding 5857, `.harness-data/l10/fx5857*.mjs`).
use std::collections::{HashMap, HashSet};

use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::{SymbolFlags, SymbolId};

use super::exports::{require_source, symbol_number};
use super::leads::{Lead, Leads, named_properties};
use super::{CommonJsExport, CommonJsForm};

/// What a JavaScript module exports by CommonJS forms.
#[derive(Default)]
pub(super) struct Read {
    /// Its CommonJS exports, in the order the binder binds them.
    pub exports: Vec<CommonJsExport>,
    /// Whether the file has no import or export syntax and no `import.meta`: the binder reads its
    /// CommonJS forms (`setCommonJsModuleIndicator` refuses an ES module).
    pub binds: bool,
    /// `module.exports = require('s')`, or a name bound so: `s` (finding 5857).
    pub required: Option<String>,
    /// The declarations it exports by naming them (bug 1180), a class inside a function too, as a UMD
    /// module has them.
    pub named: Vec<SymbolId>,
    /// What its assignments make another name (bug 1191).
    pub leads: Leads,
}

/// What a JavaScript module exports by CommonJS forms ([`Read`]).
pub(super) fn exports(program: &Program, scoping: &Scoping, line_starts: &[u32]) -> Read {
    if program
        .body
        .iter()
        .any(super::module_kind::indicates_module)
    {
        return Read::default();
    }
    let mut collector = Collector::new(program, scoping, line_starts);
    collector.visit_program(program);
    if collector.import_meta {
        return Read::default();
    }
    let (first, required) = collector.assigned_members();
    let mut exports = first;
    for export in std::mem::take(&mut collector.found) {
        if !exports.iter().any(|e| e.name == export.name) {
            exports.push(export);
        }
    }
    Read {
        exports,
        binds: true,
        required,
        named: collector.named.into_values().flatten().collect(),
        leads: collector.leads,
    }
}

/// What a `module.exports = …` assigns.
enum Assigned {
    /// A name the module declares, by its symbol.
    Name(u32),
    /// A class expression, with its statics.
    Class(Vec<(String, u32)>),
    /// `require('s')`.
    Require(String),
    /// Anything else (an object, a call, a literal).
    Other,
}

struct Collector<'s> {
    line_starts: &'s [u32],
    scoping: &'s Scoping,
    found: Vec<CommonJsExport>,
    /// By the name of an export the binder makes an alias (`exports.a = g`, `module.exports = g`,
    /// `module.exports = { g }`): the declaration the last of its aliases names.
    named: HashMap<String, Option<SymbolId>>,
    /// The same of every export that is another name, a member of a `require()` too.
    leads: Leads,
    import_meta: bool,
    /// Each `module.exports = …`, with the offset of its assignment.
    assigned: Vec<(Assigned, u32)>,
    /// The expandos the binder binds (`f.x = …`, `f['x'] = …`, `Object.defineProperty(f, 'x', …)`),
    /// in its order: the symbol of `f`, the name, the offset, the form.
    expandos: Vec<(u32, String, u32, CommonJsForm)>,
    /// The statics of each class the module declares, by symbol.
    class_statics: HashMap<u32, Vec<(String, u32)>>,
    /// Each member read `x.a` of a name the module declares: its symbol and the member.
    reads: HashSet<(u32, String)>,
    /// Names a top-level member assignment made a namespace of (`bindPotentiallyMissingNamespaces`).
    promoted: HashSet<u32>,
    /// Top-level variables whose initializer the binder takes for an expando's container
    /// (`getExpandoInitializer`): a function, arrow or class expression, an empty object.
    expando_inits: HashSet<u32>,
    /// Top-level variables bound to `require('s')`, with `s`.
    required_inits: HashMap<u32, String>,
    /// Variables a `module.exports = class {…}` is assigned through (`const k = module.exports =
    /// class {…}`).
    class_aliases: HashSet<u32>,
    /// The offsets of the module's top-level expression statements.
    top_statements: HashSet<u32>,
    /// How many functions, arrows, classes or static blocks enclose the walk: the binder binds
    /// no expando inside one.
    nested: u32,
    /// Whether the expression being walked is a top-level statement's, or the value of an
    /// assignment that is (`isTopLevelNamespaceAssignment`).
    top: bool,
}

/// `exports`.
fn is_exports(expression: &Expression) -> bool {
    matches!(expression, Expression::Identifier(id) if id.name == "exports")
}

/// `module`.
fn is_module(expression: &Expression) -> bool {
    matches!(expression, Expression::Identifier(id) if id.name == "module")
}

/// `module.exports`.
fn is_module_exports(expression: &Expression) -> bool {
    matches!(expression, Expression::StaticMemberExpression(member)
        if member.property.name == "exports" && is_module(&member.object))
}

/// A key the binder binds by its text: a string, a template with no substitution, a number.
fn bound_key(key: &Expression) -> Option<String> {
    if let Some(text) = super::exports::literal_text(key) {
        return Some(text);
    }
    match key {
        Expression::NumericLiteral(n) if n.value.fract() == 0.0 && n.value.abs() < 1e15 => {
            Some(format!("{}", n.value))
        }
        _ => None,
    }
}

/// An expression the binder makes an alias of (`isAliasableExpression`): a name, a member chain of
/// names, a class expression.
fn aliasable(expression: &Expression) -> bool {
    match expression {
        Expression::Identifier(_) | Expression::ClassExpression(_) => true,
        Expression::StaticMemberExpression(member) => entity_name(&member.object),
        _ => false,
    }
}

fn entity_name(expression: &Expression) -> bool {
    match expression {
        Expression::Identifier(_) => true,
        Expression::StaticMemberExpression(member) => entity_name(&member.object),
        _ => false,
    }
}

/// The rightmost value of a chain of assignments.
fn rightmost<'e, 'a>(value: &'e Expression<'a>) -> &'e Expression<'a> {
    let mut value = value.without_parentheses();
    while let Expression::AssignmentExpression(inner) = value {
        value = inner.right.without_parentheses();
    }
    value
}

/// Whether an initializer makes its variable a container of expandos (`getExpandoInitializer`): a
/// function, arrow or class expression, an empty object literal, the call of a function
/// expression; through `||` and `??`, their right side.
fn expando_initializer(init: &Expression) -> bool {
    let init = match rightmost(init) {
        Expression::LogicalExpression(logical)
            if matches!(
                logical.operator,
                LogicalOperator::Or | LogicalOperator::Coalesce
            ) =>
        {
            logical.right.without_parentheses()
        }
        other => other,
    };
    match init {
        Expression::FunctionExpression(_)
        | Expression::ArrowFunctionExpression(_)
        | Expression::ClassExpression(_) => true,
        Expression::ObjectExpression(object) => object.properties.is_empty(),
        Expression::CallExpression(call) => matches!(
            call.callee.without_parentheses(),
            Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_)
        ),
        _ => false,
    }
}

/// Whether a chain of assignments assigns `module.exports` a class expression.
fn assigns_module_class(init: &Expression) -> bool {
    let mut value = init.without_parentheses();
    while let Expression::AssignmentExpression(inner) = value {
        if matches!(&inner.left, AssignmentTarget::StaticMemberExpression(m)
            if m.property.name == "exports" && is_module(&m.object))
            && matches!(rightmost(&inner.right), Expression::ClassExpression(_))
        {
            return true;
        }
        value = inner.right.without_parentheses();
    }
    false
}

/// A class's static members, by name, each with its offset: what `module.exports = K` exports of
/// it (`static s`, `static m()`, `static get g()`, `static accessor a`, `static #p`, a literal key).
fn statics(class: &Class) -> Vec<(String, u32)> {
    class
        .body
        .body
        .iter()
        .filter_map(|element| {
            let (is_static, key, span) = match element {
                ClassElement::MethodDefinition(m) => (m.r#static, &m.key, m.span),
                ClassElement::PropertyDefinition(p) => (p.r#static, &p.key, p.span),
                ClassElement::AccessorProperty(a) => (a.r#static, &a.key, a.span),
                _ => return None,
            };
            if !is_static {
                return None;
            }
            let name = match key {
                PropertyKey::PrivateIdentifier(id) => format!("#{}", id.name),
                other => other.static_name()?.as_str()?.to_string(),
            };
            Some((name, span.start))
        })
        .collect()
}

impl<'s> Collector<'s> {
    fn new(program: &Program, scoping: &'s Scoping, line_starts: &'s [u32]) -> Self {
        let mut collector = Collector {
            line_starts,
            scoping,
            found: Vec::new(),
            named: HashMap::new(),
            leads: Leads::default(),
            import_meta: false,
            assigned: Vec::new(),
            expandos: Vec::new(),
            class_statics: HashMap::new(),
            reads: HashSet::new(),
            promoted: HashSet::new(),
            expando_inits: HashSet::new(),
            required_inits: HashMap::new(),
            class_aliases: HashSet::new(),
            top_statements: HashSet::new(),
            nested: 0,
            top: false,
        };
        for statement in &program.body {
            match statement {
                Statement::ExpressionStatement(e) => {
                    collector.top_statements.insert(e.span.start);
                }
                Statement::VariableDeclaration(v) => {
                    for declarator in &v.declarations {
                        let (BindingPattern::BindingIdentifier(id), Some(init)) =
                            (&declarator.id, &declarator.init)
                        else {
                            continue;
                        };
                        let symbol = symbol_number(id.symbol_id());
                        if let Some(source) = require_source(init) {
                            collector.required_inits.insert(symbol, source);
                        }
                        if expando_initializer(init) {
                            collector.expando_inits.insert(symbol);
                        }
                        if assigns_module_class(init) {
                            collector.class_aliases.insert(symbol);
                        }
                    }
                }
                Statement::ClassDeclaration(class) => {
                    if let Some(id) = &class.id {
                        collector
                            .class_statics
                            .insert(symbol_number(id.symbol_id()), statics(class));
                    }
                }
                _ => {}
            }
        }
        collector
    }
    fn line(&self, offset: u32) -> u32 {
        u32::try_from(self.line_starts.partition_point(|&start| start <= offset))
            .unwrap_or(u32::MAX)
    }
    /// A declaration of `name`: the first one decides its line and form (the symbol's first).
    fn add(&mut self, name: String, at: u32, form: CommonJsForm) {
        if !self.found.iter().any(|e| e.name == name) {
            let line = self.line(at);
            self.found.push(CommonJsExport { name, line, form });
        }
    }
    /// The symbol a name refers to, where the module declares it at its top.
    fn top_symbol(&self, id: &IdentifierReference) -> Option<u32> {
        let symbol = self.scoping.get_reference(id.reference_id()).symbol_id()?;
        (self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id())
            .then(|| symbol_number(symbol))
    }
    /// `exports.name = value`: an alias where `value` is one (bug 1180). A value beside it leaves the
    /// alias as it is.
    fn names(&mut self, name: &str, value: &Expression) {
        if let Some(lead) = Lead::of(rightmost(value), self.scoping, true) {
            if name == "export=" {
                self.leads.whole = Some(lead);
            } else {
                self.leads.handed.insert(name.to_string(), Some(lead));
            }
        } else if name == "export=" && !matches!(rightmost(value), Expression::ObjectExpression(_))
        {
            self.leads.spread.push(None);
        }
        if aliasable(value) {
            let named = match value {
                Expression::Identifier(id) => {
                    self.scoping.get_reference(id.reference_id()).symbol_id()
                }
                _ => None,
            };
            self.named.insert(name.to_string(), named);
        }
    }
    /// An assignment to a member of `exports` or `module.exports`, or to `module.exports` itself, by name or
    /// by a literal key. `module.exports = exports` binds nothing.
    fn assigned_name(&mut self, it: &AssignmentExpression) {
        let (object, name) = match &it.left {
            AssignmentTarget::StaticMemberExpression(member) => {
                (&member.object, member.property.name.to_string())
            }
            AssignmentTarget::ComputedMemberExpression(member) => {
                match bound_key(&member.expression) {
                    Some(name) => (&member.object, name),
                    None => return,
                }
            }
            _ => return,
        };
        if is_exports(object) || is_module_exports(object) {
            self.names(&name, &it.right);
        } else if name == "exports"
            && is_module(object)
            && !is_exports(&it.right)
            && !is_module_exports(&it.right)
        {
            self.names("export=", &it.right);
        }
    }
    /// `root.name = …` (or `Object.defineProperty(root, 'name', …)`) at `at`: an expando where the
    /// binder binds one (`bindStaticPropertyAssignment`): outside any function, on a name the module
    /// declares at its top, before the assignment (a function declaration is bound first) where
    /// the assignment is a top-level statement's, else on a function, a class, an expando
    /// initializer or a name a top-level assignment made a namespace.
    fn expando(&mut self, root: &IdentifierReference, name: String, at: u32, form: CommonJsForm) {
        if self.nested > 0 {
            return;
        }
        let Some(symbol) = self.top_symbol(root) else {
            return;
        };
        let Some(raw) = self.scoping.get_reference(root.reference_id()).symbol_id() else {
            return;
        };
        let flags = self.scoping.symbol_flags(raw);
        let bound = if self.top {
            let before =
                flags.contains(SymbolFlags::Function) || self.scoping.symbol_span(raw).start < at;
            if before {
                self.promoted.insert(symbol);
            }
            before
        } else {
            flags.intersects(SymbolFlags::Function | SymbolFlags::Class)
                || self.expando_inits.contains(&symbol)
                || self.promoted.contains(&symbol)
        };
        if bound {
            self.expandos.push((symbol, name, at, form));
        }
    }
    /// `module.exports = value` (`bindModuleExportsAssignment`), the rightmost value of a chain of
    /// assignments.
    fn module_exports_assigned(&mut self, value: &Expression, at: u32) {
        let value = rightmost(value);
        let assigned = match value {
            Expression::ObjectExpression(object) => {
                let properties = named_properties(object, self.scoping, true);
                self.leads.handed.extend(properties);
                for property in &object.properties {
                    if let ObjectPropertyKind::SpreadProperty(spread) = property {
                        let of = Lead::of(&spread.argument, self.scoping, true);
                        self.leads.spread.push(of);
                    }
                }
                let shorthand: Option<Vec<(String, u32)>> = object
                    .properties
                    .iter()
                    .map(|p| match p {
                        ObjectPropertyKind::ObjectProperty(p) if p.shorthand => p
                            .key
                            .static_name()
                            .and_then(|n| n.as_str().map(|n| (n.to_string(), p.span.start))),
                        _ => None,
                    })
                    .collect();
                // `{ a, b }`, every property shorthand: each an export of its own (an alias of the
                // local), referred to in this file alone. An empty object exports nothing.
                // The binder declares no `export=` for it (`bindModuleExportsAssignment`).
                if let Some(names) = shorthand {
                    for property in &object.properties {
                        if let ObjectPropertyKind::ObjectProperty(p) = property
                            && let Some(name) = p.key.static_name()
                            && let Some(name) = name.as_str()
                        {
                            self.names(name, &p.value);
                        }
                    }
                    for (name, start) in names {
                        self.add(name, start, CommonJsForm::OwnFile);
                    }
                    return;
                }
                Assigned::Other
            }
            Expression::Identifier(id) => match self.top_symbol(id) {
                Some(symbol) => Assigned::Name(symbol),
                None => Assigned::Other,
            },
            Expression::ClassExpression(class) => Assigned::Class(statics(class)),
            other => match require_source(other) {
                Some(source) => Assigned::Require(source),
                None => Assigned::Other,
            },
        };
        self.assigned.push((assigned, at));
    }
    /// The members `module.exports` assigns the module (finding 5857), before its own exports:
    /// a class's statics, then the expandos of the name it assigns; or the module `require()`
    /// names, whose exports a member read through the module reads. Assigned more than once, the
    /// last alias the binder binds decides (`getDeclarationOfAliasSymbol`: a name or a class; an
    /// object or a call is no alias), and a `require()` among several credits nothing unless each
    /// names one module (finding 5881, measured).
    fn assigned_members(&self) -> (Vec<CommonJsExport>, Option<String>) {
        let several = self.assigned.len() > 1;
        let required = |assigned: &Assigned| match assigned {
            Assigned::Name(symbol) => self.required_inits.contains_key(symbol),
            Assigned::Require(_) => true,
            _ => false,
        };
        let Some(assigned) = self
            .assigned
            .iter()
            .map(|(assigned, _)| assigned)
            .rfind(|assigned| !matches!(assigned, Assigned::Other))
        else {
            return (Vec::new(), None);
        };
        if several && required(assigned) {
            // Each a `require()` of one module: that module's (measured).
            let sources: Vec<Option<&String>> = self
                .assigned
                .iter()
                .map(|(a, _)| match a {
                    Assigned::Require(source) => Some(source),
                    Assigned::Name(symbol) => self.required_inits.get(symbol),
                    _ => None,
                })
                .collect();
            if let [Some(first), rest @ ..] = sources.as_slice()
                && rest.iter().all(|s| *s == Some(*first))
            {
                return (Vec::new(), Some((*first).clone()));
            }
            return (Vec::new(), None);
        }
        let member = |name: &str, at: u32, form| CommonJsExport {
            name: name.to_string(),
            line: self.line(at),
            form,
        };
        let mut out: Vec<CommonJsExport> = Vec::new();
        let mut push = |export: CommonJsExport| {
            if !out.iter().any(|e| e.name == export.name) {
                out.push(export);
            }
        };
        match assigned {
            Assigned::Name(symbol) => {
                if let Some(source) = self.required_inits.get(symbol) {
                    return (Vec::new(), Some(source.clone()));
                }
                for (name, at) in self.class_statics.get(symbol).into_iter().flatten() {
                    let read = self.reads.contains(&(*symbol, name.clone()));
                    push(member(name, *at, CommonJsForm::Static { read }));
                }
                for (root, name, at, form) in &self.expandos {
                    if root == symbol {
                        push(member(name, *at, *form));
                    }
                }
            }
            Assigned::Class(statics) => {
                for (name, at) in statics {
                    let read = self
                        .class_aliases
                        .iter()
                        .any(|alias| self.reads.contains(&(*alias, name.clone())));
                    push(member(name, *at, CommonJsForm::Static { read }));
                }
            }
            Assigned::Require(source) => return (Vec::new(), Some(source.clone())),
            Assigned::Other => {}
        }
        (out, None)
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    /// The binder binds a block's function declarations first (`bindEachFunctionsFirst`).
    fn visit_statements(&mut self, it: &oxc_allocator::Vec<'a, Statement<'a>>) {
        for statement in it {
            if matches!(statement, Statement::FunctionDeclaration(_)) {
                self.visit_statement(statement);
            }
        }
        for statement in it {
            if !matches!(statement, Statement::FunctionDeclaration(_)) {
                self.visit_statement(statement);
            }
        }
    }
    /// A `case` clause's statements are bound in their order (`bindCaseClause`).
    fn visit_switch_case(&mut self, it: &SwitchCase<'a>) {
        if let Some(test) = &it.test {
            self.visit_expression(test);
        }
        for statement in &it.consequent {
            self.visit_statement(statement);
        }
    }
    fn visit_import_meta(&mut self, _: &ImportMeta) {
        self.import_meta = true;
    }
    fn visit_expression_statement(&mut self, it: &ExpressionStatement<'a>) {
        let top = self.nested == 0 && self.top_statements.contains(&it.span.start);
        self.top = top;
        walk::walk_expression_statement(self, it);
        self.top = false;
    }
    fn visit_function(&mut self, it: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        self.nested += 1;
        walk::walk_function(self, it, flags);
        self.nested -= 1;
    }
    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        self.nested += 1;
        walk::walk_arrow_function_expression(self, it);
        self.nested -= 1;
    }
    fn visit_class(&mut self, it: &Class<'a>) {
        self.nested += 1;
        walk::walk_class(self, it);
        self.nested -= 1;
    }
    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(root) = &it.object
            && let Some(symbol) = self.top_symbol(root)
        {
            self.reads
                .insert((symbol, it.property.name.as_str().to_string()));
        }
        walk::walk_static_member_expression(self, it);
    }
    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        let top = self.top;
        if it.operator == AssignmentOperator::Assign {
            self.assigned_name(it);
            match &it.left {
                AssignmentTarget::StaticMemberExpression(member) => {
                    let name = member.property.name.as_str().to_string();
                    if is_exports(&member.object) {
                        let form = if aliasable(&it.right) {
                            CommonJsForm::Alias
                        } else {
                            CommonJsForm::Property
                        };
                        self.add(name, member.span.start, form);
                    } else if is_module_exports(&member.object) {
                        self.add(name, member.span.start, CommonJsForm::OwnFile);
                    } else if member.property.name == "exports" && is_module(&member.object) {
                        self.module_exports_assigned(&it.right, it.span.start);
                    } else if let Expression::Identifier(root) = &member.object {
                        if let Some(symbol) = self.top_symbol(root)
                            && let Some(lead) = Lead::of(&it.right, self.scoping, true)
                        {
                            self.leads.member(symbol, name.clone(), lead);
                        }
                        self.expando(root, name, member.span.start, CommonJsForm::Expando);
                    }
                }
                AssignmentTarget::ComputedMemberExpression(member) => {
                    if let Some(name) = bound_key(&member.expression) {
                        if is_exports(&member.object) {
                            self.add(name, member.span.start, CommonJsForm::Element);
                        } else if is_module_exports(&member.object) {
                            self.add(name, member.span.start, CommonJsForm::OwnFile);
                        } else if let Expression::Identifier(root) = &member.object {
                            self.expando(root, name, member.span.start, CommonJsForm::Expando);
                        }
                    }
                }
                _ => {}
            }
        }
        // The value of a top-level assignment is top-level too (`f.x = f.y = 1`).
        self.top = top && matches!(it.right, Expression::AssignmentExpression(_));
        walk::walk_assignment_expression(self, it);
        self.top = top;
    }
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        // `Object.defineProperty(exports, 'a', …)` (`isBindableObjectDefinePropertyCall`), and of a
        // name, an expando of it (`bindObjectDefinePropertyAssignment`).
        if it.arguments.len() == 3
            && let Expression::StaticMemberExpression(callee) = &it.callee
            && callee.property.name == "defineProperty"
            && matches!(&callee.object, Expression::Identifier(id) if id.name == "Object")
            && let Some(target) = it.arguments[0].as_expression()
            && let Some(key) = it.arguments[1].as_expression()
            && let Some(name) = bound_key(key)
        {
            if is_exports(target) || is_module_exports(target) {
                self.add(name, it.span.start, CommonJsForm::DefineProperty);
            } else if let Expression::Identifier(root) = target
                && root.name != "module"
            {
                self.expando(root, name, it.span.start, CommonJsForm::DefineProperty);
            }
        }
        let top = self.top;
        self.top = false;
        walk::walk_call_expression(self, it);
        self.top = top;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exports read, and the module `module.exports` requires.
    type Found = (Vec<(String, u32, CommonJsForm)>, Option<String>);

    fn read(text: &str) -> Found {
        let allocator = oxc_allocator::Allocator::default();
        let parsed = oxc_parser::Parser::new(&allocator, text, SourceType::cjs()).parse();
        let scoping = oxc_semantic::SemanticBuilder::new()
            .build(&parsed.program)
            .semantic
            .into_scoping();
        let mut line_starts = vec![0];
        for (at, c) in text.char_indices() {
            if c == '\n' {
                line_starts.push(u32::try_from(at + 1).unwrap());
            }
        }
        let read = exports(&parsed.program, &scoping, &line_starts);
        (
            read.exports
                .into_iter()
                .map(|e| (e.name, e.line, e.form))
                .collect(),
            read.required,
        )
    }

    /// Each form TypeScript's binder reads as a CommonJS export, in its order (function
    /// declarations first, block by block), the first declaration deciding a name's line and form;
    /// an ES module binds none (finding 5826).
    #[test]
    fn a_commonjs_module_s_exports_are_read_as_the_binder_binds_them() {
        use CommonJsForm::*;
        let (found, _) = read(concat!(
            "exports.a = 1\n",
            "function f() { exports.b = 2 }\n",
            "const k = 1\n",
            "exports.c = k\n",
            "exports['d'] = 1\n",
            "module.exports.e = 1\n",
            "Object.defineProperty(exports, 'g', { value: 1 })\n",
            "exports.a = 3\n",
            "if (1) { exports.h = exports.i = 4 }\n",
        ));
        assert_eq!(
            found,
            vec![
                ("b".to_string(), 2, Property),
                ("a".to_string(), 1, Property),
                ("c".to_string(), 4, Alias),
                ("d".to_string(), 5, Element),
                ("e".to_string(), 6, OwnFile),
                ("g".to_string(), 7, DefineProperty),
                ("h".to_string(), 9, Property),
                ("i".to_string(), 9, Property),
            ]
        );
        let (shorthand, ..) = read("const a = 1\nmodule.exports = { a }\nexports.b = 2\n");
        assert_eq!(
            shorthand,
            vec![
                ("a".to_string(), 2, OwnFile),
                ("b".to_string(), 3, Property)
            ]
        );
        assert!(
            read("const a = 1\nmodule.exports = { a, b: 2 }\n")
                .0
                .is_empty()
        );
        assert!(read("export const a = 1\nexports.b = 2\n").0.is_empty());
        assert!(read("function f() {}\nmodule.exports = f\n").0.is_empty());
    }

    /// `module.exports = f` exports `f`'s expandos and a class's statics, before the module's own
    /// exports, as the binder binds them (finding 5857): at the top level on a name declared
    /// before; in a block on a function or an expando initializer; never inside a function; and
    /// `module.exports = require('s')` reads `s`. Before, each declined the rule.
    #[test]
    fn the_members_of_what_module_exports_assigns_are_the_module_s() {
        use CommonJsForm::*;
        let (found, _) = read(concat!(
            "function f() {}\n",
            "f.x = 1\n",
            "exports.y = 2\n",
            "if (1) { f.z = 3 }\n",
            "function g() { f.w = 4 }\n",
            "f.prototype.m = 5\n",
            "f.prototype = {}\n",
            "module.exports = f\n",
        ));
        assert_eq!(
            found,
            vec![
                ("x".to_string(), 2, Expando),
                ("z".to_string(), 4, Expando),
                ("prototype".to_string(), 7, Expando),
                ("y".to_string(), 3, Property),
            ]
        );
        let (blocked, ..) = read("const n = 1\nif (1) { n.x = 1 }\nn.y = 2\nmodule.exports = n\n");
        assert_eq!(blocked, vec![("y".to_string(), 3, Expando)]);
        let (after, ..) = read("n.x = 1\nconst n = {}\nmodule.exports = n\n");
        assert!(after.is_empty());
        let (class, ..) = read(
            "class K { static s = 1; static m() {} n() {} }\nK.t = 2\nmodule.exports = K\nK.s\n",
        );
        assert_eq!(
            class,
            vec![
                ("s".to_string(), 1, Static { read: true }),
                ("m".to_string(), 1, Static { read: false }),
                ("t".to_string(), 2, Expando),
            ]
        );
        let (expression, ..) = read("module.exports = class { static s = 1 }\n");
        assert_eq!(
            expression,
            vec![("s".to_string(), 1, Static { read: false })]
        );
        let (none, required) = read("module.exports = require('./o')\n");
        assert!(none.is_empty());
        assert_eq!(required.as_deref(), Some("./o"));
        let (_, bound) = read("const o = require('./o')\no.z = 1\nmodule.exports = o\n");
        assert_eq!(bound.as_deref(), Some("./o"));
        // Assigned more than once: the last alias decides; a `require()` among others credits
        // nothing; a shorthand object is no assignment (finding 5881).
        let (twice, _) = read(concat!(
            "function f() {}\nfunction g() {}\nf.x = 1\ng.y = 1\n",
            "module.exports = f\nmodule.exports = { a: 1 }\nmodule.exports = g\n",
        ));
        assert_eq!(twice, vec![("y".to_string(), 4, Expando)]);
        let (none, required) = read(concat!(
            "function f() {}\nf.x = 1\n",
            "module.exports = f\nmodule.exports = require('./o')\n",
        ));
        assert!(none.is_empty() && required.is_none());
        let (_, same) = read("module.exports = require('./o')\nmodule.exports = require('./o')\n");
        assert_eq!(same.as_deref(), Some("./o"));
        let (_, beside) = read("module.exports = require('./o')\nmodule.exports = { a: 1 }\n");
        assert_eq!(beside, None);
        let (shorthand, kept) =
            read("const a = 1\nmodule.exports = require('./o')\nmodule.exports = { a }\n");
        assert_eq!(shorthand, vec![("a".to_string(), 3, OwnFile)]);
        assert_eq!(kept.as_deref(), Some("./o"));
    }

    /// Bug 1180: which of `K`, `g` and `c` a module exports by naming them, as eess-ts 0.16.0 has it.
    #[test]
    fn a_module_exports_the_declarations_its_aliases_name() {
        let names = |text: &str| {
            let text = format!("class K {{}}\nfunction g() {{}}\nconst c = 1\n{text}\n");
            let allocator = oxc_allocator::Allocator::default();
            let parsed = oxc_parser::Parser::new(&allocator, &text, SourceType::cjs()).parse();
            let mut names: Vec<String> = super::super::exported_names(&parsed.program, "a.js")
                .into_iter()
                .collect();
            names.sort();
            names.join(" ")
        };
        for (text, expected) in [
            ("module.exports = K", "K"),
            ("const all = module.exports = K", "K"),
            ("module.exports = exports = K", ""),
            ("module.exports = { K, g, c }", "K c g"),
            ("module.exports = { K, g: g }", ""),
            ("module.exports = { ...{}, K }", ""),
            ("module.exports = { K, notThere }", "K"),
            ("module.exports = { K }\nmodule.exports = g", "K g"),
            ("module.exports = { K }\nexports.K = g", "g"),
            ("module.exports = K\nmodule.exports = {}", "K"),
            ("exports.g = exports.h = g\nexports.h = K", "K"),
            ("exports[`g`] = g", "g"),
            ("exports[g] = g", ""),
            ("exports.g ||= g", ""),
            ("exports.g = (g)", ""),
            ("exports.a.b = g", ""),
            ("{ let g = 1; exports.g = g }", ""),
            ("if (c) { exports.g = g }", "g"),
            ("Object.defineProperty(exports, 'g', { value: g })", ""),
            ("export { g }", "g"),
            ("export default K", "K"),
            ("export {}\nmodule.exports = K", ""),
        ] {
            assert_eq!(names(text), expected, "{text}");
        }
    }
}
