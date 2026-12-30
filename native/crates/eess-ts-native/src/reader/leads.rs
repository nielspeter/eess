//! What the names of a file lead to, as the walk over a class's ancestors follows them (bug 1191): a name
//! that is another name, what a namespace holds, and what a module is or hands out by a value and not by an
//! `export`. What an `import` or an `export` writes is in the module's tables ([`super::exports`]).
use std::collections::{HashMap, HashSet};

use oxc_ast::ast::*;
use oxc_semantic::Scoping;
use oxc_syntax::scope::ScopeId;

use super::exports::{awaited_import, import_source, literal_key, require_source, symbol_number};

/// Where a name starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    /// A name of the file, by its symbol.
    Symbol(u32),
    /// A module, by its specifier: `require('s')` in a JavaScript file, `await import('s')`.
    Module(String),
}

/// A dotted name: where it starts, and the members read of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lead {
    pub start: Start,
    pub path: Vec<String>,
}

impl Lead {
    fn to(symbol: u32) -> Lead {
        Lead {
            start: Start::Symbol(symbol),
            path: Vec::new(),
        }
    }
    /// The dotted name that `expression` is, where it is one.
    pub(super) fn of(expression: &Expression, scoping: &Scoping, javascript: bool) -> Option<Lead> {
        let mut path = Vec::new();
        let mut at = expression.without_parentheses();
        let start = loop {
            match at {
                Expression::StaticMemberExpression(member) => {
                    path.push(member.property.name.to_string());
                    at = member.object.without_parentheses();
                }
                Expression::ComputedMemberExpression(member) => {
                    path.push(literal_key(member)?);
                    at = member.object.without_parentheses();
                }
                Expression::Identifier(id) => {
                    let symbol = scoping.get_reference(id.reference_id()).symbol_id()?;
                    break Start::Symbol(symbol_number(symbol));
                }
                other => {
                    let required = javascript.then(|| require_source(other)).flatten();
                    let source =
                        required.or_else(|| awaited_import(other).and_then(import_source))?;
                    break Start::Module(source);
                }
            }
        };
        path.reverse();
        Some(Lead { start, path })
    }
    /// The same name with `more` read of it.
    fn then(&self, more: &[String]) -> Lead {
        Lead {
            start: self.start.clone(),
            path: self.path.iter().chain(more).cloned().collect(),
        }
    }
}

/// What the names of a file lead to.
#[derive(Clone, Debug, Default)]
pub struct Leads {
    /// Each name that is another, whatever that is: `import X = N.Base`, `const { Base: X } = require('s')`.
    pub aliases: HashMap<u32, Lead>,
    /// Each name whose value is another's, and that is no type: `const X = Base`, `declare const X: typeof Base`.
    pub constants: HashMap<u32, Lead>,
    /// What is read of a name by a member: what a namespace exports, what an object literal or a member
    /// assignment gives a name of the file. None where an object has the member and what it is is not known.
    pub members: HashMap<u32, Vec<(String, Option<Lead>)>>,
    /// Each name whose value is not followed: `const x = f()`, and an object that spreads another.
    pub unknown: HashSet<u32>,
    /// The value that the module is: `export = N`, `module.exports = Base`.
    pub whole: Option<Lead>,
    /// Each name a CommonJS module hands out as another: `exports.X = Base`, `module.exports = { X: Base }`.
    /// None as in [`Leads::members`].
    pub handed: HashMap<String, Option<Lead>>,
    /// Each `...require('s')` of a `module.exports = { … }`. None for one that is not followed, and for a module
    /// that is a value which is not: `module.exports = f()`.
    pub spread: Vec<Option<Lead>>,
}

impl Leads {
    /// `const X = Base`, `const { Base: X } = n`: a name bound to another name, or to a member of it; and the
    /// members of an object literal that are names.
    pub(super) fn declarator(
        &mut self,
        it: &VariableDeclarator,
        scoping: &Scoping,
        javascript: bool,
    ) {
        if let Some(annotation) = &it.type_annotation {
            if let Some(lead) = typeof_one(&annotation.type_annotation, scoping) {
                bind(&mut self.constants, &it.id, &lead);
            }
            return;
        }
        let init = it.init.as_ref().map(Expression::without_parentheses);
        if let (BindingPattern::BindingIdentifier(id), Some(Expression::ObjectExpression(object))) =
            (&it.id, init)
        {
            let symbol = symbol_number(id.symbol_id());
            let properties = named_properties(object, scoping, javascript);
            self.members.entry(symbol).or_default().extend(properties);
            if object.properties.iter().any(ObjectPropertyKind::is_spread) {
                self.unknown.insert(symbol);
            }
            return;
        }
        if let Some(lead) = init.and_then(|init| Lead::of(init, scoping, javascript)) {
            // TypeScript reads what a `require()` gives as it reads an import.
            let required = javascript && matches!(lead.start, Start::Module(_));
            let names = if required {
                &mut self.aliases
            } else {
                &mut self.constants
            };
            bind(names, &it.id, &lead);
        } else if let BindingPattern::BindingIdentifier(id) = &it.id {
            self.unknown.insert(symbol_number(id.symbol_id()));
        }
    }
    /// `import X = N.Base`.
    pub(super) fn import_equals(&mut self, it: &TSImportEqualsDeclaration, scoping: &Scoping) {
        let mut path = Vec::new();
        let root = match &it.module_reference {
            TSModuleReference::IdentifierReference(root) => Some(&**root),
            TSModuleReference::QualifiedName(name) => qualified(name, &mut path),
            TSModuleReference::ExternalModuleReference(_) => None,
        };
        let symbol = root.and_then(|id| scoping.get_reference(id.reference_id()).symbol_id());
        if let Some(symbol) = symbol {
            let lead = Lead::to(symbol_number(symbol)).then(&path);
            self.aliases.insert(symbol_number(it.id.symbol_id()), lead);
        }
    }
    /// With what the file's namespaces export, what the assignments of a CommonJS module say, and what an
    /// `export =` names.
    pub(super) fn with_module(
        mut self,
        commonjs: Leads,
        program: &Program,
        scoping: &Scoping,
        namespaces: &Namespaces,
    ) -> Leads {
        // A namespace of types may have the name of an object: what it exports is its own first.
        let objects = std::mem::take(&mut self.members);
        for (owner, members) in &namespaces.members {
            for (name, lead) in members {
                self.member(*owner, name.clone(), lead.clone());
            }
        }
        for (owner, members) in objects.into_iter().chain(commonjs.members) {
            self.members.entry(owner).or_default().extend(members);
        }
        let assigned = || {
            let mut statements = program.body.iter();
            statements.find_map(|statement| match statement {
                Statement::TSExportAssignment(it) => Lead::of(&it.expression, scoping, false),
                _ => None,
            })
        };
        self.whole = commonjs.whole.or_else(assigned);
        self.handed = commonjs.handed;
        self.spread = commonjs.spread;
        self
    }
    pub(super) fn member(&mut self, owner: u32, name: String, lead: Lead) {
        let members = self.members.entry(owner).or_default();
        members.push((name, Some(lead)));
    }
}

/// Each name of `pattern`, bound to `lead` or to the member of it that the pattern takes.
fn bind(names: &mut HashMap<u32, Lead>, pattern: &BindingPattern, lead: &Lead) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            names.insert(symbol_number(id.symbol_id()), lead.clone());
        }
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                if let Some(name) = property.key.static_name()
                    && let Some(name) = name.as_str()
                {
                    bind(names, &property.value, &lead.then(&[name.to_string()]));
                }
            }
        }
        BindingPattern::ArrayPattern(_) | BindingPattern::AssignmentPattern(_) => {}
    }
}

/// The names of a dotted type name after its root, which it gives.
fn qualified<'e, 'a>(
    name: &'e TSQualifiedName<'a>,
    path: &mut Vec<String>,
) -> Option<&'e IdentifierReference<'a>> {
    let root = match &name.left {
        TSTypeName::IdentifierReference(root) => Some(&**root),
        TSTypeName::QualifiedName(inner) => qualified(inner, path),
        TSTypeName::ThisExpression(_) => None,
    };
    path.push(name.right.name.to_string());
    root
}

/// The name that `typeof Base` is of, alone or in an intersection where no other is: `declare const X:
/// Constructor<Mixed> & typeof Base`, as TypeScript declares the base of a class that extends a call.
fn typeof_one(ty: &TSType, scoping: &Scoping) -> Option<Lead> {
    match ty {
        TSType::TSParenthesizedType(inner) => typeof_one(&inner.type_annotation, scoping),
        TSType::TSTypeQuery(query) => {
            let mut path = Vec::new();
            let root = match &query.expr_name {
                TSTypeQueryExprName::IdentifierReference(root) => &**root,
                TSTypeQueryExprName::QualifiedName(name) => qualified(name, &mut path)?,
                _ => return None,
            };
            let symbol = scoping.get_reference(root.reference_id()).symbol_id()?;
            Some(Lead::to(symbol_number(symbol)).then(&path))
        }
        TSType::TSIntersectionType(parts) => {
            let mut found = parts.types.iter().filter_map(|t| typeof_one(t, scoping));
            let one = found.next()?;
            found.next().is_none().then_some(one)
        }
        _ => None,
    }
}

/// The names of an object literal, each with the name that its value is. None where that is not known: the value
/// is no name, or a spread after it may have the name too.
pub(super) fn named_properties(
    object: &ObjectExpression,
    scoping: &Scoping,
    javascript: bool,
) -> Vec<(String, Option<Lead>)> {
    let last_spread = object
        .properties
        .iter()
        .rposition(ObjectPropertyKind::is_spread);
    let properties = object.properties.iter().enumerate();
    let properties = properties.filter_map(|(at, property)| {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        let name = property.key.static_name()?.as_str()?.to_string();
        let lead = Lead::of(&property.value, scoping, javascript);
        Some((name, lead.filter(|_| last_spread < Some(at))))
    });
    properties.collect()
}

/// The namespaces of a file: what each exports, and which block of the file is whose.
pub(crate) struct Namespaces<'s> {
    scoping: &'s Scoping,
    line_starts: &'s [u32],
    /// Of a namespace of several blocks, those of each.
    pub members: HashMap<u32, Vec<(String, Lead)>>,
    blocks: HashMap<ScopeId, u32>,
}

impl<'s> Namespaces<'s> {
    pub(super) fn of(
        program: &Program,
        scoping: &'s Scoping,
        line_starts: &'s [u32],
        declaration_file: bool,
    ) -> Namespaces<'s> {
        let mut namespaces = Namespaces::none(scoping);
        namespaces.line_starts = line_starts;
        namespaces.block(&program.body, declaration_file);
        namespaces
    }
    /// Those of a file read for the matchers alone, of which nothing is asked.
    pub(super) fn none(scoping: &'s Scoping) -> Namespaces<'s> {
        Namespaces {
            scoping,
            line_starts: &[],
            members: HashMap::new(),
            blocks: HashMap::new(),
        }
    }
    fn block(&mut self, statements: &[Statement], ambient: bool) {
        for statement in statements {
            let declaration = match statement {
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                other => other.as_declaration(),
            };
            match declaration {
                Some(Declaration::TSNamespaceDeclaration(it)) => {
                    self.namespace(it, ambient || it.declare);
                }
                Some(Declaration::TSGlobalDeclaration(it)) => self.block(&it.body.body, true),
                Some(Declaration::TSExternalModuleDeclaration(it)) => {
                    if let Some(body) = &it.body {
                        self.block(&body.body, true);
                    }
                }
                _ => {}
            }
        }
    }
    fn namespace(&mut self, it: &TSNamespaceDeclaration, ambient: bool) {
        let symbol = symbol_number(it.id.symbol_id());
        if let Some(scope) = it.scope_id.get() {
            self.blocks.insert(scope, symbol);
        }
        let exported =
            super::exports::namespace_members(it, ambient, self.scoping, self.line_starts);
        let members = self.members.entry(symbol).or_default();
        members.extend(
            exported
                .into_iter()
                .map(|(name, member, ..)| (name, Lead::to(member))),
        );
        match &it.body {
            TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) => {
                self.namespace(inner, ambient);
            }
            TSNamespaceDeclarationBody::TSModuleBlock(body) => self.block(&body.body, ambient),
        }
    }
    /// The symbol that a declaration makes.
    pub(crate) fn declared(id: &BindingIdentifier) -> u32 {
        symbol_number(id.symbol_id())
    }
    /// Whether a declaration stands at the top of the file.
    pub(crate) fn at_top(&self, id: &BindingIdentifier) -> bool {
        self.scoping.symbol_scope_id(id.symbol_id()) == self.scoping.root_scope_id()
    }
    /// The symbol that a name written in the file refers to. One that another block of the same namespace
    /// exports is found there: the parser's own table holds each block apart.
    pub(crate) fn symbol(&self, id: &IdentifierReference) -> Option<u32> {
        let reference = self.scoping.get_reference(id.reference_id());
        if let Some(symbol) = reference.symbol_id() {
            return Some(symbol_number(symbol));
        }
        self.scoping
            .scope_ancestors(reference.scope_id())
            .filter_map(|scope| self.members.get(self.blocks.get(&scope)?))
            .flatten()
            .find_map(|(name, lead)| match &lead.start {
                Start::Symbol(symbol) if name == id.name.as_str() => Some(*symbol),
                _ => None,
            })
    }
}
