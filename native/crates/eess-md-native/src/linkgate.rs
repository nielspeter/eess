//! The gate's three `links(c)` statements: the site rule, the repository rule, and the fragment
//! count between them; then `broken`, each finding routed by the region its file is in
//! (`isRepoNativeLink`, `scripts/lib/corpus-link-routing.mjs`).
use crate::num::usize_of;
use std::collections::HashSet;

use serde_json::Value;

use crate::World;
use crate::findings::{self as kernel, Ctx};
use crate::resolve::{self, Corpus, Frag, Item, Options, REPO_OPTS, SITE_OPTS, Target};
use crate::rules2::{one_reading_finding, unread_link_finding, unread_remedy};

/// `REPO_NATIVE_ROOTS` (scripts/lib/corpus-link-routing.mjs)
pub const REPO_NATIVE_ROOTS: [&str; 2] = ["work/", "adr/"];

/// `isRepoNativeLink(relPath)`
pub fn is_repo_native(rel: &str) -> bool {
    REPO_NATIVE_ROOTS.iter().any(|r| rel.starts_with(r))
}

pub struct Out {
    /// `broken`
    pub broken: Vec<Value>,
    /// `linksChecked`
    pub examined: usize,
    pub fragments_checked: usize,
    pub fragments_not_judged: usize,
}

impl Out {
    /// `linkVerdict()`
    pub fn verdict(&self) -> String {
        if self.broken.is_empty() {
            return "✓ all resolve".to_string();
        }
        let unread = self
            .broken
            .iter()
            .filter(|v| v["ruleId"] == "md/unread-link")
            .count();
        let unjudged = self
            .broken
            .iter()
            .filter(|v| v["ruleId"] == "md/fragment-not-judged")
            .count();
        let missing = self.broken.len() - unread - unjudged;
        let mut parts = Vec::new();
        if missing > 0 {
            parts.push(format!("{missing} broken"));
        }
        if unread > 0 {
            parts.push(format!("{unread} unread"));
        }
        if unjudged > 0 {
            parts.push(format!("{unjudged} with a fragment not judged"));
        }
        format!("✗ {}", parts.join(" · "))
    }
}

/// `LinkRuleBuilder.collectViolations()` and the terminal's vacuity finding, for a rule whose one
/// predicate is `areInternal()`; `condition` is what the rule's condition found.
fn collected(w: &World, examined: usize, condition: Vec<Value>, ctx: &Ctx) -> Vec<Value> {
    let file_of = |rel: &str| format!("{}/{rel}", w.root);
    let mut base = condition;
    let already: HashSet<String> = base
        .iter()
        .filter(|v| v["ruleId"] == "md/unread-link")
        .map(|v| {
            format!(
                "{}:{}:{}",
                v["file"].as_str().unwrap_or(""),
                v["line"],
                v["suggestion"].as_str().unwrap_or("")
            )
        })
        .collect();
    let mut unread = Vec::new();
    // An unread link has no known `external`, so `areInternal()` does not leave it out.
    for (doc, x) in w.docs.iter().zip(w.extracted) {
        for u in &x.unread {
            if already.contains(&format!(
                "{}:{}:{}",
                file_of(&doc.rel),
                u.line,
                unread_remedy(u)
            )) {
                continue;
            }
            unread.push(unread_link_finding(
                &doc.rel,
                &file_of(&doc.rel),
                u,
                &format!(
                    "so its target is not checked.{}",
                    if examined == 0 {
                        " It is why this rule examined nothing."
                    } else {
                        ""
                    }
                ),
            ));
        }
    }
    let mut seen: HashSet<(usize, usize, &str)> = HashSet::new();
    for (d, (doc, x)) in w.docs.iter().zip(w.extracted).enumerate() {
        for l in &x.one_reading {
            if l.external || !seen.insert((d, l.line, l.url.as_str())) {
                continue;
            }
            unread.push(one_reading_finding(&doc.rel, &file_of(&doc.rel), l));
        }
    }
    let explained = !unread.is_empty();
    base.extend(unread);
    if examined == 0 && !explained {
        base.push(if w.docs.is_empty() {
            kernel::zero_loaded_source(ctx)
        } else {
            kernel::zero_examined(ctx)
        });
    }
    base
}

pub fn run(w: &World, corpus: &Corpus) -> Out {
    for (doc, x) in w.docs.iter().zip(w.extracted) {
        if let Some(e) = &x.error {
            w.not_ported(&format!(
                "links: eess-md's link walk throws on {} ({e}), which stops the gate",
                doc.rel
            ));
        }
    }
    let items: Vec<Item> = w
        .extracted
        .iter()
        .enumerate()
        .flat_map(|(doc, x)| {
            x.links
                .iter()
                .filter(|l| !l.external)
                .map(move |link| Item { doc, link })
        })
        .collect();
    let counts: Vec<usize> = w.extracted.iter().map(|x| x.links.len()).collect();
    let examined = items.len();
    let rule = |options: &Options, description: &str| -> (Vec<Target>, Vec<Value>, Ctx) {
        let ctx = Ctx {
            rule: description.to_string(),
            id: crate::rule_ids::corpus::BROKEN_LINKS.to_string(),
            because: None,
            suggestion: None,
        };
        let (targets, found) = if items.is_empty() {
            (Vec::new(), Vec::new())
        } else {
            corpus.evaluate(
                w.docs,
                &counts,
                &items,
                options,
                &eess_kernel::words::TYPESCRIPT,
            )
        };
        // `mdViolation`: the rule's sentence, and a frame of the document around the link. A finding
        // that is not the condition's own verdict (a fragment not judged) is named by its id.
        let condition: Vec<Value> = found
            .iter()
            .map(|f| {
                let mut v = resolve::finding_json(w.root, w.docs, f);
                if v["ruleId"] == ctx.id.as_str() {
                    v["rule"] = description.into();
                    if let (Some(doc), Some(line)) = (w.docs.get(f.doc_index()), v["line"].as_u64())
                    {
                        v["codeFrame"] =
                            crate::mention::code_frame(&doc.text, usize_of(line)).into();
                    }
                } else {
                    v["rule"] = v["ruleId"].clone();
                }
                v
            })
            .collect();
        (targets, collected(w, examined, condition, &ctx), ctx)
    };

    // 1. `linkRule.violations()`: the site options over every internal link.
    let (site_targets, site_base, ctx) = rule(
        &SITE_OPTS,
        "that are internal should resolve to an existing file",
    );
    let site = w.filters(site_base, &ctx);

    // 2. The fragment count: a rule with no id, whose condition finds nothing.
    let counting = "that are internal should count the fragments the link check judged";
    let no_id = Ctx {
        rule: counting.to_string(),
        id: String::new(),
        because: None,
        suggestion: None,
    };
    let count_base = collected(w, examined, Vec::new(), &no_id);
    kernel::apply_filters_no_id(&w.texts, &count_base, counting);

    // 3. `repoLinkRule.violations()`.
    let (repo_targets, repo_base, ctx) = rule(
        &REPO_OPTS,
        "that are internal should resolve to an existing file",
    );
    let repo = w.filters(repo_base, &ctx);

    // Each link's fragment, judged with its own region's options.
    let (mut checked, mut not_judged) = (0usize, 0usize);
    for (i, item) in items.iter().enumerate() {
        if !item.link.url.contains('#') {
            continue;
        }
        let target = if is_repo_native(&w.docs[item.doc].rel) {
            &repo_targets[i]
        } else {
            &site_targets[i]
        };
        match target.fragment() {
            None => {}
            Some(Frag::NotJudged { .. }) => not_judged += 1,
            Some(_) => checked += 1,
        }
    }

    let rel_of = |v: &Value| crate::rel_to(w.root, v["file"].as_str().unwrap_or(""));
    let mut broken: Vec<Value> = site
        .into_iter()
        .filter(|v| !is_repo_native(&rel_of(v)))
        .collect();
    broken.extend(repo.into_iter().filter(|v| is_repo_native(&rel_of(v))));
    Out {
        broken,
        examined,
        fragments_checked: checked,
        fragments_not_judged: not_judged,
    }
}
