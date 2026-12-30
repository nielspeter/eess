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
    ParameterWithDefault, Parameters, Stmt, StmtClassDef, StmtFunctionDef, StmtIf, StmtImport,
    StmtImportFrom, StmtTry, StmtTypeAlias, TypeParam, TypeParams,
};
use ruff_python_parser::Parsed;
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextRange, TextSize};
use serde::Serialize;

use crate::arguments::ArgumentAt;

/// `import a.b as c`, or `from .x import y as z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportKind {
    Import,
    From,
}

/// Where an import sits; each flag on its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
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
        /// Each base's name, where its reference is, that of `Repository[Order]` being `Repository`; `None` for one that is no
        /// dotted name.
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
    /// What it imports where it is `__import__`, as far as it writes that ([`ByName`]); none where the name is not written out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub as_import: Option<ByName>,
    /// The same where it is `importlib.import_module`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub as_import_module: Option<ByName>,
    /// Whether it is a decorator that is a name alone (`@lru_cache`), at that name: Python calls it with what it decorates.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub decorator: bool,
    /// What it is given, by where that is written ([`Call::arguments`], [`Facts::recorded`]): none for a decorator that is a name alone.
    #[serde(skip)]
    pub given: Box<[ArgumentAt]>,
    #[serde(flatten)]
    pub resolved: Resolution,
}

/// What a call that imports a module by its name imports, where the name is a text written out: the module, where the call writes
/// all that Python reads it from; the module and the names of a `fromlist` that is a list or a tuple of texts, which Python takes of it
/// as `from module import name` does, a module of it among them; or that it does not write it (a relative name whose package is not a
/// text, a `level` that is not `0`, a `fromlist` that is not such a list, a `*` among what it is given). A name that is computed is none
/// of this: the source does not say it (ADR-026 clause 7). Where `__import__` is given a name with no dot and a `fromlist` that is
/// no such list, what it takes of the module is not written and the module that it returns is: that one, whatever the list holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ByName {
    Module(String),
    From(String, Vec<String>),
    /// The module, with what is taken of it not written.
    Of(String),
    Unwritten,
}

impl Serialize for ByName {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        match self {
            ByName::Module(name) => serializer.serialize_str(name),
            ByName::From(module, names) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("module", module)?;
                map.serialize_entry("names", names)?;
                map.end()
            }
            ByName::Of(module) => {
                let mut map = serializer.serialize_map(Some(2))?;
                map.serialize_entry("module", module)?;
                map.serialize_entry("names", &None::<Vec<String>>)?;
                map.end()
            }
            ByName::Unwritten => serializer.serialize_bool(false),
        }
    }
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
/// (`__all__`, `__lazy_modules__`, `pytest_plugins`).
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

/// A change of `__all__`, of `__lazy_modules__` or of `pytest_plugins`, outside any function or class. `names` is `None` when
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

/// A name of a module that assignments give what a call that may import a module by name gives, and nothing else that no
/// name says ([`Resolution::held`]), in the module's own code or in a function that declares it global.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Held {
    pub name: String,
    /// The call, by its index in the module's calls.
    pub call: usize,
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
    /// The changes of `pytest_plugins`: the modules that pytest imports once it has imported this one (bug 0775).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pytest_plugins: Vec<AllChange>,
    /// The module's own names that an assignment gives another name's value (`getenv = os.getenv`).
    pub aliases: Vec<Alias>,
    /// The module's own names that are given what a call that may import a module by name gives (`k = importlib.import_module("m")`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<Held>,
    /// The module's own names that an import gives it.
    pub imported: Vec<ImportedName>,
    /// The module's own names that an assignment gives a value that no one name says ([`Resolution::value`]).
    pub values: Vec<String>,
    pub comments: Vec<Comment>,
    /// The module's scope, and the scopes in it (task 17).
    pub scopes: crate::scopes::Scope,
    /// The module's own statements, as the reading of what it binds on its ways reads them ([`crate::body`], bug 0896): no
    /// recorded fact, and kept so that no name asked of the module parses its text again.
    #[serde(skip)]
    pub(crate) body: crate::body::Body,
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
            pytest_plugins: Vec::new(),
            aliases: Vec::new(),
            held: Vec::new(),
            comments: Vec::new(),
            scopes,
            body: Vec::new().into(),
        },
        type_checking: 0,
        try_import_error: 0,
        function: 0,
        tries: 0,
        block: Default::default(),
        scopes: Vec::new(),
        import_index: BTreeMap::new(),
        def_index: BTreeMap::new(),
        reference_at: BTreeMap::new(),
        call_at: BTreeMap::new(),
    };
    collector.visit_body(&parsed.syntax().body);
    collector.facts.body = crate::body::of(&parsed.syntax().body, &collector.index);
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
    // Of two references that start at one place (`__import__("os").system` and its `__import__`), the one around: the first.
    let reference_at = |at: &TextSize| {
        let place = collector.reference_at.get(at)?;
        let index = places.partition_point(|reference| reference < place);
        (places.get(index) == Some(place)).then_some(index)
    };
    collector.facts.aliases = collector.aliases(reference_at);
    let called = collector.called();
    let call_at = |at: &TextSize| call_index(&collector.call_at, &called, at);
    let held = collector.held(call_at);
    collector.facts.imported = collector.imported_names();
    let index = &collector.import_index;
    let defined = &collector.def_index;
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
        by_index(resolution, index, defined);
        let aliases = resolution.alias_at.iter();
        resolution.aliases = aliases.filter_map(reference_at).collect();
        resolution.aliases.sort_unstable();
        let within = |at: &TextSize| Some(last_call_index(&called, call_at(at)?));
        resolution.held = match resolution.held_within {
            true => resolution.held_at.iter().filter_map(within).collect(),
            false => resolution.held_at.iter().filter_map(call_at).collect(),
        };
        resolution.held.sort_unstable();
    }
    collector.facts.held = held;
    // A `try`'s handlers are met before a `try` in its body.
    collector
        .facts
        .handlers
        .sort_by_key(|handler| (handler.line, handler.col));
    collector.facts.shrunk()
}

/// Gives a resolution its imports and its own definitions by their indices, each from where its statement is.
fn by_index(
    resolution: &mut Resolution,
    imports: &BTreeMap<TextSize, usize>,
    defs: &BTreeMap<TextSize, usize>,
) {
    let of = |all: &BTreeMap<TextSize, usize>, at: &[TextSize]| {
        let mut found: Vec<usize> = at.iter().filter_map(|at| all.get(at).copied()).collect();
        found.sort_unstable();
        found
    };
    resolution.imports = of(imports, &resolution.import_at);
    if let Some(own) = &mut resolution.own {
        own.defs = of(defs, &own.def_at);
    }
}

impl Facts {
    /// These facts, with what their lists were given beyond what they hold given back: a list grows by doubling as it is read, and the facts of
    /// a text are held for as long as its read is.
    fn shrunk(mut self) -> Self {
        self.imports.shrink_to_fit();
        self.defs.shrink_to_fit();
        self.type_aliases.shrink_to_fit();
        self.variables.shrink_to_fit();
        self.calls.shrink_to_fit();
        self.references.shrink_to_fit();
        self.handlers.shrink_to_fit();
        self.all.shrink_to_fit();
        self.lazy_modules.shrink_to_fit();
        self.pytest_plugins.shrink_to_fit();
        self.aliases.shrink_to_fit();
        self.held.shrink_to_fit();
        self.imported.shrink_to_fit();
        // `values` is collected whole, so it holds nothing spare.
        self.comments.shrink_to_fit();
        self
    }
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
    /// Each class and function by where its statement starts.
    def_index: BTreeMap<TextSize, usize>,
    /// Each reference's line and column, by where it is written.
    reference_at: BTreeMap<TextSize, (usize, usize)>,
    /// Each call's line and column, by where it is written.
    call_at: BTreeMap<TextSize, (usize, usize)>,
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

/// The index of the call written at `at` among `called`, each by its line and column as `places` has them: of two that start
/// at one place (`f()()`), the one around, which is the first.
fn call_index(
    places: &BTreeMap<TextSize, (usize, usize)>,
    called: &[(usize, usize)],
    at: &TextSize,
) -> Option<usize> {
    let place = places.get(at)?;
    let index = called.partition_point(|call| call < place);
    (called.get(index) == Some(place)).then_some(index)
}

/// The same, of the calls that start at one place the one within, which is the last: the call that something is taken of
/// in its own expression (`__import__("os")` in `__import__("os").system("ls")`). The call that Python makes of a decorator
/// written as a name alone is around the call it is taken of, and so recorded before it (`Collector::called_as_a_decorator`).
fn last_call_index(called: &[(usize, usize)], first: usize) -> usize {
    let place = called.get(first);
    let same = called.get(first..).unwrap_or_default().iter();
    first
        + same
            .take_while(|call| Some(*call) == place)
            .count()
            .saturating_sub(1)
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

    /// Where each call is, in the order of the calls.
    fn called(&self) -> Vec<(usize, usize)> {
        let calls = self.facts.calls.iter();
        calls.map(|call| (call.line, call.col)).collect()
    }

    /// The module's own names that are given what a call that may import a module by name gives; `call_at`: the index of the
    /// call that starts there.
    fn held(&self, call_at: impl Fn(&TextSize) -> Option<usize>) -> Vec<Held> {
        let held = self.bindings.module_held().filter_map(|(name, at)| {
            let name = name.to_owned();
            let call = call_at(&at)?;
            Some(Held { name, call })
        });
        let mut held: Vec<Held> = held.collect();
        held.sort_by(|a, b| (&a.name, a.call).cmp(&(&b.name, b.call)));
        held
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

    /// The dotted name that `expr` is, where it is written. What is taken of a call is none here: of a decorator and of what
    /// a handler catches a rule says that it is no name, a cause; a class's base and what makes a variable are read as any
    /// expression is, so the class is no enumeration and the variable no declaration of a type (a finding, bug 1059).
    fn name_at(&self, expr: &Expr) -> Option<NameAt> {
        let dotted = taken_of_a_call(expr).is_none();
        dotted_parts(expr).filter(|_| dotted).map(|parts| NameAt {
            line: self.line(expr.start()),
            col: self.col(expr.start()),
            parts,
        })
    }

    /// The name of `base`, a base of a class: the class that is given type arguments, for one with a subscript.
    fn base_name(&self, base: &Expr) -> Option<NameAt> {
        match base {
            Expr::Subscript(subscript) => self.base_name(&subscript.value),
            base => self.name_at(base),
        }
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
        if let Some((op, names)) = list_change(stmt, PYTEST_PLUGINS) {
            let change = AllChange { line, op, names };
            self.facts.pytest_plugins.push(change);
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
        self.def_index.insert(function.start(), at);
        for decorator in &function.decorator_list {
            // Before what the decorator holds: of the calls that start at one place, the call that Python makes of it is the
            // one around, which is the first (`@__import__("functools").cache`).
            self.called_as_a_decorator(&decorator.expression);
            self.visit_decorator(decorator);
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
        let base_names = positional.map(|base| self.base_name(base)).collect();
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
        self.def_index.insert(class.start(), at);
        for decorator in &class.decorator_list {
            // Before what the decorator holds: of the calls that start at one place, the call that Python makes of it is the
            // one around, which is the first (`@__import__("functools").cache`).
            self.called_as_a_decorator(&decorator.expression);
            self.visit_decorator(decorator);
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
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            let start = call.start();
            self.call_at
                .insert(start, (self.line(start), self.col(start)));
            let parts = dotted_parts(&call.func);
            let mut resolved = self.resolved(&call.func, parts.as_deref());
            resolved.scope = self.call_scope(start);
            let call = Call {
                line: self.line(start),
                col: self.col(start),
                callee: self.text(call.func.range()),
                parts,
                text: lone_text(call),
                as_import: by_name(call, &["name", "globals", "locals", "fromlist", "level"]),
                as_import_module: by_name(call, &["name", "package"]),
                decorator: false,
                given: crate::arguments::of(call),
                resolved,
            };
            self.facts.calls.push(call);
        }
        if is_loaded_name(expr) {
            self.reference(expr);
            // A dotted name holds nothing else to read; but what is taken of a call holds the call.
            if let Some(call) = the_call_under(expr) {
                self.visit_expr(call);
            }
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

    /// What `expr`, of the names `parts`, resolves to: a dotted name by its first name, and what is taken of a call by
    /// the call, as a name of its own that is given what the call returns and nothing else (bug 1012). No scope binds
    /// such a name, so it is read as a function's own is: no `*` import gives it, and it is no name of the module.
    fn resolved(&self, expr: &Expr, parts: Option<&[String]>) -> Resolution {
        let Some(call) = taken_of_a_call(expr) else {
            return self.resolution(first_name_start(expr), parts);
        };
        let callee = dotted_parts(&call.func);
        let callee = self.resolution(first_name_start(&call.func), callee.as_deref());
        Resolution {
            scope: callee.scope,
            lookup: Some("fast"),
            bound: Some("local"),
            binder: Binder::Local,
            in_a_function: true,
            opaque: true,
            value: true,
            held_alone: true,
            held_at: vec![call.start()],
            held_within: true,
            ..self.resolution(call.start(), None)
        }
    }

    /// The call that Python makes of a decorator which is a name alone; one that is a call gives what it calls no name.
    fn called_as_a_decorator(&mut self, expr: &Expr) {
        let Some(parts) = dotted_parts(expr) else {
            return;
        };
        let resolved = self.resolved(expr, Some(&parts));
        let call = Call {
            line: self.line(expr.start()),
            col: self.col(expr.start()),
            callee: self.text(expr.range()),
            parts: Some(parts),
            text: None,
            as_import: None,
            as_import_module: None,
            decorator: true,
            given: Box::default(),
            resolved,
        };
        self.facts.calls.push(call);
    }

    /// `expr`, a dotted name, as a name the module reads.
    fn reference(&mut self, expr: &Expr) {
        let start = expr.start();
        let parts = dotted_parts(expr).unwrap_or_default();
        let resolved = self.resolved(expr, Some(&parts));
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
            let mut parts = match &*attribute.value {
                // What is taken of a call of a dotted name is a name of what the call returns (bug 1012).
                Expr::Call(call) if is_dotted(&call.func) => vec![returned_by(call)],
                value => dotted_parts(value)?,
            };
            parts.push(attribute.attr.id.to_string());
            Some(parts)
        }
        _ => None,
    }
}

/// The name that stands for what a call of a dotted name returns, where something is taken of it in the call's own
/// expression: the callee's last name and `()`, as `__import__()` in `__import__("os").system`. It is no name of the source,
/// so no scope binds it: what it is given is the call ([`Resolution::held`]).
fn returned_by(call: &ExprCall) -> String {
    let last = match &*call.func {
        Expr::Name(name) => name.id.as_str(),
        Expr::Attribute(attribute) => attribute.attr.id.as_str(),
        _ => "",
    };
    format!("{last}()")
}

/// The call of a dotted name that `expr` takes something of, in the call's own expression: `__import__("os")` in
/// `__import__("os").system`, and in `__import__("os").path.join`.
pub(crate) fn taken_of_a_call(expr: &Expr) -> Option<&ExprCall> {
    match the_call_under(expr)? {
        Expr::Call(call) => Some(call),
        _ => None,
    }
}

/// That call, as the expression it is.
fn the_call_under(expr: &Expr) -> Option<&Expr> {
    let Expr::Attribute(attribute) = expr else {
        return None;
    };
    match &*attribute.value {
        Expr::Call(call) if is_dotted(&call.func) => Some(&attribute.value),
        value => the_call_under(value),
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

/// What `call` imports by the name it is given, read as a call of a function whose parameters are `parameters`: `__import__`'s
/// (`name`, `globals`, `locals`, `fromlist`, `level`) or `importlib.import_module`'s (`name`, `package`). None where the name is no
/// text written out, or is no module's name.
fn by_name(call: &ExprCall, parameters: &[&str]) -> Option<ByName> {
    let (args, keywords) = (&*call.arguments.args, &*call.arguments.keywords);
    let named = |name: &str| {
        let mut given = keywords.iter();
        given.find(|keyword| keyword.arg.as_ref().is_some_and(|arg| arg.as_str() == name))
    };
    let given = |at: usize| {
        let by_name = parameters.get(at).and_then(|name| named(name));
        args.get(at).or(by_name.map(|keyword| &keyword.value))
    };
    let name = text_of(given(0)?)?;
    let spread = args.iter().any(Expr::is_starred_expr) || keywords.iter().any(|k| k.arg.is_none());
    let known = keywords.iter().all(|keyword| {
        let at = parameters.iter().position(|name| {
            let arg = keyword.arg.as_ref();
            arg.is_some_and(|arg| arg.as_str() == *name)
        });
        // One given by its place too is given twice, which Python refuses.
        at.is_some_and(|at| at >= args.len())
    });
    let written = !spread && known && args.len() <= parameters.len();
    let level = name.len() - name.trim_start_matches('.').len();
    let of = |written: bool, name: String| match written {
        true => ByName::Module(name),
        false => ByName::Unwritten,
    };
    if parameters.len() > 2 {
        // `__import__`: a `level` moves the name under the package of the caller, whatever the name is; a name with dots before it is no
        // module's; and a `fromlist` names what is taken of the module, a module of it among it.
        if !given(4).is_none_or(is_zero) {
            return Some(ByName::Unwritten);
        }
        if !crate::resolve::is_dotted(&name) {
            return None;
        }
        return Some(match given(3).map(listed) {
            _ if !written => ByName::Unwritten,
            None => ByName::Module(name),
            Some(Some(names)) if names.is_empty() => ByName::Module(name),
            Some(Some(names)) => ByName::From(name, names),
            // A name with no dot is the module that the call returns, whatever the list holds.
            Some(None) if !name.contains('.') => ByName::Of(name),
            Some(None) => ByName::Unwritten,
        });
    }
    if level == 0 {
        return crate::resolve::is_dotted(&name).then(|| of(written, name));
    }
    // A relative name is read from the package, as `importlib.util.resolve_name` reads it.
    let rest = name.get(level..).unwrap_or_default();
    if !rest.is_empty() && !crate::resolve::is_dotted(rest) {
        return None;
    }
    let package = given(1).and_then(text_of).filter(|_| written);
    let base = package.as_deref().and_then(|package| {
        let parts: Vec<&str> = package.rsplitn(level, '.').collect();
        let base = parts.last().filter(|base| crate::resolve::is_dotted(base));
        base.copied().filter(|_| parts.len() == level)
    });
    Some(match base {
        Some(base) if rest.is_empty() => ByName::Module(base.to_owned()),
        Some(base) => ByName::Module(format!("{base}.{rest}")),
        None => ByName::Unwritten,
    })
}

/// The names a `fromlist` holds, where it is a list or a tuple of texts that are names, or `None` written out: none where it is
/// anything else, which may hold any name.
fn listed(expr: &Expr) -> Option<Vec<String>> {
    let items = match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        Expr::NoneLiteral(_) => return Some(Vec::new()),
        _ => return None,
    };
    let names = items.iter().map(|item| {
        let name = text_of(item)?;
        crate::resolve::is_dotted(&name)
            .then_some(name)
            .filter(|name| !name.contains('.'))
    });
    names.collect()
}

/// Whether `expr` is the number `0`, written out.
fn is_zero(expr: &Expr) -> bool {
    match expr {
        Expr::NumberLiteral(number) => {
            matches!(&number.value, ruff_python_ast::Number::Int(int) if int.as_u64() == Some(0))
        }
        _ => false,
    }
}

/// The list of the modules Python 3.15 imports lazily (PEP 810).
const LAZY_MODULES: &str = "__lazy_modules__";

/// The modules that a conftest, a test module or another plugin tells pytest to import.
pub(crate) const PYTEST_PLUGINS: &str = "pytest_plugins";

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
            let dotted = is_dotted(&attribute.value) || taken_of_a_call(expr).is_some();
            attribute.ctx == ExprContext::Load && dotted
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

/// The texts `expr` lists, where it is a literal of them: a list or a tuple, for `__lazy_modules__`, which
/// Python asks only whether it holds a name, a set, and for `pytest_plugins` one text, which pytest parts at its commas.
fn string_list(expr: &Expr, list: &str) -> Option<Vec<String>> {
    let elts = match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        Expr::Set(set) if list == LAZY_MODULES => &set.elts,
        Expr::StringLiteral(text) if list == PYTEST_PLUGINS => {
            let each = text.value.to_str().split(',');
            return Some(each.map(str::to_owned).collect());
        }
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

    /// The facts of a text hold no more than their records: a list that grew by doubling as the text was read gives back
    /// what it was given beyond them, for the facts are held as long as their read is (plan 1070). Each of the fourteen
    /// lists holds records here, so one that is not shrunk is told.
    #[test]
    fn the_lists_of_a_texts_facts_hold_no_more_than_their_records() {
        let lines = |at: usize| {
            format!(
                "import m{at}\nx{at}: int = f{at}(m{at}.a)  # type: ignore\ndef d{at}(): pass\ntype T{at} = int\n\
                 try:\n    pass\nexcept E{at}:\n    pass\n__all__ += ['x{at}']\n__lazy_modules__ += ['m{at}']\npytest_plugins += ['m{at}']\n\
                 g{at} = m{at}.a\nimport importlib\nk{at} = importlib.import_module('m{at}')\nv{at} = 1 + {at}\n"
            )
        };
        let source: String = (0..37).map(lines).collect();
        let facts = read(&source);
        let spare = |name: &str, held: usize, given: usize| {
            assert!(held >= 37, "{name} holds {held} records");
            (name.to_owned(), given - held)
        };
        let lists = [
            spare("imports", facts.imports.len(), facts.imports.capacity()),
            spare("defs", facts.defs.len(), facts.defs.capacity()),
            spare(
                "type_aliases",
                facts.type_aliases.len(),
                facts.type_aliases.capacity(),
            ),
            spare(
                "variables",
                facts.variables.len(),
                facts.variables.capacity(),
            ),
            spare("calls", facts.calls.len(), facts.calls.capacity()),
            spare(
                "references",
                facts.references.len(),
                facts.references.capacity(),
            ),
            spare("handlers", facts.handlers.len(), facts.handlers.capacity()),
            spare("all", facts.all.len(), facts.all.capacity()),
            spare(
                "lazy_modules",
                facts.lazy_modules.len(),
                facts.lazy_modules.capacity(),
            ),
            spare(
                "pytest_plugins",
                facts.pytest_plugins.len(),
                facts.pytest_plugins.capacity(),
            ),
            spare("aliases", facts.aliases.len(), facts.aliases.capacity()),
            spare("held", facts.held.len(), facts.held.capacity()),
            spare("imported", facts.imported.len(), facts.imported.capacity()),
            spare("values", facts.values.len(), facts.values.capacity()),
            spare("comments", facts.comments.len(), facts.comments.capacity()),
        ];
        let spared: Vec<_> = lists.iter().filter(|(_, spare)| *spare > 0).collect();
        assert!(
            spared.is_empty(),
            "lists given more than they hold: {spared:?}"
        );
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
