//! A `crossLayer()` rule whose `mapping()` keeps no pair of files (bug 1262). Its condition is asked of nothing, so the rule passes
//! whatever the code is. A layer with no file is told of that layer; here each two have files, and the function pairs none.
use eess_kernel::violation::UNSUPPRESSABLE;
use eess_kernel::words::TYPESCRIPT;

use super::{Context, Finding, Rule};
use crate::eval_rest::Whole;
use crate::host_view::HOST_MARK;

/// Each two layers of `rule`, by their places, that are compared: a layer that is declared missing compares nothing, and so says it.
pub(super) fn compared(rule: &Rule) -> Vec<(usize, &str, &str)> {
    let Some(Whole::CrossLayer { layers, .. }) = &rule.whole else {
        return Vec::new();
    };
    let twos = layers.windows(2).enumerate();
    let twos = twos.map(|(at, two)| (at, two[0].0.as_str(), two[1].0.as_str()));
    twos.filter(|(_, left, right)| !rule.says_missing(left) && !rule.says_missing(right))
        .collect()
}

/// What to do about it. `crossLayer()` refuses `.expectEmpty()`: that a layer has no file is what it has a declaration for.
pub(super) fn fix_of(rule: &Rule) -> Option<String> {
    let (_, _, layer) = *compared(rule).first()?;
    Some(format!(
        "Mend mapping(): it is given a file of one layer and a file of the next, and returns true where the two belong together. Or, where the files to pair are not there yet, or no longer, give their layer a glob of those files alone and declare that layer, as .expectMissing({}). If the pairs it keeps are the ones that must not be, keep every pair and let the condition find them.",
        TYPESCRIPT.text(layer)
    ))
}

/// The finding of a `crossLayer()` rule that kept no pair and has `found` nothing. None where each two layers have one that is
/// declared missing.
pub(super) fn of(rule: &Rule, context: &Context, found: &[Finding]) -> Vec<Finding> {
    // A function of the host's that found nothing stands here as a marker still. One that is not answered yet is no silence.
    let answers = rule.hosted.get();
    let quiet = |finding: &Finding| {
        let answer = answers.and_then(|answers| answers.get(&finding.message));
        finding.element == HOST_MARK && answer.is_some_and(Vec::is_empty)
    };
    let Some(Whole::CrossLayer { layers, .. }) = &rule.whole else {
        return Vec::new();
    };
    let Some(fix) = fix_of(rule).filter(|_| found.iter().all(quiet)) else {
        return Vec::new();
    };
    let files = crate::eval_rest::files_of_layers(context, layers);
    let told = |element: &str, message: String, fix: String| {
        super::judge::vacuity(rule, &rule.sentence, element, message, fix)
    };
    // A condition that says it speaks of its own empty layers, and did not.
    let empty = layers.iter().zip(&files);
    let empty = empty.filter(|((name, _), files)| files.is_empty() && !rule.says_missing(name));
    let empty = empty.map(|((name, glob), _)| {
        let (message, fix) = crate::eval_rest::empty_layer_texts(name, glob, layers.len());
        told(name, message, fix)
    });
    let empty: Vec<Finding> = empty.collect();
    if !empty.is_empty() {
        return empty;
    }
    let could = compared(rule).into_iter().map(|(at, left, right)| {
        let pairs = files[at].len() * files[at + 1].len();
        format!("{pairs} between the layers \"{left}\" and \"{right}\"")
    });
    let could: Vec<String> = could.collect();
    let message = format!(
        "mapping() kept no pair of files, so this rule compared nothing and cannot fail. What it could have kept: {}.",
        could.join(", ")
    );
    vec![told(
        "mapping()",
        message,
        format!("{fix} {UNSUPPRESSABLE}"),
    )]
}

#[cfg(test)]
mod tests;
