//! What a module of the project binds at its top level, as its source says it, for what an import from it
//! names ([`crate::modules`]): `from m import x` names the submodule `m.x` only where `m` binds no `x` of its
//! own, and nothing at all where there is neither; `from m import *` names the submodules that `m` lists or
//! imports.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_except_handler, walk_stmt};
use ruff_python_ast::{Alias, ExceptHandler, Expr, Stmt, StmtTry};
use ruff_source_file::LineIndex;
use ruff_text_size::Ranged;

use crate::PyVersion;
use crate::defined::may_add;
use crate::facts::{AllChange, Def, DefKind, Facts, Import, ImportKind, Store, bound_names};
use crate::modules::{Modules, Other, Place, Thing, Written};
use crate::resolve::{Found, ImportResolution, ModuleOrigin, Order, absolute_from};
use crate::scopes::Binder;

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
            if import.level > 0 && sets_own_package(facts) {
                // Read from the package the `__init__` sets for itself: any module of it may be imported (bug 0843).
                runs_more = true;
                continue;
            }
            let resolution = self.resolve_in_it((module, true), import, order);
            let submodule = resolution.submodule.as_deref();
            for each in std::iter::once(&resolution).chain(submodule) {
                let placed = matches!(each.found, Found::File { .. } | Found::Namespace { .. });
                let Some(full) = each.module.as_deref().filter(|_| placed) else {
                    continue;
                };
                let ours =
                    |place: &Arc<Place>| matches!(place.owner, None | Some(ModuleOrigin::Project));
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
        let mut met = Met::of(path);
        self.binds_past(written, module, path, name, &mut met, (false, false))
    }

    /// What `from module import name` takes of what the module binds by `name`: what [`Modules::binds`] says, but not known where
    /// the module binds it by its own statements only on some ways through it, under a condition or taken away again, so that
    /// the import takes it or raises (bug 0840); and where it is the module running the import, only on some ways to the import
    /// (bug 0851). What a `*` import gives, and a function's `global` or a `:=` binds, is read as `binds` reads it; so are the names
    /// a module's `*` imports are asked for.
    /// With it, what the project's code sets the name on it by, or on one its `*` imports take from (bug 0850): asked last, where
    /// none of them binds the name, for what one of them binds is what the import takes, whatever else is set. `placed` where there is a
    /// module of the name to take ([`Modules::set_on`]).
    pub(crate) fn binds_taken(
        &self,
        written: Written<'_>,
        (module, path): (&str, &Path),
        name: &str,
        placed: bool,
    ) -> (Binds, Option<String>) {
        let mut met = Met::of(path);
        let binds = self.binds_past(written, module, path, name, &mut met, (false, true));
        let on_some_ways = || {
            self.facts_at(path)
                .is_some_and(|facts| self.binds_on_some_ways(written, (module, path), &facts, name))
        };
        match binds {
            Binds::Yes if on_some_ways() => (Binds::Unknown, None),
            Binds::No | Binds::Itself | Binds::Served { .. } => {
                (binds, self.set_on(written, &met.unbound, name, placed))
            }
            binds => (binds, None),
        }
    }

    /// Whether `module`, its source at `path`, with `facts`, binds `name` by its own statements only on some ways through it
    /// (bug 0840): a name a function's `global` or a `:=` sets is read as bound. The module running the import has only what is
    /// above it, so of that one, whether it binds `name` only on some ways to the import (bug 0851). An import of the name from
    /// the module itself binds nothing that was not bound: where nothing else of its own binds the name, what does is not its.
    fn binds_on_some_ways(
        &self,
        written: Written<'_>,
        (module, path): (&str, &Path),
        facts: &Facts,
        name: &str,
    ) -> bool {
        let until = self.runs(written, path).then_some(written.import.line);
        let of_itself = self.of_itself((module, path), facts, name, written.order);
        if until.is_some() && OF_EVERY_MODULE.contains(&name) {
            return false;
        }
        // Where no statement of its own binds the name, a `*` import gives it; and one may take it away again.
        let by_itself = until.is_some() || !of_itself.is_empty();
        let given = by_itself && !binds_by_statement(facts, name, until, &of_itself);
        let asked = Asked {
            until,
            of_itself,
            given,
        };
        (given || is_symbol(facts, name))
            && (until.is_some() || given || !is_set_elsewhere(facts, name))
            && !self.binds_on_every_way(path, name, asked)
    }

    /// The imports by which `module`, its source at `path`, takes from itself what it binds by `name`, or by the name such an
    /// import takes: each by its line and the name it binds. One of its own submodule is none.
    fn of_itself(
        &self,
        (module, path): (&str, &Path),
        facts: &Facts,
        name: &str,
        order: Order,
    ) -> BTreeSet<OfItself> {
        let is_init = path
            .file_name()
            .is_some_and(|file| file.to_string_lossy().starts_with("__init__."));
        let from_itself = |name: &str| {
            let imports = facts.imports.iter().filter(|import| {
                !import.context.function
                    && import.kind == ImportKind::From
                    && bound_by(import) == Some(name)
            });
            let imports = imports.filter(|import| {
                let resolution = self.resolve_in_it((module, is_init), import, order);
                let is_it = matches!(&resolution.found, Found::File { path: found, .. } if self.place(found, false).file == self.place(path, false).file);
                is_it && resolution.submodule.is_none()
            });
            let imports = imports.map(|import| OfItself {
                line: import.line,
                binds: name.to_owned(),
                takes: import.name.clone().unwrap_or_default(),
            });
            imports.collect::<BTreeSet<_>>()
        };
        let mut all = from_itself(name);
        let others = all.iter().filter(|import| import.takes != name);
        let others: Vec<_> = others
            .flat_map(|import| from_itself(&import.takes))
            .collect();
        all.extend(others);
        all
    }

    /// What `binds` says, or, with `as_star`, what `from module import *` gives.
    /// With `taking`, asked for what an import takes ([`Modules::binds_taken`]): what `from m import x` takes of a found `m` is then
    /// asked one step ([`Modules::what_from_takes`], bug 0842), which the names walk does not ask. The `*` imports are followed one module after
    /// the other, the first that gives the name deciding, with what waits on the heap: a chain of them can be of any length.
    fn binds_past(
        &self,
        written: Written<'_>,
        module: &str,
        path: &Path,
        name: &str,
        met: &mut Met,
        (as_star, taking): (bool, bool),
    ) -> Binds {
        let mut waiting: Vec<Box<Starring>> = Vec::new();
        let mut given = match self.start(written, module, path, name, (as_star, taking)) {
            Started::Said(binds) => return binds,
            Started::Stars(starring) => {
                waiting.push(starring);
                None
            }
        };
        while let Some(top) = waiting.last_mut() {
            let held = match given.take() {
                // What the last `*` import gave decides, but where it gives nothing.
                Some(Binds::No) | None => match top.stars.get(top.next).cloned() {
                    None => {
                        met.unbound.push(top.module.clone());
                        Some(Self::unstarred(top, name))
                    }
                    Some((Some(module), Found::File { path, .. })) => {
                        top.next += 1;
                        // A module met before is read as giving nothing: what it gives was asked of it there.
                        if met.paths.insert(path.clone()) {
                            match self.start(written, &module, &path, name, (true, taking)) {
                                Started::Said(binds) => given = Some(binds),
                                Started::Stars(starring) => waiting.push(starring),
                            }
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
                given = Some(self.as_starred(&done, held, name, written.order));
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
        (as_star, taking): (bool, bool),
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
                // A name `__all__` lists, which the module binds only on some ways: the `*` raises where it is not bound.
                let unsure =
                    || taking && self.binds_on_some_ways(written, (module, path), &facts, name);
                return Started::Said(
                    match facts.all.iter().all(|change| change.names.is_some()) {
                        _ if listed && unsure() => Binds::Unknown,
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
        let starring = |stars: Vec<(Option<String>, Found)>, itself: bool| {
            Box::new(Starring {
                module: module.to_owned(),
                facts: facts.clone(),
                above,
                itself,
                stars,
                next: 0,
                as_star,
                taking,
            })
        };
        if OF_EVERY_MODULE.contains(&name) {
            return Started::Said(Binds::Yes);
        }
        let is_init = path
            .file_name()
            .is_some_and(|file| file.to_string_lossy().starts_with("__init__."));
        let itself_is = (module, is_init);
        let is_above = |line: usize| above.is_none_or(|above| line < above);
        let imports = || {
            let runs = |import: &&Import| !import.context.function && is_above(import.line);
            facts.imports.iter().filter(runs)
        };
        let ByImports {
            mut said,
            itself,
            broken,
            may,
        } = self.by_its_imports(
            imports(),
            (module, name),
            itself_is,
            (order, taking, sets_own_package(&facts)),
        );
        match binds_otherwise(&facts, name, above) {
            _ if said.is_some() => {}
            Some(true) => said = Some(Binds::Yes),
            _ if may => said = Some(Binds::Unknown),
            // Bound by what the facts do not list (a `for`, a `with`), but not by an annotation alone.
            None if !itself && !broken => said = Some(Binds::Yes),
            _ => {}
        }
        // What a `*` import takes of a module that binds the name by its own statements only on some ways, as
        // [`Modules::binds_taken`] reads the module asked (bug 0840).
        let on_some_ways = || self.binds_on_some_ways(written, (module, path), &facts, name);
        if as_star && taking && matches!(said, Some(Binds::Yes)) && on_some_ways() {
            said = Some(Binds::Unknown);
        }
        // A name nothing in it binds, which it may still give itself by its `__dict__` or the module object (bug 0842): what an
        // import takes of it is not known.
        if taking && said.is_none() && may_add(&facts) {
            said = Some(Binds::Unknown);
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

    /// What the imports of the module `module` that bind `name` say of it, of `imports`, those that run before it is asked:
    /// one that binds it, at the first; or whether only an import of its own submodule does (`itself`), one that raises does
    /// (`broken`), or one that binds it or raises, which is not known (`may`).
    fn by_its_imports<'i>(
        &self,
        imports: impl Iterator<Item = &'i Import>,
        (module, name): (&str, &str),
        itself_is: (&str, bool),
        (order, taking, sets_package): (Order, bool, bool),
    ) -> ByImports {
        let submodule = format!("{module}.{name}");
        let mut by = ByImports::default();
        for import in imports.filter(|import| bound_by(import) == Some(name)) {
            if sets_package && import.level > 0 {
                // A module that sets its own `__package__` has Python read its relative imports from that (bug 0843).
                by.may = true;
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
            // `import m.x as x`, where no finder finds `m.x`, raises and binds nothing (bug 0854); the names walk asks what it names.
            let lacks = taking && matches!(resolution.found, Found::NotFound);
            if names.as_deref() == Some(&submodule) && !lacks {
                by.itself = true;
            } else if (import.name.as_deref() == Some(name)
                && resolution.module.as_deref() == Some(module))
                || matches!(resolution.found, Found::NotFound)
            {
                // `from . import x`, where there is no `x`: it raises, and binds nothing; and so does an import of what no
                // finder finds (bug 0791).
                by.broken = true;
            } else if matches!(resolution.found, Found::Declined { .. }) {
                // One of what a finder may or may not find binds the name, or raises: which is not known.
                by.may = true;
            } else {
                // What `from m import x` takes of a found `m` (bug 0842).
                let taken = import
                    .name
                    .as_deref()
                    .filter(|_| import.kind == ImportKind::From);
                let taken = taken.filter(|_| taking);
                match taken.map_or(Binds::Yes, |taken| self.what_from_takes(&resolution, taken)) {
                    Binds::No => by.broken = true,
                    Binds::Unknown => by.may = true,
                    _ => {
                        by.said = Some(Binds::Yes);
                        break;
                    }
                }
            }
        }
        by
    }

    /// What `from m import x` takes, `resolution` what it found `m` as: bound where `m`'s module `x` is found, or `m` binds `x`
    /// by its own statements, or `m`'s source is not read; not known where `m.x` is declined, and where a found `m` lacks it:
    /// any module that imports `m` holds `m`'s object and may set the name on it (`m.x = 1`), so no reading of `m` itself makes
    /// a lack certain (bug 0842). Of the standard library's by its name, nothing where Python does not put it there itself and
    /// its package's folder is read, which holds no such module, else not known. It looks one step: what `m` binds by its own
    /// imports is not followed further.
    fn what_from_takes(&self, resolution: &ImportResolution, taken: &str) -> Binds {
        if let Some(submodule) = &resolution.submodule {
            return match submodule.found {
                Found::Declined { .. } => Binds::Unknown,
                _ => Binds::Yes,
            };
        }
        match &resolution.found {
            Found::File { path, .. } => match self.facts_at(path) {
                None => Binds::Yes,
                Some(facts) => {
                    if OF_EVERY_MODULE.contains(&taken)
                        || is_symbol(&facts, taken)
                        || is_set_elsewhere(&facts, taken)
                    {
                        Binds::Yes
                    } else {
                        Binds::Unknown
                    }
                }
            },
            Found::Namespace { .. } => Binds::Unknown,
            Found::Stdlib => {
                let module = resolution.module.as_deref().unwrap_or_default();
                match module.rsplit_once('.') {
                    Some((parent, _)) if !crate::resolve::provided(module, self.version) => {
                        if self.resolver.found_in_any(parent).is_empty() {
                            Binds::Unknown
                        } else {
                            Binds::No
                        }
                    }
                    _ => Binds::Yes,
                }
            }
            _ => Binds::Yes,
        }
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
            // Its import of its own module of the name binds it where that is there and raises where it is not: which of the two is
            // not known of one that is declined, for its package may set its own path, or another finder may serve it (bug 0854). The
            // names walk asks what the name is where the import has run.
            Binds::Itself if starring.taking && self.is_declined(&starring.module, name, order) => {
                Binds::Unknown
            }
            Binds::Itself => Binds::Yes,
            Binds::No if self.may_be_loaded(&starring.module, name, order) => Binds::Unknown,
            held => held,
        }
    }

    /// Whether the module `name` of `module` is declined: no folder holds it, and it may be there.
    fn is_declined(&self, module: &str, name: &str, order: Order) -> bool {
        let found = self.resolver.find_in(&format!("{module}.{name}"), order);
        matches!(found, Found::Declined { .. })
    }

    /// Whether the package `module` holds a module `name`: Python binds it in the package once anything loads
    /// it, so a `*` import may take it, and whether it does is not known.
    fn may_be_loaded(&self, module: &str, name: &str, order: Order) -> bool {
        let found = self.resolver.find_in(&format!("{module}.{name}"), order);
        matches!(found, Found::File { .. } | Found::Namespace { .. })
    }

    /// Whether `from module import *` binds `name`, the module's source at `path`.
    pub(crate) fn star_binds(
        &self,
        written: Written<'_>,
        (module, path, name): (&str, &Path, &str),
    ) -> Binds {
        self.binds_past(
            written,
            module,
            path,
            name,
            &mut Met::of(path),
            (true, false),
        )
    }
}

/// The modules met on the way to what one of them binds by a name.
struct Met {
    paths: BTreeSet<PathBuf>,
    /// Those that have the name by nothing in them but a `__getattr__` or an import of their own module of it.
    unbound: Vec<String>,
}

impl Met {
    /// Nothing met but the module at `path`, which is asked.
    fn of(path: &Path) -> Met {
        Met {
            paths: BTreeSet::from([path.to_path_buf()]),
            unbound: Vec::new(),
        }
    }
}

/// A module whose `*` imports are being asked for a name.
struct Starring {
    module: String,
    facts: std::sync::Arc<Facts>,
    above: Option<usize>,
    /// Whether only imports of the submodule of that name bind it.
    itself: bool,
    stars: Vec<(Option<String>, Found)>,
    /// The next of them to ask.
    next: usize,
    /// Whether it is asked as a `*` import of it.
    as_star: bool,
    /// Whether it is asked for what an import takes ([`Modules::binds_past`]).
    taking: bool,
}

/// What a module's imports that bind a name say of it ([`Modules::by_its_imports`]).
#[derive(Default)]
struct ByImports {
    said: Option<Binds>,
    itself: bool,
    broken: bool,
    may: bool,
}

/// What a module says before its `*` imports are asked.
enum Started {
    Said(Binds),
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

/// Whether the module assigns, or may assign, its own `__package__`, from which Python reads its relative imports, whatever its name
/// says: by its own statements (bug 0843), by a way it may give itself names that its code does not spell, its globals, the
/// module object, … ([`may_add`], bug 0846), or by the globals of a function it defines (bug 0850).
pub(crate) fn sets_own_package(facts: &Facts) -> bool {
    let sets = |store: &Store| store.name == "__package__" && is_its_own(facts, store);
    writes_own_package(facts) || may_add(facts) || facts.stores.iter().any(sets)
}

/// Whether `store` sets a name of the module's own: in the globals of a function that the module defines, by a name that is that
/// function for certain. A decorator may give another module's, and any other function's globals are not known to be these.
pub(crate) fn is_its_own(facts: &Facts, store: &Store) -> bool {
    let Some(read) = facts.references.get(store.reference) else {
        return false;
    };
    let ([first, globals, ..], resolved) = (&*read.parts, &read.resolved) else {
        return false;
    };
    let is_it_alone = resolved.binder == Binder::Local
        && !resolved.in_a_function
        && !resolved.value
        && resolved.aliases.is_empty();
    let mut defined = facts.defs.iter().filter(|def| def.qualname == *first);
    let is_plain =
        |def: &Def| matches!(def.kind, DefKind::Function { .. }) && def.decorators.is_empty();
    globals == "__globals__"
        && is_it_alone
        && defined.next().is_some_and(is_plain)
        && defined.all(is_plain)
}

/// Whether the module's own statements assign its `__package__` (bug 0843).
pub(crate) fn writes_own_package(facts: &Facts) -> bool {
    is_symbol(facts, "__package__") || is_set_elsewhere(facts, "__package__")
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

/// Whether a statement of the module binds `name`, above the line `until` where one is given: a definition, an assignment, or an
/// import that is none of those by which it takes that same name from itself.
fn binds_by_statement(
    facts: &Facts,
    name: &str,
    until: Option<usize>,
    of_itself: &BTreeSet<OfItself>,
) -> bool {
    let imports = facts.imports.iter().filter(|import| {
        !import.context.function
            && until.is_none_or(|until| import.line < until)
            && bound_by(import) == Some(name)
    });
    let mut others = imports.filter(|import| {
        !of_itself
            .iter()
            .any(|own| own.line == import.line && own.binds == name && own.takes == name)
    });
    binds_otherwise(facts, name, until) == Some(true) || others.next().is_some()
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
pub(crate) fn always_binds(
    reading: &crate::disk::Reading,
    path: &Path,
    package: &str,
    name: &str,
    version: PyVersion,
) -> bool {
    of_its_body(reading, path, version, |body| {
        let mut unbinds = Unbinds::of(name);
        unbinds.visit_body(body);
        !unbinds.found && body.iter().any(|stmt| binds_here(stmt, package, name))
    })
}

/// How it is asked whether a module binds a name on every way ([`binds_on_every_way`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Asked {
    /// The line of the import that the module runs as it asks; `None`: asked at the module's end.
    until: Option<usize>,
    of_itself: BTreeSet<OfItself>,
    /// Whether something that is no statement of the module's gives it the name, a `*` import: it is then bound but where a
    /// statement takes it away.
    given: bool,
}

/// An import by which a module takes a name from itself, as `from .m import x` in `m`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct OfItself {
    line: usize,
    binds: String,
    takes: String,
}

/// Whether the module at `path` binds `name` on every way through its body, as far as its own statements show: one at its top
/// that binds it; an `if` each of whose branches does, an `else` among them; a `try` whose body and each handler do, or whose
/// `finally` does; a `with` that does; and nothing after that may take it away again ([`Unbinds`]). A binding under a condition,
/// or one taken away again, binds it only on some ways (bug 0840). What [`always_binds`] asks of one statement, asked of every way.
/// Asked `until` a line, on every way to the statement there, in whatever block it is ([`Ways::reached`], bug 0851). Of `of_itself`,
/// the imports by which the module takes a name from itself, one gives what is bound by then, and nothing else.
pub(crate) fn binds_on_every_way(
    reading: &crate::disk::Reading,
    path: &Path,
    name: &str,
    version: PyVersion,
    asked: &Asked,
) -> bool {
    let source = reading.text(path, version).unwrap_or_default();
    let index = LineIndex::from_source_text(&source);
    crate::module(&source, version).is_ok_and(|parsed| {
        let body = &parsed.syntax().body;
        let ways = Ways {
            name,
            until: asked.until,
            index: &index,
            of_itself: &asked.of_itself,
            body,
            caught: false,
        };
        ways.on_every_way(body, asked.given)
    })
}

/// What `judge` says of the body of the module at `path`, as `version` parses it: `false` where it does not parse.
pub(crate) fn of_its_body(
    reading: &crate::disk::Reading,
    path: &Path,
    version: PyVersion,
    judge: impl FnOnce(&[Stmt]) -> bool,
) -> bool {
    let source = reading.text(path, version).unwrap_or_default();
    crate::module(&source, version).is_ok_and(|parsed| judge(&parsed.syntax().body))
}

/// What a module's statements bind by one name, whichever way they run.
#[derive(Clone, Copy)]
struct Ways<'a> {
    name: &'a str,
    /// The line of the statement asked at, that of an import the module runs; `None`: asked at the module's end.
    until: Option<usize>,
    index: &'a LineIndex,
    of_itself: &'a BTreeSet<OfItself>,
    /// The module's whole body, of which what such an import takes is asked.
    body: &'a [Stmt],
    /// Whether what is read is in the body of a `try` that catches what such an import raises: it has then gone to a handler, or
    /// the name is bound. Where nothing catches it, the module does not load.
    caught: bool,
}

impl Ways<'_> {
    /// Whether `body`, run from its first statement with the name bound or not, has bound it at its end, whichever way it
    /// went; or at the statement asked at, where that is in it.
    fn on_every_way(&self, body: &[Stmt], bound: bool) -> bool {
        let mut bound = bound;
        for statement in body {
            if self.is_past(statement) {
                return self.reached(statement, bound);
            }
            bound = !self.unbinds(statement) && (bound || self.binds_whichever_way(statement));
        }
        bound
    }

    /// Whether `statement` ends on the line asked at or after it, so that what is asked is in it.
    fn is_past(&self, statement: &Stmt) -> bool {
        self.until
            .is_some_and(|until| self.index.line_index(statement.end()).get() >= until)
    }

    /// Whether `body` holds the line asked at.
    fn holds(&self, body: &[Stmt]) -> bool {
        let starts = |first: &Stmt| self.index.line_index(first.start()).get();
        body.last().is_some_and(|last| self.is_past(last))
            && body
                .first()
                .is_some_and(|first| self.until.is_some_and(|until| starts(first) <= until))
    }

    /// Whether the name is bound on every way to the line asked at, which is in `statement`, reached with it `bound` or not:
    /// what its block binds above that line; and in a loop, nothing the loop may take away, for that may have been the round
    /// before.
    fn reached(&self, statement: &Stmt, bound: bool) -> bool {
        match statement {
            Stmt::If(branch) => {
                let others = branch.elif_else_clauses.iter().map(|clause| &clause.body);
                std::iter::once(&branch.body)
                    .chain(others)
                    .find(|body| self.holds(body))
                    .map_or(bound, |body| self.on_every_way(body, bound))
            }
            Stmt::Try(tried) => {
                if self.holds(&tried.body) {
                    return self.in_try(tried).on_every_way(&tried.body, bound);
                }
                if self.holds(&tried.orelse) {
                    return self.on_every_way(
                        &tried.orelse,
                        self.in_try(tried).on_every_way(&tried.body, bound),
                    );
                }
                self.reached_in_a_handler(tried, bound)
            }
            Stmt::With(with) => {
                let bound = bound || self.binds_whichever_way(statement);
                self.on_every_way(&with.body, bound)
            }
            Stmt::For(looped) => {
                let again = bound && !self.unbinds(statement);
                if self.holds(&looped.body) {
                    let bound = again || target_binds(&looped.target, self.name);
                    self.on_every_way(&looped.body, bound)
                } else {
                    self.on_every_way(&looped.orelse, again)
                }
            }
            Stmt::While(looped) => {
                let again = bound && !self.unbinds(statement);
                let body = [&looped.body, &looped.orelse]
                    .into_iter()
                    .find(|body| self.holds(body));
                body.map_or(again, |body| self.on_every_way(body, again))
            }
            Stmt::Match(matched) => {
                let mut bodies = matched.cases.iter().map(|case| &case.body);
                bodies
                    .find(|body| self.holds(body))
                    .map_or(bound, |body| self.on_every_way(body, bound))
            }
            // What a class's body binds is the class's.
            Stmt::ClassDef(_) => bound && !self.unbinds(statement),
            // One before the import on its line may be a `del`.
            _ => bound && !self.unbinds(statement),
        }
    }

    /// The same, in an `except` of `tried` or its `finally`: the `try` may have raised before it bound anything, and after it took
    /// the name away; and so may the handlers that run before, all of them before a `finally`, another only in an `except*`.
    fn reached_in_a_handler(&self, tried: &StmtTry, bound: bool) -> bool {
        let caught = tried
            .handlers
            .iter()
            .map(|ExceptHandler::ExceptHandler(caught)| caught)
            .find(|caught| self.holds(&caught.body));
        let mut before = Unbinds::of(self.name);
        before.visit_body(&tried.body);
        if caught.is_none() {
            before.visit_body(&tried.orelse);
        }
        if caught.is_none() || tried.is_star {
            for handler in &tried.handlers {
                before.visit_except_handler(handler);
            }
        }
        // Nor is a name the handler catches as (`except … as x`) one the module keeps: it is gone where the handler ends.
        let kept = bound && !before.found;
        let body = caught.map_or(&tried.finalbody, |caught| &caught.body);
        self.on_every_way(body, kept)
    }

    /// The same, asked of the body of `tried`.
    fn in_try(&self, tried: &StmtTry) -> Self {
        Self {
            caught: self.caught || catches_import_error(&tried.handlers),
            ..*self
        }
    }

    /// Whether `statement` may take the name away.
    fn unbinds(&self, statement: &Stmt) -> bool {
        let mut unbinds = Unbinds::of(self.name);
        unbinds.visit_stmt(statement);
        unbinds.found
    }

    /// Whether `alias`, of an import from a module, binds the name whichever way it runs: one of the name from the module itself
    /// does not, for it takes what is bound or raises, but where that is caught; one of another name of its own, where that was
    /// bound on every way to it.
    fn alias_binds(&self, alias: &Alias) -> bool {
        if alias.asname.as_ref().unwrap_or(&alias.name) != self.name {
            return false;
        }
        let line = self.index.line_index(alias.start()).get();
        let own = self.of_itself.iter();
        let mut own = own.filter(|own| own.line == line && own.binds == self.name);
        // Each that is on the line has to give what it takes, or the statement raises.
        self.caught || own.all(|own| own.takes != self.name && self.has_by(line, &own.takes))
    }

    /// Whether the module has bound `name` on every way to `line`. One step: an import of a name from the module itself, on the way,
    /// is read as giving nothing.
    fn has_by(&self, line: usize, name: &str) -> bool {
        let of_itself = self.of_itself.iter().map(|own| OfItself {
            takes: own.binds.clone(),
            ..own.clone()
        });
        let ways = Ways {
            name,
            until: Some(line),
            index: self.index,
            of_itself: &of_itself.collect(),
            body: self.body,
            caught: false,
        };
        ways.on_every_way(self.body, false)
    }

    /// Whether `statement` binds the name whichever way it runs.
    fn binds_whichever_way(&self, statement: &Stmt) -> bool {
        let is_it = |target: &Expr| target_binds(target, self.name);
        match statement {
            Stmt::Import(import) => import.names.iter().any(|alias| match &alias.asname {
                Some(asname) => asname == self.name,
                None => alias.name.split('.').next() == Some(self.name),
            }),
            Stmt::ImportFrom(import) => import.names.iter().any(|alias| self.alias_binds(alias)),
            Stmt::FunctionDef(def) => def.name.as_str() == self.name,
            Stmt::ClassDef(def) => def.name.as_str() == self.name,
            Stmt::Assign(assign) => assign.targets.iter().any(is_it),
            Stmt::AnnAssign(assign) => assign.value.is_some() && is_it(&assign.target),
            Stmt::TypeAlias(alias) => is_it(&alias.name),
            Stmt::If(branch) => {
                let clauses = &branch.elif_else_clauses;
                self.on_every_way(&branch.body, false)
                    && clauses.last().is_some_and(|last| last.test.is_none())
                    && clauses
                        .iter()
                        .all(|clause| self.on_every_way(&clause.body, false))
            }
            Stmt::Try(tried) => {
                let each_handler = tried.handlers.iter().all(|handler| {
                    let ExceptHandler::ExceptHandler(caught) = handler;
                    self.on_every_way(&caught.body, false)
                });
                let ran = self.in_try(tried).on_every_way(&tried.body, false);
                (self.on_every_way(&tried.orelse, ran) && each_handler)
                    || self.on_every_way(&tried.finalbody, false)
            }
            // Its `as` targets bind before the body runs, and `__exit__` is not called where `__enter__` raises; what the body
            // binds, a context manager may have swallowed what raised before it (`contextlib.suppress`): some ways only.
            Stmt::With(with) => with
                .items
                .iter()
                .any(|item| item.optional_vars.as_deref().is_some_and(is_it)),
            _ => false,
        }
    }
}

/// Whether one of `handlers` catches the `ImportError` of a name that a module does not have: a bare one, or one of that class or of
/// a class over it. `ModuleNotFoundError` is under it, and does not.
fn catches_import_error(handlers: &[ExceptHandler]) -> bool {
    fn is_over(class: &Expr) -> bool {
        let name = match class {
            Expr::Name(name) => name.id.as_str(),
            Expr::Attribute(attribute) => attribute.attr.as_str(),
            Expr::Tuple(classes) => return classes.elts.iter().any(is_over),
            _ => return false,
        };
        matches!(name, "ImportError" | "Exception" | "BaseException")
    }
    handlers
        .iter()
        .any(|ExceptHandler::ExceptHandler(handler)| handler.type_.as_deref().is_none_or(is_over))
}

/// Whether an assignment to `target` binds `name`: the name itself, or one of a tuple or a list unpacked into.
fn target_binds(target: &Expr, name: &str) -> bool {
    let mut names = Vec::new();
    bound_names(target, &mut names);
    names.iter().any(|bound| bound.id == name)
}

/// Whether `statement` itself, in the `__init__` of `package`, binds `name` to something that is not the submodule
/// of that name.
fn binds_here(statement: &Stmt, package: &str, name: &str) -> bool {
    let itself = format!("{package}.{name}");
    let is_it = |target: &Expr| target_binds(target, name);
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

impl<'a> Unbinds<'a> {
    /// Of the module's own `name`.
    fn of(name: &'a str) -> Self {
        Unbinds {
            name,
            of_the_module: true,
            found: false,
        }
    }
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
