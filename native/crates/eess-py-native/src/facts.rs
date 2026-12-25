//! The facts of one Python module (plan 0686, tasks 11 and 13 to 16): its imports, definitions
//! with their type parameters, `type` aliases, variables, calls, the names it reads, `except` handlers, changes of `__all__` and the comments a
//! rule reads, ported from the eess-py spike (lab finding
//! 4125) with its shapes kept.
//!
//! Every text fact is the source exactly as written (what `ast.get_source_segment` gives); every
//! line is 1-based and every column a byte offset into its line in UTF-8 (CPython's `col_offset`),
//! so the CPython recorder (`conformance/record/py/facts.py`, task 12) gives the same facts. The
//! positions, the text, the qualnames, `in_class` and the `type: ignore` comments are CPython's own
//! reading; the import contexts, a handler's breadth and its body's shape, the kinds of change of
//! `__all__` and the `eess-exclude` comments are eess-py's classification of CPython's tree (`conformance/SCHEMA.md`, `eess-py-facts/1`).
//! The walk recurses where the tree nests, which the depth guard bounds (spike 0687, bug 0688).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
use ruff_python_ast::token::{TokenKind, Tokens};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{
    Decorator, ExceptHandler, Expr, ExprCall, ExprContext, ModModule, Operator,
    ParameterWithDefault, Parameters, Stmt, StmtAnnAssign, StmtAugAssign, StmtClassDef,
    StmtFunctionDef, StmtIf, StmtImport, StmtImportFrom, StmtTry, StmtTypeAlias, TypeParam,
    TypeParams,
};
use ruff_python_parser::Parsed;
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextRange, TextSize};
use serde::Serialize;

/// `import a.b as c`, or `from .x import y as z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportKind {
    Import,
    From,
}

/// Where an import sits; each flag on its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct ImportContext {
    /// In the body of an `if` or `elif` whose test is `TYPE_CHECKING` or `<anything>.TYPE_CHECKING`
    /// (not of its `else`).
    pub type_checking: bool,
    /// In the body, or a handler, of a `try` with a handler for `ImportError` or
    /// `ModuleNotFoundError`.
    pub try_import_error: bool,
    /// Inside a function's body, at any depth.
    pub function: bool,
}

/// One name an import statement binds: `import a, b` is two.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Import {
    /// The line of the name, as CPython's `alias.lineno`: an import over several lines gives each
    /// name its own.
    pub line: usize,
    pub kind: ImportKind,
    /// `import a.b`: `a.b`; `from .x import y`: `x`; `None` for `from . import y`.
    pub module: Option<String>,
    pub level: u32,
    /// `from x import y`: `y`, or `*`; `None` for `import a.b`.
    pub name: Option<String>,
    pub asname: Option<String>,
    /// `lazy import a` or `lazy from a import b` (PEP 810, Python 3.15): bound when first used.
    pub lazy: bool,
    /// Where it is made at once even of a module that `__lazy_modules__` lists (PEP 810): in a function, in a
    /// class's body, under a handler or the `finally` of a `try`, and a `*` import.
    pub eager: bool,
    #[serde(flatten)]
    pub context: ImportContext,
    /// Where it has been made for certain, by offsets, whatever runs of what stands there: from where it is written to the end of the block
    /// it is in, and in the `else` of the `try` whose body that block is, which runs only once the body has run to its end.
    #[serde(skip)]
    pub made: [Range<usize>; 2],
}

/// The kind of a function's parameter, by the names CPython's `ast.arguments` gives its lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum ParamKind {
    #[serde(rename = "posonly")]
    PositionalOnly,
    #[serde(rename = "arg")]
    Positional,
    #[serde(rename = "vararg")]
    VarArgs,
    #[serde(rename = "kwonly")]
    KeywordOnly,
    #[serde(rename = "kwarg")]
    VarKeywords,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Param {
    pub name: String,
    pub kind: ParamKind,
    pub annotation: Option<String>,
    #[serde(rename = "default")]
    pub has_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum DefKind {
    Class {
        /// Bases and keywords as written, in source order: `Base`, `metaclass=ABCMeta`, `**kw`.
        bases: Vec<String>,
        /// Each base's name, where its reference is; `None` for one that is no dotted name (`Generic[T]`).
        base_names: Vec<Option<NameAt>>,
    },
    Function {
        #[serde(rename = "async")]
        is_async: bool,
        params: Vec<Param>,
        returns: Option<String>,
    },
}

/// A `def` or a `class`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Def {
    /// The line of `def`, `async` or `class`, not of a decorator, as CPython's `lineno`.
    pub line: usize,
    pub name: String,
    /// CPython's `__qualname__`: `A.m`, `f.<locals>.g`, and `g` for a function a `global`
    /// statement of the scope around it names.
    pub qualname: String,
    pub decorators: Vec<String>,
    /// Each decorator's name, as `decorators` orders them (plan 0686, task 33): the dotted name left
    /// once its calls are taken off (`functools.cache` of `@functools.cache`, `app.route` of
    /// `@app.route("/")`), written where its reference is; `None` for one that names nothing
    /// (`@decorators[0]`).
    pub decorator_names: Vec<Option<NameAt>>,
    /// The line it starts on, as CPython's `co_firstlineno`: its first decorator's expression's, or
    /// `line` where it has none.
    pub first_line: usize,
    /// Its type parameters (`def f[T](...)`, `class C[T]`), in order.
    pub type_params: Vec<TypeParamFact>,
    #[serde(flatten)]
    pub kind: DefKind,
    /// In a class's scope: a method, or a nested class, under an `if` or a `try` of the class's
    /// body too.
    pub in_class: bool,
}

/// A dotted name where it is written: the place and the parts of its reference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NameAt {
    pub line: usize,
    pub col: usize,
    pub parts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Call {
    pub line: usize,
    pub col: usize,
    /// The callee as written: `print`, `self.x.y`, `a.b().c`.
    pub callee: String,
    /// The callee's names when it is a dotted name (`["os", "getenv"]`), else `None`.
    pub parts: Option<Vec<String>>,
    /// Its argument, where that is one text given by its place, and nothing else is given:
    /// `a.b` of `import_module("a.b")`.
    pub text: Option<String>,
    /// Whether it is a decorator that is a name alone (`@lru_cache`), at that name: Python calls it with what it decorates.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub decorator: bool,
    #[serde(flatten)]
    pub resolved: Resolution,
}

pub(crate) use crate::scopes::Binder;
pub use crate::scopes::Resolution;

/// A type parameter (PEP 695; plan 0686, task 16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TypeParamFact {
    pub name: String,
    pub kind: TypeParamKind,
    /// A `TypeVar`'s bound or constraints as written: `int`, `(int, str)`.
    pub bound: Option<String>,
    /// Its default as written (`T = int`, Python 3.13 on).
    pub default: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TypeParamKind {
    TypeVar,
    TypeVarTuple,
    ParamSpec,
}

/// A `type` statement (plan 0686, task 16), wherever it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TypeAlias {
    pub line: usize,
    pub col: usize,
    pub name: String,
    pub type_params: Vec<TypeParamFact>,
    /// The aliased type as written.
    pub value: String,
}

/// A name an assignment outside any function binds (plan 0686, task 14): at module level or in a
/// class's scope, by `=` (each target, and each name of a tuple or list target) or by an
/// annotation. A class field is one in a class's scope that no `global` statement there names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Variable {
    pub line: usize,
    pub col: usize,
    pub name: String,
    /// `Settings.model_config` for a class field; the name for a module's variable.
    pub qualname: String,
    /// The annotation as written: `int`, `list[str]`; `None` for a plain assignment.
    pub annotation: Option<String>,
    /// Assigned a value: an annotation alone (`x: int`) has none.
    pub has_value: bool,
    pub in_class: bool,
    /// The class whose field it is, by its index in the module's definitions.
    pub class: Option<usize>,
    /// What makes its value, where that is a call of a dotted name (`TypeVar` of `T = TypeVar("T")`), where its
    /// reference is.
    pub made_by: Option<NameAt>,
    /// Whether a statement of its scope annotates its name: this one, or one above or below it.
    pub annotated: bool,
    /// Whether no statement above it in its scope is an assignment of its name.
    pub first: bool,
}

/// A name the module reads (plan 0686, task 13): a name, or a dotted name (`os.environ`), loaded,
/// taken whole and not as its parts. `os.environ["HOME"]` reads `os.environ`; `os.environ.get(k)`
/// reads `os.environ.get`; `a.b.c = 1` reads `a.b`; `f().x` reads `f`, and `.x` of what `f()`
/// gives is no name. An augmented assignment reads its target: `os.environ |= extra` reads
/// `os.environ`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reference {
    pub line: usize,
    pub col: usize,
    /// The name as written (`os.environ`, or `os . environ`).
    pub name: String,
    /// Its names, outermost first: `["os", "environ"]`, however it is written.
    pub parts: Vec<String>,
    #[serde(flatten)]
    pub resolved: Resolution,
    /// Whether it stands under `if TYPE_CHECKING:`, as [`ImportContext::type_checking`] says of an import.
    #[serde(skip)]
    pub(crate) type_checking: bool,
    /// Its offset, for [`Import::made`].
    #[serde(skip)]
    pub at: usize,
}

/// An `except` clause (plan 0686, task 15), wherever it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Handler {
    /// Where `except` is.
    pub line: usize,
    pub col: usize,
    /// The type as written: `ValueError`, `(OSError, KeyError)`; `None` for a bare `except:`.
    #[serde(rename = "type")]
    pub type_: Option<String>,
    /// The name after `as`.
    pub name: Option<String>,
    /// An `except*` clause.
    pub star: bool,
    /// Each type the clause names, a tuple's one by one, as a dotted name's parts
    /// (`["errors", "Exception"]`) and where that is written, as the reference of it that says what it
    /// names, or `None` for a type that is no dotted name (`errors[0]`);
    /// empty for a bare `except:`. Which are broad is the rule's to judge, through the bindings
    /// in scope (plan 0686, tasks 19 and 40).
    pub catches: Vec<Option<NameAt>>,
    /// The body's shape once string statements, `pass` and `...` are left out: nothing left
    /// (`pass`), one `continue`, one `break`, or one `return` of nothing or a constant
    /// (`return_constant`); `None` for any other body.
    pub body: Option<BodyShape>,
    /// The function or the class it is in, by its qualname; `None` at the module's top.
    pub within: Option<String>,
    /// A `raise` or an `assert` in what the body runs: not in the functions and lambdas it defines.
    pub raises: bool,
    /// A call there, a decorator's among them.
    pub calls: bool,
    /// A read there of the exception it catches, by the name after `as`.
    pub uses: bool,
}

/// What a handler's body does, when it does one trivial thing (`Handler::body`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyShape {
    Pass,
    Continue,
    Break,
    ReturnConstant,
}

/// How a statement outside any function or class changes a list of names the module keeps
/// (`__all__`, `__lazy_modules__`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum AllOp {
    #[serde(rename = "=")]
    Assign,
    #[serde(rename = "+=")]
    AugAdd,
    #[serde(rename = "extend")]
    Extend,
    #[serde(rename = "append")]
    Append,
    /// A change eess-py does not read: an item set or deleted, the list deleted or imported, an
    /// augmented assignment other than `+=`, a list method other than `extend` and `append`, or one
    /// of those two called otherwise than with one value. Never dropped, so a rule over `__all__`
    /// can say it cannot judge it.
    #[serde(rename = "other")]
    Other,
}

/// A change of `__all__`, or of `__lazy_modules__`, outside any function or class. `names` is `None` when
/// they are not a literal of strings, or the change is one eess-py does not read: a computed list is
/// not guessed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AllChange {
    pub line: usize,
    pub op: AllOp,
    pub names: Option<Vec<String>>,
}

/// A name of a module that an assignment gives the value of another, in the module's own code or in a function that
/// declares it global.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alias {
    pub name: String,
    /// The name whose value it is given, by its index in the module's references.
    pub reference: usize,
}

/// A name, written out, that is set on what a dotted name gives (bug 0850): `util` of `pkg.util = 1`, by an assignment, a `for`, a
/// `with` or a comprehension; of the builtin `setattr(pkg, "util", 1)`; and of what puts it in a dictionary of names, `pkg.__dict__`,
/// `vars(pkg)` or a function's `f.__globals__`: `["util"] = 1`, `.setdefault("util", 1)`, `.update(util=1)`, `.update({"util": 1})`. An
/// annotation alone sets nothing, and an augmented assignment only what is there. A name that is not written out (`setattr(pkg, name,
/// 1)`) is none: which it is, nothing says (bug 0853).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Store {
    /// The line that sets it.
    pub line: usize,
    /// What it is set on, by the index in the module's references of the dotted name that begins with it: `pkg`, `pkg.__dict__`,
    /// `pkg.__dict__.update`, `f.__globals__`.
    pub reference: usize,
    pub name: String,
    /// Whether what it is given is written out there ([`is_written_out`]), and so is no module: `pkg.util = importlib.reload(pkg.util)`
    /// gives a package the submodule it has.
    pub written: bool,
}

/// A name of a module that an import gives it: one in its own code, not in a class's, or in a function or a class that
/// declares the name global.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct ImportedName {
    pub name: String,
    /// The import that gives it, by its index in the module's imports.
    pub import: usize,
}

/// The comments a rule reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentKind {
    /// One that silences a type checker on its line: `# type: ignore[code]`, or another checker's own
    /// ([`crate::comments`]).
    TypeIgnore,
    /// A comment naming `eess-exclude`.
    EessExclude,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comment {
    pub line: usize,
    pub kind: CommentKind,
    pub text: String,
}

/// The facts of one module, each list in source order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Facts {
    pub imports: Vec<Import>,
    pub defs: Vec<Def>,
    pub type_aliases: Vec<TypeAlias>,
    pub variables: Vec<Variable>,
    pub calls: Vec<Call>,
    pub references: Vec<Reference>,
    pub handlers: Vec<Handler>,
    pub all: Vec<AllChange>,
    /// The changes of `__lazy_modules__`: the modules Python 3.15 imports lazily from there on (PEP 810).
    pub lazy_modules: Vec<AllChange>,
    /// The module's own names that an assignment gives another name's value (`getenv = os.getenv`).
    pub aliases: Vec<Alias>,
    /// The names the module sets on what its references give.
    pub stores: Vec<Store>,
    /// The module's own names that an import gives it.
    pub imported: Vec<ImportedName>,
    /// The module's own names that an assignment gives a value that no one name says ([`Resolution::value`]).
    pub values: Vec<String>,
    pub comments: Vec<Comment>,
    /// The module's scope, and the scopes in it (task 17).
    pub scopes: crate::scopes::Scope,
    /// Whether the module may give itself names that nothing in it writes ([`crate::defined::may_add`]): worked out once, of
    /// its references, and no fact of its own.
    #[serde(skip)]
    pub(crate) may_add: bool,
}

/// The facts of `source`, parsed as `parsed` without errors, as `version` reads it
/// (`crate::facts`).
pub(crate) fn read(
    source: &str,
    parsed: &Parsed<ModModule>,
    (scopes, bindings): (crate::scopes::Scope, crate::scopes::Bindings),
) -> Facts {
    let mut collector = Collector {
        bindings,
        source,
        index: LineIndex::from_source_text(source),
        tokens: parsed.tokens(),
        facts: Facts {
            imports: Vec::new(),
            defs: Vec::new(),
            type_aliases: Vec::new(),
            imported: Vec::new(),
            values: Vec::new(),
            variables: Vec::new(),
            calls: Vec::new(),
            references: Vec::new(),
            handlers: Vec::new(),
            all: Vec::new(),
            lazy_modules: Vec::new(),
            aliases: Vec::new(),
            stores: Vec::new(),
            comments: Vec::new(),
            scopes,
            may_add: false,
        },
        type_checking: 0,
        try_import_error: 0,
        function: 0,
        tries: 0,
        block: Default::default(),
        scopes: Vec::new(),
        import_index: BTreeMap::new(),
        reference_at: BTreeMap::new(),
        stored: Vec::new(),
    };
    collector.visit_body(&parsed.syntax().body);
    collector.read_comments();
    // Calls in source order: the walk meets a comprehension's clauses before its element. Two
    // calls that start at one place (`f()()`) stay as the walk met them, the one around first.
    collector
        .facts
        .calls
        .sort_by_key(|call| (call.line, call.col));
    collector
        .facts
        .references
        .sort_by_key(|reference| (reference.line, reference.col));
    // Each resolution's imports and aliases by their index, now that every import is read and the references are in
    // order.
    let places: Vec<(usize, usize)> = collector
        .facts
        .references
        .iter()
        .map(|reference| (reference.line, reference.col))
        .collect();
    let reference_at = |at: &TextSize| {
        let place = collector.reference_at.get(at)?;
        places.binary_search(place).ok()
    };
    collector.facts.aliases = collector.aliases(reference_at);
    collector.facts.stores = collector.stores(reference_at);
    collector.facts.imported = collector.imported_names();
    let index = &collector.import_index;
    let values = collector.bindings.module_values().into_iter();
    collector.facts.values = values.map(str::to_owned).collect();
    annotated_in_its_scope(&mut collector.facts.variables);
    let resolutions = collector
        .facts
        .calls
        .iter_mut()
        .map(|call| &mut call.resolved)
        .chain(
            collector
                .facts
                .references
                .iter_mut()
                .map(|r| &mut r.resolved),
        );
    for resolution in resolutions {
        resolution.imports = resolution
            .import_at
            .iter()
            .filter_map(|at| index.get(at).copied())
            .collect();
        resolution.imports.sort_unstable();
        let aliases = resolution.alias_at.iter();
        resolution.aliases = aliases.filter_map(reference_at).collect();
        resolution.aliases.sort_unstable();
    }
    // A `try`'s handlers are met before a `try` in its body.
    collector
        .facts
        .handlers
        .sort_by_key(|handler| (handler.line, handler.col));
    collector.facts.may_add = crate::defined::may_add_by(&collector.facts.references);
    collector.facts
}

/// Says of each variable whether its scope annotates its name, and whether it is the first there of its name.
fn annotated_in_its_scope(variables: &mut [Variable]) {
    let of = |variable: &Variable| (variable.class, variable.name.clone());
    let annotated: BTreeSet<_> = variables
        .iter()
        .filter(|variable| variable.annotation.is_some())
        .map(of)
        .collect();
    let mut met = BTreeSet::new();
    for variable in variables {
        let name = of(variable);
        variable.annotated = annotated.contains(&name);
        variable.first = met.insert(name);
    }
}

struct Collector<'a> {
    /// Where the module's calls and names are, and what each name resolves to.
    bindings: crate::scopes::Bindings,
    source: &'a str,
    index: LineIndex,
    tokens: &'a Tokens,
    facts: Facts,
    type_checking: usize,
    try_import_error: usize,
    function: usize,
    /// The `try` statements whose handlers or `finally` the statement being visited runs under.
    tries: usize,
    /// The end of the block that the statement being visited is in, and the `else` that runs only after the whole of it.
    block: (TextSize, TextRange),
    /// The functions and classes around the statement being visited, innermost last.
    scopes: Vec<Scope>,
    /// Each import's index in the facts, by where its alias is written.
    import_index: BTreeMap<TextSize, usize>,
    /// Each reference's line and column, by where it is written.
    reference_at: BTreeMap<TextSize, (usize, usize)>,
    /// Each name set on what a dotted name gives, as it is met.
    stored: Vec<Stored>,
}

/// A [`Store`] where it is written.
struct Stored {
    /// The expression that sets it.
    by: TextRange,
    /// Where the dotted name it is set on starts.
    on: TextSize,
    name: String,
    /// [`Store::written`].
    written: bool,
}

/// A function's or a class's scope.
struct Scope {
    qualname: String,
    /// What the qualname of a definition in it begins with: `A.`, `f.<locals>.`.
    prefix: String,
    class: bool,
    /// Its index in the module's definitions.
    def: usize,
    /// The names its `global` statements declare.
    globals: Vec<String>,
}

impl Collector<'_> {
    /// The module's own names that an assignment gives another name's value; `reference_at`: the index of the reference that starts there.
    fn aliases(&self, reference_at: impl Fn(&TextSize) -> Option<usize>) -> Vec<Alias> {
        let aliases = self.bindings.module_aliases().filter_map(|(name, at)| {
            Some(Alias {
                name: name.to_owned(),
                reference: reference_at(&at)?,
            })
        });
        let mut aliases: Vec<Alias> = aliases.collect();
        aliases.sort_by(|a, b| (&a.name, a.reference).cmp(&(&b.name, b.reference)));
        aliases
    }

    /// The names the module sets on what its references give, by line.
    fn stores(&self, reference_at: impl Fn(&TextSize) -> Option<usize>) -> Vec<Store> {
        let stores = self.stored.iter().filter_map(|stored| {
            Some(Store {
                line: self.line(stored.by.start()),
                reference: reference_at(&stored.on)?,
                name: stored.name.clone(),
                written: stored.written,
            })
        });
        let mut stores: Vec<Store> = stores.collect();
        stores.sort();
        stores
    }

    /// The module's own names that an import gives it, in order.
    fn imported_names(&self) -> Vec<ImportedName> {
        let imported = self.bindings.module_imports.iter();
        let mut imported: Vec<ImportedName> = imported
            .filter_map(|(name, at)| {
                let (name, import) = (name.clone(), *self.import_index.get(at)?);
                Some(ImportedName { name, import })
            })
            .collect();
        imported.sort();
        imported
    }

    fn line(&self, offset: TextSize) -> usize {
        self.index.line_index(offset).get()
    }

    fn col(&self, offset: TextSize) -> usize {
        let line = self.index.line_index(offset);
        (offset - self.index.line_start(line, self.source)).to_usize()
    }

    fn text(&self, range: TextRange) -> String {
        self.source
            .get(range.start().to_usize()..range.end().to_usize())
            .unwrap_or_default()
            .to_owned()
    }

    /// CPython's qualname of a definition named `name` here: the module's, or a `global` one's,
    /// is its name.
    fn qualname(&self, name: &str) -> String {
        match self.scopes.last() {
            Some(scope) if !scope.globals.iter().any(|global| global == name) => {
                format!("{}{name}", scope.prefix)
            }
            _ => name.to_owned(),
        }
    }

    fn in_class(&self) -> bool {
        self.scopes.last().is_some_and(|scope| scope.class)
    }

    /// The names `stmt` binds, when it is an assignment at module level or in a class's scope (a
    /// class inside a function too).
    fn variables(&mut self, stmt: &Stmt) {
        let (targets, annotation, has_value): (Vec<&Expr>, Option<&Expr>, bool) = match stmt {
            Stmt::Assign(assign) => (assign.targets.iter().collect(), None, true),
            // CPython keeps no annotation for a target in parentheses (`(x): int = 1`, `simple` 0).
            Stmt::AnnAssign(assign) if assign.simple => (
                vec![&*assign.target],
                Some(&*assign.annotation),
                assign.value.is_some(),
            ),
            Stmt::AnnAssign(assign) if assign.value.is_some() => {
                (vec![&*assign.target], None, true)
            }
            _ => return,
        };
        let made_by = match (stmt, targets.as_slice()) {
            (Stmt::Assign(assign), [Expr::Name(_)]) => self.made_by(Some(&assign.value)),
            (Stmt::AnnAssign(assign), _) => self.made_by(assign.value.as_deref()),
            _ => None,
        };
        let mut names = Vec::new();
        for target in targets {
            bound_names(target, &mut names);
        }
        let class = self.scopes.last().map(|scope| scope.def);
        for name in names {
            let id = name.id.as_str();
            let field = self.in_class() && self.qualname(id) != id;
            let variable = Variable {
                line: self.line(name.start()),
                col: self.col(name.start()),
                name: id.to_owned(),
                qualname: self.qualname(id),
                annotation: annotation.map(|annotation| self.text(annotation.range())),
                has_value,
                in_class: field,
                class: class.filter(|_| field),
                made_by: made_by.clone(),
                annotated: false,
                first: false,
            };
            self.facts.variables.push(variable);
        }
    }

    fn enter(&mut self, qualname: &str, def: usize, class: bool, body: &[Stmt]) {
        let mut globals = Globals(Vec::new());
        globals.visit_body(body);
        self.scopes.push(Scope {
            qualname: qualname.to_owned(),
            def,
            prefix: if class {
                format!("{qualname}.")
            } else {
                format!("{qualname}.<locals>.")
            },
            class,
            globals: globals.0,
        });
    }

    fn context(&self) -> ImportContext {
        ImportContext {
            type_checking: self.type_checking > 0,
            try_import_error: self.try_import_error > 0,
            function: self.function > 0,
        }
    }

    /// The line of the `def`, `async` or `class` keyword: the first token after the last
    /// decorator.
    fn keyword_line(&self, stmt: TextRange, decorators: &[Decorator]) -> usize {
        let Some(last) = decorators.last() else {
            return self.line(stmt.start());
        };
        let after = last.end();
        let from = self.tokens.partition_point(|token| token.start() < after);
        let keyword = self
            .tokens
            .get(from..)
            .unwrap_or_default()
            .iter()
            .find(|token| {
                !matches!(
                    token.kind(),
                    TokenKind::Newline | TokenKind::NonLogicalNewline | TokenKind::Comment
                )
            })
            .map_or(stmt.start(), Ranged::start);
        self.line(keyword)
    }

    fn type_params(&self, type_params: Option<&TypeParams>) -> Vec<TypeParamFact> {
        let text = |expr: Option<&Expr>| expr.map(|expr| self.text(expr.range()));
        type_params
            .map_or(&[][..], |params| &params.type_params)
            .iter()
            .map(|param| match param {
                TypeParam::TypeVar(var) => TypeParamFact {
                    name: var.name.id.to_string(),
                    kind: TypeParamKind::TypeVar,
                    bound: text(var.bound.as_deref()),
                    default: text(var.default.as_deref()),
                },
                TypeParam::TypeVarTuple(var) => TypeParamFact {
                    name: var.name.id.to_string(),
                    kind: TypeParamKind::TypeVarTuple,
                    bound: None,
                    default: text(var.default.as_deref()),
                },
                TypeParam::ParamSpec(spec) => TypeParamFact {
                    name: spec.name.id.to_string(),
                    kind: TypeParamKind::ParamSpec,
                    bound: None,
                    default: text(spec.default.as_deref()),
                },
            })
            .collect()
    }

    fn type_alias(&mut self, alias: &StmtTypeAlias) {
        let fact = TypeAlias {
            line: self.line(alias.start()),
            col: self.col(alias.start()),
            name: self.text(alias.name.range()),
            type_params: self.type_params(alias.type_params.as_deref()),
            value: self.text(alias.value.range()),
        };
        self.facts.type_aliases.push(fact);
    }

    fn texts(&self, decorators: &[Decorator]) -> Vec<String> {
        decorators
            .iter()
            .map(|decorator| self.text(decorator.expression.range()))
            .collect()
    }

    /// Each decorator's dotted name, its calls taken off, where its reference is.
    fn decorator_names(&self, decorators: &[Decorator]) -> Vec<Option<NameAt>> {
        decorators
            .iter()
            .map(|decorator| {
                let mut named = &decorator.expression;
                while let Expr::Call(call) = named {
                    named = &call.func;
                }
                self.name_at(named)
            })
            .collect()
    }

    /// The dotted name that `expr` is, where it is written.
    fn name_at(&self, expr: &Expr) -> Option<NameAt> {
        dotted_parts(expr).map(|parts| NameAt {
            line: self.line(expr.start()),
            col: self.col(expr.start()),
            parts,
        })
    }

    /// The name that a value is a call of.
    fn made_by(&self, value: Option<&Expr>) -> Option<NameAt> {
        let called = value.and_then(Expr::as_call_expr)?;
        self.name_at(&called.func)
    }

    /// The line a definition starts on: its first decorator's expression's, else its keyword's.
    fn first_line(&self, stmt: TextRange, decorators: &[Decorator]) -> usize {
        decorators.first().map_or_else(
            || self.keyword_line(stmt, decorators),
            |first| self.line(first.expression.start()),
        )
    }

    fn param(&self, parameter: &ParameterWithDefault, kind: ParamKind) -> Param {
        Param {
            name: parameter.parameter.name.id.to_string(),
            kind,
            annotation: parameter
                .parameter
                .annotation
                .as_deref()
                .map(|annotation| self.text(annotation.range())),
            has_default: parameter.default.is_some(),
        }
    }

    fn params(&self, parameters: &Parameters) -> Vec<Param> {
        let star = |parameter: &ruff_python_ast::Parameter, kind| Param {
            name: parameter.name.id.to_string(),
            kind,
            annotation: parameter
                .annotation
                .as_deref()
                .map(|annotation| self.text(annotation.range())),
            has_default: false,
        };
        let mut params: Vec<Param> = parameters
            .posonlyargs
            .iter()
            .map(|p| self.param(p, ParamKind::PositionalOnly))
            .chain(
                parameters
                    .args
                    .iter()
                    .map(|p| self.param(p, ParamKind::Positional)),
            )
            .collect();
        params.extend(
            parameters
                .vararg
                .as_deref()
                .map(|p| star(p, ParamKind::VarArgs)),
        );
        params.extend(
            parameters
                .kwonlyargs
                .iter()
                .map(|p| self.param(p, ParamKind::KeywordOnly)),
        );
        params.extend(
            parameters
                .kwarg
                .as_deref()
                .map(|p| star(p, ParamKind::VarKeywords)),
        );
        params
    }

    fn read_comments(&mut self) {
        for token in self.tokens.iter() {
            if token.kind() != TokenKind::Comment {
                continue;
            }
            let text = self.text(token.range());
            let Some(kind) = crate::comments::kind(&text) else {
                continue;
            };
            let line = self.line(token.start());
            self.facts.comments.push(Comment { line, kind, text });
        }
    }

    fn record_all(&mut self, stmt: &Stmt) {
        let line = self.line(stmt.start());
        if let Some((op, names)) = all_change(stmt) {
            self.facts.all.push(AllChange { line, op, names });
        }
        if let Some((op, names)) = list_change(stmt, LAZY_MODULES) {
            self.facts.lazy_modules.push(AllChange { line, op, names });
        }
    }

    fn function(&mut self, function: &StmtFunctionDef) {
        let qualname = self.qualname(function.name.id.as_str());
        let def = Def {
            line: self.keyword_line(function.range, &function.decorator_list),
            name: function.name.id.to_string(),
            qualname: qualname.clone(),
            decorators: self.texts(&function.decorator_list),
            decorator_names: self.decorator_names(&function.decorator_list),
            first_line: self.first_line(function.range, &function.decorator_list),
            type_params: self.type_params(function.type_params.as_deref()),
            kind: DefKind::Function {
                is_async: function.is_async,
                params: self.params(&function.parameters),
                returns: function
                    .returns
                    .as_deref()
                    .map(|returns| self.text(returns.range())),
            },
            in_class: self.in_class(),
        };
        let at = self.facts.defs.len();
        self.facts.defs.push(def);
        for decorator in &function.decorator_list {
            self.visit_decorator(decorator);
            self.called_as_a_decorator(&decorator.expression);
        }
        if let Some(type_params) = &function.type_params {
            self.visit_type_params(type_params);
        }
        self.visit_parameters(&function.parameters);
        if let Some(returns) = &function.returns {
            self.visit_annotation(returns);
        }
        self.enter(&qualname, at, false, &function.body);
        self.function += 1;
        self.visit_body(&function.body);
        self.function -= 1;
        self.scopes.pop();
    }

    fn class(&mut self, class: &StmtClassDef) {
        let qualname = self.qualname(class.name.id.as_str());
        let bases = class
            .arguments
            .as_deref()
            .map_or_else(Vec::new, |arguments| {
                let mut items: Vec<(TextSize, String)> = arguments
                    .args
                    .iter()
                    .map(|base| (base.start(), self.text(base.range())))
                    .collect();
                items.extend(arguments.keywords.iter().map(|keyword| {
                    let value = self.text(keyword.value.range());
                    let text = match &keyword.arg {
                        Some(arg) => format!("{}={value}", arg.id),
                        None => format!("**{value}"),
                    };
                    (keyword.start(), text)
                }));
                items.sort_by_key(|(at, _)| *at);
                items.into_iter().map(|(_, text)| text).collect()
            });
        let positional = class.arguments.iter().flat_map(|given| &given.args);
        let base_names = positional.map(|base| self.name_at(base)).collect();
        let def = Def {
            line: self.keyword_line(class.range, &class.decorator_list),
            name: class.name.id.to_string(),
            qualname: qualname.clone(),
            decorators: self.texts(&class.decorator_list),
            decorator_names: self.decorator_names(&class.decorator_list),
            first_line: self.first_line(class.range, &class.decorator_list),
            type_params: self.type_params(class.type_params.as_deref()),
            kind: DefKind::Class { bases, base_names },
            in_class: self.in_class(),
        };
        let at = self.facts.defs.len();
        self.facts.defs.push(def);
        for decorator in &class.decorator_list {
            self.visit_decorator(decorator);
            self.called_as_a_decorator(&decorator.expression);
        }
        if let Some(type_params) = &class.type_params {
            self.visit_type_params(type_params);
        }
        if let Some(arguments) = &class.arguments {
            self.visit_arguments(arguments);
        }
        self.enter(&qualname, at, true, &class.body);
        self.visit_body(&class.body);
        self.scopes.pop();
    }

    /// An `if` and its `elif` and `else` clauses: a body is type-checking where its own test is
    /// `TYPE_CHECKING`, as CPython reads an `elif` as an `if` inside the `else`.
    fn if_clauses(&mut self, stmt: &StmtIf) {
        self.guarded_body(Some(&stmt.test), &stmt.body);
        for clause in &stmt.elif_else_clauses {
            self.guarded_body(clause.test.as_ref(), &clause.body);
        }
    }

    fn guarded_body(&mut self, test: Option<&Expr>, body: &[Stmt]) {
        let type_checking = test.is_some_and(is_type_checking);
        if let Some(test) = test {
            self.visit_expr(test);
        }
        self.type_checking += usize::from(type_checking);
        self.visit_body(body);
        self.type_checking -= usize::from(type_checking);
    }

    /// A `try`, each part in the tree's order: which of them handle an `ImportError`, and which Python runs under a
    /// handler or a `finally` of it, as its `else` is only where it has one.
    fn try_parts(&mut self, stmt: &StmtTry) {
        let import_error = usize::from(catches_import_error(&stmt.handlers));
        self.tries += 1;
        self.try_import_error += import_error;
        self.visit_block(&stmt.body, &stmt.orelse);
        for handler in &stmt.handlers {
            self.visit_except_handler(handler);
        }
        self.try_import_error -= import_error;
        self.tries -= usize::from(stmt.finalbody.is_empty());
        self.visit_body(&stmt.orelse);
        self.visit_body(&stmt.finalbody);
        self.tries -= usize::from(!stmt.finalbody.is_empty());
    }

    /// The statements of `body`, and after the whole of it `then`, the `else` of the `try` whose body it is ([`Import::made`]).
    fn visit_block(&mut self, body: &[Stmt], then: &[Stmt]) {
        let around = self.block;
        let end = body.last().map_or(around.0, Ranged::end);
        let then = then.first().zip(then.last());
        let after = then.map(|(first, last)| TextRange::new(first.start(), last.end()));
        self.block = (end, after.unwrap_or_default());
        visitor::walk_body(self, body);
        self.block = around;
    }

    fn handlers(&mut self, stmt: &StmtTry) {
        for ExceptHandler::ExceptHandler(handler) in &stmt.handlers {
            let type_ = handler.type_.as_deref();
            let mut effects = Effects {
                caught: handler.name.as_ref().map(|name| name.id.as_str()),
                ..Effects::default()
            };
            effects.visit_body(&handler.body);
            let fact = Handler {
                line: self.line(handler.start()),
                col: self.col(handler.start()),
                type_: type_.map(|type_| self.text(type_.range())),
                name: handler.name.as_ref().map(|name| name.id.to_string()),
                star: stmt.is_star,
                catches: type_.map_or_else(Vec::new, |type_| match type_ {
                    Expr::Tuple(tuple) => {
                        tuple.elts.iter().map(|each| self.name_at(each)).collect()
                    }
                    _ => vec![self.name_at(type_)],
                }),
                body: body_shape(&handler.body),
                within: self.scopes.last().map(|scope| scope.qualname.clone()),
                raises: effects.raises,
                calls: effects.calls,
                uses: effects.uses,
            };
            self.facts.handlers.push(fact);
        }
    }

    /// Whether an import here is made at once ([`Import::eager`]).
    fn is_eager(&self) -> bool {
        !self.scopes.is_empty() || self.tries > 0
    }

    /// Where what `alias` imports has been imported for certain ([`Import::made`]).
    fn made(&self, alias: &impl Ranged) -> [Range<usize>; 2] {
        let (end, after) = self.block;
        [
            alias.start().to_usize()..end.to_usize(),
            after.start().to_usize()..after.end().to_usize(),
        ]
    }

    fn import(&mut self, import: &StmtImport) {
        let context = self.context();
        let imports: Vec<Import> = import
            .names
            .iter()
            .map(|alias| Import {
                line: self.line(alias.start()),
                kind: ImportKind::Import,
                module: Some(alias.name.id.to_string()),
                level: 0,
                name: None,
                asname: alias.asname.as_ref().map(|asname| asname.id.to_string()),
                lazy: import.is_lazy,
                eager: self.is_eager(),
                context,
                made: self.made(alias),
            })
            .collect();
        self.read_imports(import.names.iter().map(Ranged::start), imports);
    }

    /// `imports`, whose aliases are written at `places`, read into the facts.
    fn read_imports(&mut self, places: impl Iterator<Item = TextSize>, imports: Vec<Import>) {
        let first = self.facts.imports.len();
        for (offset, place) in places.enumerate() {
            self.import_index.insert(place, first + offset);
        }
        self.facts.imports.extend(imports);
    }

    fn import_from(&mut self, from: &StmtImportFrom) {
        let context = self.context();
        let imports: Vec<Import> = from
            .names
            .iter()
            .map(|alias| Import {
                line: self.line(alias.start()),
                kind: ImportKind::From,
                module: from.module.as_ref().map(|module| module.id.to_string()),
                level: from.level,
                name: Some(alias.name.id.to_string()),
                asname: alias.asname.as_ref().map(|asname| asname.id.to_string()),
                lazy: from.is_lazy,
                eager: self.is_eager() || alias.name.id == "*",
                context,
                made: self.made(alias),
            })
            .collect();
        self.read_imports(from.names.iter().map(Ranged::start), imports);
    }
}

/// The names the `global` statements of a scope's body declare, its nested scopes left out.
struct Globals(Vec<String>);

impl<'a> StatementVisitor<'a> for Globals {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Global(global) => self
                .0
                .extend(global.names.iter().map(|name| name.id.to_string())),
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
            _ => walk_stmt(self, stmt),
        }
    }
}

impl<'a> Visitor<'a> for Collector<'_> {
    fn visit_body(&mut self, body: &'a [Stmt]) {
        self.visit_block(body, &[]);
    }

    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if self.scopes.is_empty() {
            self.record_all(stmt);
        }
        if self.scopes.is_empty() || self.in_class() {
            self.variables(stmt);
        }
        if let Stmt::Try(stmt) = stmt {
            self.handlers(stmt);
        }
        if let Stmt::TypeAlias(alias) = stmt {
            self.type_alias(alias);
        }
        match stmt {
            Stmt::Import(import) => self.import(import),
            Stmt::ImportFrom(from) => self.import_from(from),
            Stmt::FunctionDef(function) => self.function(function),
            Stmt::ClassDef(class) => self.class(class),
            Stmt::If(stmt) => self.if_clauses(stmt),
            Stmt::Try(stmt) => self.try_parts(stmt),
            Stmt::AugAssign(assign) if is_dotted(&assign.target) => {
                self.reference(&assign.target);
                self.visit_expr(&assign.value);
            }
            // An annotation alone (`pkg.x: int`) sets nothing, and an augmented assignment only what is there.
            Stmt::AnnAssign(StmtAnnAssign {
                target,
                value: None,
                ..
            })
            | Stmt::AugAssign(StmtAugAssign { target, .. }) => {
                visitor::walk_stmt(self, stmt);
                let target = target.range();
                self.stored.retain(|stored| stored.by != target);
            }
            Stmt::Assign(assign) => {
                visitor::walk_stmt(self, stmt);
                self.given(&assign.targets, &assign.value);
            }
            Stmt::AnnAssign(StmtAnnAssign {
                target,
                value: Some(value),
                ..
            }) => {
                visitor::walk_stmt(self, stmt);
                self.given(std::slice::from_ref(target), value);
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            let start = call.start();
            let parts = dotted_parts(&call.func);
            let mut resolved = self.resolution(first_name_start(&call.func), parts.as_deref());
            resolved.scope = self.call_scope(start);
            let call = Call {
                line: self.line(start),
                col: self.col(start),
                callee: self.text(call.func.range()),
                parts,
                text: lone_text(call),
                decorator: false,
                resolved,
            };
            self.facts.calls.push(call);
        }
        self.stores_by(expr);
        if is_loaded_name(expr) {
            self.reference(expr);
            // A dotted name holds nothing else to read.
            return;
        }
        visitor::walk_expr(self, expr);
    }
}

impl Collector<'_> {
    /// The path of the scope the call at `start` is in.
    #[expect(
        clippy::expect_used,
        reason = "the scope walk places every call the facts walk meets: both walk the whole module"
    )]
    fn call_scope(&self, start: TextSize) -> String {
        self.bindings
            .calls
            .get(&start)
            .cloned()
            .expect("every call is placed")
    }

    /// What the dotted name `parts`, whose first name is at `at`, resolves to.
    fn resolution(&self, at: TextSize, parts: Option<&[String]>) -> Resolution {
        crate::scopes::resolution(&self.bindings, at, parts)
    }

    /// Marks what `targets`, which an assignment gives `value`, set as given what is written out, where that is: each target the whole of
    /// it, and none that a tuple of targets takes a part of.
    fn given(&mut self, targets: &[Expr], value: &Expr) {
        if is_written_out(value) {
            for stored in &mut self.stored {
                stored.written |= targets.iter().any(|target| target.range() == stored.by);
            }
        }
    }

    /// The names `expr` sets, where it sets one or more ([`Store`]).
    fn stores_by(&mut self, expr: &Expr) {
        let (on, names) = match expr {
            Expr::Attribute(attribute) if attribute.ctx == ExprContext::Store => (
                Some(&*attribute.value),
                vec![(attribute.attr.to_string(), false)],
            ),
            Expr::Subscript(item) if item.ctx == ExprContext::Store => {
                let name = text_of(&item.slice);
                let names = name.into_iter().map(|name| (name, false)).collect();
                (self.whose_names(&item.value), names)
            }
            Expr::Call(call) => self.set_by_a_call(call),
            _ => return,
        };
        // On what no dotted name gives, it is not read.
        if let Some(on) = on.filter(|on| is_dotted(on)) {
            let (by, on) = (expr.range(), on.start());
            let stored = names.into_iter().map(|(name, written)| Stored {
                by,
                on,
                name,
                written,
            });
            self.stored.extend(stored);
        }
    }

    /// What a call sets names on, and those it writes out, each with whether what it is given is: the builtin `setattr`, or `update` or
    /// `setdefault` of a dictionary of names.
    fn set_by_a_call<'e>(&self, call: &'e ExprCall) -> (Option<&'e Expr>, Vec<(String, bool)>) {
        let given = &*call.arguments.args;
        let one = |name: &Expr, given: bool| text_of(name).map(|name| (name, given));
        if let [on, name, value] = given
            && self.is_builtin(call, "setattr")
        {
            let name = one(name, is_written_out(value));
            return (Some(on), name.into_iter().collect());
        }
        let Expr::Attribute(method) = &*call.func else {
            return (None, Vec::new());
        };
        let names = match (method.attr.as_str(), given) {
            // Given nothing more, it sets `None`.
            ("setdefault", [name, rest @ ..]) => {
                let name = one(name, rest.iter().all(is_written_out));
                name.into_iter().collect()
            }
            ("update", given) => {
                let items = given.iter().filter_map(Expr::as_dict_expr);
                let items = items.flat_map(|given| &given.items);
                let keys =
                    items.filter_map(|item| one(item.key.as_ref()?, is_written_out(&item.value)));
                let named = call.arguments.keywords.iter();
                let named = named.filter_map(|each| {
                    Some((each.arg.as_ref()?.to_string(), is_written_out(&each.value)))
                });
                keys.chain(named).collect()
            }
            _ => Vec::new(),
        };
        (self.whose_names(&method.value), names)
    }

    /// The names of what `expr` is the dictionary of: `pkg` of `pkg.__dict__` and `vars(pkg)`, `f` of a function's `f.__globals__`.
    fn whose_names<'e>(&self, expr: &'e Expr) -> Option<&'e Expr> {
        match expr {
            Expr::Attribute(names) if matches!(&*names.attr, "__dict__" | "__globals__") => {
                Some(&names.value)
            }
            Expr::Call(call) if self.is_builtin(call, "vars") => {
                match (&*call.arguments.args, &*call.arguments.keywords) {
                    ([on], []) => Some(on),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Whether `call` calls Python's own `name`: by its name, which a `*` import may bind too, or by its module's.
    fn is_builtin(&self, call: &ExprCall, name: &str) -> bool {
        let Some(parts) = dotted_parts(&call.func) else {
            return false;
        };
        let read = self.resolution(first_name_start(&call.func), Some(&parts));
        match read.qualified.as_deref() {
            Some(read) => read.strip_prefix("builtins.").unwrap_or(read) == name,
            None => parts == [name] && read.declined == Some("star-import"),
        }
    }

    /// The call that Python makes of a decorator which is a name alone; one that is a call gives what it calls no name.
    fn called_as_a_decorator(&mut self, expr: &Expr) {
        let Some(parts) = dotted_parts(expr) else {
            return;
        };
        let resolved = self.resolution(first_name_start(expr), Some(&parts));
        let call = Call {
            line: self.line(expr.start()),
            col: self.col(expr.start()),
            callee: self.text(expr.range()),
            parts: Some(parts),
            text: None,
            decorator: true,
            resolved,
        };
        self.facts.calls.push(call);
    }

    /// `expr`, a dotted name, as a name the module reads.
    fn reference(&mut self, expr: &Expr) {
        let start = expr.start();
        let parts = dotted_parts(expr).unwrap_or_default();
        let resolved = self.resolution(first_name_start(expr), Some(&parts));
        let (line, col) = (self.line(start), self.col(start));
        self.reference_at.insert(start, (line, col));
        let reference = Reference {
            line,
            col,
            name: self.text(expr.range()),
            parts,
            resolved,
            type_checking: self.type_checking > 0,
            at: start.to_usize(),
        };
        self.facts.references.push(reference);
    }
}

/// Whether what `expr` gives is written out there, and so is a value for certain and no module: a literal, with a sign or without, or a
/// display ([`is_a_display`]). What a call gives, and what a name does, may be a module.
fn is_written_out(expr: &Expr) -> bool {
    match expr {
        Expr::UnaryOp(signed) => signed.operand.is_literal_expr(),
        _ => is_a_display(expr),
    }
}

/// Whether `expr` is a literal, an f-string, a list, a tuple, a set or a dictionary, a comprehension or a lambda.
pub(crate) fn is_a_display(expr: &Expr) -> bool {
    match expr {
        Expr::FString(_)
        | Expr::List(_)
        | Expr::Tuple(_)
        | Expr::Set(_)
        | Expr::Dict(_)
        | Expr::ListComp(_)
        | Expr::SetComp(_)
        | Expr::DictComp(_)
        | Expr::Generator(_)
        | Expr::Lambda(_) => true,
        _ => expr.is_literal_expr(),
    }
}

/// The text `expr` is, where it is one that Rust can hold: with half a character alone (`"\ud800"`), read as U+FFFD, it is none.
fn text_of(expr: &Expr) -> Option<String> {
    match expr {
        Expr::StringLiteral(text) => Some(text.value.to_str().to_owned()),
        _ => None,
    }
    .filter(|text| !text.contains('\u{fffd}'))
}

/// Where a dotted name's first name is: in `(os).environ`, after the parenthesis.
pub(crate) fn first_name_start(expr: &Expr) -> TextSize {
    match expr {
        Expr::Attribute(attribute) => first_name_start(&attribute.value),
        _ => expr.start(),
    }
}

/// A dotted name's names, outermost first; `None` for an expression that is no dotted name.
pub(crate) fn dotted_parts(expr: &Expr) -> Option<Vec<String>> {
    match expr {
        Expr::Name(name) => Some(vec![name.id.to_string()]),
        Expr::Attribute(attribute) => {
            let mut parts = dotted_parts(&attribute.value)?;
            parts.push(attribute.attr.id.to_string());
            Some(parts)
        }
        _ => None,
    }
}

/// The text a call is given, where it is given nothing else. One that holds half a character alone (`"\ud800"`), which
/// the parser reads as U+FFFD, is none, and so is one that holds that.
fn lone_text(call: &ExprCall) -> Option<String> {
    match (&*call.arguments.args, &*call.arguments.keywords) {
        ([text], []) => text_of(text),
        _ => None,
    }
}

/// The list of the modules Python 3.15 imports lazily (PEP 810).
const LAZY_MODULES: &str = "__lazy_modules__";

/// How `stmt` changes `__all__`, if it does, and the names when they are a literal of strings.
pub(crate) fn all_change(stmt: &Stmt) -> Option<(AllOp, Option<Vec<String>>)> {
    list_change(stmt, "__all__")
}

/// How `stmt` changes the module's list `list`, if it does, and the names when they are a literal of strings.
fn list_change(stmt: &Stmt, list: &str) -> Option<(AllOp, Option<Vec<String>>)> {
    let is_item_of_all = |expr: &Expr| is_item_of(expr, list);
    let string_list = |expr: &Expr| string_list(expr, list);
    match stmt {
        Stmt::Assign(assign) if assign.targets.iter().any(|t| is_name(t, list)) => {
            Some((AllOp::Assign, string_list(&assign.value)))
        }
        Stmt::Assign(assign) if assign.targets.iter().any(is_item_of_all) => {
            Some((AllOp::Other, None))
        }
        Stmt::AnnAssign(assign) if assign.value.is_some() && is_name(&assign.target, list) => {
            Some((AllOp::Assign, assign.value.as_deref().and_then(string_list)))
        }
        Stmt::AnnAssign(assign) if assign.value.is_some() && is_item_of_all(&assign.target) => {
            Some((AllOp::Other, None))
        }
        Stmt::AugAssign(assign) if assign.op == Operator::Add && is_name(&assign.target, list) => {
            Some((AllOp::AugAdd, string_list(&assign.value)))
        }
        Stmt::AugAssign(assign)
            if is_name(&assign.target, list) || is_item_of_all(&assign.target) =>
        {
            Some((AllOp::Other, None))
        }
        Stmt::Delete(delete)
            if delete
                .targets
                .iter()
                .any(|t| is_name(t, list) || is_item_of_all(t)) =>
        {
            Some((AllOp::Other, None))
        }
        Stmt::ImportFrom(from)
            if from
                .names
                .iter()
                .any(|alias| alias.asname.as_ref().unwrap_or(&alias.name).id.as_str() == list) =>
        {
            Some((AllOp::Other, None))
        }
        Stmt::Expr(expr) => method_change(&expr.value, list),
        _ => None,
    }
}

/// A list method called on the list `list` as a statement: `extend` and `append` with one value are
/// read; they called otherwise, and the other methods that change a list, are a change not read.
fn method_change(expr: &Expr, list: &str) -> Option<(AllOp, Option<Vec<String>>)> {
    let Expr::Call(call) = expr else {
        return None;
    };
    let Expr::Attribute(method) = &*call.func else {
        return None;
    };
    if !is_name(&method.value, list) {
        return None;
    }
    let one = match (&*call.arguments.args, &*call.arguments.keywords) {
        ([arg], []) => Some(arg),
        _ => None,
    };
    match (method.attr.id.as_str(), one) {
        ("extend", Some(arg)) => Some((AllOp::Extend, string_list(arg, list))),
        ("append", Some(Expr::StringLiteral(string))) => {
            Some((AllOp::Append, Some(vec![string.value.to_str().to_owned()])))
        }
        ("append", Some(_)) => Some((AllOp::Append, None)),
        ("extend" | "append" | "insert" | "remove" | "pop" | "clear" | "sort" | "reverse", _) => {
            Some((AllOp::Other, None))
        }
        _ => None,
    }
}

/// `__all__[…]`: an item or a slice of the list `list`, as a target.
fn is_item_of(expr: &Expr, list: &str) -> bool {
    matches!(expr, Expr::Subscript(item) if is_name(&item.value, list))
}

/// Whether what a handler's body runs raises, calls, or reads the exception it catches (`Handler`): a function's body and
/// a lambda's do not run there, where a function's defaults and decorators and a class's body do.
#[derive(Default)]
struct Effects<'a> {
    /// The name the handler gives the exception.
    caught: Option<&'a str>,
    raises: bool,
    calls: bool,
    uses: bool,
}

impl<'a> Effects<'a> {
    /// What runs where a function or a class is defined with these decorators, each of which is called with it.
    fn decorated(&mut self, decorators: &'a [Decorator]) {
        self.calls |= !decorators.is_empty();
        for decorator in decorators {
            self.visit_decorator(decorator);
        }
    }
}

impl<'a> Visitor<'a> for Effects<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(function) => {
                self.decorated(&function.decorator_list);
                let parameters = function.parameters.iter_non_variadic_params();
                for default in parameters.filter_map(|parameter| parameter.default.as_deref()) {
                    self.visit_expr(default);
                }
            }
            Stmt::ClassDef(class) => {
                self.decorated(&class.decorator_list);
                if let Some(arguments) = &class.arguments {
                    self.visit_arguments(arguments);
                }
                self.visit_body(&class.body);
            }
            Stmt::Raise(_) | Stmt::Assert(_) => {
                self.raises = true;
                visitor::walk_stmt(self, stmt);
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Lambda(_) => {}
            Expr::Call(_) => {
                self.calls = true;
                visitor::walk_expr(self, expr);
            }
            Expr::Name(name) if Some(name.id.as_str()) == self.caught => {
                self.uses |= name.ctx == ExprContext::Load;
            }
            _ => visitor::walk_expr(self, expr),
        }
    }
}

/// A handler's body, as `Handler::body` reads it.
fn body_shape(body: &[Stmt]) -> Option<BodyShape> {
    let rest: Vec<&Stmt> = body
        .iter()
        .filter(|stmt| match stmt {
            Stmt::Pass(_) => false,
            Stmt::Expr(expr) => !matches!(
                &*expr.value,
                Expr::StringLiteral(_) | Expr::EllipsisLiteral(_)
            ),
            _ => true,
        })
        .collect();
    match rest.as_slice() {
        [] => Some(BodyShape::Pass),
        [Stmt::Continue(_)] => Some(BodyShape::Continue),
        [Stmt::Break(_)] => Some(BodyShape::Break),
        [Stmt::Return(ret)] if ret.value.as_deref().is_none_or(is_constant) => {
            Some(BodyShape::ReturnConstant)
        }
        _ => None,
    }
}

/// A constant, as CPython's compiler folds one: a literal (a number, a string, bytes, `True`,
/// `False`, `None`, `...`), a number with a sign (`-1`), or a tuple of constants.
fn is_constant(expr: &Expr) -> bool {
    match expr {
        Expr::NumberLiteral(_)
        | Expr::StringLiteral(_)
        | Expr::BytesLiteral(_)
        | Expr::BooleanLiteral(_)
        | Expr::NoneLiteral(_)
        | Expr::EllipsisLiteral(_) => true,
        Expr::UnaryOp(unary) => {
            matches!(
                unary.op,
                ruff_python_ast::UnaryOp::USub | ruff_python_ast::UnaryOp::UAdd
            ) && matches!(&*unary.operand, Expr::NumberLiteral(_))
        }
        Expr::Tuple(tuple) => tuple.elts.iter().all(is_constant),
        _ => false,
    }
}

/// The names a target binds: a name, or the names of a tuple or list target, starred or not. An
/// attribute or an item is no name.
pub(crate) fn bound_names<'a>(target: &'a Expr, names: &mut Vec<&'a ruff_python_ast::ExprName>) {
    match target {
        Expr::Name(name) => names.push(name),
        Expr::Tuple(tuple) => {
            for elt in &tuple.elts {
                bound_names(elt, names);
            }
        }
        Expr::List(list) => {
            for elt in &list.elts {
                bound_names(elt, names);
            }
        }
        Expr::Starred(starred) => bound_names(&starred.value, names),
        _ => {}
    }
}

/// A name or a dotted name, loaded: a reference (`Reference`).
pub(crate) fn is_loaded_name(expr: &Expr) -> bool {
    match expr {
        Expr::Name(name) => name.ctx == ExprContext::Load,
        Expr::Attribute(attribute) => {
            attribute.ctx == ExprContext::Load && is_dotted(&attribute.value)
        }
        _ => false,
    }
}

/// `a`, or `a.b.c`: attributes down to a name. As deep as the chain, which the depth guard bounds
/// (bug 0688).
fn is_dotted(expr: &Expr) -> bool {
    match expr {
        Expr::Name(_) => true,
        Expr::Attribute(attribute) => is_dotted(&attribute.value),
        _ => false,
    }
}

fn is_name(expr: &Expr, id: &str) -> bool {
    matches!(expr, Expr::Name(name) if name.id.as_str() == id)
}

/// The texts `expr` lists, where it is a literal of them: a list or a tuple, and for `__lazy_modules__`, which
/// Python asks only whether it holds a name, a set.
fn string_list(expr: &Expr, list: &str) -> Option<Vec<String>> {
    let elts = match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        Expr::Set(set) if list == LAZY_MODULES => &set.elts,
        _ => return None,
    };
    elts.iter()
        .map(|elt| match elt {
            Expr::StringLiteral(string) => Some(string.value.to_str().to_owned()),
            _ => None,
        })
        .collect()
}

/// `if TYPE_CHECKING:` or `if <anything>.TYPE_CHECKING:`.
fn is_type_checking(test: &Expr) -> bool {
    match test {
        Expr::Name(name) => name.id.as_str() == "TYPE_CHECKING",
        Expr::Attribute(attribute) => attribute.attr.id.as_str() == "TYPE_CHECKING",
        _ => false,
    }
}

fn catches_import_error(handlers: &[ExceptHandler]) -> bool {
    fn names_import_error(expr: &Expr) -> bool {
        match expr {
            Expr::Name(name) => matches!(name.id.as_str(), "ImportError" | "ModuleNotFoundError"),
            Expr::Attribute(attribute) => matches!(
                attribute.attr.id.as_str(),
                "ImportError" | "ModuleNotFoundError"
            ),
            Expr::Tuple(tuple) => tuple.elts.iter().any(names_import_error),
            _ => false,
        }
    }
    handlers.iter().any(|handler| match handler {
        ExceptHandler::ExceptHandler(handler) => {
            handler.type_.as_deref().is_some_and(names_import_error)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{AllOp, CommentKind, DefKind, Facts, ImportKind, NameAt, ParamKind};
    use crate::{Parse, PyVersion, facts};

    fn read(source: &str) -> Facts {
        facts(source, PyVersion::Py314).unwrap()
    }

    /// What [`crate::defined::may_add`] says is worked out as the facts are read (bug 0876): of a name a module gives itself
    /// others by, or a part of it, whether it is written under `builtins` or not; never of one that only begins as such a name.
    #[test]
    fn whether_a_module_may_give_itself_names_is_read_with_its_facts() {
        for (source, may) in [
            ("exec('x = 1')\n", true),
            ("import builtins\nbuiltins.exec('x = 1')\n", true),
            ("import sys\nsys.modules.get('m')\n", true),
            ("import executor\nexecutor.run()\n", false),
            ("import sys\nsys.modules_of()\n", false),
        ] {
            assert_eq!(crate::defined::may_add(&read(source)), may, "{source}");
        }
    }

    #[test]
    fn imports_carry_their_context() {
        let facts = read(
            "from typing import TYPE_CHECKING\nif TYPE_CHECKING:\n    from .a import B\ntry:\n    import ujson as json\nexcept ImportError:\n    import json\ndef f():\n    import os\n",
        );
        let contexts: Vec<_> = facts
            .imports
            .iter()
            .map(|import| {
                (
                    import.line,
                    import.context.type_checking,
                    import.context.try_import_error,
                    import.context.function,
                )
            })
            .collect();
        assert_eq!(
            contexts,
            [
                (1, false, false, false),
                (3, true, false, false),
                (5, false, true, false),
                (7, false, true, false),
                (9, false, false, true),
            ]
        );
        let relative = &facts.imports[1];
        assert_eq!(
            (relative.kind, relative.level, relative.module.as_deref()),
            (ImportKind::From, 1, Some("a"))
        );
        assert_eq!(facts.imports[2].asname.as_deref(), Some("json"));
    }

    #[test]
    fn a_def_is_on_its_keywords_line_and_its_text_is_as_written() {
        let facts = read(
            "@dec(1)\n@other\nasync def g(a: 'X', /, *b: int, c: list[ int ]=3, **d) -> None: ...\n",
        );
        let def = &facts.defs[0];
        assert_eq!(def.line, 3);
        assert_eq!(def.decorators, ["dec(1)", "other"]);
        let DefKind::Function {
            params,
            returns,
            is_async,
        } = &def.kind
        else {
            panic!("not a function: {def:?}")
        };
        assert!(is_async);
        assert_eq!(returns.as_deref(), Some("None"));
        let params: Vec<_> = params
            .iter()
            .map(|param| {
                (
                    param.name.as_str(),
                    param.kind,
                    param.annotation.as_deref(),
                    param.has_default,
                )
            })
            .collect();
        assert_eq!(
            params,
            [
                ("a", ParamKind::PositionalOnly, Some("'X'"), false),
                ("b", ParamKind::VarArgs, Some("int"), false),
                ("c", ParamKind::KeywordOnly, Some("list[ int ]"), true),
                ("d", ParamKind::VarKeywords, None, false),
            ]
        );
    }

    #[test]
    fn qualnames_follow_classes_and_functions_as_cpython_names_them() {
        let facts = read(
            "class A(Base, metaclass=M):\n    def m(self):\n        def g(): pass\n    class B: pass\n",
        );
        let defs: Vec<_> = facts
            .defs
            .iter()
            .map(|def| (def.qualname.as_str(), def.in_class))
            .collect();
        assert_eq!(
            defs,
            [
                ("A", false),
                ("A.m", true),
                ("A.m.<locals>.g", false),
                ("A.B", true),
            ]
        );
        assert_eq!(
            facts.defs[0].kind,
            DefKind::Class {
                bases: vec!["Base".to_owned(), "metaclass=M".to_owned()],
                base_names: vec![Some(NameAt {
                    line: 1,
                    col: 8,
                    parts: vec!["Base".to_owned()],
                })],
            }
        );
    }

    #[test]
    fn calls_are_placed_by_line_and_byte_column() {
        let facts = read("s = 'é'; print(a.b(1))\n");
        let calls: Vec<_> = facts
            .calls
            .iter()
            .map(|call| (call.line, call.col, call.callee.as_str()))
            .collect();
        assert_eq!(calls, [(1, 10, "print"), (1, 16, "a.b")]);
    }

    #[test]
    fn all_changes_keep_literal_names_and_decline_computed_ones() {
        let facts = read(
            "__all__ = ['a', 'b']\n__all__ += ('c',)\n__all__.extend(['d'])\n__all__.append('e')\n__all__ = names()\n__all__.remove('a')\ndef f():\n    __all__ = ['x']\n",
        );
        let changes: Vec<_> = facts
            .all
            .iter()
            .map(|change| (change.line, change.op, change.names.clone()))
            .collect();
        let names = |names: &[&str]| Some(names.iter().map(|&name| name.to_owned()).collect());
        assert_eq!(
            changes,
            [
                (1, AllOp::Assign, names(&["a", "b"])),
                (2, AllOp::AugAdd, names(&["c"])),
                (3, AllOp::Extend, names(&["d"])),
                (4, AllOp::Append, names(&["e"])),
                (5, AllOp::Assign, None),
                (6, AllOp::Other, None),
            ]
        );
    }

    #[test]
    fn comments_a_rule_reads_are_kept_and_others_are_not() {
        let facts =
            read("x = 1  # type: ignore[attr-defined]\n# eess-exclude rule-x: why\n# plain\n");
        let comments: Vec<_> = facts
            .comments
            .iter()
            .map(|comment| (comment.line, comment.kind))
            .collect();
        assert_eq!(
            comments,
            [(1, CommentKind::TypeIgnore), (2, CommentKind::EessExclude)]
        );
    }

    #[test]
    fn a_source_that_does_not_parse_has_no_facts_but_parses_answer() {
        assert!(matches!(
            facts("x = = 1\n", PyVersion::Py314),
            Err(Parse::SyntaxError { .. })
        ));
    }
}
