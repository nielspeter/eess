//! `npm run check:ledger` (eess's `scripts/check-ledger.mjs`) with no JavaScript.
//!
//!   md-ledger <repository root>          the gate: the same stderr, the same exit code
//!   md-ledger <repository root> --dump   what feeds the verdict, per record, as JSON on stdout
//!   md-ledger --rule-ids                 every `ledger/…` id the gate can emit, one a line
//!   md-ledger <repository root> --sabotage <member>:dead-member …   a non-vacuity probe (`crate::sabotage`)
//!   md-ledger <repository root> --sabotage list                     the members, read from the lanes
use eess_kernel::fail::Fail;
use std::path::Path;
use std::time::Instant;

use rayon::prelude::*;
use serde_json::{Value, json};

use crate::ledger::{Ctx, Doc, DocLane, Grammar, Lane, StateReader};
use crate::ledger_findings::{self as kernel, Receipt, Rule, V};
use crate::mention::{read_text_or_why, walk};
use crate::{ledger, ledger_lanes, tasks};
use eess_kernel::glob::Glob;

const DEFAULT_BOARD_FILES: [&str; 5] = [
    "ROADMAP.md",
    "BUGS.md",
    "REFINEMENT.md",
    "SUPPORT.md",
    "README.md",
];

// `walkFiles` (copied from md-mention-rule): every file under `dir`, each directory sorted by
// name, symlinks left out.

/// picomatch for `<dir>/**`: a path under the folder with no dot segment below it.
fn in_folder(dir: &str, rel: &str) -> bool {
    rel.strip_prefix(dir)
        .and_then(|r| r.strip_prefix('/'))
        .is_some_and(|rest| !rest.is_empty() && !rest.split('/').any(|s| s.starts_with('.')))
}

/// `laneDirectories`: the directories of `work/`, sorted as JavaScript sorts strings.
fn lane_directories(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root.join("work")) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|k| k.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort_by_key(|n| n.encode_utf16().collect::<Vec<u16>>());
    names
}

struct Finished {
    violations: Vec<V>,
    examined: u64,
}

/// `unreadBoxFindings` (scripts/lib/finished-not-closed.mjs)
fn unread_box_findings(doc: &Doc, unread: &[&tasks::TaskBox]) -> Vec<V> {
    let mut out = Vec::new();
    let mut marks: Vec<(String, Vec<u64>)> = Vec::new();
    for b in unread {
        if b.state == "malformed" {
            out.push(V {
                rule: "md/malformed-box".into(),
                rule_id: Some("md/malformed-box".into()),
                element: format!("{}:{}", doc.rel, b.line),
                file: doc.file.clone(),
                line: b.line,
                message: format!("every other box of this open record is done, and this one (mark `{}`) is not a box GFM reads, so whether the record is finished cannot be told.", b.mark),
                suggestion: Some(format!("Write the mark you meant as `[{}]` followed by a space and the item's text.", b.mark)),
                bypass: true,
                ..V::default()
            });
            continue;
        }
        match marks.iter_mut().find(|(m, _)| *m == b.mark) {
            Some((_, lines)) => lines.push(b.line),
            None => marks.push((b.mark.clone(), vec![b.line])),
        }
    }
    for (mark, lines) in marks {
        out.push(V {
            rule: "md/undeclared-box-mark".into(),
            rule_id: Some("md/undeclared-box-mark".into()),
            element: format!("{} [{mark}]", doc.rel),
            file: doc.file.clone(),
            line: lines[0],
            message: format!(
                "every other box of this open record is done, and `[{mark}]` (line {}) is a mark this lane did not declare, so whether the record is finished cannot be told.",
                lines.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")
            ),
            suggestion: Some(format!("Declare it in the lane's `marks`: {{ '{mark}': 'open' }} if the work is not finished, or 'done' only if it is.")),
            bypass: true,
            ..V::default()
        });
    }
    out
}

/// What `findFinishedNotClosed` reads off one document of a lane.
struct OpenRecord<'a> {
    state: &'a str,
    line: u64,
    boxes: Vec<&'a tasks::TaskBox>,
}
fn open_record<'a>(lane: &Lane, doc: &Doc, d: &'a DocLane) -> Option<OpenRecord<'a>> {
    // A record in its lane's done folder is closed by placement: the preset's own test,
    // `/${relPath}`.includes(folder), where the folder is written `/completed/` (eess bug 0670,
    // record 0004: stock 8595143's script wrapped it in slashes again, so the skip never fired).
    let slashed = format!("/{}", doc.rel);
    if lane
        .done_folders
        .iter()
        .any(|f| slashed.contains(f.as_str()))
    {
        return None;
    }
    let found = d.all.first()?;
    let state = found.state.as_deref()?;
    if lane.terminal.iter().any(|t| t == state) {
        return None;
    }
    Some(OpenRecord {
        state,
        line: found.line,
        boxes: d.boxes.iter().filter(|b| b.state != "unjudged").collect(),
    })
}

/// `findFinishedNotClosed`, one lane.
fn finished_not_closed(lane: &Lane, docs: &[&Doc], read: &[DocLane], out: &mut Finished) {
    let mut lane_examined = 0;
    for (doc, d) in docs.iter().zip(read) {
        let Some(record) = open_record(lane, doc, d) else {
            continue;
        };
        lane_examined += 1;
        if record.boxes.is_empty() || record.boxes.iter().any(|b| b.state == "open") {
            continue;
        }
        let unread: Vec<&tasks::TaskBox> = record
            .boxes
            .iter()
            .copied()
            .filter(|b| b.state == "undeclared" || b.state == "malformed")
            .collect();
        if !unread.is_empty() {
            out.violations.extend(unread_box_findings(doc, &unread));
            continue;
        }
        out.violations.push(V::plain(
            crate::rule_ids::ledger::FINISHED_NOT_CLOSED,
            &doc.rel,
            &doc.file,
            record.line,
            format!(
                "every one of this record's {} ledger box(es) is ticked and none is open, but State is \"{}\" — so the board counts finished work as outstanding.",
                record.boxes.len(),
                record.state
            ),
        ).why(
            Some("the board is what a reader uses to decide what is left, and a record that is done but open makes the backlog larger than the work"),
            Some(format!("Close it — set a terminal State ({}) and move it to the lane's done-folder — or, if something IS still owed, write that box down. A ledger with nothing open is a claim that nothing is.", lane.terminal.join(" / "))),
        ));
    }
    if lane_examined == 0 {
        let root = lane.root();
        let message = if docs.is_empty() {
            format!(
                "{root} loaded NO documents at all, so ledger/finished-not-closed examined nothing in this lane — the selector is wrong, not the corpus empty."
            )
        } else {
            format!(
                "{root} loaded {} document(s) and none of them was an OPEN record, so ledger/finished-not-closed examined nothing in this lane.",
                docs.len()
            )
        };
        out.violations.push(V { rule: crate::rule_ids::ledger::FINISHED_NOT_CLOSED_EXAMINED_NOTHING.into(), rule_id: None, element: root.clone(), file: root, line: 1, message, bypass: true, ..V::default() }.why(
            Some("a rule that examined nothing cannot fail, and reporting that as a pass is a verdict built from a default rather than from evidence (ADR-010)"),
            Some("If the lane really has no open records, say so. Otherwise the selector or the state vocabulary is wrong — check `roots`, `doneFolders` and `states`.".to_string()),
        ));
    }
    out.examined += lane_examined;
}

fn dump(lanes: &[Lane], scans: &[(Vec<&Doc>, Vec<DocLane>)]) -> Value {
    let g = Grammar::new();
    let lanes: Vec<Value> = lanes
        .iter()
        .zip(scans)
        .map(|(lane, (docs, read))| {
            let records: Vec<Value> = docs
                .iter()
                .zip(read)
                .map(|(doc, d)| {
                    let state = d.all.first().map(|s| json!({ "state": s.state, "raw": s.raw, "line": s.line }));
                    let boxes: Vec<Value> = d
                        .boxes
                        .iter()
                        .map(|b| json!({ "mark": b.mark, "state": b.state, "text": b.text, "line": b.line, "disposed": g.is_disposed(&b.text), "deferred": g.is_deferred(&b.text) }))
                        .collect();
                    let open = open_record(lane, doc, d).map(|r| {
                        json!({
                            "state": r.state,
                            "line": r.line,
                            "boxes": r.boxes.len(),
                            "open": r.boxes.iter().filter(|b| b.state == "open").count(),
                            "unread": r.boxes.iter().filter(|b| b.state == "undeclared" || b.state == "malformed").count(),
                        })
                    });
                    json!({ "relPath": doc.rel, "board": d.board, "state": state, "states": d.all.len(), "done": d.done, "boxes": boxes, "openRecord": open })
                })
                .collect();
            json!({ "lane": lane.name, "records": records })
        })
        .collect();
    Value::Array(lanes)
}

/// The members of the gate's receipt, in its order: one per lane (`honestyAtClose`), then the
/// gate's own checks. What `--sabotage` can take.
pub fn sabotage_members(lanes: &[Lane]) -> Vec<crate::sabotage::Member> {
    let mut names: Vec<String> = lanes
        .iter()
        .map(|l| format!("honesty-at-close/{}", l.name))
        .collect();
    names.extend(
        [
            "uncovered-lanes",
            "unclaimed-documents",
            "claimed-twice",
            "lane-done-vacuous",
            "finished-not-closed",
        ]
        .map(String::from),
    );
    names
        .into_iter()
        .map(|name| crate::sabotage::Member {
            name,
            kinds: crate::sabotage::RECEIPT,
        })
        .collect()
}

/// Every Markdown file under `work/`, read and parsed once; each document keeps what its lanes
/// read of its tree, not the tree (finding 4547).
fn read_documents(root: &Path, root_text: &str, lanes: &[Lane]) -> Result<Vec<Doc>, Fail> {
    let mut paths = Vec::new();
    if std::fs::symlink_metadata(root.join("work")).is_ok_and(|m| m.is_dir()) {
        walk(&root.join("work"), "work", &mut paths);
    }
    paths.retain(|p| p.ends_with(".md"));
    paths
        .into_par_iter()
        .map(|rel| {
            let marks: Vec<&[(String, String)]> = lanes
                .iter()
                .filter(|lane| in_folder(&lane.dir, &rel))
                .map(|lane| lane.marks.as_slice())
                .collect();
            read_text_or_why(root, &rel).map(|text| Doc::load_for(root_text, rel, text, &marks))
        })
        .collect()
}

/// Each lane's documents, and what one reader of the lane, shared by every thread, read of each
/// (finding 4621).
fn scan_lanes<'d>(lanes: &[Lane], all: &'d [Doc]) -> Vec<(Vec<&'d Doc>, Vec<DocLane>)> {
    lanes
        .iter()
        .map(|lane| {
            let docs: Vec<&Doc> = all
                .iter()
                .filter(|d| in_folder(&lane.dir, &d.rel))
                .collect();
            let ctx = Ctx::new(lane);
            let read: Vec<DocLane> = docs.par_iter().map(|doc| ctx.analyse(doc)).collect();
            (docs, read)
        })
        .collect()
}

/// `findUncoveredLanes`: a directory of work/ no lane claims must hold no State:-shaped record.
fn uncovered_lanes(
    root_text: &str,
    lanes: &[Lane],
    all: &[Doc],
    grammar: &Grammar,
    work_dirs: &[String],
) -> Receipt {
    let mut uncovered = Receipt::default();
    let unread = StateReader::new(&[], &["State"]);
    // `claimedTopSegments`: the second segment of each lane's root.
    let claimed: Vec<&str> = lanes
        .iter()
        .filter_map(|l| l.dir.split('/').nth(1))
        .collect();
    for name in work_dirs {
        if claimed.contains(&name.as_str()) {
            continue;
        }
        uncovered.examined += 1;
        let dir = format!("work/{name}");
        let records = all
            .par_iter()
            .filter(|d| in_folder(&dir, &d.rel) && !DEFAULT_BOARD_FILES.contains(&d.base()))
            .filter(|d| !unread.states_in(grammar, &d.prose()).is_empty())
            .count();
        if records > 0 {
            uncovered.v.push(V::plain(
                crate::rule_ids::ledger::UNCOVERED_LANE,
                &dir,
                &format!("{root_text}/{dir}"),
                1,
                format!("{dir}/** carries {records} State:-shaped record(s) but no LANES entry in check-ledger.mjs scans it — the per-lane summary would omit it silently."),
            ).why(Some("a lane the gate does not know about is unread, and the per-lane summary looks exhaustive precisely because it is itemised (bug 0121)"), None));
        }
    }

    uncovered
}

/// A rule of the ledger's own that no document may meet (`notExist()`): what it says.
struct Absence<'a> {
    description: &'a str,
    id: &'a str,
    because: &'a str,
    suggestion: &'a str,
}

impl Absence<'_> {
    /// The rule over the documents `selected` (of `documents`, all of work/), filtered as the gate
    /// filters it.
    fn violations(
        &self,
        selected: &[&&Doc],
        documents_empty: bool,
        texts: &dyn Fn(&str) -> Option<String>,
        stderr: &mut crate::ledger_findings::Writes,
    ) -> Receipt {
        let rule = Rule {
            words: &eess_kernel::words::TYPESCRIPT,
            description: self.description,
            id: Some(self.id),
            expect_empty: false,
            asserts_cardinality: true,
            because: Some(self.because),
            suggestion: Some(self.suggestion),
        };
        let found: Vec<V> = selected
            .iter()
            .map(|d| {
                V {
                    rule: self.description.to_string(),
                    rule_id: Some(self.id.to_string()),
                    element: d.rel.clone(),
                    file: d.file.clone(),
                    line: 1,
                    message: format!("{} should not exist", d.rel),
                    bypass: false,
                    ..V::default()
                }
                .why(Some(self.because), Some(self.suggestion.to_string()))
            })
            .collect();
        let collected = Receipt {
            v: found,
            examined: selected.len() as u64,
            source_empty: selected.is_empty() && documents_empty,
            ..Receipt::default()
        };
        kernel::violations(&rule, collected, texts, stderr)
    }
}

/// `laneClaims`: every document under work/ is claimed by exactly one selection (a lane's root, or
/// an `UNLANED` glob).
struct Claims {
    documents: usize,
    selections: usize,
    unclaimed: Receipt,
    claimed_twice: Receipt,
}

fn lane_claims(
    config: &ledger_lanes::LedgerLanes,
    all: &[Doc],
    texts: &dyn Fn(&str) -> Option<String>,
    stderr: &mut crate::ledger_findings::Writes,
) -> Result<Claims, Fail> {
    let lanes = &config.lanes;
    let documents: Vec<&Doc> = all.iter().filter(|d| in_folder("work", &d.rel)).collect();
    let mut selections: Vec<String> = lanes
        .iter()
        .map(|l| format!("reside in folder {}", l.root()))
        .collect();
    selections.extend(config.unlaned.iter().map(|u| {
        format!(
            "reside in {} {}",
            if u.glob.ends_with("/**") {
                "folder"
            } else {
                "file"
            },
            u.glob
        )
    }));
    let unlaned_globs: Vec<Glob> = config
        .unlaned
        .iter()
        // `resideInFolder` / `resideInFile`: picomatch, which negates a glob led by `!` (finding 5627).
        .map(|u| Glob::negatable(&u.glob, false))
        .collect::<Result<_, _>>()?;
    let claims_of = |d: &Doc| {
        lanes.iter().filter(|l| in_folder(&l.dir, &d.rel)).count()
            + unlaned_globs.iter().filter(|g| g.is_match(&d.rel)).count()
    };
    let mut pairs = Vec::new();
    for i in 0..selections.len() {
        for j in i + 1..selections.len() {
            pairs.push(format!("{} and {}", selections[i], selections[j]));
        }
    }
    let unclaimed = Absence {
        description: &format!("that not ({}) should not exist", selections.join(" or ")),
        id: crate::rule_ids::ledger::UNCLAIMED_DOCUMENT,
        because: "a document under work/ that no lane reads and no one declared unlaned is unread by this gate without a word (plan 0481)",
        suggestion: "Move it into a lane, or add its folder to UNLANED in scripts/lib/ledger-lanes.mjs if it is meant to sit outside every lane.",
    }
    .violations(
        &documents
            .iter()
            .filter(|d| claims_of(d) == 0)
            .collect::<Vec<_>>(),
        documents.is_empty(),
        texts,
        stderr,
    );
    let claimed_twice = Absence {
        description: &format!("that {} should not exist", pairs.join(" or ")),
        id: crate::rule_ids::ledger::CLAIMED_TWICE,
        because: "a document two selections claim is read under two lanes' words (plan 0481)",
        suggestion: "Narrow LANES or UNLANED in scripts/lib/ledger-lanes.mjs so one selection claims it.",
    }
    .violations(
        &documents
            .iter()
            .filter(|d| claims_of(d) > 1)
            .collect::<Vec<_>>(),
        documents.is_empty(),
        texts,
        stderr,
    );
    Ok(Claims {
        documents: documents.len(),
        selections: selections.len(),
        unclaimed,
        claimed_twice,
    })
}

/// What the report says of the claims: the documents under work/, the selections, and how many
/// documents no selection claims and two claim.
struct ClaimCounts {
    documents: usize,
    selections: usize,
    unclaimed: usize,
    twice: usize,
}

/// `findLaneDoneVacuity`: a lane with a terminal vocabulary that scanned no done-item.
fn lane_done_vacuity(lanes: &[Lane], stats: &[ledger::Stats]) -> Receipt {
    let mut vacuous = Receipt::default();
    for (lane, s) in lanes.iter().zip(stats) {
        if lane.terminal.is_empty() {
            continue;
        }
        vacuous.examined += 1;
        if s.done_items > 0 {
            continue;
        }
        vacuous.v.push(V {
            rule: crate::rule_ids::ledger::LANE_DONE_VACUOUS.into(),
            rule_id: None,
            element: lane.name.clone(),
            file: String::new(),
            line: 0,
            message: format!(
                "lane \"{}\" scanned zero done-items, but declares a real terminalStates vocabulary ({}) — every predicate and peek honestyAtClose runs for this lane shares the same done/state determination, so this is either a genuinely fresh lane (declare it with expectEmptyDone: true in its LANES entry, and remove that once it has real content) or a corrupted selector/doneFolders/terminalStates config silently excluding every item in this lane.",
                lane.name,
                lane.terminal.join(", ")
            ),
            because: Some("a corruption of the shared done/state determination scoped to one lane produces zero violations from every rule in that lane, with no other trace".into()),
            bypass: true,
            ..V::default()
        });
    }

    vacuous
}

/// The gate's report rows: one per lane, then the lanes, then the claims.
fn report_rows(
    lanes: &[Lane],
    stats: &[ledger::Stats],
    (work_dirs, uncovered_count): (usize, usize),
    (claims, unlaned): (&ClaimCounts, usize),
) -> String {
    let mut out = String::new();
    let mut say = |text: &str| {
        out.push_str(text);
        out.push('\n');
    };
    let row = |label: &str, detail: &str| format!("  {label:<11}{detail}");
    say("");
    say("check:ledger · honesty at close");
    for (lane, s) in lanes.iter().zip(stats) {
        let note = if lane.terminal.is_empty() {
            "no terminal state — box-disposition check never runs on this lane"
        } else {
            "ledger-checked"
        };
        say(&row(
            &lane.name,
            &format!(
                "{} scanned · {} with a readable State · {} done ({note})",
                s.scanned, s.with_readable_state, s.done_items
            ),
        ));
    }
    say(&row(
        "lanes",
        &format!(
            "{} declared · {} work/ director{} · {uncovered_count} uncovered",
            lanes.len(),
            work_dirs,
            if work_dirs == 1 { "y" } else { "ies" }
        ),
    ));
    say(&row(
        "claims",
        &format!(
            "{} documents under work/ · {} selections ({} lanes + {unlaned} unlaned) · {} unclaimed · {} claimed twice",
            claims.documents,
            claims.selections,
            lanes.len(),
            claims.unclaimed,
            claims.twice
        ),
    ));
    out
}

/// `--format json|github` (the machine-readable report; any other value is the terminal's) and
/// the repository's root (the first argument that is not an option or the format's value).
fn format_and_root(
    args: &[String],
) -> (
    Option<eess_kernel::report::OutputFormat>,
    std::path::PathBuf,
) {
    let format_at = args.iter().position(|a| a == "--format");
    let format = format_at
        .and_then(|i| args.get(i + 1))
        .filter(|f| matches!(f.as_str(), "json" | "github"))
        // Only `json` and `github` reach here, so no environment is read (`auto`'s detection).
        .and_then(|f| {
            eess_kernel::report::OutputFormat::parse(f, &eess_kernel::Invocation::default())
        });
    let root_arg = args
        .iter()
        .enumerate()
        .find(|(i, a)| !a.starts_with("--") && format_at.is_none_or(|f| *i != f + 1))
        .map(|(_, a)| a.clone())
        .unwrap_or_else(|| ".".to_string());
    let root =
        std::fs::canonicalize(&root_arg).unwrap_or_else(|_| Path::new(&root_arg).to_path_buf());
    (format, root)
}

/// `LANES` and `UNLANED`: the repository's own module, read as data, no compiled-in copy; a
/// module this reader cannot read ends the run (exit 2).
fn lanes_or_exit(root: &Path) -> ledger_lanes::LedgerLanes {
    match ledger_lanes::read(root) {
        Ok(c) => c,
        Err(why) => {
            eprintln!(
                "eess-md-native ledger: cannot read {} as data: {why}",
                ledger_lanes::MODULE
            );
            std::process::exit(2);
        }
    }
}

/// The run's time as the gate writes it: `812ms`, or `1.27s` from a second on.
fn elapsed_text(started: Instant) -> String {
    let ms = started.elapsed().as_millis();
    if ms < 1000 {
        format!("{ms}ms")
    } else {
        format!("{:.2}s", ms as f64 / 1000.0)
    }
}

/// `--sabotage list` prints the members; `--sabotage <member>:<kind>` installs the probe.
fn sabotage_requested(request: crate::sabotage::Request, lanes: &[Lane]) {
    match request {
        crate::sabotage::Request::Off => {}
        crate::sabotage::Request::List => crate::sabotage::print_list(&sabotage_members(lanes)),
        crate::sabotage::Request::On(items) => {
            crate::sabotage::install("ledger", items, &sabotage_members(lanes))
        }
    }
}

/// `findFinishedNotClosed` over every lane.
fn finished_receipt(lanes: &[Lane], scans: &[(Vec<&Doc>, Vec<DocLane>)]) -> Finished {
    let mut finished = Finished {
        violations: Vec::new(),
        examined: 0,
    };
    for (lane, (docs, read)) in lanes.iter().zip(scans) {
        finished_not_closed(lane, docs, read, &mut finished);
    }
    finished
}

/// `--format json|github`: what the rules wrote while they ran goes to stderr as it does on the
/// terminal path, the report to stdout; the script catches what `reportViolations` throws and
/// exits 1.
fn report_machine(
    parts: Vec<Receipt>,
    format: eess_kernel::report::OutputFormat,
    root_text: &str,
    stderr: &crate::ledger_findings::Writes,
) -> ! {
    let (report, count, threw) = kernel::emit(parts, format, root_text);
    for line in &stderr.stderr {
        eprintln!("{}", line.strip_suffix('\n').unwrap_or(line));
    }
    print!("{report}");
    std::process::exit(i32::from(threw || count > 0));
}

/// `--sabotage <member>:dead-member`: that member's receipt is `collectResult([], { examined: 0 })`.
fn sabotage_dead_members(lanes: &[Lane], parts: &mut [Receipt]) {
    if !crate::sabotage::active() {
        return;
    }
    let named = sabotage_members(lanes);
    if named.len() != parts.len() {
        eprintln!(
            "eess-md-native ledger: the receipt has {} members, `--sabotage list` names {}",
            parts.len(),
            named.len()
        );
        std::process::exit(3);
    }
    for (part, member) in parts.iter_mut().zip(named) {
        *part = crate::sabotage::receipt_of(&member.name, std::mem::take(part));
    }
    crate::sabotage::all_applied();
}

/// The verdict's own findings (`emitter/…`), made when the receipt was merged and gated by its
/// evidence, in a list of their own.
struct EmitterFindings(Vec<V>);

fn gate_verdict(parts: Vec<Receipt>) -> EmitterFindings {
    let (merged, by_merge) = kernel::merge(parts, &eess_kernel::words::TYPESCRIPT);
    let (verdict, by_gate) = kernel::evidence_gate(merged);
    let own = (by_merge + by_gate).min(verdict.v.len());
    let start = verdict.v.len() - own;
    EmitterFindings(
        verdict
            .v
            .into_iter()
            .skip(start)
            .filter(|v| {
                v.rule_id
                    .as_deref()
                    .is_some_and(|id| id.starts_with("emitter/"))
            })
            .collect(),
    )
}

/// The report's last line between blank ones: the verdict, with the counts it rests on.
fn closing_line(
    lanes: &[Lane],
    stats: &[ledger::Stats],
    (violations, emitter, finished_examined): (usize, usize, u64),
    elapsed: &str,
) -> String {
    let scanned: u64 = stats.iter().map(|s| s.scanned).sum();
    let done_count: u64 = stats.iter().map(|s| s.done_items).sum();
    let readable: u64 = stats.iter().map(|s| s.with_readable_state).sum();
    if violations == 0 && emitter == 0 {
        let per_lane: Vec<String> = lanes
            .iter()
            .zip(stats)
            .map(|(l, s)| format!("{} {}", s.scanned, l.name))
            .collect();
        format!(
            "\n  ✓ honesty at close — {done_count} done-items across {scanned} records ({}), {readable} with a readable State, {finished_examined} of them still open (checked for finished-but-open), 0 findings ({elapsed})\n\n",
            per_lane.join(" + "),
        )
    } else {
        format!(
            "\n  ✗ honesty at close — {} finding(s) across {done_count} done-items ({elapsed})\n\n",
            violations + emitter,
        )
    }
}

/// The report's findings: each violation (path relative to the root), or the reconciled line, and
/// the emitter's evidence when there is some.
fn findings_lines(root_text: &str, violations: &[V], emitter_findings: &[&V]) -> String {
    let mut out = String::new();
    let mut say = |text: &str| {
        out.push_str(text);
        out.push('\n');
    };
    let row = |label: &str, detail: &str| format!("  {label:<11}{detail}");
    let evidence_ok = emitter_findings.is_empty();
    if !violations.is_empty() {
        say(&row("findings", &format!("✗ {}", violations.len())));
        say("");
        for v in violations {
            let rel = match v.file.strip_prefix(root_text) {
                Some(rest) => rest.strip_prefix(['/', '\\']).unwrap_or(rest),
                None => &v.file,
            };
            say(&format!(
                "    {rel}:{}  {}\n      {}",
                v.line,
                v.rule,
                v.message.split('\n').next().unwrap_or_default()
            ));
        }
    } else if evidence_ok {
        say(&row("findings", "✓ every done-item reconciled"));
    } else {
        say(&row(
            "findings",
            "— no findings, but this run carries no evidence (see below)",
        ));
    }
    if !evidence_ok {
        say("");
        say("  evidence:");
        for v in emitter_findings {
            say(&format!(
                "    {}  {}",
                v.rule_id.as_deref().unwrap_or_default(),
                v.message
            ));
        }
        say(
            "    → in this gate that means one of its evidence members examined nothing: fix the check that stopped examining, or pass declaredEmpty: true to that member's collectResult.",
        );
    }
    out
}

pub fn main(mut args: Vec<String>) -> Result<(), Fail> {
    let started = Instant::now();
    if args.iter().any(|a| a == "--rule-ids") {
        crate::rule_ids::print(crate::rule_ids::ledger::ALL);
    }
    let sabotage = crate::sabotage::take("ledger", &mut args);
    let dumping = args.iter().any(|a| a == "--dump");
    let (format, root) = format_and_root(&args);
    let root_text = root.to_string_lossy().into_owned();
    let config = lanes_or_exit(&root);
    sabotage_requested(sabotage, &config.lanes);
    let elapsed = || elapsed_text(started);

    // Every Markdown file under work/, read and parsed once.
    let all = read_documents(&root, &root_text, &config.lanes)?;
    let stage = |what: &str| {
        if std::env::var_os("MD_LEDGER_TIME").is_some() {
            eprintln!("[time] {what}: {} ms", started.elapsed().as_millis());
        }
    };
    stage("walked, read and parsed");
    let texts = |file: &str| all.iter().find(|d| d.file == file).map(|d| d.text.clone());
    let grammar = Grammar::new();
    let mut stderr = crate::ledger_findings::Writes::default();

    // Per-lane scan.
    let lanes = &config.lanes;
    let scans = scan_lanes(lanes, &all);
    stage("lanes read");
    if dumping {
        // `--dump` reaches no receipt: a sabotage asked for with it is never applied, and refuses.
        crate::sabotage::all_applied();
        println!("{}", dump(lanes, &scans));
        return Ok(());
    }
    let stats: Vec<ledger::Stats> = scans.iter().map(|(_, read)| ledger::stats(read)).collect();
    let results: Vec<Receipt> = lanes
        .iter()
        .zip(&scans)
        .map(|(lane, (docs, read))| {
            ledger::honesty_at_close(&grammar, lane, docs, read, &texts, &mut stderr)
        })
        .collect();

    let work_dirs = lane_directories(&root);
    let uncovered = uncovered_lanes(&root_text, lanes, &all, &grammar, &work_dirs);
    let Claims {
        documents,
        selections,
        unclaimed,
        claimed_twice,
    } = lane_claims(&config, &all, &texts, &mut stderr)?;
    let claim_counts = ClaimCounts {
        documents,
        selections,
        unclaimed: unclaimed.v.len(),
        twice: claimed_twice.v.len(),
    };
    let vacuous = lane_done_vacuity(lanes, &stats);

    // `findFinishedNotClosed`
    let finished = finished_receipt(lanes, &scans);
    let finished_examined = finished.examined;

    // One receipt, used by the verdict.
    let uncovered_count = uncovered.v.len();
    let mut parts: Vec<Receipt> = results;
    parts.extend([
        uncovered,
        unclaimed,
        claimed_twice,
        vacuous,
        Receipt::of(finished.violations, finished_examined),
    ]);
    sabotage_dead_members(lanes, &mut parts);
    let violations: Vec<V> = parts.iter().flat_map(|p| p.v.iter().cloned()).collect();
    if let Some(format) = format {
        report_machine(parts, format, &root_text, &stderr);
    }
    let verdict = gate_verdict(parts);
    let emitter_findings: Vec<&V> = verdict.0.iter().collect();

    let mut out = String::new();
    for line in &stderr.stderr {
        out.push_str(line);
        if !line.ends_with('\n') {
            out.push('\n');
        }
    }
    let evidence_ok = emitter_findings.is_empty();
    out.push_str(&report_rows(
        lanes,
        &stats,
        (work_dirs.len(), uncovered_count),
        (&claim_counts, config.unlaned.len()),
    ));
    out.push_str(&findings_lines(&root_text, &violations, &emitter_findings));
    out.push_str(&closing_line(
        lanes,
        &stats,
        (violations.len(), emitter_findings.len(), finished_examined),
        &elapsed(),
    ));
    eprint!("{out}");
    // Leave without freeing the parsed trees: the process is over.
    std::process::exit(i32::from(!violations.is_empty() || !evidence_ok));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// eess bug 0670 (record 0004, finding 6089): a record in its lane's done folder, written
    /// `/completed/` as the lanes write it, is closed by placement and skipped, so a `Draft` there
    /// with every box ticked is not reported finished-not-closed nor counted examined. Stock
    /// 8595143 searched `//completed//` and reported it.
    #[test]
    fn a_record_in_its_done_folder_is_skipped() {
        let lane = Lane {
            name: "plans".into(),
            dir: "work/plans".into(),
            done_folders: vec!["/completed/".into()],
            board_files: Vec::new(),
            marks: Vec::new(),
            states: vec!["Draft".into(), "Done".into()],
            terminal: vec!["Done".into()],
            labels: vec!["State".into()],
            close_in_place: false,
            expect_empty_headers: false,
            words: eess_kernel::words::Words::default(),
        };
        let text =
            "# Plan 0001: x\n\n**State:** Draft\n\n## Verification\n\n- [x] built\n- [x] tested\n";
        let at = |rel: &str| {
            let doc = Doc::load("/r", rel.into(), text.into());
            let read = Ctx::new(&lane).analyse(&doc);
            let mut out = Finished {
                violations: Vec::new(),
                examined: 0,
            };
            finished_not_closed(&lane, &[&doc], &[read], &mut out);
            let ids: Vec<String> = out.violations.iter().map(|v| v.rule.clone()).collect();
            (ids, out.examined)
        };
        assert_eq!(
            at("work/plans/completed/0001-x.md"),
            (
                vec![crate::rule_ids::ledger::FINISHED_NOT_CLOSED_EXAMINED_NOTHING.to_string()],
                0
            )
        );
        assert_eq!(
            at("work/plans/0001-x.md"),
            (
                vec![crate::rule_ids::ledger::FINISHED_NOT_CLOSED.to_string()],
                1
            )
        );
    }
}
