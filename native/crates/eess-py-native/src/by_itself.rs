//! Whether a file finds an import when Python runs it from its own folder, as a script runs, and as pytest runs a test first: what
//! shows that another order of the roots, under which Python raises, says nothing against it ([`crate::imports`]). Every
//! other case is not known: each answer here is no, but where all of it is shown.
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::bindings::always_binds;
use crate::cycles::is_in_a_function;
use crate::facts::{Facts, Import};
use crate::modules::{Module, Modules, Named, Place, Takes, Thing};
use crate::names::prefixes;
use crate::resolve::{ModuleOrigin, Order, absolute_from};

/// The most modules that are run one within another: past that, what they find is not shown.
const DEEPEST: usize = 64;

/// What Python has run so far, each file by its real path.
struct Run {
    order: Order,
    /// Those that are not at their end, the file itself the first of them.
    running: Vec<PathBuf>,
    done: BTreeSet<PathBuf>,
}

impl Modules<'_> {
    /// Whether the file at `file`, of `facts`, finds `import` when it runs from its own folder: that folder is a root, and
    /// holds each module whose order among the roots decides anything on the way; each module found is read, and binds what
    /// is taken of it whenever it runs; and each that runs finds what it imports so too. No file of the project bears the
    /// module's name beside the roots. Asked of the whole statement: of each import on its line, and of each name the file
    /// takes of the same module.
    pub(crate) fn finds_by_itself(&self, file: &Path, facts: &Facts, import: &Import) -> bool {
        let Some(own) = self.resolver.root_first_for(file) else {
            return false;
        };
        let order = Order::led_by(own);
        self.resolver.turned_on();
        let mut run = Run {
            order,
            running: vec![self.place(file, false).file.clone()],
            done: BTreeSet::new(),
        };
        let beside = facts.imports.iter().filter(|other| {
            let same = (&other.module, other.level) == (&import.module, import.level);
            same || other.line == import.line
        });
        // A root that is not given may hold another module of the name, and a run that has its folder finds that one.
        let module = import.module.as_deref().unwrap_or_default();
        if prefixes(module).any(|name| self.is_borne_beside_the_roots(name)) {
            return false;
        }
        let mut all = std::iter::once(import).chain(beside);
        let found = all.all(|import| self.is_shown(file, import, &mut run));
        let asked = self.resolver.turned_on();
        found && self.resolver.decides(own, &asked)
    }

    fn is_shown(&self, file: &Path, import: &Import, run: &mut Run) -> bool {
        let import = &*self.located(file, import);
        let named = self.named(file, import, run.order);
        // A package that is running gives its own modules already, and nothing else that it has not bound yet.
        let of_itself = named.others.first();
        let of_itself = of_itself.is_some_and(|other| other.takes == Takes::Submodule);
        let runs = named.runs().map(|thing| (thing, true));
        let module = std::iter::once((&named.module, of_itself));
        let others = named.others.iter().map(|other| (&other.thing, false));
        let found = runs.chain(module).chain(others);
        let mut modules = found.filter_map(|(thing, may_run)| Some((thing.module()?, may_run)));
        self.is_certain(&named, import)
            && modules.all(|(module, may_run)| {
                let mut code = module.places.iter().filter(|_| !module.namespace);
                module.is_known()
                    && code.all(|place| {
                        may_run && run.running.contains(&place.file)
                            || self.ends(module, place, run)
                    })
            })
    }

    /// Whether what `import` names, as `named` has it, is there for certain. What an installed module holds is not asked,
    /// here as anywhere.
    fn is_certain(&self, named: &Named, import: &Import) -> bool {
        let Some(module) = named.module.module() else {
            return false;
        };
        let nowhere = |thing: &Thing| matches!(thing, Thing::Unplaced { .. });
        let ours = |place: &Rc<Place>| place.owner == Some(ModuleOrigin::Project);
        if !module.places.iter().any(ours) {
            return !named.things().any(nowhere);
        }
        if !named.things().all(|thing| thing.module().is_some()) {
            return false;
        }
        let (Some(name), false) = (import.name.as_deref(), module.namespace) else {
            return true;
        };
        module.places.iter().all(|place| {
            let facts = self.facts_at(&place.file);
            let holds_it = || {
                let source = self.resolver.source_beside(&place.file);
                let source = source.as_deref().unwrap_or(&place.file);
                !named.others.is_empty() || always_binds(source, &module.name, name, self.version)
            };
            facts.is_some_and(|facts| match name {
                "*" => facts.all.is_empty(),
                _ => holds_it(),
            })
        })
    }

    /// Whether the module at `place` runs to its end, as far as its imports say.
    fn ends(&self, module: &Module, place: &Place, run: &mut Run) -> bool {
        // One that is running, and is imported again, has not bound what is taken of it.
        if run.running.contains(&place.file) {
            return false;
        }
        if place.owner != Some(ModuleOrigin::Project) || !run.done.insert(place.file.clone()) {
            return true;
        }
        let Some(facts) = self
            .facts_at(&place.file)
            .filter(|_| run.running.len() < DEEPEST)
        else {
            return false;
        };
        let (by_name, _) = self.called_by();
        let by_name = |read: &crate::facts::Reference| {
            let last = read.parts.last();
            last.is_some_and(|last| by_name.contains(last))
                && !is_in_a_function(&facts.scopes, &read.resolved.scope)
        };
        if facts.references.iter().any(by_name) {
            return false;
        }
        let mut at_once = facts.imports.iter().filter(|import| {
            let context = &import.context;
            let future = import.level == 0 && import.module.as_deref() == Some("__future__");
            !(context.function || context.type_checking || context.try_import_error || future)
        });
        let path = place.paths.first();
        let path = path.map_or_else(|| place.file.clone(), |path| self.under_the_root(path));
        // It runs as the module it was found as, so a relative import of it is of that one's package.
        let package = match module.name.rsplit_once('.') {
            _ if module.package => &module.name,
            Some((package, _)) => package,
            None => "",
        };
        run.running.push(place.file.clone());
        let ends = at_once.all(|import| {
            let absolute = match import.level {
                0 => import.module.clone(),
                level => absolute_from(package, level, import.module.as_deref()),
            };
            let import = absolute.map(|module| Import {
                module: Some(module),
                level: 0,
                ..import.clone()
            });
            import.is_some_and(|import| self.is_shown(&path, &import, run))
        });
        run.running.pop();
        ends
    }
}
