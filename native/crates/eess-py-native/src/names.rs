//! What a name in the project's code may name, for a filter that asks by name (plan 0686, task 35):
//! the dotted names the scopes and the imports give it, and whether one of them is certain.
use std::collections::BTreeSet;
use std::path::Path;

use crate::facts::{Facts, Import, ImportKind, Reference};
use crate::resolve::Resolver;

/// The dotted names one read may name.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Candidates {
    pub names: BTreeSet<String>,
    /// Why which of them it names is not known; `None` where it names them all alike.
    pub open: Option<String>,
    /// Whether it may also name what has no name here: an import that resolves to no module.
    pub unnamed: bool,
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
    pub(crate) fn names_one_of(&self, asked: &[String]) -> Names {
        let plain = |name: &str| name.strip_prefix("builtins.").unwrap_or(name).to_owned();
        let named = asked
            .iter()
            .any(|asked| self.names.iter().any(|name| plain(name) == plain(asked)));
        match &self.open {
            Some(why) if named || self.unnamed => Names::Open(why.clone()),
            None if named => Names::Yes,
            _ => Names::No,
        }
    }
}

/// What `read`, in the file at `path` whose module is `module`, may name: the name its import gives
/// it, each place a name imported twice comes from, the name of a `*` import's module beside the
/// name as written, or, for a name the module itself binds, the name as written and the module's own.
pub(crate) fn candidates(
    read: &Reference,
    facts: &Facts,
    path: &Path,
    module: Option<&str>,
    resolver: &Resolver,
) -> Candidates {
    let written = read.parts.join(".");
    let resolution = &read.resolved;
    if let Some(qualified) = &resolution.qualified {
        return Candidates {
            names: BTreeSet::from([qualified.clone()]),
            ..Candidates::default()
        };
    }
    let module_of = |level: u32, module: Option<&str>| {
        resolver.resolve_import(path, level, module, None).module
    };
    match resolution.declined {
        None => Candidates {
            names: module
                .map(|module| format!("{module}.{written}"))
                .into_iter()
                .chain([written])
                .collect(),
            ..Candidates::default()
        },
        Some("star-import") => {
            let names = facts
                .imports
                .iter()
                .filter(|import| import.name.as_deref() == Some("*"))
                .filter_map(|import| module_of(import.level, import.module.as_deref()))
                .map(|module| format!("{module}.{written}"))
                .chain([written.clone()])
                .collect();
            Candidates {
                names,
                open: Some(format!("a `*` import may bind `{written}`")),
                unnamed: false,
            }
        }
        // A relative import, or a name imported from more than one place: each import's own name.
        Some(_) => imported(read, facts, module_of, &written),
    }
}

/// The name each import that binds `read`'s first name gives it, `written` as a whole.
fn imported(
    read: &Reference,
    facts: &Facts,
    module_of: impl Fn(u32, Option<&str>) -> Option<String>,
    written: &str,
) -> Candidates {
    let rest = read.parts.get(1..).unwrap_or_default();
    let origin = |import: &Import| {
        let module = module_of(import.level, import.module.as_deref())?;
        let first = match (import.kind, &import.name, &import.asname) {
            (ImportKind::From, Some(name), _) => format!("{module}.{name}"),
            // `import a.b` binds `a`, and `import a.b as c` the module itself.
            (ImportKind::Import, _, None) => {
                module.split('.').next().unwrap_or_default().to_owned()
            }
            _ => module,
        };
        Some(
            std::iter::once(first)
                .chain(rest.iter().cloned())
                .collect::<Vec<_>>()
                .join("."),
        )
    };
    let origins: Vec<Option<String>> = read
        .resolved
        .imports
        .iter()
        .filter_map(|at| facts.imports.get(*at))
        .map(origin)
        .collect();
    let unnamed = origins.iter().any(Option::is_none);
    let names: BTreeSet<String> = origins.into_iter().flatten().collect();
    let open = if unnamed {
        Some(format!(
            "`{written}` is imported past the top-level package"
        ))
    } else {
        (names.len() > 1).then(|| {
            let from: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            format!("`{written}` is imported as {}", from.join(" and "))
        })
    };
    Candidates {
        names,
        open,
        unnamed,
    }
}
