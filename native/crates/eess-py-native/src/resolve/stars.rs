//! Whether a `from m import *` in a package's `__init__` may give the package another `__path__`: a `*` takes a
//! name that starts with an underscore only where the module's `__all__` lists it.
use std::collections::BTreeSet;

use crate::facts::{Facts, Import, ImportKind, Reference};
use crate::own_path::{self, PathUse};

use super::{Found, ModuleOrigin, Order, Resolver, absolute_from};

/// What gives the names a module has, as a whole.
const NAMES: [&str; 4] = ["dir", "globals", "locals", "vars"];

impl Resolver {
    /// Whether one of `stars`, the modules the `__init__` of `package` takes `*` from, may bind `__path__`.
    pub(super) fn may_give_a_path(
        &self,
        package: &str,
        stars: &[(u32, Option<String>)],
        order: Order,
    ) -> bool {
        stars.iter().any(|(level, module)| {
            let name = absolute_from(package, *level, module.as_deref());
            self.all_may_hold_a_path(name, order, &mut BTreeSet::new())
        })
    }

    /// Whether the `__all__` of `module` may list `__path__`. One put together from the lists of other modules is
    /// followed into them; one from anything else, or of a module that is not found or read, may. No module of the
    /// standard library lists it (each was asked, on the four Pythons).
    fn all_may_hold_a_path(
        &self,
        module: Option<String>,
        order: Order,
        asked: &mut BTreeSet<String>,
    ) -> bool {
        let Some(module) = module else {
            return true;
        };
        if !asked.insert(module.clone()) {
            return false;
        }
        self.ask(&module);
        let (path, package) = match self.by_files(&module, order) {
            Found::File { path, package, .. } => (path, package),
            Found::Builtin | Found::Frozen | Found::Stdlib | Found::Namespace { .. } => {
                return false;
            }
            Found::NotFound | Found::Declined { .. } => return true,
        };
        if self.owner_at(&path) == Some(ModuleOrigin::Stdlib) {
            return false;
        }
        let at = self.source_beside(&path).unwrap_or(path);
        let Ok(source) = std::fs::read_to_string(at) else {
            return true;
        };
        let facts = match crate::facts(&source, self.version) {
            Ok(facts) if !crate::bindings::binds_all_unread(&facts) => facts,
            _ => return true,
        };
        let changes: Option<Vec<&Vec<String>>> = facts
            .all
            .iter()
            .map(|change| change.names.as_ref())
            .collect();
        if let Some(lists) = changes {
            return lists.into_iter().flatten().any(|name| name == "__path__");
        }
        // Every text it could be put together from, and the names a module has (`dir()`).
        let gives_names = |read: &Reference| {
            let name = read
                .resolved
                .qualified
                .as_deref()
                .or(read.parts.last().map(String::as_str));
            let name = name.unwrap_or_default();
            NAMES.contains(&name.strip_prefix("builtins.").unwrap_or(name))
        };
        if own_path::read(&source, self.version).how == PathUse::Replaces
            || facts.references.iter().any(gives_names)
        {
            return true;
        }
        let base = if package {
            module.as_str()
        } else {
            module.rsplit_once('.').map_or("", |(parent, _)| parent)
        };
        let Some(lists) = lists_of_others(&facts, base) else {
            return true;
        };
        lists
            .into_iter()
            .any(|list| self.all_may_hold_a_path(Some(list), order, asked))
    }
}

/// The modules whose `__all__` a module of the package `base` names: by an import of it (`from .a import __all__ as
/// a_all`) or as an attribute (`a.__all__`); `None` where one is of something that is no import.
fn lists_of_others(facts: &Facts, base: &str) -> Option<Vec<String>> {
    let of = |import: &Import| absolute_from(base, import.level, import.module.as_deref());
    let imported = facts.imports.iter();
    let imported = imported.filter(|import| import.name.as_deref() == Some("__all__"));
    let named = facts
        .references
        .iter()
        .filter_map(|read| match &*read.parts {
            [_, inner @ .., last] if last == "__all__" => Some((read, inner)),
            _ => None,
        });
    let attributes = named.map(|(read, inner)| {
        let [at, others @ ..] = &*read.resolved.imports else {
            return None;
        };
        if read.resolved.declined.is_some() && !others.is_empty() {
            return None;
        }
        let import = facts.imports.get(*at)?;
        let module = match (import.kind, &import.name, &import.asname) {
            (ImportKind::From, Some(name), _) => format!("{}.{name}", of(import)?),
            (_, _, Some(_)) => import.module.clone()?,
            _ => super::first_name(import.module.as_deref()?),
        };
        Some(
            std::iter::once(module)
                .chain(inner.iter().cloned())
                .collect::<Vec<_>>()
                .join("."),
        )
    });
    imported.map(of).chain(attributes).collect()
}
