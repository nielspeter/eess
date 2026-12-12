//! `dedupe-config-findings.ts`: one misconfiguration, reported by several rules, is listed once.
use std::collections::{HashMap, HashSet};

use crate::emitter::EMITTER_IDS;
use crate::violation::Violation;

fn key_for(v: &Violation) -> Option<String> {
    if !v.bypass_filters {
        return None;
    }
    let identity = v.rule_id.as_deref().unwrap_or(&v.rule);
    if identity.is_empty()
        || identity == "unnamed"
        || v.element.is_empty()
        || v.element == "unnamed"
        || EMITTER_IDS.contains(&identity)
    {
        return None;
    }
    Some(format!("{} {identity} {}", v.file, v.element))
}

/// `dedupeConfigFindings`
pub fn dedupe_config_findings(violations: Vec<Violation>) -> Vec<Violation> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for v in &violations {
        if let Some(key) = key_for(v) {
            *counts.entry(key).or_insert(0) += 1;
        }
    }
    let mut emitted: HashSet<String> = HashSet::new();
    let mut result = Vec::with_capacity(violations.len());
    for mut v in violations {
        let Some(key) = key_for(&v) else {
            result.push(v);
            continue;
        };
        if !emitted.insert(key.clone()) {
            continue;
        }
        let total = counts[&key];
        if total > 1 {
            let note = format!(
                " Reported {total} times in this run under this rule id and subject; listed once."
            );
            v.message.push_str(&note);
            if let Some(suggestion) = &mut v.suggestion {
                suggestion.push_str(&note);
            }
        }
        result.push(v);
    }
    result
}
