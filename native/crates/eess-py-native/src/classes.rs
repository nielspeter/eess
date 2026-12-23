//! What a name under a class is, as the class's own source says it (bug 0898): a method, a property or an attribute is what an
//! object of the class has, and what an object is, a rule does not follow (`process.wait()` names no class). A class method, a
//! static method, a nested class and a value of the class are called through the class, and are none of it; and a name that no
//! class of it holds is none at all. Only what the source says for certain is answered: a compiled class, a decorator nobody
//! knows, a name an assignment or a metaclass gives, and a class under a base that is not read are not.
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{ExceptHandler, Expr, ExprContext, Operator, Stmt};

use crate::bindings::{is_set_elsewhere, is_symbol, of_its_body};
use crate::defined::{holds, is_init, source};
use crate::facts::{AllChange, Def, DefKind, Facts, ParamKind, Reference};
use crate::hints::reference_at;
use crate::modules::Modules;
use crate::names::prefixes;
use crate::resolve::{Found, Order};
use crate::scopes::Scope;

/// What an object of a class has by a name; where two of the classes above it say it two ways, the last of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OfAnObject {
    /// `self.pid = …` in a method, a slot, or an annotation alone in the class's body.
    Attribute,
    Method,
    /// What is read of the object, and called only if it is something that can be.
    Property,
}

impl OfAnObject {
    pub(crate) fn shown(self) -> &'static str {
        match self {
            OfAnObject::Attribute => "an attribute",
            OfAnObject::Method => "a method",
            OfAnObject::Property => "a property",
        }
    }
}

/// What a name under a class is, where its source says it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Under {
    OfAnObject(OfAnObject),
    /// No class of it holds the name.
    Nothing,
}

/// The decorators that leave a method one, by the names their modules give them.
const LEAVE_A_METHOD: &[&str] = &[
    "abc.abstractmethod",
    "contextlib.asynccontextmanager",
    "contextlib.contextmanager",
    "functools.cache",
    "functools.lru_cache",
    "functools.singledispatchmethod",
    "functools.wraps",
    "typing.final",
    "typing.no_type_check",
    "typing.overload",
    "typing.override",
    "typing_extensions.deprecated",
    "typing_extensions.final",
    "typing_extensions.overload",
    "typing_extensions.override",
    "warnings.deprecated",
];
const MAKE_A_PROPERTY: &[&str] = &["property", "builtins.property", "functools.cached_property"];
/// The decorators that give a class nothing but names with two underscores on each side, and the bases.
const LEAVE_A_CLASS: &[&str] = &[
    "dataclasses.dataclass",
    "functools.total_ordering",
    "typing.final",
    "typing.runtime_checkable",
    "typing_extensions.final",
    "typing_extensions.runtime_checkable",
];
const GIVE_NOTHING: &[&str] = &[
    "abc.ABC",
    "object",
    "builtins.object",
    "typing.Generic",
    "typing.Protocol",
    "typing_extensions.Protocol",
];
/// What a class has by its metaclass: `type`'s own, and that of `abc.ABCMeta`.
const OF_A_METACLASS: &[&str] = &["mro", "register"];

/// A class where its source is.
struct Class {
    module: String,
    found: Found,
    path: PathBuf,
    facts: Arc<Facts>,
    qualname: String,
}

/// What the name `inside` (`Popen.wait`) of the module `module`, found as `found`, is; `None` where that is no name under a class,
/// is called through the class, or its source does not say. A name with two underscores on each side is not asked: it is called
/// through the class as a rule (`Thread.__init__(self)`).
pub(crate) fn under_a_class(
    module: &str,
    found: &Found,
    inside: &str,
    modules: &Modules<'_>,
) -> Option<Under> {
    let (class, attribute) = inside.rsplit_once('.')?;
    if attribute.starts_with("__") && attribute.ends_with("__") {
        return None;
    }
    let mut waiting = classes(module, found, class, modules)?;
    let (mut met, mut said, mut more) = (BTreeSet::new(), None, More::default());
    // Every class above it that has the name must have it of its objects, whichever comes first in Python's order of them.
    while let Some(class) = waiting.pop() {
        if !met.insert((class.path.clone(), class.qualname.clone())) {
            continue;
        }
        let own = own(&class, attribute)?;
        if let Own::Says(of_it) = own {
            said = said.max(Some(of_it));
            continue;
        }
        let stores = stored(&class, attribute, modules)?;
        if stores.on_self || matches!(own, Own::Annotated) {
            said = said.max(Some(OfAnObject::Attribute));
        }
        more = more.or(stores.more).or(more_of(&class));
        // What an object is given hides a value of a class above it, and that is read through the class.
        waiting.extend(bases(&class, modules)?);
    }
    match said {
        // An annotation says that something gives the name, and an object's own may be the class's too: `email: Mapped[str]`.
        Some(OfAnObject::Attribute) if more.to_the_class => None,
        None if more.to_the_class || more.to_an_object || OF_A_METACLASS.contains(&attribute) => {
            None
        }
        None => Some(Under::Nothing),
        Some(of_it) => Some(Under::OfAnObject(of_it)),
    }
}

/// Whether what the source writes may give more names than it writes.
#[derive(Clone, Copy, Debug, Default)]
struct More {
    /// The class goes where it may be given names (to a function, into a list, under another name), or is made by what may.
    to_the_class: bool,
    /// Its objects are, or serve, names that no method writes so (`setattr(self, name, …)`, `__getattr__`).
    to_an_object: bool,
}

impl More {
    fn or(self, other: More) -> More {
        More {
            to_the_class: self.to_the_class || other.to_the_class,
            to_an_object: self.to_an_object || other.to_an_object,
        }
    }
}

/// The classes that `name`, dotted where it is nested in another, may be in the module `module`: where the module defines it, and
/// where it takes it from. `None` where it may be anything else.
fn classes(module: &str, found: &Found, name: &str, modules: &Modules<'_>) -> Option<Vec<Class>> {
    let (first, nested) = name
        .split_once('.')
        .map_or((name, None), |(first, rest)| (first, Some(rest)));
    let mut waiting = vec![(module.to_owned(), found.clone(), first.to_owned())];
    let (mut met, mut all) = (BTreeSet::new(), Vec::new());
    while let Some((module, found, first)) = waiting.pop() {
        let path = source(&module, &found, modules)?;
        if !met.insert((path.clone(), first.clone())) {
            continue;
        }
        let facts = modules.any_facts_at(&path)?;
        let (defined, imports) = bound(&facts, &first)?;
        if !defined && imports.is_empty() {
            waiting.extend(starred(&module, &path, &facts, &first, modules)?);
            continue;
        }
        for import in imports {
            let import = facts.imports.get(import)?;
            let taken = import.name.clone()?;
            let inside = (module.as_str(), is_init(&path));
            let resolution = modules.resolve_in_it(inside, import, Order::default());
            waiting.push((resolution.module?, resolution.found, taken));
        }
        if defined {
            let qualname = nested.map_or(first.clone(), |nested| format!("{first}.{nested}"));
            is_a_class(&facts, &qualname).then_some(())?;
            all.push(Class {
                module,
                found,
                path,
                facts,
                qualname,
            });
        }
    }
    (!all.is_empty()).then_some(all)
}

/// What binds `name` at the top of a module: whether a class does, and the imports that do, by their index; none of both where
/// nothing of its own does. `None` where something else may.
fn bound(facts: &Facts, name: &str) -> Option<(bool, Vec<usize>)> {
    let defined = facts.defs.iter().any(|def| def.qualname == name);
    let given = facts.imported.iter().filter(|given| given.name == name);
    let imports: Vec<usize> = given.map(|given| given.import).collect();
    let assigned = facts
        .variables
        .iter()
        .any(|variable| variable.qualname == name && variable.has_value);
    let more = !defined && imports.is_empty() && is_symbol(facts, name);
    let other =
        assigned || more || defined && !is_a_class(facts, name) || is_set_elsewhere(facts, name);
    (!other).then_some((defined, imports))
}

/// The modules that give `name` by a `*` import of the module `module`; `None` where one that is not read may.
fn starred(
    module: &str,
    path: &std::path::Path,
    facts: &Facts,
    name: &str,
    modules: &Modules<'_>,
) -> Option<Vec<(String, Found, String)>> {
    let mut from = Vec::new();
    for star in facts
        .imports
        .iter()
        .filter(|import| import.name.as_deref() == Some("*"))
    {
        let resolution = modules.resolve_in_it((module, is_init(path)), star, Order::default());
        // One that only another platform has gives nothing here ([`holds`]).
        if resolution.found == Found::Stdlib {
            continue;
        }
        let given = resolution.module?;
        let is_there = holds(
            &given,
            &resolution.found,
            name,
            modules,
            &mut BTreeSet::new(),
        );
        if is_there == Some(true) {
            from.push((given, resolution.found, name.to_owned()));
        } else if is_there.is_none() && !leaves_out(&given, &resolution.found, name, modules) {
            return None;
        }
    }
    (!from.is_empty()).then_some(from)
}

/// Whether the module's `__all__` is read whole and does not list `name`: a `*` import then does not take it, whatever else the
/// module gives itself.
fn leaves_out(module: &str, found: &Found, name: &str, modules: &Modules<'_>) -> bool {
    let path = source(module, found, modules);
    let facts = path.and_then(|path| modules.any_facts_at(&path));
    facts.is_some_and(|facts| {
        let lists = |change: &AllChange| {
            change
                .names
                .as_ref()
                .is_some_and(|names| !names.iter().any(|each| each == name))
        };
        !facts.all.is_empty() && !is_set_elsewhere(&facts, "__all__") && facts.all.iter().all(lists)
    })
}

/// Whether every definition of `qualname` is a class.
fn is_a_class(facts: &Facts, qualname: &str) -> bool {
    let mut defs = facts
        .defs
        .iter()
        .filter(|def| def.qualname == qualname)
        .peekable();
    defs.peek().is_some() && defs.all(|def| matches!(def.kind, DefKind::Class { .. }))
}

/// What a class's own body says of a name.
enum Own {
    Says(OfAnObject),
    /// An annotation alone (`x: int`), which gives the class nothing.
    Annotated,
    Nothing,
}

/// What the class's own body says `attribute` is. `None` where it may be called through the class, or that is not said.
fn own(class: &Class, attribute: &str) -> Option<Own> {
    let facts = &class.facts;
    let qualname = format!("{}.{attribute}", class.qualname);
    let mut fields = facts
        .variables
        .iter()
        .filter(|variable| variable.qualname == qualname)
        .peekable();
    let annotated = fields.peek().is_some();
    let of_the_class = |annotation: &String| annotation.contains("ClassVar");
    if fields.any(|field| field.has_value || field.annotation.as_ref().is_some_and(of_the_class)) {
        return None;
    }
    let mut said = None;
    for def in facts.defs.iter().filter(|def| def.qualname == qualname) {
        said = said.max(Some(of_a_function(def, facts)?));
    }
    match said {
        Some(said) => Some(Own::Says(said)),
        None if annotated => Some(Own::Annotated),
        None => (!binds(&facts.scopes, &class.qualname, attribute)).then_some(Own::Nothing),
    }
}

/// A definition around what is read.
struct Around {
    name: String,
    is_class: bool,
}

/// The first parameter of a method, and whether the method is one of the class asked of.
#[derive(Clone)]
struct Receiver {
    name: String,
    of_the_class: bool,
}

/// What the module of a class does with the class, and with a name of its objects.
struct Stores<'a> {
    class: &'a str,
    name: &'a str,
    within: Vec<Around>,
    receiver: Option<Receiver>,
    /// `self.name = …` in a method of the class, or a slot of it.
    on_self: bool,
    /// `Class.name = …` or `cls.name = …`.
    on_the_class: bool,
    /// `other.name = …`, which is the class only where that is handed on.
    on_another: bool,
    more: More,
}

/// What the module of `class` does with it and with `name`; `None` where it may give the class itself that.
fn stored<'a>(class: &'a Class, name: &'a str, modules: &Modules<'_>) -> Option<Stores<'a>> {
    let mut stores = Stores {
        class: &class.qualname,
        name,
        within: Vec::new(),
        receiver: None,
        on_self: false,
        on_the_class: false,
        on_another: false,
        more: More::default(),
    };
    let reading = modules.resolver.reading();
    let is_read = of_its_body(reading, &class.path, modules.version, |body| {
        stores.visit_body(body);
        true
    });
    let may_be = stores.on_the_class || stores.more.to_the_class && stores.on_another;
    (is_read && !may_be).then_some(stores)
}

/// The functions that only read a class they are given, by their own names, and those that are read off something else.
const ONLY_ASK: &[&str] = &[
    "callable",
    "cast",
    "getattr",
    "hasattr",
    "hash",
    "id",
    "isinstance",
    "issubclass",
    "print",
    "repr",
    "str",
    "super",
];
const ONLY_ASK_OF: &[&str] = &["__new__", "cast", "format"];

impl Stores<'_> {
    /// Whether what is read is in the body of the class, at any depth.
    fn in_the_class(&self) -> bool {
        let mut names = self.class.split('.');
        let mut around = self.within.iter();
        names.all(|name| {
            around
                .next()
                .is_some_and(|around| around.is_class && around.name == name)
        })
    }

    fn is_receiver(&self, expression: &Expr, of_the_class: bool) -> bool {
        let Expr::Name(name) = expression else {
            return false;
        };
        let receiver = self.receiver.as_ref();
        receiver.is_some_and(|it| it.name == name.id.as_str() && it.of_the_class == of_the_class)
    }

    /// Whether `expression` is the class: by its name, as the first parameter of a class method, or as the class of an object of
    /// it (`type(self)`).
    fn is_the_class(&self, expression: &Expr) -> bool {
        match expression {
            Expr::Name(name) if name.id == "self" => false,
            Expr::Name(name) => {
                self.class.rsplit('.').next() == Some(name.id.as_str())
                    || name.id == "__class__" && self.in_the_class()
                    || self.is_receiver(expression, true)
            }
            _ => object_of(expression).is_some_and(|object| self.is_receiver(object, true)),
        }
    }

    /// Whether `expression` is an object of the class, or the class, as its own methods write it.
    fn is_its_own(&self, expression: Option<&Expr>) -> bool {
        expression.is_some_and(|it| self.is_the_class(it) || self.is_receiver(it, true))
    }

    /// Reads what is in `expression`, which has only been asked of or called where it is the class itself.
    fn visit_below(&mut self, expression: &Expr) {
        if !self.is_the_class(expression) {
            self.visit_expr(expression);
        }
    }

    /// Reads what is in `expression`, what only reads the class it is given, by itself or in a tuple.
    fn visit_asked(&mut self, expression: &Expr) {
        match expression {
            Expr::Tuple(tuple) => tuple.elts.iter().for_each(|each| self.visit_asked(each)),
            _ => self.visit_below(expression),
        }
    }
}

/// The `x` of `type(x)` and of `x.__class__`.
fn object_of(expression: &Expr) -> Option<&Expr> {
    match expression {
        Expr::Attribute(attribute) if attribute.attr.as_str() == "__class__" => {
            Some(&attribute.value)
        }
        Expr::Call(call) if matches!(&*call.func, Expr::Name(name) if name.id == "type") => {
            match &*call.arguments.args {
                [object] => Some(object),
                _ => None,
            }
        }
        _ => None,
    }
}

impl<'a> Visitor<'a> for Stores<'_> {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        let (name, parameters) = match statement {
            Stmt::ClassDef(class) => (&class.name, None),
            Stmt::FunctionDef(function) => (&function.name, Some(&function.parameters)),
            Stmt::Assign(assign) => {
                let is_slots =
                    |target: &Expr| matches!(target, Expr::Name(name) if name.id == "__slots__");
                let here =
                    self.within.len() == self.class.split('.').count() && self.in_the_class();
                if here && assign.targets.iter().any(is_slots) {
                    let mut slots = Texts::default();
                    slots.visit_expr(&assign.value);
                    self.on_self |= slots.texts.iter().any(|slot| slot == self.name);
                    self.more.to_an_object |= slots.more;
                }
                return walk_stmt(self, statement);
            }
            Stmt::Raise(raise) => {
                let raised = [&raise.exc, &raise.cause].into_iter().flatten();
                return raised.for_each(|raised| self.visit_below(raised));
            }
            _ => return walk_stmt(self, statement),
        };
        let kept = self.receiver.clone();
        if self.within.last().is_some_and(|around| around.is_class) {
            let first = parameters.and_then(|all| all.iter_non_variadic_params().next());
            let of_the_class =
                self.within.len() == self.class.split('.').count() && self.in_the_class();
            self.receiver = first.map(|first| Receiver {
                name: first.name().to_string(),
                of_the_class,
            });
        }
        let is_class = parameters.is_none();
        self.within.push(Around {
            name: name.to_string(),
            is_class,
        });
        if let Stmt::ClassDef(class) = statement {
            let decorators = class.decorator_list.iter();
            decorators.for_each(|decorator| self.visit_expr(&decorator.expression));
            let bases = class.arguments.iter().flat_map(|given| &given.args);
            bases.for_each(|base| self.visit_below(base));
            self.visit_body(&class.body);
        } else {
            walk_stmt(self, statement);
        }
        self.within.pop();
        self.receiver = kept;
    }

    fn visit_annotation(&mut self, _: &'a Expr) {}

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(handler) = handler;
        self.visit_body(&handler.body);
    }

    fn visit_expr(&mut self, expression: &'a Expr) {
        match expression {
            Expr::Attribute(attribute) if attribute.attr.as_str() != "__class__" => {
                let on = &*attribute.value;
                if attribute.attr.as_str() == self.name && attribute.ctx == ExprContext::Store {
                    let on_the_class = self.is_the_class(on) || object_of(on).is_some();
                    let on_self = self.is_receiver(on, true);
                    self.on_the_class |= on_the_class;
                    self.on_self |= on_self && !on_the_class;
                    self.on_another |= !on_the_class && !on_self && !self.is_receiver(on, false);
                }
                self.more.to_an_object |= match attribute.attr.as_str() {
                    "__dict__" => self.is_its_own(Some(on)),
                    "__setattr__" => self.in_the_class(),
                    _ => false,
                };
                self.visit_below(on);
            }
            _ if self.is_the_class(expression) => self.more.to_the_class = true,
            Expr::Call(call) => {
                let (called, only_asks) = match &*call.func {
                    Expr::Name(name) => (name.id.as_str(), ONLY_ASK),
                    Expr::Attribute(attribute) => (attribute.attr.as_str(), ONLY_ASK_OF),
                    _ => ("", ONLY_ASK),
                };
                self.more.to_an_object |= match called {
                    "setattr" | "vars" => self.is_its_own(call.arguments.args.first()),
                    "exec" | "eval" => self.in_the_class(),
                    _ => false,
                };
                self.visit_below(&call.func);
                if only_asks.contains(&called) {
                    let keywords = call.arguments.keywords.iter().map(|keyword| &keyword.value);
                    let given = call.arguments.args.iter().chain(keywords);
                    given.for_each(|each| self.visit_asked(each));
                } else {
                    self.visit_arguments(&call.arguments);
                }
            }
            Expr::Compare(compare) => {
                compare
                    .operands
                    .iter()
                    .for_each(|each| self.visit_below(each));
            }
            // `"%s" % (type(self), name)`.
            Expr::BinOp(operation) if operation.op == Operator::Mod => {
                self.visit_asked(&operation.left);
                self.visit_asked(&operation.right);
            }
            Expr::Subscript(subscript) => {
                self.visit_below(&subscript.value);
                self.visit_expr(&subscript.slice);
            }
            _ => walk_expr(self, expression),
        }
    }
}

/// The texts of `__slots__`, and whether it may hold others.
#[derive(Default)]
struct Texts {
    texts: Vec<String>,
    more: bool,
}

impl<'a> Visitor<'a> for Texts {
    fn visit_expr(&mut self, expression: &'a Expr) {
        match expression {
            Expr::StringLiteral(text) => self.texts.push(text.value.to_str().to_owned()),
            Expr::Tuple(_) | Expr::List(_) | Expr::Set(_) | Expr::Dict(_) => {
                walk_expr(self, expression)
            }
            _ => self.more = true,
        }
    }
}

/// What `class` itself says of more names than its source writes: a `__getattr__`, a metaclass but `abc.ABCMeta`, a decorator that
/// nobody knows, and an `__init_subclass__` above it.
fn more_of(class: &Class) -> More {
    let facts = &class.facts;
    let has = |name: &str| {
        facts
            .defs
            .iter()
            .any(|def| def.qualname == format!("{}.{name}", class.qualname))
    };
    let known = |read: Option<&Reference>, known: &[&str]| {
        read.and_then(|read| read.resolved.qualified.as_deref())
            .is_some_and(|name| known.contains(&name))
    };
    let mut written = facts
        .defs
        .iter()
        .filter(|def| def.qualname == class.qualname);
    let is_plain = written.all(|def| {
        let mut decorators = def.decorator_names.iter();
        let DefKind::Class { bases, base_names } = &def.kind else {
            return false;
        };
        let mut keywords = bases.iter().skip(base_names.len());
        decorators.all(|name| {
            known(
                name.as_ref().and_then(|name| reference_at(facts, name)),
                LEAVE_A_CLASS,
            )
        }) && keywords.all(|keyword| {
            let metaclass = keyword.strip_prefix("metaclass=");
            known(
                metaclass.and_then(|name| below(def, name, facts)),
                &["abc.ABCMeta"],
            )
        })
    });
    More {
        to_the_class: !is_plain || has("__init_subclass__"),
        to_an_object: has("__getattr__") || has("__getattribute__"),
    }
}

/// Whether the scope of the class `qualname` binds `name`, by whatever does.
fn binds(module: &Scope, qualname: &str, name: &str) -> bool {
    let mut scopes = vec![module];
    for part in qualname.split('.') {
        scopes = scopes
            .iter()
            .flat_map(|scope| &scope.children)
            .filter(|scope| scope.name == part)
            .collect();
    }
    let bound = |flag: &&str| matches!(*flag, "assigned" | "imported");
    let mut symbols = scopes.iter().flat_map(|scope| &scope.symbols);
    symbols.any(|symbol| symbol.name == name && symbol.flags.iter().any(bound))
}

/// What a function in a class's body is of its objects: a method, where its first parameter is named `self` and each decorator is
/// one that leaves it so. A metaclass's `cls`, and a parameter of any other name, do not say it: `LexerMeta` of `pygments` makes
/// `analyse_text(text)` a static method.
fn of_a_function(def: &Def, facts: &Facts) -> Option<OfAnObject> {
    let DefKind::Function { params, .. } = &def.kind else {
        return None;
    };
    let first = params.first()?;
    let positional = matches!(
        first.kind,
        ParamKind::PositionalOnly | ParamKind::Positional
    );
    if first.name != "self" || !positional {
        return None;
    }
    let mut said = OfAnObject::Method;
    for name in &def.decorator_names {
        let name = name.as_ref()?;
        // `@size.setter`, of the property above it.
        if matches!(name.parts.as_slice(), [_, last] if matches!(last.as_str(), "setter" | "getter" | "deleter"))
        {
            said = OfAnObject::Property;
            continue;
        }
        let read = reference_at(facts, name)?;
        let known = read
            .resolved
            .qualified
            .as_deref()
            .filter(|_| read.resolved.declined.is_none())?;
        if MAKE_A_PROPERTY.contains(&known) {
            said = OfAnObject::Property;
        } else if !LEAVE_A_METHOD.contains(&known) {
            return None;
        }
    }
    Some(said)
}

/// The classes a class takes its names from; `None` where one of them is not read.
fn bases(class: &Class, modules: &Modules<'_>) -> Option<Vec<Class>> {
    // What the bases of a nested class name, the class around it may say.
    if class.qualname.contains('.') {
        return None;
    }
    let facts = &class.facts;
    let mut all = Vec::new();
    for def in facts
        .defs
        .iter()
        .filter(|def| def.qualname == class.qualname)
    {
        let DefKind::Class { bases, base_names } = &def.kind else {
            return None;
        };
        for (at, name) in base_names.iter().enumerate() {
            let read = match name {
                Some(name) => reference_at(facts, name)?,
                None => below(def, bases.get(at)?.split_once('[')?.0, facts)?,
            };
            let qualified = read.resolved.qualified.as_deref();
            if qualified.is_some_and(|name| GIVE_NOTHING.contains(&name)) {
                continue;
            }
            all.extend(named(class, &read.parts, modules)?);
        }
    }
    Some(all)
}

/// The first read of `name` from the line of `def` on: of what the class's facts write and do not place, as `Base` of the base
/// `Base[T]` and a metaclass.
fn below<'f>(def: &Def, name: &str, facts: &'f Facts) -> Option<&'f Reference> {
    let mut reads = facts.references.iter().filter(|read| read.line >= def.line);
    reads.find(|read| read.name == name)
}

/// The classes that `parts`, a dotted name in the module of `class`, may be: under what the module defines, or under a module that it
/// imports, by a relative import too.
fn named(class: &Class, parts: &[String], modules: &Modules<'_>) -> Option<Vec<Class>> {
    let (first, rest) = parts.split_first()?;
    let (defined, imports) = bound(&class.facts, first)?;
    if rest.is_empty() || defined || imports.is_empty() {
        return classes(&class.module, &class.found, &parts.join("."), modules);
    }
    let rest = rest.join(".");
    let mut all = Vec::new();
    for import in imports {
        let import = class.facts.imports.get(import)?;
        all.extend(match (&import.name, &import.module) {
            (None, Some(module)) if import.asname.is_some() => {
                by_name(&format!("{module}.{rest}"), modules)?
            }
            (None, _) => by_name(&parts.join("."), modules)?,
            (Some(taken), _) => {
                let inside = (class.module.as_str(), is_init(&class.path));
                let resolution = modules.resolve_in_it(inside, import, Order::default());
                let module = resolution.module?;
                match resolution.submodule {
                    Some(it) => classes(&format!("{module}.{taken}"), &it.found, &rest, modules)?,
                    None => classes(
                        &module,
                        &resolution.found,
                        &format!("{taken}.{rest}"),
                        modules,
                    )?,
                }
            }
        });
    }
    Some(all)
}

/// The classes a whole dotted name may be: the longest module of it, and what is under that.
fn by_name(name: &str, modules: &Modules<'_>) -> Option<Vec<Class>> {
    let (module, found) = prefixes(name)
        .map(|module| (module, modules.find_named(module)))
        .find(|(_, found)| *found != Found::NotFound)?;
    let inside = name.get(module.len() + 1..)?;
    classes(module, &found, inside, modules)
}

#[cfg(test)]
mod tests;
