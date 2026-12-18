//! What a module of the project binds at its top level, as its source says it, for what an import from it
//! names ([`crate::modules`]): `from m import x` names the submodule `m.x` only where `m` binds no `x` of its
//! own, and nothing at all where there is neither; `from m import *` names the submodules that `m` lists or
//! imports.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_except_handler, walk_stmt};
use ruff_python_ast::{ExceptHandler, Expr, Stmt};

use crate::PyVersion;
use crate::facts::{AllChange, Facts, Import, ImportKind, bound_names};
use crate::modules::{Modules, Other, Place, Thing, Written};
use crate::resolve::{Found, ImportResolution, ModuleOrigin, Order, absolute_from};

/// Whether a module binds a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Binds {
    Yes,
    No,
    /// Only imports of the submodule of that name bind it.
    Itself,
    /// Only the module's own `__getattr__` may give it, as its `__all__` lists it or not.
    Served {
        listed: bool,
    },
    Unknown,
}

impl Binds {
    /// Whether the module binds it, where no module of that name is found: what its `__getattr__` serves is one of its
    /// names where it lists it, and is not known where it does not.
    pub(crate) fn bound(self) -> Binds {
        match self {
            Binds::Served { listed: true } => Binds::Yes,
            Binds::Served { listed: false } => Binds::Unknown,
            held => held,
        }
    }
}

/// What Python gives every module, whatever its source binds: `dir(types.ModuleType)`, and what the import
/// system sets.
pub(crate) const OF_EVERY_MODULE: &[&str] = &[
    "__annotate__",
    "__annotations__",
    "__builtins__",
    "__cached__",
    "__class__",
    "__delattr__",
    "__dict__",
    "__dir__",
    "__doc__",
    "__eq__",
    "__file__",
    "__format__",
    "__ge__",
    "__getattribute__",
    "__getstate__",
    "__gt__",
    "__hash__",
    "__init__",
    "__init_subclass__",
    "__le__",
    "__loader__",
    "__lt__",
    "__name__",
    "__ne__",
    "__new__",
    "__package__",
    "__path__",
    "__reduce__",
    "__reduce_ex__",
    "__repr__",
    "__setattr__",
    "__sizeof__",
    "__spec__",
    "__str__",
    "__subclasshook__",
];

impl Modules<'_> {
    /// What `from package import *` takes of the package's modules: those its `__all__` names, or, where it
    /// has none, those its `__init__` imports; and any of them where that is not read.
    pub(crate) fn starred(
        &self,
        written: Written<'_>,
        module: &str,
        package: &Found,
    ) -> Vec<Other> {
        let order = written.order;
        let Found::File { path, .. } = package else {
            return Vec::new();
        };
        let (names, any_other) = match self.facts_at(path) {
            None => (Vec::new(), true),
            // Bound by what is not read as a change of it: a tuple's target, a loop's, a function's `global`.
            Some(facts) if binds_all_unread(&facts) => (Vec::new(), true),
            Some(facts) if !facts.all.is_empty() => (
                facts
                    .all
                    .iter()
                    .flat_map(|change| change.names.clone().unwrap_or_default())
                    .collect(),
                facts.all.iter().any(|change| change.names.is_none()),
            ),
            Some(facts) => self.imported_of_its_own(module, &facts, order),
        };
        let mut taken = BTreeSet::new();
        let mut things: Vec<Other> = names
            .iter()
            .filter(|name| taken.insert((*name).clone()))
            .flat_map(|name| {
                let submodule = self.resolver.find_in(&format!("{module}.{name}"), order);
                self.named_from(written, module, package, name, Some(&submodule))
            })
            .collect();
        if any_other {
            // A name that starts with an underscore is taken only where `__all__` lists it.
            let listed = self
                .facts_at(path)
                .is_none_or(|facts| !facts.all.is_empty());
            let modules = self.resolver.children(package);
            let others = modules
                .iter()
                .filter(|name| !taken.contains(*name) && (listed || !name.starts_with('_')));
            things.push(Other::either(Thing::May {
                modules: others
                    .map(|name| format!("{module}.{name}"))
                    .filter_map(|name| match self.resolver.find_in(&name, order) {
                        found @ (Found::File { .. } | Found::Namespace { .. }) => Some(self.imported(written, &name, &found)),
                        _ => None,
                    })
                    .collect(),
                why: format!(
                    "which modules of `{module}` a `*` import takes is not read from its `__init__`; import each by name"
                ),
            }));
        }
        things
    }

    /// What `import`, written in the module `inside` (its name, and whether it is a package), names.
    pub(crate) fn resolve_in_it(
        &self,
        inside: (&str, bool),
        import: &Import,
        order: Order,
    ) -> ImportResolution {
        let (module, name) = (import.module.as_deref(), import.name.as_deref());
        self.resolver
            .resolve_inside(order, inside, import.level, module, name)
    }

    /// The public submodules of the package `module` that its `__init__` imports, for
    /// Python binds each in the package; and whether any other of them may be loaded by then, by a module of
    /// the project that the `__init__` imports.
    fn imported_of_its_own(
        &self,
        module: &str,
        facts: &Facts,
        order: Order,
    ) -> (Vec<String>, bool) {
        let inside = format!("{module}.");
        let runs = |import: &&Import| !import.context.function && !import.context.type_checking;
        let (mut names, mut runs_more) = (Vec::new(), false);
        for import in facts.imports.iter().filter(runs) {
            let resolution = self.resolve_in_it((module, true), import, order);
            let submodule = resolution.submodule.as_deref();
            for each in std::iter::once(&resolution).chain(submodule) {
                let placed = matches!(each.found, Found::File { .. } | Found::Namespace { .. });
                let Some(full) = each.module.as_deref().filter(|_| placed) else {
                    continue;
                };
                let ours =
                    |place: &Rc<Place>| matches!(place.owner, None | Some(ModuleOrigin::Project));
                runs_more |=
                    full != module && self.module(full, &each.found).places.iter().any(ours);
                let name = full
                    .strip_prefix(&inside)
                    .and_then(|rest| rest.split('.').next());
                names.extend(
                    name.filter(|name| !name.starts_with('_'))
                        .map(str::to_owned),
                );
            }
        }
        (names, runs_more)
    }

    /// Whether the module `module`, whose source is at `path`, binds `name` at its top level, as the scopes
    /// read it: a `*` import of a module that is read binds what that gives.
    /// What a module imports from itself is there only where it bound it above, but in a function's body.
    pub(crate) fn binds(
        &self,
        written: Written<'_>,
        module: &str,
        path: &Path,
        name: &str,
    ) -> Binds {
        let mut starred = BTreeSet::from([path.to_path_buf()]);
        self.binds_past(written, module, path, name, &mut starred, false)
    }

    /// What `binds` says, or, with `as_star`, what `from module import *` gives. The `*` imports are followed one module after
    /// the other, the first that gives the name deciding, with what waits on the heap: a chain of them can be of any length.
    fn binds_past(
        &self,
        written: Written<'_>,
        module: &str,
        path: &Path,
        name: &str,
        starred: &mut BTreeSet<PathBuf>,
        as_star: bool,
    ) -> Binds {
        let mut waiting: Vec<Box<Starring>> = Vec::new();
        let mut given = match self.start(written, module, path, name, as_star) {
            Started::Said(binds) => return binds,
            Started::Known(binds) => return binds,
            Started::Stars(starring) => {
                waiting.push(starring);
                None
            }
        };
        while let Some(top) = waiting.last_mut() {
            let held = match given.take() {
                // What the last `*` import gave decides, but where it gives nothing.
                Some(Binds::No) | None => match top.stars.get(top.next).cloned() {
                    None => Some(Self::unstarred(top, name)),
                    Some((Some(module), Found::File { path, .. })) => {
                        top.next += 1;
                        if starred.insert(path.clone()) {
                            if self.runs(written, &path) {
                                // What the asking module's own file says turns on the import that asks.
                                waiting.iter_mut().for_each(|starring| starring.cut = true);
                            }
                            match self.start(written, &module, &path, name, true) {
                                Started::Said(binds) | Started::Known(binds) => given = Some(binds),
                                Started::Stars(starring) => waiting.push(starring),
                            }
                        } else {
                            // Met before: what waits on it is cut short, and is not kept.
                            waiting.iter_mut().for_each(|starring| starring.cut = true);
                        }
                        None
                    }
                    Some((Some(module), Found::Namespace { .. })) => {
                        top.next += 1;
                        self.may_be_loaded(&module, name, written.order)
                            .then_some(Binds::Unknown)
                    }
                    Some(_) => Some(Binds::Unknown),
                },
                held => held,
            };
            if let Some(held) = held
                && let Some(done) = waiting.pop()
            {
                let held = self.as_starred(&done, held, name, written.order);
                if !done.cut {
                    self.star_said.borrow_mut().insert(done.asking, held);
                }
                given = Some(held);
            }
        }
        given.unwrap_or(Binds::Unknown)
    }

    /// What a module says of `name` before its `*` imports are asked, or the `*` imports to ask.
    fn start(
        &self,
        written: Written<'_>,
        module: &str,
        path: &Path,
        name: &str,
        as_star: bool,
    ) -> Started {
        if !as_star && OF_EVERY_MODULE.contains(&name) {
            return Started::Said(Binds::Yes);
        }
        let Some(facts) = self.facts_at(path) else {
            return Started::Said(Binds::Unknown);
        };
        if as_star {
            if binds_all_unread(&facts) {
                return Started::Said(Binds::Unknown);
            }
            if !facts.all.is_empty() {
                let listed = facts.all.iter().any(|change| lists(change, name));
                return Started::Said(
                    match facts.all.iter().all(|change| change.names.is_some()) {
                        _ if listed => Binds::Yes,
                        true => Binds::No,
                        false => Binds::Unknown,
                    },
                );
            }
            if name.starts_with('_') {
                return Started::Said(Binds::No);
            }
        }
        let order = written.order;
        let running = self.runs(written, path);
        let above = running.then_some(written.import.line);
        // What is kept is what the module says by itself, whoever asks: the asking module's own file, which is read only above the
        // import that asks, is never kept, and nor is anything that waited on it (`Started::Running`).
        let asking = (
            path.to_path_buf(),
            module.to_owned(),
            name.to_owned(),
            order,
            as_star,
        );
        if let (false, Some(known)) = (running, self.star_said.borrow().get(&asking)) {
            return Started::Known(*known);
        }
        let starring = |stars: Vec<(Option<String>, Found)>, itself: bool| {
            Box::new(Starring {
                asking: asking.clone(),
                cut: running,
                module: module.to_owned(),
                facts: facts.clone(),
                above,
                itself,
                stars,
                next: 0,
                as_star,
            })
        };
        if OF_EVERY_MODULE.contains(&name) {
            return Started::Said(Binds::Yes);
        }
        let submodule = format!("{module}.{name}");
        let is_init = path
            .file_name()
            .is_some_and(|file| file.to_string_lossy().starts_with("__init__."));
        let itself_is = (module, is_init);
        let is_above = |line: usize| above.is_none_or(|above| line < above);
        let imports = || {
            let runs = |import: &&Import| !import.context.function && is_above(import.line);
            facts.imports.iter().filter(runs)
        };
        let (mut itself, mut broken) = (false, false);
        let mut said = None;
        for import in imports() {
            if bound_by(import) != Some(name) {
                continue;
            }
            let resolution = self.resolve_in_it(itself_is, import, order);
            let names = match (import.kind, &import.asname) {
                (ImportKind::From, _) => resolution
                    .submodule
                    .as_ref()
                    .and_then(|found| found.module.clone()),
                (ImportKind::Import, Some(_)) => resolution.module.clone(),
                (ImportKind::Import, None) => None,
            };
            if names.as_deref() == Some(&submodule) {
                itself = true;
            } else if import.name.as_deref() == Some(name)
                && resolution.module.as_deref() == Some(module)
            {
                // `from . import x`, where there is no `x`: it raises, and binds nothing.
                broken = true;
            } else {
                said = Some(Binds::Yes);
                break;
            }
        }
        match binds_otherwise(&facts, name, above) {
            _ if said.is_some() => {}
            Some(true) => said = Some(Binds::Yes),
            // Bound by what the facts do not list (a `for`, a `with`), but not by an annotation alone.
            None if !itself && !broken => said = Some(Binds::Yes),
            _ => {}
        }
        if let Some(said) = said {
            return Started::Said(self.as_starred(
                &starring(Vec::new(), itself),
                said,
                name,
                order,
            ));
        }
        let stars = imports().filter(|import| import.name.as_deref() == Some("*"));
        let stars = stars.map(|star| {
            let resolution = self.resolve_in_it(itself_is, star, order);
            (resolution.module, resolution.found)
        });
        Started::Stars(starring(stars.collect(), itself))
    }

    /// Whether the module at `path` is the one whose import asks, and is running as it asks: it has then only what is above.
    fn runs(&self, written: Written<'_>, path: &Path) -> bool {
        !written.import.context.function
            && self.place(path, false).file == self.place(written.file, false).file
    }

    /// What a module whose `*` imports give `name` nothing says of it.
    fn unstarred(starring: &Starring, name: &str) -> Binds {
        let facts = &starring.facts;
        // What runs in the module itself has it only once it is defined.
        let serves = match starring.above {
            None => is_symbol(facts, "__getattr__"),
            Some(_) => binds_otherwise(facts, "__getattr__", starring.above) == Some(true),
        };
        if starring.itself {
            // Bound by now, so nothing is asked of a `__getattr__`.
            Binds::Itself
        } else if serves {
            // It answers for any name: those the module lists, and what others is not read.
            Binds::Served {
                listed: facts.all.iter().any(|change| lists(change, name)),
            }
        } else {
            Binds::No
        }
    }

    /// What a module said of `name`, as a `*` import of it gives that where it was asked as one.
    fn as_starred(&self, starring: &Starring, held: Binds, name: &str, order: Order) -> Binds {
        if !starring.as_star {
            return held;
        }
        match held.bound() {
            Binds::Itself => Binds::Yes,
            Binds::No if self.may_be_loaded(&starring.module, name, order) => Binds::Unknown,
            held => held,
        }
    }

    /// Whether the package `module` holds a module `name`: Python binds it in the package once anything loads
    /// it, so a `*` import may take it, and whether it does is not known.
    fn may_be_loaded(&self, module: &str, name: &str, order: Order) -> bool {
        let found = self.resolver.find_in(&format!("{module}.{name}"), order);
        matches!(found, Found::File { .. } | Found::Namespace { .. })
    }

    /// Whether `from module import *` binds `name`.
    pub(crate) fn star_binds(
        &self,
        written: Written<'_>,
        module: &str,
        path: &Path,
        name: &str,
    ) -> Binds {
        let mut starred = BTreeSet::from([path.to_path_buf()]);
        self.binds_past(written, module, path, name, &mut starred, true)
    }
}

/// What a module is asked, and all that its answer reads but the modules it was asked of before: its file and its name (which
/// its relative `*` imports are read by), the name asked, the order of the roots, and whether as a `*` import of it.
///
/// Why a kept answer is the one the question would get afresh, whatever was asked before: only an answer whose walk met no
/// module twice is kept (a module met again is read as giving nothing, which turns on the order of the walk, so all that waits
/// on it is `cut`), and none that read the asking module's own file (that turns on the import that asks). What is left reads
/// the files alone, which do not change while a project is judged.
pub(crate) type Asking = (PathBuf, String, String, Order, bool);

/// A module whose `*` imports are being asked for a name.
struct Starring {
    asking: Asking,
    /// Whether a module met before was passed over, so that the answer is not kept.
    cut: bool,
    module: String,
    facts: Rc<Facts>,
    above: Option<usize>,
    /// Whether only imports of the submodule of that name bind it.
    itself: bool,
    stars: Vec<(Option<String>, Found)>,
    /// The next of them to ask.
    next: usize,
    /// Whether it is asked as a `*` import of it.
    as_star: bool,
}

/// What a module says before its `*` imports are asked.
enum Started {
    Said(Binds),
    /// Kept from before.
    Known(Binds),
    Stars(Box<Starring>),
}

/// The name an import binds where it is written.
pub(crate) fn bound_by(import: &Import) -> Option<&str> {
    let name = match import.kind {
        ImportKind::From => import.name.as_deref().filter(|name| *name != "*"),
        ImportKind::Import => import
            .module
            .as_deref()
            .and_then(|module| module.split('.').next()),
    };
    import.asname.as_deref().or(name)
}

/// Whether a change of `__all__` lists `name`.
fn lists(change: &AllChange, name: &str) -> bool {
    let names = change.names.as_ref();
    names.is_some_and(|names| names.iter().any(|listed| listed == name))
}

/// Whether the module binds `__all__` by something the facts do not read as a change of it.
pub(crate) fn binds_all_unread(facts: &Facts) -> bool {
    let bound = is_symbol(facts, "__all__") || set_in_a_function(&facts.scopes, "__all__");
    bound && facts.all.is_empty()
}

/// Whether the module's scope has a symbol `name` that something in it assigns or imports.
pub(crate) fn is_symbol(facts: &Facts, name: &str) -> bool {
    let bound = |flag: &&str| matches!(*flag, "assigned" | "imported");
    facts
        .scopes
        .symbols
        .iter()
        .any(|symbol| symbol.name == name && symbol.flags.iter().any(bound))
}

/// Whether the module binds `name` by something that is no import: a definition, an assignment, a
/// function's `global`. `None` where its scope has the name bound by what the facts do not list.
/// `above`: only what is written above this line, where its scope says nothing.
fn binds_otherwise(facts: &Facts, name: &str, above: Option<usize>) -> Option<bool> {
    let is_above = |line: usize| above.is_none_or(|above| line < above);
    let mut variables = facts
        .variables
        .iter()
        .filter(|variable| variable.qualname == name && is_above(variable.line))
        .peekable();
    let annotated = variables.peek().is_some();
    if variables.any(|variable| variable.has_value)
        || facts
            .defs
            .iter()
            .any(|def| def.qualname == name && is_above(def.line))
        || facts
            .type_aliases
            .iter()
            .any(|alias| alias.name == name && is_above(alias.line))
        || above.is_none() && is_set_elsewhere(facts, name)
    {
        return Some(true);
    }
    if above.is_none() && is_symbol(facts, name) && !annotated {
        return None;
    }
    Some(false)
}

/// Whether the module's `name` is bound by what is not the module's own code: a function that declares it global, or a
/// `:=` in a comprehension at its top, which its table says is declared global where no scope of it declares so.
pub(crate) fn is_set_elsewhere(facts: &Facts, name: &str) -> bool {
    fn declares(scope: &crate::scopes::Scope, name: &str) -> bool {
        let declared = |symbol: &crate::scopes::Symbol| {
            symbol.name == name && symbol.flags.contains(&"declared_global")
        };
        scope.symbols.iter().any(declared)
    }
    fn within(scope: &crate::scopes::Scope, name: &str) -> bool {
        let inner = scope.children.iter();
        inner
            .clone()
            .any(|scope| declares(scope, name) || within(scope, name))
    }
    set_in_a_function(&facts.scopes, name)
        || declares(&facts.scopes, name) && !within(&facts.scopes, name)
}

/// Whether a function in `scope` declares `name` global and binds it.
fn set_in_a_function(scope: &crate::scopes::Scope, name: &str) -> bool {
    scope.children.iter().any(|scope| {
        let has = |flags: &[&str], flag: &str| flags.contains(&flag);
        let sets = |symbol: &crate::scopes::Symbol| {
            let flags = symbol.flags.as_slice();
            symbol.name == name
                && has(flags, "declared_global")
                && (has(flags, "assigned") || has(flags, "imported"))
        };
        scope.symbols.iter().any(sets) || set_in_a_function(scope, name)
    })
}

/// Whether the `__init__` at `path`, of the package `package`, binds `name` by a statement that runs whenever it
/// does, one of the module's own body, under no `if`, `try` or other block; and nothing in it may unbind it again.
/// An import of the package's own submodule of that name is no other binding: it is the module itself.
pub(crate) fn always_binds(path: &Path, package: &str, name: &str, version: PyVersion) -> bool {
    let source = std::fs::read_to_string(path).unwrap_or_default();
    let Ok(parsed) = crate::module(&source, version) else {
        return false;
    };
    let body = &parsed.syntax().body;
    let mut unbinds = Unbinds {
        name,
        of_the_module: true,
        found: false,
    };
    unbinds.visit_body(body);
    !unbinds.found && body.iter().any(|stmt| binds_here(stmt, package, name))
}

/// Whether `statement` itself, in the `__init__` of `package`, binds `name` to something that is not the submodule
/// of that name.
fn binds_here(statement: &Stmt, package: &str, name: &str) -> bool {
    let itself = format!("{package}.{name}");
    let is_it = |target: &Expr| {
        let mut names = Vec::new();
        bound_names(target, &mut names);
        names.iter().any(|bound| bound.id == name)
    };
    match statement {
        Stmt::Import(import) => import.names.iter().any(|alias| match &alias.asname {
            Some(asname) => asname == name && alias.name != itself,
            None => alias.name.split('.').next() == Some(name),
        }),
        Stmt::ImportFrom(import) => {
            let module = import.module.as_deref();
            let module = absolute_from(package, import.level, module).unwrap_or_default();
            import.names.iter().any(|alias| {
                alias.asname.as_ref().unwrap_or(&alias.name) == name
                    && format!("{module}.{}", alias.name) != itself
            })
        }
        Stmt::FunctionDef(def) => def.name.as_str() == name,
        Stmt::ClassDef(def) => def.name.as_str() == name,
        Stmt::Assign(assign) => assign.targets.iter().any(is_it),
        Stmt::AnnAssign(assign) => assign.value.is_some() && is_it(&assign.target),
        _ => false,
    }
}

/// Looks for what takes a name of the module away again: a `del` of it, or an `except … as` it, whose end unbinds
/// it; in a function or a class, only where that says the name is `global`, for else it is its own.
struct Unbinds<'a> {
    name: &'a str,
    of_the_module: bool,
    found: bool,
}

/// Looks for a `global` of a name in one scope.
struct SaysGlobal<'a> {
    name: &'a str,
    found: bool,
}

impl<'a> StatementVisitor<'a> for SaysGlobal<'_> {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::Global(global) => self.found |= global.names.iter().any(|name| name == self.name),
            // Another scope says it for itself.
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
            _ => walk_stmt(self, statement),
        }
    }
}

impl<'a> StatementVisitor<'a> for Unbinds<'_> {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        let inner = match statement {
            Stmt::FunctionDef(function) => Some(&function.body),
            Stmt::ClassDef(class) => Some(&class.body),
            _ => None,
        };
        if let Some(body) = inner {
            let mut says = SaysGlobal {
                name: self.name,
                found: false,
            };
            says.visit_body(body);
            let around = std::mem::replace(&mut self.of_the_module, says.found);
            self.visit_body(body);
            self.of_the_module = around;
            return;
        }
        if let Stmt::Delete(delete) = statement {
            let mut names = Vec::new();
            for target in &delete.targets {
                bound_names(target, &mut names);
            }
            let is_it = names.iter().any(|deleted| deleted.id == self.name);
            self.found |= self.of_the_module && is_it;
        }
        walk_stmt(self, statement);
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(caught) = handler;
        self.found |= self.of_the_module && caught.name.as_deref() == Some(self.name);
        walk_except_handler(self, handler);
    }
}
