//! What the receipt of a rule says of it beside its findings: how much it examined, of how many there are (plan 1285), and what it
//! declares missing (plan 1248).
use std::collections::BTreeMap;

use eess_kernel::collect_result::{Each, Evidence};
use eess_kernel::missing::Declares;
use eess_kernel::notes::{Looked, LookedSide};

use super::{Context, Counted, NO_ID, Rule, described};
use crate::eval_rest::{Whole, slices_read};
use crate::project::File;

/// The evidence of `rule`, judged; `cwd`: where the run was started, from which its project is named.
pub(super) fn evidence(rule: &Rule, counted: Counted, context: &Context, cwd: &str) -> Evidence {
    let examined = counted.examined.unwrap_or(0);
    let missing: Vec<&str> = rule.missing.iter().map(|one| one.text.as_str()).collect();
    let (words, id) = named(rule, counted.words, context);
    let looked = counted.examined.map(|examined| Looked {
        rule: words.clone(),
        id: id.clone(),
        examined: u64::try_from(examined).unwrap_or(u64::MAX),
        of: every(rule, context).and_then(|of| u64::try_from(of).ok()),
        unit: unit(rule).to_owned(),
        sides: sides(rule, counted.sides),
        project: project(rule, context, cwd),
        // A pass on a target that nothing meets let nothing by.
        declared_missing: (missing.iter().map(|&text| (text.to_owned(), 0)))
            .collect::<BTreeMap<_, _>>(),
    });
    let examined = i64::try_from(examined).unwrap_or(i64::MAX);
    let declares = (!missing.is_empty()).then(|| Declares {
        rule: words,
        rule_id: id,
        examined,
        missing: missing.iter().map(|&text| text.to_owned()).collect(),
    });
    Evidence {
        examined,
        declared_empty: counted.declared_empty,
        files: counted.files.map(std::sync::Arc::new),
        declared_missing: Each::of(declares.into_iter().collect()),
        looked: Each::of(looked.into_iter().collect()),
        ..Evidence::default()
    }
}

/// The rule in words, `made` where judging it made them, and its id where it has one.
fn named(rule: &Rule, made: Option<String>, context: &Context) -> (String, Option<String>) {
    let has_id = rule.id != NO_ID;
    // The words of a rule over slices name those that are found. One that found none was not judged so far as to make them.
    let made = made.or_else(|| slices_read(context, rule).map(|(words, _)| words));
    let words = made.unwrap_or_else(|| {
        if has_id {
            rule.sentence.clone()
        } else {
            described(rule)
        }
    });
    (words, has_id.then(|| rule.id.clone()))
}

/// Each side of a rule that compares two, with how many it holds.
fn sides(rule: &Rule, held: [usize; 2]) -> Vec<LookedSide> {
    let cross = rule.cross.iter().flat_map(|cross| &cross.sides);
    let side = |((label, _), held): (&(String, _), usize)| LookedSide {
        label: label.clone(),
        count: u64::try_from(held).unwrap_or(u64::MAX),
    };
    cross.zip(held).map(side).collect()
}

/// What the rule counts, in the plural.
fn unit(rule: &Rule) -> &'static str {
    match &rule.whole {
        Some(Whole::Slices { .. }) => return "slices",
        Some(Whole::CrossLayer { .. }) => return "pairs",
        Some(Whole::Tsconfig { .. }) => return "settings",
        None => {}
    }
    if rule.duplicates.is_some() {
        "function bodies"
    } else if rule.siblings.is_some() {
        "sibling files"
    } else if rule.cross.is_some() {
        "subjects"
    } else if rule.within.is_some() {
        "callbacks"
    } else if rule.graphql.is_some() {
        crate::graphql::unit_noun(rule, 0)
    } else {
        match rule.head.as_str() {
            "classes" => "classes",
            "functions" => "functions",
            "types" => "types",
            "calls" => "calls",
            "jsxElements" => "JSX elements",
            _ => "modules",
        }
    }
}

/// Of how many the rule's selection is: all of the kind in its project. None where what it counts is no part of a whole, or of one
/// that no walk has counted, as the callbacks of all calls and the resolvers of a schema.
fn every(rule: &Rule, context: &Context) -> Option<usize> {
    let selects = rule.whole.is_none()
        && rule.duplicates.is_none()
        && rule.siblings.is_none()
        && rule.cross.is_none()
        && rule.within.is_none()
        && rule.graphql.is_none();
    if !selects {
        return None;
    }
    // Off the facts as they were read: the functions with a matcher's lines are read again of each file, for nothing here.
    let of = |file: &File| match rule.head.as_str() {
        "classes" => file.facts.classes.len(),
        "types" => file.facts.rest.types.len(),
        "jsxElements" => file.facts.rest.jsx.len(),
        "calls" => file.facts.call_list.len(),
        "functions" => {
            let (methods, literals) = rule.fn_options;
            let functions = file.facts.functions.iter();
            let counts = functions.filter(|f| (methods || !f.member) && (literals || !f.objlit));
            counts.count()
        }
        _ => 1,
    };
    Some(context.project.files.iter().map(of).sum())
}

/// The project the rule is about, as its run names it: its `tsconfig.json` from the folder the run was started in. None of a rule
/// over a schema, over several projects read as one, or over one that has no such file.
fn project(rule: &Rule, context: &Context, cwd: &str) -> Option<String> {
    let of_one = context.project.roots.len() == 1 && !context.project.config_path.is_empty();
    let is_named = of_one && !matches!(rule.graphql, Some(crate::graphql::Family::Schema(_)));
    is_named.then(|| eess_kernel::paths::relative(cwd, cwd, &context.project.config_path))
}

#[cfg(test)]
mod tests;
