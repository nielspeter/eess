//! What a name in the project's code may name, for a filter that asks by name (plan 0686, task 35): the
//! dotted names the scopes and the imports give it, each module among them by every name its file has
//! ([`crate::modules`]), and whether one of them is certain.
use std::collections::BTreeSet;
use std::path::Path;

use crate::facts::{Facts, Import, ImportKind, Reference};
use crate::modules::{Modules, Named, Thing};
use crate::resolve::{Found, Order, first_name};

/// The dotted names one read may name.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Candidates {
    /// The names, under each order of the roots that can be.
    readings: Vec<BTreeSet<String>>,
    /// Why which of them it names is not known; `None` where it names them all alike.
    open: Option<String>,
    /// The last part of what it names where that has no name here: an import past the top-level package.
    unnamed: BTreeSet<String>,
    /// Each module it is imported from that nothing holds.
    gone: Vec<Gone>,
}

/// A module that nothing holds, from which a name is imported.
#[derive(Debug, PartialEq, Eq)]
struct Gone {
    module: String,
    /// Whether the module's name may settle what it is not ([`Modules::settles`]).
    missing: bool,
    /// Whether a file was found, which another may be found before, or which stands in for the project's own.
    found: bool,
    /// The last part of what the name names: whatever the module is, this it defines.
    last: String,
}

/// The last part of a dotted name.
pub(crate) fn last_part(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// Whether a read names what is asked for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Names {
    Yes,
    No,
    /// It may, and why that is not known.
    Open(String),
}

impl Candidates {
    /// Whether one of `asked` is what is named: `builtins.x` and `x` are one name.
    pub(crate) fn names_one_of(&self, asked: &[impl AsRef<str>]) -> Names {
        let plain = |name: &str| name.strip_prefix("builtins.").unwrap_or(name).to_owned();
        let asked: BTreeSet<String> = asked.iter().map(|asked| plain(asked.as_ref())).collect();
        let unnamed = || {
            asked
                .iter()
                .any(|asked| self.unnamed.contains(last_part(asked)))
        };
        let holds =
            |names: &BTreeSet<String>| names.iter().any(|name| asked.contains(&plain(name)));
        let held = self.readings.iter().filter(|names| holds(names)).count();
        match &self.open {
            Some(why) if held > 0 || unnamed() => Names::Open(why.clone()),
            Some(_) => Names::No,
            None if held == 0 => Names::No,
            None if held == self.readings.len() => Names::Yes,
            None => {
                Names::Open("which module it comes from turns on which root comes first".to_owned())
            }
        }
    }
}

/// Whether `read`, in the file at `file`, names one of `asked`, each module among either by every name its
/// file has. A name imported from a module nothing holds may be one of them, where the module defines what
/// is asked for by another name of its own, but where that name settles that it does not.
pub(crate) fn names_one_of(
    asked: &[String],
    read: &Reference,
    facts: &Facts,
    file: &Path,
    modules: &Modules<'_>,
) -> Names {
    let candidates = candidates(read, facts, file, modules, true);
    let spelled: BTreeSet<String> = asked
        .iter()
        .flat_map(|asked| {
            let orders = modules.resolver.orders_deciding(asked);
            orders
                .into_iter()
                .flat_map(|order| spelled(asked, order, modules))
        })
        .collect();
    match candidates.names_one_of(&spelled.into_iter().collect::<Vec<_>>()) {
        Names::No => {}
        answer => return answer,
    }
    let held: Vec<String> = asked
        .iter()
        .map(|name| module_of_name(name, modules))
        .collect();
    let open = candidates.gone.iter().find(|gone| {
        asked.iter().any(|asked| last_part(asked) == gone.last)
            && !(gone.missing && modules.settles(&held, &first_name(&gone.module), &|_| false))
    });
    open.map_or(Names::No, |gone| {
        let what = if gone.found {
            "may be another module than the one found"
        } else {
            "is no module eess-py finds"
        };
        Names::Open(format!("`{}`, which it comes from, {what}", gone.module))
    })
}

/// The module a dotted name a rule writes lies in: the longest one that is found, or all but its last part.
fn module_of_name(name: &str, modules: &Modules<'_>) -> String {
    let held = prefixes(name).find(|prefix| {
        !matches!(
            modules.find_named(prefix),
            Found::NotFound | Found::Declined { .. }
        )
    });
    held.or(name.rsplit_once('.').map(|(module, _)| module))
        .unwrap_or(name)
        .to_owned()
}

/// A dotted name and each it starts with, the longest first.
fn prefixes(name: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(name), |name| {
        name.rsplit_once('.').map(|(prefix, _)| prefix)
    })
}

/// Every name `name` has: the longest module it starts with, by each name of that module's file.
fn spelled(name: &str, order: Order, modules: &Modules<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::from([name.to_owned()]);
    for prefix in prefixes(name) {
        let found = modules.resolver.find_in(prefix, order);
        if matches!(found, Found::File { .. } | Found::Namespace { .. }) {
            let rest = &name[prefix.len()..];
            let module = modules.module(prefix, &found);
            names.extend(module.names.iter().map(|module| format!("{module}{rest}")));
            break;
        }
    }
    names
}

/// What `read` may name as it is written and imported, its modules by the names the imports give them.
pub(crate) fn as_written(
    read: &Reference,
    facts: &Facts,
    file: &Path,
    modules: &Modules<'_>,
) -> Candidates {
    candidates(read, facts, file, modules, false)
}

/// What `read`, in the file at `file`, may name under each order of the roots: the name its import gives it,
/// each place a name imported twice comes from, the name of a `*` import's module beside the name as
/// written, or, for a name the module itself binds, the name as written and the module's own. `by_file`: each
/// module among them by every name its file has.
fn candidates(
    read: &Reference,
    facts: &Facts,
    file: &Path,
    modules: &Modules<'_>,
    by_file: bool,
) -> Candidates {
    let written = read.parts.join(".");
    let resolution = &read.resolved;
    if resolution.qualified.is_none() && resolution.declined.is_none() {
        let own = modules.place(file, false);
        let names = own.names.iter().map(|module| format!("{module}.{written}"));
        return Candidates {
            readings: vec![names.chain([written.clone()]).collect()],
            ..Candidates::default()
        };
    }
    let imports: Vec<&Import> = match resolution.declined {
        Some("star-import") => {
            let stars = facts.imports.iter();
            stars
                .filter(|import| import.name.as_deref() == Some("*"))
                .collect()
        }
        _ => resolution
            .imports
            .iter()
            .filter_map(|at| facts.imports.get(*at))
            .collect(),
    };
    let star = resolution.declined == Some("star-import");
    let under = modules.under_orders(file, false, |order| {
        let mut found = Candidates::default();
        let mut names = BTreeSet::new();
        for import in &imports {
            let module = modules.resolve(file, import, order).module;
            let name = if star {
                format!("{}.{written}", module.as_deref().unwrap_or_default())
            } else {
                name_of(read, import, module.clone().unwrap_or_default())
            };
            let last = last_part(&name).to_owned();
            if module.is_none() {
                found.unnamed.insert(last);
                continue;
            }
            if by_file {
                found
                    .gone
                    .extend(gone(&modules.named(file, import, order), &last));
            }
            names.insert(name);
        }
        if let Some(qualified) = &resolution.qualified {
            names = BTreeSet::from([qualified.clone()]);
        }
        found.open = why_open(
            resolution.declined,
            &written,
            &names,
            !found.unnamed.is_empty(),
        );
        if star {
            names.insert(written.clone());
        }
        if by_file {
            names = names
                .iter()
                .flat_map(|name| spelled(name, order, modules))
                .collect();
        }
        found.readings.push(names);
        found
    });
    let mut candidates = Candidates::default();
    let (all, every) = under.unwrap_or_default();
    for found in all {
        candidates.readings.extend(found.readings);
        candidates.unnamed.extend(found.unnamed);
        candidates.open = candidates.open.or(found.open);
        for gone in found.gone {
            if !candidates.gone.contains(&gone) {
                candidates.gone.push(gone);
            }
        }
    }
    if !every && candidates.open.is_none() {
        candidates.open =
            Some("too many roots hold modules of one name to try every order of them".to_owned());
        candidates.unnamed.insert(last_part(&written).to_owned());
    }
    candidates
}

/// What an import names that nothing holds, or that may be another than the one found: the module it is written
/// from, or what it takes of it.
fn gone(named: &Named, last: &str) -> Vec<Gone> {
    let gone = |module: &str, missing: bool, found: bool| Gone {
        module: module.to_owned(),
        missing,
        found,
        last: last.to_owned(),
    };
    let things = std::iter::once(&named.module).chain(&named.others);
    things
        .filter_map(|thing| match thing {
            Thing::Unplaced { names, missing, .. } => Some(gone(names.first()?, *missing, false)),
            Thing::Module(module) if module.replaced.is_some() || !module.rivals.is_empty() => {
                Some(gone(&module.name, false, true))
            }
            _ => None,
        })
        .collect()
}

/// Why which of `names` a read declined as `declined` names is not known, if it is not.
fn why_open(
    declined: Option<&str>,
    written: &str,
    names: &BTreeSet<String>,
    unnamed: bool,
) -> Option<String> {
    match declined {
        None => None,
        Some("star-import") => Some(format!("a `*` import may bind `{written}`")),
        Some(_) if unnamed => Some(format!(
            "`{written}` is imported past the top-level package"
        )),
        Some(_) => (names.len() > 1).then(|| {
            let from: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            format!("`{written}` is imported as {}", from.join(" and "))
        }),
    }
}

/// The name an import of `module` gives `read`.
fn name_of(read: &Reference, import: &Import, module: String) -> String {
    let rest = read.parts.get(1..).unwrap_or_default();
    let first = match (import.kind, &import.name, &import.asname) {
        (ImportKind::From, Some(name), _) => format!("{module}.{name}"),
        // `import a.b` binds `a`, and `import a.b as c` the module itself.
        (ImportKind::Import, _, None) => module.split('.').next().unwrap_or_default().to_owned(),
        _ => module,
    };
    std::iter::once(first)
        .chain(rest.iter().cloned())
        .collect::<Vec<_>>()
        .join(".")
}
