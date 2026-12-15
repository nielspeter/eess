//! `functions()`'s type hints (plan 0686, task 33): which places of a function a hint can be, and
//! which of them has one. A function is hinted where every parameter but its receiver, and its
//! return, has an annotation; a function partly hinted is neither hinted nor without hints, so each
//! of the two conditions reports it.
use crate::facts::{Def, DefKind, Facts, NameAt, Param, ParamKind, Reference};

/// A place of a function a type hint can be, as a finding names it.
struct Place<'f> {
    shown: String,
    annotation: Option<&'f str>,
}

/// A parameter as its function writes it: `a`, `*args`, `**kwargs`.
fn shown(param: &Param) -> String {
    let stars = match param.kind {
        ParamKind::VarArgs => "*",
        ParamKind::VarKeywords => "**",
        ParamKind::PositionalOnly | ParamKind::Positional | ParamKind::KeywordOnly => "",
    };
    format!("`{stars}{}`", param.name)
}

/// The parameters and the return of `def`, in order; nothing for a class.
fn places(def: &Def) -> Vec<Place<'_>> {
    let DefKind::Function {
        params, returns, ..
    } = &def.kind
    else {
        return Vec::new();
    };
    params
        .iter()
        .map(|param| Place {
            shown: shown(param),
            annotation: param.annotation.as_deref(),
        })
        .chain(std::iter::once(Place {
            shown: "its return".to_owned(),
            annotation: returns.as_deref(),
        }))
        .collect()
}

/// The read of the name written at `at`.
pub(crate) fn reference_at<'f>(facts: &'f Facts, at: &NameAt) -> Option<&'f Reference> {
    let from = facts
        .references
        .partition_point(|read| (read.line, read.col) < (at.line, at.col));
    facts
        .references
        .get(from..)?
        .iter()
        .take_while(|read| (read.line, read.col) == (at.line, at.col))
        .find(|read| read.parts == at.parts)
}

/// Whether a decorator makes `def` a static method: the builtin `staticmethod`, as the scopes
/// resolve its name. A `staticmethod` a `*` import may rebind is read as it is written, which asks
/// the first parameter for its hint rather than pass over it.
fn is_static(def: &Def, facts: &Facts) -> bool {
    def.decorator_names.iter().flatten().any(|name| {
        reference_at(facts, name).is_some_and(|read| {
            matches!(
                read.resolved.qualified.as_deref(),
                Some("staticmethod" | "builtins.staticmethod")
            ) || (read.resolved.declined.is_some()
                && name.parts.last().is_some_and(|last| last == "staticmethod"))
        })
    })
}

/// Whether the first parameter of `def` is its receiver (`self`, `cls`, whatever it is named), which
/// needs no hint: the first positional parameter of a method that is not static.
fn has_receiver(def: &Def, facts: &Facts) -> bool {
    let DefKind::Function { params, .. } = &def.kind else {
        return false;
    };
    def.in_class
        && params
            .first()
            .is_some_and(|p| matches!(p.kind, ParamKind::PositionalOnly | ParamKind::Positional))
        && !is_static(def, facts)
}

fn listed(places: &[&Place<'_>]) -> String {
    places
        .iter()
        .map(|place| place.shown.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// `haveTypeHints()`: why `def` is not hinted, or `None` where it is.
pub(crate) fn lacking(def: &Def, facts: &Facts) -> Option<String> {
    let places = places(def);
    let lacking: Vec<&Place<'_>> = places
        .iter()
        .skip(usize::from(has_receiver(def, facts)))
        .filter(|place| place.annotation.is_none())
        .collect();
    (!lacking.is_empty()).then(|| {
        format!(
            "`{}` has no type hint for {}",
            def.qualname,
            listed(&lacking)
        )
    })
}

/// `notHaveTypeHints()`: which hints `def` has, its receiver's among them, or `None` where it has
/// none.
pub(crate) fn hinted(def: &Def) -> Option<String> {
    let places = places(def);
    let hinted: Vec<&Place<'_>> = places
        .iter()
        .filter(|place| place.annotation.is_some())
        .collect();
    (!hinted.is_empty())
        .then(|| format!("`{}` has a type hint for {}", def.qualname, listed(&hinted)))
}
