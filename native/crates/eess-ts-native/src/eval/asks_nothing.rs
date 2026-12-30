//! A condition that is given an empty list (bug 1271): `notImportFrom(...legacy)` since `legacy` became empty. It forbids nothing,
//! so it finds nothing in any project. Nobody writes it so by hand; a list that is spread into the call does.
//!
//! Here are the conditions of which that is certain. One that allows a list, `onlyImportFrom()`, forbids every import where the
//! list is empty, and `dependOn()` asks for one that nothing is: both find something, and nothing is said of them.
//! A schema rule has the same words from here (bug 1272): `crate::graphql` judges it, on no project.
use eess_kernel::violation::UNSUPPRESSABLE;

use super::judge::ASSERTS_NOTHING_DOCS;
use super::{Cond, Finding, Rule};
use crate::eval_rest::{RestCond, SliceCond, Whole};

/// Each condition of `rule` that can find nothing, as its finding names it, with what its list is of; and whether that is each
/// condition there is.
fn certain(rule: &Rule) -> (Vec<(&'static str, &'static str)>, bool) {
    let of_imports = |cond: &Cond| match cond {
        Cond::NotImportFrom { globs, .. } if globs.is_empty() => Some("\"not import from\""),
        Cond::Rest(RestCond::TypeImportsOnly { globs, .. }) if globs.is_empty() => {
            Some("\"only have type imports from\"")
        }
        _ => None,
    };
    let of_slices = |cond: &SliceCond| match cond {
        SliceCond::NotDependOn { names, .. } if names.is_empty() => Some("notDependOn()"),
        SliceCond::Layers { layers, .. } if layers.is_empty() => Some("respectLayerOrder()"),
        _ => None,
    };
    let (names, list, all): (Vec<&str>, _, _) = match &rule.whole {
        Some(Whole::Slices { conds, .. }) => (
            conds.iter().filter_map(of_slices).collect(),
            "slice",
            conds.len(),
        ),
        Some(_) => return (Vec::new(), false),
        None => (
            rule.conds.iter().filter_map(of_imports).collect(),
            "glob",
            rule.conds.len(),
        ),
    };
    let every = names.len() == all;
    (names.into_iter().map(|name| (name, list)).collect(), every)
}

/// What is said of `condition`, whose list of `list`s is empty, and what to do about it.
pub(crate) fn said(condition: &str, list: &str) -> (String, String) {
    let fix = format!(
        "Name the {list}s that it is about. Where the list is rightly empty, leave this condition out while it is, and the whole rule if it has no other."
    );
    let message = format!(
        "{condition} names no {list}, so it asks nothing and can never fail. {fix} {UNSUPPRESSABLE}"
    );
    (message, fix)
}

/// The finding of each such condition, beside what the others of the rule find. None of a rule that declares `.expectEmpty()`:
/// that one finds the first module that comes, and is told of its list once the declaration is gone.
pub(super) fn of(rule: &Rule) -> Vec<Finding> {
    if rule.expect_empty {
        return Vec::new();
    }
    let (found, every) = certain(rule);
    let name = super::described(rule);
    let told = found.into_iter().map(|(condition, list)| {
        let (message, fix) = said(condition, list);
        Finding {
            // A rule with no other condition asserts nothing, which is what a finding with these docs says of it.
            docs: every.then(|| ASSERTS_NOTHING_DOCS.to_string()),
            keys: Some(crate::shapes::SLICE_META),
            ..super::judge::vacuity(rule, &name, &name, message, fix)
        }
    });
    told.collect()
}

#[cfg(test)]
mod tests;
