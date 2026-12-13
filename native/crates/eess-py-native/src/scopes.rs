//! The scopes of a module (plan 0686, task 17): its module, class and function scopes, each with
//! the names it binds and reads and how each resolves, as CPython's `symtable` gives them for the
//! code as written. The compiler's own scopes (annotation and type-parameter scopes) are folded into
//! the scope around them and the names it makes are left out (`conformance/SCHEMA.md`,
//! `eess-py-facts/1`). Lambdas, comprehensions, annotation scopes and type parameters are task 18's.
//!
//! Two passes, as CPython's: the walk records each scope's names and how each is used; then each
//! name is resolved (`analyze`): a name a function binds is local, one it only reads is free when an
//! enclosing function binds it and global otherwise; a class's names are not visible to the
//! functions in it; a name a nested function reads passes through the scopes between as free. The
//! walk recurses where scopes nest, which the depth guard bounds (spike 0687).

use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{
    ExceptHandler, Expr, ExprContext, ExprLambda, ModModule, Parameters, Pattern, Stmt,
    StmtClassDef, StmtFunctionDef,
};
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextSize};
use serde::Serialize;

use crate::PyVersion;

/// A scope and what it holds, the scopes in it in source order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Scope {
    pub kind: ScopeKind,
    /// `top` for the module, as `symtable` names it; a function's or a class's name.
    pub name: String,
    /// The line of `def` or `class`; 0 for the module.
    pub line: usize,
    /// Its names, by name.
    pub symbols: Vec<Symbol>,
    pub children: Vec<Scope>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ScopeKind {
    Module,
    Class,
    Function,
}

/// A name of a scope, and the `symtable.Symbol` answers that are true of it, in a fixed order:
/// `parameter`, `imported`, `assigned`, `referenced`, `local`, `global`, `declared_global`,
/// `nonlocal`, `free`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Symbol {
    pub name: String,
    pub flags: Vec<&'static str>,
}

/// How a scope uses a name, as the walk finds it.
#[derive(Debug, Clone, Copy, Default)]
struct Use {
    parameter: bool,
    imported: bool,
    assigned: bool,
    referenced: bool,
    declared_global: bool,
    nonlocal: bool,
}

impl Use {
    fn binds(self) -> bool {
        self.parameter || self.imported || self.assigned
    }
}

/// Where a name resolves, as CPython's analysis decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Resolved {
    Local,
    GlobalImplicit,
    GlobalExplicit,
    Free,
}

/// A scope while it is walked and analysed.
struct Node {
    kind: ScopeKind,
    name: String,
    line: usize,
    uses: BTreeMap<String, Use>,
    /// Names a scope inside it reads freely and it only passes through.
    passed: BTreeSet<String>,
    resolved: BTreeMap<String, Resolved>,
    children: Vec<Node>,
}

/// The scopes of `module`, read from `source`, as `version` reads it.
pub(crate) fn read(source: &str, module: &ModModule, version: PyVersion) -> Scope {
    let mut walk = Walk {
        index: LineIndex::from_source_text(source),
        version,
        current: Node::new(ScopeKind::Module, "top".to_owned(), 0),
        around: Vec::new(),
    };
    walk.visit_body(&module.body);
    let mut module = walk.current;
    analyze(&mut module, &BTreeSet::new());
    scope(&module)
}

impl Node {
    fn new(kind: ScopeKind, name: String, line: usize) -> Self {
        Node {
            kind,
            name,
            line,
            uses: BTreeMap::new(),
            passed: BTreeSet::new(),
            resolved: BTreeMap::new(),
            children: Vec::new(),
        }
    }

    fn mark(&mut self, name: &str, set: impl FnOnce(&mut Use)) {
        set(self.uses.entry(name.to_owned()).or_default());
    }
}

struct Walk {
    index: LineIndex,
    version: PyVersion,
    /// The scope being walked.
    current: Node,
    /// The scopes around it, the module first.
    around: Vec<Node>,
}

impl Walk {
    fn line(&self, offset: TextSize) -> usize {
        self.index.line_index(offset).get()
    }

    fn mark(&mut self, name: &str, set: impl FnOnce(&mut Use)) {
        self.current.mark(name, set);
    }

    /// The module's scope, wherever the walk is.
    fn module(&mut self) -> &mut Node {
        match self.around.first_mut() {
            Some(module) => module,
            None => &mut self.current,
        }
    }

    /// Walks in a new scope, a child of the current one, and returns to the current one.
    fn enter(&mut self, kind: ScopeKind, name: String, line: usize, walk: impl FnOnce(&mut Self)) {
        let parent = std::mem::replace(&mut self.current, Node::new(kind, name, line));
        self.around.push(parent);
        walk(self);
        // The walk pushed the parent; the stack is never empty here.
        let parent = self
            .around
            .pop()
            .unwrap_or_else(|| Node::new(ScopeKind::Module, String::new(), 0));
        let child = std::mem::replace(&mut self.current, parent);
        self.current.children.push(child);
    }

    fn parameters(&mut self, parameters: &Parameters) {
        for parameter in parameters.iter() {
            self.mark(parameter.name().id.as_str(), |u| u.parameter = true);
        }
    }

    /// What CPython evaluates in the scope around a function before it enters the function: the
    /// defaults and the decorators. Annotations are task 18's.
    fn around_function(&mut self, function: &StmtFunctionDef) {
        for parameter in function.parameters.iter_non_variadic_params() {
            if let Some(default) = parameter.default.as_deref() {
                self.visit_expr(default);
            }
        }
        for decorator in &function.decorator_list {
            self.visit_expr(&decorator.expression);
        }
    }

    fn function(&mut self, function: &StmtFunctionDef) {
        self.around_function(function);
        self.mark(function.name.id.as_str(), |u| u.assigned = true);
        let line = self.line(function.name.start());
        self.enter(
            ScopeKind::Function,
            function.name.id.to_string(),
            line,
            |walk| {
                walk.parameters(&function.parameters);
                walk.visit_body(&function.body);
            },
        );
    }

    fn class(&mut self, class: &StmtClassDef) {
        if let Some(arguments) = &class.arguments {
            self.visit_arguments(arguments);
        }
        for decorator in &class.decorator_list {
            self.visit_expr(&decorator.expression);
        }
        self.mark(class.name.id.as_str(), |u| u.assigned = true);
        let line = self.line(class.name.start());
        self.enter(ScopeKind::Class, class.name.id.to_string(), line, |walk| {
            walk.visit_body(&class.body);
        });
    }

    fn lambda(&mut self, lambda: &ExprLambda) {
        if let Some(parameters) = &lambda.parameters {
            for parameter in parameters.iter_non_variadic_params() {
                if let Some(default) = parameter.default.as_deref() {
                    self.visit_expr(default);
                }
            }
        }
        let name = match self.version {
            PyVersion::Py312 | PyVersion::Py313 | PyVersion::Py314 => "lambda",
            PyVersion::Py315 => "<lambda>",
        };
        let line = self.line(lambda.start());
        self.enter(ScopeKind::Function, name.to_owned(), line, |walk| {
            if let Some(parameters) = &lambda.parameters {
                walk.parameters(parameters);
            }
            walk.visit_expr(&lambda.body);
        });
    }
}

/// The scope tree of `node`, its names resolved.
fn scope(node: &Node) -> Scope {
    let mut names: BTreeSet<&String> = node.uses.keys().collect();
    names.extend(&node.passed);
    Scope {
        kind: node.kind,
        name: node.name.clone(),
        line: node.line,
        symbols: names
            .into_iter()
            .map(|name| Symbol {
                name: name.clone(),
                flags: flags(node, name),
            })
            .collect(),
        children: node.children.iter().map(scope).collect(),
    }
}

/// The `symtable.Symbol` answers true of `name` in `node`.
fn flags(node: &Node, name: &str) -> Vec<&'static str> {
    let used = node.uses.get(name).copied().unwrap_or_default();
    let resolved = node.resolved.get(name).copied();
    let module = node.kind == ScopeKind::Module;
    let local = resolved == Some(Resolved::Local) || (module && used.binds());
    let global = matches!(
        resolved,
        Some(Resolved::GlobalImplicit | Resolved::GlobalExplicit)
    ) || (module && used.binds());
    [
        ("parameter", used.parameter),
        ("imported", used.imported),
        ("assigned", used.assigned),
        ("referenced", used.referenced),
        ("local", local),
        ("global", global),
        ("declared_global", used.declared_global),
        ("nonlocal", used.nonlocal),
        ("free", resolved == Some(Resolved::Free)),
    ]
    .into_iter()
    .filter_map(|(flag, set)| set.then_some(flag))
    .collect()
}

/// Resolves the names of `node` and of the scopes in it, `bound` being the names the enclosing
/// functions bind; returns the names `node` reads freely from a scope around it.
fn analyze(node: &mut Node, bound: &BTreeSet<String>) -> BTreeSet<String> {
    let kind = node.kind;
    let mut free = BTreeSet::new();
    for (name, used) in &node.uses {
        let resolved = if used.declared_global {
            Resolved::GlobalExplicit
        } else if used.nonlocal {
            Resolved::Free
        } else if used.binds() {
            Resolved::Local
        } else if kind != ScopeKind::Module && bound.contains(name) {
            Resolved::Free
        } else {
            Resolved::GlobalImplicit
        };
        if resolved == Resolved::Free {
            free.insert(name.clone());
        }
        node.resolved.insert(name.clone(), resolved);
    }
    // The names the scopes inside it see as bound by a function around them: a function's own
    // locals join; a class's do not; the module's are globals.
    let inner_bound: BTreeSet<String> = match kind {
        ScopeKind::Module => BTreeSet::new(),
        ScopeKind::Class => bound.clone(),
        ScopeKind::Function => bound
            .iter()
            .cloned()
            .chain(
                node.resolved
                    .iter()
                    .filter(|(_, resolved)| **resolved == Resolved::Local)
                    .map(|(name, _)| name.clone()),
            )
            .collect(),
    };
    let mut inner_free = BTreeSet::new();
    for child in &mut node.children {
        inner_free.extend(analyze(child, &inner_bound));
    }
    for name in inner_free {
        let bound_here =
            kind == ScopeKind::Function && node.resolved.get(&name) == Some(&Resolved::Local);
        if bound_here || kind == ScopeKind::Module {
            continue;
        }
        // A free name of a scope inside passes through this one as free, unless it uses it.
        if !node.uses.contains_key(&name) {
            node.passed.insert(name.clone());
            node.resolved.insert(name.clone(), Resolved::Free);
        }
        free.insert(name);
    }
    free
}

impl<'a> Visitor<'a> for Walk {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::ClassDef(class) => self.class(class),
            Stmt::Import(import) => {
                for alias in &import.names {
                    let bound = match &alias.asname {
                        Some(asname) => asname.id.as_str(),
                        None => alias.name.id.split('.').next().unwrap_or_default(),
                    };
                    self.mark(bound, |u| u.imported = true);
                }
            }
            Stmt::ImportFrom(from) => {
                for alias in &from.names {
                    let bound = alias.asname.as_ref().unwrap_or(&alias.name).id.as_str();
                    if bound != "*" {
                        self.mark(bound, |u| u.imported = true);
                    }
                }
            }
            // The value is read in the compiler's own scope for the alias, folded away here.
            // Its name, a name stored, binds; nothing else is read here.
            Stmt::TypeAlias(alias) => self.visit_expr(&alias.name),
            // A name declared global in any scope is entered in the module's table as declared
            // global too, as CPython enters it.
            Stmt::Global(global) => {
                for name in &global.names {
                    self.mark(name.id.as_str(), |u| u.declared_global = true);
                    self.module()
                        .mark(name.id.as_str(), |u| u.declared_global = true);
                }
            }
            Stmt::Nonlocal(nonlocal) => {
                for name in &nonlocal.names {
                    self.mark(name.id.as_str(), |u| u.nonlocal = true);
                }
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(name) => {
                let id = name.id.as_str();
                // Stored or deleted binds; `Invalid` is only in a tree with errors, never read here.
                if name.ctx == ExprContext::Load {
                    self.mark(id, |u| u.referenced = true);
                } else {
                    self.mark(id, |u| u.assigned = true);
                }
            }
            Expr::Lambda(lambda) => self.lambda(lambda),
            _ => visitor::walk_expr(self, expr),
        }
    }

    fn visit_pattern(&mut self, pattern: &'a Pattern) {
        let bound = match pattern {
            Pattern::MatchAs(alias) => alias.name.as_ref(),
            Pattern::MatchStar(star) => star.name.as_ref(),
            Pattern::MatchMapping(mapping) => mapping.rest.as_ref(),
            _ => None,
        };
        if let Some(name) = bound {
            self.mark(name.id.as_str(), |u| u.assigned = true);
        }
        visitor::walk_pattern(self, pattern);
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(clause) = handler;
        if let Some(name) = &clause.name {
            self.mark(name.id.as_str(), |u| u.assigned = true);
        }
        visitor::walk_except_handler(self, handler);
    }
}
