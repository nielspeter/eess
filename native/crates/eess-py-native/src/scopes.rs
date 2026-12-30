//! The scopes of a module (plan 0686, tasks 17 to 19): its module, class and function scopes
//! (lambdas and generator expressions among them), each with the names it binds and reads and how
//! each resolves, as CPython's `symtable` gives them for the code as written; and how CPython's
//! compiled code looks up each name (spike 0693). The compiler's own scopes (annotation,
//! type-parameter and type-alias scopes) and the list, set and dict comprehensions it inlines
//! (PEP 709) are folded into the scope around them, and the names it makes are left out
//! (`conformance/SCHEMA.md`, `eess-py-facts/1`).
//!
//! What the versions differ in: annotations are read in the scope they are written in on 3.12 and
//! 3.13 (and in no scope under `from __future__ import annotations`), and in the compiler's
//! annotation scopes from 3.14; a lambda's scope is `lambda` to 3.14 and `<lambda>` on
//! 3.15, a generator expression's `genexpr` and `<genexpr>`.
//!
//! Two passes, as CPython's `symtable.c`: the walk records each scope's names and how each is used;
//! then `analyze` resolves them as `analyze_block` does, inlining each comprehension into the scope
//! around it after that scope's own names are resolved, where it has no entry for the name. The
//! lookups follow the compiler's `nameop`. The walk recurses where scopes nest, which the depth
//! guard bounds (spike 0687).

use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::token::{TokenKind, Tokens};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{
    Alias, Arguments, Comprehension, Decorator, ExceptHandler, Expr, ExprContext, ExprGenerator,
    ExprLambda, ExprList, ExprName, ExprTuple, ExprYield, Identifier, ModModule, Parameter,
    Parameters, Pattern, PatternMatchOr, PatternMatchSequence, Stmt, StmtAnnAssign, StmtAugAssign,
    StmtClassDef, StmtFunctionDef, StmtImport, StmtImportFrom, StmtTry, TypeParam, TypeParams,
};
use ruff_python_parser::Parsed;
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextRange, TextSize};
use serde::Serialize;

use crate::PyVersion;
use crate::checks::{Refused, after};
use crate::facts::{bound_names, is_a_display, is_loaded_name};

mod code;
mod names;
mod refusals;
use code::Leaves;
pub use names::Resolution;
use names::Resolver;
pub(crate) use names::{Binder, Bindings, resolution};
use refusals::{Futures, Refusals, Stage, at_its_declaration, futures};

/// What an import binds a name to: the dotted name (`None` for a relative import) and where its
/// alias is written.
type Imported = (Option<String>, TextSize);

/// What an assignment binds a name to, where that says what the name names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Assigned {
    /// Another name, dotted or not, whose value it takes (`get = os.getenv`), by where that is written.
    Name(TextSize),
    /// What no name says: what a call gives, an item, one of a `for`'s or a `with`'s.
    Other,
    /// What a call of a dotted name gives (`importlib.import_module("m")`, `load("m")`, `f()`), by where the call is written:
    /// the module, where the callee is a function that imports a module by name and the call writes the name out (bug 1009).
    /// What no name says, like any other call's, until that is asked where the name is read.
    Held(TextSize),
    /// What is none of one name's, and holds what others may name: a parameter's value, a tuple.
    Value,
    /// A class or a function, by where its statement starts, with where it ends: until then the name is not bound.
    Definition { at: TextSize, end: TextSize },
}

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

/// What kind of block a scope is, as CPython's table has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    Module,
    Class,
    Function,
    /// The compiler's own scope: an annotation, type-parameter or type-alias scope, or a type
    /// parameter's bound or default; function-like, and folded away in the output.
    Hidden(Hides),
    /// A list, set or dict comprehension; inlined into the scope around it unless that scope can
    /// see a class's names.
    Comprehension,
}

/// Which of the compiler's own scopes a hidden one is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hides {
    Annotation,
    TypeParameters,
    TypeAlias,
    /// A type parameter's bound or default, as CPython calls it.
    TypeVariable(&'static str),
}

/// How a scope uses a name, as the walk finds it: CPython's `DEF_*` flags. A name only a scope
/// inside passes through (free here, used nowhere here) has none.
#[derive(Debug, Clone, Copy, Default)]
struct Use {
    parameter: bool,
    imported: bool,
    assigned: bool,
    referenced: bool,
    declared_global: bool,
    nonlocal: bool,
    /// `DEF_ANNOT`: `x: T` names it.
    annotated: bool,
    type_parameter: bool,
    /// `DEF_COMP_ITER`: a clause of a comprehension goes through it.
    iterated: bool,
}

impl Use {
    /// `DEF_BOUND`.
    fn binds(self) -> bool {
        self.parameter || self.imported || self.assigned
    }
}

/// Where a name resolves, as CPython's analysis decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Resolved {
    Local,
    Cell,
    Free,
    GlobalImplicit,
    GlobalExplicit,
}

/// A name where it is written.
struct Occurrence {
    at: TextSize,
    name: String,
    /// Whether CPython compiles it: an annotation in a function's body, or under
    /// `from __future__ import annotations`, is never evaluated.
    evaluated: bool,
}

/// A scope while it is walked and analysed.
struct Node {
    block: Block,
    name: String,
    line: usize,
    uses: BTreeMap<String, Use>,
    resolved: BTreeMap<String, Resolved>,
    children: Vec<Node>,
    /// `ste_can_see_class_scope`: an annotation or type-parameter scope of a class's body.
    can_see_class: bool,
    /// A generator expression (a comprehension never inlined).
    generator: bool,
    /// A comprehension inlined into the scope around it.
    inlined: bool,
    /// The names of comprehensions inlined into it that are cells there (`DEF_COMP_CELL`).
    comp_cells: BTreeSet<String>,
    /// What each name its imports bind was imported from: `os` for `import os` and
    /// `import os.path`, `os.path` for `import os.path as p`, `os.environ` for
    /// `from os import environ`; `None` for a relative import.
    imports: BTreeMap<String, Vec<Imported>>,
    /// What each name its assignments and definitions bind is given; a literal says it is neither.
    assigned: BTreeMap<String, BTreeSet<Assigned>>,
    /// Of a class: each name that a statement directly in its body binds, by where the first of them ends. From there on the
    /// name is the class's, and until then it is the one around it.
    settled: BTreeMap<String, TextSize>,
    /// Each name that a `del` or the end of an `except … as` unbinds, by where the first is written; of a class, by where the
    /// statement of its body that holds it starts, for a loop comes back to what is above the `del`. From there on the name
    /// may be the one around the class again.
    unbound: BTreeMap<String, TextSize>,
    /// Its annotation scope among its children (3.14 on), for its annotated assignments.
    annotate: Option<usize>,
    /// A module with a `*` import: a name it does not bind may come from it.
    star: bool,
    /// Where each name is written in it.
    names: Vec<Occurrence>,
    /// Where each call is in it.
    calls: Vec<TextSize>,
    /// The names it declares global or nonlocal, itself or by a `:=`, and where (`ste_directives`).
    declarations: Vec<(String, TextSize)>,
    /// An `async def`.
    asynchronous: bool,
    /// A comprehension that awaits, itself or by one in it (`ste_coroutine`).
    awaits: bool,
    /// It holds a `yield`.
    yields: bool,
    /// Its first `return` with a value.
    returns: Option<TextSize>,
    /// Walking the target of a clause of a comprehension, which is this scope.
    in_target: bool,
    /// Walking what a comprehension goes through.
    in_iterable: bool,
    /// What a `break` or a `continue` leaves here, nearest first.
    leaves: Option<Leaves>,
    /// Walking a handler of a `try` with `except*`, which nothing leaves.
    in_star_handler: bool,
    /// Walking a `try` statement.
    in_try: bool,
}

/// What a name is given by the assignment of `value`; `None` for what is no other name's: a literal, a display, a lambda.
/// A tuple's are its own, and it holds them ([`Assigned::Value`]).
fn given(value: &Expr) -> Option<Assigned> {
    match value {
        Expr::Named(named) => given(&named.value),
        Expr::Tuple(tuple) if !tuple.elts.is_empty() => Some(Assigned::Value),
        _ if is_loaded_name(value) => Some(Assigned::Name(value.start())),
        Expr::Call(call) if is_loaded_name(&call.func) => Some(Assigned::Held(call.start())),
        Expr::TString(_) => None,
        _ if is_a_display(value) => None,
        _ => Some(Assigned::Other),
    }
}

/// The scopes of the module `parsed`, read from `source`, as `version` reads it, and where its calls
/// and names resolve; or what CPython's compiler refuses first in it.
pub(crate) fn read(
    source: &str,
    parsed: &Parsed<ModModule>,
    version: PyVersion,
) -> Result<(Scope, Bindings), Refused> {
    let module = parsed.syntax();
    let mut walk = Walk {
        index: LineIndex::from_source_text(source),
        tokens: parsed.tokens(),
        version,
        futures: futures(module, version)?,
        refusals: Refusals::default(),
        current: Node::new(Block::Module, "top".to_owned(), 0),
        outer: Vec::new(),
        globals: BTreeSet::new(),
        global_imports: BTreeMap::new(),
        global_assigned: BTreeMap::new(),
        evaluated: true,
        quiet: false,
        private: None,
        mangled_only: None,
        bare_generators: BTreeMap::new(),
    };
    walk.visit_body(&module.body);
    if let Some(refused) = walk.refusals.table {
        return Err(refused);
    }
    let mut module = walk.current;
    // A name declared global in any scope is entered in the module's table as declared global
    // too, as CPython enters it.
    for name in &walk.globals {
        module.mark(name, |u| u.declared_global = true);
    }
    analyze(
        &mut module,
        version,
        None,
        BTreeSet::new(),
        BTreeSet::new(),
        None,
    )?;
    if let Some(refused) = walk.refusals.code {
        return Err(refused);
    }
    let mut bindings = Bindings {
        of_the_module: module
            .assigned
            .iter()
            .chain(&walk.global_assigned)
            .map(|(name, given)| (name.clone(), given.clone()))
            .collect(),
        module_imports: module
            .imports
            .iter()
            .chain(&walk.global_imports)
            .flat_map(|(name, imports)| imports.iter().map(|(_, at)| (name.clone(), *at)))
            .collect(),
        ..Bindings::default()
    };
    let resolver = Resolver {
        global_imports: &walk.global_imports,
        global_assigned: &walk.global_assigned,
    };
    resolver.place_all(&module, &mut Vec::new(), &mut bindings);
    Ok((scope(&module, version), bindings))
}

/// The name that `alias` of an import statement binds: `a` for `a.b`, and `c` for `a.b as c`.
fn bound_by_alias(alias: &Alias) -> &str {
    let name = alias.asname.as_ref().unwrap_or(&alias.name).id.as_str();
    name.split('.').next().unwrap_or(name)
}

/// `expr` where a `*x` may stand: what that unpacks, or `expr` itself.
fn what_it_unpacks(expr: &Expr) -> &Expr {
    match expr {
        Expr::Starred(starred) => &starred.value,
        expr => expr,
    }
}

/// The parameters with a star, `*args` and `**kwargs`, of a function.
fn starred(parameters: &Parameters) -> impl Iterator<Item = &Parameter> {
    let of = [&parameters.vararg, &parameters.kwarg];
    of.into_iter().filter_map(|parameter| parameter.as_deref())
}

/// Whether a scope is shown in the output, as a scope of the code.
fn shown(node: &Node) -> bool {
    match node.block {
        Block::Module | Block::Class | Block::Function => true,
        Block::Hidden(_) => false,
        Block::Comprehension => !node.inlined,
    }
}

impl Node {
    fn new(block: Block, name: String, line: usize) -> Self {
        Node {
            block,
            name,
            line,
            uses: BTreeMap::new(),
            resolved: BTreeMap::new(),
            children: Vec::new(),
            can_see_class: false,
            generator: false,
            inlined: false,
            comp_cells: BTreeSet::new(),
            imports: BTreeMap::new(),
            assigned: BTreeMap::new(),
            settled: BTreeMap::new(),
            unbound: BTreeMap::new(),
            annotate: None,
            star: false,
            names: Vec::new(),
            calls: Vec::new(),
            declarations: Vec::new(),
            asynchronous: false,
            awaits: false,
            yields: false,
            returns: None,
            in_target: false,
            in_iterable: false,
            leaves: None,
            in_star_handler: false,
            in_try: false,
        }
    }

    /// Marks a use of `name`, and gives how the scope uses it then.
    fn mark(&mut self, name: &str, set: impl FnOnce(&mut Use)) -> &mut Use {
        let used = self.uses.entry(name.to_owned()).or_default();
        set(used);
        used
    }

    /// `_PyST_IsFunctionLike`.
    fn function_like(&self) -> bool {
        match self.block {
            Block::Function | Block::Hidden(_) | Block::Comprehension => true,
            Block::Module | Block::Class => false,
        }
    }

    /// `ste_comprehension`: a comprehension or a generator expression.
    fn comprehension(&self) -> bool {
        self.block == Block::Comprehension || self.generator
    }

    /// Whether a clause of this comprehension goes through `name`.
    fn iterates(&self, name: &str) -> bool {
        let used = self.uses.get(name);
        used.is_some_and(|used| used.iterated && used.assigned)
    }

    /// Gives `around` the places of the names and calls in this scope and the scopes in it.
    fn give_its_places(self, around: &mut Node) {
        around.names.extend(self.names);
        around.calls.extend(self.calls);
        for child in self.children {
            child.give_its_places(around);
        }
    }

    /// Its children, an inlined comprehension's own in its place, as CPython splices them.
    fn spliced(&self) -> Vec<&Node> {
        self.children
            .iter()
            .flat_map(|child| {
                if child.inlined {
                    child.spliced()
                } else {
                    vec![child]
                }
            })
            .collect()
    }
}

struct Walk<'t> {
    index: LineIndex,
    tokens: &'t Tokens,
    version: PyVersion,
    futures: Futures,
    refusals: Refusals,
    /// The scope being walked.
    current: Node,
    /// The scopes around it, outermost first.
    outer: Vec<Node>,
    /// The names `global` statements declare, in any scope.
    globals: BTreeSet<String>,
    /// The imports that bind a module's name from a function that declares it global.
    global_imports: BTreeMap<String, Vec<Imported>>,
    /// What assignments give a module's name in a function that declares it global.
    global_assigned: BTreeMap<String, BTreeSet<Assigned>>,
    /// Walking what CPython compiles.
    evaluated: bool,
    /// Walking what no scope's table holds: names are placed, and no scope uses them.
    quiet: bool,
    /// The name of the class the walk is in, whose private names (`__x`) are mangled.
    private: Option<String>,
    /// In a generic class's type-parameter scope, the only names mangled: its type parameters.
    mangled_only: Option<BTreeSet<String>>,
    /// Where each generator expression that is a call's only argument without parentheses of its
    /// own starts, by the call's parenthesis.
    bare_generators: BTreeMap<(TextSize, TextSize), TextSize>,
}

impl Walk<'_> {
    fn line(&self, offset: TextSize) -> usize {
        self.index.line_index(offset).get()
    }

    /// `symtable_add_def`: enters a use of `name`, written at `at`, in the scope's table.
    fn mark(&mut self, name: &str, at: TextSize, set: impl FnOnce(&mut Use)) {
        let entered = self.mangle(name);
        let used = *self.current.mark(&entered, set);
        if used.binds() {
            self.shadows_debug(name, false, at);
        }
        if self.current.in_target {
            self.rebinds_a_named_target(name, used, at);
            self.current.mark(&entered, |u| u.iterated = true);
        }
    }

    /// How the scope uses `name` so far.
    fn used(&self, name: &str) -> Use {
        let used = self.current.uses.get(&self.mangle(name));
        used.copied().unwrap_or_default()
    }

    /// `name` as CPython's table enters it (`_Py_MaybeMangle`): in a class, and in the scopes in
    /// it, a private name `__x` is `_C__x` for a class `C` (`_C` and `__C` alike). Mangling twice
    /// changes nothing.
    fn mangle(&self, name: &str) -> String {
        let Some(class) = &self.private else {
            return name.to_owned();
        };
        let private = name.len() > 2
            && name.starts_with("__")
            && !name.ends_with("__")
            && !name.contains('.');
        let listed = self
            .mangled_only
            .as_ref()
            .is_none_or(|only| only.contains(name));
        let stripped = class.trim_start_matches('_');
        if private && listed && !stripped.is_empty() {
            format!("_{stripped}{name}")
        } else {
            name.to_owned()
        }
    }

    /// Walks in a new scope, a child of the current one, and returns to the current one.
    #[expect(
        clippy::expect_used,
        reason = "`enter` pushes the scope around before it walks and pops it after"
    )]
    fn enter(&mut self, mut node: Node, walk: impl FnOnce(&mut Self)) {
        // A type-parameter or annotation scope's lazy scopes see a class's names when it does; an annotation that is a string is
        // in no scope that sees them.
        node.can_see_class |=
            matches!(node.block, Block::Hidden(_)) && self.current.can_see_class && self.evaluated;
        node.in_iterable = self.current.in_iterable;
        let parent = std::mem::replace(&mut self.current, node);
        self.outer.push(parent);
        // A scope's own names are entered in its table, whether or not the scope around's are.
        let quiet = std::mem::replace(&mut self.quiet, false);
        walk(self);
        self.quiet = quiet;
        let parent = self.outer.pop().expect("`enter` pops the scope it pushed");
        let child = std::mem::replace(&mut self.current, parent);
        self.current.children.push(child);
    }

    /// A hidden scope of the compiler's, which sees a class's names when `in_class`.
    fn hidden(&mut self, name: &str, hides: Hides, in_class: bool, walk: impl FnOnce(&mut Self)) {
        let mut node = Node::new(Block::Hidden(hides), name.to_owned(), 0);
        node.can_see_class = in_class;
        self.enter(node, walk);
    }

    /// The elements of a tuple, a list, a set or a call: a `*x` among them is what it unpacks.
    fn unpacked(&mut self, elts: &[Expr]) {
        for elt in elts {
            self.visit_expr(what_it_unpacks(elt));
        }
    }

    /// The body of a loop, and its `else`, which is outside it.
    fn repeats(&mut self, body: &[Stmt], orelse: &[Stmt]) {
        let was = self.current.leaves.replace(Leaves::Loop);
        self.visit_body(body);
        self.current.leaves = was;
        self.visit_body(orelse);
    }

    /// `a += b`: what it adds to a name is the name's too.
    fn added_to(&mut self, assign: &StmtAugAssign) {
        if let Expr::Name(name) = &*assign.target {
            self.give(name.id.as_str(), Assigned::Value);
        }
        match &*assign.target {
            // CPython names no `x.__debug__ += 1` before 3.14.
            Expr::Attribute(target) if self.since_3_14() == Stage::Code => {
                self.visit_expr(&target.value);
            }
            target => self.visit_expr(target),
        }
        self.visit_expr(&assign.value);
    }

    /// CPython 3.12's table visits a `try` as its body, its `else`, its handlers, its `finally` (3.13 on:
    /// the handlers before the `else`, as the tree has them), and the scopes defined in them come in
    /// that order.
    fn tries(&mut self, stmt: &StmtTry) {
        self.bare_except_before(&stmt.handlers);
        let was = std::mem::replace(&mut self.current.in_try, true);
        let else_first = self.version == PyVersion::Py312;
        self.visit_body(&stmt.body);
        if else_first {
            self.visit_body(&stmt.orelse);
        }
        self.handlers(stmt);
        if !else_first {
            self.visit_body(&stmt.orelse);
        }
        self.visit_body(&stmt.finalbody);
        self.current.in_try = was;
    }

    /// The handlers of a `try`.
    fn handlers(&mut self, stmt: &StmtTry) {
        let was = (self.current.leaves, self.current.in_star_handler);
        if stmt.is_star {
            self.current.leaves = Some(Leaves::StarHandler);
            self.current.in_star_handler = true;
        }
        for handler in &stmt.handlers {
            self.visit_except_handler(handler);
        }
        (self.current.leaves, self.current.in_star_handler) = was;
    }

    /// The parameters of a function, the keyword-only ones before the starred, as CPython enters them.
    fn parameters(&mut self, parameters: &Parameters) {
        let with_a_default = parameters
            .iter_non_variadic_params()
            .map(|parameter| &parameter.parameter);
        for parameter in with_a_default.chain(starred(parameters)) {
            let (name, at) = (parameter.name.id.as_str(), parameter.name.start());
            self.parameter_twice(name, self.used(name), at);
            self.mark(name, at, |u| u.parameter = true);
        }
    }

    /// Whether this version reads annotations in the scope they are written in (3.12, 3.13), or
    /// in the compiler's annotation scopes (3.14 on).
    fn reads_annotations(&self) -> bool {
        matches!(self.version, PyVersion::Py312 | PyVersion::Py313)
    }

    /// Walks annotations, as CPython evaluates them or not.
    fn unevaluated(&mut self, evaluated: bool, walk: impl FnOnce(&mut Self)) {
        let was = self.evaluated;
        self.evaluated &= evaluated;
        walk(self);
        self.evaluated = was;
    }

    /// A function's annotations: read here on 3.12 and 3.13 (in no scope under
    /// `from __future__ import annotations`), and from 3.14 in a hidden annotation scope here;
    /// strings, never evaluated, under that import.
    fn annotations(&mut self, function: &StmtFunctionDef) {
        // The keyword-only ones last, as CPython reads them.
        let of = &function.parameters;
        let parameters: Vec<&Expr> = (of.posonlyargs.iter().chain(&of.args))
            .map(|parameter| &parameter.parameter)
            .chain(starred(of))
            .chain(of.kwonlyargs.iter().map(|parameter| &parameter.parameter))
            .filter_map(|parameter| parameter.annotation.as_deref())
            .map(what_it_unpacks)
            .collect();
        let returns = function.returns.as_deref();
        let evaluated = !self.futures.annotations;
        if self.reads_annotations() {
            let groups = [parameters, returns.into_iter().collect()];
            for group in groups.iter().filter(|group| !group.is_empty()) {
                self.read_annotations(group, false, evaluated, false);
            }
        } else {
            let all: Vec<&Expr> = parameters.into_iter().chain(returns).collect();
            // A type-parameter scope's annotation scope sees a class as it does (`enter`).
            let in_class = self.current.block == Block::Class;
            self.read_annotations(&all, in_class, evaluated, false);
        }
    }

    /// `annotations`, read here on 3.12 and 3.13 (in no scope under
    /// `from __future__ import annotations`), and from 3.14 in a hidden scope that sees a class's
    /// names when `in_class`.
    fn read_annotations(
        &mut self,
        annotations: &[&Expr],
        in_class: bool,
        evaluated: bool,
        shared: bool,
    ) {
        if annotations.is_empty() {
            return;
        }
        let visit = |walk: &mut Self| {
            for annotation in annotations {
                walk.visit_expr(annotation);
            }
        };
        self.unevaluated(evaluated, |walk| {
            if walk.futures.annotations {
                walk.as_strings(visit);
            } else if !walk.reads_annotations() && shared {
                walk.annotation_scope(in_class, visit);
            } else if !walk.reads_annotations() {
                walk.hidden("__annotate__", Hides::Annotation, in_class, visit);
            } else {
                visit(walk);
            }
        });
    }

    /// Walks `walk` in the annotation scope of the current module or class (3.14 on): one for all
    /// its annotated assignments, entered again for each, as CPython enters it.
    #[expect(
        clippy::expect_used,
        reason = "the scope taken out of its slot goes back to the same slot"
    )]
    fn annotation_scope(&mut self, in_class: bool, walk: impl FnOnce(&mut Self)) {
        let existing = self.current.annotate;
        let Some(slot) = existing.and_then(|at| self.current.children.get_mut(at)) else {
            self.current.annotate = Some(self.current.children.len());
            return self.hidden("__annotate__", Hides::Annotation, in_class, walk);
        };
        let scope = std::mem::replace(slot, Node::new(Block::Module, String::new(), 0));
        let parent = std::mem::replace(&mut self.current, scope);
        self.outer.push(parent);
        walk(self);
        let parent = self
            .outer
            .pop()
            .expect("`annotation_scope` pops the scope it pushed");
        let scope = std::mem::replace(&mut self.current, parent);
        *existing
            .and_then(|at| self.current.children.get_mut(at))
            .expect("the annotation scope's slot") = scope;
    }

    /// Walks annotations that are strings, in no scope's table on any version: CPython enters an
    /// annotation scope without making it a child of the scope around. The names in it are placed
    /// there where they are written, never evaluated.
    fn as_strings(&mut self, visit: impl FnOnce(&mut Self)) {
        self.unevaluated(false, |walk| {
            walk.hidden("__annotate__", Hides::Annotation, false, visit);
        });
        if let Some(scope) = self.current.children.pop() {
            scope.give_its_places(&mut self.current);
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
        let hides = Block::Hidden(Hides::TypeParameters);
        let mut node = Node::new(hides, name.to_owned(), line);
        node.can_see_class = self.current.block == Block::Class;
        self.enter(node, |walk| {
            for param in &params.type_params {
                walk.type_parameter(param);
            }
            walk.defaults_in_order(&params.type_params);
            inside(walk);
        });
    }

    /// A type parameter, and its bound and its default, each read lazily in a scope of its own.
    fn type_parameter(&mut self, param: &TypeParam) {
        let (name, at) = (param.name().id.as_str(), param.start());
        self.type_parameter_name(name, self.used(name), at);
        self.mark(name, at, |u| {
            u.assigned = true;
            u.type_parameter = true;
        });
        let (bound, default, of_the_default) = match param {
            TypeParam::TypeVar(var) => (var.bound.as_deref(), &var.default, "a TypeVar default"),
            TypeParam::ParamSpec(spec) => (None, &spec.default, "a ParamSpec default"),
            TypeParam::TypeVarTuple(var) => (None, &var.default, "a TypeVarTuple default"),
        };
        let of_the_bound = match bound {
            Some(Expr::Tuple(_)) => "a TypeVar constraint",
            _ => "a TypeVar bound",
        };
        let bound = bound.map(|bound| (bound, of_the_bound));
        let default = default.as_deref().map(|default| (default, of_the_default));
        for (expr, called) in bound.into_iter().chain(default) {
            // `*Ts = *tuple[int]`.
            let expr = if param.is_type_var_tuple() {
                what_it_unpacks(expr)
            } else {
                expr
            };
            self.hidden(name, Hides::TypeVariable(called), false, |walk| {
                walk.visit_expr(expr);
            });
        }
    }

    /// The `def` or `class` of a definition, after its decorators, where CPython places it.
    fn definition(&self, decorators: &[Decorator], start: TextSize) -> TextSize {
        let Some(last) = decorators.last() else {
            return start;
        };
        let mut tokens = after(self.tokens, last.end()).iter();
        tokens
            .find(|token| !token.kind().is_trivia() && token.kind() != TokenKind::Newline)
            .map_or(start, Ranged::start)
    }

    fn function(&mut self, function: &StmtFunctionDef) {
        let at = self.definition(&function.decorator_list, function.start());
        self.mark(function.name.id.as_str(), at, |u| u.assigned = true);
        self.gives_a_definition(&function.name, function.range());
        // Defaults and decorators are read in the scope around it, a generic one's too.
        for parameter in function.parameters.iter_non_variadic_params() {
            if let Some(default) = parameter.default.as_deref() {
                self.visit_expr(default);
            }
        }
        for decorator in &function.decorator_list {
            self.visit_expr(&decorator.expression);
        }
        let line = self.line(function.name.start());
        let name = function.name.id.to_string();
        self.generic(function.type_params.as_deref(), &name, line, |walk| {
            walk.annotations(function);
            let mut node = Node::new(Block::Function, name.clone(), line);
            node.asynchronous = function.is_async;
            walk.enter(node, |walk| {
                walk.parameters(&function.parameters);
                walk.visit_body(&function.body);
                walk.returns_from_a_generator();
            });
        });
    }

    fn class(&mut self, class: &StmtClassDef) {
        let at = self.definition(&class.decorator_list, class.start());
        self.mark(class.name.id.as_str(), at, |u| u.assigned = true);
        self.gives_a_definition(&class.name, class.range());
        for decorator in &class.decorator_list {
            self.visit_expr(&decorator.expression);
        }
        let line = self.line(class.name.start());
        let name = class.name.id.to_string();
        let outer = self.private.replace(name.clone());
        let params = class.type_params.as_deref();
        // In a generic class's type-parameter scope only its type parameters are mangled.
        let only = params.map(|params| {
            params
                .type_params
                .iter()
                .map(|param| param.name().id.to_string())
                .collect()
        });
        let was = std::mem::replace(&mut self.mangled_only, only);
        if params.is_none_or(|params| params.type_params.is_empty()) {
            self.private.clone_from(&outer);
        }
        // A generic class's bases are read in its type-parameter scope.
        self.generic(params, &name, line, |walk| {
            if let Some(arguments) = &class.arguments {
                walk.visit_arguments(arguments);
            }
            walk.private = Some(name.clone());
            walk.mangled_only = None;
            walk.enter(Node::new(Block::Class, name.clone(), line), |walk| {
                walk.current.settled = walk.settled_in(&class.body);
                walk.visit_body(&class.body);
                for at in walk.current.unbound.values_mut() {
                    let holds = |stmt: &&Stmt| stmt.range().contains(*at);
                    *at = class.body.iter().find(holds).map_or(*at, Ranged::start);
                }
            });
        });
        self.private = outer;
        self.mangled_only = was;
    }

    fn lambda(&mut self, lambda: &ExprLambda) {
        self.not_in_a_class_scope("lambda", lambda.start());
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
        self.enter(Node::new(Block::Function, name.to_owned(), line), |walk| {
            if let Some(parameters) = &lambda.parameters {
                walk.parameters(parameters);
            }
            walk.visit_expr(&lambda.body);
        });
    }

    /// A comprehension (`kind`: `listcomp`, `setcomp`, `dictcomp`, `genexpr`) at `at`: its first
    /// iterable is read in the scope around it, the rest in a scope of its own, its `elements` last.
    fn comprehension(
        &mut self,
        kind: &str,
        at: TextSize,
        generators: &[Comprehension],
        elements: &[&Expr],
    ) {
        self.not_in_a_class_scope("comprehension", at);
        // A comprehension has at least one clause.
        let Some(first) = generators.first() else {
            return;
        };
        self.goes_through(&first.iter);
        let name = match self.version {
            PyVersion::Py312 | PyVersion::Py313 | PyVersion::Py314 => kind.to_owned(),
            PyVersion::Py315 => format!("<{kind}>"),
        };
        let generator = kind == "genexpr";
        let block = if generator {
            Block::Function
        } else {
            Block::Comprehension
        };
        let mut node = Node::new(block, name, self.line(at));
        node.generator = generator;
        let mut awaits = false;
        self.enter(node, |walk| {
            for (place, clause) in generators.iter().enumerate() {
                walk.current.in_target = true;
                walk.visit_expr(&clause.target);
                walk.current.in_target = false;
                if place > 0 {
                    walk.goes_through(&clause.iter);
                }
                for condition in &clause.ifs {
                    walk.visit_expr(condition);
                }
                walk.current.awaits |= clause.is_async;
            }
            for element in elements {
                walk.visit_expr(what_it_unpacks(element));
            }
            awaits = walk.current.awaits;
        });
        if awaits && !generator {
            self.asynchronous_comprehension(at);
        }
    }

    /// What a clause of a comprehension goes through.
    fn goes_through(&mut self, iter: &Expr) {
        let was = std::mem::replace(&mut self.current.in_iterable, true);
        self.visit_expr(iter);
        self.current.in_iterable = was;
    }

    /// The target of `:=` in a comprehension binds in the scope around the comprehensions
    /// (`symtable_extend_namedexpr_scope`): a function's name, or a module's global.
    fn named_target(&mut self, name: &str, at: TextSize) {
        let entered = self.mangle(name);
        if self.current.iterates(&entered) {
            return self.rebinds_what_it_iterates(name, at);
        }
        for scope in self.outer.iter_mut().rev() {
            if scope.comprehension() {
                if scope.iterates(&entered) {
                    return self.rebinds_what_it_iterates(name, at);
                }
                continue;
            }
            let global = match scope.block {
                Block::Function => {
                    let used = scope.mark(&entered, |u| u.assigned = true);
                    used.declared_global
                }
                Block::Module => {
                    scope.mark(&entered, |u| u.declared_global = true);
                    true
                }
                Block::Hidden(Hides::Annotation) | Block::Comprehension => continue,
                block @ (Block::Class | Block::Hidden(_)) => {
                    return self.named_in_no_function(block, at);
                }
            };
            self.mark(name, at, |u| {
                u.declared_global |= global;
                u.nonlocal |= !global;
            });
            return;
        }
    }

    /// An import binding `bound` to `origin`, its alias written at `at`.
    fn import(&mut self, bound: &str, origin: Option<String>, at: TextSize) {
        let bound = self.mangle(bound);
        let bound = bound.as_str();
        let declared = self.current.uses.get(bound).copied().unwrap_or_default();
        let imported = (origin, at);
        // An import under `global` binds the module's name; one under `nonlocal` the name of the
        // nearest function around that binds it (or, until one is met, the nearest function).
        let module_level = self.current.block == Block::Module;
        if declared.declared_global && !module_level {
            self.global_imports
                .entry(bound.to_owned())
                .or_default()
                .push(imported);
        } else if let Some(outer) = declared
            .nonlocal
            .then(|| self.nonlocal_binder(bound))
            .flatten()
        {
            outer
                .imports
                .entry(bound.to_owned())
                .or_default()
                .push(imported);
        } else {
            self.current
                .imports
                .entry(bound.to_owned())
                .or_default()
                .push(imported);
        }
        self.mark(bound, at, |u| u.imported = true);
    }

    /// `import a.b as c`.
    fn imports(&mut self, import: &StmtImport) {
        if import.is_lazy {
            self.lazy_import("import", false, import.start());
        }
        for alias in &import.names {
            let dotted = alias.name.id.as_str();
            let (bound, origin) = match &alias.asname {
                Some(asname) => (asname.id.as_str(), dotted),
                None => {
                    let first = dotted.split('.').next().unwrap_or_default();
                    (first, first)
                }
            };
            self.debug_by_the_statement(bound, import.start());
            self.import(bound, Some(origin.to_owned()), alias.start());
        }
    }

    /// `from a import b as c`.
    fn imports_from(&mut self, from: &StmtImportFrom) {
        if from.is_lazy {
            let star = from.names.iter().any(|alias| &alias.name == "*");
            self.lazy_import("from ... import", star, from.start());
        }
        for alias in &from.names {
            let bound = alias.asname.as_ref().unwrap_or(&alias.name).id.as_str();
            if bound == "*" {
                self.star_import(alias.start());
                self.current.star |= self.current.block == Block::Module;
                continue;
            }
            let origin = match (&from.module, from.level) {
                (Some(module), 0) => Some(format!("{}.{}", module.id, alias.name.id)),
                _ => None,
            };
            self.debug_by_the_statement(bound, from.start());
            self.import(bound, origin, alias.start());
        }
        self.late_future(from);
    }

    /// A name read, bound or deleted.
    fn name(&mut self, name: &ExprName) {
        let id = name.id.as_str();
        self.current.names.push(Occurrence {
            at: name.start(),
            name: self.mangle(id),
            // `__debug__` is compiled as a constant: CPython never looks it up.
            evaluated: self.evaluated && id != "__debug__",
        });
        if self.quiet {
            return;
        }
        // Stored or deleted binds; `Invalid` is only in a tree with errors, never read here.
        match name.ctx {
            ExprContext::Load => self.mark(id, name.start(), |u| u.referenced = true),
            context => {
                if context == ExprContext::Del {
                    self.shadows_debug(id, true, name.start());
                    self.unbinds(id, name.start());
                }
                self.mark(id, name.start(), |u| u.assigned = true);
            }
        }
    }

    /// `target` assigned `value`: each name it binds is given what stands in its place of a tuple or a list, and else
    /// what no name says.
    fn assign(&mut self, target: &Expr, value: Option<&Expr>) {
        match (target, value) {
            (Expr::Name(name), value) => {
                let given = value.map_or(Some(Assigned::Other), given);
                if let Some(given) = given {
                    self.give(name.id.as_str(), given);
                }
            }
            (Expr::Tuple(_) | Expr::List(_), Some(Expr::Tuple(_) | Expr::List(_))) => {
                let elts = |expr: &Expr| match expr {
                    Expr::Tuple(tuple) => tuple.elts.clone(),
                    Expr::List(list) => list.elts.clone(),
                    _ => Vec::new(),
                };
                let (targets, values) = (elts(target), value.map(elts).unwrap_or_default());
                let starred = targets.iter().chain(&values).any(Expr::is_starred_expr);
                let paired = targets.len() == values.len() && !starred;
                for (at, target) in targets.iter().enumerate() {
                    self.assign(target, values.get(at).filter(|_| paired));
                }
            }
            _ => {
                let mut names = Vec::new();
                bound_names(target, &mut names);
                for name in names {
                    self.give(name.id.as_str(), Assigned::Other);
                }
            }
        }
    }

    /// Gives `name` the class or the function whose statement is at `range`.
    fn gives_a_definition(&mut self, name: &Identifier, range: TextRange) {
        let (at, end) = (range.start(), range.end());
        self.give(name.id.as_str(), Assigned::Definition { at, end });
    }

    /// The names that the statements directly in a class's body bind, each by where the first that does ends: one within an
    /// `if`, a loop or a `try` may not run.
    fn settled_in(&self, body: &[Stmt]) -> BTreeMap<String, TextSize> {
        let mut settled = BTreeMap::new();
        for stmt in body {
            let mut targets = Vec::new();
            let names: Vec<&str> = match stmt {
                Stmt::FunctionDef(function) => vec![function.name.id.as_str()],
                Stmt::ClassDef(class) => vec![class.name.id.as_str()],
                Stmt::Import(import) => import.names.iter().map(bound_by_alias).collect(),
                Stmt::ImportFrom(from) => from.names.iter().map(bound_by_alias).collect(),
                Stmt::Assign(assign) => {
                    let each = assign.targets.iter();
                    each.for_each(|target| bound_names(target, &mut targets));
                    targets.iter().map(|name| name.id.as_str()).collect()
                }
                Stmt::AnnAssign(assign) if assign.value.is_some() => {
                    bound_names(&assign.target, &mut targets);
                    targets.iter().map(|name| name.id.as_str()).collect()
                }
                _ => continue,
            };
            for name in names {
                settled.entry(self.mangle(name)).or_insert(stmt.end());
            }
        }
        settled
    }

    /// Takes in that the statement at `at` unbinds `name` in the scope being read.
    fn unbinds(&mut self, name: &str, at: TextSize) {
        let name = self.mangle(name);
        self.current.unbound.entry(name).or_insert(at);
    }

    /// Gives the name `name` what an assignment here gives it, in the scope whose name it binds: as an import does, or
    /// for `:=` in a comprehension, the one around the comprehensions.
    fn give(&mut self, name: &str, given: Assigned) {
        let name = self.mangle(name);
        let around = self.outer.iter().rposition(|scope| !scope.comprehension());
        let around = around.filter(|_| self.current.comprehension());
        let scope = match around {
            Some(at) => self.outer.get(at),
            None => Some(&self.current),
        };
        let used = scope.and_then(|scope| scope.uses.get(&name));
        let (declared, module_level) = (
            used.copied().unwrap_or_default(),
            scope.is_some_and(|scope| scope.block == Block::Module),
        );
        let held = if declared.declared_global && !module_level {
            &mut self.global_assigned
        } else if let Some(outer) = declared
            .nonlocal
            .then(|| self.nonlocal_binder(&name))
            .flatten()
        {
            &mut outer.assigned
        } else if let Some(at) = around {
            match self.outer.get_mut(at) {
                Some(scope) => &mut scope.assigned,
                None => return,
            }
        } else {
            &mut self.current.assigned
        };
        held.entry(name).or_default().insert(given);
    }

    /// The scope a `nonlocal` name binds in: the nearest function around that binds it, or the
    /// nearest function.
    fn nonlocal_binder(&mut self, name: &str) -> Option<&mut Node> {
        let functions =
            |scope: &&mut Node| scope.block == Block::Function && !scope.comprehension();
        let binding = self.outer.iter().rposition(|scope| {
            scope.block == Block::Function
                && !scope.comprehension()
                && scope.uses.get(name).is_some_and(|used| used.binds())
        });
        match binding {
            Some(index) => self.outer.get_mut(index),
            None => self.outer.iter_mut().rev().find(functions),
        }
    }

    /// `x: T` binds `x`; `(x): T` binds it only with a value; another target is read as an
    /// expression. The annotation is evaluated only at a module's or a class's level, not under
    /// `from __future__ import annotations`, and from 3.14 only a plain name's.
    fn annotated(&mut self, assign: &StmtAnnAssign) {
        match &*assign.target {
            Expr::Name(name) => {
                let (id, at) = (name.id.as_str(), name.start());
                if assign.simple {
                    self.annotated_elsewhere(id, assign.start());
                    self.mark(id, at, |u| u.annotated = true);
                }
                if assign.simple || assign.value.is_some() {
                    self.mark(id, at, |u| u.assigned = true);
                } else {
                    self.debug_by_the_statement(id, assign.start());
                }
            }
            target => self.visit_expr(target),
        }
        let in_function = self.current.function_like();
        // From 3.14 the annotation of a target that is not a plain name is never compiled.
        let evaluated = !in_function
            && !self.futures.annotations
            && (assign.simple || self.reads_annotations());
        if self.reads_annotations() || !in_function {
            let in_class = self.current.block == Block::Class && !self.futures.annotations;
            self.read_annotations(&[&assign.annotation], in_class, evaluated, true);
        } else if self.futures.annotations {
            self.as_strings(|walk| walk.visit_expr(&assign.annotation));
        } else {
            // In a function's body from 3.14 an annotation is never evaluated, and its names are
            // in no scope's table; a lambda or a comprehension in it is a scope of the function's
            // annotation scope all the same, its names entered as any scope's are.
            self.annotation_scope(false, |walk| {
                let was = walk.quiet;
                walk.quiet = true;
                walk.unevaluated(false, |walk| walk.visit_expr(&assign.annotation));
                walk.quiet = was;
            });
        }
        if let Some(value) = assign.value.as_deref() {
            self.visit_expr(value);
        }
    }
}

/// The scope tree of `node`, its names resolved.
fn scope(node: &Node, version: PyVersion) -> Scope {
    let kind = match node.block {
        Block::Module => ScopeKind::Module,
        Block::Class => ScopeKind::Class,
        Block::Function | Block::Hidden(_) | Block::Comprehension => ScopeKind::Function,
    };
    Scope {
        kind,
        name: node.name.clone(),
        line: node.line,
        symbols: node
            .uses
            .keys()
            .filter(|name| !COMPILER_NAMES.contains(&name.as_str()))
            .map(|name| Symbol {
                name: name.clone(),
                flags: flags(node, name),
            })
            .collect(),
        children: children(node, version),
    }
}

/// The names the compiler makes, which the output leaves out.
const COMPILER_NAMES: [&str; 2] = ["__class__", "__classdict__"];

/// The names that a class binds for the scopes in it.
fn of_a_class(version: PyVersion) -> impl Iterator<Item = &'static str> {
    let conditional = (version >= PyVersion::Py314).then_some("__conditional_annotations__");
    COMPILER_NAMES.into_iter().chain(conditional)
}

/// The scopes in `node` as the output has them: a hidden scope's and an inlined comprehension's
/// own children in its place.
fn children(node: &Node, version: PyVersion) -> Vec<Scope> {
    node.children
        .iter()
        .flat_map(|child| {
            if shown(child) {
                vec![scope(child, version)]
            } else {
                children(child, version)
            }
        })
        .collect()
}

/// The `symtable.Symbol` answers true of `name` in `node`.
fn flags(node: &Node, name: &str) -> Vec<&'static str> {
    let used = node.uses.get(name).copied().unwrap_or_default();
    let resolved = node.resolved.get(name).copied();
    let module = node.block == Block::Module;
    let local =
        matches!(resolved, Some(Resolved::Local | Resolved::Cell)) || (module && used.binds());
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
        (
            "declared_global",
            resolved == Some(Resolved::GlobalExplicit),
        ),
        ("nonlocal", used.nonlocal),
        ("free", resolved == Some(Resolved::Free)),
    ]
    .into_iter()
    .filter_map(|(flag, set)| set.then_some(flag))
    .collect()
}

/// `analyze_name`: where `name`, used as `used`, resolves; or what CPython says of a declaration it
/// cannot mean, `type_params` being the type parameters around it.
fn analyze_name(
    name: &str,
    used: Use,
    bound: Option<&mut BTreeSet<String>>,
    global: &mut BTreeSet<String>,
    type_params: &mut BTreeSet<String>,
    class_entry: Option<&BTreeMap<String, Use>>,
) -> Result<Resolved, String> {
    if used.declared_global {
        if used.nonlocal {
            return Err(format!("name '{name}' is nonlocal and global"));
        }
        global.insert(name.to_owned());
        if let Some(bound) = bound {
            bound.remove(name);
        }
        return Ok(Resolved::GlobalExplicit);
    }
    if used.nonlocal {
        return match bound {
            None => Err("nonlocal declaration not allowed at module level".to_owned()),
            Some(bound) if !bound.contains(name) => {
                Err(format!("no binding for nonlocal '{name}' found"))
            }
            Some(_) if type_params.contains(name) => Err(format!(
                "nonlocal binding not allowed for type parameter '{name}'"
            )),
            Some(_) => Ok(Resolved::Free),
        };
    }
    if used.binds() {
        if used.type_parameter {
            type_params.insert(name.to_owned());
        } else {
            type_params.remove(name);
        }
        return Ok(Resolved::Local);
    }
    Ok(read_from_around(name, bound.as_deref(), class_entry))
}

/// Where `name`, which its scope reads and does not bind, resolves.
fn read_from_around(
    name: &str,
    bound: Option<&BTreeSet<String>>,
    class_entry: Option<&BTreeMap<String, Use>>,
) -> Resolved {
    // A scope that sees a class's names reads a name the class binds from the class, then the
    // module.
    if let Some(class) = class_entry.and_then(|class| class.get(name)) {
        if class.declared_global {
            return Resolved::GlobalExplicit;
        }
        if class.binds() && !class.nonlocal {
            return Resolved::GlobalImplicit;
        }
    }
    if bound.is_some_and(|bound| bound.contains(name)) {
        return Resolved::Free;
    }
    Resolved::GlobalImplicit
}

/// `analyze_block`: resolves the names of `node` and of the scopes in it, `bound` being the names
/// the functions around it bind (`None` for the module), `global` those declared global around it,
/// `type_params` the type parameters around it, and `class_entry` the names of the class it sees;
/// returns the names free in it, or the first declaration in it that cannot be meant.
fn analyze(
    node: &mut Node,
    version: PyVersion,
    mut bound: Option<BTreeSet<String>>,
    mut global: BTreeSet<String>,
    mut type_params: BTreeSet<String>,
    class_entry: Option<&BTreeMap<String, Use>>,
) -> Result<BTreeSet<String>, Refused> {
    let class = node.block == Block::Class;
    let mut new_bound = BTreeSet::new();
    let mut new_global = BTreeSet::new();
    if class {
        new_global.clone_from(&global);
        new_bound.extend(bound.iter().flatten().cloned());
    }
    let (local, mut free) = analyze_names(
        node,
        bound.as_mut(),
        &mut global,
        &mut type_params,
        class_entry,
    )?;
    if class {
        new_bound.extend(of_a_class(version).map(str::to_owned));
    } else {
        if node.function_like() {
            new_bound.extend(local);
        }
        new_bound.extend(bound.iter().flatten().cloned());
        new_global.extend(global);
    }
    let mut new_free = BTreeSet::new();
    let mut inlined_cells = BTreeSet::new();
    let class_uses = class.then(|| node.uses.clone());
    let can_see_class = node.can_see_class;
    let Node {
        children,
        uses,
        resolved,
        ..
    } = node;
    for child in children.iter_mut() {
        let entry = if !child.can_see_class {
            None
        } else if class {
            class_uses.as_ref()
        } else {
            class_entry
        };
        let inline = child.block == Block::Comprehension && !can_see_class;
        let (bound, global) = (Some(new_bound.clone()), new_global.clone());
        let mut child_free = analyze(child, version, bound, global, type_params.clone(), entry)?;
        if inline {
            child.inlined = true;
            inline_comprehension(
                class,
                uses,
                resolved,
                child,
                &mut child_free,
                &mut inlined_cells,
            );
        }
        new_free.extend(child_free);
    }
    if node.function_like() {
        // A local a scope inside reads freely is a cell.
        for (name, scope) in &mut node.resolved {
            if *scope == Resolved::Local
                && (new_free.contains(name) || inlined_cells.contains(name))
            {
                *scope = Resolved::Cell;
                new_free.remove(name);
            }
        }
    } else if class {
        new_free.remove("__class__");
    }
    // A free name of a scope inside passes through this one as free unless it has the name, or
    // no function around binds it.
    for name in &new_free {
        if node.uses.contains_key(name) || bound.as_ref().is_some_and(|b| !b.contains(name)) {
            continue;
        }
        node.uses.insert(name.clone(), Use::default());
        node.resolved.insert(name.clone(), Resolved::Free);
    }
    node.comp_cells = inlined_cells;
    free.extend(new_free);
    Ok(free)
}

/// The names of `node` itself, each resolved as [`analyze`] says: those that are its own, and those
/// free in it; or the first declaration of its that cannot be meant.
fn analyze_names(
    node: &mut Node,
    mut bound: Option<&mut BTreeSet<String>>,
    global: &mut BTreeSet<String>,
    type_params: &mut BTreeSet<String>,
    class_entry: Option<&BTreeMap<String, Use>>,
) -> Result<(BTreeSet<String>, BTreeSet<String>), Refused> {
    let mut local = BTreeSet::new();
    let mut free = BTreeSet::new();
    let mut refused = Vec::new();
    for (name, used) in &node.uses {
        let bound = bound.as_deref_mut();
        let answer = analyze_name(name, *used, bound, global, type_params, class_entry);
        let resolved = match answer {
            Ok(resolved) => resolved,
            Err(message) => {
                refused.push(at_its_declaration(node, name, message));
                continue;
            }
        };
        match resolved {
            Resolved::Local => {
                local.insert(name.clone());
            }
            Resolved::Free => {
                free.insert(name.clone());
            }
            _ => {}
        }
        node.resolved.insert(name.clone(), resolved);
    }
    // CPython meets the names in the order the scope does.
    if let Some((_, first)) = refused.into_iter().min_by_key(|&(at, _)| at) {
        return Err(first);
    }
    Ok((local, free))
}

/// `inline_comprehension`: merges an inlined comprehension's names into the scope around it
/// (whose `uses` and `resolved` they are, a class's when `class`), where it has no entry.
fn inline_comprehension(
    class: bool,
    uses: &mut BTreeMap<String, Use>,
    resolved: &mut BTreeMap<String, Resolved>,
    comprehension: &mut Node,
    comprehension_free: &mut BTreeSet<String>,
    inlined_cells: &mut BTreeSet<String>,
) {
    let mut remove_class = false;
    for (name, used) in &comprehension.uses {
        let mut scope = comprehension
            .resolved
            .get(name)
            .copied()
            .unwrap_or(Resolved::GlobalImplicit);
        if scope == Resolved::Cell || comprehension.comp_cells.contains(name) {
            inlined_cells.insert(name.clone());
        }
        if scope == Resolved::Free && class && name == "__class__" {
            scope = Resolved::GlobalImplicit;
            settle_free(comprehension, name, comprehension_free);
            remove_class = true;
        }
        match uses.get(name) {
            None => {
                uses.insert(name.clone(), *used);
                resolved.insert(name.clone(), scope);
            }
            Some(existing) => {
                if existing.binds() && !class {
                    settle_free(comprehension, name, comprehension_free);
                }
            }
        }
    }
    // A class's `__class__` is never free through it: the comprehension reads it as the class's.
    if remove_class {
        comprehension.uses.remove("__class__");
        comprehension.resolved.remove("__class__");
    }
}

/// `name` is no longer free through `comprehension` unless a scope in it reads it freely
/// (`is_free_in_any_child`).
fn settle_free(comprehension: &Node, name: &str, comprehension_free: &mut BTreeSet<String>) {
    let free_in_child = comprehension
        .spliced()
        .iter()
        .any(|child| child.resolved.get(name) == Some(&Resolved::Free));
    if !free_in_child {
        comprehension_free.remove(name);
    }
}

impl<'a> Visitor<'a> for Walk<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::AnnAssign(assign) => {
                if assign.value.is_some() {
                    self.assign(&assign.target, assign.value.as_deref());
                }
                self.annotated(assign);
            }
            // The targets first, as CPython's table visits them.
            Stmt::Assign(assign) => {
                for target in &assign.targets {
                    self.assign(target, Some(&assign.value));
                }
                for target in &assign.targets {
                    self.visit_expr(target);
                }
                self.visit_expr(&assign.value);
            }
            Stmt::For(each) => {
                if each.is_async {
                    self.async_outside("async for", each.start());
                }
                self.assign(&each.target, None);
                self.visit_expr(&each.target);
                self.visit_expr(&each.iter);
                self.repeats(&each.body, &each.orelse);
            }
            Stmt::While(stmt) => {
                self.visit_expr(&stmt.test);
                self.repeats(&stmt.body, &stmt.orelse);
            }
            Stmt::With(with) => {
                if with.is_async {
                    self.async_outside("async with", with.start());
                }
                for item in &with.items {
                    item.optional_vars
                        .iter()
                        .for_each(|target| self.assign(target, None));
                }
                visitor::walk_stmt(self, stmt);
            }
            Stmt::AugAssign(assign) => self.added_to(assign),
            Stmt::Return(stmt) => {
                self.returned(stmt.value.as_deref(), stmt.start());
                stmt.value.iter().for_each(|value| self.visit_expr(value));
            }
            Stmt::Break(stmt) => self.leaves_a_loop("'break' outside loop", stmt.start()),
            Stmt::Continue(stmt) => {
                self.leaves_a_loop("'continue' not properly in loop", stmt.start());
            }
            Stmt::Match(stmt_match) => {
                let cases = &stmt_match.cases;
                let before_the_last = cases.iter().take(cases.len().saturating_sub(1));
                let taken = before_the_last.filter(|case| case.guard.is_none());
                self.patterns_after_one_that_takes_all(taken.map(|case| &case.pattern));
                visitor::walk_stmt(self, stmt);
            }
            Stmt::ClassDef(class) => self.class(class),
            Stmt::Import(import) => self.imports(import),
            Stmt::ImportFrom(from) => self.imports_from(from),
            // Its name binds here; its value is read in the compiler's own scope for the alias
            // (inside its type-parameter scope when it is generic), hidden, whose free names pass
            // through the scopes around it.
            Stmt::TypeAlias(alias) => {
                if let Expr::Name(name) = &*alias.name {
                    self.debug_by_the_statement(name.id.as_str(), alias.start());
                }
                self.visit_expr(&alias.name);
                let in_class = self.current.block == Block::Class;
                self.generic(alias.type_params.as_deref(), "alias", 0, |walk| {
                    walk.hidden("alias", Hides::TypeAlias, in_class, |walk| {
                        walk.visit_expr(&alias.value);
                    });
                });
            }
            // A name declared global in any scope is entered in the module's table as declared
            // global too, as CPython enters it.
            Stmt::Global(global) => {
                for name in &global.names {
                    let name = name.id.as_str();
                    self.declared_late("global", name, global.start());
                    self.mark(name, global.start(), |u| u.declared_global = true);
                    self.globals.insert(self.mangle(name));
                }
            }
            Stmt::Nonlocal(nonlocal) => {
                for name in &nonlocal.names {
                    let name = name.id.as_str();
                    self.declared_late("nonlocal", name, nonlocal.start());
                    self.mark(name, nonlocal.start(), |u| u.nonlocal = true);
                }
            }
            Stmt::Try(stmt) => self.tries(stmt),
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(name) => self.name(name),
            Expr::Named(named) => {
                self.not_in_a_hidden_scope("named expression", named.start());
                self.named_in_an_iterable(named.start());
                self.assign(&named.target, Some(&named.value));
                if let Expr::Name(target) = &*named.target
                    && self.current.comprehension()
                {
                    self.named_target(target.id.as_str(), target.start());
                }
                // The value first, as CPython's table visits it.
                self.visit_expr(&named.value);
                self.visit_expr(&named.target);
            }
            Expr::Yield(ExprYield { value, .. }) => {
                self.not_in_a_hidden_scope("yield expression", expr.start());
                self.yielded("yield", expr.start());
                value.iter().for_each(|value| self.visit_expr(value));
                self.current.yields = true;
                self.yield_in_a_comprehension(expr.start());
            }
            Expr::YieldFrom(from) => {
                self.not_in_a_hidden_scope("yield expression", expr.start());
                self.yielded("yield from", expr.start());
                self.visit_expr(&from.value);
                self.current.yields = true;
                self.yield_in_a_comprehension(expr.start());
            }
            Expr::Await(awaited) => {
                self.not_in_a_hidden_scope("await expression", expr.start());
                self.await_outside(expr.start());
                self.visit_expr(&awaited.value);
                self.current.awaits = true;
            }
            Expr::Attribute(attribute) => {
                let deleted = attribute.ctx == ExprContext::Del;
                // Before 3.14 CPython named no attribute deleted.
                if attribute.ctx == ExprContext::Store
                    || deleted && self.since_3_14() == Stage::Table
                {
                    self.shadows_debug(attribute.attr.id.as_str(), deleted, expr.start());
                }
                self.visit_expr(&attribute.value);
            }
            // The keys first, as CPython's table visits them.
            Expr::Dict(dict) => {
                let keys = dict.items.iter().filter_map(|item| item.key.as_ref());
                keys.chain(dict.items.iter().map(|item| &item.value))
                    .for_each(|expr| self.visit_expr(expr));
            }
            Expr::Starred(starred) => {
                self.starred_alone(starred.ctx, expr.start());
                self.visit_expr(&starred.value);
            }
            Expr::Tuple(ExprTuple { elts, ctx, .. }) | Expr::List(ExprList { elts, ctx, .. }) => {
                if *ctx == ExprContext::Store {
                    self.starred_targets(elts, expr.start());
                }
                self.unpacked(elts);
            }
            Expr::Set(set) => self.unpacked(&set.elts),
            Expr::Call(call) => {
                self.current.calls.push(call.start());
                // A generator expression that is a call's only argument, with no parentheses of its
                // own, starts at the call's: CPython's scope for it is on that line.
                for arg in &call.arguments.args {
                    if let Expr::Generator(generator) = arg
                        && !generator.parenthesized
                    {
                        self.bare_generators
                            .insert((generator.start(), generator.end()), call.arguments.start());
                    }
                }
                visitor::walk_expr(self, expr);
            }
            Expr::Lambda(lambda) => self.lambda(lambda),
            Expr::Generator(ExprGenerator {
                generators, elt, ..
            }) => {
                let start = self
                    .bare_generators
                    .get(&(expr.start(), expr.end()))
                    .copied()
                    .unwrap_or(expr.start());
                self.comprehension("genexpr", start, generators, &[elt]);
            }
            Expr::ListComp(comp) => {
                self.comprehension("listcomp", expr.start(), &comp.generators, &[&comp.elt]);
            }
            Expr::SetComp(comp) => {
                self.comprehension("setcomp", expr.start(), &comp.generators, &[&comp.elt]);
            }
            Expr::DictComp(comp) => {
                // A key is absent for an unpacking (`{**d for d in ds}`, Python 3.15).
                // The value before the key, as CPython's table visits them.
                let value: &Expr = &comp.value;
                let elements: Vec<&Expr> = [value].into_iter().chain(comp.key.as_deref()).collect();
                self.comprehension("dictcomp", expr.start(), &comp.generators, &elements);
            }
            _ => visitor::walk_expr(self, expr),
        }
    }

    /// The arguments of a call or a class: a `*x` among them is unpacked.
    fn visit_arguments(&mut self, arguments: &'a Arguments) {
        self.keyword_twice(arguments);
        self.unpacked(&arguments.args);
        for keyword in &*arguments.keywords {
            if let Some(name) = &keyword.arg {
                self.shadows_debug(name.id.as_str(), false, keyword.start());
            }
        }
        for keyword in &*arguments.keywords {
            self.visit_expr(&keyword.value);
        }
    }

    fn visit_pattern(&mut self, pattern: &'a Pattern) {
        match pattern {
            Pattern::MatchOr(PatternMatchOr { patterns, .. }) => {
                let before_the_last = patterns.iter().take(patterns.len().saturating_sub(1));
                self.patterns_after_one_that_takes_all(before_the_last);
            }
            Pattern::MatchSequence(PatternMatchSequence { patterns, .. }) => {
                self.starred_patterns(patterns, pattern.start());
            }
            Pattern::MatchClass(class) => self.keyword_patterns(&class.arguments.keywords),
            Pattern::MatchValue(value) => self.matched("patterns", &value.value, pattern.start()),
            Pattern::MatchMapping(mapping) => {
                for key in &mapping.keys {
                    self.matched("mapping pattern keys", key, pattern.start());
                }
            }
            _ => {}
        }
        visitor::walk_pattern(self, pattern);
        let bound = match pattern {
            Pattern::MatchAs(alias) => alias.name.as_ref(),
            Pattern::MatchStar(star) => star.name.as_ref(),
            Pattern::MatchMapping(mapping) => mapping.rest.as_ref(),
            _ => None,
        };
        if let Some(name) = bound {
            self.mark(name.id.as_str(), pattern.start(), |u| u.assigned = true);
            self.give(name.id.as_str(), Assigned::Other);
        }
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(clause) = handler;
        clause.type_.iter().for_each(|type_| self.visit_expr(type_));
        if let Some(name) = &clause.name {
            self.mark(name.id.as_str(), clause.start(), |u| u.assigned = true);
            self.unbinds(name.id.as_str(), clause.start());
        }
        self.visit_body(&clause.body);
    }
}
