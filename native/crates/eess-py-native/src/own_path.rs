//! What a package's `__init__` does with its own `__path__`, which is where Python looks for its submodules: read
//! from the parse, never from the text of its lines.
//!
//! Every use of the path that is one of the forms below is marked where it stands, as only reading it or as only
//! adding folders after the package's own. **Any use that is not marked replaces the path**, and so does a source
//! that does not parse: a form nobody thought of makes a module not known, and never found wrongly.
use std::collections::{BTreeMap, BTreeSet};

use ruff_python_ast::token::{Token, TokenKind};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{
    CmpOp, Expr, ExprAttribute, ExprCall, ExprContext, InterpolatedStringElement, Operator, Stmt,
    StmtAssign, StmtFunctionDef,
};
use ruff_python_parser::parse_expression;
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextRange, TextSize};

use crate::PyVersion;
use crate::facts::{Facts, dotted_parts, first_name_start, is_loaded_name};

/// What a package does with its own `__path__`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PathUse {
    /// Nothing, or only reads it (`pkgutil.iter_modules(__path__)`).
    Reads,
    /// Adds folders after its own, so that a module its folder holds is still the one found
    /// (`__path__ = extend_path(__path__, __name__)`, `__path__.append(…)`).
    Adds,
    /// Anything else: another folder's module may be found before its own.
    Replaces,
}

/// How one source uses its own path.
#[derive(Debug, Clone)]
pub(crate) struct OwnPath {
    /// What the uses of the path by its name do.
    pub how: PathUse,
    /// Whether something in it may change the path without naming it: `exec`, the module's names as a whole
    /// (`globals().update(…)`), the module itself (`sys.modules[__name__]`).
    pub unseen: bool,
    /// The modules it takes `*` from, each by its dots and its name: one of them may give a `__path__`.
    pub stars: Vec<(u32, Option<String>)>,
}

impl OwnPath {
    /// A source that cannot be read, or does not parse.
    pub(crate) fn not_read() -> OwnPath {
        OwnPath {
            how: PathUse::Replaces,
            unseen: true,
            stars: Vec::new(),
        }
    }
}

/// The path by its name, and the same list as the module's own spec holds it (`__spec__`).
const PATH: &str = "__path__";
const SAME: &str = "submodule_search_locations";
const DECLARE: &str = "declare_namespace";
/// The functions that give a module's names as a whole.
const NAMESPACES: [&str; 3] = ["globals", "locals", "vars"];

/// How `source`, a package's `__init__`, uses its own path.
pub(crate) fn read(source: &str, version: PyVersion) -> OwnPath {
    let Ok((parsed, scopes)) = crate::compiled(source, version) else {
        return OwnPath::not_read();
    };
    let facts = crate::facts::read(source, &parsed, scopes);
    let body = &parsed.syntax().body;
    let mut walk = Walk {
        names: Names::of(source, &facts),
        known: BTreeSet::new(),
        said: BTreeSet::new(),
        inner: BTreeSet::new(),
        plain: BTreeSet::new(),
        functions: Vec::new(),
        top: body
            .iter()
            .filter(|stmt| stmt.is_function_def_stmt())
            .map(Ranged::start)
            .collect(),
        read: OwnPath {
            how: PathUse::Reads,
            unseen: false,
            stars: Vec::new(),
        },
    };
    walk.visit_body(body);
    // A name the walk met is judged by now; one it did not (an import's, a parameter, a pattern) is not known to be
    // harmless.
    let met = |token: &Token| walk.known.contains(&token.start());
    let names = parsed.tokens().iter();
    let unmet = names
        .filter(|token| token.kind() == TokenKind::Identifier && !met(token))
        .any(|token| {
            let text = source.get(token.range().start().to_usize()..token.range().end().to_usize());
            text.is_some_and(is_the_path)
        });
    if unmet {
        walk.read.how = PathUse::Replaces;
    }
    walk.read
}

/// Whether an identifier, as it is written, is `__path__`: Python reads letters of other kinds as their plain ones
/// (NFKC), and so does the parser.
fn is_the_path(text: &str) -> bool {
    if text.is_ascii() {
        return text == PATH;
    }
    let parsed = parse_expression(text);
    parsed.is_ok_and(|parsed| matches!(parsed.expr(), Expr::Name(name) if name.id == PATH))
}

/// A dotted name where it stands: its line, its column and its names.
type Spelled = (usize, usize, Vec<String>);

/// What a dotted name names, and whether that is known; one that is not is as it is written.
type Origin = (Option<String>, bool);

/// What each dotted name a module reads names, as the scopes resolve it.
struct Names<'a> {
    source: &'a str,
    index: LineIndex,
    read: BTreeMap<Spelled, Origin>,
}

impl<'a> Names<'a> {
    fn of(source: &'a str, facts: &Facts) -> Names<'a> {
        let read = facts.references.iter().map(|read| {
            let known = read.resolved.declined.is_none();
            let name = if known {
                read.resolved.qualified.clone()
            } else {
                Some(read.parts.join("."))
            };
            ((read.line, read.col, read.parts.clone()), (name, known))
        });
        Names {
            source,
            index: LineIndex::from_source_text(source),
            read: read.collect(),
        }
    }

    /// What `expr`, a dotted name, names, and whether that is known; where it is not, it is as it is written.
    fn origin(&self, expr: &Expr) -> (String, bool) {
        let Some(parts) = dotted_parts(expr) else {
            return (String::new(), true);
        };
        let start = first_name_start(expr);
        let line = self.index.line_index(start);
        let col = (start - self.index.line_start(line, self.source)).to_usize();
        let spelled = parts.join(".");
        let read = self.read.get(&(line.get(), col, parts));
        let (name, known) = read.cloned().unwrap_or((Some(spelled), false));
        let name = name.unwrap_or_default();
        (
            name.strip_prefix("builtins.").unwrap_or(&name).to_owned(),
            known,
        )
    }

    fn is(&self, expr: &Expr, names: &[&str]) -> bool {
        let (name, known) = self.origin(expr);
        known && names.contains(&name.as_str())
    }

    /// Whether `call` is of one of the functions `names`, by what its name is, or of one taken straight from
    /// `__import__('its module')`.
    fn is_call_of(&self, call: &ExprCall, names: &[&str]) -> bool {
        if self.is(&call.func, names) {
            return true;
        }
        let Expr::Attribute(ExprAttribute { value, attr, .. }) = &*call.func else {
            return false;
        };
        let Expr::Call(taken) = &**value else {
            return false;
        };
        match (
            &*taken.arguments.args,
            self.is(&taken.func, &["__import__"]),
        ) {
            ([Expr::StringLiteral(module)], true) => {
                names.contains(&format!("{}.{attr}", module.value.to_str()).as_str())
            }
            _ => false,
        }
    }
}

/// Whether `expr` is the name `name`.
fn is_name(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Name(expr) if expr.id == name)
}

/// Whether `expr` is a module's own spec: `__spec__`, or an attribute of that name.
fn is_spec(expr: &Expr) -> bool {
    match expr {
        Expr::Name(name) => name.id == "__spec__",
        Expr::Attribute(attribute) => attribute.attr.id == "__spec__",
        _ => false,
    }
}

/// Where the path is named, if `expr` is it: this package's by its name, or any module's by an attribute.
fn path_at(expr: &Expr) -> Option<TextSize> {
    match expr {
        Expr::Name(name) if name.id == PATH => Some(name.start()),
        Expr::Attribute(attribute) if attribute.attr.id == PATH => Some(attribute.attr.start()),
        _ => None,
    }
}

struct Walk<'a> {
    names: Names<'a>,
    /// Where the path is named in a way that is known, and where a text that holds its name does nothing.
    known: BTreeSet<TextSize>,
    /// The readings of the module's names, or of `sys.modules`, that say by a text which name they are for, or
    /// only ask whether it is there.
    said: BTreeSet<(TextSize, TextSize)>,
    /// The expressions an attribute is taken of: a dotted name is asked of whole.
    inner: BTreeSet<(TextSize, TextSize)>,
    /// The items of `sys.modules` an attribute that is the module's own to give is read of.
    plain: BTreeSet<(TextSize, TextSize)>,
    /// The functions around what is visited, innermost last; `None`: a lambda.
    functions: Vec<Option<&'a StmtFunctionDef>>,
    /// The functions the module's own body defines.
    top: BTreeSet<TextSize>,
    read: OwnPath,
}

fn of(expr: &impl Ranged) -> (TextSize, TextSize) {
    let range: TextRange = expr.range();
    (range.start(), range.end())
}

impl<'a> Walk<'a> {
    fn reads(&mut self, expr: &Expr) {
        self.known.extend(path_at(expr));
    }

    fn adds(&mut self, at: TextSize) {
        self.known.insert(at);
        self.read.how = self.read.how.max(PathUse::Adds);
    }

    /// `__path__ = extend_path(__path__, __name__)`, and nothing else on either side.
    fn extends(&mut self, assign: &StmtAssign) {
        let ([target], Expr::Call(call)) = (&*assign.targets, &*assign.value) else {
            return;
        };
        let arguments = &call.arguments;
        let [path, name] = &*arguments.args else {
            return;
        };
        if is_name(target, PATH)
            && is_name(path, PATH)
            && is_name(name, "__name__")
            && arguments.keywords.is_empty()
            && self.names.is_call_of(call, &["pkgutil.extend_path"])
        {
            self.adds(target.start());
            self.adds(path.start());
        }
    }

    fn call(&mut self, call: &'a ExprCall) {
        let arguments = &call.arguments;
        let first = arguments.args.first();
        if self
            .names
            .is_call_of(call, &["pkgutil.iter_modules", "pkgutil.walk_packages"])
        {
            let by_name = arguments.keywords.iter().filter(|keyword| {
                let name = keyword.arg.as_ref();
                name.is_some_and(|name| name.id == "path")
            });
            for path in first
                .into_iter()
                .chain(by_name.map(|keyword| &keyword.value))
            {
                self.reads(path);
            }
        }
        if let Expr::Attribute(method) = &*call.func {
            let adds = matches!(method.attr.as_str(), "append" | "extend");
            if adds && is_name(&method.value, PATH) {
                self.adds(method.value.start());
            }
            // `globals().get('x')`
            if method.attr.id == "get" && first.is_some_and(Expr::is_string_literal_expr) {
                self.said.insert(of(&*method.value));
            }
        }
        let is_own_name = matches!(&*arguments.args, [name] if is_name(name, "__name__"));
        if is_own_name
            && arguments.keywords.is_empty()
            && self
                .names
                .is_call_of(call, &["pkg_resources.declare_namespace"])
        {
            self.adds(match &*call.func {
                Expr::Attribute(function) => function.attr.start(),
                function => function.start(),
            });
        }
        let (name, _) = self.names.origin(&call.func);
        if first.is_some_and(|name| is_name(name, "__name__"))
            && !self.in_getattr()
            && self.names.is(
                &call.func,
                &[
                    "importlib.import_module",
                    "importlib.util.find_spec",
                    "__import__",
                ],
            )
        {
            self.read.unseen = true;
        }
        if name == "sys.modules.get" && first.is_some_and(Expr::is_string_literal_expr) {
            self.said.insert(of(&*call.func));
        }
        if let Some(namespace) = self.namespace(&call.func) {
            // With an argument `vars` is another object's, and in a function its own names are.
            let others =
                namespace != "globals" && (!arguments.is_empty() || !self.functions.is_empty());
            if others || self.said.contains(&of(call)) {
                self.said.insert(of(&*call.func));
            }
        }
    }

    /// Which of the functions that give a module's names `expr` is, or may be.
    fn namespace(&self, expr: &Expr) -> Option<&'static str> {
        let (name, known) = self.names.origin(expr);
        let name = if known {
            name.as_str()
        } else {
            crate::names::last_part(&name)
        };
        NAMESPACES.into_iter().find(|namespace| *namespace == name)
    }

    /// A dotted name that is read: whether it leads to the module's names, or to the module, in a way that does not
    /// say which of them is changed.
    fn reaches(&mut self, expr: &Expr) {
        let (name, known) = self.names.origin(expr);
        let last = if known {
            name.as_str()
        } else {
            crate::names::last_part(&name)
        };
        let is_said = self.said.contains(&of(expr));
        let modules = name == "sys.modules" || name.starts_with("sys.modules.");
        self.read.unseen |= matches!(last, "exec" | "eval")
            || !self.in_getattr()
                && (name == "__spec__" || (modules || NAMESPACES.contains(&last)) && !is_said);
    }

    /// Whether this is in the module's own `__getattr__`, which Python calls once the module has run, for a name it
    /// does not have, and a package always has its path. What it sets by names it computes is not read, which is a
    /// limit the plan states.
    fn in_getattr(&self) -> bool {
        let mut functions = self.functions.iter().flatten();
        functions.any(|function| {
            function.name.as_str() == "__getattr__" && self.top.contains(&function.start())
        })
    }
}

impl<'a> Visitor<'a> for Walk<'a> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            // What a `global` names is judged where the function uses it.
            Stmt::Global(global) => self.known.extend(global.names.iter().map(Ranged::start)),
            Stmt::Nonlocal(outer) => self.known.extend(outer.names.iter().map(Ranged::start)),
            Stmt::Assign(assign) => self.extends(assign),
            Stmt::AugAssign(assign)
                if assign.op == Operator::Add && is_name(&assign.target, PATH) =>
            {
                self.adds(assign.target.start());
            }
            // An annotation alone assigns nothing.
            Stmt::AnnAssign(assign) if assign.value.is_none() && is_name(&assign.target, PATH) => {
                self.reads(&assign.target);
            }
            Stmt::For(each) => self.reads(&each.iter),
            // A text that is a statement of its own, as a docstring, does nothing.
            Stmt::Expr(alone) if alone.value.is_string_literal_expr() => {
                self.known.insert(alone.value.start());
            }
            Stmt::ImportFrom(import) if import.names.iter().any(|name| &name.name == "*") => {
                let module = import.module.as_ref().map(ToString::to_string);
                self.read.stars.push((import.level, module));
            }
            Stmt::FunctionDef(function) => {
                for decorator in &function.decorator_list {
                    self.visit_decorator(decorator);
                }
                if let Some(params) = &function.type_params {
                    self.visit_type_params(params);
                }
                self.visit_parameters(&function.parameters);
                if let Some(returns) = &function.returns {
                    self.visit_annotation(returns);
                }
                self.functions.push(Some(function));
                self.visit_body(&function.body);
                self.functions.pop();
                return;
            }
            _ => {}
        }
        visitor::walk_stmt(self, stmt);
    }

    fn visit_comprehension(&mut self, each: &'a ruff_python_ast::Comprehension) {
        self.reads(&each.iter);
        visitor::walk_comprehension(self, each);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            // A folder of it is a text, which changes nothing.
            Expr::Subscript(item) => {
                let is_one = !item.slice.is_slice_expr() && item.ctx == ExprContext::Load;
                if is_one {
                    self.reads(&item.value);
                }
                // `globals()['x']`
                if item.slice.is_string_literal_expr() {
                    self.said.insert(of(&*item.value));
                }
                let is_modules = self.names.origin(&item.value).0 == "sys.modules";
                if is_modules && item.ctx != ExprContext::Load {
                    self.said.remove(&of(&*item.value));
                } else if is_modules && self.plain.contains(&of(item)) {
                    self.said.insert(of(&*item.value));
                }
            }
            Expr::Call(call) => self.call(call),
            // `… in globals()` changes nothing.
            Expr::Compare(compare) => {
                let asks = |op: &CmpOp| matches!(op, CmpOp::In | CmpOp::NotIn);
                if compare.ops.iter().all(asks) {
                    self.said.extend(compare.operands.iter().skip(1).map(of));
                }
            }
            // `sys.modules[__name__].x` reads a name of the module, but for one Python gives it.
            Expr::Attribute(attribute) => {
                self.inner.insert(of(&*attribute.value));
                let plain = !attribute.attr.starts_with("__");
                if plain
                    && attribute.ctx == ExprContext::Load
                    && attribute.value.is_subscript_expr()
                {
                    self.plain.insert(of(&*attribute.value));
                }
            }
            Expr::StringLiteral(text) => {
                let holds = text.value.to_str().contains(PATH);
                if holds && !self.known.contains(&text.start()) {
                    self.read.how = PathUse::Replaces;
                }
            }
            Expr::BytesLiteral(bytes) => {
                let bytes: Vec<u8> = bytes.value.bytes().collect();
                if memchr::memmem::find(&bytes, PATH.as_bytes()).is_some() {
                    self.read.how = PathUse::Replaces;
                }
            }
            _ => {}
        }
        let word = match expr {
            Expr::Name(name) => Some((name.id.as_str(), name.start())),
            // Another module's spec is none of this package's.
            Expr::Attribute(attribute)
                if attribute.attr.id != SAME || is_spec(&attribute.value) =>
            {
                Some((attribute.attr.as_str(), attribute.attr.start()))
            }
            _ => None,
        };
        if let Some((word, at)) = word
            && matches!(word, PATH | SAME | DECLARE)
            && self.known.insert(at)
        {
            // Met here first, and so in no form that is known.
            self.read.how = PathUse::Replaces;
        }
        if is_loaded_name(expr) && !self.inner.contains(&of(expr)) {
            self.reaches(expr);
        }
        let is_lambda = expr.is_lambda_expr();
        if is_lambda {
            self.functions.push(None);
        }
        visitor::walk_expr(self, expr);
        if is_lambda {
            self.functions.pop();
        }
    }

    fn visit_interpolated_string_element(&mut self, element: &'a InterpolatedStringElement) {
        if let InterpolatedStringElement::Literal(text) = element
            && text.value.contains(PATH)
        {
            self.read.how = PathUse::Replaces;
        }
        visitor::walk_interpolated_string_element(self, element);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATEST: PyVersion = PyVersion::Py315;

    fn how(source: &str) -> PathUse {
        read(source, LATEST).how
    }

    #[test]
    fn only_the_known_forms_read_the_path_or_add_to_it() {
        for source in [
            "",
            "'''What __path__ holds.'''\n# __path__ = []\n",
            "import pkgutil\nlist(pkgutil.iter_modules(__path__, 'x.'))",
            "from pkgutil import walk_packages as walk\nlist(walk(path=__path__))",
            "list(__import__('pkgutil').iter_modules(__path__))",
            "for each in __path__: print(each)",
            "A = [each for each in __path__ if each]",
            "print(__path__[0])",
            "__path__: list[str]",
            "from . import sub\nprint(sub.__path__[0])",
            "spec = find_spec(name)\nprint(spec.submodule_search_locations)",
        ] {
            assert_eq!(how(source), PathUse::Reads, "{source}");
        }
        for source in [
            "from pkgutil import extend_path\n__path__ = extend_path(__path__, __name__)",
            "__path__ = __import__('pkgutil').extend_path(__path__, __name__)",
            "__path__.append('x')",
            "__path__.extend(['x'])",
            "__path__ += ['x']",
            "__import__('pkg_resources').declare_namespace(__name__)",
            "import pkg_resources\npkg_resources.declare_namespace(__name__)",
        ] {
            assert_eq!(how(source), PathUse::Adds, "{source}");
        }
    }

    /// The default: what is in no known form, however it is written.
    #[test]
    fn any_other_use_of_the_path_replaces_it() {
        for source in [
            "p = __path__",
            "f(__path__)",
            "f(*__path__)",
            "__path__.insert(0, 'x')",
            "grow = __path__.append",
            "__path__[0] = 'x'",
            "__path__[:]",
            "del __path__",
            "__path__: list[str] = []",
            "(__path__ := [])",
            "__path__ = extend_path(__path__, __name__)",
            "from pkgutil import extend_path\n__path__ = extend_path([], __name__)",
            "from pkgutil import extend_path\n__path__ = ['x'] + extend_path(__path__, __name__)",
            "import pkgutil, own\nlist(pkgutil.iter_modules(own.more(__path__)))",
            "def iter_modules(path): ...\niter_modules(__path__)",
            "import sys\nsys.modules[__name__].__path__ = []",
            "from . import sub\nsub.__path__.append('x')",
            "setattr(this, '__path__', [])",
            "setattr(this, '__pa' 'th__', [])",
            "setattr(this, b'__path__'.decode(), [])",
            "setattr(this, '\\x5f_path__', [])",
            "globals()['__path__'] = []",
            "exec(f'__path__ = {1}')",
            "__spec__.submodule_search_locations.clear()",
            "from x import __path__",
            "import x as __path__",
            "def __path__(): ...",
            "def f(__path__): ...",
            "f(__path__=1)",
            "try: ...\nexcept E as __path__: ...",
            "match x:\n    case [*__path__]: ...",
            "type T[__path__] = int",
            "__\u{ff50}ath__ = []",
            "import x as __\u{ff50}ath__",
            "from x import declare_namespace\ndeclare_namespace(__name__)",
            "__path__ = (",
        ] {
            assert_eq!(how(source), PathUse::Replaces, "{source}");
        }
    }

    #[test]
    fn what_may_change_the_path_without_naming_it_is_told() {
        for source in [
            "globals()['a'] = 1\nprint(globals().get('a'), 'a' in globals())",
            "def __getattr__(name):\n    globals()[name] = 1\n",
            "def __getattr__(name):\n    names = globals()\n    for each in TABLE: names[each] = 1\n",
            "import sys\ndef __getattr__(name):\n    setattr(sys.modules[__name__], name, 1)\n",
            "def f():\n    return locals(), vars()",
            "A = vars(thing)",
            "import sys\nprint(sys.modules['os'], 'os' in sys.modules, sys.modules.get('os'))",
            "import sys\nprint(sys.modules[__name__].A)",
            "print(__spec__.parent)",
            "def exec(text): ...\nexec('x')",
        ] {
            assert!(!read(source, LATEST).unseen, "{source}");
        }
        for source in [
            "exec(text)",
            "run = exec",
            "from x import *\nexec(text)",
            "globals().update(names)",
            "names = globals()",
            "for name in names: globals()[name] = 1",
            "def later(name):\n    globals()[name] = 1",
            "def __getattr__(name):\n    exec(name)",
            "class A:\n    def __getattr__(self, name):\n        globals()[name] = 1",
            "if x:\n    def __getattr__(name):\n        globals()[name] = 1",
            "locals()[name] = 1",
            "import sys\nthis = sys.modules[__name__]",
            "import sys\nsys.modules[__name__] = other",
            "import sys\nsys.modules['x'] = other",
            "import sys\nsys.modules[__name__].__dict__.update(names)",
            "import importlib\nthis = importlib.import_module(__name__)",
            "spec = __spec__",
            "from importlib.util import find_spec\nspec = find_spec(__name__)",
        ] {
            assert!(read(source, LATEST).unseen, "{source}");
        }
    }
}
