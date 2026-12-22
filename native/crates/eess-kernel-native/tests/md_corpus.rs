//! Does this crate do what `proto/md-corpus/src/kernel.rs` and `receipt.rs` do?
//!
//! Those two files are compiled HERE, in place and unchanged (`#[path]`), beside the two pieces of
//! `md-corpus` they call (copied into `md_corpus_reference/`). Each test runs the reference and
//! this crate on the same input and compares everything that comes out: the directives, the
//! warnings, what is left of the findings, and the notes written to stderr, in order.
//!
//! Inputs: every Markdown file of the eess clone (what `md-corpus` gates), and the waiver texts of
//! its own mutation suites (`proto/md-corpus/mutations.mjs`, `mutations-extra.mjs`).
#![expect(
    clippy::expect_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
#[path = "md_corpus_reference/kernel.rs"]
#[expect(
    dead_code,
    reason = "the reference copy is compiled whole; the tests call only part of it"
)]
mod kernel;
#[path = "md_corpus_reference/mention.rs"]
mod mention;
#[path = "md_corpus_reference/re.rs"]
mod re;
#[path = "md_corpus_reference/receipt.rs"]
mod receipt;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

use std::collections::{BTreeSet, HashMap};

use eess_kernel::collect_result::{CollectResult, Evidence, merge_collect_results};
use eess_kernel::exclusion_comments::{ParseResult, WarningKind, parse_exclusion_comments};
use eess_kernel::filters::{DiskWaivers, Flavor, RuleContext, apply_filters};
use eess_kernel::report::with_evidence_gate;
use eess_kernel::{Session, Violation};
use serde_json::{Value, json};

/// The eess tree whose Markdown is read: `EESS_ROOT`, else the clone of eess main beside this
/// repository (`eess-main/`).
fn eess() -> &'static str {
    static ROOT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::var("EESS_ROOT").map_or_else(
            |_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../native/eess-stock"),
            std::path::PathBuf::from,
        );
        std::fs::canonicalize(&root)
            .unwrap_or(root)
            .display()
            .to_string()
    })
}

/// The waiver texts `md-corpus`'s mutations plant, as Markdown documents.
fn mutation_texts() -> Vec<(String, String)> {
    let waive = |id: &str, reason: Option<&str>| {
        format!(
            "<!-- eess-exclude {id}{} -->",
            reason.map_or(String::new(), |r| format!(": {r}"))
        )
    };
    let texts = vec![
        // mutations-extra.mjs: a block waiver and a stale single one
        format!("# Page\n\n<!-- eess-exclude-start corpus/broken-links: a probe -->\n\nSee [gone](./no-such-page.md).\n\n<!-- eess-exclude-end -->\n\n{}\n\nSee [gone](./no-such-page-2.md).", waive("corpus/broken-links", Some("stale"))),
        // mutations-extra.mjs: an end with no start, a start with no id, a block left open
        "# Plan\n\n<!-- eess-exclude-end -->\n\n<!-- eess-exclude-start : no id -->\n\n<!-- eess-exclude-start corpus/broken-links: open -->\n\nSee [gone](./no-such-plan.md).".to_string(),
        // mutations.mjs: a closed record under a block waiver
        "<!-- eess-exclude-start corpus/closed-records-sit-in-done-folders: moving it next -->\n# Plan 0001\n\n- **State:** Done\n<!-- eess-exclude-end -->\n".to_string(),
        // mutations.mjs: a wrong title under a block waiver
        "<!-- eess-exclude-start corpus/record-number-in-title: probe -->\n\n# Bug 0085: a title\n<!-- eess-exclude-end -->\n".to_string(),
        // mutations.mjs: a lanes table under a block waiver with no reason, and with one
        "# Map\n\n## Lanes\n\n<!-- eess-exclude-start corpus/lanes-match-directories -->\n\n| Lane |\n| --- |\n| a |\n\n<!-- eess-exclude-end -->\n\n**The `Lane` column".to_string(),
        "# Map\n\n## Lanes\n\n<!-- eess-exclude-start corpus/lanes-match-directories: a probe -->\n\n| Lane |\n| --- |\n| a |\n\n<!-- eess-exclude-end -->\n\n**The `Lane` column".to_string(),
        // the single-line waiver both suites build with WAIVE(id, reason) and WAIVE(id)
        format!("# Doc\n\n{}\nSee [gone](./a.md).\n\n{}\nSee [gone](./b.md).\n", waive("corpus/broken-links", Some("a reason")), waive("corpus/broken-links", None)),
        // a directive in a fence, in an indented block, in a code span: not a directive
        "```md\n<!-- eess-exclude corpus/x: fenced -->\n```\n\n    <!-- eess-exclude corpus/x: indented -->\n\ntext `<!-- eess-exclude corpus/x: span -->` text\n\n~~~~\n<!-- eess-exclude-start corpus/x: tilde -->\n~~~\n~~~~\n<!-- eess-exclude corpus/x, corpus/y: two -->\nline\n// eess-exclude corpus/z: slashes in markdown\nline\n".to_string(),
    ];
    texts
        .into_iter()
        .enumerate()
        .map(|(i, t)| (format!("mutation-{i}.md"), t))
        .collect()
}

/// Every Markdown file md-corpus could be given: the clone's own, and the mutation texts.
fn documents(dir: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let skip = |name: &str| name == "node_modules" || name == ".git" || name == "dist";
    for rel in eess_kernel::file_walk::walk_files(eess(), eess(), eess(), &skip) {
        if rel.ends_with(".md") {
            let path = format!("{}/{rel}", eess());
            if let Ok(text) = std::fs::read_to_string(&path) {
                out.push((path, text));
            }
        }
    }
    for (name, text) in mutation_texts() {
        let path = dir.join(&name);
        std::fs::write(&path, &text).expect("write");
        out.push((path.to_string_lossy().into_owned(), text));
    }
    out
}

fn scratch() -> std::path::PathBuf {
    let dir = stage_root::temp_dir().join(format!("eess-kernel-native-md-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch");
    dir
}

#[test]
fn the_directive_parser_reads_what_md_corpus_reads() {
    let dir = scratch();
    let reader = mention::DirectiveReader::new();
    let (mut files, mut with, mut exclusions, mut warnings) = (0, 0, 0, 0);
    for (path, text) in documents(&dir) {
        files += 1;
        let theirs = reader.parse(&text);
        let ours = parse_exclusion_comments(&text, &path, None);
        let a: Vec<(String, usize, Option<usize>, bool)> = theirs
            .exclusions
            .iter()
            .map(|c| (c.rule_id.clone(), c.line, c.end_line, c.is_block))
            .collect();
        let b: Vec<(String, usize, Option<usize>, bool)> = ours
            .exclusions
            .iter()
            .map(|c| {
                (
                    c.rule_id.clone(),
                    c.line as usize,
                    c.end_line.map(|l| l as usize),
                    c.is_block,
                )
            })
            .collect();
        assert_eq!(a, b, "exclusions of {path}");
        let a: Vec<String> = theirs.warnings.iter().map(|w| w.message(&path)).collect();
        let b: Vec<String> = ours.warnings.iter().map(|w| w.message.clone()).collect();
        assert_eq!(a, b, "warnings of {path}");
        let a: Vec<usize> = theirs.undocumented.clone();
        let b: Vec<usize> = ours
            .warnings
            .iter()
            .filter(|w| w.kind == WarningKind::Undocumented)
            .map(|w| w.line as usize)
            .collect();
        assert_eq!(a, b, "undocumented lines of {path}");
        with +=
            usize::from(!b.is_empty() || !ours.exclusions.is_empty() || !ours.warnings.is_empty());
        exclusions += ours.exclusions.len();
        warnings += ours.warnings.len();
    }
    println!(
        "directive parser: {files} documents, {with} with a directive, {exclusions} exclusions, {warnings} warnings: identical"
    );
    assert!(files > 100 && exclusions > 10);
}

/// Bug 0815, decided: the reference makes each waiver with no reason a finding of the rule being
/// filtered, whatever id the waiver names; this crate makes one only of a waiver of that rule's id
/// (every finding here carries it). The reference's answer with that change made, and nothing
/// else: its reasonless findings, one per undocumented warning in the parser's order, are kept
/// where the warning names `id`.
fn decided_0815(theirs: Vec<Value>, parsed: &ParseResult, id: &str) -> Vec<Value> {
    const REASONLESS: &str = "This exclusion states no reason, so nothing records why the rule is waived here — and it is silently suppressing a real finding.";
    let mut named = parsed
        .warnings
        .iter()
        .filter(|w| w.kind == WarningKind::Undocumented)
        .map(|w| w.rule_id.as_deref() == Some(id));
    let kept: Vec<Value> = theirs
        .into_iter()
        .filter(|v| {
            v["message"] != REASONLESS || named.next().expect("a warning per reasonless finding")
        })
        .collect();
    assert!(named.next().is_none(), "a reasonless finding per warning");
    kept
}

fn violation(v: &Value) -> Violation {
    serde_json::from_value(v.clone()).expect("violation")
}

/// A violation as md-corpus holds one: the fields it sets, and no others.
fn as_value(v: &Violation) -> Value {
    serde_json::to_value(v).expect("value")
}

#[test]
fn apply_filters_leaves_what_md_corpus_leaves() {
    let dir = scratch();
    let reader = mention::DirectiveReader::new();
    let (mut runs, mut waived_total, mut notes_total, mut kept_total) = (0, 0, 0, 0);
    for (path, text) in documents(&dir) {
        let parsed = parse_exclusion_comments(&text, &path, None);
        if parsed.exclusions.is_empty() && parsed.warnings.is_empty() {
            continue;
        }
        let lines = text.split('\n').count();
        // Every rule a directive of this file names, and one it does not.
        let mut ids: BTreeSet<String> = parsed
            .exclusions
            .iter()
            .map(|c| c.rule_id.clone())
            .collect();
        ids.insert("corpus/a-rule-no-directive-names".to_string());
        for id in &ids {
            // A finding on every line, in the file's order, with a configuration finding among
            // them and one in a file that does not exist.
            let mut found: Vec<Value> = (1..=lines).map(|line| json!({ "rule": "a sentence", "ruleId": id, "element": format!("e{line}"), "file": path, "line": line, "message": format!("m{line}") })).collect();
            found.insert(lines / 2, json!({ "rule": id, "ruleId": id, "element": id, "file": path, "line": 1, "message": "configuration", "bypassFilters": true }));
            found.push(json!({ "rule": "a sentence", "element": "elsewhere", "file": format!("{path}.gone"), "line": 3, "message": "no such file" }));
            for (because, suggestion) in [
                (Some("a reason"), None),
                (Some("a reason"), Some("a remedy")),
            ] {
                let ctx = kernel::Ctx {
                    rule: "a sentence".to_string(),
                    id: id.clone(),
                    because: because.map(str::to_string),
                    suggestion: suggestion.map(str::to_string),
                };
                kernel::LOG.lock().expect("log").clear();
                let texts = kernel::Texts {
                    root: eess(),
                    loaded: HashMap::new(),
                };
                let theirs = decided_0815(
                    kernel::apply_filters(&texts, found.clone(), &ctx, &reader),
                    &parsed,
                    id,
                );
                let their_notes: Vec<String> = kernel::LOG.lock().expect("log").clone();

                let mut session = Session::new(eess());
                let context = RuleContext {
                    reason: because.map(str::to_string),
                    describe: Some("a sentence".to_string()),
                    id: Some(id.clone()),
                    suggestion: suggestion.map(str::to_string),
                    ..RuleContext::default()
                };
                let ours = apply_filters(
                    &mut session,
                    found.iter().map(violation).collect(),
                    &context,
                    &mut DiskWaivers::default(),
                    Flavor::KERNEL,
                );
                assert_eq!(
                    theirs,
                    ours.kept.iter().map(as_value).collect::<Vec<_>>(),
                    "what is left, {id} in {path}"
                );
                let our_notes: String = their_notes.iter().map(|n| format!("{n}\n")).collect();
                assert_eq!(our_notes, session.stderr, "notes, {id} in {path}");
                runs += 1;
                waived_total += ours.waived_by_comment.len();
                notes_total += their_notes.len();
                kept_total += ours.kept.len();
            }
        }
        // A rule with no id: nothing is waived, and the kernel says what it read.
        for described in ["a rule\n  with \"quotes\"", "unnamed", ""] {
            let found: Vec<Value> = (1..=lines.min(40)).map(|line| json!({ "rule": described, "element": format!("e{line}"), "file": path, "line": line, "message": format!("m{line}") })).collect();
            kernel::LOG.lock().expect("log").clear();
            let texts = kernel::Texts {
                root: eess(),
                loaded: HashMap::new(),
            };
            kernel::apply_filters_no_id(&texts, &found, described, &reader);
            let their_notes: String = kernel::LOG
                .lock()
                .expect("log")
                .iter()
                .map(|n| format!("{n}\n"))
                .collect();
            let mut session = Session::new(eess());
            let context = RuleContext {
                describe: Some(described.to_string()),
                ..RuleContext::default()
            };
            let ours = apply_filters(
                &mut session,
                found.iter().map(violation).collect(),
                &context,
                &mut DiskWaivers::default(),
                Flavor::KERNEL,
            );
            assert_eq!(
                found,
                ours.kept.iter().map(as_value).collect::<Vec<_>>(),
                "a rule with no id keeps everything, {path}"
            );
            assert_eq!(
                their_notes, session.stderr,
                "notes of a rule with no id, {path}"
            );
            runs += 1;
            notes_total += session.stderr.lines().count();
        }
    }
    println!(
        "applyFilters: {runs} runs, {kept_total} findings kept, {waived_total} waived, {notes_total} notes: identical"
    );
    assert!(runs > 20 && waived_total > 0 && notes_total > 0);
}

#[test]
fn the_receipt_gates_what_md_corpus_gates() {
    // Every receipt of up to four members, each one of: clean with evidence, failing, dead,
    // declared empty, failing with nothing examined.
    let kinds = [
        (0usize, 3usize, false),
        (2, 3, false),
        (0, 0, false),
        (0, 0, true),
        (2, 0, false),
    ];
    let mut compared = 0;
    for n in 1..=4u32 {
        for code in 0..kinds.len().pow(n) {
            let members: Vec<(usize, usize, bool)> = (0..n)
                .map(|i| kinds[code / kinds.len().pow(i) % kinds.len()])
                .collect();
            let theirs = receipt::finish(
                &members
                    .iter()
                    .map(|&(findings, examined, declared_empty)| receipt::Part {
                        findings,
                        examined,
                        declared_empty,
                    })
                    .collect::<Vec<_>>(),
            );
            let parts: Vec<CollectResult> = members
                .iter()
                .map(|&(findings, examined, declared_empty)| {
                    CollectResult::new(
                        vec![
                            Violation {
                                rule: "r".into(),
                                message: "m".into(),
                                ..Violation::default()
                            };
                            findings
                        ],
                        Evidence {
                            examined: examined as i64,
                            declared_empty,
                            ..Evidence::default()
                        },
                    )
                })
                .collect();
            let gated = with_evidence_gate(merge_collect_results(&parts));
            let emitter: Vec<(String, String)> = gated
                .violations
                .iter()
                .filter(|v| eess_kernel::emitter::is_emitter_finding(v))
                .map(|v| (v.rule_id.clone().unwrap_or_default(), v.message.clone()))
                .collect();
            let expected: Vec<(String, String)> = theirs
                .emitter
                .iter()
                .map(|(id, message)| (id.to_string(), message.clone()))
                .collect();
            assert_eq!(expected, emitter, "emitter findings of {members:?}");
            assert_eq!(
                theirs.examined as i64,
                gated.evidence.as_ref().map_or(-1, |e| e.examined),
                "examined of {members:?}"
            );
            compared += 1;
        }
    }
    println!("receipt: {compared} receipts: identical");
}
