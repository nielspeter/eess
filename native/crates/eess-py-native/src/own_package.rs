//! What a module does that may set its own `__package__`, from which Python reads its relative imports: read from the parse, as
//! [`crate::own_path`] reads what a package does with its path.
//!
//! Every way by which a module may give itself names ([`crate::defined::may_add`]) may give it this one (bug 0846). But most code of
//! that kind sets what it likes on objects of its own (`setattr(self, name, value)`), and the name has to come from somewhere (bug
//! 0933). So a module may set it in one of two ways. It works on its own names by an expression that says so, or it copies the names of
//! another thing: then whatever its code spells. Or it has any other form of those, and the project spells `__package__` where it may be
//! set ([`OwnPackage::spelled`]).
//!
//! **What this lets pass is a limit the docs state**: a name that the project's source does not spell where it is set, put together as
//! it runs, copied from another module in two steps, or read from data (bug 0947).
use std::collections::BTreeSet;

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{
    ElifElseClause, Expr, ExprAttribute, ExprCall, ExprContext, ExprFString, ExprSubscript,
    FStringPartRef, InterpolatedStringElement, Keyword, Stmt, StmtFunctionDef, StmtGlobal,
    StmtNonlocal,
};

use crate::facts::is_dotted;
use crate::scopes::Scope;

/// What a module's code says of its own `__package__`, worked out once as its facts are read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct OwnPackage {
    /// Whether it may set it whatever is spelled: it works on its own names, or sets names it takes off another thing.
    pub by_its_names: bool,
    /// Whether it spells the name where it may be set: in a text, as a keyword, or as a name or an attribute that it binds.
    pub spelled: bool,
}

const NAME: &str = "__package__";

/// The methods of a dictionary of names that only read it.
const READS: [&str; 5] = ["get", "keys", "items", "values", "copy"];

/// Those that write names into it.
const WRITES: [&str; 4] = ["update", "setdefault", "__setitem__", "__ior__"];

/// What the module `body`, whose scope is `scope`, does of it; `named`: what a dotted name names, where that is known, and nothing where
/// the module has no way to give itself names that [`crate::defined::may_add`] knows.
pub(crate) fn read(
    body: &[Stmt],
    scope: &Scope,
    named: &dyn Fn(&Expr) -> Option<String>,
) -> OwnPackage {
    let mut walk = Walk {
        named,
        used: Used::HandedOn,
        functions: vec![Function::default()],
        in_a_class: false,
        in_a_lambda: false,
        found: OwnPackage {
            by_its_names: false,
            spelled: binds(scope),
        },
    };
    walk.visit_body(body);
    walk.leave();
    walk.found
}

/// Whether `scope` or one in it binds the name.
fn binds(scope: &Scope) -> bool {
    let bound = |flag: &&str| matches!(*flag, "assigned" | "imported" | "parameter");
    let mut symbols = scope.symbols.iter();
    symbols.any(|symbol| symbol.name == NAME && symbol.flags.iter().any(bound))
        || scope.children.iter().any(binds)
}

/// How the expression that is visited next is used, by what is around it.
#[derive(Clone, Copy)]
enum Used<'a> {
    /// In any way not named here: handed to a call, returned, put in a list.
    HandedOn,
    /// What is around it says already what it does.
    Said,
    /// Only asked about: compared, tested, or a statement of its own.
    Asked,
    /// Spread as keywords (`f(**globals())`), which copies it.
    Spread,
    /// For an attribute of it.
    Attribute(&'a ExprAttribute),
    /// For an item of it.
    Item(&'a ExprSubscript),
    /// Given to these targets, and nothing else.
    Kept(&'a [Expr]),
}

impl Used<'_> {
    /// Whether a dictionary of names used so is only read: none is set by a computed name, and it is not handed on.
    fn reads_names(self) -> bool {
        match self {
            Used::Said | Used::Asked | Used::Spread => true,
            Used::Attribute(attribute) => READS.contains(&attribute.attr.as_str()),
            Used::Item(item) => item.ctx == ExprContext::Load || is_another_name(&item.slice),
            Used::HandedOn | Used::Kept(_) => false,
        }
    }

    /// Whether a module used so is only read, or given a name that is written out and is not this one.
    fn reads_a_module(self) -> bool {
        match self {
            Used::Said | Used::Asked => true,
            Used::Attribute(attribute) => match attribute.attr.as_str() {
                "__dict__" | "__setattr__" => false,
                NAME => attribute.ctx == ExprContext::Load,
                _ => true,
            },
            _ => false,
        }
    }

    /// Whether the names of a thing, its dictionary used so, are taken off it: not where they are what is written to, or asked for one
    /// that is written out.
    fn takes_names(self) -> bool {
        match self {
            Used::Said | Used::Asked => false,
            Used::Attribute(attribute) => !WRITES.contains(&attribute.attr.as_str()),
            Used::Item(item) => item.ctx == ExprContext::Load && !is_another_name(&item.slice),
            Used::HandedOn | Used::Spread | Used::Kept(_) => true,
        }
    }
}

/// Whether `expr` is a text, and not `__package__`.
fn is_another_name(expr: &Expr) -> bool {
    matches!(expr, Expr::StringLiteral(text) if text.value.to_str() != NAME)
}

/// The texts of an f-string, those written one after another as one, and what stands between them as a character that no name has.
fn as_python_reads(text: &ExprFString) -> String {
    let mut read = String::new();
    for part in &text.value {
        match part {
            FStringPartRef::Literal(text) => read.push_str(text),
            FStringPartRef::FString(text) => {
                for element in &text.elements {
                    match element {
                        InterpolatedStringElement::Literal(text) => read.push_str(&text.value),
                        InterpolatedStringElement::Interpolation(_) => read.push('\0'),
                    }
                }
            }
        }
    }
    read
}

/// A function around what is visited, a lambda and a comprehension being the function's they are in; the module's own code is one.
#[derive(Default)]
struct Function<'a> {
    /// It sets a name it computes on a thing.
    sets: bool,
    /// It takes the names of a thing, a method's own `self` as well: called by hand, that may be any module.
    takes: bool,
    /// The names it gives a frame, and those it hands on: a function in it may hand on what this one keeps.
    frames: BTreeSet<&'a str>,
    handed_on: BTreeSet<&'a str>,
}

struct Walk<'a, 'n> {
    named: &'n dyn Fn(&Expr) -> Option<String>,
    /// How the expression visited next is used; [`Used::HandedOn`] unless what is around it says otherwise.
    used: Used<'a>,
    /// The functions around what is visited, innermost last, the module's own code first.
    functions: Vec<Function<'a>>,
    /// Whether this is a class's own code, or a lambda's: `locals()` there is not the module's names.
    in_a_class: bool,
    in_a_lambda: bool,
    found: OwnPackage,
}

impl<'a> Walk<'a, '_> {
    /// What `expr` names, `builtins.` left out; nothing where that is not known.
    fn name(&self, expr: &Expr) -> Option<String> {
        let named = is_dotted(expr).then(|| (self.named)(expr)).flatten()?;
        Some(match named.strip_prefix("builtins.") {
            Some(own) => own.to_owned(),
            None => named,
        })
    }

    fn is(&self, expr: &Expr, name: &str) -> bool {
        self.name(expr).is_some_and(|named| named == name)
    }

    fn function(&mut self) -> Option<&mut Function<'a>> {
        self.functions.last_mut()
    }

    /// Visits `expr`, which is used as `used`.
    fn give(&mut self, expr: &'a Expr, used: Used<'a>) {
        self.used = used;
        self.visit_expr(expr);
        self.used = Used::HandedOn;
    }

    /// The end of a function: what it set and took is its own, and what it handed on may be what one around it keeps.
    fn leave(&mut self) {
        let Some(function) = self.functions.pop() else {
            return;
        };
        let copies = function.sets && function.takes;
        let hands_on = !function.frames.is_disjoint(&function.handed_on);
        self.found.by_its_names |= copies || hands_on;
        if let Some(around) = self.function() {
            around.handed_on.extend(function.handed_on);
        }
    }

    fn takes(&mut self) {
        if let Some(function) = self.function() {
            function.takes = true;
        }
    }

    fn sets(&mut self) {
        if let Some(function) = self.function() {
            function.sets = true;
        }
    }

    /// A frame used so: its globals are a module's names, and so those of whoever is handed it to write to. One kept in names alone is
    /// followed by them; in a class they are its attributes, which are not followed.
    fn frame(&mut self, used: Used<'a>) {
        match used {
            Used::Said | Used::Asked | Used::Attribute(_) => {}
            Used::Kept(targets) if !self.in_a_class && targets.iter().all(Expr::is_name_expr) => {
                let names = targets.iter().filter_map(Expr::as_name_expr);
                if let Some(function) = self.function() {
                    function.frames.extend(names.map(|name| name.id.as_str()));
                }
            }
            _ => self.found.by_its_names = true,
        }
    }

    /// What `expr` is the dictionary of names of: `x` of `x.__dict__` and `vars(x)`.
    fn whose_names<'e>(&self, expr: &'e Expr) -> Option<&'e Expr> {
        match expr {
            Expr::Attribute(names) if &names.attr == "__dict__" => Some(&names.value),
            Expr::Call(call) if self.is(&call.func, "vars") => call.arguments.args.first(),
            _ => None,
        }
    }

    /// Whether this is the module's own code, whose `locals()` are its names.
    fn at_the_top(&self) -> bool {
        self.functions.len() == 1 && !self.in_a_class && !self.in_a_lambda
    }

    fn call(&mut self, call: &'a ExprCall, used: Used<'a>) {
        let given = &*call.arguments.args;
        let name = self.name(&call.func);
        let mut said = true;
        match (name.as_deref(), given) {
            (Some("globals"), _) => self.found.by_its_names |= !used.reads_names(),
            (Some("vars" | "locals"), []) => {
                self.found.by_its_names |= self.at_the_top() && !used.reads_names();
            }
            (Some("vars" | "dir" | "inspect.getmembers"), [_, ..]) => {
                if used.takes_names() {
                    self.takes();
                }
            }
            (Some("sys._getframe" | "inspect.currentframe"), _) => self.frame(used),
            (Some("sys.modules.get" | "sys.modules.pop"), [name, ..]) => {
                self.found.by_its_names |= !name.is_string_literal_expr() && !used.reads_a_module();
            }
            (Some("sys.modules.setdefault"), [name, ..]) => {
                self.found.by_its_names |= !name.is_string_literal_expr();
            }
            (Some("setattr"), [thing, name, ..]) if !thing.is_starred_expr() => {
                if !is_another_name(name) {
                    self.sets();
                }
            }
            (Some("setattr"), _) => self.sets(),
            (Some("importlib.import_module" | "__import__"), _) => {
                let by_name = call.arguments.keywords.iter();
                let by_name =
                    by_name.filter(|each| each.arg.as_ref().is_some_and(|arg| arg == "name"));
                let mut names = given
                    .first()
                    .into_iter()
                    .chain(by_name.map(|each| &each.value));
                let own = |name: &Expr| matches!(name, Expr::Name(name) if name.id == "__name__");
                self.found.by_its_names |= names.any(own);
            }
            _ => said = false,
        }
        if let Expr::Attribute(method) = &*call.func {
            let computes = given.first().is_none_or(|name| !is_another_name(name));
            let writes = match method.attr.as_str() {
                "__setattr__" => !given.iter().take(2).any(is_another_name),
                // Given a dictionary, or one spread: which names it holds is not looked at.
                "update" | "__ior__" => {
                    let spreads = |each: &ruff_python_ast::Keyword| each.arg.is_none();
                    self.whose_names(&method.value).is_some()
                        && (!given.is_empty() || call.arguments.keywords.iter().any(spreads))
                }
                "setdefault" | "__setitem__" => {
                    computes && self.whose_names(&method.value).is_some()
                }
                _ => false,
            };
            if writes {
                self.sets();
            }
        }
        self.give(&call.func, if said { Used::Said } else { Used::HandedOn });
        for each in given {
            self.visit_expr(each);
        }
        for keyword in &call.arguments.keywords {
            self.visit_keyword(keyword);
        }
    }

    /// A dotted name that is read, and used so.
    fn reads(&mut self, expr: &'a Expr, used: Used<'a>) {
        if let (Expr::Name(name), Used::HandedOn | Used::Kept(_) | Used::Spread | Used::Item(_)) =
            (expr, used)
            && let Some(function) = self.function()
        {
            function.handed_on.insert(name.id.as_str());
        }
        let said = matches!(used, Used::Said | Used::Asked);
        match self.name(expr).as_deref() {
            Some("exec" | "eval") => self.found.by_its_names = true,
            Some("globals" | "sys._getframe" | "inspect.currentframe") if !said => {
                self.found.by_its_names = true;
            }
            Some("setattr") if !said => self.sets(),
            Some("sys.modules") if !said => {
                let reads = matches!(used, Used::Attribute(attribute) if matches!(attribute.attr.as_str(), "keys" | "__contains__"));
                self.found.by_its_names |= !reads;
            }
            _ => {}
        }
    }

    fn item(&mut self, item: &'a ExprSubscript, used: Used<'a>) {
        let of_a_thing = self.whose_names(&item.value).is_some();
        if of_a_thing && item.ctx != ExprContext::Load && !is_another_name(&item.slice) {
            self.sets();
        }
        let on = if self.is(&item.value, "sys.modules") {
            let computed = !item.slice.is_string_literal_expr();
            let loads = item.ctx == ExprContext::Load;
            self.found.by_its_names |= loads && computed && !used.reads_a_module();
            Used::Said
        } else {
            Used::Item(item)
        };
        self.give(&item.value, on);
        self.visit_expr(&item.slice);
    }

    fn attribute(&mut self, attribute: &'a ExprAttribute, used: Used<'a>) {
        match attribute.attr.as_str() {
            NAME => self.found.spelled |= attribute.ctx != ExprContext::Load,
            "f_globals" | "f_locals" => self.found.by_its_names |= !used.reads_names(),
            "f_back" => self.frame(used),
            "__dict__" if used.takes_names() => self.takes(),
            _ => {}
        }
        // What is around a call says what the whole of a dotted name is used for.
        let said = matches!(used, Used::Said) && is_dotted(&attribute.value);
        self.give(
            &attribute.value,
            if said {
                Used::Said
            } else {
                Used::Attribute(attribute)
            },
        );
    }

    fn function_def(&mut self, function: &'a StmtFunctionDef) {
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
        self.functions.push(Function::default());
        let around = (
            std::mem::replace(&mut self.in_a_class, false),
            std::mem::replace(&mut self.in_a_lambda, false),
        );
        self.visit_body(&function.body);
        (self.in_a_class, self.in_a_lambda) = around;
        self.leave();
    }
}

impl<'a> Visitor<'a> for Walk<'a, '_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Expr(alone) => self.give(&alone.value, Used::Asked),
            Stmt::Assign(assign) => {
                self.give(&assign.value, Used::Kept(&assign.targets));
                for target in &assign.targets {
                    self.visit_expr(target);
                }
            }
            Stmt::AnnAssign(assign) => {
                if let Some(value) = &assign.value {
                    self.give(value, Used::Kept(std::slice::from_ref(&*assign.target)));
                }
                self.visit_annotation(&assign.annotation);
                self.visit_expr(&assign.target);
            }
            Stmt::AugAssign(assign) => {
                // `vars(x) |= names` is no Python, and `x.__dict__ |= names` is.
                if self.whose_names(&assign.target).is_some() {
                    self.sets();
                }
                self.visit_expr(&assign.value);
                self.give(&assign.target, Used::Said);
            }
            Stmt::If(stmt) => {
                self.give(&stmt.test, Used::Asked);
                self.visit_body(&stmt.body);
                for clause in &stmt.elif_else_clauses {
                    self.visit_elif_else_clause(clause);
                }
            }
            Stmt::While(stmt) => {
                self.give(&stmt.test, Used::Asked);
                self.visit_body(&stmt.body);
                self.visit_body(&stmt.orelse);
            }
            Stmt::Assert(assert) => {
                self.give(&assert.test, Used::Asked);
                if let Some(message) = &assert.msg {
                    self.visit_expr(message);
                }
            }
            Stmt::ClassDef(class) => {
                for decorator in &class.decorator_list {
                    self.visit_decorator(decorator);
                }
                if let Some(arguments) = &class.arguments {
                    self.visit_arguments(arguments);
                }
                let around = std::mem::replace(&mut self.in_a_class, true);
                self.visit_body(&class.body);
                self.in_a_class = around;
            }
            Stmt::FunctionDef(function) => self.function_def(function),
            // What another function may read under that name.
            Stmt::Global(StmtGlobal { names, .. }) | Stmt::Nonlocal(StmtNonlocal { names, .. }) => {
                if let Some(function) = self.function() {
                    function
                        .handed_on
                        .extend(names.iter().map(|name| name.as_str()));
                }
            }
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_elif_else_clause(&mut self, clause: &'a ElifElseClause) {
        if let Some(test) = &clause.test {
            self.give(test, Used::Asked);
        }
        self.visit_body(&clause.body);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        let used = std::mem::replace(&mut self.used, Used::HandedOn);
        match expr {
            Expr::Attribute(attribute) => {
                if attribute.ctx == ExprContext::Load {
                    self.reads(expr, used);
                }
                self.attribute(attribute, used);
            }
            Expr::Name(name) if name.ctx == ExprContext::Load => self.reads(expr, used),
            Expr::Subscript(item) => self.item(item, used),
            Expr::Call(call) => self.call(call, used),
            Expr::Compare(compare) => {
                for each in &compare.operands {
                    self.give(each, Used::Asked);
                }
            }
            // It gives one of them, and what is only asked about is asked of each.
            Expr::BoolOp(either) => {
                let each_is = if matches!(used, Used::Asked) {
                    Used::Asked
                } else {
                    Used::HandedOn
                };
                for each in &either.values {
                    self.give(each, each_is);
                }
            }
            Expr::UnaryOp(not) => self.give(&not.operand, Used::Asked),
            Expr::If(either) => {
                self.give(&either.test, Used::Asked);
                self.visit_expr(&either.body);
                self.visit_expr(&either.orelse);
            }
            Expr::Named(named) => {
                self.give(
                    &named.value,
                    Used::Kept(std::slice::from_ref(&*named.target)),
                );
                self.visit_expr(&named.target);
            }
            Expr::Lambda(lambda) => {
                if let Some(parameters) = &lambda.parameters {
                    self.visit_parameters(parameters);
                }
                let around = std::mem::replace(&mut self.in_a_lambda, true);
                self.visit_expr(&lambda.body);
                self.in_a_lambda = around;
            }
            Expr::StringLiteral(text) => self.found.spelled |= text.value.to_str().contains(NAME),
            Expr::FString(text) => {
                self.found.spelled |= as_python_reads(text).contains(NAME);
                visitor::walk_expr(self, expr);
            }
            _ => visitor::walk_expr(self, expr),
        }
    }

    fn visit_keyword(&mut self, keyword: &'a Keyword) {
        let name = keyword.arg.as_ref();
        self.found.spelled |= name.is_some_and(|name| name == NAME);
        let used = if name.is_none() {
            Used::Spread
        } else {
            Used::HandedOn
        };
        self.give(&keyword.value, used);
    }

    fn visit_interpolated_string_element(&mut self, element: &'a InterpolatedStringElement) {
        if let InterpolatedStringElement::Literal(text) = element {
            self.found.spelled |= text.value.contains(NAME);
        }
        visitor::walk_interpolated_string_element(self, element);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PyVersion;

    fn of(source: &str) -> OwnPackage {
        let version = PyVersion::Py315;
        let parsed = crate::module(source, version).unwrap();
        crate::facts::read(source, &parsed, version).own_package
    }

    /// Each works on a module's names by an expression that says so, or hands them, a frame or the module on.
    #[test]
    fn what_works_on_its_own_names_may_set_it_whatever_is_spelled() {
        for source in [
            "exec(text)",
            "import sys\nfrom x import *\nsys.modules[name].a = 1\nglobals()[name] = 1",
            "run = eval",
            "import builtins\nbuiltins.exec(text)",
            "globals()[name] = 1",
            "del globals()[name]",
            "globals()['__package__'] = 1",
            "globals().update(names)",
            "fill(globals())",
            "names = globals()",
            "names = globals() or {}",
            "g = globals",
            "return_it = [globals()]",
            "locals()[name] = 1",
            "vars()[name] = 1",
            "if x:\n    vars()[name] = 1",
            "[vars() for x in y]",
            "def f(names=locals()): ...",
            "@locals().update\ndef f(): ...",
            "f = lambda names=locals(): names",
            "class A(fill(locals())): ...",
            "frame.f_globals[name] = 1",
            "frame.f_locals.update(names)",
            "fill(frame.f_globals)",
            "import sys\nfill(sys._getframe())",
            "import sys\ntake = sys._getframe",
            "import inspect\nframes = [inspect.currentframe()]",
            "import sys\nself.frame = sys._getframe()",
            "import sys\nfill(sys._getframe().f_back)",
            "import sys\nf = sys._getframe()\nfill(f)",
            "import sys\nf = sys._getframe()\ng = f",
            "import sys\nf: object = sys._getframe()\nfill(f)",
            "import sys\nif (f := sys._getframe()): fill(f)",
            "import sys\ndef a():\n    f = sys._getframe()\n    def b(): fill(f)",
            "import sys\ndef a():\n    global f\n    f = sys._getframe()",
            "import sys\nclass A:\n    f = sys._getframe()\nfill(A.f)",
            "import sys\nfill(sys.modules)",
            "import sys\nfill(sys.modules[name])",
            "import sys\nme = sys.modules[name] or None",
            "import sys\nsys.modules[name].__dict__[key] = 1",
            "import sys\nsys.modules[name].__setattr__(key, 1)",
            "import sys\nsys.modules[name].__package__ = 1",
            "import sys\nfill(sys.modules.get(name))",
            "import sys\nfill(sys.modules.pop(name))",
            "import sys\nsys.modules.setdefault(name, x).a",
            "import sys\nfor each in sys.modules.values(): ...",
            "import importlib\nme = importlib.import_module(__name__)",
            "import importlib\nimportlib.import_module(name=__name__)",
            "me = __import__(__name__)",
        ] {
            assert!(of(source).by_its_names, "{source}");
        }
    }

    /// Each takes the names of a thing and sets names that it computes, in one function.
    #[test]
    fn what_copies_names_in_one_function_may_set_it_whatever_is_spelled() {
        for source in [
            "for k, v in vars(a).items(): setattr(b, k, v)",
            "for k in dir(a): setattr(b, k, getattr(a, k))",
            "import inspect\nfor k, v in inspect.getmembers(a): setattr(b, k, v)",
            "def f(a, b):\n    for k, v in a.__dict__.items(): setattr(b, k, v)",
            "def f(a, b): vars(b).update(vars(a))",
            "def f(a, b): b.__dict__ |= vars(a)",
            "def f(a, b): vars(b).update(**vars(a))",
            "def f(a, b):\n    for k in dir(a): vars(b)[k] = getattr(a, k)",
            "def f(a, b):\n    for k in dir(a): vars(b).setdefault(k, getattr(a, k))",
            "def f(a, b):\n    for k in dir(a): vars(b).__setitem__(k, getattr(a, k))",
            "def f(a, b):\n    for k in vars(a): object.__setattr__(b, k, getattr(a, k))",
            "list(map(setattr, bs, dir(a), values))",
            "list(map(lambda k: setattr(b, k, getattr(a, k)), dir(a)))",
            "def f(a, b): setattr(b, *vars(a).popitem())",
            "def f(self, b):\n    for k, v in vars(self).items(): setattr(b, k, v)",
            "class A:\n    @staticmethod\n    def f(a, b):\n        for k, v in vars(a).items(): setattr(b, k, v)",
            "class A:\n    def f(self, b):\n        for k, v in vars(b).items(): setattr(self, k, v)",
            // `A.f(a, b)`, called by hand with a module, copies that one's names.
            "class A:\n    def f(self, b):\n        for k, v in vars(self).items(): setattr(b, k, v)",
            "class A:\n    @classmethod\n    def f(cls, b):\n        for k in dir(cls): setattr(b, k, getattr(cls, k))",
        ] {
            assert!(of(source).by_its_names, "{source}");
        }
    }

    /// Code of the same kind that gives no module a name it computes, or only as far as the project spells it.
    #[test]
    fn what_sets_names_on_objects_may_not() {
        for source in [
            "",
            "class A:\n    def f(self, k, v): setattr(self, k, v)",
            "def f(a, k, v): setattr(a, k, v)",
            "a = globals()['a']\nb = globals().get('b')\nc = 'c' in globals()\nd = f(**globals())\nglobals()['e'] = 1\nglobals()",
            "def f(): return locals(), vars()",
            "class A:\n    names = locals()",
            "f = lambda: locals()",
            "import sys\nf = sys._getframe(1)\nwhile f and f.f_code: f = f.f_back\nprint(f.f_globals['x'])",
            "import sys\nprint(sys._getframe().f_back.f_lineno)",
            "import sys\nif sys._getframe() is None: ...",
            "import sys\nsys.modules[name] = a\ndel sys.modules[name]\nb = sys.modules['b']\nc = name in sys.modules",
            "import sys\nsys.modules[name].a = 1\nprint(sys.modules[name].__package__)\nassert sys.modules[name]",
            "import sys\na = sys.modules.get('a')\nsys.modules.pop(name)\nb = sys.modules.get(name).b\nc = sys.modules.keys()",
            "import importlib\na = importlib.import_module(name)",
            "import enum\nenum.IntEnum._convert_('A', __name__, f)",
            "a = vars(a)",
            // The names are collected in one function and set in another.
            "def names(a): return dir(a)\ndef f(a, b):\n    for k in names(a): setattr(b, k, getattr(a, k))",
            "def f(a, k):\n    if k in vars(a) or a.__dict__['b'] or vars(a) == {}: setattr(a, k, 1)",
            "def f(a, **k):\n    vars(a).update(k)",
            "def f(a, b):\n    setattr(b, 'name', vars(a)[k])\n    vars(b).update(x=1)\n    vars(b)['x'] = vars(a)\n    vars(b).setdefault('x', 1)",
        ] {
            assert!(!of(source).by_its_names, "{source}");
        }
    }

    #[test]
    fn the_name_is_spelled_where_it_may_be_set() {
        for source in [
            "NAME = '__package__'",
            "NAMES = '__doc__ __package__'.split()",
            "NAME = '__pack' 'age__'",
            "NAME = '\\x5f_package__'",
            "NAME = '__pack' f'age__'",
            "NAME = f'{x}' '__package__'",
            "NAME = f'{x:__package__}'",
            "NAME = t'__package__'",
            "a.__package__ = 1",
            "del a.__package__",
            "for a.__package__ in b: ...",
            "fill(a, __package__=1)",
            "class A(__package__=1): ...",
            "__package__ = 1",
            "def f(__package__): ...",
            "def f():\n    from a import __package__",
            "class A:\n    def __package__(self): ...",
        ] {
            assert!(of(source).spelled, "{source}");
        }
        for source in [
            "",
            "print(__package__, a.__package__)",
            "# __package__",
            "NAME = '__pack' + 'age__'",
            "NAME = f'__pack{x}age__'",
        ] {
            assert!(!of(source).spelled, "{source}");
        }
    }

    /// The rule only narrows: a module of a recorded answer that "may set" its own `__package__` has a way to give itself names, or a
    /// function whose globals are given that one, and both were asked before bug 0933. What the engine answers is what is recorded
    /// (`tests/rule_cases.rs`).
    #[test]
    fn nothing_is_in_doubt_that_was_not() {
        let sets = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../conformance/cases/py-rules");
        let mut files = BTreeSet::new();
        for set in std::fs::read_dir(sets).unwrap() {
            let set = set.unwrap().path();
            let recorded = std::fs::read(set.join("cases.json")).unwrap();
            let recorded: serde_json::Value = serde_json::from_slice(&recorded).unwrap();
            for of_version in recorded["answers"].as_object().unwrap().values() {
                for answer in of_version["rules"].as_object().unwrap().values() {
                    let findings = answer["findings"].as_array().into_iter().flatten();
                    let may_set = |finding: &&serde_json::Value| {
                        let message = finding["message"].as_str().unwrap();
                        message.contains("this module may set its own `__package__`")
                    };
                    for finding in findings.filter(may_set) {
                        files.insert(set.join("fixture").join(finding["file"].as_str().unwrap()));
                    }
                }
            }
        }
        assert!(files.len() > 40, "{} files", files.len());
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            let version = PyVersion::Py315;
            let facts =
                crate::facts::read(&source, &crate::module(&source, version).unwrap(), version);
            let by_a_function = facts.stores.iter().any(|store| store.name == NAME);
            assert!(facts.may_add || by_a_function, "{}", file.display());
        }
    }
}
