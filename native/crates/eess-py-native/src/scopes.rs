//! The scopes of a module (plan 0686, tasks 17 and 18): its module, class and function scopes
//! (lambdas and generator expressions among them), each with the names it binds and reads and how
//! each resolves, as CPython's `symtable` gives them for the code as written. The compiler's own
//! scopes (annotation and type-parameter scopes) are folded into the scope around them and the
//! names it makes are left out (`conformance/SCHEMA.md`, `eess-py-facts/1`).
//!
//! What the versions differ in: annotations are read in the scope they are written in on 3.12 and
//! 3.13, and in the compiler's annotation scopes from 3.14, so no scope of the code reads them; a
//! lambda's scope is `lambda` to 3.14 and `<lambda>` on 3.15, a generator expression's `genexpr`
//! and `<genexpr>`. A list, set or dict comprehension has no scope of its own (PEP 709).
//!
//! Two passes, as CPython's: the walk records each scope's names and how each is used; then each
//! name is resolved (`analyze`): a name a function binds is local, one it only reads is free when an
//! enclosing function binds it and global otherwise; a class's names are not visible to the
//! functions in it; a name a nested function reads passes through the scopes between as free. The
//! walk recurses where scopes nest, which the depth guard bounds (spike 0687).

use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{
    Comprehension, ExceptHandler, Expr, ExprContext, ExprGenerator, ExprLambda, ModModule,
    Parameters, Pattern, Stmt, StmtAnnAssign, StmtClassDef, StmtFunctionDef, TypeParam, TypeParams,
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
    /// Read inside a list, set or dict comprehension and not bound by it (PEP 709 inlines the
    /// comprehension): CPython marks the name referenced in the scope around it only when that
    /// scope does not bind it.
    comprehension_read: bool,
}

impl Use {
    fn binds(self) -> bool {
        self.parameter || self.imported || self.assigned
    }

    /// Read here, as CPython's table counts reading.
    fn reads(self) -> bool {
        self.referenced || (self.comprehension_read && !self.binds())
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
    /// The compiler's type-parameter scope of a generic function or class: it binds the type
    /// parameters and takes part in resolving names, and is folded away in the output.
    hidden: bool,
    /// What each name its imports bind was imported from: `os` for `import os` and
    /// `import os.path`, `os.path` for `import os.path as p`, `os.environ` for
    /// `from os import environ`; `None` for a relative import.
    imports: BTreeMap<String, Vec<Option<String>>>,
    /// A module with a `*` import: a name it does not bind may come from it.
    star: bool,
    /// A method's first parameter (`self`, `cls`).
    receiver: Option<String>,
    /// Where each name is read or bound in it.
    names: Vec<(TextSize, String)>,
    /// Where each call is in it.
    calls: Vec<TextSize>,
}

/// What a name in a call or a reference resolves to (plan 0686, task 19), through the scopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Imported, from this dotted name.
    Import(String),
    /// Bound by no scope of the module: a builtin, or a name that is not defined.
    Unbound,
    /// Bound otherwise than by an import: assigned, a parameter, a definition.
    Local,
    /// A method's first parameter: what its attributes are is not known here.
    Receiver,
    /// Not resolved, for this reason: `star-import`, `relative-import`, `imported-twice`.
    Declined(&'static str),
}

/// Where calls and names are, by offset: the path of the scope each is in (`top/outer/inner`),
/// and for a name what it resolves to.
#[derive(Debug, Default)]
pub(crate) struct Bindings {
    pub names: BTreeMap<TextSize, (String, Origin)>,
    pub calls: BTreeMap<TextSize, String>,
}

/// The scopes of `module`, read from `source`, as `version` reads it, and where its calls and
/// names resolve.
pub(crate) fn read(source: &str, module: &ModModule, version: PyVersion) -> (Scope, Bindings) {
    let mut walk = Walk {
        index: LineIndex::from_source_text(source),
        version,
        current: Node::new(ScopeKind::Module, "top".to_owned(), 0),
        globals: BTreeSet::new(),
        comprehensions: Vec::new(),
        quiet: false,
    };
    walk.visit_body(&module.body);
    let mut module = walk.current;
    // A name declared global in any scope is entered in the module's table as declared global
    // too, as CPython enters it.
    for name in &walk.globals {
        module.mark(name, |u| u.declared_global = true);
    }
    analyze(&mut module, &BTreeSet::new());
    let mut bindings = Bindings::default();
    resolve_all(&module, &mut Vec::new(), &mut bindings);
    (scope(&module), bindings)
}

/// Resolves each name and places each call of `node` and of the scopes in it, `chain` being the
/// scopes around `node`. A name or call in a hidden scope (an annotation from 3.14, a generic
/// class's bases, a type alias's value) is placed in the nearest scope of the code around it, and
/// resolved by that scope's table, as CPython's table for the scope it is written in has it.
fn resolve_all<'n>(node: &'n Node, chain: &mut Vec<&'n Node>, bindings: &mut Bindings) {
    chain.push(node);
    let visible = chain
        .iter()
        .rposition(|scope| !scope.hidden)
        .unwrap_or_default();
    let place = chain.get(..=visible).unwrap_or_default();
    let path = place
        .iter()
        .filter(|scope| !scope.hidden)
        .map(|scope| scope.name.as_str())
        .collect::<Vec<_>>()
        .join("/");
    for (at, name) in &node.names {
        bindings
            .names
            .insert(*at, (path.clone(), resolve(name, place)));
    }
    for at in &node.calls {
        bindings.calls.insert(*at, path.clone());
    }
    for child in &node.children {
        resolve_all(child, chain, bindings);
    }
    chain.pop();
}

/// What `name`, read in the last scope of `chain`, resolves to.
fn resolve(name: &str, chain: &[&Node]) -> Origin {
    // The chain holds the module at least.
    chain
        .first()
        .zip(chain.last())
        .map_or(Origin::Unbound, |(module, here)| {
            resolve_in(name, module, here, chain)
        })
}

fn resolve_in(name: &str, module: &Node, here: &Node, chain: &[&Node]) -> Origin {
    let binder = if here.kind == ScopeKind::Module {
        Some(here)
    } else {
        match here.resolved.get(name) {
            Some(Resolved::Local) => Some(here),
            // The nearest function around that binds it; a class's names are not seen.
            Some(Resolved::Free) => chain.iter().rev().skip(1).copied().find(|scope| {
                scope.kind != ScopeKind::Class && scope.resolved.get(name) == Some(&Resolved::Local)
            }),
            _ => Some(module),
        }
    };
    // A free name always has a function around that binds it.
    binder.map_or(Origin::Local, |binder| bound_by(name, binder, module))
}

/// What `name` is, `binder` being the scope that binds it or the module.
fn bound_by(name: &str, binder: &Node, module: &Node) -> Origin {
    let used = binder.uses.get(name).copied().unwrap_or_default();
    if !used.binds() {
        return if module.star {
            Origin::Declined("star-import")
        } else {
            Origin::Unbound
        };
    }
    if used.imported && !used.assigned && !used.parameter {
        let origins: BTreeSet<&Option<String>> =
            binder.imports.get(name).into_iter().flatten().collect();
        return match origins.into_iter().collect::<Vec<_>>().as_slice() {
            [Some(origin)] => Origin::Import(origin.clone()),
            origins if origins.iter().any(|origin| origin.is_none()) => {
                Origin::Declined("relative-import")
            }
            _ => Origin::Declined("imported-twice"),
        };
    }
    if used.parameter && binder.receiver.as_deref() == Some(name) {
        return Origin::Receiver;
    }
    Origin::Local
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
            hidden: false,
            imports: BTreeMap::new(),
            star: false,
            receiver: None,
            names: Vec::new(),
            calls: Vec::new(),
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
    /// The names `global` statements declare, in any scope.
    globals: BTreeSet<String>,
    /// The names the list, set and dict comprehensions being walked bind, innermost last.
    comprehensions: Vec<BTreeSet<String>>,
    /// Walking what CPython never evaluates: names are placed, and no scope uses them.
    quiet: bool,
}

impl Walk {
    fn line(&self, offset: TextSize) -> usize {
        self.index.line_index(offset).get()
    }

    fn mark(&mut self, name: &str, set: impl FnOnce(&mut Use)) {
        self.current.mark(name, set);
    }

    /// Walks in a new scope, a child of the current one, and returns to the current one.
    fn enter(&mut self, kind: ScopeKind, name: String, line: usize, walk: impl FnOnce(&mut Self)) {
        let parent = std::mem::replace(&mut self.current, Node::new(kind, name, line));
        walk(self);
        let child = std::mem::replace(&mut self.current, parent);
        self.current.children.push(child);
    }

    fn parameters(&mut self, parameters: &Parameters) {
        for parameter in parameters.iter() {
            self.mark(parameter.name().id.as_str(), |u| u.parameter = true);
        }
    }

    /// Whether this version reads annotations in the scope they are written in (3.12, 3.13), or
    /// in the compiler's annotation scopes, which no scope of the code sees (3.14 on).
    fn reads_annotations(&self) -> bool {
        matches!(self.version, PyVersion::Py312 | PyVersion::Py313)
    }

    /// A function's annotations: read here on 3.12 and 3.13, and from 3.14 in a hidden annotation
    /// scope here, whose free names pass through the scopes around it as CPython's do.
    fn annotations(&mut self, function: &StmtFunctionDef) {
        let annotations: Vec<&Expr> = function
            .parameters
            .iter()
            .filter_map(ruff_python_ast::AnyParameterRef::annotation)
            .chain(function.returns.as_deref())
            .collect();
        self.read_annotations(&annotations);
    }

    fn read_annotations(&mut self, annotations: &[&Expr]) {
        if self.reads_annotations() {
            for annotation in annotations {
                self.visit_expr(annotation);
            }
        } else if !annotations.is_empty() {
            self.enter(ScopeKind::Function, "__annotate__".to_owned(), 0, |walk| {
                walk.current.hidden = true;
                for annotation in annotations {
                    walk.visit_expr(annotation);
                }
            });
        }
    }

    /// Walks `inside` in the compiler's type-parameter scope of a generic definition when it has
    /// type parameters (`params`), else in the current scope.
    fn generic(
        &mut self,
        params: Option<&TypeParams>,
        name: &str,
        line: usize,
        inside: impl FnOnce(&mut Self),
    ) {
        let Some(params) = params.filter(|params| !params.type_params.is_empty()) else {
            return inside(self);
        };
        self.enter(ScopeKind::Function, name.to_owned(), line, |walk| {
            walk.current.hidden = true;
            for param in &params.type_params {
                walk.mark(param.name().id.as_str(), |u| u.assigned = true);
            }
            // Bounds and defaults are read in the type-parameter scope (lazily, in scopes of its
            // own, which pass their free names through it the same).
            for param in &params.type_params {
                let (bound, default) = match param {
                    TypeParam::TypeVar(var) => (var.bound.as_deref(), var.default.as_deref()),
                    TypeParam::ParamSpec(spec) => (None, spec.default.as_deref()),
                    TypeParam::TypeVarTuple(var) => (None, var.default.as_deref()),
                };
                for expr in bound.into_iter().chain(default) {
                    walk.visit_expr(expr);
                }
            }
            inside(walk);
        });
    }

    fn function(&mut self, function: &StmtFunctionDef) {
        // Defaults and decorators are read in the scope around it, a generic one's too.
        for parameter in function.parameters.iter_non_variadic_params() {
            if let Some(default) = parameter.default.as_deref() {
                self.visit_expr(default);
            }
        }
        for decorator in &function.decorator_list {
            self.visit_expr(&decorator.expression);
        }
        self.mark(function.name.id.as_str(), |u| u.assigned = true);
        let line = self.line(function.name.start());
        let name = function.name.id.to_string();
        // A method's first parameter is its receiver.
        let receiver = (self.current.kind == ScopeKind::Class)
            .then(|| {
                let parameters = &function.parameters;
                parameters.posonlyargs.iter().chain(&parameters.args).next()
            })
            .flatten()
            .map(|parameter| parameter.parameter.name.id.to_string());
        self.generic(function.type_params.as_deref(), &name, line, |walk| {
            walk.annotations(function);
            walk.enter(ScopeKind::Function, name.clone(), line, |walk| {
                walk.current.receiver = receiver;
                walk.parameters(&function.parameters);
                walk.visit_body(&function.body);
            });
        });
    }

    fn class(&mut self, class: &StmtClassDef) {
        for decorator in &class.decorator_list {
            self.visit_expr(&decorator.expression);
        }
        self.mark(class.name.id.as_str(), |u| u.assigned = true);
        let line = self.line(class.name.start());
        let name = class.name.id.to_string();
        // A generic class's bases are read in its type-parameter scope.
        self.generic(class.type_params.as_deref(), &name, line, |walk| {
            if let Some(arguments) = &class.arguments {
                walk.visit_arguments(arguments);
            }
            walk.enter(ScopeKind::Class, name.clone(), line, |walk| {
                walk.visit_body(&class.body);
            });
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

    /// A list, set or dict comprehension, inlined in the scope around it (PEP 709): its first
    /// iterable is read there; the names its targets bind are its own, and what else it reads is
    /// read as `Use::comprehension_read` says.
    fn comprehension(&mut self, generators: &[Comprehension], elements: &[&Expr]) {
        // A comprehension has at least one clause; its first iterable is read outside it.
        generators
            .first()
            .into_iter()
            .for_each(|first| self.visit_expr(&first.iter));
        let mut bound = BTreeSet::new();
        for (at, clause) in generators.iter().enumerate() {
            if at > 0 {
                self.comprehensions.push(bound.clone());
                self.visit_expr(&clause.iter);
                self.comprehensions.pop();
            }
            let mut names = Vec::new();
            crate::facts::bound_names(&clause.target, &mut names);
            bound.extend(names.iter().map(|name| name.id.to_string()));
            self.comprehensions.push(bound.clone());
            self.visit_expr(&clause.target);
            for condition in &clause.ifs {
                self.visit_expr(condition);
            }
            self.comprehensions.pop();
        }
        self.comprehensions.push(bound);
        for element in elements {
            self.visit_expr(element);
        }
        self.comprehensions.pop();
    }

    fn import(&mut self, bound: &str, origin: Option<String>) {
        self.current
            .imports
            .entry(bound.to_owned())
            .or_default()
            .push(origin);
    }

    /// A name read: inside a comprehension, one it does not bind is a comprehension read.
    fn read(&mut self, id: &str) {
        let inside = !self.comprehensions.is_empty();
        let own = self.comprehensions.iter().any(|bound| bound.contains(id));
        if inside && !own {
            self.mark(id, |u| u.comprehension_read = true);
        } else {
            self.mark(id, |u| u.referenced = true);
        }
    }

    /// A generator expression: its first iterable is read in the scope around it, the rest in a
    /// scope of its own.
    fn generator(&mut self, generator: &ExprGenerator) {
        generator
            .generators
            .first()
            .into_iter()
            .for_each(|first| self.visit_expr(&first.iter));
        let name = match self.version {
            PyVersion::Py312 | PyVersion::Py313 | PyVersion::Py314 => "genexpr",
            PyVersion::Py315 => "<genexpr>",
        };
        let line = self.line(generator.start());
        // Its own scope: the comprehensions around it are not its.
        let outer = std::mem::take(&mut self.comprehensions);
        self.enter(ScopeKind::Function, name.to_owned(), line, |walk| {
            for (at, clause) in generator.generators.iter().enumerate() {
                walk.visit_expr(&clause.target);
                if at > 0 {
                    walk.visit_expr(&clause.iter);
                }
                for condition in &clause.ifs {
                    walk.visit_expr(condition);
                }
            }
            walk.visit_expr(&generator.elt);
        });
        self.comprehensions = outer;
    }

    /// `x: T` binds `x`; `(x): T` binds it only with a value; another target is read as an
    /// expression. The annotation is read here on 3.12 and 3.13 (`reads_annotations`).
    fn annotated(&mut self, assign: &StmtAnnAssign) {
        match &*assign.target {
            Expr::Name(name) if assign.simple || assign.value.is_some() => {
                self.mark(name.id.as_str(), |u| u.assigned = true);
            }
            Expr::Name(_) => {}
            target => self.visit_expr(target),
        }
        // In a function's body an annotation is never evaluated from 3.14: no scope uses its
        // names, which are still placed where they are written.
        let in_function = self.current.kind == ScopeKind::Function && !self.current.hidden;
        if self.reads_annotations() || !in_function {
            self.read_annotations(&[&assign.annotation]);
        } else {
            self.quiet = true;
            self.visit_expr(&assign.annotation);
            self.quiet = false;
        }
        if let Some(value) = assign.value.as_deref() {
            self.visit_expr(value);
        }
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
        children: children(node),
    }
}

/// The scopes in `node` as the output has them: a hidden scope's own children in its place.
fn children(node: &Node) -> Vec<Scope> {
    node.children
        .iter()
        .flat_map(|child| {
            if child.hidden {
                children(child)
            } else {
                vec![scope(child)]
            }
        })
        .collect()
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
        ("referenced", used.reads()),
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
            Stmt::AnnAssign(assign) => self.annotated(assign),
            Stmt::ClassDef(class) => self.class(class),
            Stmt::Import(import) => {
                for alias in &import.names {
                    let dotted = alias.name.id.as_str();
                    let (bound, origin) = match &alias.asname {
                        Some(asname) => (asname.id.as_str(), dotted),
                        None => {
                            let first = dotted.split('.').next().unwrap_or_default();
                            (first, first)
                        }
                    };
                    self.mark(bound, |u| u.imported = true);
                    self.import(bound, Some(origin.to_owned()));
                }
            }
            Stmt::ImportFrom(from) => {
                for alias in &from.names {
                    let bound = alias.asname.as_ref().unwrap_or(&alias.name).id.as_str();
                    if bound == "*" {
                        self.current.star |= self.current.kind == ScopeKind::Module;
                        continue;
                    }
                    self.mark(bound, |u| u.imported = true);
                    let origin = match (&from.module, from.level) {
                        (Some(module), 0) => Some(format!("{}.{}", module.id, alias.name.id)),
                        _ => None,
                    };
                    self.import(bound, origin);
                }
            }
            // Its name binds here; its value is read in the compiler's own scope for the alias
            // (inside its type-parameter scope when it is generic), hidden, whose free names pass
            // through the scopes around it.
            Stmt::TypeAlias(alias) => {
                self.visit_expr(&alias.name);
                self.generic(alias.type_params.as_deref(), "alias", 0, |walk| {
                    walk.enter(ScopeKind::Function, "alias".to_owned(), 0, |walk| {
                        walk.current.hidden = true;
                        walk.visit_expr(&alias.value);
                    });
                });
            }
            // A name declared global in any scope is entered in the module's table as declared
            // global too, as CPython enters it.
            Stmt::Global(global) => {
                for name in &global.names {
                    self.mark(name.id.as_str(), |u| u.declared_global = true);
                    self.globals.insert(name.id.to_string());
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
                self.current.names.push((name.start(), id.to_owned()));
                if self.quiet {
                    return;
                }
                // Stored or deleted binds; `Invalid` is only in a tree with errors, never read here.
                if name.ctx == ExprContext::Load {
                    self.read(id);
                } else {
                    self.mark(id, |u| u.assigned = true);
                }
            }
            Expr::Call(call) => {
                self.current.calls.push(call.start());
                visitor::walk_expr(self, expr);
            }
            Expr::Lambda(lambda) => self.lambda(lambda),
            Expr::Generator(generator) => self.generator(generator),
            Expr::ListComp(comp) => self.comprehension(&comp.generators, &[&comp.elt]),
            Expr::SetComp(comp) => self.comprehension(&comp.generators, &[&comp.elt]),
            Expr::DictComp(comp) => {
                // A key is absent for an unpacking (`{**d for d in ds}`, Python 3.15).
                let elements: Vec<&Expr> = comp
                    .key
                    .as_deref()
                    .into_iter()
                    .chain([&*comp.value])
                    .collect();
                self.comprehension(&comp.generators, &elements);
            }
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
