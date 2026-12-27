//! `functions()`'s type hints (plan 0686, task 33): which places of a function a hint can be, and
//! which of them has one. A function is hinted where every parameter but its receiver, and its
//! return, has an annotation; a function partly hinted is neither hinted nor without hints, so each
//! of the two conditions reports it. `haveTypeHints()`'s three options (task 34) each ask for less, or
//! take less for a hint ([`crate::plan`]'s table says what each means).
use ruff_python_ast::Expr;
use ruff_python_parser::parse_expression;

use crate::facts::taken_of_a_call;
use crate::facts::{
    Def, DefKind, Facts, ImportKind, NameAt, Param, ParamKind, Reference, dotted_parts,
};
use crate::plan::PyStep;

/// A place of a function a type hint can be, as a finding names it.
struct Place<'f> {
    shown: String,
    annotation: Option<&'f str>,
    /// `*args` or `**kwargs`.
    star: bool,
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
            star: matches!(param.kind, ParamKind::VarArgs | ParamKind::VarKeywords),
        })
        .chain(std::iter::once(Place {
            shown: "its return".to_owned(),
            annotation: returns.as_deref(),
            star: false,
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

/// Whether every name of `qualname` is public: none starts with an underscore but a dunder's, and it
/// is defined in no function.
pub(crate) fn is_public(qualname: &str) -> bool {
    qualname.split('.').all(|name| {
        let dunder = name.len() > 4 && name.starts_with("__") && name.ends_with("__");
        name != "<locals>" && (dunder || !name.starts_with('_'))
    })
}

/// An annotation's tree, as it is written: in parentheses, as one over several lines is read where it stands.
fn tree(annotation: &str) -> Option<Expr> {
    let parsed = parse_expression(&format!("({annotation}\n)")).ok()?;
    Some(*parsed.into_syntax().body)
}

/// Whether `annotation` is exactly `Any`, itself or as the text of a string (`"Any"`): a name whose last part, read
/// through the module's imports, is `Any` (`Any`, `t.Any` of `import typing as t`, `Whatever` of `from typing
/// import Any as Whatever`, a re-export's among them), but for an `Any` the module defines itself.
pub(crate) fn is_any(annotation: &str, facts: &Facts) -> bool {
    let tree = match tree(annotation) {
        Some(Expr::StringLiteral(text)) => self::tree(text.value.to_str()),
        tree => tree,
    };
    let name = match tree {
        Some(Expr::Name(name)) => name.id,
        // What is taken of a call is no name of a type.
        Some(dotted @ Expr::Attribute(_)) if taken_of_a_call(&dotted).is_some() => return false,
        Some(dotted @ Expr::Attribute(_)) => {
            return dotted_parts(&dotted)
                .is_some_and(|parts| parts.last().is_some_and(|last| last == "Any"));
        }
        _ => return false,
    };
    let imported = facts.imports.iter().find(|import| {
        import.kind == ImportKind::From
            && import.asname.as_deref().or(import.name.as_deref()) == Some(name.as_str())
    });
    match imported {
        Some(import) => import.name.as_deref() == Some("Any"),
        None => {
            name == "Any"
                && !facts.defs.iter().any(|def| def.qualname == "Any")
                && !facts.variables.iter().any(|v| v.qualname == "Any")
                && !facts.type_aliases.iter().any(|alias| alias.name == "Any")
        }
    }
}

/// `haveTypeHints()`: what `def` lacks to be hinted, as the step's options read that; `None` where it is.
pub(crate) fn not_hinted(step: &PyStep, def: &Def, facts: &Facts) -> Option<String> {
    let places = places(def);
    let is_init = def.in_class && def.name == "__init__";
    let asked: Vec<&Place<'_>> = places
        .iter()
        .take(places.len() - usize::from(is_init && step.flag("ignoreInitReturn")))
        .skip(usize::from(has_receiver(def, facts)))
        .filter(|place| !(place.star && step.flag("ignoreStarArgs")))
        .collect();
    let bare: Vec<&Place<'_>> = asked
        .iter()
        .copied()
        .filter(|place| place.annotation.is_none())
        .collect();
    let any: Vec<&Place<'_>> = asked
        .iter()
        .copied()
        .filter(|place| {
            step.flag("refuseAny") && place.annotation.is_some_and(|a| is_any(a, facts))
        })
        .collect();
    let mut lacks = Vec::new();
    if !bare.is_empty() {
        lacks.push(format!("no type hint for {}", listed(&bare)));
    }
    if !any.is_empty() {
        lacks.push(format!("only `Any` for {}", listed(&any)));
    }
    (!lacks.is_empty()).then(|| format!("`{}` has {}", def.qualname, lacks.join(", and ")))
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
