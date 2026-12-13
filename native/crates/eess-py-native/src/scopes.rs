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

/// What kind of block a scope is, as CPython's table has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    Module,
    Class,
    Function,
    /// The compiler's own scope: an annotation, type-parameter or type-alias scope, or a type
    /// parameter's bound or default; function-like, and folded away in the output.
    Hidden,
    /// A list, set or dict comprehension; inlined into the scope around it unless that scope can
    /// see a class's names.
    Comprehension,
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

/// How CPython's compiled code looks a name up, by its instruction (spike 0693).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lookup {
    /// `LOAD_FAST`: a local of the code (a function's, or a comprehension's own).
    Fast,
    /// `LOAD_DEREF` of a cell the code owns.
    Cell,
    /// `LOAD_DEREF` of a closure over a function around it.
    Free,
    /// `LOAD_GLOBAL`: the module's names, then the builtins.
    Global,
    /// `LOAD_NAME`: the module's or the class's names, then the module's, then the builtins.
    Name,
    /// `LOAD_FROM_DICT_OR_GLOBALS`: the class's names, then the module's.
    ClassOrGlobal,
    /// `LOAD_FROM_DICT_OR_DEREF`: the class's names, then a closure.
    ClassOrFree,
}

impl Lookup {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Lookup::Fast => "fast",
            Lookup::Cell => "cell",
            Lookup::Free => "free",
            Lookup::Global => "global",
            Lookup::Name => "name",
            Lookup::ClassOrGlobal => "class_or_global",
            Lookup::ClassOrFree => "class_or_free",
        }
    }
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
    imports: BTreeMap<String, Vec<Option<String>>>,
    /// A module with a `*` import: a name it does not bind may come from it.
    star: bool,
    /// Where each name is written in it.
    names: Vec<Occurrence>,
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
    /// Not resolved, for this reason: `star-import`, `relative-import`, `imported-twice`.
    Declined(&'static str),
}

/// A name where it is written: the path of the scope it is in (`top/outer/inner`), how CPython
/// looks it up (`None` where the compiler never evaluates it), and what it resolves to.
#[derive(Debug)]
pub(crate) struct Place {
    pub scope: String,
    pub lookup: Option<Lookup>,
    pub origin: Origin,
}

/// Where calls and names are, by offset.
#[derive(Debug, Default)]
pub(crate) struct Bindings {
    pub names: BTreeMap<TextSize, Place>,
    pub calls: BTreeMap<TextSize, String>,
}

/// The scopes of `module`, read from `source`, as `version` reads it, and where its calls and
/// names resolve.
pub(crate) fn read(source: &str, module: &ModModule, version: PyVersion) -> (Scope, Bindings) {
    let mut walk = Walk {
        index: LineIndex::from_source_text(source),
        version,
        future_annotations: future_annotations(module),
        current: Node::new(Block::Module, "top".to_owned(), 0),
        outer: Vec::new(),
        globals: BTreeSet::new(),
        global_imports: BTreeMap::new(),
        evaluated: true,
        quiet: false,
        private: None,
        mangled_only: None,
        walrus: false,
    };
    walk.visit_body(&module.body);
    let mut module = walk.current;
    // A name declared global in any scope is entered in the module's table as declared global
    // too, as CPython enters it.
    for name in &walk.globals {
        module.mark(name, |u| u.declared_global = true);
    }
    analyze(&mut module, None, BTreeSet::new(), None);
    let mut bindings = Bindings::default();
    let resolver = Resolver {
        global_imports: &walk.global_imports,
    };
    resolver.place_all(&module, &mut Vec::new(), &mut bindings);
    (scope(&module, version), bindings)
}

/// Whether the module starts with `from __future__ import annotations` (after a docstring and
/// other `__future__` imports, where CPython reads them).
fn future_annotations(module: &ModModule) -> bool {
    let mut body = module.body.iter().peekable();
    if let Some(Stmt::Expr(first)) = body.peek()
        && first.value.is_string_literal_expr()
    {
        body.next();
    }
    body.map_while(|stmt| match stmt {
        Stmt::ImportFrom(from) if from.module.as_ref().is_some_and(|m| m.id == "__future__") => {
            Some(from)
        }
        _ => None,
    })
    .any(|from| {
        from.names
            .iter()
            .any(|alias| alias.name.id == "annotations")
    })
}

struct Resolver<'w> {
    /// The imports that bind a module's name from a function that declares it global.
    global_imports: &'w BTreeMap<String, Vec<Option<String>>>,
}

impl Resolver<'_> {
    /// Places each name and each call of `node` and of the scopes in it, `chain` being the scopes
    /// around `node`.
    fn place_all<'n>(&self, node: &'n Node, chain: &mut Vec<&'n Node>, bindings: &mut Bindings) {
        chain.push(node);
        let path = chain
            .iter()
            .filter(|scope| shown(scope))
            .map(|scope| scope.name.as_str())
            .collect::<Vec<_>>()
            .join("/");
        for occurrence in &node.names {
            let (lookup, binder, fallback) = self.lookup(occurrence, chain);
            let origin = self.bound_by(&occurrence.name, binder, fallback, chain);
            bindings.names.insert(
                occurrence.at,
                Place {
                    scope: path.clone(),
                    lookup,
                    origin,
                },
            );
        }
        for at in &node.calls {
            bindings.calls.insert(*at, path.clone());
        }
        for child in &node.children {
            self.place_all(child, chain, bindings);
        }
        chain.pop();
    }

    /// How CPython looks up `occurrence`, written in the last scope of `chain`; the index in
    /// `chain` of the scope whose binding it reads (0, the module, when none does; `None` for a
    /// cell of the compiler's own); and for a class's names, the scope it falls back to when the
    /// class has not bound it yet.
    fn lookup(
        &self,
        occurrence: &Occurrence,
        chain: &[&Node],
    ) -> (Option<Lookup>, Option<usize>, Option<usize>) {
        let name = occurrence.name.as_str();
        if !occurrence.evaluated {
            // Never compiled: resolved by the table of the scope it is written in.
            let visible = chain.iter().rposition(|scope| shown(scope)).unwrap_or(0);
            let binder = match at(chain, visible).resolved.get(name) {
                Some(Resolved::Local | Resolved::Cell) => Some(visible),
                Some(Resolved::Free) => free_binder(name, chain, visible),
                _ => Some(0),
            };
            return (None, binder, None);
        }
        // The code it is compiled in: the nearest scope that is not an inlined comprehension.
        let unit_at = chain.iter().rposition(|scope| !scope.inlined).unwrap_or(0);
        let unit = at(chain, unit_at);
        let comprehensions = chain.get(unit_at + 1..).unwrap_or_default();
        let in_inlined = !comprehensions.is_empty();
        // The compiler compiles an inlined comprehension with its own scope for a name where the
        // two differ (`TweakInlinedComprehensionScopes`), and a name it binds as a hidden fast
        // local of a module or a class.
        let mut scope = unit.resolved.get(name).copied();
        let mut fast_hidden = false;
        let mut owner = unit_at;
        let with_name = comprehensions
            .iter()
            .enumerate()
            .filter_map(|(step, comprehension)| {
                Some((step, comprehension, *comprehension.resolved.get(name)?))
            });
        for (step, comprehension, inner) in with_name {
            let in_class_block = step == 0 && unit.block == Block::Class;
            let differs = Some(inner) != scope
                && inner != Resolved::Free
                && !(inner == Resolved::Cell && scope == Some(Resolved::Free));
            if differs || in_class_block {
                scope = Some(inner);
            }
            let used = comprehension.uses.get(name).copied().unwrap_or_default();
            if used.assigned && !used.nonlocal {
                owner = unit_at + 1 + step;
                fast_hidden |= !unit.function_like();
            } else if in_class_block {
                fast_hidden = true;
            }
        }
        let by_name = || {
            if unit.block == Block::Class && in_inlined {
                Lookup::Global
            } else {
                Lookup::Name
            }
        };
        let lookup = match scope {
            Some(Resolved::Free | Resolved::Cell)
                if (unit.block == Block::Class && !in_inlined) || unit.can_see_class =>
            {
                Lookup::ClassOrFree
            }
            Some(Resolved::Cell) => Lookup::Cell,
            Some(Resolved::Free) => Lookup::Free,
            Some(Resolved::Local) if unit.function_like() || fast_hidden => Lookup::Fast,
            Some(Resolved::GlobalImplicit) if unit.function_like() && unit.can_see_class => {
                Lookup::ClassOrGlobal
            }
            Some(Resolved::GlobalImplicit) if unit.function_like() => Lookup::Global,
            Some(Resolved::GlobalExplicit) => Lookup::Global,
            _ => by_name(),
        };
        let class_at = || {
            if unit.block == Block::Class {
                Some(unit_at)
            } else {
                chain.iter().rposition(|scope| scope.block == Block::Class)
            }
        };
        let binds = |index: usize| {
            at(chain, index)
                .uses
                .get(name)
                .is_some_and(|used| used.binds())
        };
        let class = class_at().filter(|class| binds(*class));
        let (binder, fallback) = match lookup {
            Lookup::Fast | Lookup::Cell => (Some(owner), None),
            Lookup::Free => (free_binder(name, chain, unit_at), None),
            Lookup::Global => (Some(0), None),
            Lookup::Name if binds(unit_at) => (Some(unit_at), Some(0)),
            Lookup::Name => (Some(0), None),
            Lookup::ClassOrGlobal => class.map_or((Some(0), None), |class| (Some(class), Some(0))),
            Lookup::ClassOrFree => {
                let free = free_binder(name, chain, unit_at);
                class.map_or((free, None), |class| (Some(class), free))
            }
        };
        (Some(lookup), binder, fallback)
    }

    /// What `name` is, the scope at `binder` in `chain` being the one whose binding it reads, and
    /// the one at `fallback` the one it reads when that binding is not made yet.
    fn bound_by(
        &self,
        name: &str,
        binder: Option<usize>,
        fallback: Option<usize>,
        chain: &[&Node],
    ) -> Origin {
        let Some(binder) = binder else {
            return Origin::Local;
        };
        let module = at(chain, 0);
        let node = at(chain, binder);
        let imported_at = |index: usize| {
            let mut origins: BTreeSet<&Option<String>> = at(chain, index)
                .imports
                .get(name)
                .into_iter()
                .flatten()
                .collect();
            if index == 0 {
                origins.extend(self.global_imports.get(name).into_iter().flatten());
            }
            origins
        };
        let mut origins = imported_at(binder);
        // A class's name bound otherwise than by an import reads the scope it falls back to until
        // it is bound: an import there is read (spike 0693).
        if origins.is_empty()
            && let Some(fallback) = fallback
        {
            origins = imported_at(fallback);
        }
        // A name an import binds is read as the import, whatever else binds it (spike 0693).
        match origins.into_iter().collect::<Vec<_>>().as_slice() {
            [Some(origin)] => return Origin::Import(origin.clone()),
            [] => {}
            origins if origins.iter().any(|origin| origin.is_none()) => {
                return Origin::Declined("relative-import");
            }
            _ => return Origin::Declined("imported-twice"),
        }
        if node.uses.get(name).is_some_and(|used| used.binds()) {
            Origin::Local
        } else if module.star {
            Origin::Declined("star-import")
        } else {
            Origin::Unbound
        }
    }
}

/// The scope of `chain` at `index`, the module when there is none.
#[expect(
    clippy::expect_used,
    reason = "a chain always holds the module: `place_all` pushes it first"
)]
fn at<'n>(chain: &[&'n Node], index: usize) -> &'n Node {
    chain
        .get(index)
        .or(chain.first())
        .copied()
        .expect("a scope chain holds its module")
}

/// The index in `chain` of the nearest scope around the one at `from` that binds `name` for a
/// closure: a class's names are not seen. A type parameter's scope is among them; `None` for a
/// cell of the compiler's own (`__class__`).
fn free_binder(name: &str, chain: &[&Node], from: usize) -> Option<usize> {
    chain
        .get(..from)
        .unwrap_or_default()
        .iter()
        .rposition(|scope| {
            scope.block != Block::Class
                && matches!(
                    scope.resolved.get(name),
                    Some(Resolved::Local | Resolved::Cell)
                )
        })
}

/// Whether a scope is shown in the output, as a scope of the code.
fn shown(node: &Node) -> bool {
    match node.block {
        Block::Module | Block::Class | Block::Function => true,
        Block::Hidden => false,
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
            star: false,
            names: Vec::new(),
            calls: Vec::new(),
        }
    }

    fn mark(&mut self, name: &str, set: impl FnOnce(&mut Use)) {
        set(self.uses.entry(name.to_owned()).or_default());
    }

    /// `_PyST_IsFunctionLike`.
    fn function_like(&self) -> bool {
        matches!(
            self.block,
            Block::Function | Block::Hidden | Block::Comprehension
        )
    }

    /// `ste_comprehension`: a comprehension or a generator expression.
    fn comprehension(&self) -> bool {
        self.block == Block::Comprehension || self.generator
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

struct Walk {
    index: LineIndex,
    version: PyVersion,
    future_annotations: bool,
    /// The scope being walked.
    current: Node,
    /// The scopes around it, outermost first.
    outer: Vec<Node>,
    /// The names `global` statements declare, in any scope.
    globals: BTreeSet<String>,
    /// The imports that bind a module's name from a function that declares it global.
    global_imports: BTreeMap<String, Vec<Option<String>>>,
    /// Walking what CPython compiles.
    evaluated: bool,
    /// Walking what no scope's table holds: names are placed, and no scope uses them.
    quiet: bool,
    /// The name of the class the walk is in, whose private names (`__x`) are mangled.
    private: Option<String>,
    /// In a generic class's type-parameter scope, the only names mangled: its type parameters.
    mangled_only: Option<BTreeSet<String>>,
    /// Visiting the target of `:=`.
    walrus: bool,
}

impl Walk {
    fn line(&self, offset: TextSize) -> usize {
        self.index.line_index(offset).get()
    }

    fn mark(&mut self, name: &str, set: impl FnOnce(&mut Use)) {
        let name = self.mangle(name);
        self.current.mark(&name, set);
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
        // A type-parameter or annotation scope's lazy scopes see a class's names when it does.
        node.can_see_class |= node.block == Block::Hidden && self.current.can_see_class;
        let parent = std::mem::replace(&mut self.current, node);
        self.outer.push(parent);
        walk(self);
        let parent = self.outer.pop().expect("`enter` pops the scope it pushed");
        let child = std::mem::replace(&mut self.current, parent);
        self.current.children.push(child);
    }

    /// A hidden scope of the compiler's, which sees a class's names when `in_class`.
    fn hidden(&mut self, name: &str, in_class: bool, walk: impl FnOnce(&mut Self)) {
        let mut node = Node::new(Block::Hidden, name.to_owned(), 0);
        node.can_see_class = in_class;
        self.enter(node, walk);
    }

    fn parameters(&mut self, parameters: &Parameters) {
        for parameter in parameters.iter() {
            self.mark(parameter.name().id.as_str(), |u| u.parameter = true);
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
        let parameters: Vec<&Expr> = function
            .parameters
            .iter()
            .filter_map(ruff_python_ast::AnyParameterRef::annotation)
            .collect();
        let returns = function.returns.as_deref();
        let evaluated = !self.future_annotations;
        if self.reads_annotations() {
            let groups = [parameters, returns.into_iter().collect()];
            for group in groups.iter().filter(|group| !group.is_empty()) {
                self.read_annotations(group, false, evaluated);
            }
        } else {
            let all: Vec<&Expr> = parameters.into_iter().chain(returns).collect();
            let in_class = self.current.block == Block::Class || self.current.can_see_class;
            self.read_annotations(&all, in_class, evaluated);
        }
    }

    /// `annotations`, read here on 3.12 and 3.13 (in no scope under
    /// `from __future__ import annotations`), and from 3.14 in a hidden scope that sees a class's
    /// names when `in_class`.
    fn read_annotations(&mut self, annotations: &[&Expr], in_class: bool, evaluated: bool) {
        if annotations.is_empty() {
            return;
        }
        let visit = |walk: &mut Self| {
            for annotation in annotations {
                walk.visit_expr(annotation);
            }
        };
        self.unevaluated(evaluated, |walk| {
            if !walk.reads_annotations() {
                walk.hidden("__annotate__", in_class, visit);
            } else if walk.future_annotations {
                walk.quietly(visit);
            } else {
                visit(walk);
            }
        });
    }

    /// Walks what no scope's table holds: its names are placed where they are written, never
    /// evaluated, and no scope uses them.
    fn quietly(&mut self, walk: impl FnOnce(&mut Self)) {
        let was = self.quiet;
        self.quiet = true;
        self.unevaluated(false, walk);
        self.quiet = was;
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
        let mut node = Node::new(Block::Hidden, name.to_owned(), line);
        node.can_see_class = self.current.block == Block::Class;
        self.enter(node, |walk| {
            for param in &params.type_params {
                walk.mark(param.name().id.as_str(), |u| u.assigned = true);
            }
            // Bounds and defaults are read lazily, each in a scope of its own.
            for param in &params.type_params {
                let (bound, default) = match param {
                    TypeParam::TypeVar(var) => (var.bound.as_deref(), var.default.as_deref()),
                    TypeParam::ParamSpec(spec) => (None, spec.default.as_deref()),
                    TypeParam::TypeVarTuple(var) => (None, var.default.as_deref()),
                };
                for expr in bound.into_iter().chain(default) {
                    walk.hidden(param.name().id.as_str(), false, |walk| {
                        walk.visit_expr(expr)
                    });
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
        self.generic(function.type_params.as_deref(), &name, line, |walk| {
            walk.annotations(function);
            walk.enter(Node::new(Block::Function, name.clone(), line), |walk| {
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
                walk.visit_body(&class.body);
            });
        });
        self.private = outer;
        self.mangled_only = was;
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
        self.enter(Node::new(Block::Function, name.to_owned(), line), |walk| {
            if let Some(parameters) = &lambda.parameters {
                walk.parameters(parameters);
            }
            walk.visit_expr(&lambda.body);
        });
    }

    /// A comprehension (`kind`: `listcomp`, `setcomp`, `dictcomp`, `genexpr`): its first iterable
    /// is read in the scope around it, the rest in a scope of its own.
    fn comprehension(
        &mut self,
        kind: &str,
        start: TextSize,
        generators: &[Comprehension],
        elements: &[&Expr],
    ) {
        // A comprehension has at least one clause.
        generators
            .first()
            .into_iter()
            .for_each(|first| self.visit_expr(&first.iter));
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
        let mut node = Node::new(block, name, self.line(start));
        node.generator = generator;
        self.enter(node, |walk| {
            for (at, clause) in generators.iter().enumerate() {
                walk.visit_expr(&clause.target);
                if at > 0 {
                    walk.visit_expr(&clause.iter);
                }
                for condition in &clause.ifs {
                    walk.visit_expr(condition);
                }
            }
            for element in elements {
                walk.visit_expr(element);
            }
        });
    }

    /// The target of `:=` in a comprehension binds in the scope around the comprehensions
    /// (`symtable_extend_namedexpr_scope`): a function's local, or a module's global.
    fn named_target(&mut self, id: &str) {
        let id = self.mangle(id);
        let id = id.as_str();
        let in_comprehension = self.current.comprehension();
        let target = self
            .outer
            .iter_mut()
            .rev()
            .find(|scope| !scope.comprehension())
            .filter(|_| in_comprehension);
        match target {
            Some(scope) if scope.block == Block::Function => {
                scope.mark(id, |u| u.assigned = true);
                self.mark(id, |u| {
                    u.nonlocal = true;
                    u.assigned = true;
                });
            }
            Some(scope) if scope.block == Block::Module => {
                scope.mark(id, |u| u.declared_global = true);
                self.mark(id, |u| {
                    u.declared_global = true;
                    u.assigned = true;
                });
            }
            // Outside a comprehension; or in one in a class's or a type's scope, which CPython
            // refuses when it compiles it.
            _ => self.mark(id, |u| u.assigned = true),
        }
    }

    fn import(&mut self, bound: &str, origin: Option<String>) {
        let bound = self.mangle(bound);
        let bound = bound.as_str();
        // An import under `global` binds the module's name.
        let global = self.current.block != Block::Module
            && self
                .current
                .uses
                .get(bound)
                .is_some_and(|used| used.declared_global);
        let imports = if global {
            &mut self.global_imports
        } else {
            &mut self.current.imports
        };
        imports.entry(bound.to_owned()).or_default().push(origin);
        self.mark(bound, |u| u.imported = true);
    }

    /// `x: T` binds `x`; `(x): T` binds it only with a value; another target is read as an
    /// expression. The annotation is evaluated only at a module's or a class's level, not under
    /// `from __future__ import annotations`, and from 3.14 only a plain name's.
    fn annotated(&mut self, assign: &StmtAnnAssign) {
        match &*assign.target {
            Expr::Name(name) if assign.simple || assign.value.is_some() => {
                self.mark(name.id.as_str(), |u| u.assigned = true);
            }
            Expr::Name(_) => {}
            target => self.visit_expr(target),
        }
        let in_function = self.current.function_like();
        // From 3.14 the annotation of a target that is not a plain name is never compiled.
        let evaluated =
            !in_function && !self.future_annotations && (assign.simple || self.reads_annotations());
        if self.reads_annotations() || !in_function {
            let in_class = self.current.block == Block::Class && !self.future_annotations;
            self.read_annotations(&[&assign.annotation], in_class, evaluated);
        } else {
            // In a function's body from 3.14 an annotation is in no scope's table.
            self.quietly(|walk| walk.visit_expr(&assign.annotation));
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
        Block::Function | Block::Hidden | Block::Comprehension => ScopeKind::Function,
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

/// `analyze_name`: where `name`, used as `used`, resolves.
fn analyze_name(
    name: &str,
    used: Use,
    bound: Option<&mut BTreeSet<String>>,
    global: &mut BTreeSet<String>,
    class_entry: Option<&BTreeMap<String, Use>>,
) -> Resolved {
    if used.declared_global {
        global.insert(name.to_owned());
        if let Some(bound) = bound {
            bound.remove(name);
        }
        return Resolved::GlobalExplicit;
    }
    if used.nonlocal {
        return Resolved::Free;
    }
    if used.binds() {
        global.remove(name);
        return Resolved::Local;
    }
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
/// and `class_entry` the names of the class it sees; returns the names free in it.
fn analyze(
    node: &mut Node,
    mut bound: Option<BTreeSet<String>>,
    mut global: BTreeSet<String>,
    class_entry: Option<&BTreeMap<String, Use>>,
) -> BTreeSet<String> {
    let class = node.block == Block::Class;
    let mut local = BTreeSet::new();
    let mut free = BTreeSet::new();
    let mut new_bound = BTreeSet::new();
    let mut new_global = BTreeSet::new();
    if class {
        new_global.clone_from(&global);
        new_bound.extend(bound.iter().flatten().cloned());
    }
    for (name, used) in &node.uses {
        let resolved = analyze_name(name, *used, bound.as_mut(), &mut global, class_entry);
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
    if class {
        new_bound.insert("__class__".to_owned());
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
        let mut child_free = analyze(child, Some(new_bound.clone()), new_global.clone(), entry);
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
    free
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
                    self.import(bound, Some(origin.to_owned()));
                }
            }
            Stmt::ImportFrom(from) => {
                for alias in &from.names {
                    let bound = alias.asname.as_ref().unwrap_or(&alias.name).id.as_str();
                    if bound == "*" {
                        self.current.star |= self.current.block == Block::Module;
                        continue;
                    }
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
                let in_class = self.current.block == Block::Class;
                self.generic(alias.type_params.as_deref(), "alias", 0, |walk| {
                    walk.hidden("alias", in_class, |walk| walk.visit_expr(&alias.value));
                });
            }
            // A name declared global in any scope is entered in the module's table as declared
            // global too, as CPython enters it.
            Stmt::Global(global) => {
                for name in &global.names {
                    self.mark(name.id.as_str(), |u| u.declared_global = true);
                    let name = self.mangle(name.id.as_str());
                    self.globals.insert(name);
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
                self.current.names.push(Occurrence {
                    at: name.start(),
                    name: self.mangle(id),
                    evaluated: self.evaluated,
                });
                if self.quiet {
                    return;
                }
                // Stored or deleted binds; `Invalid` is only in a tree with errors, never read here.
                if std::mem::take(&mut self.walrus) {
                    self.named_target(id);
                } else if name.ctx == ExprContext::Load {
                    self.mark(id, |u| u.referenced = true);
                } else {
                    self.mark(id, |u| u.assigned = true);
                }
            }
            Expr::Named(named) => {
                // The value first, as CPython's table visits it.
                self.visit_expr(&named.value);
                self.walrus = true;
                self.visit_expr(&named.target);
                self.walrus = false;
            }
            Expr::Call(call) => {
                self.current.calls.push(call.start());
                visitor::walk_expr(self, expr);
            }
            Expr::Lambda(lambda) => self.lambda(lambda),
            Expr::Generator(ExprGenerator {
                generators, elt, ..
            }) => self.comprehension("genexpr", expr.start(), generators, &[elt]),
            Expr::ListComp(comp) => {
                self.comprehension("listcomp", expr.start(), &comp.generators, &[&comp.elt]);
            }
            Expr::SetComp(comp) => {
                self.comprehension("setcomp", expr.start(), &comp.generators, &[&comp.elt]);
            }
            Expr::DictComp(comp) => {
                // A key is absent for an unpacking (`{**d for d in ds}`, Python 3.15).
                let elements: Vec<&Expr> = comp
                    .key
                    .as_deref()
                    .into_iter()
                    .chain([&*comp.value])
                    .collect();
                self.comprehension("dictcomp", expr.start(), &comp.generators, &elements);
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
