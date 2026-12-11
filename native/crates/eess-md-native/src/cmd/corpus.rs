//! eess's corpus gate (`node scripts/check-corpus.mjs`) as one program, with no JavaScript: it walks
//! the repository once, reads and parses each document once, runs every rule of the gate in the
//! gate's order, and prints what the gate prints (stderr) with the gate's exit code.
//!
//! md-corpus [<repo root>] [--threads N] [--timings FILE|-] [--format json|github]
//! md-corpus --rule-ids                        every `corpus/…` id the gate can emit, one a line
//! md-corpus [<repo root>] --sabotage <member>:<kind> …   a non-vacuity probe (`crate::sabotage`)
//! md-corpus --sabotage list                   the members and the kinds each takes
//!
//! `--timings` writes the time per phase to a file (`-`: stdout, which the gate leaves empty).
use crate::num::{i64_of, u64_of};
use eess_kernel::fail::{Context, Fail};
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

use rayon::prelude::*;
use serde_json::Value;

use crate::handoff;
use crate::parse::Tree;
use crate::{
    adr, fields, findings as kernel, glob, linkgate, links, mention, pointers, receipt, resolve,
    rules, rules2,
};

pub use mention::{in_roots, read_text};

use crate::docs::D;
use crate::links::{Doc, DocLinks};

/// A member of the gate's receipt: the rule's name, its lane when it has one member per lane,
/// the receipt and its findings.
type Member = (
    &'static str,
    Option<&'static str>,
    receipt::Part,
    Vec<Value>,
);

pub struct World<'a> {
    pub root: &'a str,
    pub files: &'a [String],
    pub ds: &'a [D],
    pub docs: &'a [Doc],
    pub extracted: &'a [DocLinks],
    pub g: fields::Grammar,
    pub texts: kernel::Texts<'a>,
    pub not_ported: RefCell<Vec<String>>,
    /// The members of the gate's receipt, as each rule hands them over: the rule's name, the lane
    /// when the rule has one member per lane, the receipt and its findings.
    pub parts: RefCell<Vec<Member>>,
    /// The gate's named lists of findings (`statePresent`, `closedLive`, …).
    pub groups: RefCell<HashMap<&'static str, Vec<Value>>>,
}

impl<'a> World<'a> {
    /// The corpus as the rules read it: the root, the walked files, and each document's model,
    /// text and links; no rule has run yet.
    pub fn new(
        root: &'a str,
        files: &'a [String],
        (ds, docs, extracted): (&'a [D], &'a [Doc], &'a [DocLinks]),
    ) -> World<'a> {
        World {
            root,
            files,
            ds,
            docs,
            extracted,
            g: fields::Grammar::new(),
            texts: kernel::Texts {
                root,
                loaded: docs.iter().map(|d| (d.rel.as_str(), &*d.text)).collect(),
            },
            not_ported: RefCell::new(Vec::new()),
            parts: RefCell::new(Vec::new()),
            groups: RefCell::new(HashMap::new()),
        }
    }

    pub fn filters(&self, findings: Vec<Value>, ctx: &kernel::Ctx) -> Vec<Value> {
        kernel::apply_filters(&self.texts, findings, ctx)
    }
    pub fn not_ported(&self, what: &str) {
        self.not_ported.borrow_mut().push(what.to_string());
    }
    pub fn part(
        &self,
        name: &'static str,
        findings: &[Value],
        examined: usize,
        declared_empty: bool,
    ) {
        self.parts.borrow_mut().push((
            name,
            None,
            receipt::Part {
                findings: findings.len(),
                examined,
                declared_empty,
            },
            findings.to_vec(),
        ));
    }
    /// One lane's member of a rule that has one member per lane.
    pub fn lane_part(
        &self,
        name: &'static str,
        lane: &'static str,
        findings: &[Value],
        examined: usize,
        declared_empty: bool,
    ) {
        self.parts.borrow_mut().push((
            name,
            Some(lane),
            receipt::Part {
                findings: findings.len(),
                examined,
                declared_empty,
            },
            findings.to_vec(),
        ));
    }
    pub fn group(&self, name: &'static str, findings: &[Value]) {
        self.groups.borrow_mut().insert(name, findings.to_vec());
    }
}

pub struct RuleOut {
    pub items: Vec<Value>,
    pub findings: Vec<Value>,
    pub summary: String,
}

/// The gate's `line(label, detail)`.
pub fn line(label: &str, detail: &str) -> String {
    format!("  {label:<10}{detail}")
}

const ROOTS: [&str; 3] = ["work/**", "adr/**", "docs/**"];
/// `SITE_ROOTS`: the roots the VitePress site renders.
const SITE_ROOTS: [&str; 1] = ["docs/"];
const FROZEN: [&str; 5] = [
    "**/completed/**",
    "**/wont-do/**",
    "**/fixed/**",
    "**/archived/**",
    "work/spikes/**",
];
const EMPTY_FROZEN: [&str; 2] = ["**/wont-do/**", "**/archived/**"];

/// `TERMINAL_FOLDER_NAMES` (scripts/lib/frozen-scope.mjs): the names that make a folder terminal.
const TERMINAL_FOLDER_NAMES: [&str; 5] = ["completed", "wont-do", "fixed", "archived", "spikes"];

/// `frozenFolderName(glob)`: the last real path segment, `None` when it is a shape, not a name.
fn frozen_folder_name(glob: &str) -> Option<&str> {
    let last = glob.split('/').rfind(|s| !s.is_empty() && *s != "**")?;
    (!last.contains('*')).then_some(last)
}

/// `nonTerminalFreezes(frozenGlobs)`
fn non_terminal_freezes<'a>(globs: &[&'a str]) -> Vec<&'a str> {
    globs
        .iter()
        .copied()
        .filter(|g| frozen_folder_name(g).is_none_or(|name| !TERMINAL_FOLDER_NAMES.contains(&name)))
        .collect()
}

/// `frozenScopeRefusal(offenders)`
fn frozen_scope_refusal(offenders: &[&str]) -> String {
    format!(
        "check:corpus: {} in `frozen` does not name a terminal folder ({}). Freezing is for terminal records — a glob over a live lane silently stops examining its pointers while the gate still exits 0 (measured: `work/**` takes live pointers from 463 to 18, green). If this really is a new kind of terminal record, add its folder name to TERMINAL_FOLDER_NAMES in scripts/lib/frozen-scope.mjs and say so there.",
        offenders.join(", "),
        TERMINAL_FOLDER_NAMES.join(", ")
    )
}

/// The members of the gate's receipt (`mergeCollectResults([...])`), in the gate's order, and the
/// corpus's `frozen` list: what `--sabotage` can take.
pub fn sabotage_members() -> Vec<crate::sabotage::Member> {
    use crate::sabotage::{Member, RECEIPT};
    let receipt = |name: &str| Member {
        name: name.to_string(),
        kinds: RECEIPT,
    };
    let mut out: Vec<Member> = ["skipped-after-ts-archunit", "links", "pointers", "adrs"]
        .into_iter()
        .map(receipt)
        .collect();
    out.extend(
        [
            "extends",
            "proposal-plan",
            "board",
            "promoted",
            "accepted-denominator",
            "criteria",
            "criteria-content",
            "docs-only",
            "unparseable-ruling",
            "unparseable-implements",
            "dangling-implements",
            "lanes",
            "record-mention",
        ]
        .into_iter()
        .map(receipt),
    );
    out.push(Member {
        name: "record-mention-join".to_string(),
        kinds: &["dead-member", "empty-join"],
    });
    out.extend(rules::state_lanes().map(|l| receipt(&format!("state-vocabulary/{l}"))));
    out.extend(
        ["state-present", "closed", "numbers"]
            .into_iter()
            .map(receipt),
    );
    out.extend(rules::title_lanes().map(|l| receipt(&format!("title-lane/{l}"))));
    out.push(receipt("outside-title-lanes"));
    out.extend(rules::done_lanes().map(|l| receipt(&format!("done/{l}"))));
    out.push(Member {
        name: "frozen".to_string(),
        kinds: &["widen-frozen"],
    });
    out.push(Member {
        name: "roots".to_string(),
        kinds: &["add-root"],
    });
    out.push(Member {
        name: "site-opts".to_string(),
        kinds: &["resolve-directories"],
    });
    out
}

/// What `corpus()` throws; the gate does not catch it, so Node prints it with a stack and exits 1.
/// Only the error's own line is printed here.
fn refuse(message: &str) -> ! {
    eprintln!("ArchConfigError: {message}");
    std::process::exit(1);
}

/// One parse per reading of a document: the reading eess-md picks (as the tree the document model
/// and the mentions read, and as the tree the link walk reads), the other reading when the text
/// opens with a `---` block, and why the block is not read as front matter when it is not.
/// A document parsed once: its tree, its link readings, and what its front matter refused.
pub type ParsedOnce = (Tree, links::Readings, Option<(String, usize)>);

/// The tree is the reading picked, adapted on a copy of the parser's tree where the typed steps
/// can (findings 4620, 4622), else the value; the link readings come from the same parse.
pub fn parse_once(text: &str) -> ParsedOnce {
    let (picked, other, not_read) = picked_reading(text, true);
    let tree = typed_or_value(picked.clone(), text);
    let finish = |mut node: markdown::mdast::Node| {
        links::fix_up(&mut node);
        node
    };
    (
        tree,
        links::Readings {
            picked: finish(picked),
            other: other.map(finish),
        },
        not_read,
    )
}

/// The tree of [`parse_once`] alone: the same parse, without the link readings.
pub fn tree_once(text: &str) -> Tree {
    let (picked, _, _) = picked_reading(text, false);
    typed_or_value(picked, text)
}

/// `node`, the reading of `text` [`tree_once`] picks, with the adapter's steps; or, where the typed
/// steps leave it to the value's way, [`tree_value`].
fn typed_or_value(mut node: markdown::mdast::Node, text: &str) -> Tree {
    if handoff::tree::adapted(&mut node, text) {
        Tree::Typed(node)
    } else {
        Tree::Value(tree_value(text))
    }
}

/// [`tree_once`]'s tree as the adapted JSON value, the value's way: what a tree the typed steps
/// leave to the value is read as.
pub fn tree_value(text: &str) -> Value {
    let (picked, _, _) = picked_reading(text, false);
    let mut value = crate::node_json(&picked);
    handoff::adapt::adapt(&mut value, text);
    value
}

/// The reading eess-md picks, as parsed; with `other`, the other reading when the text opens with a
/// `---` block; and why the block is not read as front matter when it is not.
fn picked_reading(
    text: &str,
    other: bool,
) -> (
    markdown::mdast::Node,
    Option<markdown::mdast::Node>,
    Option<(String, usize)>,
) {
    let raw = |front_matter: bool| {
        markdown::to_mdast(text, &crate::front_matter::options(text, front_matter)).unwrap_or_else(
            |_| {
                markdown::mdast::Node::Root(markdown::mdast::Root {
                    children: Vec::new(),
                    position: None,
                })
            },
        )
    };
    let wanted = other;
    let as_fm = raw(true);
    let mut not_read = None;
    let (picked, other) = match crate::front_matter::block(&as_fm) {
        Some(block) => {
            let opens = text.starts_with("---") || text.starts_with("\u{feff}---");
            if !crate::front_matter::plain_reading_needed(block) {
                let other = (wanted && opens).then(|| raw(false));
                (as_fm, other)
            } else {
                let whole = raw(false);
                match crate::front_matter::not_front_matter_because(block, &whole) {
                    None => (as_fm, opens.then_some(whole)),
                    Some(because) => {
                        not_read = Some((because, crate::front_matter::lines(block).1));
                        (whole, opens.then_some(as_fm))
                    }
                }
            }
        }
        None => (as_fm, None),
    };
    (picked, other, not_read)
}

/// [`parse_once`], and the trees `documents` sends (`raw(text, true)`, and `raw(text, false)` when
/// that opens with a YAML block), from one parse of each reading. `None` when a reading does not
/// parse: the caller then parses each as before.
pub struct Both {
    /// `parse_once`'s readings and why the block is not read; its tree is [`Both::picked`], one of
    /// the two below, not a copy (finding 4278).
    pub readings: links::Readings,
    pub not_read: Option<(String, usize)>,
    /// Whether [`Both::picked`] is `fm` (else `plain`).
    pub picked_fm: bool,
    /// The front-matter reading, as `documents` sends it (typed where the adapter's typed steps
    /// can, finding 4620).
    pub fm: Tree,
    /// The plain reading, when the front-matter reading opens with a YAML block.
    pub plain: Option<Tree>,
}

impl Both {
    /// `parse_once`'s tree: the reading eess-md picks.
    pub fn picked(&self) -> &Tree {
        match (&self.plain, self.picked_fm) {
            (Some(plain), false) => plain,
            _ => &self.fm,
        }
    }
}

pub fn parse_both(text: &str) -> Option<Both> {
    let to = |front_matter: bool| {
        markdown::to_mdast(text, &crate::front_matter::options(text, front_matter)).ok()
    };
    // A copy of the parser's tree, adapted (the tree itself becomes a link reading); the value
    // where the typed steps leave it to the value's way.
    let value_of = |node: &markdown::mdast::Node| {
        let mut copy = node.clone();
        if handoff::tree::adapted(&mut copy, text) {
            Tree::Typed(copy)
        } else {
            let mut value = crate::node_json(node);
            handoff::adapt::adapt(&mut value, text);
            Tree::Value(value)
        }
    };
    let finish = |mut node: markdown::mdast::Node| {
        links::fix_up(&mut node);
        node
    };
    let as_fm = to(true)?;
    let fm = value_of(&as_fm);
    let Some(block) = crate::front_matter::block(&as_fm) else {
        return Some(Both {
            readings: links::Readings {
                picked: finish(as_fm),
                other: None,
            },
            not_read: None,
            picked_fm: true,
            fm,
            plain: None,
        });
    };
    let opens = text.starts_with("---") || text.starts_with("\u{feff}---");
    let whole = to(false)?;
    let plain = value_of(&whole);
    let (picked_fm, not_read) = if !crate::front_matter::plain_reading_needed(block) {
        (true, None)
    } else {
        match crate::front_matter::not_front_matter_because(block, &whole) {
            None => (true, None),
            Some(because) => (false, Some((because, crate::front_matter::lines(block).1))),
        }
    };
    let (picked, other) = if picked_fm {
        (as_fm, opens.then_some(whole))
    } else {
        (whole, opens.then_some(as_fm))
    };
    Some(Both {
        readings: links::Readings {
            picked: finish(picked),
            other: other.map(finish),
        },
        not_read,
        picked_fm,
        fm,
        plain: Some(plain),
    })
}

/// `relTo(file) || '(repository)'`
pub fn rel_to(root: &str, file: &str) -> String {
    let rel = match file.strip_prefix(root) {
        Some(rest) => rest.strip_prefix(['/', '\\']).unwrap_or(rest),
        None => file,
    };
    rel.to_string()
}

pub fn first_line(message: &str) -> &str {
    message.split('\n').next().unwrap_or("")
}

/// The command line after `--rule-ids` and `--sabotage`: the root, where the timings go
/// (`--timings`), and the machine-readable format (`--format json|github`); `--threads` sets
/// rayon's pool as it is read.
struct Args {
    root: String,
    timings: Option<String>,
    format: Option<eess_kernel::report::OutputFormat>,
}

fn parse_args(args: &[String]) -> Result<Args, Fail> {
    let mut parsed = Args {
        root: String::from("."),
        timings: None,
        format: None,
    };
    let mut i = 0;
    while i < args.len() {
        let value = |i: usize| args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--timings" => {
                parsed.timings = Some(value(i));
                i += 1;
            }
            "--threads" => {
                let n: usize = value(i).parse().unwrap_or(0);
                rayon::ThreadPoolBuilder::new()
                    .num_threads(n)
                    .build_global()
                    .context("threads")?;
                i += 1;
            }
            // `--format json|github`: the machine-readable report; any other value is the terminal's.
            "--format" => {
                // `auto` is filtered out below, so no environment is read (its detection).
                parsed.format = eess_kernel::report::OutputFormat::parse(
                    &value(i),
                    &eess_kernel::Invocation::default(),
                )
                .filter(|f| {
                    !matches!(f, eess_kernel::report::OutputFormat::Terminal)
                        && matches!(value(i).as_str(), "json" | "github")
                });
                i += 1;
            }
            other => parsed.root = other.to_string(),
        }
        i += 1;
    }
    Ok(parsed)
}

/// Milliseconds since `t`.
fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// A refusal to start (eess bug 0675; `refused` in scripts/check-corpus.mjs), before any receipt
/// exists, as a finding about the gate's own configuration (`startUpFinding`: unsuppressable): with
/// `--format json|github` reported as the gate reports its others (`examined`: what the refused
/// check read); on the terminal its rule id before its text. Exit 1 either way.
fn refused(
    rule_id: &str,
    element: &str,
    message: &str,
    examined: usize,
    format: Option<eess_kernel::report::OutputFormat>,
    root: &str,
) -> Result<(), Fail> {
    let Some(format) = format else {
        eprintln!("{rule_id}: {message}");
        std::process::exit(1);
    };
    let finding = serde_json::json!({
        "rule": rule_id,
        "ruleId": rule_id,
        "element": element,
        "file": "scripts/check-corpus.mjs",
        "line": 0,
        "message": message,
        "bypassFilters": true,
    });
    let part = receipt::Part {
        findings: 1,
        examined,
        declared_empty: false,
    };
    report_machine(&[(part, vec![finding])], format, root)?;
    std::process::exit(1);
}

/// `unclassifiedRoots(roots, siteRoots)` (scripts/lib/corpus-link-routing.mjs): each root's first
/// segment, once, that neither the site's roots nor `REPO_NATIVE_ROOTS` claim.
fn unclassified_roots(roots: &[String]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for glob in roots {
        let seg = format!("{}/", glob.split('/').next().unwrap_or_default());
        if seen.contains(&seg) {
            continue;
        }
        seen.push(seg.clone());
        if !SITE_ROOTS.contains(&seg.as_str())
            && !crate::linkgate::REPO_NATIVE_ROOTS.contains(&seg.as_str())
        {
            out.push(seg);
        }
    }
    out
}

/// A root in `ROOTS` classified as neither site nor repo-native is refused before anything else,
/// under `corpus/unclassified-root` (eess bug 0675).
fn refuse_unclassified_roots(
    roots: &[String],
    format: Option<eess_kernel::report::OutputFormat>,
    root: &str,
) -> Result<(), Fail> {
    let unclassified = unclassified_roots(roots);
    if unclassified.is_empty() {
        return Ok(());
    }
    let named = unclassified.join(", ");
    refused(
        crate::rule_ids::corpus::UNCLASSIFIED_ROOT,
        &named,
        &format!(
            "check:corpus: {named} in ROOTS but not classified as site or repo-native — add it to SITE_ROOTS here or REPO_NATIVE_ROOTS in scripts/lib/corpus-link-routing.mjs before this gate can run."
        ),
        roots.len(),
        format,
        root,
    )
}

/// A frozen glob that does not name a terminal folder is refused before `corpus()` runs, under
/// `corpus/frozen-scope` (eess bug 0675, finding 0801; `frozenScopeViolation`).
fn refuse_over_broad_freezes(
    frozen_globs: &[&str],
    format: Option<eess_kernel::report::OutputFormat>,
    root: &str,
) -> Result<(), Fail> {
    let over_broad = non_terminal_freezes(frozen_globs);
    if over_broad.is_empty() {
        return Ok(());
    }
    refused(
        crate::rule_ids::corpus::FROZEN_SCOPE,
        &over_broad.join(", "),
        &frozen_scope_refusal(&over_broad),
        frozen_globs.len(),
        format,
        root,
    )
}

/// The gate's `ROOTS` and `frozen`, each as the sabotage switch leaves it, and the two refusals that
/// read them before `corpus()`: a root classified as neither site nor repo-native first, then a
/// frozen glob that does not name a terminal folder, as the script runs them.
fn roots_and_freezes(
    format: Option<eess_kernel::report::OutputFormat>,
    root: &str,
) -> Result<(Vec<String>, Vec<String>), Fail> {
    let roots: Vec<String> = crate::sabotage::add_root("roots")
        .into_iter()
        .chain(ROOTS.iter().map(|s| (*s).to_string()))
        .collect();
    refuse_unclassified_roots(&roots, format, root)?;
    let frozen: Vec<String> = FROZEN
        .iter()
        .map(|s| (*s).to_string())
        .chain(crate::sabotage::widen_frozen("frozen"))
        .collect();
    let globs: Vec<&str> = frozen.iter().map(String::as_str).collect();
    refuse_over_broad_freezes(&globs, format, root)?;
    Ok((roots, frozen))
}

/// `siteOptsAreSafe(SITE_OPTS)`: a site profile that resolves directories is refused, after the
/// corpus is read, under `corpus/site-resolves-directories` (eess bug 0675).
fn refuse_site_resolving_directories(
    resolves_directories: bool,
    format: Option<eess_kernel::report::OutputFormat>,
    root: &str,
) -> Result<(), Fail> {
    if !resolves_directories {
        return Ok(());
    }
    refused(
        crate::rule_ids::corpus::SITE_RESOLVES_DIRECTORIES,
        "SITE_OPTS.resolveDirectories",
        "check:corpus: SITE_OPTS.resolveDirectories is true — the VitePress site would resolve a bare directory with no index as if it were a real page, which is a false green, not a convenience (bug 0086). Remove it, or move the affected root to REPO_NATIVE_ROOTS in scripts/lib/corpus-link-routing.mjs if it genuinely is repo-hosted.",
        1,
        format,
        root,
    )
}

/// `corpus()`: a root that matches no file, or files but no Markdown document (eess bug 0478),
/// when another root loads, refuses.
fn refuse_dead_roots(roots: &[String], files: &[String]) {
    let dead: Vec<String> = roots
        .iter()
        .filter_map(|g| {
            let hits = || {
                files
                    .iter()
                    .filter(|p| in_roots(std::slice::from_ref(g), p))
            };
            if hits().next().is_none() {
                Some(format!("'{g}' matches no file"))
            } else if !hits().any(|p| p.ends_with(".md")) {
                Some(format!("'{g}' matches files but no Markdown document"))
            } else {
                None
            }
        })
        .collect();
    if !dead.is_empty() && dead.len() < roots.len() {
        refuse(&format!(
            "corpus root{} {} — so every rule over this corpus would judge less than you named. Correct the glob, remove the root, or name it in expectEmptyRoots if it is empty on purpose.",
            if dead.len() > 1 { "s" } else { "" },
            dead.join("; ")
        ));
    }
}

/// The documents: the files in the roots that end `.md`.
fn documents_of<'a>(files: &'a [String], roots: &[String]) -> Vec<&'a String> {
    files
        .iter()
        .filter(|p| p.ends_with(".md") && in_roots(roots, p))
        .collect()
}

/// The walk of the root (a root that matches no file, when another does, refuses), then each
/// document's text, in parallel: every file, and the documents' texts in their order.
fn walk_and_read(
    root_path: &Path,
    roots: &[String],
    phases: &mut Vec<(&'static str, f64)>,
) -> Result<(Vec<String>, Vec<String>), Fail> {
    let t = Instant::now();
    let mut files = Vec::new();
    mention::walk(root_path, "", &mut files);
    phases.push(("walk", ms(t)));
    refuse_dead_roots(roots, &files);

    let t = Instant::now();
    let texts: Vec<String> = documents_of(&files, roots)
        .par_iter()
        .map(|p| mention::read_text_or_why(root_path, p))
        .collect::<Result<_, _>>()?;
    phases.push(("read", ms(t)));
    Ok((files, texts))
}

/// `frozenGlobFaults`: a frozen glob that marks no document (unless declared empty), or one
/// declared empty that marks some, refuses.
fn refuse_frozen_faults(frozen_globs: &[&str], doc_paths: &[&String]) -> Result<(), Fail> {
    let mut faults: Vec<String> = Vec::new();
    for &g in frozen_globs {
        let glob = glob::Glob::new(g)?;
        let marked = doc_paths.iter().filter(|p| glob.is_match(p)).count();
        if EMPTY_FROZEN.contains(&g) {
            if marked > 0 {
                faults.push(format!("corpus frozen glob '{g}' is declared in expectEmptyFrozen, but it marks {marked} document{} now — drop it from expectEmptyFrozen.", if marked == 1 { "" } else { "s" }));
            }
        } else if !doc_paths.is_empty() && marked == 0 {
            faults.push(format!(
                "corpus frozen glob '{g}' marks none of the corpus's {} documents — correct the glob, or name it in expectEmptyFrozen if its folder holds no record yet. Removing it is not the same: a record that lands there later is read as live.",
                doc_paths.len()
            ));
        }
    }
    if !faults.is_empty() {
        refuse(&format!(
            "{} A frozen glob that marks nothing leaves a rule over the frozen documents judging fewer than you named, and an absence rule over them passing on none.",
            faults.join(" ")
        ));
    }
    Ok(())
}

/// The documents as one pass builds them: each document's model, the document, and what the
/// record and the skipped mention patterns found in it.
struct Built {
    ds: Vec<D>,
    docs: Vec<Doc>,
    found: Vec<(mention::Found, mention::Found)>,
    /// Thread time of the three steps (parse, find mentions, document model), summed, in ms.
    spent: [f64; 3],
}

/// One pass per document, each on one thread: parse, find the mentions, build the document
/// model, and let the JSON tree go.
fn build_documents(
    root: &str,
    doc_paths: &[&String],
    texts: Vec<String>,
    frozen: &glob::Glob,
) -> Built {
    let (record_source, skipped_src) =
        (mention::record_mention_source(), mention::skipped_source());
    let spent = [const { std::sync::atomic::AtomicU64::new(0) }; 3];
    let lap = |k: usize, t: Instant| {
        spent[k].fetch_add(
            u64_of(t.elapsed().as_nanos()),
            std::sync::atomic::Ordering::Relaxed,
        );
    };
    let built: Vec<(D, Doc, (mention::Found, mention::Found))> = doc_paths
        .par_iter()
        .zip(texts.into_par_iter())
        .map_init(
            || {
                (
                    handoff::mentions::Pattern::built(&record_source, "gi"),
                    handoff::mentions::Pattern::built(&skipped_src, "gi"),
                )
            },
            |(record, skipped), (rel, text)| {
                let t = Instant::now();
                let (tree, readings, not_read) = parse_once(&text);
                lap(0, t);
                let t = Instant::now();
                let found = crate::parse::with_root!(&tree, |node| (
                    mention::found_of(&handoff::mentions::find(node, &text, record)),
                    mention::found_of(&handoff::mentions::find(node, &text, skipped)),
                ));
                lap(1, t);
                let t = Instant::now();
                let d = D::new(root, rel, frozen.is_match(rel), &text, tree, not_read);
                let doc = Doc::new((*rel).clone(), text, readings);
                lap(2, t);
                (d, doc, found)
            },
        )
        .collect();
    let mut out = Built {
        ds: Vec::with_capacity(built.len()),
        docs: Vec::with_capacity(built.len()),
        found: Vec::with_capacity(built.len()),
        spent: [0.0; 3],
    };
    for (d, doc, f) in built {
        out.ds.push(d);
        out.docs.push(doc);
        out.found.push(f);
    }
    out.spent = spent
        .each_ref()
        .map(|s| s.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e6);
    out
}

/// What the gate's rules found, run in the gate's order (what the kernel writes to stderr keeps
/// that order).
struct Ran {
    link: linkgate::Out,
    stale: Vec<Value>,
    pointers_checked: usize,
    adr_violations: Vec<Value>,
    adr_docs: usize,
    /// Each rule's summary line, by its name.
    summaries: HashMap<&'static str, String>,
    mentions: mention::Out,
}

fn run_rules(
    w: &World,
    corpus: &resolve::Corpus,
    found: &[(mention::Found, mention::Found)],
    left_out: &mention::LeftOut,
    phases: &mut Vec<(&'static str, f64)>,
) -> Ran {
    let t = Instant::now();
    let link = linkgate::run(w, corpus);
    phases.push(("links", ms(t)));

    let t = Instant::now();
    let (stale, pointers_checked) = pointers::run(w);
    phases.push(("pointers", ms(t)));

    let t = Instant::now();
    let (adr_violations, adr_docs) = adr::run(w);
    phases.push(("ADRs", ms(t)));

    let mut summaries: HashMap<&'static str, String> = HashMap::new();
    let mut timed =
        |name: &'static str, phases: &mut Vec<(&str, f64)>, work: &mut dyn FnMut() -> RuleOut| {
            let t = Instant::now();
            let out = work();
            phases.push((name, ms(t)));
            summaries.insert(name, out.summary);
        };
    timed("extends", phases, &mut || rules2::extends(w));
    timed("states", phases, &mut || rules::states(w));
    timed("closed", phases, &mut || rules::closed(w));
    timed("numbers", phases, &mut || rules::numbers(w));
    timed("titles", phases, &mut || rules::titles(w));
    timed("done", phases, &mut || rules::done(w));
    timed("proposals", phases, &mut || rules2::proposals(w));
    timed("lanes", phases, &mut || rules2::lanes(w));
    let t = Instant::now();
    let mentions = mention::rule(w.root, w.files, w.docs, found, corpus, left_out, false);
    phases.push(("mention rule", ms(t)));
    timed("mentions", phases, &mut || rules2::join(w, &mentions));
    // The receipt of what the lookbehind skips: a rule with no id.
    kernel::apply_filters_no_id(
        &w.texts,
        &mentions.skipped_findings,
        &mention::skipped_rule_description(left_out),
    );
    for note in &mentions.not_ported {
        w.not_ported(note);
    }
    Ran {
        link,
        stale,
        pointers_checked,
        adr_violations,
        adr_docs,
        summaries,
        mentions,
    }
}

/// A member of the gate's receipt as `mergeCollectResults` takes it: its name (as `--sabotage`
/// knows it), its receipt and its findings.
type Named = (String, receipt::Part, Vec<Value>);

/// `mergeCollectResults([...])`, in the gate's order: each member with its findings; under
/// `--sabotage <member>:dead-member`, that member's receipt examined nothing and found nothing.
fn receipt_members(w: &World, ran: &Ran) -> Vec<Named> {
    // Each member under the name `--sabotage` knows it by (`sabotage_members()`).
    let part_of = |name: &str, called: &str| -> Vec<Named> {
        w.parts
            .borrow()
            .iter()
            .filter(|p| p.0 == name)
            .map(|p| {
                (
                    p.1.map_or_else(|| called.to_string(), |lane| format!("{called}/{lane}")),
                    p.2.clone(),
                    p.3.clone(),
                )
            })
            .collect()
    };
    let simple = |name: &str, findings: &[Value], examined: usize| {
        (
            name.to_string(),
            receipt::Part {
                findings: findings.len(),
                examined,
                declared_empty: false,
            },
            findings.to_vec(),
        )
    };
    let mut members: Vec<Named> = vec![
        simple(
            "skipped-after-ts-archunit",
            &ran.mentions.skipped_findings,
            ran.mentions.skipped,
        ),
        simple("links", &ran.link.broken, ran.link.examined),
        simple("pointers", &ran.stale, ran.pointers_checked),
        simple("adrs", &ran.adr_violations, ran.adr_docs),
    ];
    for name in [
        "extends",
        "proposal-plan",
        "board",
        "promoted",
        "accepted-denominator",
        "criteria",
        "criteria-content",
        "docs-only",
        "unparseable-ruling",
        "unparseable-implements",
        "dangling-implements",
        "lanes",
    ] {
        members.extend(part_of(name, name));
    }
    members.push(simple(
        "record-mention",
        &ran.mentions.findings,
        ran.mentions.examined,
    ));
    members.extend(part_of("join", "record-mention-join"));
    for name in [
        "state-vocabulary",
        "state-present",
        "closed",
        "numbers",
        "title-lane",
        "outside-title-lanes",
        "done",
    ] {
        members.extend(part_of(name, name));
    }
    let expected_parts = 4 + 12 + 1 + 1 + 2 + 1 + 1 + 1 + 5 + 1 + 3;
    if members.len() != expected_parts {
        w.not_ported(&format!(
            "the receipt has {} members here, the gate's has {expected_parts}",
            members.len()
        ));
    }
    // `--sabotage <member>:dead-member`: that member's receipt examined nothing and found nothing.
    let named: Vec<String> = sabotage_members()
        .into_iter()
        .filter(|m| m.kinds.contains(&"dead-member"))
        .map(|m| m.name)
        .collect();
    if members.iter().map(|m| &m.0).ne(named.iter()) {
        w.not_ported("the receipt's members are not the ones `--sabotage list` names");
    }
    if crate::sabotage::active() {
        for m in &mut members {
            if crate::sabotage::dead(&m.0) {
                m.1 = receipt::Part {
                    findings: 0,
                    examined: 0,
                    declared_empty: false,
                };
                m.2.clear();
            }
        }
        crate::sabotage::all_applied();
    }
    members
}

/// The members as the kernel's `CollectResult`s: each finding in full, with its evidence.
fn collect_results(
    members: &[(receipt::Part, Vec<Value>)],
) -> Vec<eess_kernel::collect_result::CollectResult> {
    members
        .iter()
        .map(|(part, findings)| {
            eess_kernel::collect_result::CollectResult::new(
                findings.iter().map(kernel::full_violation).collect(),
                eess_kernel::collect_result::Evidence {
                    examined: i64_of(part.examined),
                    declared_empty: part.declared_empty,
                    ..Default::default()
                },
            )
        })
        .collect()
}

/// `--format json|github`: `finishPreset(receipt, { report: 'return' })`, then `reportViolations`:
/// the report on stdout, what the kernel noted while the rules ran on stderr, and nothing else.
/// The exit code.
fn report_machine(
    members: &[(receipt::Part, Vec<Value>)],
    format: eess_kernel::report::OutputFormat,
    root: &str,
) -> Result<i32, Fail> {
    let emitted = kernel::emit(collect_results(members), format, root);
    std::io::stdout()
        .lock()
        .write_all(emitted.stdout.as_bytes())
        .context("stdout")?;
    std::io::stderr()
        .lock()
        .write_all(kernel::noted().as_bytes())
        .context("stderr")?;
    // What `finishPreset` throws the script does not catch: Node prints the error with its stack
    // and exits 1 (only the error's line is printed here). What `reportViolations` throws (an
    // emitter finding no filter removes) it catches since eess 8f3569e, and exits 1.
    if let Some(message) = emitted.thrown {
        if emitted.preset_threw {
            eprintln!("ArchRuleError: {message}");
        }
        return Ok(1);
    }
    Ok(i32::from(emitted.count > 0))
}

/// The text report's body: the gate's summary lines, then the violations, the ADR enforcement
/// failures and the emitter's evidence, each apart (eess 8f3569e, plan 0662).
fn report_text(
    root: &str,
    ran: &Ran,
    gated: &[eess_kernel::Violation],
    (live_docs, frozen_docs): (usize, usize),
) -> String {
    let adr_findings: Vec<eess_kernel::Violation> = ran
        .adr_violations
        .iter()
        .map(kernel::full_violation)
        .collect();
    let adr_in_verdict: Vec<&eess_kernel::Violation> =
        gated.iter().filter(|v| adr_findings.contains(v)).collect();
    let mut out = String::new();
    out.push_str(&kernel::noted());
    out.push_str(&summary_lines(
        ran,
        (live_docs, frozen_docs),
        !adr_in_verdict.is_empty(),
    ));
    out.push_str(&finding_lines(root, gated, &adr_findings, &adr_in_verdict));
    out
}

/// The gate's summary: its title, its roots, and one line per rule.
fn summary_lines(ran: &Ran, (live_docs, frozen_docs): (usize, usize), adr_error: bool) -> String {
    let mut out = String::new();
    let mut say = |s: &str| {
        out.push_str(s);
        out.push('\n');
    };
    say("");
    say("check:corpus · corpus integrity");
    say(&line("roots", &ROOTS.join(", ")));
    say("");
    say(&line(
        "documents",
        &format!(
            "{live_docs} live · {frozen_docs} frozen (history — broken links still fail; pointers unchecked)"
        ),
    ));
    say(&line(
        "links",
        &format!(
            "{} internal · {} fragments checked, {} not judged · {}",
            ran.link.examined,
            ran.link.fragments_checked,
            ran.link.fragments_not_judged,
            ran.link.verdict()
        ),
    ));
    let messages: Vec<&str> = ran
        .stale
        .iter()
        .map(|v| v["message"].as_str().unwrap_or(""))
        .collect();
    say(&line(
        "pointers",
        &format!(
            "{} live · {}",
            ran.pointers_checked,
            pointers::summary(&messages)
        ),
    ));
    say(&line(
        "ADRs",
        &format!(
            "{} enforced · {}",
            ran.adr_docs,
            if adr_error {
                "✗ invalid"
            } else {
                "✓ tables + citations resolve"
            }
        ),
    ));
    for name in [
        "states",
        "closed",
        "numbers",
        "titles",
        "done",
        "extends",
        "lanes",
        "proposals",
        "mentions",
    ] {
        say(&ran.summaries[name]);
    }
    out
}

/// The verdict's findings: the violations, then the ADR enforcement failures, then the emitter's
/// evidence, each apart (eess 8f3569e, plan 0662).
fn finding_lines(
    root: &str,
    gated: &[eess_kernel::Violation],
    adr_findings: &[eess_kernel::Violation],
    adr_in_verdict: &[&eess_kernel::Violation],
) -> String {
    let is_emitter = |v: &eess_kernel::Violation| {
        v.rule_id
            .as_deref()
            .is_some_and(|id| id.starts_with("emitter/"))
    };
    let mut out = String::new();
    let mut say = |s: &str| {
        out.push_str(s);
        out.push('\n');
    };
    let problems: Vec<&eess_kernel::Violation> = gated
        .iter()
        .filter(|v| !is_emitter(v) && !adr_findings.contains(v))
        .collect();
    if !problems.is_empty() {
        say("");
        say(&format!("  {} violation(s):", problems.len()));
        for v in &problems {
            let rel = rel_to(root, &v.file);
            say(&format!(
                "    {}:{}  {}",
                if rel.is_empty() { "(repository)" } else { &rel },
                v.line,
                first_line(&v.message)
            ));
            if let Some(s) = v.suggestion.as_deref().filter(|s| !s.is_empty()) {
                say(&format!("      Fix: {s}"));
            }
        }
    }
    if !adr_in_verdict.is_empty() {
        say("");
        say("  ADR enforcement failed:");
        for v in adr_in_verdict {
            say(&format!(
                "    {}:{}  {}",
                rel_to(root, &v.file),
                v.line,
                first_line(&v.message)
            ));
        }
    }
    let emitter_findings: Vec<&eess_kernel::Violation> =
        gated.iter().filter(|v| is_emitter(v)).collect();
    if !emitter_findings.is_empty() {
        say("");
        say("  evidence:");
        for v in &emitter_findings {
            say(&format!(
                "    {}  {}",
                v.rule_id.as_deref().unwrap_or(""),
                v.message
            ));
        }
    }
    out
}

/// The gate's last line, between blank ones: its verdict, with what it examined and its time.
fn verdict_lines(violations: usize, checks: usize, live_docs: usize, elapsed: &str) -> String {
    if violations > 0 {
        format!(
            "\n  ✗ corpus integrity — {violations} violation(s) across {checks} checks ({elapsed})\n\n"
        )
    } else {
        format!(
            "\n  ✓ corpus integrity — {checks} checks across {live_docs} documents, 0 violations ({elapsed})\n\n"
        )
    }
}

/// The run's time as the gate writes it: `812ms`, or `1.27s` from a second on.
fn elapsed_text(total: Instant) -> String {
    let n = total.elapsed().as_millis();
    if n < 1000 {
        format!("{n}ms")
    } else {
        format!("{:.2}s", n as f64 / 1000.0)
    }
}

/// `--timings FILE|-`: the time of each phase, to the file or (`-`) to stdout.
fn write_timings(
    path: &str,
    (files, documents): (usize, usize),
    phases: &[(&str, f64)],
    total: Instant,
) -> Result<(), Fail> {
    let mut text = format!("{files} files, {documents} documents\n");
    for (name, t) in phases {
        text.push_str(&format!("{name}\t{t:.1} ms\n"));
    }
    text.push_str(&format!("total\t{:.1} ms\n", ms(total)));
    if path == "-" {
        std::io::stdout()
            .lock()
            .write_all(text.as_bytes())
            .context("stdout")?;
    } else {
        std::fs::write(path, text).context("timings")?;
    }
    Ok(())
}

/// The record-mention rule's left-out records and pins, as the gate imports them (finding 6123):
/// the repository's own module, read as data, no compiled-in copy; a module this reader cannot read
/// ends the run (exit 2), as `ledger`'s lanes do.
fn left_out_or_exit(root: &Path) -> mention::LeftOut {
    match mention::LeftOut::read(root) {
        Ok(left_out) => left_out,
        Err(why) => {
            eprintln!("eess-md-native corpus: {why}");
            std::process::exit(2);
        }
    }
}

pub fn main(mut args: Vec<String>) -> Result<(), Fail> {
    let total = Instant::now();
    if args.iter().any(|a| a == "--rule-ids") {
        crate::rule_ids::print(crate::rule_ids::corpus::ALL);
    }
    match crate::sabotage::take("corpus", &mut args) {
        crate::sabotage::Request::Off => {}
        crate::sabotage::Request::List => crate::sabotage::print_list(&sabotage_members()),
        crate::sabotage::Request::On(items) => {
            crate::sabotage::install("corpus", items, &sabotage_members())
        }
    }
    let Args {
        root,
        timings,
        format,
    } = parse_args(&args)?;
    // The gate's root is Node's `process.cwd()`: absolute, links resolved.
    let root = match std::fs::canonicalize(&root) {
        Ok(p) => p.to_string_lossy().into_owned(),
        Err(e) => {
            eprintln!("md-corpus: {root}: {e}");
            std::process::exit(2);
        }
    };
    let root_path = Path::new(&root);
    let (roots, frozen_globs) = roots_and_freezes(format, &root)?;
    let frozen_globs: Vec<&str> = frozen_globs.iter().map(String::as_str).collect();
    let mut phases: Vec<(&str, f64)> = Vec::new();

    let (files, texts) = walk_and_read(root_path, &roots, &mut phases)?;
    let doc_paths = documents_of(&files, &roots);
    refuse_frozen_faults(&frozen_globs, &doc_paths)?;

    // The three figures are thread time, summed.
    let t = Instant::now();
    let frozen = glob::Glob::any(&frozen_globs)?;
    let Built {
        ds,
        docs,
        found,
        spent,
    } = build_documents(&root, &doc_paths, texts, &frozen);
    phases.push(("parse, find mentions, document model (wall)", ms(t)));
    phases.push(("  of it, summed over threads: parse", spent[0]));
    phases.push(("  find mentions", spent[1]));
    phases.push(("  document model", spent[2]));
    // The site's profile, refused where the gate reads it: after the corpus's documents.
    refuse_site_resolving_directories(
        resolve::SITE_OPTS.resolve_directories || crate::sabotage::resolve_directories("site-opts"),
        format,
        &root,
    )?;

    let t = Instant::now();
    let extracted: Vec<DocLinks> = docs.par_iter().map(links::links_of).collect();
    phases.push(("extract links", ms(t)));

    let w = World::new(&root, &files, (&ds, &docs, &extracted));
    let corpus = resolve::Corpus::new(root_path, &roots, &files, &docs);
    let left_out = left_out_or_exit(root_path);
    let ran = run_rules(&w, &corpus, &found, &left_out, &mut phases);

    let t = Instant::now();
    let live_docs = ds.iter().filter(|d| !d.frozen).count();
    let members: Vec<(receipt::Part, Vec<Value>)> = receipt_members(&w, &ran)
        .into_iter()
        .map(|(_, part, findings)| (part, findings))
        .collect();
    let parts: Vec<receipt::Part> = members.iter().map(|m| m.0.clone()).collect();
    let verdict = receipt::finish(&parts);

    if !w.not_ported.borrow().is_empty() {
        for note in w.not_ported.borrow().iter() {
            eprintln!("md-corpus: NOT PORTED, so this run is not the gate's: {note}");
        }
        std::process::exit(3);
    }

    if let Some(format) = format {
        std::process::exit(report_machine(&members, format, &root)?);
    }

    // Text: the gate prints the verdict (`finishPreset(receipt, { report: 'return' })`, made before
    // the report, so what it notes comes first), in its order.
    let gated = match kernel::verdict(&collect_results(&members), &root) {
        Ok(gated) => gated,
        Err(message) => {
            std::io::stderr()
                .lock()
                .write_all(kernel::noted().as_bytes())
                .context("stderr")?;
            eprintln!("ArchRuleError: {message}");
            std::process::exit(1);
        }
    };
    let mut out = report_text(&root, &ran, &gated, (live_docs, ds.len() - live_docs));
    let failed = !gated.is_empty();
    phases.push(("receipt and report", ms(t)));
    out.push_str(&verdict_lines(
        gated.len(),
        verdict.examined,
        live_docs,
        &elapsed_text(total),
    ));
    std::io::stderr()
        .lock()
        .write_all(out.as_bytes())
        .context("stderr")?;

    if let Some(path) = &timings {
        write_timings(path, (files.len(), ds.len()), &phases, total)?;
    }
    // Leave without freeing the trees: the process ends here.
    std::process::exit(i32::from(failed));
}

#[cfg(test)]
mod parse_both_tests {
    use super::*;

    fn trees(r: &links::Readings) -> (Value, Option<Value>) {
        (
            crate::node_json(&r.picked),
            r.other.as_ref().map(crate::node_json),
        )
    }

    /// A tree's JSON text: written from the typed tree, or the value's.
    fn text_of(tree: &Tree) -> String {
        match tree {
            Tree::Typed(node) => {
                String::from_utf8(crate::handoff::tree::node_bytes(node).expect("writes"))
                    .expect("UTF-8")
            }
            Tree::Value(value) => value.to_string(),
        }
    }

    /// `parse_both` gives what `parse_once` and `documents`' two `raw` calls give, apart; their
    /// trees are the typed ones, and the value's (`tree_value`) as text (findings 4620, 4622).
    #[test]
    fn one_parse_per_reading_gives_what_parsing_apart_gives() {
        let texts = [
            "# A\n\nSee [b](b.md).\n",
            "---\ntitle: A\n---\n# A\n",
            "---\ntags: [a, b]\n---\n# A\n",
            "---\nnot: yaml: at: all\n---\n# A\n",
            "\u{feff}---\ntitle: A\n---\n\n# A [x](#a)\n",
            "+++\ntitle = 'a'\n+++\n# A\n",
            "Intro\n\n---\n\n## Later\n",
            "",
        ];
        for text in texts {
            let both = parse_both(text).expect("parses");
            let once = parse_once(text);
            let value = tree_value(text).to_string();
            assert!(matches!(both.fm, Tree::Typed(_)), "{text:?}: typed");
            assert!(matches!(once.0, Tree::Typed(_)), "{text:?}: typed once");
            assert_eq!(text_of(both.picked()), value, "{text:?}: the picked tree");
            assert_eq!(text_of(&tree_once(text)), value, "{text:?}: the tree alone");
            assert_eq!(text_of(&once.0), value, "{text:?}: the parse's tree");
            assert_eq!(
                trees(&both.readings),
                trees(&once.1),
                "{text:?}: the readings"
            );
            assert_eq!(both.not_read, once.2, "{text:?}: why the block is not read");
            let fm = crate::cmd::documents::raw(text, true);
            assert_eq!(text_of(&both.fm), fm.to_string(), "{text:?}: fm");
            let opens_with_yaml =
                fm.pointer("/children/0/type").and_then(Value::as_str) == Some("yaml");
            assert_eq!(
                both.plain.is_some(),
                opens_with_yaml,
                "{text:?}: plain sent"
            );
            if let Some(plain) = &both.plain {
                assert_eq!(
                    text_of(plain),
                    crate::cmd::documents::raw(text, false).to_string(),
                    "{text:?}: plain"
                );
            }
        }
    }
}
