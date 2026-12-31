"""The sabotage matrix of eess-py's reading, scopes, names, resolution and rules (plan 0686, tasks 6, 8, 17 to 19,
24 to 27, 30 to 41, 43 and 93; spikes 0693, 0695 and 0759).

Each row breaks one rule of `src/scopes.rs`, `src/scopes/names.rs`, `src/scopes/refusals.rs`, `src/scopes/code.rs`, `src/resolve.rs`, `src/plan.rs`,
`src/project.rs`, `src/judge.rs`, `src/hints.rs`, `src/facts.rs`, `src/arguments.rs`, `src/globs.rs`, `src/names/*.rs`, `src/settle.rs`,
`src/imports.rs`, `src/missing.rs`, `src/cycles.rs`, `src/modules.rs`, `src/bindings.rs`, `src/body.rs`, `src/own_path.rs`, `src/defined.rs`, `src/classes.rs`, `src/handlers.rs`, `src/variables.rs`,
`src/comments.rs`, `src/waivers.rs`, `src/targets.rs`, `src/words.rs`, `src/disk.rs`, `src/text.rs`, `src/escapes.rs`, `src/characters.rs` or `src/lib.rs`, or of the kernel's walk, rule reader, terminal,
filters, causes (`undecided.rs`), a run's fold of what is told again (`dedupe.rs`, bug 0782), patterns (`jsre.rs`), exclusion parser and a host's stamps (`derived.rs`, and `door.rs`'s `Fingerprint::seen`), what a read of a path that had changed just before was given (`door.rs`, plan 1102) and its bounded map's entry let go (`bounded.rs`) where eess-py is the
first to use them, by one text
replacement, and the crate's unit tests, its parse, facts, resolution and rule cases
(`tests/parse_cases.rs`, `tests/facts_cases.rs`, `tests/resolve_cases.rs`, `tests/resolve_limits.rs`, `tests/rule_cases.rs`, of what a finding says,
`tests/words.rs`, and of a kept handle,
`tests/reads_once.rs`, and of a text parsed once and an import read once, `tests/parses_once.rs` and `tests/readings_once.rs`, and of one read held at a time, `tests/one_read_held.rs`), the
laws of its rules (`tests/rule_laws.rs`, and of their runs, `tests/rule_runs.rs`)
or the kernel's `file_walk`, `recorded_rule`, `terminal`, `exclusion_comments`, `derived`, `door`, `filters`, `glob_syntax`, `undecided`, `dedupe`, `jsre` and `bounded` tests must go red under it, or, for a
row that breaks the seam's relay or its handles (task 84) or a library's pool (task 82), the seam's unit tests, its `tests/threads.rs` and the kernel's `tests/pool_started.rs`, or, for one
that breaks how eess-md's engine names a corpus (task 82), that crate's tests of its commands and the seam's `named_corpora`: a row that
stays green names a rule no recorded case holds, and one whose run ends in no test that failed (it does not build, or runs past its
time) is no answer, which is no better (bug 1217). It runs in a copy of the native tree, never the checkout, so a run stopped
half way leaves nothing broken.

    python3 -I native/crates/eess-py-native/tests/sabotage.py [--target <dir>] [row substring ...]
    python3 -I native/crates/eess-py-native/tests/sabotage.py --check

`--check` runs nothing: it says whether each row finds its text exactly once in its file, in the
checkout. A row that finds it no time, or twice, guards nothing until it names the code again (bugs
0794 and 0830), and CI runs this on every pull request (in the `test` job, which merges need), where it runs no
row. It also refuses a row that changes nothing; a row of the merge base that is gone and not named in `RETIRED`
with a reason, and the same of each rule the recorded sets (`native/conformance/cases/py-rules/*/rules.json`) named
there (`RULES_RETIRED`), the base as `check:release` reads its own; a base that cannot be read, that holds neither
where it is not declared to hold none, or that reads as fewer than the floor; a source file named here that no row
breaks; a matrix or recorded sets under their coarse floors; and a judgement of its own that cannot report
(`self_check`).

The copy builds in a target folder of its own (`--target`, `native/target/sabotage` by default),
never the checkout's: Cargo shares a build between two copies of one workspace, and a sabotaged
build left in the checkout's folder would be taken for the checkout's own. Two to
six seconds a row once the first build is done (a few minutes cold): about a quarter of an hour for
every row.
`cargo` must be on the PATH.
"""

import argparse
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import time

NATIVE = pathlib.Path(__file__).resolve().parents[3]
CRATE = "crates/eess-py-native"
SCOPES = f"{CRATE}/src/scopes.rs"
NAMES = f"{CRATE}/src/scopes/names.rs"
RESOLVE = f"{CRATE}/src/resolve.rs"
ORDERS = f"{CRATE}/src/resolve/orders.rs"
OWN_PATH = f"{CRATE}/src/own_path.rs"
PLAN = f"{CRATE}/src/plan.rs"
PROJECT = f"{CRATE}/src/project.rs"
JUDGE = f"{CRATE}/src/judge.rs"
HINTS = f"{CRATE}/src/hints.rs"
FACTS = f"{CRATE}/src/facts.rs"
ARGUMENTS = f"{CRATE}/src/arguments.rs"
GLOBS = f"{CRATE}/src/globs.rs"
GLOB_SYNTAX = "crates/eess-kernel-native/src/glob_syntax.rs"
NAMED = f"{CRATE}/src/names.rs"
WAYS = f"{CRATE}/src/names/ways.rs"
NODES = f"{CRATE}/src/names/nodes.rs"
WALK_OF_NAMES = f"{CRATE}/src/names/walk.rs"
SOUGHT = f"{CRATE}/src/names/sought.rs"
REASONS = f"{CRATE}/src/names/reasons.rs"
MEANT = f"{CRATE}/src/names/meant.rs"
SETTLE = f"{CRATE}/src/settle.rs"
IMPORTS = f"{CRATE}/src/imports.rs"
MODULES = f"{CRATE}/src/modules.rs"
MISSING = f"{CRATE}/src/missing.rs"
BINDINGS = f"{CRATE}/src/bindings.rs"
BODY = f"{CRATE}/src/body.rs"
TARGETS = f"{CRATE}/src/targets.rs"
CYCLES = f"{CRATE}/src/cycles.rs"
READS = f"{CRATE}/src/cycles/reads.rs"
DEFINED = f"{CRATE}/src/defined.rs"
ELEMENTS = f"{CRATE}/src/elements.rs"
CLASSES = f"{CRATE}/src/classes.rs"
HANDLERS = f"{CRATE}/src/handlers.rs"
VARIABLES = f"{CRATE}/src/variables.rs"
HERITAGE = f"{CRATE}/src/heritage.rs"
COMPILED = f"{CRATE}/src/compiled.rs"
COMMENTS = f"{CRATE}/src/comments.rs"
REQUEST = f"{CRATE}/src/request.rs"
DISK = f"{CRATE}/src/disk.rs"
WAIVERS = f"{CRATE}/src/waivers.rs"
WORDS = f"{CRATE}/src/words.rs"
CHARACTERS = f"{CRATE}/src/characters.rs"
ESCAPES = f"{CRATE}/src/escapes.rs"
TEXT = f"{CRATE}/src/text.rs"
CHECKS = f"{CRATE}/src/checks.rs"
REFUSALS = f"{CRATE}/src/scopes/refusals.rs"
CODE = f"{CRATE}/src/scopes/code.rs"
GRAMMAR = f"{CRATE}/src/grammar.rs"
TOKENIZER = f"{CRATE}/src/tokenizer.rs"
PARSER = f"{CRATE}/vendor/ruff/ruff_python_parser/src"
LEXER = f"{PARSER}/lexer.rs"
INDENTATION = f"{PARSER}/lexer/indentation.rs"
EXPRESSION = f"{PARSER}/parser/expression.rs"
LIB = f"{CRATE}/src/lib.rs"
AUTHOR = f"{CRATE}/src/author.rs"
TERMINAL = "crates/eess-kernel-native/src/terminal.rs"
RULE_FILE = "crates/eess-kernel-native/src/rule_file.rs"
FILTERS = "crates/eess-kernel-native/src/filters.rs"
WALK = "crates/eess-kernel-native/src/file_walk.rs"
BUDGET = "crates/eess-kernel-native/src/budget.rs"
EXCLUSION = "crates/eess-kernel-native/src/exclusion_comments.rs"
MASK = "crates/eess-kernel-native/src/mask.rs"
TS_READER = "crates/eess-ts-native/src/reader.rs"
TS_MASK = "crates/eess-ts-native/src/reader/tsx_mask"
READER = "crates/eess-kernel-native/src/recorded_rule.rs"
PATTERNS = "crates/eess-kernel-native/src/jsre.rs"
DERIVED = "crates/eess-kernel-native/src/derived.rs"
DOOR = "crates/eess-kernel-native/src/door.rs"
BOUNDED = "crates/eess-kernel-native/src/bounded.rs"
SEAM = "crates/eess-seam"
MD = "crates/eess-md-native/src"
GHERKIN = "crates/eess-gherkin-native/src/plan.rs"
MERMAID = "crates/eess-mermaid-native/src/plan.rs"
CROSSVALIDATE = "crates/eess-crossvalidate-native/src/call.rs"
HANDLES = f"{SEAM}/src/handles.rs"
POOL = "crates/eess-kernel-native/src/pool.rs"
UNDECIDED = "crates/eess-kernel-native/src/undecided.rs"
NOTES = "crates/eess-kernel-native/src/notes.rs"
WORDS_KERNEL = "crates/eess-kernel-native/src/words.rs"
TOLD_AGAIN = "crates/eess-kernel-native/src/dedupe.rs"
CALLS = f"{SEAM}/src/kernel/calls.rs"
VACUITY = "crates/eess-kernel-native/src/vacuity.rs"
RESTS = f"{CRATE}/src/judge/rests.rs"
UNREAD = f"{CRATE}/src/unread.rs"
NOTHING_KEPT = f"{CRATE}/src/judge/kept_nothing.rs"
FRAMES = "crates/eess-kernel-native/src/code_frame.rs"
SESSION = "crates/eess-kernel-native/src/session.rs"
CLI = "crates/eess-kernel-native/src/cli.rs"
REPORT = "crates/eess-kernel-native/src/report.rs"
ROWS_FILTERED = "crates/eess-kernel-native/src/rows.rs"
KERNEL_WORDS = "crates/eess-kernel-native/src/words.rs"
TS_WAIVERS = "crates/eess-ts-native/src/eval.rs"
TS_SERVE = "crates/eess-ts-native/src/serve.rs"
TS_PROJECT = "crates/eess-ts-native/src/project.rs"
TS_HELD = "crates/eess-ts-native/src/held.rs"

# (what the row breaks, file, the text, its replacement)
ROWS = [
    # What a call back to a host's function crosses, and which handle a request made meanwhile is judged on (task 84):
    # the seam's, held by its own unit tests.
    ("handles: a request waits for a handle inside a function", HANDLES, "handles.iter().all(|h| h.doing == Doing::Asking)", "handles.iter().all(|_| false)"),
    ("handles: a handle made for a request that only had to wait", HANDLES, "handles.iter().all(|h| h.doing == Doing::Asking)", "handles.iter().all(|_| true)"),
    ("handles: a waiting request not told that the handle came to a function", HANDLES, "        self.lock()[at].doing = doing;\n        self.changed.notify_all();", "        self.lock()[at].doing = doing;"),
    ("handles: a waiting request not told that a handle is free", HANDLES, "        handle.doing = Doing::Nothing;\n        self.changed.notify_all();", "        handle.doing = Doing::Nothing;"),
    ("handles: a handle whose function answered given to another", HANDLES, "self.0.of.says(self.0.at, Doing::Judging);", "self.0.of.says(self.0.at, Doing::Nothing);"),
    ("handles: a handle asked to forget while it judges keeps what it read", HANDLES, "                handle.forget = true;", "                handle.forget = handle.doing == Doing::Nothing;"),
    ("handles: a handle free again before it forgot", HANDLES, "        } else if std::mem::take(&mut handle.forget) {", "        } else if std::mem::take(&mut handle.forget) && false {"),
    ("handles: a free handle asked to forget keeps what it read", HANDLES, "let free = |handle: &Handle| handle.doing == Doing::Nothing;", "let free = |handle: &Handle| handle.doing == Doing::Asking;"),
    ("relay: a host's panic passed over", f"{SEAM}/src/relay.rs", "Ok(panicked.map_or(judged, Err))", "drop(panicked);\n        Ok(judged)"),
    ("relay: where a panic on another thread happened is lost", f"{SEAM}/src/quiet.rs", "    WHERE.with(|w| w.set(caught.at));", "    drop(caught.at);"),
    ("relay: eess-py's request handed to the pool first", f"{SEAM}/src/lib.rs", 'Some("eess-py" | "eess" | "eess-gherkin" | "eess-mermaid") => Place::Here,', 'Some("eess" | "eess-gherkin" | "eess-mermaid") => Place::Here,'),
    ("relay: a kernel request written as json.dumps writes it handed to the pool", f"{SEAM}/src/lib.rs", 'Some("eess-py" | "eess" | "eess-gherkin" | "eess-mermaid") => Place::Here,', 'Some("eess-py") => Place::Here,'),
    ("handles: an engine that faulted kept, first in line", HANDLES, "        if faulted {\n", "        if false {\n"),
    ("handles: an engine that did not fault let go", HANDLES, "        if faulted {\n", "        if true {\n"),
    ("handles: a request judged on top of one that waits in the pool", HANDLES, ".judged(request, texts, Some(&mut asked), Waits::Apart)", ".judged(request, texts, Some(&mut asked), Waits::InThePool)"),
    ("handles: a recursion without an end not refused", HANDLES, "if Judging::depth() >= DEEPEST {", "if Judging::depth() >= usize::MAX {"),
    ("handles: how deep a thread is counted of every thread's", HANDLES, "if Judging::depth() >= DEEPEST {", "if self.lock().iter().filter(|h| h.doing == Doing::Asking).count() >= DEEPEST {"),
    ("handles: one more handle judges in the library's pool, not the first's", f"{SEAM}/src/lib.rs", "            own: self.own,\n", "            own: None,\n"),
    # On which corpus a rule of eess-md's is judged, and what of its verdict a host carries to the kernel's terminal (task 82):
    # eess-md's tests of its commands and the seam's `named_corpora`.
    ("corpora: a ticket believed without the key of its corpus", f"{MD}/cmd/named.rs", "        if loaded.key() != key {", "        if loaded.key() != key && key.is_empty() {"),
    ("corpora: a name of the plan the request does not say, judged on", f"{MD}/cmd/named.rs", ".find(|name| !corpora.contains_key(name))", ".find(|name| !corpora.contains_key(name) && name.is_empty())"),
    ("corpora: what a request says of its own not read", f"{MD}/cmd/serve.rs", "            let held = named.as_ref().unwrap_or(held);", "            let held = if named.is_some() { &*held } else { held };"),
    ("corpora: a corpus kept when its ticket was given back", f"{MD}/cmd/named.rs", ".retain(|ticket, _| loaded::loaded(*ticket).is_some());", ".retain(|ticket, _| loaded::loaded(*ticket).is_some() || *ticket < u64::MAX);"),
    ("corpora: another process's not refused by its own name", f"{SEAM}/src/md.rs", "Declined::CorpusOfAnotherProcess", "Declined::OperationNotRead"),
    ("corpora: one given back not refused by its own name", f"{SEAM}/src/md.rs", "Declined::CorpusReleased", "Declined::OperationNotRead"),
    ("context: the receipt after its filters", f"{MD}/cmd/serve.rs", '            let unfiltered = context || request["unfiltered"]', '            let unfiltered = request["unfiltered"]'),
    ("context: a rule without its id", FILTERS, '            ("id", &self.id),\n', ""),
    ("context: a rule without its reason", FILTERS, '            ("reason", &self.reason),\n', ""),
    ("context: a rule without what it excludes", FILTERS, "        let exclusions = self.exclusions.iter().map(Exclusion::said).collect();", "        let exclusions = self.exclusions.iter().take(0).map(Exclusion::said).collect();"),
    ("context: a pattern without its flags", FILTERS, 'json!({ "regex": source, "flags": flags })', 'json!({ "regex": source, "flags": &flags[..0] })'),
    ("context: a silent exclusion told as stale", FILTERS, "            if !places.is_empty() {\n                places.sort", "            if places.len() > 9 {\n                places.sort"),
    ("context: a rule that says all may be excluded, unheard", FILTERS, 'json!(self.expect_all_excluded)', "json!(false)"),
    # A waiver that waives nothing is a finding of its rule, an error, wherever the rule's project read the file (ADR-028, plan 1094).
    ("stale waivers: a rule with no finding reads none, as before ADR-028", FILTERS, "        kept.extend(stale_elsewhere(\n            session,\n            (ctx, sight),\n            (&named, &read),", "        kept.extend(stale_elsewhere(\n            session,\n            (ctx, sight),\n            (&None, &read),"),
    ("stale waivers: only the files the findings name are read", FILTERS, "    let rest = (&named, &of_findings);", "    let rest = (&None, &of_findings);"),
    ("stale waivers: beside a finding, none is a finding", FILTERS, "        result.extend(stale);\n    }\n    Filtered {", "        drop(stale);\n    }\n    Filtered {"),
    ("stale waivers: a refused lookup read from the disk", FILTERS, "                Lookup::Finding { .. } => continue,", "                Lookup::Finding { .. } => source.waivers(file),"),
    ("stale waivers: a waiver of another rule said as this rule's", FILTERS, "        let own = parsed.exclusions.iter().filter(|c| &c.rule_id == rule_id);", "        let own = parsed.exclusions.iter().filter(|c| !c.rule_id.is_empty() || &c.rule_id == rule_id);"),
    ("stale waivers: a refused waiver made a finding", FILTERS, "        if reached[k] {\n            let said = refused_comment_notice(", "        if reached[k] && spent[k] {\n            let said = refused_comment_notice("),
    ("stale waivers: a finding a waiver or a warning softens", FILTERS, "        bypass_filters: true,\n        keys: Some(keys),\n        ..Violation::default()", "        bypass_filters: false,\n        keys: Some(keys),\n        ..Violation::default()"),
    ("stale waivers: one with no reason said twice", FILTERS, "        with_reason_or_spent(read.undocumented, &stale),", "        read.undocumented,"),
    ("stale waivers: eess-py's source names no file", WAIVERS, "        ReadFiles::Named(with_comments.map(crate::project::PyFile::named).collect())", "        ReadFiles::Named(with_comments.take(0).map(crate::project::PyFile::named).collect())"),
    ("stale waivers: eess-py's source names only its first file", WAIVERS, "        ReadFiles::Named(with_comments.map(crate::project::PyFile::named).collect())", "        ReadFiles::Named(with_comments.take(1).map(crate::project::PyFile::named).collect())"),
    # A waiver that another rule of its id spent is in use where the whole run is seen, and said once where none did (clause 7).
    ("stale waivers: one in use not folded at a run's end", CLI, "    left = crate::filters::without_waivers_in_use(session, left);", "    left = left.into_iter().collect();"),
    ("stale waivers: one in use not folded in a baseline", CLI, "    let violations = crate::filters::without_waivers_in_use(session, violations);", "    let violations: Vec<Violation> = violations.into_iter().collect();"),
    ("stale waivers: one in use not folded by --fix", CLI, "crate::filters::without_waivers_in_use_beside(session, accepted, &refused);", "accepted.into_iter().collect::<Vec<Violation>>();"),
    ("stale waivers: one in use not folded at a preset's end", REPORT, "        violations: crate::filters::without_waivers_in_use(session, result.violations),", "        violations: result.violations,"),
    ("stale waivers: a rule folded counted as failing", CLI, "filters.known.is_some() || filters.changed.is_some() || folded;", "filters.known.is_some() || filters.changed.is_some() || (folded && !collected.is_empty() && collected.is_empty());"),
    ("stale waivers: one in use by a waiver on another line", SESSION, "                    .any(|(id, at)| id == rule_id && *at == line)", "                    .any(|(id, at)| id == rule_id && *at >= line.min(1))"),
    ("stale waivers: one in use by a waiver of another id", SESSION, "                    .any(|(id, at)| id == rule_id && *at == line)", "                    .any(|(id, at)| (id == rule_id || !id.is_empty()) && *at == line)"),
    ("stale waivers: one that no rule spent said by each rule of its id", FILTERS, "                && said.insert((id.to_owned(), file.to_owned(), line))", "                && (said.insert((id.to_owned(), file.to_owned(), line)) || line > 0)"),
    ("stale waivers: what a waiver waived not said by the waiver", FILTERS, "    session.spent_by(waivers);", "    session.spent_by(waivers.into_iter().take(0).collect());"),
    ("stale waivers: a suppression relayed without its waivers", SESSION, "        if !self.waivers.is_empty() {\n            said[\"waivers\"]", "        if self.waivers.len() > 99 {\n            said[\"waivers\"]"),
    ("stale waivers: the waivers of a suppression not taken in", f"{SEAM}/src/kernel.rs", '            if let Some(waivers) = s.get("waivers") {', '            if let Some(waivers) = s.get("waivers").filter(|w| w.is_null()) {'),
    ("stale waivers: eess-md's suppressions handed on without their waivers", f"{MD}/judge.rs", "                    .map(eess_kernel::session::Suppression::relayed_as_stock)", '                    .map(|s| json!({ "ruleId": s.rule_id, "file": s.file }))'),
    ("stale waivers: what a preset of eess-md's waived kept from its host", f"{MD}/adr_rule.rs", "        suppressed.append(&mut receipt.waived);", "        suppressed.append(&mut Vec::new());\n        receipt.waived.clear();"),
    ("stale waivers: eess-ts's source names no file", TS_WAIVERS, "        eess_kernel::filters::ReadFiles::Named(own.map(|f| f.path.clone()).collect())", "        eess_kernel::filters::ReadFiles::Named(own.take(0).map(|f| f.path.clone()).collect())"),
    ("stale waivers: eess-ts's source names only its first file", TS_WAIVERS, "        eess_kernel::filters::ReadFiles::Named(own.map(|f| f.path.clone()).collect())", "        eess_kernel::filters::ReadFiles::Named(own.take(1).map(|f| f.path.clone()).collect())"),
    ("stale waivers: a dependency's source named", TS_WAIVERS, 'any(|part| part == "node_modules")\n', 'any(|part| part == "node_modules" && part.is_empty())\n'),
    ("stale waivers: a neighbouring package's source named", TS_WAIVERS, "                && !self.project.brought_in.contains(&f.path)", "                && !self.project.brought_in.contains(&f.path[..0])"),
    ("stale waivers: no file that a tsconfig takes in named", TS_PROJECT, "    Arc::new(paths.filter(|p| !taken.contains(p)).cloned().collect())", "    Arc::new(paths.filter(|p| taken.len() < 1 || !p.is_empty()).cloned().collect())"),
    ("stale waivers: a file made in a project taken in hand read as an imported one", TS_HELD, "        .filter(|p| !taken.contains(p) && led_to.contains(p))", "        .filter(|p| !taken.contains(p) || led_to.is_empty())"),
    ("stale waivers: an imported file of a project taken in hand read as its own", TS_HELD, "        .filter(|p| !taken.contains(p) && led_to.contains(p))", "        .filter(|p| taken.contains(p) && led_to.is_empty())"),
    ("stale waivers: said by a rule that did not judge", FILTERS, "    let judged = !result.iter().any(|v| v.bypass_filters);\n    let named", "    let judged = !result.iter().any(|v| v.bypass_filters && v.line > 9999);\n    let named"),
    ("stale waivers: every file read for a rule that did not judge", FILTERS, "    let named = judged.then(|| named_files(ctx, source)).flatten();", "    let named = named_files(ctx, source);"),
    ("stale waivers: said at a run's end of an id of which a rule did not judge", FILTERS, "            out.ids.extend(v.rule_id.clone());", "            out.ids.extend(v.rule_id.clone().filter(String::is_empty));"),
    ("stale waivers: a rule that gives its id as its rule alone not heard", FILTERS, "            out.ids.insert(v.rule.clone());", ""),
    ("stale waivers: a rule file that did not load not heard", FILTERS, "crate::emitter::is_emitter_finding(v) || crate::rule_file::is_of_a_rule_file(v);", "crate::emitter::is_emitter_finding(v);"),
    ("stale waivers: a receipt with no evidence not heard", FILTERS, "crate::emitter::is_emitter_finding(v) || crate::rule_file::is_of_a_rule_file(v);", "crate::rule_file::is_of_a_rule_file(v);"),
    ("stale waivers: a rule file that did not load not heard by --fix", CLI, "without_waivers_in_use_beside(session, accepted, &refused);", "without_waivers_in_use_beside(session, accepted, &[]);"),
    ("stale waivers: a waiver with no reason read as a rule that did not judge", FILTERS, "        EXCLUDES_NOTHING,\n        STATES_NO_REASON,\n        WAIVERS_NOT_READ,", "        EXCLUDES_NOTHING,\n        WAIVERS_NOT_READ,"),
    ("stale waivers: a file whose waivers were not read taken for a rule that did not judge", FILTERS, "        EXCLUDES_NOTHING,\n        STATES_NO_REASON,\n        WAIVERS_NOT_READ,", "        EXCLUDES_NOTHING,\n        STATES_NO_REASON,"),
    ("stale waivers: the one a rule file stopped at not said", FILTERS, "        if !stopped_at && not_judged.holds(", "        if (!stopped_at || stopped_at) && not_judged.holds("),
    ("stale waivers: an exclusion that takes the finding first not named", FILTERS, "    let (left, excluded) = if ctx.exclusions.is_empty() {", "    let (left, excluded) = if ctx.exclusions.len() < 99 {"),
    ("stale waivers: told to remove a comment that names other rules too", FILTERS, "        c.rule_id != waiver.rule_id && (&c.file, c.line) == (&waiver.file, waiver.line)", "        c.rule_id == waiver.rule_id && (&c.file, c.line) != (&waiver.file, waiver.line)"),
    ("stale waivers: the way out of an example in a page not said", FILTERS, "    if crate::exclusion_comments::is_markdown_like(file) {", "    if crate::exclusion_comments::is_code_like(file) {"),
    ("stale waivers: a baseline's list without the comment's line", CLI, "let (file, line, rule) = (&v.file, v.line, &v.rule);", "let (file, line, rule) = (&v.file, v.line.min(1), &v.rule);"),
    ("stale waivers: written by a preset's warning rule", REPORT, "        .filter(|v| !crate::filters::settled_at_the_runs_end(v))", "        .filter(|v| crate::filters::unused_exclusion_of(v).is_none())"),
    ("stale waivers: a warning rule's write of them asked of nobody", f"{SEAM}/src/kernel.rs", "    let written = eess_kernel::report::warned_written(given);", "    let written = given.to_vec();"),
    ("stale waivers: a warning rule's write of them asked of nobody, of eess-md's preset", f"{MD}/adr_rule.rs", "    let violations = eess_kernel::report::warned_written(violations);", "    let violations = violations.to_vec();"),
    ("stale waivers: eess-md's corpus names no document", f"{MD}/builder.rs", "        ReadFiles::Named(self.id.map_or_else(Vec::new, files))", "        ReadFiles::Named(self.id.filter(|id| id.is_empty()).map_or_else(Vec::new, files))"),
    ("stale waivers: eess-md's corpus names only its first document", f"{MD}/link_rule.rs", "            let documents = self.docs.iter();\n            WaiverIndex::of(", "            let documents = self.docs.iter().take(1);\n            WaiverIndex::of("),
    ("stale waivers: the documents of another rule's waivers named", FILTERS, "        let of_id = self.0.iter().filter(|(_, ids)| ids.contains(id));", "        let of_id = self.0.iter().filter(|(_, ids)| ids.contains(id) || !ids.is_empty());"),
    ("stale waivers: the documents left out of the rule a host hands on", FILTERS, '            said["waiverFiles"] = files.into_iter().map(one).collect();', '            said["waiverFiles"] = files.into_iter().map(one).count().into();'),
    ("stale waivers: the documents left out of the answer beside a receipt", f"{MD}/judge.rs", '                m.insert("waiverFiles".into(), files.clone());', '                m.insert("waiverFile".into(), files.clone());'),
    ("stale waivers: the files a rule says not read by the terminal", f"{SEAM}/src/kernel.rs", "            Some(files) => ReadFiles::Named(files.to_vec()),", "            Some(files) => ReadFiles::Named(files.iter().take(0).cloned().collect()),"),
    ("stale waivers: the registered text of a file a rule says not asked for", f"{SEAM}/src/kernel.rs", "            if !asked.contains(&file.as_str()) {", "            if !asked.contains(&file.as_str()) && file.is_empty() {"),
    ("stale waivers: only the files its findings name read of a receipt in columns", ROWS_FILTERED, "        named_files(ctx, source)\n    };", "        named_files(ctx, source).filter(Vec::is_empty)\n    };"),
    ("stale waivers: said of a receipt in columns whose rule did not judge", ROWS_FILTERED, "    let named = if result.iter().any(made) {", "    let named = if result.iter().skip(9999).any(made) {"),
    ("stale waivers: one in use handed on by collectViolations", f"{SEAM}/src/kernel/calls.rs", "            let kept = eess_kernel::filters::without_waivers_in_use(session, given.clone());", "            let kept = given.clone();"),
    # A rule its terminal ends alone speaks of the waivers in files where it examined a subject (ADR-028 clause 7).
    ("alone: a rule checked alone says every waiver of its project", FILTERS, "        !self.alone || self", "        true || self"),
    ("alone: a rule whose findings a run takes in says those of its own files", FILTERS, "        !self.alone || self", "        self"),
    ("alone: nothing said where nobody knows what a rule examined where", FILTERS, "is_none_or(|held| held.contains(file))", "is_some_and(|held| held.contains(file))"),
    ("alone: `.check()` ended as a run", TERMINAL, "    let sight = Sight::alone(receipt.evidence.as_ref());", "    let sight = Sight::of(receipt.evidence.as_ref());"),
    ("alone: `.check()` of a receipt in columns ended as a run", ROWS_FILTERED, "&Sight::alone(evidence)", "&Sight::of(evidence)"),
    ("alone: eess-ts's `.check()` ended as a run", TS_WAIVERS, "        Sight::alone(Some(&evidence))", "        Sight::of(Some(&evidence))"),
    ("alone: eess-ts's `.violations()` ended alone", TS_WAIVERS, "        Sight::of(Some(&evidence))", "        Sight::alone(Some(&evidence))"),
    ("alone: eess-ts says of no file that it held a subject", TS_WAIVERS, "            files: Some(held.into_iter().map(str::to_owned).collect()),", "            files: Some(held.into_iter().take(0).map(str::to_owned).collect()),"),
    ("alone: the first file eess-py examined left out", JUDGE, "project.names_of(&files)", "project.names_of(files.iter().skip(1))"),
    ("alone: a document that holds nothing the rule examined not said so", FILTERS, 'json!({ "file": file, "examined": false })', "json!(file)"),
    ("alone: eess-md says of no document that it held a subject", f"{MD}/corpus_rule.rs", "c.files_of(filtered.iter().map(|e|", "c.files_of(filtered.iter().take(0).map(|e|"),
    ("alone: a document said to hold no subject read as one that does", f"{SEAM}/src/kernel.rs", '            text(o, "file").map(|file| (file, false))', '            text(o, "file").map(|file| (file, true))'),
    ("alone: a document said to hold no subject left out of what a run reads", f"{SEAM}/src/kernel.rs", "            held.map(|held| held.into_iter().map(|(file, _)| file).collect());", "            held.map(|held| held.into_iter().filter(|(_, at)| *at).map(|(file, _)| file).collect());"),
    ("a list: how much the rule examined not said", FILTERS, "            examined: evidence.map(|e| e.examined),", "            examined: None,"),
    ("a list: told to take the entry out before the rule is looked at", FILTERS, "First see whether what the entry is for is still in the code: where it is and the rule no longer looks at it, mend what the rule selects (its `.{that}()`", "See too what the rule selects (its `.{that}()`"),
    ("a list: told to mend a step its rule does not have", FILTERS, "(its `.{that}()`, or the folders, slices or sides it was given)", "(its `.{that}()`)"),
    # An entry of `.excluding()` that matches no finding is a finding of its rule, in the kernel's two copies of the filter (clause 6).
    ("a list: an entry that matches nothing not said, in a rule that finds nothing", FILTERS, "        let mut kept = unused;", "        let mut kept = unused;\n        kept.clear();"),
    ("a list: an entry that matches nothing not said, beside a finding", FILTERS, "    result.extend(unused);\n", "    drop(unused);\n"),
    ("a list: an entry another took the finding of called stale", FILTERS, "    for at in (0..ctx.exclusions.len()).filter(rest).collect::<Vec<_>>() {", "    for at in (0..ctx.exclusions.len()).filter(rest).take(0).collect::<Vec<_>>() {"),
    ("a list: silent() with its reason not heard", FILTERS, "    let unused = |at: &usize| !matched.contains(at) && !ctx.silent.contains(at);", "    let unused = |at: &usize| !matched.contains(at);"),
    ("a list: silent() with no reason taken for a declaration", FILTERS, "        if reason.is_some_and(|why| !js::trim(why).is_empty()) {", "        if reason.is_none_or(|why| why.len() < 9999) {"),
    ("a list: silent() with no reason not told what is missing", FILTERS, "    let unstated = ctx.unstated.contains(&at);", "    let unstated = ctx.unstated.contains(&usize::MAX);"),
    ("a list: said by a rule that did not judge", FILTERS, "    let judged = !result.iter().any(|v| v.bypass_filters);\n    let found", "    let judged = result.len() < 9999;\n    let found"),
    ("a list: said beside one that takes every finding undeclared", FILTERS, "    let unused: Vec<usize> = if judged && !all {", "    let unused: Vec<usize> = if judged {"),
    ("a list: an entry that matches nothing read as a rule that did not judge", FILTERS, "        WAIVES_NOTHING,\n        EXCLUDES_NOTHING,\n", "        WAIVES_NOTHING,\n"),
    ("a list: told only to delete the entry", FILTERS, "where several rules are given one list, give each rule the entries it uses, for another may use this one.{sibling}", "nothing else.{sibling}"),
    ("a list: the way out of a shared id not said", FILTERS, "    let sibling = ctx.id.as_ref().map_or_else(String::new, |id| {", "    let sibling = ctx.id.as_ref().filter(|id| id.is_empty()).map_or_else(String::new, |id| {"),
    ("a list: one in use not kept for the run", FILTERS, "            session.exclusion_used(id, &entry.shown(&ctx.words));", "            let _ = (id, entry);"),
    ("a list: one in use by a rule of its id said at a run's end", FILTERS, "                && !session.was_used(id, entry)\n", ""),
    ("a list: said at a run's end of an id of which a rule did not judge", FILTERS, "            return (stopped_at || !not_judged.holds(Some(id)))", "            return (stopped_at || !not_judged.holds(Some(id)) || !id.is_empty())"),
    ("a list: that of a rule with no id not said beside a rule file that did not load", FILTERS, "            let Some(id) = id else { return true };", "            let Some(id) = id else { return !not_judged.unknown };"),
    ("a list: one left over in two rule files said of the first alone", FILTERS, 'format!("{entry}\\0{}", v.file)', "entry.to_owned()"),
    ("a list: one in use by a rule of another id", SESSION, "            .any(|used| used.rule_id == rule_id && used.entry == entry)", "            .any(|used| used.entry == entry)"),
    ("a list: one in use by another entry of the rule", SESSION, "            .any(|used| used.rule_id == rule_id && used.entry == entry)", "            .any(|used| used.rule_id == rule_id)"),
    ("a list: one in use kept into the next run", SESSION, "        self.used_exclusions.clear();", ""),
    ("a list: one in use kept into eess-mermaid's next run", f"{SEAM}/src/kernel/run.rs", "        session.reset_comment_suppression();\n", ""),
    ("a list: of a rule that looks at nothing told as of one that lost its finding", FILTERS, "    let (why, next, mend) = if ctx.expect_empty {", "    let (why, next, mend) = if ctx.expect_empty && at > 99 {"),
    ("a list: that its rule looks at nothing not handed to a second engine", FILTERS, "        if self.expect_empty {\n            said.insert", "        if self.expect_empty && false {\n            said.insert"),
    ("a list: one in use in a stretch run apart forgotten", SESSION, "        for used in other.used_exclusions {", "        for used in other.used_exclusions.into_iter().take(0) {"),
    ("a list: written by a preset's warning rule", REPORT, "        .filter(|v| !crate::filters::settled_at_the_runs_end(v))", "        .filter(|v| crate::filters::stale_waiver_of(v).is_none())"),
    ("a list: a rule folded counted as failing", CLI, "            .any(crate::filters::settled_at_the_runs_end);", "            .any(|v| crate::filters::stale_waiver_of(v).is_some());"),
    ("a list: a rule folded counted as failing where another says the same", CLI, "crate::filters::unused_exclusion_of(v) {\n        return format!(\"{id}", "crate::filters::unused_exclusion_of(v).filter(|_| v.line > 9999) {\n        return format!(\"{id}"),
    ("stale waivers: a rule folded counted as failing where another says the same", CLI, "crate::filters::stale_waiver_of(v) {\n        return format!(\"{id}", "crate::filters::stale_waiver_of(v).filter(|_| v.line > 9999) {\n        return format!(\"{id}"),
    ("a list: listed by a baseline among the rules that cannot be checked", CLI, "        .partition(|v| crate::filters::unused_exclusion_of(v).is_some());", "        .partition(|v| crate::filters::stale_waiver_of(v).is_some());"),
    ("a list: held by a baseline, which passes", CLI, "self.waivers.is_empty() && self.exclusions.is_empty()", "self.waivers.is_empty()"),
    ("a list: said by eess-mermaid's run as its rule comes, before the rule that uses the entry", CLI, "            .partition(crate::filters::settled_at_the_runs_end);", "            .partition(|v| v.line > 9999 && crate::filters::settled_at_the_runs_end(v));"),
    ("a list: said beside a rule refused for a file nobody could read", RULE_FILE, "    v.bypass_filters && v.rule_id.is_none() && v.rule.ends_with(RULE_FILE)", '    v.bypass_filters && v.rule_id.is_none() && v.rule.ends_with(RULE_FILE) && !v.message.contains(" could not be judged")'),
    ("a list: a rule that threw for an entry alone read by a baseline as not judged", CLI, "    thrown.iter().any(|v| !crate::filters::did_not_judge(v))", "    thrown.iter().any(|v| !v.bypass_filters)"),
    ("a list: no comment or entry listed where the baseline is left as it was", CLI, "        list(session, &refused.rules, true);\n        refused.say_waivers(session);", "        list(session, &refused.rules, true);"),
    ("a list: said by eess-mermaid's run beside a rule file that gave no rules", CLI, "        let unloaded = self.file_findings > 0;", "        let unloaded = self.file_findings > 9999;"),
    ("a list: said by eess-mermaid's run of an id of which a rule did not judge", CLI, "        self.of_rules.extend(of_rules.cloned());", "        self.of_rules.extend(of_rules.take(0).cloned());"),
    ("a list: its rule not counted as failing by eess-mermaid's run", CLI, "        self.failures += failed.len();", "        self.failures += failed.len().min(0);"),
    ("a list: a rule that failed already counted again for it", CLI, "        let alone = now.is_empty().then_some(self.rules);", "        let alone = Some(self.rules);"),
    ("a list: an entry in use not handed to the run by eess-py", JUDGE, "            .chain(session.used_exclusions_relayed()).collect::<Vec<_>>(),", "            .collect::<Vec<_>>(),"),
    ("a list: an entry in use not handed to the run by eess-ts", TS_SERVE, "        .chain(session.used_exclusions_relayed())\n", ""),
    ("a list: an entry in use not taken in by the run", f"{SEAM}/src/kernel.rs", "                session.exclusion_used(rule_id, entry);\n", "                let _ = (rule_id, entry);\n"),
    ("a list: silent() with no reason not read by the terminal", f"{SEAM}/src/kernel.rs", '        unstated: places("unstated"),', '        unstated: places("unstate"),'),
    ("a list: that its rule looks at nothing not read by the terminal", f"{SEAM}/src/kernel.rs", '        expect_empty: rule.get("expectEmpty") == Some(&Value::Bool(true)),', "        expect_empty: false,"),
    ("a list: silent() read as a plain entry by the family's reader", READER, "            (&args[0], Silence::stated(args[1].as_str()))", "            (&args[0], Silence::Plain)"),
    ("a list: silent() read as a plain entry by eess-md", f"{MD}/judge.rs", "        Some(args) => (&args[0], Silence::stated(args[1].as_str())),", "        Some(args) => (&args[0], Silence::Plain),"),
    ("a list: silent() read as a plain entry by eess-ts", TS_WAIVERS, "(given.first().unwrap_or(pattern), Silence::stated(reason))", "(given.first().unwrap_or(pattern), if reason.is_some() { Silence::Plain } else { Silence::Plain })"),
    ("a list: an entry that matches nothing not said of a receipt in columns", ROWS_FILTERED, "    said.unused\n}", "    let _ = said.unused;\n    Vec::new()\n}"),
    ("a list: an entry another took the finding of called stale, of a receipt in columns", ROWS_FILTERED, "            if taken.iter().any(|k| entry.matches_texts(texts(*k))) {", "            if taken.iter().take(0).any(|k| entry.matches_texts(texts(*k))) {"),
    ("a list: a pattern not written as Python writes one", KERNEL_WORDS, "        if self.language == Language::TypeScript {\n            return JsRegex::display(source, flags);", "        if !source.is_empty() || flags.is_empty() {\n            return JsRegex::display(source, flags);"),
    ("waivers: a relative file read where the process stands", FILTERS, "(self.mask, self.folder.join(file))", "(self.mask, std::path::PathBuf::from(file))"),
    ("waivers: a rule's not read from the request's folder", f"{SEAM}/src/kernel.rs", "            disk: DiskWaivers::in_folder(folder),", "            disk: DiskWaivers::in_folder(&folder[..0]),"),
    ("context: a rule's receipt as TypeScript's host takes it", READER, '    if request.get("context") == Some(&Value::Bool(true)) {', '    if request.get("context") == Some(&Value::Bool(false)) {'),
    ("context: a rule judged for a host that is not read", READER, 'Words::of_host(request.get("host"))', "Words::of_host(None)"),
    ("context: eess-gherkin's receipt without its rule", GHERKIN, "|| rule.filtered_by()", "Default::default"),
    ("gherkin words: a rule not told of its host's words", GHERKIN, "ScenarioRule { words, ..rule }", "ScenarioRule { words: Default::default(), ..rule }"),
    ("context: eess-mermaid's receipt without its rule", MERMAID, "|| rule.filtered_by()", "Default::default"),
    ("mermaid words: a rule not told of its host's words", MERMAID, ".in_words(words.clone())", ".in_words(TYPESCRIPT)"),
    ("context: a binding's receipt as TypeScript's host takes it", CROSSVALIDATE, "    if context {\n        return json!({ \"judged\": true, \"receipt\": r });\n    }", "    let _ = context;"),
    ("context: a binding's refusal as TypeScript's host takes it", CROSSVALIDATE, "        if context {\n            stopped_answer(Stopped::Refused(r.detail))", "        if false {\n            stopped_answer(Stopped::Refused(r.detail))"),
    ("context: what a binding threw as TypeScript's host takes it", CROSSVALIDATE, "        Some(threw) if context => stopped_answer(Stopped::Threw(threw.to_owned())),\n", ""),
    ("crossvalidate words: a corpus refused in no host's words", CROSSVALIDATE, "        words: words.clone(),", "        words: Words::default(),"),
    # eess-md's sentences in the words of its request's host (tasks 82 and 114), red in the seam's `md_words`.
    ("md words: a rule judged for a host that is not read", f"{MD}/cmd/serve.rs", 'let words = match Words::of_host(request.get("host")) {', "let words = match Words::of_host(None) {"),
    ("md words: a corpus read for a host that is not", f"{MD}/cmd/loaded.rs", 'Words::of_host(request.get("host")).map_err(refuse)?', "Words::of_host(None).map_err(refuse)?"),
    ("folders: the engine's own folders entered", f"{MD}/cmd/loaded.rs", "        return Ok(corpus_load::BUILTIN_IGNORE.map(str::to_string).to_vec());", "        return Ok(corpus_load::BUILTIN_IGNORE[..1].iter().map(|d| (*d).to_string()).collect());"),
    ("folders: one that names no folder taken for one that names none", f"{MD}/cmd/loaded.rs", """        _ => Err("a `walk` that is neither true nor names its `ignoreDirs`".into()),""", "        _ => Ok(Vec::new()),"),
    ("folders: an index nobody walked taken for an empty one", f"{MD}/cmd/loaded.rs", """            .filter(|i| i.is_array())\n            .ok_or_else(|| {\n                refuse("a corpus on disk with neither a `walk` nor the `fileIndex` of a walk made")\n            })?;\n        strings(index)""", """            .unwrap_or(&Value::Null);\n        strings(index)"""),
    # What a forked process is told by (bug 0887): whether the library has threads, held to what the system says of the
    # process by the seam's `tests/threads.rs`.
    ("pool: a pool whose threads stay not said", POOL, "at most.\n    STARTED.store(true, Ordering::Release);\n", "at most.\n"),
    ("pool: a part where no pool is named not said", POOL, "fn of_rayon() {\n    STARTED.store(true, Ordering::Release);\n", "fn of_rayon() {\n"),
    ("pool: a part in rayon's global pool not said", POOL, "            of_rayon();\n            Where::Current\n", "            Where::Current\n"),
    ("pool: how many threads of its own a part may start, not said", POOL, "            of_rayon();\n            rayon::current_num_threads()\n        }\n        Some(_)", "            rayon::current_num_threads()\n        }\n        Some(_)"),
    ("pool: how many threads there are, not said", POOL, "        Some(asked) => asked.threads(),\n        None => {\n            of_rayon();\n", "        Some(asked) => asked.threads(),\n        None => {\n"),
    # The slip the review of the forked child built: eess-py names no pool, so a part it asks for is in rayon's global one.
    ("pool: a project's files read in a pool nobody named", PROJECT, "    for path in walked.files {\n", "    let _ = eess_kernel::pool::map(&walked.files, String::len);\n    for path in walked.files {\n"),
    # The same slip in each of the four other engines that are asked on the calling thread (plan 0686, task 119), made at the seam's
    # door of each, on the thread its request is judged on: the kernel's, eess-gherkin's and eess-mermaid's name no pool, and
    # eess-crossvalidate's names the handle's, which a part with work for two threads builds. And a thread started past the
    # kernel's door, which the library does not know of and the system lists.
    ("pool: a part of the kernel's check in a pool nobody named", f"{SEAM}/src/kernel.rs", '        Some("check") => execute_check(session, receipt, &ctx, &mut waivers, &options)', '        Some("check") => ({\n            let _ = eess_kernel::pool::map(&[0u8; 64], |b| *b);\n            execute_check(session, receipt, &ctx, &mut waivers, &options)\n        })'),
    ("pool: a thread started past the door, in the kernel's check", f"{SEAM}/src/kernel.rs", '        Some("check") => execute_check(session, receipt, &ctx, &mut waivers, &options)', '        Some("check") => ({\n            let _ = rayon::join(|| (), || ());\n            execute_check(session, receipt, &ctx, &mut waivers, &options)\n        })'),
    ("pool: a part of eess-gherkin's request in a pool nobody named", f"{SEAM}/src/gherkin.rs", '    match op {\n        "features" => Some(features(request, run)),', '    let _ = eess_kernel::pool::map(&[0u8; 64], |b| *b);\n    match op {\n        "features" => Some(features(request, run)),'),
    ("pool: a part of eess-mermaid's request in a pool nobody named", f"{SEAM}/src/mermaid.rs", '    match op {\n        "parse" | "read" => Some(parsed(op, request)),', '    let _ = eess_kernel::pool::map(&[0u8; 64], |b| *b);\n    match op {\n        "parse" | "read" => Some(parsed(op, request)),'),
    ("pool: a part of eess-crossvalidate's request in the handle's pool", f"{SEAM}/src/crossvalidate.rs", '    let said = if op == "call" {', '    let _ = eess_kernel::pool::map(&[0u8; 64], |b| *b);\n    let said = if op == "call" {'),
    ("pool: the library's threads not said to a host", f"{SEAM}/src/lib.rs", "    eess_kernel::pool::started()\n", "    false\n"),
    ("pool: threads said to a host that has none", f"{SEAM}/src/lib.rs", "    eess_kernel::pool::started()\n", "    true\n"),
    # What eess-py's host saw of the paths it derived its roots and environment from, judged by the kernel's rule for a
    # read (bugs 0797 and 0832, the reviews of #399): each decides whether a derivation is made again.
    ("derived: what the host saw judged as holding", DERIVED, 'Ok(json!({ "holds": fingerprint.holds() }))', 'Ok(json!({ "holds": true }))'),
    ("derived: a stamp the host took read as nothing there", DERIVED, "    if value.is_null() {\n        return Ok(None);", "    if true {\n        return Ok(None);"),
    ("derived: a derivation the host said torn kept", DERIVED, '.ok_or("`derived.torn` is not true or false")?;', '.ok_or("`derived.torn` is not true or false")? && false;'),
    ("derived: the host's start taken as the engine's now", DERIVED, "let fingerprint = Fingerprint::seen(at, torn, seen);", "let fingerprint = Fingerprint::seen(SystemTime::now(), torn, seen);"),
    ("derived: a time's nanoseconds past a second taken", DERIVED, ".filter(|n| (0..1_000_000_000).contains(n))?;", ".filter(|n| *n >= 0)?;"),
    ("derived: a link's own stamp asked through it", DERIVED, 'Some("unfollowed") => Seen::Unfollowed,', 'Some("unfollowed") => Seen::Follow,'),
    ("derived: a listing asked as what the folder is", DERIVED, 'Some("listed") => Seen::Listed,', 'Some("listed") => Seen::Follow,'),
    ("derived: a path read from the engine's own folder", DERIVED, "let path: PathBuf = cwd.join(parts[0].as_str().ok_or_else(not_one)?);", "let path: PathBuf = PathBuf::from(parts[0].as_str().ok_or_else(not_one)?);"),
    ("door: what a host saw kept without the racily-clean rule", DOOR, "|(_, known): &(&Asked, &Known)| !known.asked.is_empty();", "|_: &(&Asked, &Known)| true;"),
    ("door: a host's two stamps of one path not compared", DOOR, "            self.torn |= first.stamp != stamp;\n", "            let _ = first;\n"),
    ("door: a host's stamp of a folder kept with its times", DOOR, "            let stamp = stamp.map(|stamp| asked.seen(stamp));", "            let stamp = stamp;"),
    ("door: a host's path asked of itself asked through its link", DOOR, "            Seen::Unfollowed => How::Unfollowed,", "            Seen::Unfollowed => How::Follow,"),
    ("door: a file whose beginning was read is not recorded", DOOR, "        self.0.ask(path, How::Follow, Question::Begins(bytes), read)", "        read(path)"),
    # What a path answered is recorded where its stamp is too young to say that it is as it was, and compared (plan 1102; ADR-010 part 5).
    ("door: a read that met a change held by what its files are now", DOOR, "        if self.torn || !young", "        if !young"),
    ("door: another answer behind the same stamp taken as the first", DOOR, "                if is != *was {", "                if false {"),
    ("door: every path asked again, however old", DOOR, "timed(stamp) && !stamp.settled(began))", "timed(stamp))"),
    ("door: a check in which one path is another moves the beginning", DOOR, "!self.asked.iter().all(as_it_was) {\n            return None;", "!self.asked.iter().all(as_it_was) {\n            self.began = now;\n            return None;"),
    ("door: the beginning never moves, so the comparing never ends", DOOR, "        self.began = now;\n", "        let _ = now;\n"),
    ("door: the clock read after the comparing", DOOR, "        self.began = now;\n", "        let _ = now;\n        self.began = SystemTime::now();\n"),
    ("door: what is recorded judged by the clock of the moment", DOOR, "        if !asked.young(known.stamp.as_ref(), self.began) {", "        if !asked.young(known.stamp.as_ref(), SystemTime::now()) {"),
    ("door: what is compared judged by the clock of the check", DOOR, "|(asked, known): &(&Asked, &Known)| asked.young(known.stamp.as_ref(), self.began);", "|(asked, known): &(&Asked, &Known)| asked.young(known.stamp.as_ref(), now);"),
    ("door: a path asked what it is, and not said to be", DOOR, "        kept.ask(&asked, Question::Kind);\n", ""),
    ("door: a path in two kinds within one read", DOOR, "        let torn = kind(&known.stamp) != is;", "        let _ = (is, kind(&known.stamp));\n        let torn = false;"),
    ("door: one question answered in two ways within one read", DOOR, "            let torn = was.as_ref().is_some_and(|was| *was != answer);", "            let torn = false;"),
    ("door: a question asked twice recorded twice", DOOR, "        if known.asked.iter().all(|(before, _)| *before != question) {", "        if true {"),
    ("door: an entry's kind no part of what its folder answers", DOOR, '            hash.update(format!("{kind:?}"));', "            let _ = kind;"),
    ("door: a folder that cannot be searched answers as one that can", DOOR, "        hash.update([u8::from(self.searchable)]);\n", ""),
    ("door: where one path ends no part of the answer", DOOR, "        hash.update(path.len().to_le_bytes());\n", ""),
    ("door: one error answers as any other", DOOR, '                hash.update(format!("{:?}", error.kind()));\n', "                let _ = error;\n"),
    ("door: an error answers as its name in a file", DOOR, "                hash.update([0]);\n", "                hash.update([1]);\n"),
    # The runs a handle keeps with a project's read for the rules after it (spike 0800, and the enforcement review of its build).
    ("keep: no runs kept for the next rule", JUDGE, "            *held.runs.borrow_mut() = Some(runs);", "            let _ = runs;"),
    ("keep: the runs kept by no environment", JUDGE, 'let key = format!("{environment:?} {shared:?} {runs:?} {version:?} {words:?} {install:?}");', 'let key = format!("{shared:?} {runs:?} {version:?} {words:?} {install:?}");'),
    ("keep: the runs kept by no runs", JUDGE, 'let key = format!("{environment:?} {shared:?} {runs:?} {version:?} {words:?} {install:?}");', 'let key = format!("{environment:?} {shared:?} {version:?} {words:?} {install:?}");'),
    ("keep: the runs kept by no host", JUDGE, 'let key = format!("{environment:?} {shared:?} {runs:?} {version:?} {words:?} {install:?}");', 'let key = format!("{environment:?} {shared:?} {runs:?} {version:?} {install:?}");'),
    ("keep: the runs kept by no command that installs", JUDGE, 'let key = format!("{environment:?} {shared:?} {runs:?} {version:?} {words:?} {install:?}");', 'let key = format!("{environment:?} {shared:?} {runs:?} {version:?} {words:?}");'),
    ("keep: the runs handed over whatever they were made from", JUDGE, "(kept.key == runs).then_some(kept)", "Some(kept)"),
    ("keep: the runs not handed back after a stopped request", JUDGE, "        held.keep_runs(&at, kept);\n        let (mut said, judged) = said?;", "        let (mut said, judged) = said?;\n        held.keep_runs(&at, kept);"),
    ("keep: the runs weigh nothing with their read", JUDGE, "self.reading.weight() + runs", "self.reading.weight()"),
    ("keep: a rule's by-name walk kept for the next rule", JUDGE, "        runs.memos.iter_mut().for_each(Memo::forget_the_rule);\n", ""),
    # The comprehensions CPython inlines (`inline_comprehension`).
    ("a merge overwrites the scope's entry", SCOPES, "        match uses.get(name) {\n            None => {", "        match None::<&Use> {\n            None => {"),
    ("no comprehension inlined", SCOPES, "let inline = child.block == Block::Comprehension && !can_see_class;", "let inline = false;"),
    ("a comprehension inlined where a class is seen", SCOPES, "let inline = child.block == Block::Comprehension && !can_see_class;", "let inline = child.block == Block::Comprehension;"),
    ("a merged free name stays free", SCOPES, "    if !free_in_child {\n        comprehension_free.remove(name);", "    if false {\n        comprehension_free.remove(name);"),
    ("a child's free names ignored", SCOPES, "        .any(|child| child.resolved.get(name) == Some(&Resolved::Free));", "        .any(|_| false);"),
    ("a class settles free names", SCOPES, "                if existing.binds() && !class {", "                if existing.binds() {"),
    ("no inlined cells", SCOPES, "            inlined_cells.insert(name.clone());", ""),
    ("a class comprehension keeps `__class__`", SCOPES, "    if remove_class {\n", "    if false {\n"),
    ("a generator expression inlined", SCOPES, "        let block = if generator {\n            Block::Function", "        let block = if false {\n            Block::Function"),
    # `analyze_block` and `analyze_name`.
    ("no cells", SCOPES, "                *scope = Resolved::Cell;", ""),
    ("nothing passes through", SCOPES, "        if node.uses.contains_key(name) || bound.as_ref().is_some_and(|b| !b.contains(name)) {", "        if true {"),
    ("no `__class__` for methods", SCOPES, "        new_bound.extend(of_a_class(version).map(str::to_owned));", ""),
    ("`global` keeps the name bound", SCOPES, "            bound.remove(name);", ""),
    ("a class's names not seen", SCOPES, "        if class.binds() && !class.nonlocal {\n            return Resolved::GlobalImplicit;", "        if false {\n            return Resolved::GlobalImplicit;"),
    ("a class's `nonlocal` seen as its binding", SCOPES, "        if class.binds() && !class.nonlocal {", "        if class.binds() {"),
    ("a class's `global` not seen", SCOPES, "        if class.declared_global {\n            return Resolved::GlobalExplicit;", "        if false {\n            return Resolved::GlobalExplicit;"),
    # The compiler's own scopes.
    ("type parameters in a class see no class", SCOPES, "        node.can_see_class = self.current.block == Block::Class;\n        self.enter(node, |walk| {", "        node.can_see_class = false;\n        self.enter(node, |walk| {"),
    ("bounds read in the type-parameter scope", SCOPES, "            self.hidden(name, Hides::TypeVariable(called), false, |walk| {\n                walk.visit_expr(expr);\n            });", "            let _ = called;\n            self.visit_expr(expr);"),
    ("future annotations read on 3.14 on", SCOPES, "            if walk.futures.annotations {", "            if walk.futures.annotations && walk.reads_annotations() {"),
    ("future annotations read on every version", SCOPES, "            if walk.futures.annotations {", "            if false {"),
    ("a future import after a docstring not read", REFUSALS, "|stmt| matches!(stmt, Stmt::Expr(first) if first.value.is_string_literal_expr()),", "|_| false,"),
    ("a complex target's annotation evaluated", SCOPES, "&& (assign.simple || self.reads_annotations());", ";"),
    ("a bare generator placed at its element", SCOPES, ".get(&(expr.start(), expr.end()))", ".get(&(expr.end(), expr.start()))"),
    ("a bare generator keyed by its start alone", SCOPES, ".insert((generator.start(), generator.end()), call.arguments.start());", ".insert((generator.start(), generator.start()), call.arguments.start());"),
    ("a try's parts in the tree's order on 3.12", SCOPES, "let else_first = self.version == PyVersion::Py312;", "let else_first = false;"),
    ("a try's parts in 3.12's order on every version", SCOPES, "let else_first = self.version == PyVersion::Py312;", "let else_first = true;"),
    ("an annotation scope for each annotation", SCOPES, "            } else if !walk.reads_annotations() && shared {", "            } else if false {"),
    ("a scope for a string annotation's lambda", SCOPES, "        if let Some(scope) = self.current.children.pop() {", "        if let Some(scope) = None::<Node> {"),
    ("the names of a string annotation placed nowhere", SCOPES, "            scope.give_its_places(&mut self.current);", "            drop(scope);"),
    ("the names of a scope in a string annotation placed nowhere", SCOPES, "            child.give_its_places(around);", "            drop(child);"),
    ("the calls of a string annotation placed nowhere", SCOPES, "        around.calls.extend(self.calls);\n", ""),
    ("the names of a string annotation's own scope placed nowhere", SCOPES, "        around.names.extend(self.names);\n", ""),
    ("a parenthesized generator at the call's parenthesis", SCOPES, "                        && !generator.parenthesized", "                        && true"),
    ("a function's annotations shared with the scope around", SCOPES, "self.read_annotations(&all, in_class, evaluated, false)", "self.read_annotations(&all, in_class, evaluated, true)"),
    ("3.12's `finally` not walked", SCOPES, "        self.visit_body(&stmt.finalbody);\n", ""),
    ("a scope's names quiet inside a quiet annotation", SCOPES, "        let quiet = std::mem::replace(&mut self.quiet, false);", "        let quiet = self.quiet;"),
    ("a function body's annotation names entered", SCOPES, "                walk.quiet = true;\n", ""),
    ("`__debug__` looked up", SCOPES, "evaluated: self.evaluated && id != \"__debug__\",", "evaluated: self.evaluated,"),
    # The walrus (`symtable_extend_namedexpr_scope`).
    ("a walrus binds in its comprehension", SCOPES, "                Block::Function => {\n                    let used = scope.mark(&entered, |u| u.assigned = true);", "                Block::Function => {\n                    let used = scope.mark(&entered, |_| ());"),
    ("a module walrus binds in its comprehension", SCOPES, "                    scope.mark(&entered, |u| u.declared_global = true);\n                    true", "                    false"),
    ("a walrus binds in the innermost scope around", SCOPES, "            if scope.comprehension() {\n                if scope.iterates", "            if false {\n                if scope.iterates"),
    # Imports bound in another scope.
    ("an import under `global` is the function's", SCOPES, "        if declared.declared_global && !module_level {", "        if false {"),
    ("an import under `nonlocal` is the function's", SCOPES, "            .then(|| self.nonlocal_binder(bound))", "            .then(|| None::<&mut Node>)"),
    # Private names.
    ("nothing mangled", SCOPES, "        if private && listed && !stripped.is_empty() {", "        if false {"),
    ("a class named `__` mangles", SCOPES, "        if private && listed && !stripped.is_empty() {", "        if private && listed {"),
    ("a generic class mangles every name", SCOPES, "            .is_none_or(|only| only.contains(name));", "            .is_none_or(|_| true);"),
    ("a class's bases mangled with its own name", SCOPES, "            self.private.clone_from(&outer);", ""),
    ("the private name kept after the class", SCOPES, "        self.private = outer;\n", ""),
    ("an import's name not mangled", SCOPES, "        let bound = self.mangle(bound);\n", "        let bound = bound.to_owned();\n"),
    ("a `global` name not mangled", SCOPES, "self.globals.insert(self.mangle(name));", "self.globals.insert(name.to_owned());"),
    # The compiler's lookups (`nameop`, `TweakInlinedComprehensionScopes`).
    ("no class-block override", NAMES, "            if differs || in_class_block {", "            if differs {"),
    ("no cell-over-free exception", NAMES, "                && !(inner == Resolved::Cell && scope == Some(Resolved::Free));", ";"),
    ("no hidden fast local", NAMES, "                fast_hidden |= !unit.function_like();", ""),
    ("a walrus target owned by its comprehension", NAMES, "            if used.assigned && !used.nonlocal {", "            if used.assigned {"),
    ("a comprehension owns nothing", NAMES, "                owner = unit_at + 1 + step;", ""),
    ("a class comprehension reads by name", NAMES, "            if unit.block == Block::Class && in_inlined {\n                Lookup::Global", "            if false {\n                Lookup::Global"),
    ("an annotation scope sees no class (closure)", NAMES, "                if (unit.block == Block::Class && !in_inlined) || unit.can_see_class =>", "                if unit.block == Block::Class && !in_inlined =>"),
    ("an annotation scope sees no class (global)", NAMES, "            Some(Resolved::GlobalImplicit) if unit.function_like() && unit.can_see_class => {", "            Some(Resolved::GlobalImplicit) if false => {"),
    ("a never-evaluated local read from the module", NAMES, "                Some(Resolved::Local | Resolved::Cell) => Some(visible),", "                Some(Resolved::Local | Resolved::Cell) => Some(0),"),
    ("an unevaluated name read as evaluated", NAMES, "        if !occurrence.evaluated {", "        if false {"),
    # The binding a lookup reads (spike 0693).
    ("a closure may read a class", NAMES, "            scope.block != Block::Class\n                && matches!(", "            true\n                && matches!("),
    ("a compiler cell read as the module's", NAMES, "        let Some(binder) = binder else {\n            return (Origin::Local, Vec::new());", "        let Some(binder) = binder.or(Some(0)) else {\n            return (Origin::Local, Vec::new());"),
    ("no fallback for a class's global lookup", NAMES, "|class| (Some(class), Some(0))", "|class| (Some(class), None)"),
    ("no fallback for a class's closure lookup", NAMES, "|class| (Some(class), free)", "|class| (Some(class), None)"),
    ("a class's fallback reads only an import", NAMES, "                fallen => fallen,", "                fallen @ (Origin::Import(_), _) => fallen,\n                _ => (Origin::Local, Vec::new()),"),
    ("a rebinding read as a local", NAMES, "            [] if node.uses.get(name).is_some_and(|used| used.binds()) => Origin::Local,", "            _ if node.uses.get(name).is_some_and(|used| used.assigned) => Origin::Local,\n            [] if node.uses.get(name).is_some_and(|used| used.binds()) => Origin::Local,"),
    ("a `*` import read as no binding", NAMES, "            [] if module.star => Origin::Declined(Declined::StarImport),\n", ""),
    # Resolution (tasks 24 to 27): importlib's finders over the host's data.
    ("no built-in importer", RESOLVE, "if !name.contains('.') && self.environment.builtin_module_names.contains(name) {", "if false {"),
    ("no frozen importer", RESOLVE, "        if let Some(frozen) = self.frozen(name) {", "        if let Some(frozen) = self.frozen(name).filter(|_| false) {"),
    ("no standard library by name", RESOLVE, "            Found::NotFound if stdlib() => Found::Stdlib,", "            Found::NotFound if false => Found::Stdlib,"),
    ("sys.path before the roots", RESOLVE, "                self.search(name, roots.chain(path))", "                self.search(name, path.chain(roots))"),
    ("every path entry its first", RESOLVE, ".map(|(at, path)| (path.as_path(), Some(Entry::Path(at))));", ".map(|(_, path)| (path.as_path(), Some(Entry::Path(0))));"),
    ("a module before a package", RESOLVE, "                if let Some(init) = init {", "                if let Some(init) = init.filter(|_| false) {"),
    ("a folder before a module beside it", RESOLVE, "                .find(|file| listing.files.contains(file));", "                .find(|file| listing.files.contains(file) && !is_folder);"),
    ("an early namespace folder wins", RESOLVE, "            if is_folder {\n                portions.push(package);", "            if is_folder {\n                return Found::Namespace { portions: vec![package] };"),
    ("no namespace package", RESOLVE, "        if portions.is_empty() {", "        if true {"),
    ("compiled code before source", RESOLVE, '            .chain([".py", ".pyc"])', '            .chain([".pyc", ".py"])'),
    ("no extension modules", RESOLVE, "            .map(String::as_str)\n            .chain(", "            .map(String::as_str)\n            .filter(|_| false)\n            .chain("),
    ("extension modules after source", RESOLVE, "        self.environment\n            .extension_suffixes\n            .iter()\n            .map(String::as_str)\n            .chain([\".py\", \".pyc\"])", "        [\".py\"]\n            .into_iter()\n            .chain(self.environment.extension_suffixes.iter().map(String::as_str))\n            .chain([\".pyc\"])"),
    ("a link not followed", DISK, "                    self.door().kind(path).ok()", "                    self.door().own_kind(path).ok()"),
    ("a module's own name its package", RESOLVE, "        _ if package => name.to_owned(),", "        _ if package || !name.is_empty() => name.to_owned(),"),
    ("one level too few", RESOLVE, "    for _ in 1..level {", "    for _ in 2..level {"),
    ("a submodule only a file", RESOLVE, "                Found::File { .. }\n                    | Found::Namespace { .. }\n                    | Found::Frozen\n", "                Found::File { .. }\n"),
    ("a frozen submodule unread", RESOLVE, "            let found = match self.frozen(&full) {", "            let found = match None {"),
    ("a frozen name a submodule of a module", RESOLVE, "                Some(frozen) if frozen_package || locations(&found).is_some() => frozen,", "                Some(frozen) => frozen,"),
    ("a frozen submodule only of a frozen package", RESOLVE, "                Some(frozen) if frozen_package || locations(&found).is_some() => frozen,", "                Some(frozen) if frozen_package => frozen,"),
    ("a relative from-import names its module", RESOLVE, '(ImportKind::From, Some(name)) => format!("{module}.{name}"),', '(ImportKind::From, Some(_)) => module.to_owned(),'),
    ("two relative origins not declined", RESOLVE, '            _ => resolution.declined = Some("imported-twice"),', '            _ => {}'),
    # Declines (task 27): what the host's data cannot answer, by name.
    ('another finder ignored', RESOLVE, '        if !environment.meta_path_finders.is_empty() {', '        if false && !environment.meta_path_finders.is_empty() {'),
    ('a `.pth` import ignored', RESOLVE, '        if !environment.pth_import_lines.is_empty() {', '        if false && !environment.pth_import_lines.is_empty() {'),
    ('a path-assigning package searched', RESOLVE, 'PathUse::Adds => Some(Decline::AssignsPath),', 'PathUse::Adds => None,'),
    ("a declined submodule dropped", RESOLVE, "                    | Found::Declined { .. }\n", "\n"),
    # The rules (tasks 30 to 32): the rule cases must see each.
    ("rule: misplaced filters ignored", PLAN, "                    misplaced.push(s.describe())", "                    drop(s)"),
    ("rule: hidden folders walked", PROJECT, "    } else if name.starts_with('.') {", "    } else if name.starts_with('.') && false {"),
    ('rule: the package rule dropped', PROJECT, 'if reading.is_file(&folder.join("__init__.py")) || reading.is_file(&folder.join("__init__.pyi"))\n    {', 'if false {'),
    ('rule: a stub package not a package', PROJECT, 'if reading.is_file(&folder.join("__init__.py")) || reading.is_file(&folder.join("__init__.pyi"))\n    {', 'if reading.is_file(&folder.join("__init__.py")) {'),
    ("rule: a folder the rule names left out by its marker", PROJECT, "        if self.is_named(relative) || self.on_the_way(relative) {\n            return None;\n        }\n        if let Some(own)", "        if false {\n            return None;\n        }\n        if let Some(own)"),
    ("rule: what lies beside the way walked", PROJECT, "        if let Some((ancestor, marker)) = named.beside_the_way(reading, &root_path, &path) {", "        if let Some((ancestor, marker)) = named.beside_the_way(reading, &root_path, &path).filter(|_| false) {"),
    ("rule: a named folder behind a link judged", PROJECT, "            if let Some((path, _)) = blocked {", "            if let Some((path, _)) = blocked.filter(|_| false) {"),
    ('rule: a link to a package read as a folder', PROJECT, '    let what = if reading.is_file(&link.join("__init__.py"))\n        || reading.is_file(&link.join("__init__.pyi"))\n    {', '    let what = if false {'),
    ("rule: a link whose target is walked disclosed as left out", PROJECT, "    if left_out {\n        LeftOut {", "    if true {\n        LeftOut {"),
    ("rule: a left-out count passes links over", PROJECT, "is_python() && (*kind == Kind::File || reading.is_file(entry))", "is_python() && *kind == Kind::File"),
    ("rule: a left-out count takes a link to a folder for a file", PROJECT, "is_python() && (*kind == Kind::File || reading.is_file(entry))", "is_python()"),
    # What holds Python and is no `.py` file (bug 0931): named beside a green, each kind by its name or by its first line.
    ("unread: a notebook passed over", UNREAD, 'Some((_, "ipynb")) => Some(Unread::Notebook),', 'Some((_, "ipynb")) => None,'),
    ("unread: a Cython source passed over", UNREAD, 'Some((_, "pyx")) => Some(Unread::Cython),', 'Some((_, "pyx")) => None,'),
    ("unread: a `.pyw` file passed over", UNREAD, 'Some((_, "pyw")) => Some(Unread::Pyw),', 'Some((_, "pyw")) => None,'),
    ("unread: a script with no suffix passed over", UNREAD, "names_python(begins).then_some(Unread::Script)", "names_python(begins).then_some(Unread::Script).filter(|_| false)"),
    ("unread: any program's script taken for Python's", UNREAD, 'program.windows(6).any(|part| part == b"python")', '!program.is_empty()'),
    ("unread: a line below the first read as it", UNREAD, "begins.split(|byte| *byte == b'\\n').next();", "Some(begins);"),
    ("unread: a first line that is no `#!` line names Python", UNREAD, 'line.strip_prefix(b"#!")', 'Some(line)'),
    ("unread: a file that cannot be read holds no Python", UNREAD, "            None => Some(Unread::Closed),", "            None => None,"),
    ("unread: a first line as long as a virtual environment's cut short", UNREAD, "FIRST_LINE: u64 = 256", "FIRST_LINE: u64 = 24"),
    ("unread: a script beside the way counted as a `.py` file", PROJECT, "            if !is_read {\n", "            if !is_read && what.is_none() {\n"),
    ("unread: what is not read is in no `leftOut`", PROJECT, "    project.left_out.extend(unread);\n", "    drop(unread);\n"),
    ("unread: a script the project's ignore leaves out bears a module's name", PROJECT, '            .chain(self.ignored.iter().cloned())\n            .filter(|path| path.ends_with(".py"))\n', '            .filter(|path| path.ends_with(".py"))\n            .chain(self.ignored.iter().cloned())\n'),
    ("rule: doNotResideIn read as resideIn", JUDGE, '            inside: step.name == "resideIn",', "            inside: true,"),
    ("rule: sourceEmpty never set", JUDGE, "            source_empty: project.source_empty(),", "            source_empty: false,"),
    ("rule: a step's arguments read as a glob", PLAN, "    let args = read_args(name, def.args, args, words)?;", "    let args = read_args(name, Args::Glob, args, words)?;"),
    ("rule: a refusal names its path from the project's root", PROJECT, '    if root == "." || root.is_empty() {\n        return path.to_owned();', '    if true {\n        return path.to_owned();'),
    ("rule: an ignore glob reads a hidden name", PROJECT, "globs.map(|g| Glob::new(g, false).map(|glob| (g.clone(), glob)))", "globs.map(|g| Glob::new(g, true).map(|glob| (g.clone(), glob)))"),
    ("rule: a passed-through count stays at one", PROJECT, "                Some(LeftOut { files: Some(n), .. }) => *n += 1,\n                _ => passed.push", "                Some(LeftOut { files: Some(_), .. }) => {}\n                _ => passed.push"),
    ("rule: only the nearest folder beside the way", PROJECT, "            at = ancestor;\n        }\n        None", "            at = ancestor;\n            break;\n        }\n        None"),
    ("rule: a scriptDirs entry outside the root walked", PROJECT, "            if !path.starts_with(&root) {\n", "            if false {\n"),
    ("rule: a missing scriptDirs entry read as a root", PROJECT, "            if !reading.is_dir(&path) {\n", "            if false {\n"),
    ("rule: a root by another path read as outside", PROJECT, "            if under_by_another_path {", "            if false {"),
    # The kernel's walk and reader, which eess-py is the first to use (their own unit tests hold them).
    ("walk: a folder it cannot read passed over", WALK, ".push((from_root(dir), NotWalked::Unreadable(error)));", ".push((from_root(dir), NotWalked::BrokenLink));"),
    ("walk: a folder left out walked", WALK, "match (self.leave_out)(&folder, &relative) {", "match None::<String> {"),
    ("walk: a link to a folder followed", WALK, "Some(Kind::Folder) => walked\n                            .not_walked\n                            .push((from_root(&path), NotWalked::FolderLink)),", "Some(Kind::Folder) => self.folder(&path, walked),"),
    ("reader: .should() takes no reason from rule()", READER, "                if let Some(Some(because)) = &metadata_because {", "                if let Some(Some(because)) = &None::<Option<String>> {"),
    ("reader: null read as absent", READER, "        if let Some(Value::Null) = args.iter().find(|a| a.is_null()) {", "        if let Some(Value::Null) = None::<&Value> {"),
    # `functions()` and its type hints (task 33).
    ("hints: a condition before .should() counted", PLAN, "    conditions_assert(&steps, words)?;\n", ""),
    ("hints: a condition after a second .that() counted", PLAN, "            RuleStep::That => asserting = false,\n            RuleStep::Dialect(step) if step.kind == Kind::Condition", "            RuleStep::That => {}\n            RuleStep::Dialect(step) if step.kind == Kind::Condition"),
    ("hints: the receiver asked for a hint", HINTS, "        .skip(usize::from(has_receiver(def, facts)))\n", ""),
    ("hints: a static method has a receiver", HINTS, "\n        && !is_static(def, facts)", ""),
    ("hints: a staticmethod of the project's own read as the builtin", HINTS, "read.resolved.declined.is_some()", "true"),
    ("hints: a staticmethod a `*` import may rebind passed over", HINTS, "read.resolved.declined.is_some()", "false"),
    ("hints: `*args` read as the receiver", HINTS, "matches!(p.kind, ParamKind::PositionalOnly | ParamKind::Positional)", "p.name != \"\""),
    ("hints: a nested function has a receiver", HINTS, "    def.in_class\n        && params", "    params"),
    ("hints: the return not asked for", HINTS, "            annotation: returns.as_deref(),", "            annotation: returns.as_deref().or(Some(\"\")),"),
    ("hints: a receiver's hint passed over", HINTS, "    let hinted: Vec<&Place<'_>> = places\n        .iter()", "    let hinted: Vec<&Place<'_>> = places\n        .iter()\n        .skip(1)"),
    ("hints: a class read as a function", JUDGE, "                    .filter(|def| matches!(def.kind, DefKind::Function { .. }))\n", ""),
    # The four options of `haveTypeHints()` (task 34).
    ("options: one the step does not read passed over", PLAN, "        .find(|key| !defs.iter().any(|d| d.name == *key))", "        .find(|_| false)"),
    ("options: any value taken for a flag", PLAN, "(OptionKind::Flag, Some(value @ Value::Bool(true)))", "(OptionKind::Flag, Some(value))"),
    ("options: a false flag read as given", PLAN, "            (_, None) | (OptionKind::Flag, Some(Value::Bool(false))) => {}\n            (OptionKind::Flag, Some(value @ Value::Bool(true)))", "            (_, None) => {}\n            (OptionKind::Flag, Some(value @ Value::Bool(_)))"),
    ("options: not in the rule's sentence", PLAN, "            PyArgs::Options(given) if !given.is_empty() => {", "            PyArgs::Options(given) if given.len() > 9 => {"),
    ("options: ignoreStarArgs not read", HINTS, 'step.flag("ignoreStarArgs")', "false"),
    ("options: ignoreStarArgs ignores every parameter", HINTS, "place.star && step.flag", "step.flag"),
    ("options: ignoreInitReturn not read", HINTS, 'is_init && step.flag("ignoreInitReturn")', "false"),
    ("options: ignoreInitReturn for a function outside a class", HINTS, 'def.in_class && def.name == "__init__"', 'def.name == "__init__"'),
    ("options: refuseAny not read", HINTS, 'step.flag("refuseAny")', "false"),
    ("options: an alias of Any taken for a hint", HINTS, 'Some(import) => import.name.as_deref() == Some("Any"),', 'Some(import) => import.name.as_deref() == Some("Any") && import.asname.is_none(),'),
    ("options: a name imported as another read as Any", HINTS, 'Some(import) => import.name.as_deref() == Some("Any"),', "Some(_) => true,"),
    ('options: a quoted Any taken for a hint', HINTS, 'self::tree(text.value.to_str())', 'None'),
    ('options: `typing.Any` taken for a hint', HINTS, 'parts.last().is_some_and(|last| last == "Any")', 'parts.is_empty()'),
    ('options: an attribute of a call read as Any', HINTS, '                .is_some_and(|parts| parts.last()', '                .is_none_or(|parts| parts.last()'),
    ("options: the module's own Any refused", HINTS, '                && !facts.defs.iter().any(|def| def.qualname == "Any")\n', ""),
    ("options: the module's own assigned Any refused", HINTS, '                && !facts.variables.iter().any(|v| v.qualname == "Any")\n', ""),
    ("options: the module's own aliased Any refused", HINTS, '                && !facts.type_aliases.iter().any(|alias| alias.name == "Any")', ""),
    ("options: a dunder read as private", HINTS, "(dunder || !name.starts_with('_'))", "(!dunder && !name.starts_with('_'))"),
    ("options: a nested function read as public", HINTS, '        name != "<locals>" && (', "        ("),
    # The filters (task 35).
    ("filters: arePublic holds of every element", JUDGE, '("arePublic", _) => Box::new(Is(is_public)),', '("arePublic", _) => Box::new(Is(|_| true)),'),
    ("filters: a variable never public", JUDGE, "        What::Variable(variable, _) => hints::is_public(&variable.qualname),", "        What::Variable(..) => false,"),
    ("filters: areMethods holds of every function", JUDGE, "matches!(what, What::Function(def, _) if def.in_class)", "matches!(what, What::Function(..))"),
    ("filters: areAsync holds of every function", JUDGE, "is_async: true, ..", ".."),
    ("filters: areClassFields holds of every variable", JUDGE, "matches!(what, What::Variable(variable, _) if variable.in_class)", "matches!(what, What::Variable(..))"),
    ("filters: the first decorator decides", JUDGE, "                Names::No => {}\n                Names::Open(why) => open", "                Names::No => return Names::No,\n                Names::Open(why) => open"),
    ("filters: a decorator that names nothing passed over", JUDGE, 'None => Names::Open(format!("`@{written}` is no name")),', "None => Names::No,"),
    ("filters: an undecided decorator passed over", JUDGE, "        self.asked.ran_out().or(open).map_or(Names::No, Names::Open)", "        Names::No"),
    ("call: a callee that is no dotted name kept", JUDGE, "        let Some(callee) = NameRead::of_call(call) else {\n            return Names::No;", "        let Some(callee) = NameRead::of_call(call) else {\n            return Names::Yes(String::new());"),
    ("call: a call that may be of the name dropped", JUDGE, "        self.asked.unless_it_ran_out(answer)", "        match self.asked.unless_it_ran_out(answer) {\n            Names::Open(_) => Names::No,\n            known => known,\n        }"),
    ("call: a call asked of after running out dropped", MEANT, "            Names::No => self.ran_out().map_or(Names::No, Names::Open),\n", ""),
    ("call: a decorator said as a call", JUDGE, "    if call.decorator {\n        format!(\"@{}\", called(call))", "    if false {\n        format!(\"@{}\", called(call))"),
    ("call: every call kept", JUDGE, "        self.asked.unless_it_ran_out(answer)", "        match self.asked.unless_it_ran_out(answer) {\n            Names::No => Names::Yes(String::new()),\n            known => known,\n        }"),
    ("call: two filters taken", PLAN, "    if calls.len() < 2 {", "    if calls.len() < 3 {"),
    ("call: a name written with its () told as any other text", PLAN, "match called.filter(|name| is_dotted(name)) {", "match called.filter(|_| false) {"),
    ("call: a module may be asked for", JUDGE, 'called: step.name != "notRead",', 'called: !matches!(step.name, "notRead" | "call"),'),
    ("call: not told what the rule declares missing", JUDGE, "                    asked: Asked::of(names, self.missing(), Asks::It, modules).of_the_lacked_too(),", "                    asked: Asked::of(names, std::iter::empty(), Asks::It, modules).of_the_lacked_too(),"),
    # What is forbidden of other calls than those kept.
    ("forbids nothing: never said", JUDGE, "            violations.extend(self.asks_of_none_kept(runs));", "            let _ = self.asks_of_none_kept(runs);"),
    ("forbids nothing: said where nothing is kept", JUDGE, "        if examined > 0 && violations.is_empty()", "        if violations.is_empty()"),
    ("forbids nothing: said beside what the rule found", JUDGE, "        if examined > 0 && violations.is_empty() &&", "        if examined > 0 &&"),
    ("forbids nothing: one that may be the other taken for another", JUDGE, "each.all(|answer| matches!(of.unless_it_ran_out(answer), Names::No))", "each.all(|answer| !matches!(of.unless_it_ran_out(answer), Names::Yes(_)))"),
    ("forbids nothing: one name apart is enough", JUDGE, "each.all(|answer| matches!(of.unless_it_ran_out(answer), Names::No))", "each.any(|answer| matches!(of.unless_it_ran_out(answer), Names::No))"),
    ("forbids nothing: a name kept that leads to one forbidden not asked", JUDGE, "                is_none(kept, &asked(names, modules), modules)\n                    && is_none(names, &asked(kept, modules), modules)", "                is_none(names, &asked(kept, modules), modules)"),
    ("forbids nothing: a name forbidden that leads to one kept not asked", JUDGE, "                is_none(kept, &asked(names, modules), modules)\n                    && is_none(names, &asked(kept, modules), modules)", "                is_none(kept, &asked(names, modules), modules)"),
    ("forbids nothing: one run is enough", JUDGE, "            runs.iter().all(|modules| {\n                is_none(kept", "            runs.iter().any(|modules| {\n                is_none(kept"),
    ('filters: `builtins.x` another name than `x`', NAMED, 'name.strip_prefix("builtins.").unwrap_or(name)\n}', 'name\n}'),
    ("filters: a name that is none taken", PLAN, ".filter(|text| is_dotted(text))", ".filter(|_| true)"),
    # The dead globs (task 35).
    ("globs: a dead glob passed over", GLOBS, "        if !lives(glob)? {\n", "        if false {\n"),
    ("globs: a dead ignore passed over", GLOBS, "    for glob in ignore {\n        let option", "    for glob in ignore.iter().take(0) {\n        let option"),
    ("globs: a dead exclusion taken for a selector", GLOBS, 'let selects = (step.name == "resideIn") != negated;', "let selects = true;"),
    ("globs: a negated glob read as it is written", GLOBS, 'let selects = (step.name == "resideIn") != negated;', 'let selects = step.name == "resideIn";'),
    ("globs: an ignored file kept from the ignore's own globs", GLOBS, "        .chain(project.ignored.iter().map(String::as_str))\n", ""),
    ("globs: a dead glob beside a project with no Python", GLOBS, "    if project.source_empty() {\n        return Ok(dead);\n    }\n", ""),
    ("globs: ignored files not named", GLOBS, "    if ignored > 0 {", "    if false {"),
    ("globs: a link not named", GLOBS, 'if glob == left.path || glob.starts_with(&format!("{}/", left.path)) {', "if false {"),
    ("globs: left-out files not named", GLOBS, "        if matched > 0 {", "        if false {"),
    ("globs: files that are not Python not named", GLOBS, "    if let Some(others) = only_others(&read, project) {", "    if let Some(others) = only_others(&read, project).filter(|_| false) {"),
    ("globs: what clears a rule of absence said of every glob", GLOBS, "it matches `{first}`, {}{more}\",", "it matches `{first}`, {}{more}, so nothing can be said of what is there: a rule about `.py` files alone has a glob that ends in `.py`\","),
    ("rule: a rule of absence not told what clears it", JUDGE, '&format!("{}{clears}", glob.diagnosis),', "&glob.diagnosis,"),
    ("globs: Python that is not read taken for what is not there", GLOBS, "    let (first, what) = unread.next()?;", "    let (first, what) = unread.next().filter(|_| false)?;"),
    ("globs: a folder not named", GLOBS, "    if names_kept {\n        return Why::broken(format!(\n            \"it names a folder", "    if false {\n        return Why::broken(format!(\n            \"it names a folder"),
    ("globs: a hidden name not named", GLOBS, "    let hidden = Glob::new(glob, true)?;", "    let hidden = Glob::new(glob, false)?;"),
    ("globs: a glob from the working directory not named", GLOBS, "        && matches_any(rest, &kept().collect::<Vec<_>>())?\n", "        && false\n"),
    ("globs: a glob written from a source root taken for what is not there", GLOBS, "    let behind = from_a_source_root(glob, project)?;", "    let behind = from_a_source_root(glob, project)?.filter(|_| false);"),
    ("globs: a glob written from a source root taken for what is not Python", GLOBS, "behind.map_or_else(|| Why::absent(others), Ok)", "Why::absent(others)"),
    ("globs: the first source root alone asked", GLOBS, "    for root in &project.source_roots {", "    for root in project.source_roots.iter().take(1) {"),
    ("globs: a module's name from a source root not named", GLOBS, "module_among(text, &inside) {", "module_among(text, &inside).filter(|_| false) {"),
    ("globs: a folder from a source root not named", GLOBS, "            .any(|path| path.starts_with(&format!(\"{text}/\")))\n", "            .any(|path| path.starts_with(&format!(\"{text}/\")) && false)\n"),
    ("globs: a glob written from a source root fails a rule of absence", GLOBS, "            broken: true,\n            of_absence: None,\n", "            broken: true,\n            of_absence: Some(\"\"),\n"),
    ("globs: a module's name at the project's root is asked after a source root's", GLOBS, "    if let Some(as_a_path) = as_a_module(glob, project) {", "    if let Some(as_a_path) = as_a_module(glob, project).filter(|_| behind.is_none()) {"),
    # Each half of a glob's braces is asked by itself (bug 1241): which halves there are, which are asked, where one is told, and what is near it.
    ("braces: a dead half passed over", GLOB_SYNTAX, "                dead.push(half.glob.clone());\n", ""),
    ("braces: a file's ending told", GLOB_SYNTAX, "!endings.contains(&but_for_ending(&half.glob)) && ", ""),
    ("braces: a name with a dot in its folder taken for one with an ending", GLOB_SYNTAX, "    let name = glob.rfind('/').map_or(0, |at| at + 1);", "    let name = 0;"),
    ("braces: a half written twice told twice", GLOB_SYNTAX, " && !dead.contains(&half.glob) {", " {"),
    ("braces: the braces in a half not asked", GLOB_SYNTAX, "                ask_halves(&half.glob, half.within.clone(), lives, dead)?;\n", ""),
    ("braces: each pair of two braces asked", GLOB_SYNTAX, "ask_halves(&half.glob, half.within.clone(), lives, dead)?;", "ask_halves(&half.glob, 0..half.glob.len(), lives, dead)?;"),
    ("braces: the halves split at a comma of the braces in one", GLOB_SYNTAX, "            b'{' | b'(' => i = closing(bytes, i).unwrap_or(i),\n", ""),
    ("braces: a comma after a backslash parts two halves", GLOB_SYNTAX, "            b'\\\\' => i += 1,\n            b'{' | b'('", "            b'{' | b'('"),
    ("braces: a brace after a backslash asked", GLOB_SYNTAX, "            b'\\\\' => i += 1,\n            b'[' => {", "            b'[' => {"),
    ("braces: a brace after a backslash closes one", GLOB_SYNTAX, "        if glob[i] == b'\\\\' {", "        if false {"),
    ("braces: a brace in a class asked", GLOB_SYNTAX, "                    .position(|&b| b == b']')", "                    .position(|_| false)"),
    ("braces: a brace in a group asked", GLOB_SYNTAX, "            b'(' => i = closing(bytes, i).unwrap_or(i),\n            b'{' => {", "            b'{' => {"),
    ("braces: a brace that a plus repeats asked", GLOB_SYNTAX, "                        if !repeated {", "                        if true || repeated {"),
    ("braces: a range asked as a list", GLOB_SYNTAX, "                    if halves.len() > 1 {", "                    if !halves.is_empty() {"),
    ("braces: a half of a filter passed over", GLOBS, "            dead_halves(glob, &lives)?\n", "            dead_halves(glob, &lives)?.into_iter().take(0).collect()\n"),
    ("braces: a half that leaves nothing out told", GLOBS, "        let halves = if selects {", "        let halves = if true || selects {"),
    ("braces: a half of what is allowed told", GLOBS, "    let halves = if forbids {", "    let halves = if true || forbids {"),
    ("braces: what is forbidden taken for what is allowed", PLAN, 'Some((step.name == "notImport", targets))', 'Some((step.name != "notImport", targets))'),
    ("braces: a half that may be in an unreadable folder told", GLOBS, "            dead_halves(glob, &lives)?\n", "            dead_halves(glob, &|half: &str| lives(half).and_then(|_| matches_any(half, paths)))?\n"),
    ("braces: a half of a target passed over", IMPORTS, "                        NamesNothing::Halves(halves) => {\n", "                        NamesNothing::Halves(_) if true => {}\n                        NamesNothing::Halves(halves) => {\n"),
    ("braces: a half that selects nothing passed over", JUDGE, "            .chain(self.halves_that_select_nothing(dead))\n", ""),
    ("braces: a half told of a rule declared to select nothing", JUDGE, "        if self.steps.expect_empty == Some(true) || self.asserts_cardinality() {\n            return Vec::new();", "        if self.asserts_cardinality() {\n            return Vec::new();"),
    ("braces: a half that is not there told of a rule of absence", JUDGE, "        if self.steps.expect_empty == Some(true) || self.asserts_cardinality() {\n            return Vec::new();", "        if self.steps.expect_empty == Some(true) {\n            return Vec::new();"),
    ("braces: a half taken for the whole glob that selects nothing", JUDGE, ".filter(|glob| glob.selects && !glob.half)", ".filter(|glob| glob.selects)"),
    ("braces: a half at fault is why any rule examined nothing", JUDGE, "glob.selects && (!glob.half || self.asserts_cardinality())", "glob.selects"),
    ("braces: a half at fault passes a rule of absence", JUDGE, "glob.selects && (!glob.half || self.asserts_cardinality())", "glob.selects && !glob.half"),
    ("braces: what clears a rule of absence not said of a half", GLOBS, "                of_absence: why.of_absence,\n                half: true,", "                of_absence: why.of_absence.and(Some(\"\")),\n                half: true,"),
    ("near: no name said", GLOBS, "    if why.said == NOT_THERE {", "    if false {"),
    ("near: a name said of a half that matches something else", GLOBS, "    if why.said == NOT_THERE {", "    if true {"),
    ("near: several names said as one", GLOBS, "            [_] => why.said +=", "            [_, ..] => why.said +="),
    ("near: every name near", GLOBS, "*apart <= letters.div_ceil(3)", "*apart < usize::MAX"),
    ("near: an ending counted among the letters", GLOBS, "            .map_or(*name, |(stem, _)| stem)\n", "            .map_or(*name, |_| *name)\n"),
    ("near: more names than five said", GLOBS, "            .take(NAMED)\n", ""),
    ("near: the farthest name first", GLOBS, "        near.sort_unstable();\n", "        near.sort_unstable();\n        near.reverse();\n"),
    ("near: a name of any folder", GLOBS, "nth > 0 && folders.is_match(folder)", "nth > 0"),
    ("near: a name of the root for one below it", GLOBS, "                    None => crossing,", "                    None => true,"),
    ("near: a name of the root passed over", GLOBS, "                    None => crossing,", "                    None => false,"),
    ("near: a file passed over", GLOBS, "folders_of.chain([file.path.as_str()])", "folders_of"),
    ("near: the first name asked whatever is there", GLOBS, "        if beside.iter().any(|path| named.is_match(&own(path))) {", "        if false {"),
    ("near: a brace round a slash read as a name", GLOBS, "        if name.contains(['{', '(']) {", "        if false {"),
    # What a dead glob's text alone settles is said first, by the kernel's helper, as eess-md says it (task 100).
    ("globs: what a glob's text settles not said", GLOBS, "        repo_relative_text_problem(glob, \"the project's root\").filter(|_| !under_root)\n", "        repo_relative_text_problem(glob, \"the project's root\").filter(|_| false)\n"),
    ("globs: a glob written whole under the root told to drop its slash", GLOBS, "        repo_relative_text_problem(glob, \"the project's root\").filter(|_| !under_root)\n", "        repo_relative_text_problem(glob, \"the project's root\")\n"),
    ("globs: a parent segment given a glob to write", GLOBS, '|| "name a folder under it, or change the project\'s root".to_owned(),', "|| format!(\"write '{glob}'\"),"),
    # What a walk leaves out is read up to a bound (task 107; ADR-016; spike 1026): the count says that it stopped, and a
    # dead glob's walk that gave up answers that the glob is at fault, so that a rule of absence is never green by running out.
    ("bounds: a folder left out counted past its bound", PROJECT, '        if !budget.spend(".", listed) {\n            return None;\n        }\n', ""),
    ("bounds: the bound of the count not said in the answer", PROJECT, "            more_than: files.is_none().then_some(bound),\n", "            more_than: None,\n"),
    ("bounds: a folder not counted said as one of no Python", RESTS, '(None, Some(entries)) => format!(", more than {entries} entries, not counted"),', "(None, Some(_)) => String::new(),"),
    ("bounds: the kernel hands on a walk that gave up", WALK, "    (!walked.gave_up).then_some(walked)\n", "    Some(walked)\n"),
    ("bounds: a walk that gave up taken for a glob of what is not there", GLOBS, '            return Why::broken(format!(\n                "it may match files in', '            return Why::absent(format!(\n                "it may match files in'),
    ("bounds: the kernel's budget over at its limit", BUDGET, "        self.left >= 0\n", "        self.left > 0\n"),
    ("bounds: the kernel's walk does not say that it gave up", WALK, "                walked.gave_up = true;\n                return;", "                return;"),
    ("bounds: the kernel's walk gives up while its budget holds", WALK, "if !budget.borrow_mut().spend(", "if budget.borrow_mut().spend("),
    ("left out: a folder left out named as a folder taken for what is not there", GLOBS, "        if !named.is_empty() && !names_kept && held > 0 {", "        if false {"),
    ("left out: a kept folder named as a folder told of a folder left out below it", GLOBS, "!named.is_empty() && !names_kept && held > 0", "!named.is_empty() && held > 0"),
    ("left out: a folder written after `./` compared as it is written", GLOBS, "let named = text_of(glob).trim_end_matches('/');", "let named = glob.trim_end_matches('/');"),
    ("left out: every folder named as a folder said to hold Python left out", GLOBS, 'let under = |path: &&String| path.starts_with(&format!("{named}/"));', "let under = |_: &&String| true;"),
    ("left out: a folder left out written with backslashes taken for what is not there", GLOBS, "            if escaped > 0 {", "            if false {"),
    ("left out: every glob written with backslashes said to match in a folder left out", GLOBS, "let escaped = inside.iter().filter(|p| slashed.is_match(p)).count();", "let escaped = inside.len();"),
    ("globs: the kernel drops the diagnosis", TERMINAL, "        dead_glob: evidence.dead_glob,\n", ""),
    ("globs: the kernel says a dead glob after the undecided", TERMINAL, "        } else if let Some(dead) = &out.dead_glob {", "        } else if let Some(dead) = out.dead_glob.as_ref().filter(|_| !undecided) {"),
    # The imports and what a rule asks of them (task 36).
    ("imports: a module with no name has no element", MODULES, "named.unwrap_or_else(|| file.file.clone())", "named.unwrap_or_default()"),
    ("targets: a name no module has passed over", IMPORTS, '        (Found::NotFound, false) => {\n            let (why, fix) = no_module(name, modules, &declared);', '        (Found::NotFound, false) if !name.is_empty() => None,\n        (Found::NotFound, false) => {\n            let (why, fix) = no_module(name, modules, &declared);'),
    # A glob of `files()` that is declared missing (plan 1248): each finding of its own, what it quiets, and which text is a glob.
    ('declared glob: one that the rule does not have is no finding', MISSING, 'if !globs.contains(&glob) {', 'if false {'),
    ('declared glob: one that a file meets holds', MISSING, '.find(|path| read.is_match(path))', '.find(|path| read.is_match(path) && false)'),
    ('declared glob: a folder that it meets is not told', MISSING, 'folder_met(glob, kept.clone())? {', 'folder_met(glob, kept.clone())?.filter(|_| false) {'),
    ('declared glob: a name one slip away is not told', MISSING, 'missing.unanswered(glob, &kept)? else', 'missing.unanswered(glob, &kept)?.filter(|_| false) else'),
    ('declared glob: one at fault itself is told twice', MISSING, 'if why_dead(None, glob, project)?.broken {', 'if false {'),
    ('declared glob: what it hides is not told', MISSING, 'met_elsewhere(glob, &missing.not, project)? {', 'met_elsewhere(glob, &missing.not, project)?.filter(|_| false) {'),
    ('declared glob: what `not` answers of what it hides is told', MISSING, 'met_elsewhere(glob, &missing.not, project)? {', 'met_elsewhere(glob, &[], project)? {'),
    ('declared glob: advised without what it would hide', MISSING, 'match met_elsewhere(glob, &[], project)? {', 'match met_elsewhere(glob, &[], project)?.filter(|_| false) {'),
    ('declared glob: the glob to write is always taken to find something', MISSING, '.any(|path| whole.is_match(path))', '.any(|path| whole.is_match(path) || true)'),
    ('declared glob: one at fault itself is quieted', IMPORTS, 'NamesNothing::Whole(why) if declared && !why.broken => {}', 'NamesNothing::Whole(why) if declared && (!why.broken || true) => {}'),
    ('declared glob: quiets nothing', IMPORTS, 'NamesNothing::Whole(why) if declared && !why.broken => {}', 'NamesNothing::Whole(why) if false && !why.broken => {}'),
    ('declared glob: a declaration is advised of one at fault itself', IMPORTS, 'let fix = if why.broken {\n                                "Correct the glob."', 'let fix = if false {\n                                "Correct the glob."'),
    ('declared glob: a declaration is advised of a half at fault itself', IMPORTS, 'let fix = if why.broken {\n                                    globs::MEND_HALF', 'let fix = if false {\n                                    globs::MEND_HALF'),
    ('declared glob: a half is not told how it is declared', IMPORTS, 'missing::half_or_declared(&half, words)', 'globs::MEND_HALF.to_owned()'),
    ('declared glob: what lies in a folder left out is read for it', IMPORTS, '(!declared).then_some(modules.resolver.reading())', '(!declared || true).then_some(modules.resolver.reading())'),
    ('declared glob: no finding of its own', JUDGE, '        violations.extend(self.declared_globs_findings(project)?);\n', '        let _ = self.declared_globs_findings(project)?;\n'),
    ('declared glob: select() answers over a wrong one', JUDGE, 'self.declared_globs_findings(project)?.first() {', 'self.declared_globs_findings(project)?.first().filter(|_| false) {'),
    ('declared glob: a run does not say what is declared', JUDGE, '            .chain(self.declares(examined, &declared))\n', ''),
    ('declared glob: what an import was let by on is said twice', JUDGE, 'texts.filter(|text| !declared.passed.contains_key(*text))', 'texts.filter(|text| !declared.passed.contains_key(*text) || true)'),
    ("declared glob: not on the rule's entry", JUDGE, '            let_by.entry(missing.text.clone()).or_default();\n', '            let _ = missing;\n'),
    ('declared glob: a text that is no name is not asked', PLAN, '            !is_dotted(&missing.text) || self.globs()', '            self.globs()'),
    ('declared glob: a file at the root is a name', PLAN, '|| self.globs().any(|glob| *glob == missing.text)', '|| self.globs().any(|_| false)'),
    ('declared glob: a file at the root is asked as a name too', PLAN, '(self.asks_for(text) || !self.globs().any(|glob| glob == *text))', '(self.asks_for(text) || !self.globs().any(|_| false))'),
    ('declared glob: a name that is also a glob is not asked as a name', PLAN, '(self.asks_for(text) || !self.globs()', '(!self.globs()'),
    ('declared glob: a file with a hyphen is refused', PLAN, """text.contains(['/', '*', '?', '[', '{']) || text.ends_with(".py")""", """text.contains(['/', '*', '?', '[', '{'])"""),
    ('declared glob: a call is taken for a glob', PLAN, '!is_dotted(text) && !may_be_a_glob(text)', '!is_dotted(text) && !may_be_a_glob(text) && false'),
    ('declared glob: the texts of the line are not listed by rule', NOTES, "            told: Told::Together(vec![declares.listed()]),", "            told: Told::Together(vec![declares.rule.clone()]),"),
    # An import declared missing (task 92, step 2; spike 1048's table): which import a declaration is of, when it may settle one, each cell,
    # and the four ways a declaration declares nothing.
    ('declared missing: a name under the one declared is not of it', IMPORTS, "under.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))", 'under.is_some_and(|rest| rest.is_empty())'),
    ('declared missing: any import is of a name declared', IMPORTS, '            let under = module.strip_prefix(declared.as_str());', '            let under = Some("").filter(|_| !declared.is_empty());'),
    ('declared missing: a declaration that may not settle an import settles it', IMPORTS, '(self.modules.declarable(declared) == Declarable::Yes).then_some(declared)', 'Some(declared)'),
    ('declared missing: a from-import passes where its submodule is forbidden', IMPORTS, '                    Answer::of(names.iter().any(|name| asked.holds(name)))', '                    Answer::No'),
    ("declared missing: forbidden as the standard library's", IMPORTS, '                Answer::of(*owner == ModuleOrigin::ThirdParty)', '                Answer::Yes'),
    ('declared missing: third-party by elimination, and so not forbidden', IMPORTS, '                Answer::of(*owner == ModuleOrigin::ThirdParty)', '                Answer::No'),
    ('declared missing: no file of the project by elimination', IMPORTS, '            (Thing::Unplaced { .. }, _) => Answer::Unknown,', '            (Thing::Unplaced { .. }, _) if self.settled_by(thing).is_some() => Answer::No,\n            (Thing::Unplaced { .. }, _) => Answer::Unknown,'),
    ('declared missing: an undeclared import is allowed or not by its name', IMPORTS, '            Thing::Unplaced { names, .. } if self.settled_by(thing).is_some() => {', '            Thing::Unplaced { names, .. } if self.settled_by(thing).is_some() || true => {'),
    ('declared missing: third-party by elimination, and so allowed', IMPORTS, '                    (Asks::Owner(ModuleOrigin::ThirdParty | ModuleOrigin::Project), _) => {\n                        Answer::Unknown', '                    (Asks::Owner(ModuleOrigin::ThirdParty | ModuleOrigin::Project), _) => {\n                        Answer::Yes'),
    ('declared missing: the submodule alone allowed passes', IMPORTS, '                        if names.iter().any(|name| asked.holds(name)) =>\n                    {\n                        Answer::Unknown\n                    }\n                    (Asks::Owner(ModuleOrigin::ThirdParty', '                        if names.iter().any(|name| asked.holds(name)) =>\n                    {\n                        Answer::Yes\n                    }\n                    (Asks::Owner(ModuleOrigin::ThirdParty'),
    ('declared missing: what the rule does not allow passes', IMPORTS, '                    _ => Answer::No,\n                })\n            }\n            // An import that resolves to nothing is broken', '                    _ => Answer::Yes,\n                })\n            }\n            // An import that resolves to nothing is broken'),
    ('declared missing: a folder with no Python in it is not there', IMPORTS, '            run.there_at_all(name).map(|found| resolved_to(&found, run))', '            None'),
    ("declared missing: what a condition let by is not on the rule's entry", JUDGE, '            declared_missing: let_by\n                .iter()', '            declared_missing: let_by\n                .iter()\n                .filter(|_| false)'),
    ('declared missing: a declared target that the project bears is not asked', IMPORTS, '    contradicted(name, modules).map(|bearer| borne_said(declared, &bearer, modules))', '    None::<Borne>.map(|bearer| borne_said(declared, &bearer, modules))'),
    ('declared missing: a declared target whose first part another run holds is contradicted', IMPORTS, '    whole.or_else(|| part().filter(|_| !modules.another_run_has(&first_name(name))))', '    whole.or_else(part)'),
    ('declared missing: a declared target that another run has is contradicted', IMPORTS, '    let whole = whole.filter(|_| !modules.another_run_has(name));', '    let whole = whole.filter(|_| true);'),
    ('declared missing: a file that would be the whole of a declared target is not asked', IMPORTS, '    let whole = modules.bears_whole(name);', '    let whole: Option<Borne> = None;'),
    ("declared missing: a folder with no Python is not there at a target's door", IMPORTS, '    if let Some(found) = modules.there_at_all(name) {\n        let what = resolved_to(&found, modules);', '    if let Some(found) = modules.there_at_all(name).filter(|_| false) {\n        let what = resolved_to(&found, modules);'),
    ('declared missing: a folder with no Python holds the first part of a declared target', MODULES, '        self.held(&first)\n            .is_empty()\n            .then(|| self.borne(bearer, &first, name))', '        (self.resolver.found_in_any(&first).is_empty()).then(|| self.borne(bearer, &first, name))'),
    ('declared missing: a target under a package whose path moves may be declared', IMPORTS, '    if let Some(package) = under_a_moved_path(name, modules) {', '    if let Some(package) = under_a_moved_path(name, modules).filter(|_| false) {'),
    ('declared missing: a declared target under a package whose path moves is no longer not known', IMPORTS, '                    own.into_iter().chain(of_the_runs(runs, moved))', '                    own.into_iter().chain(of_the_runs(runs, moved).into_iter().take(0))'),
    ('declared missing: a file in a package is the whole of a declared target', MODULES, '        let bearer = named.find(|bearer| !bearer.in_a_package)?;', '        let bearer = named.next()?;'),
    ('declared missing: an expired declaration holds', IMPORTS, '    if let Some(what) = runs.iter().find_map(has) {', '    if let Some(what) = runs.iter().find_map(has).filter(|_| false) {'),
    ('declared missing: a stale declaration holds', IMPORTS, '    if !met {\n        return Some((stale, remove));', '    if false {\n        return Some((stale, remove));'),
    ('declared missing: a declaration that settles nothing is no finding', IMPORTS, '    runs.iter().find_map(|run| match run.declarable(name) {', '    runs.iter().take(0).find_map(|run| match run.declarable(name) {'),
    ('declared missing: what the project bears is not asked', MODULES, '        if let Some(path) = stems.get(&*first) {\n            return Declarable::Borne', '        if let Some(path) = stems.get(&*first).filter(|_| false) {\n            return Declarable::Borne'),
    ('declared missing: what the project bears is asked only where nothing holds the first part', MODULES, '        if let Some(path) = stems.get(&*first) {\n            return Declarable::Borne', '        if let Some(path) = stems.get(&*first).filter(|_| self.resolver.found_in_any(&first).is_empty()) {\n            return Declarable::Borne'),
    ('declared missing: a name under a package that is there may be declared', MODULES, '            _ => Declarable::Held(first),', '            _ => Declarable::Yes,'),
    ('declared missing: settled over a folder that was not read', MODULES, '            Found::NotFound if !held => Declarable::Open,', '            Found::NotFound if !held => Declarable::Yes,'),
    ('declared missing: what a finder may serve is said to be there', MODULES, '            Found::Declined { .. } if !held => Declarable::Open,', '            Found::Declined { .. } if !held && false => Declarable::Open,'),
    ('declared missing: what a finder may serve is settled', MODULES, '            Found::Declined { .. } if !held => Declarable::Open,', '            Found::Declined { .. } if !held => Declarable::Yes,'),
    ('declared missing: what one condition met is forgotten', JUDGE, '            judged.declared = imports.declared();', '            let _ = imports.declared();'),
    ('declared missing: what a run met is forgotten', JUDGE, '            said.declared.merge(judged.declared);\n', ''),
    ('declared missing: what the runs met is forgotten', JUDGE, '            declared.merge(said.declared);\n', ''),
    ('declared missing: a declaration is advised of a name that cannot be declared', IMPORTS, '            first.filter(|first| !borne && self.modules.declarable(first) == Declarable::Yes)', '            first.filter(|_| !borne)'),
    ('declared missing: a declaration is advised where files are forbidden', IMPORTS, '        let other = if files {', '        let other = if false {'),
    ('declared missing: a declaration alone is advised where only third-party modules are allowed', IMPORTS, '        } else if self.only && self.targets.iter().any(others) {', '        } else if false {'),
    ('declared missing: a declaration is advised where the environment holds none of what the project imports', IMPORTS, '            .get_or_init(|| self.modules.holds_an_import_installed())', '            .get_or_init(|| true)'),
    ('declared missing: a pass by a declaration is not said', RESTS, '    (imports > 0).then(|| {', '    (imports > usize::MAX - 1).then(|| {'),
    # A stale declaration is a finding of the rule itself where it is judged, and a refusal where a selection is asked (task 92, step 1).
    ('targets: a stale declaration is no finding', JUDGE, '        violations.extend(self.declared_findings(&declared, &in_use));\n', ''),
    ('targets: a stale declaration handed a selection', JUDGE, '        if let Some(name) = self.stale().next() {', '        if let Some(name) = self.stale().next().filter(|_| false) {'),
    ("targets: a declaration of a target's name is stale", PLAN, 'Target::ModulesNamed(names) if names.contains(name)))\n            || self.definitions()', 'Target::ModulesNamed(names) if names.contains(name) && false))\n            || self.definitions()'),
    ('targets: a declaration of what a step asks for is stale', PLAN, '            || self.definitions().any(|(_, names)| names.contains(name))\n', '            || self.definitions().any(|_| false)\n'),
    ("targets: only the first condition's", PLAN, "                _ => None,\n            })\n            .flat_map(|(forbids, targets)|", "                _ => None,\n            })\n            .take(1)\n            .flat_map(|(forbids, targets)|"),
    ("targets: said of a project with no Python", JUDGE, "        if !project.source_empty() {\n            let faults", "        if true {\n            let faults"),
    ("targets: a negated glob taken", TARGETS, "if glob.is_empty() || glob.starts_with('!') {", "if glob.is_empty() {"),
    # What a rule cannot judge (task 37).
    ("undecided: a subject the rule cannot judge passed over", JUDGE, "        violations.extend(subjects);\n", ""),
    ("undecided: an element a condition cannot judge passed over", JUDGE, "        violations.extend(elements);\n", ""),
    ("undecided: subjects not counted", JUDGE, "undecided: counted(subjects.len())?,", "undecided: 0,"),
    ("undecided: an unreadable folder passed over", JUDGE, "if globs::admit_under(filters, &self.project.ignore, &folder.path)? {", "if false {"),
    ("undecided: an unreadable folder a cause wherever it is", JUDGE, "if globs::admit_under(filters, &self.project.ignore, &folder.path)? {", "if true {"),
    ("undecided: an unreadable folder not disclosed", PROJECT, 'format!("a folder that cannot be read ({error})"),', "String::new(),"),
    ("undecided: the project's ignore not asked of an unreadable folder", GLOBS, "    for glob in ignore {\n        if matches_all_under(glob, folder)? {", "    for glob in ignore {\n        if false {"),
    ("undecided: a selector that may match an unreadable folder dead", GLOBS, "matches_any(glob, paths)? || may_match_unread(glob, project)?", "matches_any(glob, paths)? || (!selects && may_match_unread(glob, project)?)"),
    ("undecided: an ignore that may match an unreadable folder dead", GLOBS, "matches_any(glob, paths)? || may_match_unread(glob, project)?", "matches_any(glob, paths)? || (selects && may_match_unread(glob, project)?)"),
    ("undecided: a syntax error on the first line", PROJECT, ".line_index(TextSize::from(offset))", ".line_index(TextSize::from(0))"),
    # A file with no facts is a cause, whatever the subject.
    ("undecided: a file with no facts passed over by comments()", JUDGE, "            match (&file.read, self.subject) {\n", "            match (&file.read, self.subject) {\n                (Read::Syntax { .. } | Read::Declined(_), \"comments\") => {}\n"),
    ("undecided: a file with no facts passed over by references()", JUDGE, "            match (&file.read, self.subject) {\n", "            match (&file.read, self.subject) {\n                (Read::Syntax { .. } | Read::Declined(_), \"references\") => {}\n"),
    ("undecided: a file with no facts passed over by variables()", JUDGE, "            match (&file.read, self.subject) {\n", "            match (&file.read, self.subject) {\n                (Read::Syntax { .. } | Read::Declined(_), \"variables\") => {}\n"),
    ("undecided: the Python that refuses a file not the one that read it", PROJECT, "                    version.name()\n", "                    PyVersion::Py312.name()\n"),
    ("cycles: a file left out that Python refuses is said on its first line", CYCLES, "let (line, message) = self.modules.why_no_facts(&absolute, &path);", "let (line, message) = (1, self.modules.why_no_facts(&absolute, &path).1);"),
    ("cycles: why an extension's source does not read asked of the extension", MODULES, "let read = project::read_file(self.resolver.reading(), path, self.version);\n        (read.line()", "let read = project::read_file(self.resolver.reading(), &path.with_extension(\"so\"), self.version);\n        (read.line()"),
    ("undecided: a file with no facts that reads after all said to be nothing", PROJECT, "            None => Declined::NotRead.message(file),\n", "            None => String::new(),\n"),
    ('undecided: an `import_module` by a name the project does not write passed over', IMPORTS, '        if read.parts.last().is_some_and(|last| names.contains(last)) {\n            return true;\n        }\n', ''),
    ("select: hands back an undecided selection", JUDGE, '        refuse_undecided(&undecided, Door::named("select()")).map_err(|error| error.message)?;\n', ""),
    ("select: hands back a dead glob's nothing", JUDGE, ".find(|glob| !(glob.selects && declared))", ".find(|_| false)"),
    ("select: a declared empty selection refused", JUDGE, ".find(|glob| !(glob.selects && declared))", ".find(|_| true)"),
    ("select: an element's file named from the working directory", JUDGE, 'json!({ "element": name, "file": element.file.named(), "line": line });', 'json!({ "element": name, "file": element.file.file, "line": line });'),
    ("facts: a definition's first line its keyword's", FACTS, "            |first| self.line(first.expression.start()),", "            |_| self.keyword_line(stmt, decorators),"),
    ("facts: a decorator's name after one call taken off", FACTS, "                    named = &call.func;\n", "                    named = &call.func;\n                    break;\n"),
    ("a `*` import's decline bound as an import", NAMES, "        Origin::Declined(Declined::StarImport) => (\"none\", None, Some(\"star-import\")),", "        Origin::Declined(Declined::StarImport) => (\"import\", None, Some(\"star-import\")),"),
    # Re-written with the modules' identity (the reviews of tasks 33 to 37): resolution.
    ('the standard library by name under a root', RESOLVE, '                && !self.in_roots(&self.find_by_finders(top, order))\n', ''),
    ('every root its first', RESOLVE, 'Some((root.path.as_path(), Some(Entry::Root(at))))', 'Some((root.path.as_path(), Some(Entry::Root(0))))'),
    ('no project origin', RESOLVE, '        if at < self.roots.len() {\n            return Some(ModuleOrigin::Project);\n        }\n', ''),
    ('no standard-library origin on the path', RESOLVE, '        Some(if self.environment.stdlib_module_names.contains(stem) {', '        Some(if false {'),
    ("a file the first entry's that holds it, not the longest's", RESOLVE, '        let (at, inside) = self.entries_over(path, real).next()?;', '        let (at, inside) = self.entries_over(path, real).last()?;'),
    ("a file the path's where a root is as long", RESOLVE, '            let here = at.get(over).into_iter().flatten();', '            let here = at.get(over).into_iter().flatten().rev();'),
    ('a file whose it is as it is reached', RESOLVE, '            .holder(&real, true)\n            .or_else(|| self.holder(&written, false));', '            .holder(&written, false);'),
    ("a namespace package the first folder's", RESOLVE, 'first.filter(|_| rest.iter().all(|owner| owner == first))', 'first.filter(|_| rest.len() < 99)'),
    ('`__main__` looked for', RESOLVE, '        if top == "__main__" {\n            return Found::Declined {', '        if false {\n            return Found::Declined {'),
    ('`importlib.__import__` not a dynamic import', RESOLVE, '                        | "importlib.__import__"\n', ''),
    ('`__import__` not a dynamic import', RESOLVE, '                        | "__import__"\n', ''),
    ('`builtins.__import__` not a dynamic import', RESOLVE, '                        | "builtins.__import__"\n', ''),
    ('a relative import resolved in the order the roots are given in', RESOLVE, 'orders.first().copied().unwrap_or_default()', 'drop(orders);\n                Order::default()'),
    # Filters that ask by name.
    ('hints: a finding on the `def`, not the first decorator', JUDGE, 'What::Function(def, _) | What::Class(def, _) => (def.qualname.clone(), def.first_line),', 'What::Function(def, _) | What::Class(def, _) => (def.qualname.clone(), def.line),'),
    ("filters: a decorator's module by the one name its import writes", NAMED, '            names.extend(module.names.iter().map(|module| format!("{module}{rest}")));\n', '            drop((module, rest));\n'),
    # What an import names.
    ('imports: `from m import x` names no submodule', MODULES, '        if let Some(found) = placed {\n', '        if let Some(found) = placed.filter(|_| false) {\n'),
    ('imports: `from m import x` names the submodule alone', IMPORTS, 'others.iter().chain([module]) {', 'others.iter().chain((!module.runs_only).then_some(module)) {'),
    ('imports: the package named before its submodule', IMPORTS, 'others.iter().chain([module]) {', 'std::iter::once(module).chain(others) {'),
    ('imports: `from __future__` an import', IMPORTS, '|import: &&Import| import.level == 0 && import.module.as_deref() == Some("__future__");', '|import: &&Import| import.level > 99;'),
    ('imports: an import for type checking passed over', IMPORTS, '|import: &&Import| import.level == 0 && import.module.as_deref() == Some("__future__");', '|import: &&Import| import.context.type_checking || import.level == 0 && import.module.as_deref() == Some("__future__");'),
    ('imports: an import in a function passed over', IMPORTS, '|import: &&Import| import.level == 0 && import.module.as_deref() == Some("__future__");', '|import: &&Import| import.context.function || import.level == 0 && import.module.as_deref() == Some("__future__");'),
    ('imports: a name matched by its letters', MODULES, 'asked.under.insert(format!("{name}."));', 'asked.under.insert(name.clone());'),
    ('imports: an unresolved import passes', IMPORTS, '            (Thing::Unplaced { .. }, _) => Answer::Unknown,', '            (Thing::Unplaced { .. }, _) => Answer::No,'),
    ('imports: an unresolved import of the layer not a violation', IMPORTS, '                if asked.holds(first) {\n                    Answer::Yes', '                if asked.holds(first) {\n                    Answer::Unknown'),
    ('imports: an optional import never allowed by its name', IMPORTS, '            Thing::Unplaced { .. } if !optional => Answer::Unknown,', '            Thing::Unplaced { .. } if !optional || optional => Answer::Unknown,'),
    ("imports: an optional import's name never settles that it is not allowed", IMPORTS, '                (Asks::Modules(asked), Some(_)) if !names.iter().any(|name| asked.holds(name)) => {\n                    Answer::No', '                (Asks::Modules(asked), Some(_)) if !names.iter().any(|name| asked.holds(name)) => {\n                    Answer::Unknown'),
    ("imports: an optional import may be the standard library's", IMPORTS, '                (Asks::Owner(ModuleOrigin::Stdlib), Some(_)) => Answer::No,\n', ''),
    ('undecided: an unresolved import allowed by its name', IMPORTS, '            Thing::Unplaced { .. } if !optional => Answer::Unknown,\n', ''),
    ("imports: what the rule cannot judge passed over", JUDGE, "            if said.cause {\n                judged.causes.push(cause(", "            if said.cause {\n                drop(cause("),
    ('undecided: `import_module` no import', IMPORTS, '    "importlib.import_module",\n', ''),
    ('undecided: `importlib.__import__` no import', IMPORTS, '    "importlib.__import__",\n', ''),
    ('undecided: `__import__` no import', IMPORTS, '    "__import__",\n', ''),
    ('undecided: what a package that sets its path may hold passed over', IMPORTS, 'if asked.holds(name) => {\n                Answer::Unknown', 'if asked.holds(name) => {\n                Answer::No'),
    ('undecided: what such a package may hold never allowed', IMPORTS, '(Asks::Modules(asked), _) => Answer::of(asked.holds(name)),', '(Asks::Modules(_), _) => Answer::No,'),
    ('undecided: what such a package may hold no file of the project', IMPORTS, '                Asks::Files(_),\n            ) => Answer::Unknown,', '                Asks::Files(_),\n            ) => Answer::No,'),
    ("undecided: such a package another's a file of the project", IMPORTS, '                    owner: None | Some(ModuleOrigin::Project),\n                    ..', '                    ..'),
    # What a package binds (enforcement's B1, and question 2).
    ('binds: a namespace package gives any name', MODULES, '                return vec![match placed {', '                if placed.is_none() {\n                    return Vec::new();\n                }\n                return vec![match placed {'),
    ('binds: a package gives any name', MODULES, '                let lacks = self.lacks((module, package), name, order);\n                vec![Other::either(lacks)]', '                Vec::new()'),
    ('binds: an annotation alone binds', BINDINGS, '    let annotated = variables.peek().is_some();', '    let annotated = variables.peek().is_some_and(|_| false);'),
    ('modules: a plain module\'s name not known passes but for a file that bears it', MODULES, '            Binds::Unknown | Binds::Itself if !served && self.facts_at(path).is_some() => {', '            Binds::Unknown | Binds::Itself if !served && self.facts_at(path).is_some() && false => {'),
    ('binds: what a `*` takes of an `__init__` that sets its own package is read as it is named', BINDINGS, '                // Read from the package the `__init__` sets for itself: any module of it may be imported (bug 0843).\n                runs_more = true;', '                // Read from the package the `__init__` sets for itself: any module of it may be imported (bug 0843).\n                runs_more = false;'),
    ('binds: a relative import binds as the module is named, whatever package it sets for itself', BINDINGS, '            if sets_package && import.level > 0 {', '            if false && sets_package && import.level > 0 {'),
    ('modules: a relative import is read as the module is named, whatever package it sets for itself', MODULES, '        if import.level > 0 && sets_package {', '        if false && import.level > 0 && sets_package {'),
    ('resolve: a file on the path is passed over, as a folder that holds nothing', RESOLVE, '            None if self.reading.is_file(folder) => Searched::File,', '            None if self.reading.is_file(folder) => Searched::Nothing,'),
    ('binds: a with binds on every way by its body', BINDINGS, '            Kind::With { binds, .. } => self.is_among(binds),\n            _ => false,', '            Kind::With { binds, body } => self.is_among(binds) || self.on_every_way(body, false),\n            _ => false,'),
    ('once: a module has no statements of its own', FACTS, '    collector.facts.body = crate::body::of(&parsed.syntax().body, &collector.index);\n', ''),
    ('once: a name asked of a module parses its text again', DISK, '        if let Some(facts) = held {\n            return Some(facts.body.clone());', '        if let Some(facts) = held.filter(|_| false) {\n            return Some(facts.body.clone());'),
    ('once: a text with no facts has no statements', DISK, 'crate::own_statements(&source, version)', 'crate::own_statements(&source, version).filter(|_| false)'),
    ('once: a text that cannot be read has no statements', DISK, 'let source = self.text(path, version).unwrap_or_default();\n            crate::own_statements', 'let source = self.text(path, version)?;\n            crate::own_statements'),
    ('once: a read that does not hold is held while the next is made', JUDGE, '        self.kept.let_go(&key);\n', ''),
    ('once: a key let go and kept again is the earliest still', BOUNDED, '        if kept {\n            self.replaced.insert(key.to_owned());\n        }\n        kept\n', '        kept\n'),
    ('once: the facts keep what their lists were given', FACTS, '    collector.facts.shrunk()\n}', '    collector.facts\n}'),
    ('kept: each rule works out again what an import names', MODULES, '        if let Some(kept) = known {\n            self.resolver.turned_on();', '        if let Some(kept) = known.filter(|_| false) {\n            self.resolver.turned_on();'),
    ("kept: a reading is another file's of the same import", MODULES, '        let key = (file.to_path_buf(), import.clone());\n        let known', '        let key = (PathBuf::new(), import.clone());\n        let known'),
    ("kept: a reading is worked out with the rule's own names", MODULES, '            named_stdlib_modules: &OF_NO_RULE,', '            named_stdlib_modules: self.named_stdlib_modules,'),
    ('kept: a reading handed on keeps the questions turned on', MODULES, '            self.resolver.turned_on();\n            return kept;', '            return kept;'),
    ('kept: a reading that asked no order is kept', MODULES, '        if let_go {\n            let kept = readings.clone();', '        if true {\n            let kept = readings.clone();'),
    ('kept: no reading is kept', MODULES, '            self.resolver.turned_on();\n            let_go = true;\n', '            self.resolver.turned_on();\n'),
    ('kept: the readings kept weigh nothing', MODULES, '            + KEPT_READING * named\n', ''),
    ('itself: a module running the import binds for certain what it binds above on some ways', BINDINGS, '            && !self.binds_on_every_way(path, name, asked)', '            && until.is_none()\n            && !self.binds_on_every_way(path, name, asked)'),
    ('itself: an import of the module\'s own name binds it', BINDINGS, 'own.takes != self.name && self.has_by(line, &own.takes)', '(own.takes == self.name || self.has_by(line, &own.takes))'),
    ('itself: an import of the module\'s own name binds nothing where what it raises is caught', BINDINGS, '        self.caught || own.all(', '        false || own.all('),
    ('itself: an import of the module\'s own name is caught wherever it is', BINDINGS, '        self.caught || own.all(', '        true || own.all('),
    ('itself: a ModuleNotFoundError catches a name that is not there', BODY, '        matches!(name, "ImportError" | "Exception" | "BaseException")', '        matches!(name, "ImportError" | "Exception" | "BaseException" | "ModuleNotFoundError")'),
    ('itself: an except Exception catches no import', BODY, '        matches!(name, "ImportError" | "Exception" | "BaseException")', '        matches!(name, "ImportError")'),
    ('itself: one of two imports of a name on a line is enough', BINDINGS, 'own.all(|own| own.takes != self.name', 'own.any(|own| own.takes != self.name'),
    ('itself: what a star gives is never taken away', BINDINGS, '        ways.on_every_way(body, asked.given)', '        asked.given || ways.on_every_way(body, false)'),
    ("itself: a del on the import's own line takes nothing away", BINDINGS, '            _ => bound && !statement.takes_away(self.name),', '            _ => bound,'),
    ('itself: an import of another name of the module\'s own binds for certain', BINDINGS, 'own.takes != self.name && self.has_by(line, &own.takes)', 'own.takes != self.name'),
    ('itself: an import of another name of the module\'s own is no binding of it', BINDINGS, 'own.binds == name && own.takes == name', 'own.binds == name'),
    ('itself: what a star gives a module that imports it from itself is the module\'s own', BINDINGS, '        let given = by_itself && !binds_by_statement(', '        let given = false && by_itself && !binds_by_statement('),
    ('itself: what every module has is bound on some ways above an import', BINDINGS, '        if until.is_some() && OF_EVERY_MODULE.contains(&name) {', '        if false && until.is_some() && OF_EVERY_MODULE.contains(&name) {'),
    ('itself: an except has what its try bound', BINDINGS, '        self.on_every_way(body, kept)', '        self.on_every_way(body, if caught.is_some() { self.in_try(tried).on_every_way(&tried.body, bound) } else { kept })'),
    ('itself: an except keeps what its try took away', BINDINGS, '        let kept = bound && !before;', '        let kept = bound;'),
    ('itself: a handler of an except* before keeps the name', BINDINGS, '        if caught.is_none() || tried.is_star {', '        if caught.is_none() {'),
    ('itself: another handler of a plain except runs before', BINDINGS, '        if caught.is_none() || tried.is_star {', '        if true {'),
    ('itself: a finally has what its try bound', BINDINGS, '        self.on_every_way(body, kept)', '        self.on_every_way(body, if caught.is_none() { self.in_try(tried).on_every_way(&tried.body, bound) } else { kept })'),
    ('itself: an else has not what its try bound', BINDINGS, '                        &tried.orelse,\n                        self.in_try(tried).on_every_way(&tried.body, bound),\n', '                        &tried.orelse,\n                        bound,\n'),
    ('itself: a for keeps what the round before took away', BINDINGS, '                    let bound = again || self.is_among(binds);', '                    let bound = bound || self.is_among(binds);'),
    ('itself: a for has not its target', BINDINGS, '                    let bound = again || self.is_among(binds);', '                    let bound = again;'),
    ("itself: a loop's else keeps what the loop took away", BINDINGS, 'self.on_every_way(orelse, again)', 'self.on_every_way(orelse, bound)'),
    ('itself: an except of several classes catches no import', BODY, 'return classes.elts.iter().any(is_over)', 'return false'),
    ('itself: a while keeps what the round before took away', BINDINGS, '                body.map_or(again, |body| self.on_every_way(body, again))', '                body.map_or(again, |body| self.on_every_way(body, bound))'),
    ('itself: a with has not its target in its body', BINDINGS, '                let bound = bound || self.binds_whichever_way(statement);\n', ''),
    ('itself: a class has what its own body binds', BODY, '        Stmt::ClassDef(def) => Kind::Def {\n            name: def.name.to_string(),\n            takes_away: taken_away(statement),\n        },', '        Stmt::ClassDef(def) => Kind::With {\n            binds: vec![def.name.to_string()],\n            body: block(&def.body),\n        },'),
    ('itself: a class keeps what its body takes from the module', BINDINGS, '            Kind::Def { .. } => bound && !statement.takes_away(self.name),', '            Kind::Def { .. } => bound,'),
    ('itself: a name asked of a module at one line is what it is at another', MODULES, '        if let Some(every) = self.every_way.borrow().get(&key) {', '        let same = |each: &EveryWay| each.0 == key.0 && each.1 == key.1;\n        let held = self.every_way.borrow().iter().find(|(each, _)| same(each)).map(|(_, every)| *every);\n        if let Some(every) = &held {'),
    ('binds: what a star takes of a module that binds the name on some ways is taken for certain', BINDINGS, '        if as_star && taking && matches!(said, Some(Binds::Yes)) && on_some_ways() {', '        if false && as_star && taking && matches!(said, Some(Binds::Yes)) && on_some_ways() {'),
    ('binds: what a star takes of a name __all__ lists and the module binds on some ways is taken for certain', BINDINGS, '                        _ if listed && unsure() => Binds::Unknown,\n', ''),
    ('stores: what a doubted way gives is the module', WALK_OF_NAMES, 'self.besides |= stand.doubted || other.besides && stand.counts;', 'self.besides |= other.besides && stand.counts;'),
    ('stores: what else it is given does not count', WALK_OF_NAMES, 'self.besides |= stand.doubted || other.besides && stand.counts;', 'self.besides |= stand.doubted;'),
    ('stores: a way that does not count is another', WALK_OF_NAMES, 'self.besides |= stand.doubted || other.besides && stand.counts;', 'self.besides |= stand.doubted || other.besides;'),
    ("stores: what is taken of a value is the module's", WALK_OF_NAMES, 'let otherwise = held.value == Valued::Itself || !held.defined.is_empty();', 'let otherwise = !held.defined.is_empty();'),
    ("stores: what is taken of a class is the module's", WALK_OF_NAMES, 'let otherwise = held.value == Valued::Itself || !held.defined.is_empty();', 'let otherwise = held.value == Valued::Itself;'),
    ("stores: what is taken of what may be anything else is the module's", WALK_OF_NAMES, '(ground.other, ground.besides) = (held.other, held.besides || otherwise);', '(ground.other, ground.besides) = (held.other, otherwise);'),
    ('stores: what an object no module holds is given is the module', WALK_OF_NAMES, 'Lies::Elsewhere => (ground.other, ground.besides) = (true, true),', 'Lies::Elsewhere => ground.other = true,'),
    ('stores: a package gives the name of its module nothing', WALK_OF_NAMES, 'hidden: matches!(lies, Lies::Module(_)) && self.is_hidden(name),', 'hidden: false && self.is_hidden(name),'),
    ('stores: a value a package gives the name of its module is none', WALK_OF_NAMES, 'leads.value || !leads.defined.is_empty()\n', '!leads.defined.is_empty()\n'),
    ('stores: a class a package gives the name of its module is none', WALK_OF_NAMES, 'leads.value || !leads.defined.is_empty()\n', 'leads.value\n'),
    ('stores: what to do about a name that is set is not said', JUDGE, 'let fix = advice.as_deref().unwrap_or(fix);', 'let fix = advice.as_deref().filter(|_| false).unwrap_or(fix);'),
    ('stores: a dictionary is not written out', FACTS, '        | Expr::Dict(_)\n        | Expr::ListComp(_)', '        | Expr::ListComp(_)'),
    ('stores: a lambda is not written out', FACTS, '        | Expr::Generator(_)\n        | Expr::Lambda(_) => true,', '        | Expr::Generator(_) => true,'),
    ('binds: what a found module lacks is taken as certain', BINDINGS, '                        Binds::Yes\n                    } else {\n                        Binds::Unknown\n                    }', '                        Binds::Yes\n                    } else {\n                        Binds::No\n                    }'),
    ('binds: what a found namespace package lacks is taken as certain', BINDINGS, '            Found::Namespace { .. } => Binds::Unknown,', '            Found::Namespace { .. } => Binds::No,'),
    ('defined: a target bound only on some ways is read as there', DEFINED, '    if let Some(why) = bound_on_some_ways(module, found, first, modules) {', '    if let Some(why) = bound_on_some_ways(module, found, first, modules).filter(|_| false) {'),
    ('binds: what an import takes of a found module is taken for certain', BINDINGS, '                let taken = taken.filter(|_| taking);', '                let taken = taken.filter(|_| false);'),
    ('binds: a name a module binds only on some ways is taken for certain', BINDINGS, '            Binds::Yes if on_some_ways() => Binds::Unknown,', '            Binds::Yes if on_some_ways() && false => Binds::Unknown,'),
    ('binds: an import of what a finder may find binds for certain', BINDINGS, '            _ if may => said = Some(Binds::Unknown),\n', ''),
    ('binds: an import of what no finder finds binds', BINDINGS, '                || matches!(resolution.found, Found::NotFound)\n', ''),
    ('binds: an import of nothing binds', BINDINGS, '                by.broken = true;', '                by.said = Some(Binds::Yes);\n                break;'),
    ("binds: a `for` binds nothing", BINDINGS, "            None if !itself && !broken => said = Some(Binds::Yes),\n", ""),
    ("binds: a function's `global` binds nothing", BINDINGS, 'above.is_none() && is_set_elsewhere(facts, name)', 'above.is_some() && is_set_elsewhere(facts, name)'),
    ('binds: a `:=` in a comprehension at the top binds nothing', BINDINGS, '        || declares(&facts.scopes, name) && !within(&facts.scopes, name)\n', ''),
    ('binds: a definition binds nothing', BINDINGS, '.any(|def| def.qualname == name && is_above(def.line))', '.any(|_| false)'),
    ('binds: what every module has is no name of it', BINDINGS, 'if OF_EVERY_MODULE.contains(&name) {', 'if false {'),
    ("binds: a `*` import binds nothing", BINDINGS, "        let stars = imports().filter(|import| import.name.as_deref() == Some(\"*\"));", "        let stars = imports().filter(|import| import.name.as_deref() == Some(\"*\") && false);"),
    ("binds: a `*` import binds what `__all__` leaves out", BINDINGS, "                        true => Binds::No,\n                        false => Binds::Unknown,", "                        _ => Binds::Yes,"),
    ("binds: a `*` import that is not read binds nothing", BINDINGS, "        let Some(facts) = self.facts_at(path) else {\n            return Started::Said(Binds::Unknown);", "        let Some(facts) = self.facts_at(path) else {\n            return Started::Said(Binds::No);"),
    ('binds: a `*` import gives no module its package may hold', BINDINGS, 'matches!(found, Found::File { .. } | Found::Namespace { .. })\n    }\n\n    /// Whether `from module import *` binds', 'matches!(found, Found::Frozen)\n    }\n\n    /// Whether `from module import *` binds'),
    ("binds: a module's `__getattr__` gives nothing", BINDINGS, "            None => is_symbol(facts, \"__getattr__\"),", "            None => false,"),
    # Bug 0854: a package's import of its own module of a name binds it where that module is there.
    ('binds: a module of its own that may not be there is there', BINDINGS, 'Binds::Itself if starring.taking && self.is_declined(&starring.module, name, order) => {', 'Binds::Itself if false && starring.taking && self.is_declined(&starring.module, name, order) => {'),
    ('binds: a name is not known of a module that may not be there, to the names walk too', BINDINGS, 'Binds::Itself if starring.taking && self.is_declined(&starring.module, name, order) => {', 'Binds::Itself if self.is_declined(&starring.module, name, order) => {'),
    ('binds: a module of its own that is not there is bound by another name', BINDINGS, 'let lacks = taking && matches!(resolution.found, Found::NotFound);', 'let lacks = false && taking && matches!(resolution.found, Found::NotFound);'),
    ('binds: a module that is not there names nothing, to the names walk too', BINDINGS, 'let lacks = taking && matches!(resolution.found, Found::NotFound);', 'let lacks = matches!(resolution.found, Found::NotFound);'),
    ("absent: a module of a package that is in its folder may not be there", BINDINGS, 'matches!(found, Found::Declined { .. })\n    }\n\n    /// Whether the package `module` holds', 'true || matches!(found, Found::Declined { .. })\n    }\n\n    /// Whether the package `module` holds'),
    ("absent: what a plain module imports of its own is there", MODULES, "            Binds::Unknown | Binds::Itself if !served", "            Binds::Unknown if !served"),
    ("absent: nothing is imported of a module that is no package", RESOLVE, "            Found::NotFound if stdlib() => Found::Stdlib,\n", "            Found::NotFound if stdlib() => Found::Stdlib,\n            Found::NotFound if name.rsplit_once('.').is_some_and(|(parent, _)| matches!(self.find_by_finders(parent, order), Found::File { package: false, .. })) => Found::NotFound,\n"),
    ('binds: an import of the submodule itself is another name', BINDINGS, '                by.itself = true;', '                by.said = Some(Binds::Yes);\n                break;'),
    ("binds: a package's own import sees what it binds below", BINDINGS, 'let above = running.then_some(written.import.line);', 'let above = (running && written.import.line == 0).then_some(written.import.line);'),
    ('imports: a package asked for beside its submodule alone', IMPORTS, 'asked.filter(|named| !named.runs_only)', 'asked'),
    ('imports: a package never asked for beside its submodule', MODULES, 'runs_only: self.takes(&[Takes::Submodule]),', 'runs_only: !self.others.is_empty(),'),
    # What `from package import *` takes.
    ('star: what `__all__` lists not imported', BINDINGS, '                    .flat_map(|change| change.names.clone().unwrap_or_default())', '                    .flat_map(|_| Vec::<String>::new())'),
    ('star: an `__all__` that is not read lists nothing more', BINDINGS, 'facts.all.iter().any(|change| change.names.is_none()),', 'false,'),
    ("star: an installed package's passed over", BINDINGS, '            None => (Vec::new(), true),', '            None => (Vec::new(), false),'),
    ('star: what an `__init__` imports not bound in its package', BINDINGS, "                names.extend(\n                    name.filter(|name| !name.starts_with('_'))", '                names.extend(\n                    name.filter(|_| false)'),
    ('star: what a module it runs may load passed over', BINDINGS, '        (names, runs_more)', '        (names, runs_more && false)'),
    ('star: a private module taken with no `__all__`', BINDINGS, "(listed || !name.starts_with('_'))", '(listed || !name.is_empty())'),
    ('star: what it may take passes', IMPORTS, '                if known { Answer::No } else { Answer::Unknown }', '                if known { Answer::No } else { Answer::No }'),
    ('star: what it may take allowed', IMPORTS, '                if known { Answer::Yes } else { Answer::Unknown }', '                if known { Answer::Yes } else { Answer::Yes }'),
    # Whose a file is, and every name and path it has.
    ('identity: a file kept by the path it is found by', MODULES, 'if let Some(kept) = self.kept.get(&real) {', 'if let Some(kept) = self.kept.get(&written) {'),
    ("identity: the project's root as it is spelled", MODULES, 'real_root: reading.real_path(&root).unwrap_or_else(|| root.clone()),', 'real_root: root.clone(),'),
    ('identity: what lies behind a link passed', IMPORTS, '        false if behind => Answer::Unknown,', '        false if behind => Answer::No,'),
    ('identity: what lies behind a link asked whose it is, passed', IMPORTS, '.map_or(Answer::Unknown, |owner| Answer::of(*asked == owner))', '.map_or(Answer::No, |owner| Answer::of(*asked == owner))'),
    ('identity: only the last folder of a namespace package', IMPORTS, '        Answer::any(answers)\n    };', '        answers.last().unwrap_or(Answer::No)\n    };'),
    ('identity: only the first folder of a namespace package', IMPORTS, '        Answer::any(answers)\n    };', '        answers.next().unwrap_or(Answer::No)\n    };'),
    ("identity: whose a namespace package's first folder is, it is", IMPORTS, '    if answers.all(|answer| answer == first) {', '    if answers.count() < 99 {'),
    ('identity: a namespace package asked whose it is beside its module', IMPORTS, 'if passed_through && matches!(target.asks, Asks::Owner(_)) {', 'if false && passed_through {'),
    ('imports: one portion of a namespace package allows it', IMPORTS, '        let all = Answer::all(places(module)', '        let all = Answer::any(places(module)'),
    ('imports: a file named by one root alone', RESOLVE, '        let inside = self.entries_over(path, real).map(|(_, inside)| inside);', '        let inside = self.entries_over(path, real).take(1).map(|(_, inside)| inside);'),
    ('identity: an extension module has one name', RESOLVE, 'let suffixes: Vec<&str> = self.suffixes().chain([".pyi"]).collect();\n        let inside', 'let suffixes: Vec<&str> = vec![".py", ".pyi"];\n        let inside'),
    ('imports: a file named as the import names it alone', MODULES, '            names: names.chain([name.to_owned()]).collect(),', '            names: names.take(0).chain([name.to_owned()]).collect(),'),
    ('identity: a file not named by the links to it', MODULES, '            .map(|path| self.root.join(path))\n            .collect();\n        spelled', '            .take(0)\n            .map(|path| self.root.join(path))\n            .collect();\n        spelled'),
    ('identity: a file not named through a linked folder', MODULES, '        spelled.extend(self.linked(&real));\n', ''),
    ('identity: a file not named as what is installed', MODULES, '            .chain(self.resolver.names_at(&real, folder, true))\n', ''),
    ('imports: a target named as the rule names it alone', MODULES, '                asked.modules.extend(module.names);\n', ''),
    ('identity: what lies under a target named as the rule names it alone', MODULES, '                        .extend(place.names.iter().map(|name| format!("{name}.")));', '                        .extend(place.names.iter().take(0).map(|name| format!("{name}.")));'),
    ("imports: the project's file third party by the path it is found by", MODULES, '            if is_at.is_some() || place.owner.is_none() {', '            if place.owner.is_none() {'),
    ("identity: a link to an installed file the project's", MODULES, '            if is_at.is_some() || place.owner.is_none() {', '            if true {'),
    ('imports: an ignored file no file of the project', MODULES, '            (_, Some(is_at)) if self.seen.contains(is_at) => {', '            (_, Some(is_at)) if self.seen.contains(is_at) && at.is_none() => {'),
    ('identity: a folder a root holds and the walk leaves out no file of the project', MODULES, '                if projects {\n                    place.paths.push(is_at.to_owned());', '                if projects && at.is_empty() {\n                    place.paths.push(is_at.to_owned());'),
    ("identity: a venv in the project is the project's", MODULES, '.any(|folder| project::is_an_environment(reading, &self.real_root.join(folder)))', '.any(|_| false)'),
    ("identity: a conda environment in the project is the project's", PROJECT, 'reading.is_file(&folder.join("pyvenv.cfg")) || reading.is_dir(&folder.join("conda-meta"))', 'reading.is_file(&folder.join("pyvenv.cfg"))'),
    ('identity: a file the walk leaves out and the path holds passed', IMPORTS, '            if place.unread.as_ref().is_some_and(matched) {', '            if false {'),
    ('identity: what another root links to passed over', MODULES, '                place.behind = Some(at.unwrap_or(is_at).to_owned());\n                place.owner = None;', '                let _ = is_at;'),
    ('identity: a folder with no Python is the package it is named as', MODULES, '        !portions.iter().any(|folder|', '        false && !portions.iter().any(|folder|'),
    ('identity: every namespace package is a folder with no Python', MODULES, '        !portions.iter().any(|folder|', '        !portions.iter().take(0).any(|folder|'),
    # The order of the roots.
    ('roots: only the order given asked of', MODULES, 'let mut loading = self.resolver.that_load(file, orders);', 'let mut loading = self.resolver.that_load(file, orders);\n            loading.truncate(1);'),
    ('roots: a file judged in an order that loads another', ORDERS, '            orders.retain(|order| self.loads(&own, file, *order));', '            drop(own);'),
    ('roots: an import of a file no order loads passed over', MODULES, '                if relative {\n                    return (None, let_go);\n                }\n', ''),
    ("roots: what a package's own names turn on not asked of", MODULES, '            asked.extend(self.resolver.turned_on());\n', ''),
    ('roots: the first answer taken', IMPORTS, '            [one] => one.clone()?,', '            [one, ..] => one.clone()?,'),
    ('roots: two violations taken for what is not known', IMPORTS, 'matches!(answer, Some(Answered { cause: false, .. }))) =>', 'matches!(answer, Some(Answered { cause: false, .. })) && false) =>'),
    # A name nothing holds, settled against what is forbidden: question 1's six conditions.
    ("settled: 1. a name of the project's", MODULES, '                    outside && !matches!(place.owner, None | Some(ModuleOrigin::Project))', '                    outside || place.paths.len() < 99'),
    ('settled: 1. a name nothing holds and nothing declares', MODULES, 'return declared(name) || self.find_named(name) == Found::Stdlib;', 'return true;'),
    ('settled: 2. one a finder may serve', IMPORTS, '} else if *missing && self.settles(target.target, first) == Settled::Yes {', '} else if self.settles(target.target, first) == Settled::Yes {'),
    ('settled: 3. one the project has a file of', MODULES, '            (true, true) => Settled::ButForTheProject,', '            (true, true) => Settled::Yes,'),
    ('settled: 3. where a folder cannot be read', MODULES, '            (false, _) => Settled::No,', '            (false, true) => Settled::No,\n            (false, false) => Settled::Yes,'),
    ('settled: 3. by its last part', IMPORTS, "self.modules.settles(names, &first_name(name), &declared)", "self.modules.settles(names, name.rsplit('.').next().unwrap_or_default(), &declared)"),
    ('settled: 3. where a link has the name', PROJECT, 'files.into_iter().filter(is_one).chain(links)', 'files.into_iter().filter(is_one).chain(links.take(0))'),
    # What lies in the project's folder and is none of the project's (the trial on a workspace).
    ('settled: 3. what a venv in the tree holds is the project\'s', PROJECT, '            Marker::Venv | Marker::Conda | Marker::VersionControl | Marker::NodeModules\n', '            Marker::Conda | Marker::VersionControl | Marker::NodeModules\n'),
    ('settled: 3. what a conda environment holds is the project\'s', PROJECT, '            Marker::Venv | Marker::Conda | Marker::VersionControl | Marker::NodeModules\n', '            Marker::Venv | Marker::VersionControl | Marker::NodeModules\n'),
    ('settled: 3. what a version control keeps is the project\'s', PROJECT, '            Marker::Venv | Marker::Conda | Marker::VersionControl | Marker::NodeModules\n', '            Marker::Venv | Marker::Conda | Marker::NodeModules\n'),
    ('settled: 3. what a folder of packages holds is the project\'s', PROJECT, '            Marker::Venv | Marker::Conda | Marker::VersionControl | Marker::NodeModules\n', '            Marker::Venv | Marker::Conda | Marker::VersionControl\n'),
    ('settled: 3. what a hidden folder holds is nobody\'s', PROJECT, '            Marker::Venv | Marker::Conda | Marker::VersionControl | Marker::NodeModules\n', '            Marker::Venv | Marker::Conda | Marker::VersionControl | Marker::NodeModules | Marker::Hidden\n'),
    ('settled: 3. what Python compiled is nobody\'s', PROJECT, '            Marker::Venv | Marker::Conda | Marker::VersionControl | Marker::NodeModules\n', '            Marker::Venv | Marker::Conda | Marker::VersionControl | Marker::NodeModules | Marker::PyCache\n'),
    ("settled: 3. a venv in a folder left out is the project's", PROJECT, 'walk_marked(reading, "", &dir, &root, &not_the_projects(reading));', 'walk_marked(reading, "", &dir, &root, &|_, _| None);'),
    ('settled: 3. a venv beside the way is the project\'s', PROJECT, '                        Some(marker)\n                    });', '                        Some(marker).map(|_| Marker::Hidden)\n                    });'),
    ('settled: 3. a file of a venv beside the way is the project\'s', PROJECT, '                    files: Some(1),\n                    what: Left::Folder(marker),', '                    files: Some(1),\n                    what: Left::Folder(Marker::Hidden),'),
    ('settled: 3. a folder with no Python in it bears its name', PROJECT, 'files.into_iter().filter(is_one).chain(links)', 'files.into_iter().chain(links)'),
    ('settled: 3. a folder over a file does not', PROJECT, "        for part in path.split('/') {", "        for part in path.rsplit('/').take(1) {"),
    ('settled: 3. what `ignore` leaves out is not asked', PROJECT, 'kept.chain(&self.ignored).chain(&self.others)', 'kept.chain(&self.others)'),
    ("settled: 3. where a folder in one left out cannot be read", PROJECT, "            whole &= each_bearer_under(", "            let _ = each_bearer_under("),
    ('settled: 3. where only a stub has the name', MODULES, 'self.resolver.suffixes().chain([".pyi"]).collect()', 'self.resolver.suffixes().collect()'),
    ('settled: 4. one that is a part of what is forbidden', MODULES, "            if name.split('.').any(|part| part == first) {", '            if false {'),
    ('settled: 4. one that what is forbidden holds', MODULES, '                    && !folders.iter().any(|folder| {', '                    && !folders.iter().take(0).any(|folder| {'),
    ('settled: never', IMPORTS, '} else if *missing && self.settles(target.target, first) == Settled::Yes {', '} else if *missing && false {'),
    # The targets.
    ("targets: a glob that names no file passed over", IMPORTS, "                        NamesNothing::Whole(why) => {\n", "                        NamesNothing::Whole(_) if true => {}\n                        NamesNothing::Whole(why) => {\n"),
    ('targets: an expired declaration passed over', IMPORTS, '        (_, false) => None,\n', '        (_, _) => None,\n'),
    ("targets: a glob taken for a module's name", TARGETS, 'texts.iter().find(|name| !is_dotted(name))', 'texts.iter().find(|name| name.is_empty())'),
    ('targets: an argument of stdlib() passed over', TARGETS, '(texts.is_empty() == (def.args == ValueArgs::None)).then_some(texts)', '(def.args == ValueArgs::None || !texts.is_empty()).then_some(texts)'),
    ('targets: a factory the step does not admit taken', TARGETS, 'def.name == name && admitted.contains(&name)', 'def.name == name'),
    ('undecided: a target that may be in an unreadable folder dead', IMPORTS, 'if globs::may_match_unread(glob, modules.project)? {', 'if false {'),
    ("undecided: a declined target passed over", IMPORTS, '        (Found::Declined { reason, by }, false) => {\n            let mut why', '        (Found::Declined { .. }, false) if !name.is_empty() => None,\n        (Found::Declined { reason, by }, false) => {\n            let mut why'),
    ("targets: any name under the standard library's taken for a module", RESOLVE, '(Found::Stdlib, Some((parent, _))) if !provided(name, version) => {', '(Found::Stdlib, Some((parent, _))) if name.is_empty() && !provided(name, version) => {'),
    ('targets: a module Python puts there itself dead', RESOLVE, '(Found::Stdlib, Some((parent, _))) if !provided(name, version) => {', '(Found::Stdlib, Some((parent, _))) if version != PyVersion::Py312 || !name.is_empty() => {'),
    ('targets: what one version alone puts there taken for each', RESOLVE, '("math.integer", &[PyVersion::Py315])', '("math.integer", &PyVersion::ALL)'),
    # What the re-checks of that review found.
    ('roots: a module further down than its first name not a question', ORDERS, '                0 if inside.len() > 1 => folders = inside,\n                0 | 1 =>', '                0 | 1 =>'),
    ('roots: a question asked of one root alone', ORDERS, '                0 | 1 => return None,', '                0..=4 => return None,'),
    ('roots: two questions asked one at a time', ORDERS, '                        add_led(&[*a, *b]);\n                        add_led(&[*b, *a]);\n', ''),
    ("roots: the file's own root tried first alone", ORDERS, '0..=first.len()', '0..=0'),
    ('roots: an order not tried passed over', ORDERS, '            _ => false,\n        };\n        Orders', '            _ => true,\n        };\n        Orders'),
    ("identity: an installed copy answers for the project's own file", MODULES, '            module.rivals = self.bearing(name, written.file, &entries_of(name, found));\n', ''),
    ('identity: a file stands in for what it imports itself', MODULES, 'rival.file != importing && ', 'rival.file != importing.join("none") && '),
    ("identity: what a given root holds stands in for what Python took", MODULES, ' && !rival.names.contains(name)', ''),
    ('identity: a name under a package is one under a root', MODULES, '!bearer.in_a_package || copied(&bearer.root)', 'true || copied(&bearer.root)'),
    ("imports: an installed copy allowed for the project's own file", IMPORTS, '|| !self.allows_each(&module.rivals)', '|| !self.allows_each(&module.rivals[..0])'),
    ('imports: what a package that sets its path holds allowed', IMPORTS, 'Answer::Yes if module.replaced.is_some() ||', 'Answer::Yes if'),
    ('imports: what a package that sets its path holds not forbidden', IMPORTS, 'Answer::No if module.replaced.is_some() || rivals()', 'Answer::No if rivals()'),
    # What a package does with its own path, from the parse (`src/own_path.rs`).
    ('own path: `extend_path` with anything beside it only adds', OWN_PATH, '            && is_name(path, PATH)\n            && is_name(name, "__name__")\n', '            && is_name(name, "__name__")\n'),
    ('own path: `extend_path` by its spelling', OWN_PATH, '&& self.names.is_call_of(call, &["pkgutil.extend_path"])', '&& (is_name(&call.func, "extend_path") || self.names.is_call_of(call, &["pkgutil.extend_path"]))'),
    ('own path: `extend_path` not an addition', OWN_PATH, '            self.extends(assign);', '            let _ = assign;'),
    ('own path: an `extend_path` assigned to another name adds to it', OWN_PATH, '        if is_name(target, PATH)\n            && is_name(path, PATH)', '        if is_name(path, PATH)'),
    ('own path: an `extend_path` given more by name adds to it', OWN_PATH, '            && arguments.keywords.is_empty()\n            && self.names.is_call_of(call, &["pkgutil.extend_path"])', '            && self.names.is_call_of(call, &["pkgutil.extend_path"])'),
    ('own path: a `declare_namespace` given more by name adds to it', OWN_PATH, '            && arguments.keywords.is_empty()\n            && self\n                .names\n                .is_call_of(call, &["pkg_resources.declare_namespace"])', '            && self\n                .names\n                .is_call_of(call, &["pkg_resources.declare_namespace"])'),
    ('own path: `declare_namespace` not an addition', OWN_PATH, '            self.declares(call);', '            let _ = call;'),
    ('own path: a package whose `__init__` is not read is searched as one that is', RESOLVE, 'PathUse::NotRead => Some(Decline::InitNotRead),', 'PathUse::NotRead => None,'),
    ('own path: an `extend_path` given another list than the path adds to it', OWN_PATH, '            && is_name(path, PATH)\n', '            && (is_name(path, PATH) || true)\n'),
    ('own path: a `declare_namespace` of another name adds to it', OWN_PATH, '        if is_own_name\n', '        if (is_own_name || true)\n'),
    ('imports: a computed name is an import of nothing that is told', FACTS, '    let name = text_of(given(0)?)?;', '    let name = text_of(given(0)?).or(Some("gone.computed".to_owned()))?;'),
    ('imports: a name written out with more beside it is read as not written', FACTS, 'let written = !spread && known && args.len() <= parameters.len();', 'let written = false;'),
    ('imports: a name beside a `*` of arguments is the import it writes', FACTS, 'let written = !spread && known && args.len() <= parameters.len();', 'let written = true;'),
    ('imports: a level that is computed is read as none', FACTS, '        if !given(4).is_none_or(is_zero) {\n            return Some(ByName::Unwritten);\n        }\n', ''),
    ('imports: a relative name is read from no package', FACTS, 'Some(base) => ByName::Module(format!("{base}.{rest}")),', 'Some(_) => ByName::Module(rest.to_owned()),'),
    ('imports: `import_module` is read as `__import__` is', IMPORTS, '"importlib.import_module" => call.as_import_module.as_ref()?,', '"importlib.import_module" => call.as_import.as_ref()?,'),
    ('imports: a name written out whose rest is not written is passed over', IMPORTS, 'ByName::Unwritten => vec![made(written, None)],', 'ByName::Unwritten => Vec::new(),'),
    ('imports: a `fromlist` of names is not read', FACTS, 'Some(Some(names)) => ByName::From(name, names),', 'Some(Some(_)) => ByName::Module(name),'),
    ('imports: a `fromlist` that is no list of names is read as none', FACTS, '            Some(None) => ByName::Unwritten,', '            Some(None) => ByName::Module(name),'),
    ('imports: a `fromlist` that is `None` is not written', FACTS, '        Expr::NoneLiteral(_) => return Some(Vec::new()),\n', ''),
    ('imports: a `*` in a `fromlist` is a name', FACTS, "            .filter(|name| !name.contains('.'))", '            .or(Some("star".to_owned()))'),
    ('imports: a name of a `fromlist` is taken as the module alone', IMPORTS, '                        kind: ImportKind::From,\n                        name: Some(name.clone()),\n', ''),
    ('cycles: a name written out whose rest is not written leads nowhere', CYCLES, '                    link.any = true;\n                    link.why = Some((link.line, self.unwritten(', '                    link.why = Some((link.line, self.unwritten('),
    ('own path: what does not parse only reads it', OWN_PATH, '        return PathUse::NotRead;', '        return PathUse::Reads;'),
    ('roots: what an answer turns on forgotten when it is told again', RESOLVE, '        self.turned_on.borrow_mut().extend(asked);\n        found\n', '        drop(asked);\n        found\n'),
    ("binds: a tuple's name is none", BODY, '    for target in targets {', '    for target in targets.into_iter().filter(|target| target.is_name_expr()) {'),
    ("binds: a function's own name taken away is the module's", BODY, '        self.global.contains(name)\n    }', '        true || self.global.contains(name)\n    }'),
    ("binds: a function's `global` not read", BODY, '        self.global.contains(name)\n    }', '        false && self.global.contains(name)\n    }'),
    ('binds: `from . import x` is another binding of x', BINDINGS, '                    && format!("{module}.{}", alias.name) != itself\n', ''),
    ('binds: `import m.x as x` is another binding of x', BINDINGS, 'asname == name && alias.name != itself', 'asname == name'),
    ('imports: a name of a package that spans others is none of theirs', IMPORTS, '            (Thing::Perhaps { spans: true, .. }, Asks::Owner(_)) => Answer::Unknown,\n', ''),
    ('imports: a name of a package that spans others allowed as its own', IMPORTS, '                (Asks::Owner(_), _) if *spans => Answer::Unknown,\n', ''),
    ('imports: a name an installed package may bind is no file of the project', IMPORTS, '                    .any(|rival| names_rival(asks, rival) == Answer::Yes) =>', '                    .any(|_| false) =>'),
    ('identity: a source beside its build is another file', MODULES, 'if let Some(source) = self.resolver.source_beside(&real) {', 'if let Some(source) = self.resolver.source_beside(&real).filter(|_| false) {'),
    ('binds: a build not read by the source beside it', MODULES, 'let path = source.as_deref().unwrap_or(path);\n        // What', 'let path = source.as_deref().filter(|_| false).unwrap_or(path);\n        // What'),
    ('imports: a name a plain module does not bind passed over', MODULES, '                vec![Other::either(self.lacks(found, name, written.order))]', '                Vec::new()'),
    # What Python ran before it found nothing (`import tools.db`, where another root's `tools` is a plain module).
    ('orders: a module that is no package does not run before it', MODULES, 'matches!(found, Found::File { package, .. } if package || missing)', 'matches!(found, Found::File { package, .. } if package && (missing || true))'),
    # The words of the trial.
    ('words: a finder is asked for a module of a module', MODULES, 'if declined && !is_plain {', 'if declined {'),
    ('settled: 2. a name of a module where a finder may serve one', MODULES, '            missing: !declined,', '            missing: true,'),
    ('words: what is found beside the project is nowhere', MODULES, '            is.push(self.shown(path));', '            let _ = path;'),
    ('words: each name of a long target', IMPORTS, 'filter(|_| each.len() > FEW)', 'filter(|_| false)'),
    ('words: one name of a short target', IMPORTS, 'filter(|_| each.len() > FEW)', 'filter(|_| each.len() >= FEW)'),
    ('words: the first name of a long target, whichever it is', IMPORTS, 'one.is_ok_and(|one| self.forbids(&one, thing) == Answer::Yes)', 'one.is_ok()'),
    ('words: a name uses itself', JUDGE, 'let message = if written == what {', 'let message = if false {'),
    ('words: what a raising order ran is no module', IMPORTS, '    let (Thing::Unplaced { names, .. }, Some(Thing::Module(ran))) = (thing, named.runs().last())', '    let (Thing::Unplaced { names, .. }, Some(Thing::Module(ran))) = (thing, named.runs().last().filter(|_| false))'),
    ('words: what it lacks is not said', IMPORTS, 'return lying(modules, module) + &what;', 'let _ = what;\n        return lying(modules, module);'),
    ('words: a package that lacks a module is no package', IMPORTS, 'Some(lacked) if ran.package => {', 'Some(lacked) if ran.package && false => {'),
    ('words: what may give a name lacks it', IMPORTS, 'Thing::Perhaps { name, .. } => format!(" (which may give `{}`)", last(name)),', 'Thing::Perhaps { name, .. } => format!(" (which binds no `{}`)", last(name)),'),
    ('imports: a module Python puts under another not named', MODULES, '            (Some(name), _) if !self.provided(module, name).is_empty() => {', '            (Some(name), _) if false && !self.provided(module, name).is_empty() => {'),
    ('resolve: only the package right over a module asked of its path', RESOLVE, '            name.rsplit_once(\'.\').map(|(parent, _)| parent)\n        });\n        let assigns', '            name.rsplit_once(\'.\').map(|(parent, _)| parent).filter(|_| false)\n        });\n        let assigns'),
    ('identity: a folder of a package that adds to its path is found first', MODULES, 'let sets = folder && self.resolver.path_use(&path) == PathUse::Adds;', 'let sets = false && folder && self.resolver.path_use(&path) == PathUse::Adds;'),
    ("imports: a name of Python's own package that names its path anyone's", MODULES, 'spans: sets && owner != Some(ModuleOrigin::Stdlib),', 'spans: sets,'),
    # And what their second look found.
    ('identity: what lies beside a file in a folder that is a package is not its own', MODULES, '!bearer.in_a_package || copied(&bearer.root)', '!bearer.in_a_package'),
    ('roots: a name missing under one order is the one not known under another', MODULES, 'format!("{} {why}", names.join(" "))', 'names.join(" ")'),
    ('own path: a module that is no package has one', MODULES, 'let sets = package && self.resolver.path_use(path) != PathUse::Reads;', 'let sets = self.resolver.path_use(path) != PathUse::Reads;'),
    ('binds: what may not run settles a name', MODULES, 'if binds.bound() == Binds::Yes\n                && always_binds(self.body_at(path).as_deref(), module, name)\n            {', 'if binds.bound() == Binds::Yes\n            {'),
    ("identity: a package of a name the project bears is taken for its copy", MODULES, "entries.iter().any(|entry| reading.is_file(&entry.join(at)))", "entries.iter().any(|entry| reading.is_file(&entry.join(at)) || true)"),
    ('identity: what lies outside the package of that name makes it a copy', MODULES, 'at.filter(|at| at.starts_with(&first))', 'at.filter(|at| at.starts_with(&first) || true)'),
    ('binds: a name deleted again stays bound', BODY, '            Kind::Delete(names) => has(names),', '            Kind::Delete(_) => false,'),
    ('binds: a name an `except` takes away stays bound', BODY, '        self.name.as_deref() == Some(name) || takes_away(&self.body, name)', '        takes_away(&self.body, name)'),
    ("binds: a name a function's `except` takes away of the module stays bound", BODY, '        if let Some(name) = name.filter(|name| self.is_the_modules(name)) {', '        if let Some(name) = name.filter(|_| false) {'),
    ('binds: a name a function deletes of the module stays bound', BODY, '                .filter(|name| self.is_the_modules(name))\n                .map(str::to_owned)', '                .filter(|_| false)\n                .map(str::to_owned)'),
    ('binds: any `del` takes every name away', BODY, '            Kind::Delete(names) => has(names),', '            Kind::Delete(_) => true,'),
    ('roots: a file no order loads asked of its own root alone', MODULES, 'let any = self.resolver.orders_over(None, &asked);', 'let any = self.resolver.orders_over(own, &asked);'),
    ('imports: a name a plain module may bind is no file of the project', MODULES, 'Vec::from_iter(rivalled.then(|| Other::either(perhaps)))', 'Vec::from_iter((rivalled && false).then(|| Other::either(perhaps)))'),
    ('imports: a name an installed package may bind allowed as its own', IMPORTS, 'if named == Answer::Yes && !self.allows_each(rivals) {', 'if false && !self.allows_each(rivals) {'),
    ('targets: a folder with no Python is a module', MODULES, '        if !self.is_empty(&found) {\n            return found;', '        if true {\n            return found;'),
    ('targets: a folder with no Python dead where a package over it sets its path', MODULES, '.unwrap_or_else(|| self.resolver.absent(name))', '.unwrap_or(Found::NotFound)'),
    ('targets: a folder with no Python under one root hides the module under another', MODULES, '            .find(|found| !self.is_empty(found))', '            .find(|_| false)'),
    ("roots: a submodule's own question not asked", RESOLVE, '                    self.ask(&full);\n', ''),
    ('project: what Python compiled and left is Python', PROJECT, 'inside.extend((name != "__pycache__").then_some(at));', 'inside.push(at);'),
    ('binds: what is compiled read as source', MODULES, '        // What is compiled is never read as source.\n        let is_source = path.extension().is_some_and(|suffix| suffix == "py");\n        let read = if is_source {', '        // What is compiled is never read as source.\n        let is_source = path.extension().is_some_and(|suffix| suffix == "py");\n        let read = if is_source || true {'),
    ('binds: an `__all__` bound by what is not read is none', BINDINGS, '    bound && facts.all.is_empty()', '    false && bound && facts.all.is_empty()'),
    ('targets: a package no folder sent holds taken to hold no module', RESOLVE, 'if self.found_in_any(parent).is_empty() {', 'if false {'),
    ("targets: a name one root's package holds dead in another's", RESOLVE, '        if let Some(found) = self.found_in_any(name).into_iter().next() {', '        if let Some(found) = Some(self.find(name)).filter(|found| !matches!(found, Found::NotFound | Found::Stdlib)) {'),
    # Task 38: what an import depends on, and the cycles.
    ("facts: an import in a `try` may be lazy", FACTS, "!self.scopes.is_empty() || self.tries > 0", "!self.scopes.is_empty()"),
    ("facts: an import in a function or a class may be lazy", FACTS, "!self.scopes.is_empty() || self.tries > 0", "self.tries > 0"),
    ("facts: a `*` import may be lazy", FACTS, 'eager: self.is_eager() || alias.name.id == "*",', "eager: self.is_eager(),"),
    ("facts: a call's first text where it is given more", FACTS, "([text], []) => text_of(text),", "([text, ..], _) => text_of(text),"),
    # What a call is given (plan 1069).
    ("arguments: one given by its place is a `*`'s", ARGUMENTS, "(How::Positional, value.range()),", "(How::VarPositional, value.range()),"),
    ("arguments: a keyword's name is not read", ARGUMENTS, "name.map_or(How::VarKeyword, How::Keyword);", "name.map_or(How::VarKeyword, |_| How::Positional);"),
    ("arguments: a `**` is given by its place", ARGUMENTS, "name.map_or(How::VarKeyword, How::Keyword);", "name.map_or(How::Positional, How::Keyword);"),
    ("arguments: a `*` is one argument by its place", ARGUMENTS, "            ArgOrKeyword::Arg(Expr::Starred(rest)) => (How::VarPositional, rest.value.range()),\n", ""),
    ("arguments: the value of a `*` holds its star", ARGUMENTS, "(How::VarPositional, rest.value.range())", "(How::VarPositional, rest.range())"),
    ("arguments: a generator given alone is where the parser places it", ARGUMENTS, "if !alone.parenthesized => {", "if !alone.parenthesized && false => {"),
    ("arguments: a generator in brackets of its own is all that the call is given", ARGUMENTS, "if !alone.parenthesized => {", "if alone.range.len() > ruff_text_size::TextSize::new(0) => {"),
    ("arguments: the keywords stand after what is given by its place", ARGUMENTS, "    let given = call.arguments.iter_source_order();\n", "    let given = &call.arguments;\n    let given = given.args.iter().map(ArgOrKeyword::Arg).chain(given.keywords.iter().map(ArgOrKeyword::Keyword));\n"),
    ("arguments: of another text an argument has no value, and is given", ARGUMENTS, "value.end().to_usize())?;", "value.end().to_usize()).unwrap_or_default();"),
    ("arguments: a decorator that is a name alone is given what the call before it is", FACTS, "            given: Box::default(),", "            given: self.facts.calls.last().map(|call| call.given.clone()).unwrap_or_default(),"),
    ("facts: a set lists no lazy module", FACTS, "Expr::Set(set) if list == LAZY_MODULES", "Expr::Set(set) if false && list == LAZY_MODULES"),
    ("facts: a set lists an `__all__`", FACTS, "Expr::Set(set) if list == LAZY_MODULES", "Expr::Set(set)"),
    ("facts: a list by another name taken for `pytest_plugins`", FACTS, 'PYTEST_PLUGINS: &str = "pytest_plugins"', 'PYTEST_PLUGINS: &str = "pytest_plugin"'),
    ("facts: a text of `pytest_plugins` is one name", FACTS, "text.value.to_str().split(',')", "text.value.to_str().split(';')"),
    ("facts: a text lists an `__all__`", FACTS, "Expr::StringLiteral(text) if list == PYTEST_PLUGINS", "Expr::StringLiteral(text) if list != LAZY_MODULES"),
    ('imports: a literal name is not read', FACTS, '    let name = text_of(given(0)?)?;', '    let name = text_of(given(0)?).filter(|_| false)?;'),
    ('imports: a text that is no name imports it', FACTS, 'return crate::resolve::is_dotted(&name).then(|| of(written, name));', 'return Some(of(written, name));'),
    ('imports: what may be `import_module` is taken for it', IMPORTS, 'let Names::Yes(function) = meant.is_one_of(as_imports) else {\n            return None;\n        };', 'let (Names::Yes(function) | Names::Open(function)) = meant.is_one_of(as_imports) else {\n            return None;\n        };'),
    ("cycles: an import needs the package its module is taken from", MODULES, "_ if self.takes(&[Takes::Submodule, Takes::Served]) => Depends::No,", "_ if false => Depends::No,"),
    ("cycles: a package that serves its names gives its own", MODULES, "_ if self.takes(&[Takes::Submodule, Takes::Served]) => Depends::No,", "_ if self.takes(&[Takes::Submodule]) => Depends::No,"),
    ("cycles: a module whose name its package binds is needed", MODULES, "(Thing::Module(_), Takes::Bound) => Depends::No,", "(Thing::Module(_), Takes::Bound) => Depends::Yes,"),
    ("cycles: a name a package may bind is its module", MODULES, "                Binds::Yes | Binds::Unknown => Takes::Either,", "                Binds::Yes | Binds::Unknown => Takes::Submodule,"),
    ('cycles: what a package binds wins inside its module of the name', MODULES, '                    if always_binds(self.body_at(path).as_deref(), module, name)\n                        && !is_inside(&full) =>', '                    if always_binds(self.body_at(path).as_deref(), module, name) =>'),
    ("cycles: an extension beside its source loads another module", ORDERS, "normal(path) == normal(file)\n                || self", "normal(path) == normal(file)\n                || false && self"),
    ("cycles: a file of the interpreter's path alone has no package", MODULES, "if import.level == 0 || self.resolver.module_of(file).is_some() {", "if true || self.resolver.module_of(file).is_some() {"),
    ("cycles: deferred imports counted", CYCLES, "if self.ignoring_deferred && later {", "if false && self.ignoring_deferred && later {"),
    ("cycles: deferred imports never counted", CYCLES, "if self.ignoring_deferred && later {", "if later {"),
    ("cycles: a lambda's import runs as its module loads", CYCLES, "return is_in_a_function(&facts.scopes, scope);", "return false;"),
    ("cycles: what pytest imports is not deferred", CYCLES, "if importing.by_pytest {", "if false && importing.by_pytest {"),
    ("cycles: an import in a function is not deferred", CYCLES, "if import.context.function || import.lazy {", "if import.lazy {"),
    ("cycles: an import written lazy is not deferred", CYCLES, "if import.context.function || import.lazy {", "if import.context.function {"),
    ("cycles: `__lazy_modules__` is read before 3.15", CYCLES, "if import.eager || self.modules.version < PyVersion::Py315 {", "if import.eager {"),
    ("cycles: a listed module is lazy in a `try` too", CYCLES, "if import.eager || self.modules.version < PyVersion::Py315 {", "if self.modules.version < PyVersion::Py315 {"),
    ("cycles: a list below the import counts", CYCLES, ".take_while(|change| change.line < line)", ""),
    ('cycles: a later list adds to the first', CYCLES, '            AllOp::Assign => listed = Some(names.collect()),\n', '            AllOp::Assign => listed.get_or_insert_with(BTreeSet::new).extend(names),\n'),
    ("cycles: the rest of a list is lost", CYCLES, "listed.get_or_insert_with(BTreeSet::new).extend(names);", "listed = Some(names.collect());"),
    ("cycles: a file outside the walk is not read", CYCLES, "        if let Some(facts) = self.modules.facts_at(&absolute) {", "        if let Some(facts) = self.modules.facts_at(&absolute).filter(|_| false) {"),
    ("cycles: a compiled module named by itself", CYCLES, "let place = &source.map_or_else(|| place.clone(), |file| self.modules.place(&file, false));", "let place = &place.clone();"),
    ("cycles: an extension and its source are two", CYCLES, "let file = source.clone().unwrap_or_else(|| place.file.clone());", "let file = place.file.clone();"),
    ("cycles: a file with no facts imports nothing", CYCLES, "            if file.unread.is_some() {\n                perhaps", "            if false {\n                perhaps"),
    ("cycles: a module that is not there is nothing", CYCLES, "Thing::Unplaced { names, .. } => self.missing(names, importing),", "Thing::Unplaced { names, .. } => (self.missing(names, importing).0, false),"),
    ("cycles: an import past the top is nothing", CYCLES, "            return (Vec::new(), true);\n        };\n        // Under", "            return (Vec::new(), false);\n        };\n        // Under"),
    ("cycles: a package that is not installed may be any module", CYCLES, "                return (places, lacks.any(Module::may_be_the_projects));", "                return (places, lacks.next().is_some());"),
    ("cycles: a root that is not given is not looked for", CYCLES, 'let mut places: Vec<Arc<Place>> = names.iter().flat_map(borne).collect();', 'let mut places: Vec<Arc<Place>> = names.iter().take(0).flat_map(borne).collect();'),
    ("cycles: what the walk leaves out is not looked for", CYCLES, "places.extend(names.iter().flat_map(|name| modules.unread_bearing(name)));", "places.extend(names.iter().take(0).flat_map(|name| modules.unread_bearing(name)));"),
    ("cycles: a package under such a root lacks nothing", CYCLES, "            if over != name && !borne(&over.to_owned()).is_empty() {\n                return (places, true);", "            if over != name && !borne(&over.to_owned()).is_empty() {\n                return (places, false);"),
    ("cycles: a folder a build renames is not looked for", CYCLES, ".flat_map(|(_, inside)| modules.renamed(inside, importing)),", ".flat_map(|(_, inside)| modules.renamed(inside, importing).into_iter().take(0)),"),
    ("cycles: a folder called by its name is taken for a renamed one", MODULES, "holds && !names.any(|name| called.contains(name.as_str()))", "let _ = names.next();\n            holds"),
    ("cycles: a folder of relative imports is taken for a renamed one", MODULES, "                && !anchors.contains(&normal(&folder));", "                && (true || !anchors.contains(&normal(&folder)));"),
    ("cycles: what an installed copy stands for is not known of", CYCLES, "                let mut places = module.rivals.clone();", "                let mut places: Vec<Rc<Place>> = Vec::new();"),
    ("cycles: a module a `*` takes is taken for certain, whatever the package binds by its name", CYCLES, "let bound_instead = named.star_takes_either(dependency.thing).is_some();", "let bound_instead = false;"),
    ("cycles: of orders that read an import otherwise, one's reason is said", CYCLES, "reasons.insert(why);", "reasons.extend(why.map(Some));"),
    ("cycles: an installed copy is the source for certain", CYCLES, "        Thing::Module(module) => !module.rivals.is_empty(),", "        Thing::Module(_) => false,"),
    ("cycles: another folder of a package's path is not looked in", CYCLES, "places.extend(inside.iter().flat_map(|name| self.modules.bearers_of(name)));", "let _ = inside;"),
    ("cycles: a module only a package's path finds is none", CYCLES, "(rivals.iter().chain(elsewhere).cloned().collect(), false),", "(rivals.iter().chain(elsewhere.iter().take(0)).cloned().collect(), false),"),
    ("cycles: what lies behind a link imports nothing", CYCLES, "        let any = any || places.iter().any(hidden);", ""),
    ("cycles: a folder that holds no code is no way", CYCLES, "                ways.push(files);\n            } else if", "                ways.extend((!files.is_empty()).then_some(files));\n            } else if"),
    ("cycles: one way back is enough", CYCLES, "link.ways.iter().all(|way| way.iter().any(|to| back(&to)))", "link.ways.iter().any(|way| way.iter().any(|to| back(&to)))"),
    ("cycles: an import that may lead back passes", CYCLES, "                None => open |= self.may_lead_back(node, link),", "                None => {}"),
    ("cycles: only the module's own imports leave it open", CYCLES, "                if !met[*to] && self.cluster[*to] == self.cluster[node] {", "                if false && !met[*to] && self.cluster[*to] == self.cluster[node] {"),
    ("cycles: a link on a cycle of its own leaves nothing open", CYCLES, "            if causes.is_empty() {", "            if false {"),
    ("cycles: a certain cycle is said to be open too", CYCLES, "        if !decided && !open.is_empty() {", "        if false {"),
    ("cycles: a module that is no package may hold a module", MODULES, "(Thing::Unplaced { .. }, _) if plain => Depends::No,", "(Thing::Unplaced { .. }, _) if false => Depends::No,"),
    ("cycles: a folder that cannot be read holds nothing", CYCLES, "(places, !modules.project.unreadable.is_empty())", "(places, false)"),
    ("cycles: a module importing itself is on a cycle", CYCLES, "        let back = |to: &&usize| **to != node && far[**to] != UNSEEN;", "        let back = |to: &&usize| far[**to] != UNSEEN;"),
    ("cycles: the longest way is named", CYCLES, ".min_by_key(|to| (far[*to], &self.nodes[*to].path))", ".max_by_key(|to| (far[*to] != UNSEEN, far[*to]))"),
    ("cycles: a file that is no module may be imported", CYCLES, "            importable: !place.names.is_empty(),", "            importable: true,"),
    ("cycles: running out of orders passes", CYCLES, "        if !every {", "        if false {"),
    # Task 39: what an assignment gives a name, what a call or a read names, and a name that names nothing.
    ('roots: a reason under one order is said of all', IMPORTS, 'Some(Answered { cause: false, .. })', 'Some(Answered { .. })'),
    ('cycles: a reason under one order is said of all', CYCLES, 'if reasons.len() > 1 {', 'if reasons.len() > 1 && reasons.contains(&None) {'),
    ('roots: a file that a package may have moved away from is said to be the one', IMPORTS, 'lying(modules, module) + &elsewhere', 'lying(modules, module)'),
    ('cycles: one reason under every order is not said', CYCLES, 'if reasons.len() > 1 {', 'if !reasons.is_empty() {'),
    ("targets: a folder with no Python looked for under one order of the roots", MODULES, "let mut orders = self.resolver.orders_deciding(name).into_iter();", "let mut orders = [Order::default()].into_iter();"),
    # Bug 0747: what a package over several folders is shown as.
    ("dead names: what a function binds not seen", DEFINED, "is_symbol(&facts, first) || is_set_elsewhere(&facts, first)", "is_symbol(&facts, first)"),
    ("dead names: what the module binds not seen", DEFINED, "is_symbol(&facts, first) || is_set_elsewhere(&facts, first)", "is_set_elsewhere(&facts, first)"),
    ("imported: what a `global` function imports is its own", SCOPES, "            .chain(&walk.global_imports)\n", ""),
    ('aliases: the name a `:=` in a value gives', SCOPES, '        Expr::Named(named) => given(&named.value),\n', ''),
    ('aliases: a pair not taken apart', SCOPES, 'let paired = targets.len() == values.len() && !starred;', 'let paired = false;'),
    ('aliases: a starred value paired', SCOPES, 'let paired = targets.len() == values.len() && !starred;', 'let paired = targets.len() == values.len();'),
    ("aliases: a `:=` in a comprehension is the comprehension's", SCOPES, 'let around = around.filter(|_| self.current.comprehension());', 'let around = around.filter(|_| false);'),
    ('aliases: what a `global` function assigns is its own', SCOPES, '        let held = if declared.declared_global && !module_level {\n            &mut self.global_assigned', '        let held = if false {\n            &mut self.global_assigned'),
    ('aliases: what a `nonlocal` function assigns is its own', SCOPES, '            .then(|| self.nonlocal_binder(&name))', '            .then(|| None::<&mut Node>)'),
    ("aliases: a `for`'s target not said", SCOPES, '                self.assign(&each.target, None);\n', ''),
    ("aliases: a `with`'s target not said", SCOPES, '                        .for_each(|target| self.assign(target, None));', '                        .for_each(|_| ());'),
    ('aliases: an annotated assignment gives nothing', SCOPES, '                if assign.value.is_some() {\n', '                if false {\n'),
    ('aliases: a bare annotation gives what no name says', SCOPES, '                if assign.value.is_some() {\n', '                if true {\n'),
    ("aliases: what functions give the module's name not read by it", NAMES, 'let by_functions = (index == 0)', 'let by_functions = (index == usize::MAX)'),
    ('calls: what is in a name is called by it', JUDGE, '("notCall", PyArgs::Names(names)) => Some((names, Asks::It)),', '("notCall", PyArgs::Names(names)) => Some((names, Asks::WhatItHolds)),'),
    ('reads: only the whole name is read', JUDGE, '("notRead", PyArgs::Names(names)) => Some((names, Asks::WhatItHolds)),', '("notRead", PyArgs::Names(names)) => Some((names, Asks::It)),'),
    ("calls: a name that is not known passes", JUDGE, "            Names::Open(why) => judged.causes.push(cause(\n                (file.named(), line_of(line)),", "            Names::Open(_) if true => {}\n            Names::Open(why) => judged.causes.push(cause(\n                (file.named(), line_of(line)),"),
    ("calls: a local of the module read as written", JUDGE, "Meant::of(read, &file.absolute, OfItsOwn::ByItsModule, modules)", "Meant::of(read, &file.absolute, OfItsOwn::AsWritten, modules)"),
    ("runs: a name that one run has is nothing where another has it not", IMPORTS, "    if said.iter().any(passes) && !said.iter().flatten().any(expired) {", "    if false {"),
    ("runs: a name declared missing passed over where one run has it", IMPORTS, "    if said.iter().any(passes) && !said.iter().flatten().any(expired) {", "    if said.iter().any(passes) {"),
    ("runs: a run that finds less of a name says why too", IMPORTS, "fault.filter(|fault| Some(weight(fault)) == most) else {", "fault else {"),
    ("runs: a name of no run said by each", IMPORTS, "            if !told.is_empty() {\n                continue;\n            }\n", ""),
    ("runs: what two runs say in the same words said twice", IMPORTS, "        if !told.contains(&fault) {\n            told.push(fault);\n        }\n    }\n    if let", "        told.push(fault);\n    }\n    if let"),
    ("runs: what to do is one run's alone", IMPORTS, "(&mut told[..], &fixes[..])", "(&mut told[..], &fixes[..1.min(fixes.len())])"),
    ("runs: what to do is said again by each run", IMPORTS, "if fixes.iter().all(|(_, had)| had != fix) {", "if true {"),
    ("runs: a name asked of a run whose files the rule does not select", JUDGE, "in_use.filter(|(at, _)| reached.iter().any(|&file| owners.run(*at).judges(file)));", "in_use.filter(|(at, _)| reached.iter().any(|&file| owners.run(*at).judges(file)) || true);"),
    ("runs: a run whose files hold nothing the rule is of not asked of a name", JUDGE, "let in_use = self.in_use(project, runs, owners)?;", "let in_use = runs.iter().zip(&picked).filter(|(_, picked)| !picked.selected.is_empty()).map(|(run, _)| run).collect::<Vec<_>>();"),
    ("runs: a name of a rule that selects no file asked of no run", JUDGE, "        if in_use.is_empty() {\n            in_use.extend(runs);", "        if false {\n            in_use.extend(runs);"),
    ("runs: a name that another run has said to be nobody's", DEFINED, "    if !other.is_empty() {", "    if false {"),
    ("runs: a run that cannot say weighed as one that finds nothing", IMPORTS, "Fault::Expired(_) | Fault::Open(_) => usize::MAX,", "Fault::Expired(_) | Fault::Open(_) => 0,"),
    ("runs: a method of objects weighed as no name at all", DEFINED, "            found: name.len(),", "            found: 0,"),
    ("runs: how much of a name is there not weighed", DEFINED, "longest(name, modules).map_or(0, |(module, _)| module.len())", "longest(name, modules).map_or(0, |_| 0)"),
    ("dead names: none said", JUDGE, "|run| defined::fault(wanted, run, &self.words))", "|run| defined::fault(wanted, run, &self.words).filter(|_| false))"),
    ('dead names: a read may name no module', JUDGE, 'called: step.name != "notRead",', 'called: true,'),
    ('dead names: a call may name a module', JUDGE, 'called: step.name != "notRead",', 'called: false,'),
    ('dead names: no decorator is a name as written', JUDGE, 'as_written: step.name == "haveDecorator",', 'as_written: false,'),
    ('dead names: every name may be one as written', JUDGE, 'as_written: step.name == "haveDecorator",', 'as_written: true,'),
    ('dead names: what is declared missing is said', JUDGE, 'missing: self.missing().any(|missing| missing == name),', 'missing: false,'),
    ('dead names: what may be there passes', DEFINED, '        (Is::Unknown(why), false) => Some(', '        (Is::Unknown(why), false) if why.is_empty() => Some('),
    ("dead names: no declaration expires", DEFINED, '        (Is::There(what, None) | Is::OfAnObject(what), true) => {', '        (Is::There(_, None), true) => None,\n        (Is::OfAnObject(what), true) => {'),
    ('dead names: a module the project imports taken for a name', DEFINED, 'let imported = wanted.called && modules.imports_module(name);', 'let imported = false;'),
    ('dead names: a module the project imports from a package that lacks it taken for a name', DEFINED, '_ if imported && module != name =>', '_ if false =>'),
    ("dead names: a module of another platform's taken for a name", DEFINED, '.filter(|_| of_python && !itself)', '.filter(|_| of_python)'),
    ('dead names: no builtin is there', DEFINED, '    if known.contains(&first) && !of_a_module {', '    if false {'),
    ('dead names: a module named as a builtin has any name', DEFINED, '    if known.contains(&first) && !of_a_module {', '    if known.contains(&first) {'),
    ('dead names: what is under a module Python cannot import is there', DEFINED, '    let module_or_over = over.unwrap_or(module);', '    let module_or_over = over.filter(|_| false).unwrap_or(module);'),
    ('dead names: a name no module holds passes', DEFINED, "        None if name.contains('.') => {", "        None if name.contains('.') && false => {"),
    ('dead names: a name that is no builtin passes', DEFINED, 'let why = format!("`{name}` is no builtin, and no module is named so");', 'if !name.is_empty() {\n                return Is::Unsaid(name.to_owned());\n            }\n            let why = format!("`{name}` is no builtin, and no module is named so");'),
    ("dead names: what its module does not bind passes", DEFINED, '        Some(false) => {\n            let fix = advised(', '        Some(false) if !first.is_empty() => Is::Unsaid(module.to_owned()),\n        Some(false) => {\n            let fix = advised('),
    ('dead names: `__name__` is dead', DEFINED, '    if OF_EVERY_MODULE.contains(&first) {', '    if false {'),
    ('dead names: what Python says of its modules not asked', DEFINED, '    if is_of_python(module, found, modules)\n', '    if false\n'),
    ('dead names: a module Python cannot import is there', DEFINED, '        Some(None) => {\n            let why', '        Some(None) if said.is_empty() => {\n            let why'),
    ('dead names: a module the environment does not say passes', DEFINED, '        None if of_python && !first.is_empty() => {', '        None if false => {'),
    ("dead names: modules that take all of each other say nothing", DEFINED, "        // Modules that take all of each other: this one is asked of already.\n        return Held::Said(Some(false));", "        return Held::Said(None);"),
    ("dead names: a module of the project's is Python's by its name", DEFINED, '    of_python && names.contains(&first_name(module))', '    (of_python || true) && names.contains(&first_name(module))'),
    ('imports: a `*` import of a file left out hands on nothing', IMPORTS, '        if !all_read && read.resolved.declined == Some("star-import") {', '        if false {'),
    ('imports: a root outside the project hands on nothing', MODULES, '                && self.resolver.roots_lie_in(&self.real_root);', '                ;'),
    ('imports: a file left out hands on nothing', IMPORTS, '|| !all_read && modules.is_from_the_project(file, import)', ''),
    ('imports: a read that another is given is not looked at', IMPORTS, '        queue.extend(given.filter_map(|at| facts.references.get(*at)));', '        queue.extend(given.filter_map(|at| facts.references.get(*at)).take(0));'),
    ('imports: one that a name of the module is given is handed on', IMPORTS, 'if given.contains(&at) || !may_be_one(', 'if !may_be_one('),
    ('cycles: a package that runs on the way is no link', MODULES, '        loads.extend(self.runs.iter().map(|package| Dependency {', '        loads.extend(self.runs.iter().take(0).map(|package| Dependency {'),
    ("cycles: a package that runs and may be another's is the project's", CYCLES, '        Thing::Module(module) => !module.rivals.is_empty(),', '        Thing::Module(_) => false,'),
    ("cycles: what is installed in a folder left out is the project's", PROJECT, '                &self.root_path.to_string_lossy(),\n                &not_the_projects(reading),', '                &self.root_path.to_string_lossy(),\n                &|_, _| None,'),
    ('cycles: a file left out read by the file it is', CYCLES, '        if let Some(facts) = self.modules.facts_at(&absolute) {', '        if let Some(facts) = self.modules.facts_at(&place.file) {'),
    ('cycles: a package over the importing module runs again', MODULES, 'let over = prefixes(module).filter(|package| !is_over(package));', 'let over = prefixes(module).filter(|package| !is_over(package) || true);'),
    ('cycles: a module by the path alone has no package over it', MODULES, '        let own = own.or_else(|| self.only_name(written.file));\n', ''),
    ('cycles: what is imported for type checking closes one', CYCLES, '            if import.is_some_and(|import| import.context.type_checking) {', '            if import.is_some_and(|import| import.context.type_checking && import.line == 0) {'),
    ('cycles: what a comprehension imports is deferred', CYCLES, '            return is_in_a_function(&facts.scopes, scope);', '            return scope != "top" || is_in_a_function(&facts.scopes, scope);'),
    ('cycles: what a `*` import may take it takes', CYCLES, '        Thing::May { .. } => true,', '        Thing::May { .. } => false,'),
    ('facts: a bare decorator calls nothing', FACTS, '        self.facts.calls.push(call);\n    }\n\n    /// `expr`, a dotted name', '        let _ = call;\n    }\n\n    /// `expr`, a dotted name'),
    ("dead names: a folder may bind", DEFINED, "    if matches!(found, Found::Namespace { .. }) {\n        return Held::Said(Some(false));", "    if matches!(found, Found::Namespace { .. }) {\n        return Held::Said(None);"),
    ("dead names: what is frozen not read from its source", DEFINED, "        _ => modules.resolver.source_of(module),", "        _ => None,"),
    ('dead names: a `__getattr__` gives nothing', DEFINED, '        known: !is_symbol(&facts, "__getattr__"),', '        known: true,'),
    ("dead names: a `*` import gives nothing", DEFINED, "            Some(Some(true)) if !first.starts_with('_') => Next::Done(Some(true)),", "            Some(Some(true)) if false => Next::Done(Some(true)),"),
    ("dead names: a `*` import gives a private name", DEFINED, "            Some(Some(true)) if !first.starts_with('_') => Next::Done(Some(true)),", "            Some(Some(true)) => Next::Done(Some(true)),"),
    ("dead names: a `*` import that is not read gives nothing", DEFINED, "                top.known &= child.is_some();\n", ""),
    ("dead names: a package's module is dead", DEFINED, "                Next::Done(if loaded {\n                    Some(true)", "                Next::Done(if loaded {\n                    Some(false)"),
    ('dead names: a name as written is dead', DEFINED, '    if wanted.as_written && is_bound_somewhere(&first, modules) {', '    if wanted.as_written && false {'),
    ('dead names: what a method binds not seen', DEFINED, '        here || scope.children.iter().any(|inner| binds(inner, name))', '        here'),
    ('dead names: a file that is not read binds nothing', DEFINED, '        _ => true,\n    })', '        _ => false,\n    })'),
    ('plan: a declaration of a missing name no step asks for', PLAN, 'self.missing().filter(|name| !self.asks_for(name))', 'self.missing().filter(|_| false)'),
    ("targets: a folder with no Python shown as what an import found", IMPORTS, "(!is_it(module, place, path), no_python, first, at, path)", "(!is_it(module, place, path), false, first, at, path)"),
    ("targets: a folder shown that the rule is not about", IMPORTS, "(!is_it(module, place, path), no_python, first, at, path)", "(false, no_python, first, at, path)"),
    ("targets: an allowed folder shown as what is not", IMPORTS, "                        !self.targets.iter().any(names)\n", "                        self.targets.iter().any(names)\n"),
    # Tasks 40 and 41: the values that a name is given.
    ("values: a module's of what a call gives is none", NAMES, "matches!(given, Assigned::Other | Assigned::Value);", "matches!(given, Assigned::Value);"),
    # Task 40: which handlers catch broadly.
    ("handlers: one that is not silent is a cause", JUDGE, "self.only_if_silent && !handlers::is_silent(handler)", "false && !handlers::is_silent(handler)"),
    ("handlers: never a cause where it is not silent", JUDGE, "self.only_if_silent && !handlers::is_silent(handler)", "!handlers::is_silent(handler)"),
    ("handlers: to tell settles a rule that selects none", JUDGE, "let why = if self.only_if_silent {", "let why = if true {"),
    # What an author's function is handed (task 108): what `elements.rs` makes of a `def`, held to its table.
    ("elements: a decorated function is on its `def`'s line", ELEMENTS, "            line: def.first_line,\n", "            line: def.line,\n"),
    ("elements: a parameter by name alone said to be by either", ELEMENTS, "ParamKind::KeywordOnly => \"keyword-only\"", "ParamKind::KeywordOnly => \"positional-or-keyword\""),
    ("elements: a parameter by place alone said to be by either", ELEMENTS, "ParamKind::PositionalOnly => \"positional-only\"", "ParamKind::PositionalOnly => \"positional-or-keyword\""),
    ("elements: a field that is none left out", ELEMENTS, "    returns: Option<&'f str>,\n", "    #[serde(skip_serializing_if = \"Option::is_none\")]\n    returns: Option<&'f str>,\n"),
    ("elements: a field the table does not name", ELEMENTS, "            FieldDef(\"inClass\", Gives::Flag),\n", ""),
    ("elements: a field that may be null not said to be", ELEMENTS, "        if matches!(gives, Gives::OrNull(_)) {", "        if false {"),
    ("comments: which is not asked", PLAN, "    which_comments(subject, &steps, words)?;\n", ""),
    ("comments: `ignored` is `ignore`", COMMENTS, "!c.is_ascii() || c.is_ascii_alphanumeric() || c == '-'", "!c.is_ascii() || c == '-'"),
    ("comments: `ignore-errors` is `ignore`", COMMENTS, " || c == '-' && *checker != \"type\"", ""),
    ("comments: codes are a reason", COMMENTS, ".then(|| past_codes(rest))", ".then_some(rest)"),
    ("comments: another tool's words are a reason", COMMENTS, "    TOOLS.iter().find_map(|(tool, words)| {", "    TOOLS.iter().take(0).find_map(|(tool, words)| {"),
    ("comments: a word that no tool knows is an instruction", COMMENTS, "let rest = words.iter().find_map(|word| past_word(said, word))?;", "let rest = words.iter().find_map(|word| past_word(said, word)).unwrap_or(\"\");"),
    ("comments: a list ends at its first comma", COMMENTS, "            Some(more) => rest = more,", "            Some(more) => return more,"),
    ("comments: what a spelling checker passes over is a reason", COMMENTS, "let takes_words = TAKES_WORDS.contains(tool);", "let takes_words = false;"),
    ("comments: a waiver's reason is the ignore's", COMMENTS, "    if text.starts_with(\"eess-exclude\") {\n        return Some(\"\");\n    }\n", ""),
    ('aliases: a literal read as what no name says', SCOPES, '        _ if is_a_display(value) => None,\n', '        _ if is_a_display(value) => Some(Assigned::Other),\n'),
    ("aliases: a class's name by the scope around alone", NAMES, '[binder, fallback].into_iter().flatten()', '[fallback.or(binder)].into_iter().flatten()'),
    ("aliases: a class's name by the class alone", NAMES, '[binder, fallback].into_iter().flatten()', '[binder].into_iter().flatten()'),
    ("values: a parameter's is none", NAMES, "            .chain(parameter.then_some(Assigned::Value))\n", ""),
    ("values: what a call gives is none", NAMES, "        value: place.assigned.contains(&Assigned::Other)\n            || place", "        value: place"),
    ('facts: what a handler catches is written nowhere', FACTS, '                    _ => vec![self.name_at(type_)],', '                    _ => vec![self.name_at(type_).map(|name| NameAt { line: 0, ..name })],'),
    ("values: a tuple is none", SCOPES, "        Expr::Tuple(tuple) if !tuple.elts.is_empty() => Some(Assigned::Value),\n", ""),
    ("values: an empty tuple is one", SCOPES, "Expr::Tuple(tuple) if !tuple.elts.is_empty() =>", "Expr::Tuple(_) =>"),
    ("values: what is added to a name is none", SCOPES, "        if let Expr::Name(name) = &*assign.target {\n            self.give(name.id.as_str(), Assigned::Value);\n        }\n", ""),
    ("handlers: a bare one is not broad", HANDLERS, "            return Names::Yes(String::new());", "            return Names::No;"),
    ("handlers: an expression is none", HANDLERS, "                open.get_or_insert(format!(\"what it catches is an expression; {NAME_THEM}\"));\n", ""),
    ("handlers: the first type alone", HANDLERS, "for caught in &handler.catches {", "for caught in handler.catches.iter().take(1) {"),
    ("handlers: one that passes either way is not examined", JUDGE, "Names::Open(_) => self.passes_it(handler),", "Names::Open(_) => false,"),
    ("handlers: naming the exceptions settles what a star binds", HANDLERS, "if BROAD.contains(&read.name.as_str()) => {", "if false => {"),
    ("handlers: a name that may be broad is none", HANDLERS, "Names::Open(why) => drop(open.get_or_insert(format!(\"{why}; {NAME_THEM}\"))),", "Names::Open(_) => {}"),
    ("handlers: the first that may be broad ends it", HANDLERS, "Names::Open(why) => drop(open.get_or_insert(format!(\"{why}; {NAME_THEM}\"))),", "Names::Open(why) => return Names::Open(format!(\"{why}; {NAME_THEM}\")),"),
    ("handlers: a name that may be another says no way out", HANDLERS, "format!(\"{why}; {NAME_THEM}\")", "why"),
    ("handlers: BaseException is not broad", HANDLERS, "[\"Exception\", \"BaseException\"]", "[\"Exception\", \"Exception\"]"),
    ("handlers: one that raises is silent", HANDLERS, "!handler.raises && ", ""),
    ("handlers: one that calls is silent", HANDLERS, " && !handler.calls", ""),
    ("handlers: one that uses what it caught is silent", HANDLERS, " && !handler.uses", ""),
    ("handlers: a group's shown as another's", HANDLERS, "if handler.star { \"*\" } else { \"\" }", "\"\""),
    ("handlers: a type of several lines shown whole", HANDLERS, "match type_.split_once(['\\n', '\\r']) {", "match None::<(&str, &str)> {"),
    ("handlers: a rule that selects none passes one that is not silent", JUDGE, "\n            && self.steps.expect_empty != Some(true)", ""),
    ("handlers: a selection passes one that is not silent", JUDGE, "        conditions.peek().is_some()\n            && ", "        conditions.peek();\n        "),
    ("handlers: a file with no facts holds none", JUDGE, "        let What::Handler(handler, facts) = element.what else {\n            return true;\n        };", "        let What::Handler(handler, facts) = element.what else {\n            return false;\n        };"),
    ("handlers: every one found", HANDLERS, "    is_silent(handler).then(|| {", "    Some(()).map(|()| {"),
    ("handlers: what it is in not said", MODULES, "        let named = within\n            .cloned()\n", "        let named = within\n            .filter(|_| false)\n            .cloned()\n"),
    ("handlers: an assert does not raise", FACTS, "Stmt::Raise(_) | Stmt::Assert(_) => {", "Stmt::Raise(_) => {"),
    ("handlers: a decorator is no call", FACTS, "        self.calls |= !decorators.is_empty();\n", ""),
    ("handlers: a default of a function it defines does not run", FACTS, "                for default in parameters.filter_map(|parameter| parameter.default.as_deref()) {\n                    self.visit_expr(default);\n                }\n", "                let _ = parameters;\n"),
    ("handlers: the body of a class it defines does not run", FACTS, "                self.visit_body(&class.body);\n            }\n            Stmt::Raise", "            }\n            Stmt::Raise"),
    ("handlers: the bases of a class it defines are not read", FACTS, "                if let Some(arguments) = &class.arguments {\n                    self.visit_arguments(arguments);\n                }\n                self.visit_body(&class.body);\n            }\n            Stmt::Raise", "                self.visit_body(&class.body);\n            }\n            Stmt::Raise"),
    ("handlers: giving its name away reads it", FACTS, "self.uses |= name.ctx == ExprContext::Load;", "self.uses = true;"),
    # Task 93: what gives a name what it is, the walk of names, what a rule asks for, why it is not known, and what it is told.
    ("ways: a builtin's name bound under a condition is the module's", WAYS, "        if self.may_be_the_builtin(first, told) {", "        if false {"),
    ("ways: a builtin's name that is always bound may be the builtin", WAYS, "            && !self.modules.always_binds(self.file, first)\n", ""),
    ("ways: a class's own name of a builtin's may be the builtin", WAYS, "            && (is_symbol(self.facts, first) || is_set_elsewhere(self.facts, first))\n", ""),
    ("ways: a function's own name of a builtin's may be the builtin", WAYS, "            && !told.is_inner\n            && builtins", "            && builtins"),
    ("ways: what may be the builtin counts against the name", WAYS, "            } else {\n                Stand::ASIDE\n            };", "            } else {\n                Stand::DOUBTED\n            };"),
    # What a class's body and a function call by a name (bug 1233): the scopes say whose it is, and names/ what that is.
    ("own: a class's name is read from around it once it has bound it", NAMES, "fallback.filter(|_| !is_the_classes)", "fallback"),
    ("own: a class's name is its own before it has bound it", NAMES, "!is_another && !is_unbound && bound.is_some_and(|end| *end <= occurrence.at)", "!is_another && !is_unbound && bound.is_some()"),
    ("own: a name that a class unbinds further down is not its own", NAMES, "unbound.is_some_and(|start| *start <= occurrence.at);", "unbound.is_some();"),
    ("own: a name that a class declares another's is its own", NAMES, "    !is_another && !is_unbound && bound.is_some_and(", "    !is_unbound && bound.is_some_and("),
    ("own: a definition further down a class's body gives the name", NAMES, "if !in_a_class || *end <= occurrence.at =>", "if at.max(end) == end =>"),
    ("own: a function's definition gives the name only below it", NAMES, "if !in_a_class || *end <= occurrence.at =>", "if *end <= occurrence.at =>"),
    ("own: the module's definitions are a scope's own", NAMES, "read.into_iter().flatten().filter(|index| *index != 0);", "read.into_iter().flatten();"),
    ("own: a method does not bind its name for its class", SCOPES, "                Stmt::FunctionDef(function) => vec![function.name.id.as_str()],\n", ""),
    ("own: a class within does not bind its name for its class", SCOPES, "                Stmt::ClassDef(class) => vec![class.name.id.as_str()],\n", ""),
    ("own: an import does not bind its name for its class", SCOPES, "                Stmt::Import(import) => import.names.iter().map(bound_by_alias).collect(),\n", ""),
    ("own: an import from a module does not bind its name for its class", SCOPES, "                Stmt::ImportFrom(from) => from.names.iter().map(bound_by_alias).collect(),\n", ""),
    ("own: an import binds the whole of a dotted name", SCOPES, "    name.split('.').next().unwrap_or(name)\n}\n\n/// `expr` where", "    name\n}\n\n/// `expr` where"),
    ("own: an assignment does not bind its name for its class", SCOPES, "each.for_each(|target| bound_names(target, &mut targets));", "each.take(0).for_each(|target| bound_names(target, &mut targets));"),
    ("own: an annotation without a value binds a name for its class", SCOPES, "Stmt::AnnAssign(assign) if assign.value.is_some() => {", "Stmt::AnnAssign(assign) => {"),
    ("own: an annotation with a value does not bind its name for its class", SCOPES, "Stmt::AnnAssign(assign) if assign.value.is_some() => {", "Stmt::AnnAssign(assign) if false => {"),
    ("own: a private name is looked up as it is written", SCOPES, "settled.entry(self.mangle(name)).or_insert(stmt.end());", "settled.entry(name.to_owned()).or_insert(stmt.end());"),
    ("own: the last statement that binds a name for its class says from where", SCOPES, "settled.entry(self.mangle(name)).or_insert(stmt.end());", "settled.insert(self.mangle(name), stmt.end());"),
    ("own: a name that a class deletes stays the class's", SCOPES, "                    self.unbinds(id, name.start());\n", ""),
    ("own: a name that an `except … as` of a class unbinds stays the class's", SCOPES, "            self.unbinds(name.id.as_str(), clause.start());\n", ""),
    ("own: a loop does not come back to what is above its `del`", SCOPES, "*at = class.body.iter().find(holds).map_or(*at, Ranged::start);", "let _ = class.body.iter().find(holds).map_or(*at, Ranged::start);"),
    ("own: a private name is deleted as it is written", SCOPES, "        let name = self.mangle(name);\n        self.current.unbound.entry(name).or_insert(at);", "        self.current.unbound.entry(name.to_owned()).or_insert(at);"),
    ("own: the last statement that unbinds a name for its class says from where", SCOPES, "self.current.unbound.entry(name).or_insert(at);", "self.current.unbound.insert(name, at);"),
    ("own: a function that a scope defines is not told", SCOPES, "        self.gives_a_definition(&function.name, function.range());\n", ""),
    ("own: a class that a scope defines is not told", SCOPES, "        self.gives_a_definition(&class.name, class.range());\n", ""),
    ("own: a class's own name is the module's too", WAYS, "is_inner: resolved.in_a_function || resolved.in_its_class(),", "is_inner: resolved.in_a_function,"),
    ("own: what a class's body or a function defines is not what the name may be", WAYS, "defined: own.chain(is_defined.then(|| first.into())).collect(),", "defined: is_defined.then(|| first.into()).into_iter().chain(own.take(0)).collect(),"),
    ("own: what a class's body defines has no name", WAYS, "(names, to) = (own, To::OfItsBody);", "(names, to) = (own.into_iter().take(0).collect(), To::OfItsBody);"),
    ("own: what a body defines is what is around it too", WAYS, "(names, to) = (own, To::OfItsBody);", "(names, to) = (own, To::Itself);"),
    ("own: what a condition gives a class is the class too", WAYS, "            ways.add(To::OfItsBody(own), told.beside_others(), None);", "            ways.add(To::Itself(own), told.beside_others(), None);"),
    ("own: what a body defines is what is around it, where it is asked for by its own name", WALK_OF_NAMES, "To::OfItsBody(names) => Some(self.itself(goal, names, true)),", "To::OfItsBody(names) => Some(self.itself(goal, names, false)),"),
    ("own: what a body defines is what is around it, where another thing may be asked for", WALK_OF_NAMES, "said = self.itself(goal, names, matches!(&*node, Node::OfItsBody(_)));", "said = self.itself(goal, names, false);"),
    ("own: what is taken of what a body defines is not of it", WALK_OF_NAMES, "        of(goal).or_else(all)\n", "        of(goal).or_else(|| all().filter(|_| false))\n"),
    ("own: what the module takes of a body is not that body's", SOUGHT, "                        To::Itself(names) | To::OfItsBody(names) => {", "                        To::OfItsBody(_) => false,\n                        To::Itself(names) => {"),
    ("own: what a condition gives a class is the class's for certain", WAYS, "        if is_the_modules && !own.is_empty() {", "        if false {"),
    ("own: a name that a condition gives a class or the module is the one asked for", WALK_OF_NAMES, ".filter(|_| all)", ".filter(|own| own.asked.is_some())"),
    ("own: the base of `Repository[Order]` has no name", FACTS, "            Expr::Subscript(subscript) => self.base_name(&subscript.value),\n", ""),
    ("ways: a function's own name is bound by a `*` import too", WAYS, "let has_stars = !told.is_inner && stars_of", "let has_stars = stars_of"),
    ("ways: an imported name that a `*` import binds too is only the import", WAYS, "            if has_stars {\n                let why", "            if false {\n                let why"),
    ("ways: what a `*` import gives counts against an import", WAYS, "                    ways.add(To::Dotted(name), Stand::ASIDE, Some(&why));\n                }\n            }\n            if self.import_may_fail", "                    ways.add(To::Dotted(name), Stand::DOUBTED, Some(&why));\n                }\n            }\n            if self.import_may_fail"),
    ("ways: what an import is assigned too is as certain", WAYS, "            assigned = (Stand::ASIDE, Some(why));", "            let _: (Word, _) = (why, assigned.1.take());"),
    ("ways: what an import is assigned too counts against it", WAYS, "            assigned = (Stand::ASIDE, Some(why));", "            assigned = (Stand::DOUBTED, Some(why));"),
    ("ways: a name bound here that a `*` import binds too is only the one", WAYS, "            if told.binding == Binding::Local && has_stars {", "            if false {"),
    ("ways: a name assigned here is certain beside a `*` import of it", WAYS, "ways.add(To::Dotted(name), Stand::DOUBTED, Some(&why));\n                }\n            }\n        }", "ways.add(To::Dotted(name), Stand::ASIDE, Some(&why));\n                }\n            }\n        }"),
    ("ways: a name assigned is none", WAYS, "        for at in &told.aliases {", "        for at in told.aliases.iter().take(0) {"),
    ("ways: the last assignment alone", WAYS, "        for at in &told.aliases {", "        for at in told.aliases.iter().rev().take(1) {"),
    ("ways: which of several it is assigned is not said", WAYS, "        if ways.parted.is_none() && ways.certain() > 1 {", "        if false {"),
    ("ways: a name given by a star and assigned is said to be assigned alone", WAYS, "            ways.parted = Some(if told.declined {", "            ways.parted = Some(if false {"),
    ("ways: a name of its own module not read by the module's name", WAYS, "            names = self.by_its_module(first);\n", "            names.clear();\n"),
    ("ways: what is given by no name is not read as written", WAYS, "told.binding == Binding::Unbound || told.opaque || told.own == OfItsOwn::AsWritten", "told.binding == Binding::Unbound || told.own == OfItsOwn::AsWritten"),
    ("ways: a decorator the module gives a name of its own is not read as written", WAYS, "told.binding == Binding::Unbound || told.opaque || told.own == OfItsOwn::AsWritten", "told.binding == Binding::Unbound || told.opaque"),
    ("ways: a name of the module's own as it is written", WAYS, "        if told.binding == Binding::Unbound || told.opaque || told.own == OfItsOwn::AsWritten {", "        if true {"),
    ("ways: what no name says counts against what is assigned", WAYS, "        if self.aliases.is_empty() {\n            Stand::SURE", "        if true {\n            Stand::SURE"),
    ("ways: a definition is nothing", WAYS, "        if self.aliases.is_empty() {\n            Stand::SURE", "        if false {\n            Stand::SURE"),
    ("ways: a name imported from two places taken as certain", WAYS, "        for name in names {\n            ways.add(To::Dotted(name), Stand::SURE, None);", "        for name in names {\n            ways.add(To::Dotted(name), Stand::ITSELF, None);"),
    ("ways: an import past the top-level package named nothing", WAYS, "            ways.add_past(why.into(), past.iter().map(Option::as_deref));", "            ways.parted = Some(why.into());"),
    ("ways: what nothing holds leaves a name decided", WAYS, "            ways.gaps\n                .extend(self.gaps_of(&import, import.name.as_deref()));\n", ""),
    ("ways: a `*` import past the package passes", WAYS, "                starred.past = true;\n", ""),
    ("ways: a name one `*` import gives is in doubt", WAYS, "let known = starred.perhaps.is_empty() && !starred.past && starred.sure.len() < 2;", "let known = starred.perhaps.is_empty() && !starred.past && starred.sure.is_empty();"),
    ("ways: a name no `*` import gives is in doubt", WAYS, "let known = starred.perhaps.is_empty() && !starred.past && starred.sure.len() < 2;", "let known = starred.perhaps.is_empty() && !starred.past && starred.sure.len() == 1;"),
    ("ways: a name two `*` imports give is certain", WAYS, "let known = starred.perhaps.is_empty() && !starred.past && starred.sure.len() < 2;", "let known = starred.perhaps.is_empty() && !starred.past;"),
    ("ways: a `*` import's names taken as certain", WAYS, "                Binds::Unknown => starred.perhaps.push(name),", "                Binds::Unknown => drop(starred.sure.insert(name)),"),
    ("ways: a `*` import that is not read gives nothing", WAYS, "                Binds::Unknown => starred.perhaps.push(name),", "                Binds::Unknown => {}"),
    ("ways: a `*` import's gaps passed over", WAYS, "        ways.gaps.extend(starred.gaps);\n", ""),
    ("ways: what is not known of a file's `*` imports is asked for each name", WAYS, "        walk::once((self.modules, self.order), known, self.at, || {", "        let once = |_, _, _, ask: &dyn Fn() -> Vec<Vec<Gap>>| Arc::new(ask());\n        once((self.modules, self.order), known, self.at, &|| {"),
    ("ways: what is not known of a `*` import is told of no name", WAYS, "        part: Some(part.clone()),\n        ..gap.clone()", "        part: Some(part.clone()).filter(|_| false),\n        ..gap.clone()"),
    ("ways: what a `*` import may give under a condition is given", WAYS, "        starred.may_fail = starred.may_fail.filter(|_| !always);", "        starred.may_fail = None;"),
    ("ways: what a `*` import always gives may be the builtin", WAYS, "                    always |= !matches!(binds, Binds::No | Binds::Unknown)\n                        && self.modules.always_binds(path, first);\n", ""),
    ("stars: every module of the standard library may give Exception", WAYS, "if of_python && OF_BUILTINS_ALONE.contains(&first) {", "if false {"),
    ("stars: none of the standard library's gives a name", WAYS, "if of_python && OF_BUILTINS_ALONE.contains(&first) {", "if of_python {"),
    ("stars: no star gives Exception", WAYS, "if of_python && OF_BUILTINS_ALONE.contains(&first) {", "if OF_BUILTINS_ALONE.contains(&first) {"),
    ("stars: what builtins gives is not known", WAYS, "if of_python && module == \"builtins\" && is_a_builtin {", "if false {"),
    ("ways: a class's import is the module's", WAYS, "        for import in imported.filter_map(|given| self.facts.imports.get(given.import)) {", "        let _ = imported;\n        let every = self.facts.imports.iter();\n        for import in every.filter(|import| crate::bindings::bound_by(import) == Some(first)) {"),
    ("ways: a name its module takes from elsewhere not followed", WAYS, "                    names.insert(named_by(import, from));\n", "                    drop(named_by(import, from));\n"),
    ("ways: what nothing holds passes through a re-export", WAYS, "                    ways.gaps\n                        .extend(self.gaps_of(&located, import.name.as_deref()));\n", "                    let _ = located;\n"),
    ("ways: a name imported past the package by its module passes", WAYS, "                None => past.push(import.name.as_deref()),", "                None => {}"),
    ("ways: what its module's `*` import gives not followed", WAYS, "                Binds::Yes => drop(gives.insert(format!(\"{from}.{first}\"))),", "                Binds::Yes => drop(&from),"),
    ("ways: what its module assigns it not followed", WAYS, "aliases.filter(|alias| alias.name == first)", "aliases.filter(|_| false)"),
    ("ways: of two that its module takes neither is said", WAYS, "        } else if ways.ways.len() > 1 {", "        } else if false {"),
    ("ways: a name its module defines is nothing", WAYS, "            ways.rest = true;\n            ways.gaps.extend(self.not_said(module.0, first));", "            ways.gaps.extend(self.not_said(module.0, first));"),
    ("ways: what its module may bind passes", WAYS, "            ways.gaps.extend(self.not_said(module.0, first));\n", ""),
    ("ways: what a module lists and serves is its own", WAYS, "Binds::Unknown | Binds::Served { .. })", "Binds::Unknown | Binds::Served { listed: false })"),
    ("ways: what another may be found before leaves a name decided", WAYS, "Thing::Module(module) if !module.is_the_one() => {", "Thing::Module(module) if !module.is_the_one() && false => {"),
    ("ways: what a package may serve leaves a name decided", WAYS, "            } => Some(gap(name, false, why.clone())),", "            } => Some(gap(name, false, why.clone())).filter(|_| false),"),
    ("ways: another module's value is none", WAYS, "                .binary_search_by(|value| value.as_str().cmp(first))\n                .is_ok(),", "                .binary_search_by(|value| value.as_str().cmp(first))\n                .is_err_and(|_| false),"),
    ("ways: a name's own value is none", WAYS, "            value: told.value,\n            defined", "            value: false,\n            defined"),
    ("ways: a name of one value and one of another value are one name", WAYS, "            value: resolved.value,\n            own,", "            value: false,\n            own,"),
    ("ways: a function's own name is the module's", NAMES, "        Some(Lookup::Fast | Lookup::Cell | Lookup::Free | Lookup::ClassOrFree) => true,", "        Some(Lookup::Fast | Lookup::Cell | Lookup::Free | Lookup::ClassOrFree) => false,"),
    ("ways: a class of the module's own beside the builtin is none", WAYS, "let is_defined = !told.is_inner && defines(self.facts, first);", "let is_defined = false;"),
    ("ways: a class of another module's beside the builtin is none", WAYS, "            defined: defines(self.facts, first)\n                .then", "            defined: false\n                .then"),
    ("ways: one doubted way after another is certain", WAYS, "            doubted: self.doubted || next.doubted,", "            doubted: next.doubted,"),
    ("ways: what does not count does after another", WAYS, "            counts: self.counts && next.counts,", "            counts: next.counts,"),
    ("walk: an answer kept before it settled", SETTLE, "            if asked.answer != answer {\n", "            questions.keep(question, answer.clone());\n            if asked.answer != answer {\n"),
    ("walk: one that was given less is not asked again", SETTLE, "                again.clone_from(&asked.asked_by);\n", "                again.clone_from(&BTreeSet::<usize>::new());\n"),
    ("walk: what else a name may be dropped", WALK_OF_NAMES, "        self.module |= other.module && stand.counts;\n        self.other |= other.other && stand.counts;\n", "        self.module |= other.module && stand.counts;\n"),
    ("walk: another module is nothing against a name", WALK_OF_NAMES, "        self.module |= other.module && stand.counts;\n", ""),
    ("walk: what is doubted is certain", WALK_OF_NAMES, "        if stand.doubted {\n            self.doubted", "        if false {\n            self.doubted"),
    ("walk: what does not count does", WALK_OF_NAMES, "        self.other |= other.other && stand.counts;\n        self.tops", "        self.other |= other.other;\n        self.tops"),
    ("walk: a name that is asked for or another is certain", WALK_OF_NAMES, "        self.asked.is_some() && !self.module && !self.other", "        self.asked.is_some()"),
    ("walk: the roots that a kept answer turned on are forgotten", WALK_OF_NAMES, "    resolver.turn_on(tops);\n    found\n", "    drop(tops);\n    found\n"),
    ("walk: the roots that what a name may be turned on are forgotten", WALK_OF_NAMES, "        self.parts.join(&other.parts);\n        self.tops.extend(other.tops.iter().cloned());\n", "        self.parts.join(&other.parts);\n"),
    ("walk: the roots that what it leads to turned on are forgotten", WALK_OF_NAMES, "        self.other |= other.other && stand.counts;\n        self.tops.extend(other.tops.iter().cloned());\n", "        self.other |= other.other && stand.counts;\n"),
    ("walk: a package's name for its module is the module alone", WALK_OF_NAMES, "let besides = leads.ways.iter().any(|(_, way)| way.to != itself);", "let besides = false;"),
    ("walk: the module beside what its package binds is as certain", WALK_OF_NAMES, "                            Stand::ASIDE\n", "                            Stand::SURE\n"),
    ("walk: what may be bound over a module passes", WALK_OF_NAMES, "        (besides || !leads.gaps.is_empty()).then_some(bound)", "        besides.then_some(bound)"),
    ("ways: what a module serves is bound by nothing", WAYS, "Binds::Unknown | Binds::Served { .. })", "Binds::Unknown)"),
    ("walk: what may be bound over a module is asked of what it holds", WALK_OF_NAMES, "held.gaps.iter().filter(|gap| !gap.of_a_module) {", "held.gaps.iter().filter(|_| true) {"),
    ("walk: what is taken of a module not looked up in it", WALK_OF_NAMES, "                for (module, stand) in &held.modules {\n                    let taken = kept.dotted(&format!(\"{module}.{part}\"));\n                    said", "                for (module, stand) in held.modules.iter().take(0) {\n                    let taken = kept.dotted(&format!(\"{module}.{part}\"));\n                    said"),
    ("walk: which module a name is in a module is not known", WALK_OF_NAMES, "                for (module, stand) in &held.modules {\n                    let taken = kept.dotted(&format!(\"{module}.{part}\"));\n                    ground", "                for (module, stand) in held.modules.iter().take(0) {\n                    let taken = kept.dotted(&format!(\"{module}.{part}\"));\n                    ground"),
    ("walk: what is taken of a gap not told", WALK_OF_NAMES, "                        part: Some(part.clone()),\n                        last: true,", "                        last: true,"),
    ("walk: a part of a gap asked as its last", WALK_OF_NAMES, "                        last: false,\n", "                        last: true,\n"),
    ("walk: the last part of a name not taken off", WALK_OF_NAMES, "                match self.left(goal, part).or(nothing) {", "                match Some(goal).filter(|_| self.left(goal, part).is_some()).or(nothing) {"),
    ("walk: what a module is before its part counts as another", WALK_OF_NAMES, "                            module: false,\n                            ..before", "                            ..before"),
    ("walk: a name that ends in another part is nothing", WALK_OF_NAMES, "                    None => said.other |= held.other,", "                    None => {}"),
    ("walk: a name asked for by its own is what it is given", WALK_OF_NAMES, "        let all = own.iter().all(|own| own.asked.is_some());", "        let all = false;"),
    ("walk: a name asked for is what its module gives it", WALK_OF_NAMES, "                if said.asked.is_some() {\n                    return said;\n                }\n", ""),
    ("walk: what no module of the project has is nothing", WALK_OF_NAMES, "                        said.other = !said.doubted;\n", ""),
    ("walk: a name of a module of the project that is not read is not known (bugs 1000, 1006)", WALK_OF_NAMES, "            return if self.modules.is_unread_source(&path) {", "            return if false {"),
    ("walk: a name of a library's module that is not read is passed over", MODULES, "        self.resolver.owner_at(source) == Some(ModuleOrigin::Project)\n            && source.extension()", "        true && source.extension()"),
    ("ways: a name the file binds itself may be what a `*` of a module that is not read gave", WAYS, "                starred.unread.push((module.clone(), name.clone()));", "                drop((module.clone(), name.clone()));"),
    ("ways: what a `*` of a module that is not read may give is said once, by its own sentence", WAYS, "        let read = move |name: &String| !unread.iter().any(|(_, given)| given == name);", "        let read = move |name: &String| !unread.is_empty() || name != \"\";"),
    ("walk: a module of the project that has no source is passed over", MODULES, "            && source.extension().is_some_and(|suffix| suffix == \"py\")\n            && self.facts_at(source).is_none()", "            && self.facts_at(source).is_none()"),
    ("walk: a module that is not read may give the name that is asked for", WALK_OF_NAMES, "            part: Some(last_part(name).into()),\n            last: true,\n            of_a_module: false,\n            lacked: None,\n            unread: true,", "            part: None,\n            last: true,\n            of_a_module: false,\n            lacked: None,\n            unread: true,"),
    ("walk: a module that is not read may give any name (bug 1000)", WALK_OF_NAMES, "            lacked: None,\n            unread: true,", "            lacked: None,\n            unread: false,"),
    ("meant: what comes from a module that is not read is not known, whatever is asked for", MEANT, "                (gap.unread && (gap.part.is_some() || of_a_module)).then(|| gap.why.to_string())", "                None"),
    ("binds: a `*` import that takes `__package__` sets the module's package (bug 0962)", BINDINGS, "        writes_own_package(facts) || stars.any(|star| self.gives_a_package(&found_as(star)))", "        writes_own_package(facts)"),
    ("binds: only an `__all__` that lists `__package__` gives it", BINDINGS, 'facts.is_some_and(|facts| facts.all.iter().any(|change| lists(change, "__package__")))', "facts.is_some_and(|facts| !facts.all.is_empty())"),
    ("walk: a module is nothing", WALK_OF_NAMES, "                    Lies::Module(_) => said.module = !said.doubted,", "                    Lies::Module(_) => {}"),
    ("walk: what no way says is nothing", WALK_OF_NAMES, "        said.other |= leads.rest && !alone;\n", ""),
    ("walk: what a name may be by no way is no thing at all", WALK_OF_NAMES, "                ground.other |= leads.rest;\n", ""),
    ("walk: a read holds no more than its whole name", WALK_OF_NAMES, ".then(|| self.goal(ALL))?;", ".then(|| self.goal(ALL)).filter(|_| false)?;"),
    ("walk: what is under a name asked for is only what ends so", WALK_OF_NAMES, "let left = (holds || !left.is_empty()).then", "let left = (!left.is_empty()).then"),
    ("walk: what is asked for by its whole name is not asked of a part", WALK_OF_NAMES, "let whole = (holds && goal != ALL).then(|| self.goal(ALL));", "let whole = (holds && goal != ALL && false).then(|| self.goal(ALL));"),
    ("walk: a name whose parts are none asked for is asked", WALK_OF_NAMES, "                Asks::WhatItHolds => parts,\n", "                Asks::WhatItHolds => ends,\n"),
    ("walk: many parts are none", WALK_OF_NAMES, "        self.many || self.each.iter()", "        self.each.iter()"),
    ("walk: what is taken of a value is none of one (bug 1234)", WALK_OF_NAMES, "ground.value = held.value.min(Valued::OfOne);", "ground.value = Valued::No;"),
    ("walk: what is taken of a value is a value itself", WALK_OF_NAMES, "ground.value = held.value.min(Valued::OfOne);", "ground.value = held.value;"),
    ("handlers: what is taken of a value is not known, the limit that the page states (bug 1234)", HANDLERS, "Names::No if meant.valued() == Valued::Itself =>", "Names::No if meant.valued() != Valued::No =>"),
    ("walk: a value that a name is given is none", WALK_OF_NAMES, "        self.value = self.value.max(other.value);\n", ""),
    ("walk: a value of the name itself is none", WALK_OF_NAMES, "                if leads.value {\n                    ground.value", "                if false {\n                    ground.value"),
    ("walk: a class that a name is given is none", WALK_OF_NAMES, "        self.defined.extend(other.defined.iter().cloned());\n", ""),
    ("walk: a class in a class is none", WALK_OF_NAMES, "                    if facts.is_some_and(|facts| defines(facts, &within)) {", "                    if false && facts.is_some_and(|facts| defines(facts, &within)) {"),
    ("walk: the gaps of what a name is given passed over", WALK_OF_NAMES, "        self.take_gaps(&other.gaps);\n", ""),
    ("walk: of two modules that give one, the later is as certain", WAYS, "            doubted: self.doubted && other.doubted,\n            counts: self.counts || other.counts,", "            doubted: other.doubted,\n            counts: other.counts,"),
    ("nodes: what a node is told by does not hold the file", NODES, "        let first = self.id(Node::Read {\n            file,", "        let first = self.id(Node::Read {\n            file: 0,"),
    ("sought: only the first name asked for", SOUGHT, "names.iter().enumerate().flat_map(", "names.iter().take(1).enumerate().flat_map("),
    ("sought: a name asked for by one name of its module", SOUGHT, "                placed.spelled.iter().for_each(|name| named(name));", "                named(name);"),
    ("sought: a name asked for by the module that hands it on is another's", SOUGHT, "                    Lies::In(of) => to(*of, None),", "                    Lies::In(_) => {}"),
    ("sought: what a package binds over its module is not asked for", SOUGHT, "Lies::Module(Some(bound)) if bound.besides => to(bound.name, None),", "Lies::Module(Some(bound)) if bound.besides => {}"),
    ("sought: one asked for that may be another is it", SOUGHT, "                        to(*node, way.why.as_ref().or(parted));", "                        let _ = parted;\n                        to(*node, None);"),
    ("sought: of two that it is taken from each is as certain", SOUGHT, "filter(|_| certain.count() > 1);", "filter(|_| certain.count() > 9);"),
    ("sought: a name of the project's that takes the library's is the library's", SOUGHT, "        place.is_some_and(|place| place.owner == Some(ModuleOrigin::Project))", "        place.is_some() || name.contains('.')"),
    ("sought: what a name is called in its own module is every module's", SOUGHT, "let ours = names.iter().filter(|name| self.is_the_projects(name));", "let ours = names.iter();"),
    ("sought: a name taken of one of two modules is as certain", SOUGHT, "                        let why = (another || stand.doubted).then(", "                        let why = (another && stand.doubted).then("),
    ("sought: what is taken of a module of the project's is not asked for", SOUGHT, "                    if self.is_the_projects(&name) {\n                        let another", "                    if false {\n                        let another"),
    ("sought: a builtin by its module is another", SOUGHT, ".map_or(\"builtins\", |(before, _)| before)", ".map_or(\"\", |(before, _)| before)"),
    ("sought: what is taken of what is asked for is not left", SOUGHT, "            Some(Node::Part(of, last)) if **last == *part => vec![*of],", "            Some(Node::Part(_, last)) if **last == *part => Vec::new(),"),
    ("sought: the last part of what a module gives not known", SOUGHT, "        names.chain(taken).collect()", "        names.chain(taken.take(0)).collect()"),
    ("reasons: the last by its words", REASONS, "        why.pop_first()", "        why.pop_last()"),
    ("reasons: what a way that is another says is not said", REASONS, "if of.may_be() || way.stand.counts && is_another {", "if of.may_be() {"),
    ("reasons: where the ways part is not said", REASONS, "                if said.other || said.module || !said.ours.is_empty() {", "                if false {"),
    ("reasons: ways that do not part are said to", REASONS, "                if said.other || said.module || !said.ours.is_empty() {", "                if true {"),
    ("reasons: why a module is not known is not said", REASONS, "                    waiting.push((*of, self.one_of(&modules)));\n", ""),
    ("reasons: what is taken of a module says nothing", REASONS, "                        waiting.push((taken, goal));\n", ""),
    ("reasons: what is taken of a name says nothing", REASONS, "                waiting.extend(left.map(|left| (*of, left)));\n", ""),
    ("reasons: a package over its module says nothing", REASONS, "why.extend(self.named(goal, name).map(|_| binds.into()));", "drop(binds);"),
    ("reasons: why what is asked for may be another is not said", REASONS, "                why.extend(named.filter_map(|name| self.named(goal, name)?.1));\n", "                drop(named);\n"),
    ("reasons: why what is asked for may be another is not said of its own name", REASONS, "                why.extend(names.iter().filter_map(|name| self.named(goal, name)?.1));", "                let _ = names;"),
    ("meant: too many orders say nothing of a name", MEANT, "        if !every {", "        if false {"),
    ("meant: one root's answer is every root's", MEANT, "(certain.iter().min(), certain.len() == all.len())", "(certain.iter().min(), true)"),
    ("meant: which root is first is not said", MEANT, "        if !certain.is_empty() {", "        if false {"),
    ("meant: one that may be passes", MEANT, "        if all.iter().any(|(_, said): &(_, Said)| said.may_be()) {", "        if false && all.iter().any(|(_, said): &(_, Said)| said.may_be()) {"),
    ("meant: a name from a module nothing holds passed over", MEANT, "            !held.is_empty()\n", "            false\n"),
    ("meant: a name from a module nothing holds may be anything", MEANT, "            !held.is_empty()\n", "            true\n"),
    ("meant: a name from a module nothing holds never settled", MEANT, "!(*missing\n                    && self.modules.settles(", "!(false\n                    && *missing\n                    && self.modules.settles("),
    ("meant: a name from what is served settled by its name", MEANT, "!(*missing\n                    && self.modules.settles(", "!(self.modules.settles("),
    ("meant: any part of a gap is its last", MEANT, "if *last || asked.asks == Asks::WhatItHolds {", "if true {"),
    ("meant: only the last part of a gap is read", MEANT, "if *last || asked.asks == Asks::WhatItHolds {", "if *last {"),
    ("meant: one declared missing settles nothing", MEANT, "let declared = |name: &str| asked.missing.contains(name);", "let declared = |name: &str| asked.missing.contains(name) && false;"),
    ("meant: a module that another name lies in settles nothing", MEANT, "            let held: Vec<String> = held.map(|(_, held)| held.clone()).collect();", "            let held: Vec<String> = held.map(|(_, held)| held.clone()).collect();\n            let held = if held.is_empty() { held } else { asked.held.clone() };"),
    ("meant: a builtin is of no module", MEANT, "    if builtins.contains(&first) && !of_a_module || first == \"__builtins__\" {", "    if false {"),
    ("meant: a name of a module named as a builtin is the builtin's", MEANT, "    if builtins.contains(&first) && !of_a_module || first == \"__builtins__\" {", "    if builtins.contains(&first) || first == \"__builtins__\" {"),
    ("meant: what was answered of one name is every name's", MEANT, "if let Some(known) = asked.answered.borrow().get(&self.id) {", "if let Some(known) = asked.answered.borrow().values().next() {"),
    ("imports: a name given another by one that is given another is none", IMPORTS, "            waiting.extend(gives.get(name).into_iter().flatten());\n", ""),
    ("imports: a module that `pytest_plugins` names is not imported", IMPORTS, ".flat_map(plugins)", ".flat_map(plugins).take(0)"),
    ("imports: a plugin of pytest's own is a module by its short name", IMPORTS, "if BUILT_IN.contains(&name.as_str())", "if false && BUILT_IN.contains(&name.as_str())"),
    ("imports: a name that pytest refuses is asked for", IMPORTS, ".all(|part| !part.is_empty())", ".all(|_| true)"),
    ("imports: a plugin's name is a module's alone", IMPORTS, "message = or_else(&message, BY_ENTRY_POINT);", ""),
    ("imports: a module that the rule forbids may be an entry point's name", IMPORTS, "if cause && importing.by_pytest", "if importing.by_pytest"),
    ("imports: a module of a package may be an entry point's name", IMPORTS, "importing.by_pytest && !module.contains('.')", "importing.by_pytest"),
    ("imports: one assigned a name is asked where it is assigned", IMPORTS, "read.is_some_and(|read| variables.contains(&(alias.name.as_str(), read.line)))", "read.is_some_and(|_| false)"),
    ("calls: no element of calls()", JUDGE, ".for_each(|call| add(What::Call(call)));", ".for_each(|_| ());"),
    ("reads: no element of references()", JUDGE, "reads.for_each(|read| add(What::Reference(read)));", "reads.for_each(|_| ());"),
    ("handlers: a value is none", HANDLERS, "Names::No if meant.valued() == Valued::Itself =>", "Names::No if false =>"),
    ("handlers: a class beside the builtin is none", HANDLERS, "Names::Yes(_) if !meant.definitions().is_empty() => {", "Names::Yes(_) if false => {"),
    # The reviews of task 93: each fix of what they found.
    ("review: a package that binds its module's name to the module too is the other for certain", WALK_OF_NAMES, "            if bound.itself {\n                                Stand::SURE", "            if false {\n                                Stand::SURE"),
    ("review: the module beside what its package binds is not another", WALK_OF_NAMES, "                        said.module |= module;\n", ""),
    ("review: whether the package binds the module too is not asked", WALK_OF_NAMES, "            itself: leads.ways.iter().any(|(_, way)| way.to == itself),", "            itself: false,"),
    ("review: an __init__'s own module by its name is not read", WAYS, "            || !is_init\n            || builtins.contains(first)\n        {", "            || true\n        {"),
    ("review: a builtin's name is an __init__'s own module", WAYS, "            || !is_init\n            || builtins.contains(first)\n        {", "            || !is_init\n        {"),
    ("review: what a `*` import that is not read may give is dropped beside a binding", WAYS, "        self.sure.into_iter().chain(self.perhaps)", "        self.sure.into_iter().chain(self.perhaps.into_iter().take(0))"),
    ("review: what a module's `*` import that is not read may give is dropped", WAYS, "                ways.add(To::Dotted(name), Stand::ASIDE, Some(&why));\n            }\n        }\n        self.add_doubts(&mut ways, first, &doubts, Some(module));\n        ways\n    }", "                drop((name, &why));\n            }\n        }\n        self.add_doubts(&mut ways, first, &doubts, Some(module));\n        ways\n    }"),
    ("review: an import that may fail beats the definition", WAYS, "        imports.map(|import| import.context.try_import_error).min() == Some(true)", "        imports.map(|import| import.context.try_import_error).min() == Some(false)"),
    ("review: where an import may fail, the definition is not what the name may be", WAYS, "                if is_defined {\n", "                if false {\n"),
    ("review: where an import may fail, the builtin does not count", WAYS, "                Stand::DOUBTED\n            } else {\n                Stand::ASIDE", "                Stand::ASIDE\n            } else {\n                Stand::ASIDE"),
    ("review: a binding in words not read passes", WAYS, "            ways.add_past(why.into(), [Some(first)]);\n            return ways;", "            drop(why);\n            return ways;"),
    ("review: a name asked for by its own name is read after the others", WALK_OF_NAMES, "        let own = leads.ways.iter().filter(|(_, way)| !way.stand.doubted);", "        let own = leads.ways.iter().filter(|_| false);"),
    ("review: too many sets to look for pass", SOUGHT, "            self.ran_out = true;\n", "            let _ = 0;\n"),
    ("review: running out is no cause of the rule", JUDGE, "            self.ran_out(asked.ran_out().into_iter(), &mut judged);\n", ""),
    ("review: an enumeration's bases above the first not asked", HERITAGE, "            let above = known(&class);\n", "            let above = Climbed::default();\n"),
    ("review: a chain of `*` imports stops at the second", BINDINGS, "                                Started::Stars(starring) => waiting.push(starring),\n                            }\n                        }\n", "                                Started::Stars(_) => given = Some(Binds::Unknown),\n                            }\n                        }\n"),
    ("review: a module's `*` imports past the first not asked whether they hold a name", DEFINED, "                        Held::Stars(holding) => Next::Push(holding),", "                        Held::Stars(_) => Next::Given(None),"),
    ("review: a definition beside what else a module binds the name to is none of them", WAYS, "        if !ways.defined.is_empty() && !ways.ways.is_empty() {\n            let own", "        if false {\n            let own"),
    ("review: a binder of the scopes read as another", NAMES, "        Origin::Declined(Declined::StarImport) => Binder::StarImport,", "        Origin::Declined(Declined::StarImport) => Binder::Unbound,"),
    ("review: running out of the functions that import by name is no cause", JUDGE, "            ran_out.chain(modules.imports_by_name_ran_out()),\n", "            ran_out.chain(std::iter::empty()),\n"),
    ("review: running out of the enumerations is no cause", JUDGE, "        let ran_out = hinted.iter().flat_map(Hinted::ran_out);", "        let ran_out = hinted.iter().flat_map(Hinted::ran_out).filter(|_| false);"),
    ("review: a decorator asked of after running out is passed", JUDGE, "        self.asked.ran_out().or(open).map_or(Names::No, Names::Open)", "        open.map_or(Names::No, Names::Open)"),
    ("review: an __init__'s own module beside a `*` import not read", WAYS, "!matches!(told.binding, Binding::Unbound | Binding::Star)", "!matches!(told.binding, Binding::Unbound)"),
    # Bug 0969: what is taken of a module of the project's own that is not found, by whatever name.
    ("lacked: no filter asks", JUDGE, "Asks::It, modules).of_the_lacked_too(),", "Asks::It, modules),"),
    ("lacked: no condition asks", JUDGE, "            Asked::of(names, self.missing(), asks, modules).of_the_lacked_too()", "            Asked::of(names, self.missing(), asks, modules)"),
    ("lacked: what another run finds passes", IMPORTS, "        (Some(WhereBorne::AsSaid), ..) => Some(lacked.why.to_string()),\n", ""),
    ("lacked: what a folder of the project would give passes", IMPORTS, "        (Some(where_borne), Some(bearer), Some(_)) => {", "        (Some(where_borne), Some(bearer), Some(_)) if false => {"),
    ("lacked: a name borne where no folder gives it is the project's", IMPORTS, "        (Some(where_borne), Some(bearer), Some(_)) => {", "        (Some(where_borne), Some(bearer), _) => {"),
    ("lacked: beside a finder the folder is not said", IMPORTS, "        (None, Some(bearer), Some(folder)) => {", "        (None, Some(bearer), Some(folder)) if false => {"),
    ("lacked: what the project's package lacks passes", IMPORTS, "        _ if !modules.is_in_a_package_of_its_own(module) => None,", "        _ if !module.is_empty() || !modules.is_in_a_package_of_its_own(module) => None,"),
    ("lacked: a module the project's package would hold is another package's to provide", IMPORTS, "        (Some(WhereBorne::OrItsFolder(INSTALL_OR_CORRECT)), ..) => {\n", "        (Some(WhereBorne::OrItsFolder(actions)), ..) if actions.is_empty() => {\n"),
    ("lacked: a folder with no Python is a package of the project's", MODULES, "        let found = found.iter().filter(|found| !self.is_empty(found));\n        found.map(|found| self.module(name, found)).collect()", "        let found = found.iter();\n        found.map(|found| self.module(name, found)).collect()"),
    ("lacked: a library's package is the project's", MODULES, "        nearest.iter().any(Module::may_be_the_projects)", "        !nearest.is_empty()"),
    ("lacked: the package over it all is asked, and not the nearest", MODULES, "        let mut held = over.map(|(over, _)| self.held(over));\n        let nearest = held.find(|held| !held.is_empty()).unwrap_or_default();", "        let held = over.map(|(over, _)| self.held(over));\n        let nearest = held.filter(|held| !held.is_empty()).last().unwrap_or_default();"),
    ("lacked: what a module of the project's imports is the project's", MODULES, "        if self.is_imported_there(module) {", "        if false {"),
    ("lacked: what a `*` import may give is said to come of it", WAYS, "            Some(\"*\") => \"may come\",", "            Some(\"*\") => \"comes\","),
    ("lacked: what a module's own `*` import would give it passes", WAYS, "            ways.gaps.extend(gaps.filter(|gap| gap.lacked.is_some()));", "            drop(gaps);"),
    ("lacked: a module's `*` import of one with such a `*` is not followed", WAYS, "            if otherwise || followed {", "            if otherwise {"),
    ("lacked: the last of two reasons is said", MEANT, "        whys.min()\n    }\n\n    /// Why one of `asked` may be what it takes", "        whys.max()\n    }\n\n    /// Why one of `asked` may be what it takes"),
    # Task 41: which variables are asked for a hint, and which comments for a reason.
    ("variables: `_` asked", VARIABLES, "name == \"_\" || ", ""),
    ("variables: a dunder asked", VARIABLES, "(name.len() > 4 && name.starts_with(\"__\") && name.ends_with(\"__\"))", "false"),
    ("variables: a private name of a class not asked", VARIABLES, "name.starts_with(\"__\") && name.ends_with(\"__\")", "name.starts_with(\"__\")"),
    ("variables: each binding asked", VARIABLES, "if variable.annotated || !variable.first {", "if variable.annotated {"),
    ("variables: one annotated elsewhere asked", VARIABLES, "if variable.annotated || !variable.first {", "if !variable.first {"),
    ("variables: Any is a hint", VARIABLES, "let vague = step.flag(\"refuseAny\") && is_any(annotation, facts);", "let vague = false;"),
    ("variables: Any is none where nobody asks", VARIABLES, "step.flag(\"refuseAny\") && is_any(annotation, facts)", "is_any(annotation, facts)"),
    ("variables: a type a call declares asked", VARIABLES, "if declares.is_some_and(|at| self.is(&self.declares, at, facts, file))\n            || ", "if "),
    ("variables: an enumeration's member asked", VARIABLES, "            || variable.class.is_some_and(is_known)\n", "            || variable.class.is_some_and(is_known) && false\n"),
    ("enumerations: a backport of `StrEnum` not known", VARIABLES, "let known = ENUMERATIONS.iter().chain(&BACKPORTS);", "let known = ENUMERATIONS.iter().chain(&BACKPORTS[..0]);"),
    ("enumerations: one that the rule names and nothing holds not known", VARIABLES, "on_its_word: (!names.is_empty()).then(|| OnItsWord {", "on_its_word: (!names.is_empty() && false).then(|| OnItsWord {"),
    ("enumerations: one that is held taken at the rule's word", VARIABLES, "            .filter(|name| is_taken_at_its_word(name, modules))\n", "            .filter(|name| is_taken_at_its_word(name, modules) || true)\n"),
    ("enumerations: a base that is one or another one asked", VARIABLES, "let names = [&self.known, names].concat();", "let names = [&self.known[..0], names].concat();"),
    ("enumerations: each name told of a class that one leads to", VARIABLES, "if !without.is_empty() && is_one_by(&without) {", "if !without.is_empty() && is_one_by(&without) && false {"),
    ("enumerations: a name that a class needs not told of", VARIABLES, "if !without.is_empty() && is_one_by(&without) {", "if !without.is_empty() {"),
    ("enumerations: what may be under one of the rule's not asked", VARIABLES, "self.under(names).of(file, at) == Extends::Yes;", "self.under(names).of(file, at) != Extends::No;"),
    ("enumerations: that the rule is taken at its word not said", JUDGE, "            .chain(rests::on_its_word(&named, &on_its_word))\n", ""),
    ("enumerations: one that no class is under not said", JUDGE, "            .map(|name| (name, 0))\n            .collect();", "            .map(|name| (name, 0))\n            .take(0)\n            .collect();"),
    ("enumerations: on the rule's word for one that is held", JUDGE, "                runs.any(|run| defined::is_taken_at_its_word(name, run))", "                runs.any(|run| defined::is_taken_at_its_word(name, run) || true)"),
    ("enumerations: what the rule is taken at its word for not on its entry", JUDGE, "        let_by.extend(on_its_word.clone());\n", ""),
    ("enumerations: a name that names nothing passes", JUDGE, "        let wanted = wanted.chain(in_options.iter().map(", "        let wanted = wanted.chain(in_options.iter().take(0).map("),
    ("enumerations: a name that nobody imports taken at its word", DEFINED, "        && prefixes(name).any(|over| modules.imports_module(over))\n", ""),
    ("enumerations: a name that its module has not taken at its word", DEFINED, "    found_of(name, modules) == 0\n        && !modules", "    !modules"),
    ("enumerations: a name whose package is not installed is a fault", DEFINED, "    if wanted.option.is_some() && is_taken_at_its_word(name, modules) {\n", "    if wanted.option.is_some() && is_taken_at_its_word(name, modules) && false {\n"),
    ("enumerations: a module that is not installed taken at its word", DEFINED, "        && !modules.imports_module(name)\n", ""),
    ("enumerations: what is held is not asked whether it is one", DEFINED, "        (Is::There(..) | Is::Unsaid(_), false) if wanted.option.is_some() => {", "        (Is::There(..) | Is::Unsaid(_), false) if wanted.option.is_some() && false => {"),
    ("enumerations: a class of the project's own is asked what it extends", DEFINED, "    if held.is_some_and(|(_, found)| is_ours(&found, modules)) {", "    if held.is_some_and(|(_, found)| is_ours(&found, modules) && false) {"),
    ("enumerations: a class that extends none passes", DEFINED, "        (Extends::Yes, _) => None,\n", "        (Extends::Yes | Extends::No, _) => None,\n"),
    ("enumerations: a class that is not known to be one passes", DEFINED, "        (Extends::Yes, _) => None,\n", "        (Extends::Yes | Extends::NotKnown, _) => None,\n"),
    ("enumerations: one that may be one or none told of nothing", DEFINED, "`{name}` may be more than one thing, and not each of them extends `enum.Enum`", "`{name}`"),
    ("enumerations: what to do of a value not said", DEFINED, "None => or_else(&why, \"take it out\"),", "None => or_else(&why, \"take it out\").replace(\"; take it out\", \"\"),"),
    ("enumerations: what a call gives taken at the rule's word", VARIABLES, "            declares.is_none_or(|at| self.is(&names.members, at, facts, file))\n", "            declares.is_none_or(|at| self.is(&names.members, at, facts, file) || true)\n"),
    ("enumerations: what `auto()` gives asked", VARIABLES, "const MEMBERS: [&str; 2] = [\"enum.auto\", \"enum.member\"];", "const MEMBERS: [&str; 2] = [\"enum.member\", \"enum.member\"];"),
    ("enumerations: what `member()` gives asked", VARIABLES, "const MEMBERS: [&str; 2] = [\"enum.auto\", \"enum.member\"];", "const MEMBERS: [&str; 2] = [\"enum.auto\", \"enum.auto\"];"),
    ("enumerations: where the chain above a class of theirs breaks not said", HERITAGE, "        self.breaks_above(waiting, &mut breaks);\n        let others", "        self.breaks_above(waiting.split_off(waiting.len()), &mut breaks);\n        let others"),
    ("enumerations: that a name of theirs is a value not said", HERITAGE, "let others = base.others.iter().filter(|other| self.is_not_read(other));", "let others = base.others.iter().filter(|other| self.is_not_read(other) && false);"),
    ("enumerations: to be declared missing", DEFINED, "let may_declare = wanted.option.is_none().then_some(&*declared);", "let may_declare = Some(&*declared);"),
    ("enumerations: a name told as the step's own argument", DEFINED, "        |option| words.with_list(step, option, &[name]),", "        |_| words.called(step, &[name]),"),
    ("enumerations: no name given is no fault", PLAN, "(OptionKind::Names(_), Some(Value::Array(names))) if !names.is_empty() => {", "(OptionKind::Names(_), Some(Value::Array(names))) => {"),
    ("enumerations: what is no dotted name is read", PLAN, "                if let Some(not) = names.iter().find(is_none) {", "                if let Some(not) = names.iter().take(0).find(is_none) {"),
    ("enumerations: read on functions too", PLAN, "        takes: OptionKind::Names(NameKind::Class),\n        subjects: Some(&[\"variables\"]),", "        takes: OptionKind::Names(NameKind::Class),\n        subjects: None,"),
    ("enumerations: the names not in the rule's sentence", PLAN, "                            format!(\"{} {}\", words(name), names.join(\", \"))", "                            drop(names);\n                            words(name)"),
    ("variables: a member of one of the project's asked", HERITAGE, "let above = base.ours.iter().flat_map(|class| {", "let above = base.ours.iter().take(0).flat_map(|class| {"),
    ("variables: the backported types asked", VARIABLES, "[of(&DECLARES), of(&ENUMERATIONS), backported.collect()].concat();", "[of(&DECLARES), of(&ENUMERATIONS)].concat();"),
    ("variables: an enumeration that a call makes asked", VARIABLES, "[of(&DECLARES), of(&ENUMERATIONS), backported.collect()].concat();", "[of(&DECLARES), backported.collect()].concat();"),
    ("variables: the member of what may be an enumeration not asked", VARIABLES, "self.enumerations.of(file, at) == Extends::Yes;", "self.enumerations.of(file, at) != Extends::No;"),
    # Bases (plan 1235, task 3): what each may be, and what a class is by them.
    ("heritage: one of the things that a base may be is enough", HERITAGE, "above.iter().all(|above| above.does)", "above.iter().any(|above| above.does)"),
    ("heritage: what else a base may be is left out", HERITAGE, "above.chain(others).collect();", "above.collect();\n        drop(others);"),
    ("heritage: a base that may be nothing extends", HERITAGE, "does: is_one && ", "does: "),
    ("heritage: a base that may be one of the names is none", HERITAGE, "            may: base.it\n                || above", "            may: above"),
    ("heritage: a base that may be anything is none", HERITAGE, "                may: self.is_not_read(other),", "                may: false,"),
    ("heritage: a base that is not known to extend does not", HERITAGE, "                || above.iter().any(|above| above.may)\n", ""),
    ("heritage: a class is a base of its own", HERITAGE, "is_none_or(|((_, at), _)| each < at)", "is_none_or(|((_, at), _)| each <= at)"),
    ("heritage: a class's own name is no class above it", HERITAGE, "is_none_or(|((_, at), _)| each < at)", "is_none_or(|_| false)"),
    ("heritage: the last base alone", HERITAGE, "climbed.does |= said", "climbed.does = said"),
    ("heritage: a base that no name says is none", HERITAGE, "climbed.may |= said.is_none_or(", "climbed.may |= said.is_some_and("),
    # `extend` (plan 1235, task 5): whom a rule's names are, what each base may lead to, and what is said of one that is not known.
    ("extend: a class asked for that is met by its own definition extends nothing", HERITAGE, "does: above.does || named.is_some_and(Option::is_none),", "does: above.does,"),
    ("extend: one that may be asked for is asked for", HERITAGE, "named.is_some_and(Option::is_none)", "named.is_some()"),
    ("extend: one that may be asked for is not", HERITAGE, "may: above.may || named.is_some(),", "may: above.may,"),
    ("extend: a name that may be one of two is each of them", HERITAGE, "let is_one = ends.others.is_empty() && ends.ours.len() == 1;", "let is_one = true;"),
    ("extend: a name that may be something else is the class for certain", HERITAGE, "let is_one = ends.others.is_empty() && ends.ours.len() == 1;", "let is_one = ends.ours.len() == 1;"),
    ("extend: who is under each of two classes that a name may be is not known", HERITAGE, "        climbed.does |= either.any(|ends| ends.iter().all(under));\n", ""),
    ("extend: who is under one of two classes that a name may be is under it", HERITAGE, "ends.iter().all(under)", "ends.iter().any(under)"),
    ("extend: a base that may be asked for is, where nothing more is said", HERITAGE, "is_one && !base.open", "is_one"),
    ("extend: the class's own name in its base is the class", HERITAGE, "        if self.named.contains_key(&own) {", "        if false && self.named.contains_key(&own) {"),
    ("extend: a class of a lower rank leads to one of a higher", HERITAGE, "rank_of(other, &self.modules) >= self.rank", "true"),
    ("extend: a class leads to none of its own rank", HERITAGE, "rank_of(other, &self.modules) >= self.rank", "rank_of(other, &self.modules) > self.rank"),
    ("extend: the highest rank of what the names are", HERITAGE, "each.min().unwrap_or(Rank::Project)", "each.max().unwrap_or(Rank::Project)"),
    ("extend: whose a name is, is decided before a package's source is read", HERITAGE, "let lowest = lowest_of(names, &read);", "let lowest = lowest_of(names, modules);"),
    ("extend: what a class asked for is under may extend it", HERITAGE, " && !self.over.others.contains(other)", ""),
    ("extend: a class asked for, and one that it extends, may extend it", HERITAGE, "climbed.does || !self.over.classes.contains(class);", "true;"),
    ("extend: a value that two calls give is one", HERITAGE, "given.filter(|given| given.qualname == **of).count() == 1", "given.filter(|given| given.qualname == **of).count() > 0"),
    ("extend: what a module that is not read gives is one thing", HERITAGE, "Other::Unread(_) | Other::Local { .. } | Other::TooMany => false,", "Other::Unread(_) => true,\n            Other::Local { .. } | Other::TooMany => false,"),
    ("extend: one of what a base may be is it for certain", HERITAGE, "if base.ours.len() + base.others.len() == 1 {", "if true {"),
    ("extend: what is over one of the names is over each, of classes", HERITAGE, "self.classes.retain(|class| other.classes.contains(class));", ""),
    ("extend: one of two definitions is the class asked for", HERITAGE, "let (Some((at, def)), None) = (of_the_name.next(), of_the_name.next()) else {", "let (Some((at, def)), _) = (of_the_name.next(), of_the_name.next()) else {"),
    ("extend: a class that a name may be is it for certain", HERITAGE, "certain.push(ends.ours.first().filter(|_| is_one).cloned());", "certain.push(ends.ours.first().cloned());"),
    ("extend: what is over one of the names is over each", HERITAGE, "self.others.retain(|each| other.others.contains(each));", "drop(other);"),
    ("extend: the name that settles it not said", HERITAGE, "                    name_it: by_name.clone(),\n", "                    name_it: None,\n"),
    ("extend: a name that settles nothing said", HERITAGE, "(named == meant.it_or_ours(&self.of_no_name)).then(|| whole.clone())", "(true || named == meant.it_or_ours(&self.of_no_name)).then(|| whole.clone())"),
    ("extend: what settles a break in a package is a name of its own", HERITAGE, "                below.base.clone()\n", "                self.in_whole(name.as_ref(), &facts, &meant)\n"),
    ("extend: what to do is said for another class than the cause", JUDGE, "            cause.advice.clone_from(&waits.first.2);\n", ""),
    ("extend: which classes wait not said", JUDGE, "waits.each.values().take(2);", "waits.each.values().take(1);"),
    ("extend: a builtin by its bare name is a package's", HERITAGE, "of_builtins.is_some() || !name.contains('.') && builtins.contains(&**name)", "of_builtins.is_some()"),
    ("extend: a builtin by its module is the standard library's", HERITAGE, "of_builtins.is_some() || !name.contains('.')", "!name.contains('.')"),
    ("extend: what a finder may serve is a package's", HERITAGE, "Found::Declined { .. } => Rank::Project,", "Found::Declined { .. } => Rank::Installed,"),
    ("extend: a module of the project's that is not found is a package's", HERITAGE, "        Some(_) => Rank::Project,\n        None => Rank::Installed,", "        Some(_) => Rank::Installed,\n        None => Rank::Installed,"),
    ("extend: a package that is not installed is the project's", HERITAGE, "        Some(_) => Rank::Project,\n        None => Rank::Installed,", "        Some(_) => Rank::Project,\n        None => Rank::Project,"),
    ("extend: the standard library is a package", HERITAGE, "Some(ModuleOrigin::Stdlib) => Rank::Stdlib,", "Some(ModuleOrigin::Stdlib) => Rank::Installed,"),
    ("extend: an installed package is the project's", HERITAGE, "Some(ModuleOrigin::ThirdParty) => Rank::Installed,", "Some(ModuleOrigin::ThirdParty) => Rank::Project,"),
    ("extend: a break told where the class is known", HERITAGE, "            if open && met.insert(class.clone()) {", "            if met.insert(class.clone()) {"),
    ("extend: a base that cannot lead there said to break", HERITAGE, "            if !said.may {\n                continue;\n            }\n", ""),
    ("extend: a break of a base that cannot lead there", HERITAGE, "leading.filter(|other| self.is_not_read(other));", "leading.filter(|_| true);"),
    ("extend: a base that is no name not said", HERITAGE, "why: format!(\"{} is no name\", base_of(written)),", "why: format!(\"{} may be more than one thing\", base_of(written)),"),
    ("extend: a break above not climbed to", HERITAGE, "            waiting.extend(open.into_iter().map(|above| (above, needs.clone())));\n", "            drop((open, needs));\n"),
    ("extend: why the bases part not said", HERITAGE, "let whys = meant.why_it_parts(&self.asked).into_iter();", "let whys = None::<String>.into_iter();"),
    ("extend: why the rule's own name parts not said", HERITAGE, "whys.chain(perhaps.map(|why| why.to_string())).min()", "whys.min()"),
    ("extend: a value's cause at the class that needs it", HERITAGE, "                if let Some(given) = given {", "                if let Some(given) = given.filter(|_| false) {"),
    ("extend: a value's name not told", HERITAGE, "let name_it = of_all.is_some().then_some(full);", "let name_it = false.then_some(full);"),
    ("extend: why a base's module is not found not said", HERITAGE, "                let why = why.map_or(String::new(), |why| format!(\": {why}\"));", "                let why = why.map_or(String::new(), |_| String::new());"),
    ("extend: why a module of the project's is not read not said", HERITAGE, "                let why = match meant.why_not_found(module) {", "                let why = match meant.why_not_found(module).filter(|_| false) {"),
    ("extend: why the module of a name of the project's is not found not said", HERITAGE, "let why = match meant.why_not_found(&full) {", "let why = match meant.why_not_found(&full).filter(|_| false) {"),
    ("extend: what is taken of a value not told", WALK_OF_NAMES, "                of: of.clone(),\n                taken: with(taken, part),\n            },\n            Else::Local", "                of: of.clone(),\n                taken: taken.clone(),\n            },\n            Else::Local"),
    ("extend: what is taken of an outside name not told", WALK_OF_NAMES, "Else::Named(name) => Else::Named(with(name, part)),", "Else::Named(name) => Else::Named(name.clone()),"),
    ("extend: more things told than there are to tell", WALK_OF_NAMES, "const MOST_TOLD: usize = 16;", "const MOST_TOLD: usize = 17;"),
    ("extend: that a base may be many things not said", MEANT, "            if said.others.many {", "            if false && said.others.many {"),
    ("extend: what is taken of many things is one thing", WALK_OF_NAMES, "                            many: before.others.many,\n", "                            many: false,\n"),
    ("extend: a value told by what it is given", WALK_OF_NAMES, "                each.others = Few::default();\n                each.others.add([here()]);\n", ""),
    ("extend: a builtin told as the file's own", WALK_OF_NAMES, "(leads.value || !builtins.contains(&**first))", "true"),
    ("extend: what a class of the project's does not define is nothing", WALK_OF_NAMES, "let not_there = not_there.filter(|within| !ours.contains(within));", "let not_there = not_there.filter(|_| false);"),
    ("extend: a function's own name told as the file's", WALK_OF_NAMES, "Node::Read { told, .. } if told.is_inner => Else::Local {", "Node::Read { told, .. } if told.is_inner && false => Else::Local {"),
    ("extend: the builtin that a name may be not told", WALK_OF_NAMES, "            if way.may_be_the_builtin() && each.other {", "            if false && way.may_be_the_builtin() && each.other {"),
    ("extend: the builtin told where it is itself asked for", WALK_OF_NAMES, "            if way.may_be_the_builtin() && each.other {", "            if way.may_be_the_builtin() {"),
    ("extend: a name's own statement told as the builtin", WAYS, "self.to.is_its_own() && self.stand == Stand::ASIDE", "self.to.is_its_own()"),
    ("extend: what an import is assigned too told as the builtin", WAYS, "self.to.is_its_own() && self.stand == Stand::ASIDE", "self.stand == Stand::ASIDE"),
    ("extend: what is taken of that builtin not told", WALK_OF_NAMES, "Else::Perhaps(name) => Else::Perhaps(with(name, part)),", "Else::Perhaps(name) => Else::Perhaps(name.clone()),"),
    ("extend: that builtin counts against what the name is given", HERITAGE, ".partition(|other| matches!(other, Other::Perhaps(_)));", ".partition(|_| false);"),
    ("extend: that builtin is none that a class may be under", HERITAGE, "                || perhaps.any(|perhaps| perhaps.may),", "                || perhaps.any(|_| false),"),
    ("extend: what that builtin extends not known", HERITAGE, "        Other::Named(name) | Other::Perhaps(name) => of_python(name, modules),", "        Other::Named(name) => of_python(name, modules),"),
    ("extend: that builtin is the project's", HERITAGE, "    let (Other::Named(name) | Other::Perhaps(name)) = other else {", "    let Other::Named(name) = other else {"),
    ("extend: what else a base may be, that counts for nothing", WALK_OF_NAMES, "        if stand.counts {\n            self.ours.extend(other.ours.iter().cloned());", "        if true {\n            self.ours.extend(other.ours.iter().cloned());"),
    ("extend: a project module that is not read told as a name", WALK_OF_NAMES, "Lies::Unread(module) => Else::Unread(module.clone()),", "Lies::Unread(_) => Else::Named(name.clone()),"),
    ("extend: what no way tells is nothing", MEANT, "        if untold && found.others.is_empty() {", "        if false && untold && found.others.is_empty() {"),
    ("extend: that it may be asked for and nothing more is a yes", MEANT, "found.open |= !certain && said.may_be();", "found.open |= false;"),
    ("extend: a reason of one of several of the project's own not followed", REASONS, "said.may_be() || said.ours.len() > 1", "said.may_be()"),
    ("extend: the reason of what parts one from another class not said", REASONS, "let is_another = of.other || of.module || !of.ours.is_empty();", "let is_another = of.other || of.module;"),
    ("extend: the reason of what parts a class from what else it is not said", REASONS, "if said.other || said.module || !said.ours.is_empty() {", "if said.other || said.module {"),
    ("extend: the reason of what a part is taken of not followed", REASONS, "let left = self.left(goal, part).or(nothing);", "let left = self.left(goal, part);"),
    ("extend: what every class extends asked for", JUDGE, "        if heritage.asks_for_every_class() {", "        if heritage.asks_for_every_class() && false {"),
    ("extend: a file that is not read extends none", JUDGE, "            What::Unread => true,\n            What::Class(_, at)", "            What::Unread => false,\n            What::Class(_, at)"),
    ("extend: a class not known passed over", JUDGE, "        if self.judge(at, element.file) != Extends::NotKnown {", "        if true || self.judge(at, element.file) != Extends::NotKnown {"),
    ("extend: what was not asked all extends none", JUDGE, "Extends::No if self.heritage.ran_out().is_some() => Extends::NotKnown,", "Extends::No if self.heritage.ran_out().is_some() => Extends::No,"),
    ("extend: what to name beside not said", JUDGE, "            or_else(&said, &name_it)\n", "            said.clone()\n"),
    ("extend: that the classes can be left out not said", JUDGE, "            &format!(\"leave the classes that wait on it out with `{leave_out}(…)`\"),", "            &format!(\"correct it\"),"),
    ("extend: a needed cause said at each class that needs it", JUDGE, "        if !is_there {\n            self.needed", "        if false && !is_there {\n            self.needed"),
    ("extend: a cause at its statement said at a class", JUDGE, "        if !is_there {\n            self.needed", "        if true {\n            self.needed"),
    ("extend: the classes that wait not counted", JUDGE, "        waits.each.insert(element.nth, full);\n", "        waits.each.insert(0, full);\n"),
    ("extend: the classes that wait in the other runs not counted", JUDGE, "                known.each.extend(waits.each);\n", ""),
    ("extend: the first class that waits of the first run alone", JUDGE, "                known.first = waits.first.min(known.first.clone());\n", ""),
    ("extend: the names under extend not said where it keeps none", NOTHING_KEPT, "\"extend\" => \"extends\",", "\"extend\" => \"calls\","),
    ("extend: a function asked for", DEFINED, "!defined.is_empty() && is_a_function {", "false && !defined.is_empty() && is_a_function {"),
    ("extend: a value that is a function too is one", DEFINED, "meant.valued() == Valued::No && !defined.is_empty()", "!defined.is_empty()"),
    ("extend: what is a class too is a function", DEFINED, "of_the_name.all(|def| matches!(def.kind, DefKind::Function { .. }))", "of_the_name.any(|def| matches!(def.kind, DefKind::Function { .. }))"),
    ("extend: a function told as what a module defines", DEFINED, "let fits = !wanted.extended || matches!(def.kind, DefKind::Class { .. });", "let fits = true;"),
    ("extend: a module said to be called", DEFINED, "            \"no class extends\"\n", "            \"nothing calls\"\n"),
    ("extend: written after should", PLAN, "            RuleStep::Should => kind = Kind::Condition,\n            RuleStep::That => kind = Kind::Filter,\n", "            RuleStep::Should | RuleStep::That => kind = Kind::Filter,\n"),
    # The same word as a condition (plan 1235, task 8).
    ("asserted: after a second that a word still asserts", PLAN, "            RuleStep::Should => kind = Kind::Condition,\n            RuleStep::That => kind = Kind::Filter,\n", "            RuleStep::Should => kind = Kind::Condition,\n            RuleStep::That => {}\n"),
    ("asserted: a function of the author's takes the kind of its phase", PLAN, "defs.count() > 1 && !matches!(step.args, PyArgs::Written(_))", "defs.count() > 1"),
    ("asserted: a word that only filters asserts after should", PLAN, "defs.count() > 1 && !matches!(step.args, PyArgs::Written(_))", "defs.count() > 0 && !matches!(step.args, PyArgs::Written(_))"),
    ("asserted: the advice to name the unread base too", JUDGE, "        let name_it = name_it.filter(|_| !self.asserts);\n", ""),
    ("asserted: how many classes wait is not said", JUDGE, "        say_who_waits(&mut causes, &asked_waiting);\n", ""),
    ("asserted: the classes of the runs before that wait are not counted", JUDGE, "            wait_too(&mut asked_waiting, said.waiting);\n", "            asked_waiting = said.waiting;\n"),
    ("asserted: the classes that wait on the conditions before are not counted", JUDGE, "            wait_too(&mut said.waiting, judged.waiting);\n", "            said.waiting = judged.waiting;\n"),
    ("asserted: a name that a class extends is not known to be there", JUDGE, "                        Extends::Yes => judged.used.extend(the_one_name(condition).cloned()),\n", "                        Extends::Yes => {}\n"),
    ("asserted: a name is asked of the class with what holds it", JUDGE, "!pattern.is_match(&def.name)", "!pattern.is_match(&def.qualname)"),
    ("asserted: a name that matches is found", JUDGE, "!pattern.is_match(&def.name)", "pattern.is_match(&def.name)"),
    # The sources of a package and of the standard library, read for a rule about a class of theirs (plan 1235, task 6).
    ("sources: a package's class asked for, and no package's source read", HERITAGE, "Rank::Installed => modules.reading(Reads::Installed),", "Rank::Installed => modules.reading(Reads::Project),"),
    ("sources: a class of Python's own asked for, and its source not read", HERITAGE, "                _ => modules.reading_all(),", "                _ => modules.reading(Reads::Installed),"),
    ("sources: a class of the project's asked for, and a package's source read", HERITAGE, "(Rank::Project, modules.reading(Reads::Project));", "(Rank::Project, modules.reading(Reads::Installed));"),
    ("sources: where Python's own are read a package's is not", MODULES, "self >= Reads::Installed,", "self == Reads::Installed,"),
    ("sources: where a package's are read Python's own are", MODULES, "self >= Reads::Stdlib,", "self >= Reads::Installed,"),
    ("sources: a module that Python holds frozen has none", MODULES, "if found != Found::Frozen || self.reads < Reads::Stdlib {", "if true {"),
    # What the interpreter says of the classes that no source does (plan 1235, task 7).
    ("compiled: asked where nothing outside the project is read", COMPILED, "    if !modules.asks_python() {\n        return None;\n    }\n", ""),
    ("compiled: a name that is no builtin is a thing of theirs", COMPILED, "name.contains('.') || builtins.contains(name)", "true"),
    ("compiled: `builtins.X` is not asked of", COMPILED, "name.contains('.') || builtins.contains(name)", "builtins.contains(name)"),
    ("compiled: a module of the project's before Python's is Python's", COMPILED, "Some(ModuleOrigin::Stdlib),\n", "Some(ModuleOrigin::Stdlib) || true,\n"),
    ("compiled: what every module has beside is no class of it", COMPILED, "            None if last.starts_with(\"__\") => None,\n", ""),
    ("compiled: a module that cannot be imported has none of the name", COMPILED, "Compiled::NotImported(why) => Some(OfPython::NotImported(module, why)),", "Compiled::NotImported(_) => Some(OfPython::Another),"),
    ("compiled: a `*` gives a name that begins with `_`", COMPILED, "Some(!first.starts_with('_')),", "Some(true),"),
    ("compiled: a `*` may give a builtin that the module has not", COMPILED, "        OfPython::Another if is_a_builtin_class() => Some(false),\n", ""),
    ("compiled: a `*` gives nothing that is no class", COMPILED, "        OfPython::Another if is_a_builtin_class() => Some(false),", "        OfPython::Another => Some(false),"),
    ("compiled: a class that a `*` gives may be another", WAYS, "            always |= said == Binds::Yes && binds == Binds::Unknown;\n", ""),
    ("compiled: a `*` of one is not asked what it gives", WAYS, "let said = self.or_as_python_says(binds, &module, first);", "let said = binds;"),
    ("compiled: a `*` of one, by a module that takes all of it, is not asked", WAYS, "match self.or_as_python_says(binds, &from, first) {", "match binds {"),
    ("compiled: a builtin's name beside a `*` is the module's alone", WALK_OF_NAMES, "            && !builtins.contains(&**first)\n", ""),
    ("compiled: a base that is `typing.NamedTuple` is no class", COMPILED, "        (\"typing\" | \"typing_extensions\", \"NamedTuple\") => Some(\"tuple\"),\n", ""),
    ("compiled: a base that is `typing.TypedDict` is no class", COMPILED, "        (\"typing\" | \"typing_extensions\", \"TypedDict\") => Some(\"dict\"),\n", ""),
    ("compiled: a function of another's of that name is a base", COMPILED, "        (\"typing\" | \"typing_extensions\", \"NamedTuple\") => Some(\"tuple\"),", "        (_, \"NamedTuple\") => Some(\"tuple\"),"),
    ("compiled: a class that is one of two asked for is it", HERITAGE, "                if ends.ours.is_empty() && ends.others.len() == 1 {", "                if true {"),
    ("compiled: a class asked for may be another", HERITAGE, "                if ends.ours.is_empty() && ends.others.len() == 1 {", "                if false {"),
    ("compiled: that the name may be another is not said", HERITAGE, "named.map(|(_, name)| (name, None)).or(compiled)?;", "named.map(|(_, name)| (name, None::<&String>))?;\n                    drop(compiled);"),
    ("compiled: that what a class of theirs extends may be the rule's is not said", HERITAGE, "each.find_map(|(at, class)| {", "each.next().and_then(|(at, class)| {"),
    ("compiled: which class of theirs may be the rule's is not said", HERITAGE, "(at > 0).then_some(class);", "None.filter(|_: &&String| at > 0);"),
    ("compiled: a class of theirs extends what may be asked for", HERITAGE, "does: asked.iter().any(|perhaps| perhaps.is_none()),", "does: !asked.is_empty(),"),
    ("compiled: a class of theirs that may be under it is not", HERITAGE, "            may: !asked.is_empty(),", "            may: false,"),
    ("compiled: what is no class of theirs is a base", HERITAGE, "            Some(OfPython::Another) => None,", "            Some(OfPython::Another) => Some(Climbed { does: false, may: true }),"),
    ("compiled: a class of theirs that may be asked for is said not to be read", HERITAGE, "matches!(said, Some(OfPython::NotImported(..)) | None) && self", "drop(said);\n        self"),
    ("compiled: why a module is not imported not said", HERITAGE, "        if let Some(OfPython::NotImported(module, why)) = of_python(name, &self.modules) {", "        if let (Some(OfPython::NotImported(module, why)), false) = (of_python(name, &self.modules), true) {"),
    ("compiled: one of theirs that is no class asked for", DEFINED, "    (ends.ours.is_empty() && is_none).then_some(NO_CLASS)", "    (false && ends.ours.is_empty() && is_none).then_some(NO_CLASS)"),
    ("compiled: what may be a class of the project's is none of theirs", DEFINED, "    (ends.ours.is_empty() && is_none).then_some(NO_CLASS)", "    is_none.then_some(NO_CLASS)"),
    ("compiled: what may be a class of theirs is none", DEFINED, "others.all(|other| other == Some(OfPython::Another));", "others.any(|other| other == Some(OfPython::Another));"),
    ("compiled: a builtin that is no class asked for", DEFINED, "        if let Some(nothing) = under_nothing(wanted, modules) {\n            return nothing;\n        }\n        let as_far", "        let as_far"),
    ("compiled: a rule whose host does not say them is judged", REQUEST, "plan::asks_what_classes_extend(plan).then_some(", "(plan::asks_what_classes_extend(plan) && false).then_some("),
    ("compiled: a class with nothing above it, not even itself", REQUEST, "class if class.is_empty() => Err(", "class if class.is_empty() && false => Err("),
    ("compiled: a rule after another interpreter's is judged by that one's word", JUDGE, "            kept.memos.iter_mut().for_each(Memo::forget_the_compiled);\n", ""),
    ("compiled: each such rule is judged on runs of its own", JUDGE, "        compiled_classes: std::collections::BTreeMap::new(),\n", ""),
    ("sources: a frozen module by an `import` has none", MODULES, "            .resolve_in(order, file, import.level, module, name);\n        self.with_the_source(resolution)", "            .resolve_in(order, file, import.level, module, name);\n        resolution"),
    ("sources: a frozen module by an import of a module of the project's has none", BINDINGS, "        self.with_the_source(resolution)", "        resolution"),
    ("sources: a dotted name of a frozen module's has none", WALK_OF_NAMES, "let find = |name: &str| self.modules.found(name, self.order);", "let find = |name: &str| self.modules.resolver.find_in(name, self.order);"),
    ("sources: a finding stands in a package", HERITAGE, "let is_ours = self.is_ours(file);", "let is_ours = true;"),
    ("sources: a value's cause stands in a package", HERITAGE, "                    if !self.is_ours(path) {", "                    if false {"),
    ("sources: a base of a package's class told as the project's own class's", HERITAGE, "            Some(module) if !is_ours => {", "            Some(module) if false => {"),
    ("sources: a break in a package needed by its own class", HERITAGE, "        } else {\n            below.at\n        };", "        } else {\n            (file.clone(), def.line, def.qualname.clone())\n        };"),
    ("sources: why a module that Python was built with says nothing not said", HERITAGE, "Found::Builtin | Found::Frozen => \"is compiled into Python, and has no source\",", "Found::Builtin | Found::Frozen => return None,"),
    ("sources: a source that is not read is compiled", HERITAGE, "path.extension().is_some_and(|end| end == \"py\")", "path.extension().is_none()"),
    ("sources: why a compiled module says nothing not said", HERITAGE, "Found::File { .. } => \"is compiled, and has no source\",", "Found::File { .. } => return None,"),
    ("sources: why Python's own without its source says nothing not said", HERITAGE, "Found::Stdlib => \"is Python's own, and no folder of its path has the source\",", "Found::Stdlib => return None,"),
    ("sources: a package that is not installed without what to do", HERITAGE, "(_, None) if is_a_packages => or_else(&why, INSTALL_IT),", "(_, None) if is_a_packages && false => or_else(&why, INSTALL_IT),"),
    ("sources: a module of the project's that is not read is to be installed", HERITAGE, "(_, None) if is_a_packages => or_else(&why, INSTALL_IT),", "(_, None) => or_else(&why, INSTALL_IT),"),
    ("extend, of a star: a name that only one gives is this file's too", WALK_OF_NAMES, "            if of_a_star && way.to.is_its_own() {", "            if false && of_a_star && way.to.is_its_own() {"),
    ("extend, of a star: a name that a function of the module sets is one's alone", WALK_OF_NAMES, "            && facts.is_some_and(|facts| !is_set_elsewhere(facts, first))\n", ""),
    ("extend, of a star: a name that none gives is one's", WALK_OF_NAMES, "way.stand.counts && !way.to.is_its_own()", "true || way.stand.counts"),
    ("extend, of a star: what another module has by one is that module's to say", WALK_OF_NAMES, "            if leads.starred.is_empty() {\n", "            if true {\n"),
    ("extend, of a star: what another module has by one is nothing", WALK_OF_NAMES, "            self.is_else(&mut said, starred);\n", ""),
    ("extend, of a star: what a module binds itself is one's", WAYS, "let is_from_anywhere = binds(first) || binds(\"__getattr__\") || is_past;", "let is_from_anywhere = binds(\"__getattr__\") || is_past;"),
    ("extend, of a star: what a module serves is one's", WAYS, "let is_from_anywhere = binds(first) || binds(\"__getattr__\") || is_past;", "let is_from_anywhere = binds(first) || is_past;"),
    ("extend, of a star: one past the top-level package gives nothing", WAYS, "                is_from_anywhere = true;\n", ""),
    ("extend, of a star: one that is found and not read gives nothing", WAYS, "!is_from_anywhere && unread.iter().all(|(_, followed)| !followed)", "!is_from_anywhere"),
    ("extend, of a star: why a base past the top-level package is not known is not said", MEANT, "gap.module.is_empty() || prefixes(name)", "prefixes(name)"),
    ("ours: a class of the project's own is another thing", WALK_OF_NAMES, "self.asks == Asks::ItOrOurs && !leads.defined.is_empty();", "false;"),
    ("ours: what a class of the project's own holds is not asked", WALK_OF_NAMES, "self.left(goal, part).or(nothing)", "self.left(goal, part)"),
    ("ours: a class that does not hold the name is passed over", WALK_OF_NAMES, "other: before.other || ours.len() < before.ours.len(),", "other: before.other,"),
    ("ours: a definition that nothing else gives is anything", WALK_OF_NAMES, "let alone = is_ours\n", "let alone = false && is_ours\n"),
    ("ours: a definition beside an alias of the name is what the name may be", WALK_OF_NAMES, "is_ours && way.to.is_its_own() && way.stand == Stand::SURE", "is_ours && way.to.is_its_own() && !way.stand.doubted"),
    ("ours: what an import overrules is what the name may be", WALK_OF_NAMES, "        if stand.counts {\n            self.ours", "        if true {\n            self.ours"),
    ("ours: what no source says is none of the names for certain", MEANT, "untold |= said.module || !is_told || ", "untold |= said.module || "),
    ("ours: a module is no other thing", MEANT, "untold |= said.module || !is_told || ", "untold |= !is_told || "),
    ("variables: one with a hint not found", VARIABLES, "    let annotated = variable.annotation.is_some();", "    let annotated = false;"),
    ("variables: an option of functions read", PLAN, "    options_read_on(subject, def, &args, words)?;\n", ""),
    ("variables: a name annotated nowhere else", FACTS, "variable.annotated = annotated.contains(&name);", "variable.annotated = variable.annotation.is_some();"),
    ("variables: every binding the first", FACTS, "variable.first = met.insert(name);", "met.insert(name);\n        variable.first = true;"),
    ("variables: one class's names are another's", FACTS, "(variable.class, variable.name.clone());", "(variable.class.map(|_| 0), variable.name.clone());"),
    ("variables: a module's name in a class is the class's", FACTS, "class: class.filter(|_| field),", "class,"),
    ("variables: what makes an annotated one not read", FACTS, "            (Stmt::AnnAssign(assign), _) => self.made_by(assign.value.as_deref()),\n", ""),
    ("comments: every one a type ignore", JUDGE, "matches!(what, What::Comment(comment) if comment.kind == CommentKind::TypeIgnore)", "matches!(what, What::Comment(_))"),
    ("comments: none found", COMMENTS, "(!has).then(||", "(!has && false).then(||"),
    ("comments: pyright's not read", COMMENTS, "[\"type\", \"pyright\", \"ty\", \"pyrefly\"]", "[\"type\", \"type\", \"ty\", \"pyrefly\"]"),
    ("comments: only where one begins", COMMENTS, "parts(comment).any(|part| past_type_ignore(part).is_some())", "parts(comment).take(1).any(|part| past_type_ignore(part).is_some())"),
    ("comments: a linter's codes are a reason", COMMENTS, "return Some(past_linter_codes(rest));", "return Some(rest);"),
    ("comments: the first part alone holds a reason", COMMENTS, "parts(comment).any(says_something)", "parts(comment).take(1).any(says_something)"),
    ("comments: one instruction alone taken off", COMMENTS, "            Some(rest) => part = rest,\n", "            Some(rest) => return rest.contains(char::is_alphanumeric),\n"),
    # A project's runs of pytest in one request (plan 0686, task 97).
    ("runs: a file is its shortest run's", JUDGE, ".max_by_key(|&(depth, at)| (depth, std::cmp::Reverse(at)))", ".min_by_key(|&(depth, at)| (depth, std::cmp::Reverse(at)))"),
    ("runs: every run judges every file", JUDGE, "            .filter(|element| run.judges(element.place))\n", ""),
    ("runs: what an earlier run said is said again", JUDGE, "                if !violations[..said_before].contains(&violation) {", "                if true {"),
    ("runs: a run judged with the shared roots alone", JUDGE, "resolver: resolver(each_once(shared.iter().chain(&run.roots))),", "resolver: resolver(each_once(shared.iter())),"),
    ("runs: a run judged with every run's roots", JUDGE, "resolver: resolver(each_once(shared.iter().chain(&run.roots))),", "resolver: resolver(each_once(every.iter())),"),
    ("runs: the walk reads the shared roots alone", JUDGE, "held.project(cwd, &rule.project, &every, version)?;", "held.project(cwd, &rule.project, shared, version)?;"),
    ("runs: a file no run holds is passed over", JUDGE, "            let Some(run) = Self::owner(&folders, &path) else {\n                return Err(", "            let Some(run) = Self::owner(&folders, &path).or(Some(0)) else {\n                return Err("),
    ("runs: what another run holds asks for a root", MODULES, "            .filter(|(_, resolver)| !resolver.found_in_any(name).is_empty())", "            .filter(|_| false)"),
    ("runs: the selection in run order", JUDGE, "        selected.sort_by_key(|(element, _)| owners.position(&element.file.absolute));\n", ""),
    ("runs: the declaration not carried", JUDGE, "            said[\"declared\"] = declared.clone();", "            let _ = declared;"),
    ("runs: a request's runs not read", REQUEST, "    Ok(Some(read))\n}", "    let _ = read;\n    Ok(None)\n}"),
    ("runs: a file judged in its own run alone", JUDGE, '.is_some_and(|(owner, also)| *owner == self.at || also.contains(&self.at))', '.is_some_and(|(owner, _)| *owner == self.at)'),
    ("runs: an element examined in each run that selects it", JUDGE, "        examined.dedup();\n", ""),
    # As it was until bug 0960: what only a run that collects the file selects was judged, and not counted.
    ("runs: an element examined in the run that owns its file alone", JUDGE, "        self.told_of(project, (runs, owners), picked, &answers)\n", "        let own = picked.iter().enumerate().map(|(at, run)| run.selected.iter().filter(|e| owners.places.get(e.place).is_some_and(|(owner, _)| *owner == at)).count()).sum::<usize>();\n        self.told_of(project, (runs, owners), picked, &answers).and_then(|mut told| { if let Some(evidence) = &mut told.evidence { evidence.examined = counted(own)?; } Ok(told) })\n"),
    ("runs: the elements of a file examined as one", JUDGE, "let nth = elements.len();", "let nth = place;"),
    ("runs: a finding two runs give said twice", JUDGE, "if !violations[..said_before].contains(&violation) {", "if !(violation.file.is_empty() && violations[..said_before].contains(&violation)) {"),
    ("runs: a file judged in its own run alone, the law", JUDGE, "folder.is_some_and(|folder| {", "folder.is_some_and(|folder| false && {"),
    ("runs: a root that holds a member collects it", JUDGE, ".any(|root| root.starts_with(&folder) && path.starts_with(root))", ".any(|root| path.starts_with(root))"),
    ("terminal: a path shown from the project's folder wherever its reader stands", JUDGE, "        Some(Value::String(from)) if std::path::Path::new(from).is_absolute() => Ok(from),", "        Some(Value::String(from)) if std::path::Path::new(from).is_absolute() => Ok(cwd),"),
    ("terminal: a path shown from a folder that is none", JUDGE, "        Some(Value::String(from)) if std::path::Path::new(from).is_absolute() => Ok(from),", "        Some(Value::String(from)) => Ok(from),"),
    # A finding names its file by its absolute path, as the family's do, so the kernel's diff filter keeps it (bug 0788).
    ("rule: a finding names its file from the working directory", PROJECT, "        named(&self.absolute)\n", "        self.file.clone()\n"),
    # And by a normal path, for the diff filter compares it string to string: the runners see it (the review of bug 0788, F3).
    ("rule: a finding names its file by a path that is not normal", PROJECT, "        named(&self.absolute)\n", "        named(&self.absolute.join(\".\"))\n"),
    # A waiver by a pattern (task 112): read, by its flags, and refused where ECMAScript does not read it as Python does.
    ("pattern: a rule's exclusions not handed to the filters", JUDGE, "terminal::filter_context(&facts, rule.steps.exclusions.clone())", "terminal::filter_context(&facts, Vec::new())"),
    ("pattern: a refusal that names no step", JUDGE, "            Stopped::Refused(why) => Stopped::Refused(why_refused(plan, given.words, why)),", "            Stopped::Refused(why) => Stopped::Refused(why),"),
    ("pattern: a refusal that names the plan's step", PATTERNS, "format!(\"{}(): {why}\", words.step(step))", "format!(\"{step}(): {why}\")"),
    ("pattern: a waiver by a pattern read without its flags", READER, "=> Exclusion::pattern(source, flags)?,", "=> Exclusion::pattern(source, \"\").and(Exclusion::pattern(source, flags)).and(Exclusion::pattern(source, \"\"))?,"),
    ("pattern: `silent()` not read", READER, 'if made["name"] == "silent" => {', 'if made["name"] == "loud" => {'),
    ("pattern: any call read as `silent()`", READER, 'Some([made]) if made["name"] == "silent" =>', "Some([made]) =>"),
    ("pattern: a flag ECMAScript lacks passed over", PATTERNS, 'if !"dgimsuvy".contains(flag) {', "if false {"),
    ("pattern: a flag written twice taken", PATTERNS, "if flags[..at].contains(flag) {", "if false {"),
    ("pattern: `u` and `v` together taken", PATTERNS, "if flags.contains('u') && flags.contains('v') {", "if false {"),
    ("pattern: what Python reads otherwise taken", PATTERNS, 'let why = read_otherwise(source, flags)', "let why = read_otherwise(source, flags).filter(|_| false)"),
    ("pattern: a flag of a search that goes on taken", PATTERNS, 'flags.chars().find(|c| !"imsuv".contains(*c))?;', 'flags.chars().find(|c| !"imsuvdgy".contains(*c))?;'),
    ("pattern: a flag refused with flags no rule takes", PATTERNS, 'Some(if "dgy".contains(flag) {', 'Some(if "dgyx".contains(flag) {'),
    ("pattern: a backreference by number taken", PATTERNS, "b'1'..=b'9' => after.find(", "b'1'..=b'9' if false => after.find("),
    ("pattern: a backreference by name taken", PATTERNS, """b'k' if after.starts_with("k<") =>""", "b'k' if false =>"),
    ("pattern: an octal escape in a class refused", PATTERNS, ".filter(|_| !in_class)", ".filter(|_| true)"),
    ("pattern: `\\A` advised as `^` beside `m`", PATTERNS, "'A' if by_line =>", "'A' if false =>"),
    ("pattern: `\\Z` advised as `$` beside `m`", PATTERNS, "'Z' | 'z' if by_line =>", "'Z' | 'z' if false =>"),
    ("pattern: the outermost step named", PATTERNS, "named.and_then(Value::as_str).or(step);", "step.or(named.and_then(Value::as_str));"),
    ("pattern: a backslash a text that is not raw ate taken", PATTERNS, "('\\u{1}'..='\\u{8}').contains(c)", "('\\u{1}'..='\\u{8}').contains(c) && false"),
    ("pattern: only `\\b` seen of what a text that is not raw ate", PATTERNS, "('\\u{1}'..='\\u{8}').contains(c)", "('\\u{8}'..='\\u{8}').contains(c)"),
    ("pattern: a class of nothing taken", PATTERNS, "'[' if !in_class && after.starts_with(']') =>", "'[' if false =>"),
    ("pattern: a class of everything taken", PATTERNS, "'[' if !in_class && after.starts_with(\"^]\") =>", "'[' if false =>"),
    ("pattern: `{,2}` taken", PATTERNS, "'{' if !in_class => open_repeat(after),", "'{' if false => open_repeat(after),"),
    ("pattern: `{,2}` in a class refused", PATTERNS, "'{' if !in_class => open_repeat(after),", "'{' => open_repeat(after),"),
    ("pattern: a group in a class refused", PATTERNS, "'(' if !in_class => foreign_group(after),", "'(' => foreign_group(after),"),
    ("pattern: a class never left", PATTERNS, "']' => in_class = false,", "']' => {}"),
    ("pattern: an escape read apart from its backslash", PATTERNS, ".filter(|_| c == '\\\\');", ".filter(|_| false);"),
    ("pattern: `\\Z` taken", PATTERNS, "    if known {\n        return None;", "    if true {\n        return None;"),
    ("runs: a run of no folder read", JUDGE, "        if !reading.is_dir(&run.folder) {", "        if false {"),
    ("runs: a run spelled by another path read", JUDGE, "        if by_another_path {", "        if false && by_another_path {"),
    ("runs: two runs of one folder read", REQUEST, "        if read.iter().any(|other| other.folder == path) {", "        if read.iter().any(|other| other.folder == path && false) {"),
    # Waivers: `# eess-exclude` read by the kernel's one parser from the comments the project's read holds (task 44).
    ("waivers: none read in a file with facts", WAIVERS, "            Read::Facts(facts) => {\n", "            Read::Facts(_) if !file.is_empty() => Waivers::Absent,\n            Read::Facts(facts) => {\n"),
    ("waivers: every file given the first file's waivers", WAIVERS, ".map(|(at, py)| (py.named(), at))", ".map(|(_, py)| (py.named(), 0))"),
    ("waivers: a comment read a line early", WAIVERS, "u32::try_from(comment.line).unwrap_or(u32::MAX)", "u32::try_from(comment.line - 1).unwrap_or(u32::MAX)"),
    ("waivers: a file found by its path from the working directory", WAIVERS, ".map(|(at, py)| (py.named(), at))", ".map(|(at, py)| (py.file.clone(), at))"),
    ("waivers: a directive read after `//`", WAIVERS, 'const HASH: &str = "#";', 'const HASH: &str = "//";'),
    ("waivers: a waiver's comment not kept by the facts", COMMENTS, '} else if comment.contains("eess-exclude") {', '} else if false {'),
    ("waivers: a lexed comment read after `//`", EXCLUSION, "                .strip_prefix(introducer)", "                .strip_prefix(SLASHES)"),
    ("waivers: a lent text read from its first introducer anywhere", EXCLUSION, "scan_lines(lines, Vec::new(), file_path, introducer, (false, true))", "scan_lines(lines, Vec::new(), file_path, introducer, (false, false))"),
    ("waivers: the HTML forms read in a lexed comment", EXCLUSION, "scan_lines(lines, Vec::new(), file_path, introducer, (false, true))", "scan_lines(lines, Vec::new(), file_path, introducer, (true, true))"),
    ("waivers: a lexed waiver with no reason said with `//`", EXCLUSION, "let fix = written(introducer, &format!(\"{directive} {id}: <why>\"));", "let fix = written(SLASHES, &format!(\"{directive} {id}: <why>\"));"),
    ("waivers: a lexed region with no id said with `//`", EXCLUSION, "written(self.introducer, \"eess-exclude-start <rule-id>: <why>\")", "written(SLASHES, \"eess-exclude-start <rule-id>: <why>\")"),
    ("waivers: the finding of one with no reason says `//`", FILTERS, "written(introducer, &format!(\"eess-exclude {rule_id}: <why>\"))", "written(SLASHES, &format!(\"eess-exclude {rule_id}: <why>\"))"),
    ("waivers: what a literal holds read as a comment", FACTS, "if token.kind() != TokenKind::Comment {", "if !matches!(token.kind(), TokenKind::Comment | TokenKind::String | TokenKind::FStringMiddle) {"),
    ("waivers: a silent handler's fix says nothing of a waiver", HANDLERS, '    match id {\n', '    match id.filter(|_| false) {\n'),
    # What a verdict rests on (plan 0686, task 42): said beside a green, so that one over an empty environment, an empty
    # walk or a name no source tells of does not read as one that checked.
    ("notes: one said as often as rules rest on it", NOTES, 'if !kept.iter_mut().any(|one| one.takes_in(&note)) {', 'if !kept.iter_mut().any(|_| false) {'),
    ("notes: a warning annotated as a notice", NOTES, '    if said.warns {\n', '    if said.warns && said.text.is_empty() {\n'),
    ("notes: a note that is none taken", NOTES, 'read().ok_or_else(|| format!("a note that is not', 'read().or_else(|| Some(Note::says(String::new()))).ok_or_else(|| format!("a note that is not'),
    ("notes: a rule that fails says nothing of what it rests on", JUDGE, '    if ended.is_err() || terminal == "warn" && !writes.is_empty() {', '    if terminal == "warn" && !writes.is_empty() {'),
    ("notes: a rule that warns says nothing of what it rests on", JUDGE, '    if ended.is_err() || terminal == "warn" && !writes.is_empty() {', '    if ended.is_err() {'),
    ("notes: a rule that warns of nothing says what it rests on", JUDGE, '    if ended.is_err() || terminal == "warn" && !writes.is_empty() {', '    if ended.is_err() || terminal == "warn" {'),
    ("notes: the walk's and the environment's left out", JUDGE, '        [rests::walked(project)]\n', '        [Note::says(String::new())]\n'),
    ("notes: why the source loaded nothing not said", VACUITY, "    let diagnosis = diagnosis.map_or_else(String::new, |why| format!(\" {why}\"));", "    let diagnosis = diagnosis.map_or_else(String::new, |_| String::new());"),
    ("rests: a path left out written from the project's root", RESTS, "                    from_cwd(&project.root, &left.path)\n", "                    left.path.clone()\n"),
    ("rests: folders that hold no Python listed with those that do", RESTS, 'left.files != Some(0) && left.what', 'left.what'),
    ("rests: more listed than named", NOTES, 'items.iter().take(NAMED)', 'items.iter().take(usize::MAX)'),
    ("rests: every file that is not read named", RESTS, "        names.truncate(OTHERS);\n", "        names.truncate(usize::MAX);\n"),
    ("rests: a file that is not read said as a folder left out", RESTS, "\n        .filter(|left| !matches!(left.what, Left::Unread(_)));", ";"),
    ("rests: a green says nothing of the Python it did not read", RESTS, "        named(&normal(&project.root_path)),\n        not_read(project)\n", "        named(&normal(&project.root_path)),\n        \"\"\n"),
    ("rests: a project of nothing but Python that is not read says none is there", RESTS, "        project.root,\n        not_read(project)\n", "        project.root,\n        \"\"\n"),
    ("rests: a package nothing holds not said", RESTS, '    if lacking > 0 {', '    if lacking > usize::MAX - 1 {'),
    ("rests: what a package that sets its path holds said to be missing", RESTS, '            Found::Declined { .. } => not_known = true,', '            Found::Declined { .. } => {}'),
    ("rests: the file of a start-up line not named", REQUEST, 'Some(files) => texts(Some(files), "pth_import_files")?,', 'Some(_) => Vec::new(),'),
    ("resolve: a missing package beside a finder told to be installed as the project", RESOLVE, '"{install}, or, where the finder serves it, install', '"{0}, or, where the finder serves it, install'),
    ("resolve: a missing package beside a start-up line told of the line alone", RESOLVE, '"{install}, or, where that line serves it, {}",\n', '"where that line serves it, {}",\n'),
    ("rests: every finder of the environment named", RESTS, '    each.truncate(OTHERS);\n', '    each.truncate(usize::MAX);\n'),
    ("rests: what may serve the missing not named", RESTS, 'let what = match servers(environment) {', 'let what = match servers(environment).filter(|by| by.is_empty()) {'),
    ("rests: what a start-up line may serve said with no word of what to do", RESTS, 'reason: Decline::MetaPathFinder | Decline::PthImport,', 'reason: Decline::MetaPathFinder,'),
    ("rests: a venv said to be left out", RESTS, ' && left.what != Left::Folder(Marker::Venv))', ')'),
    ("rests: a module asked by its first part alone", RESTS, 'or_insert_with(|| lacking(module, runs));', "or_insert_with(|| lacking(module.split('.').next().unwrap_or(module), runs));"),
    ("rests: a part of a module that is no package said to be missing", RESTS, 'Some(Found::File { package: false, .. }) => not_known = true,', 'Some(Found::File { package: false, .. }) => {}'),
    ("rests: what the project's own package lacks said to be missing", RESTS, '                    Some(found) if is_ours(&found, modules) => apart = Apart::Own,\n', ''),
    ("rests: what a file of the project bears said to be missing", RESTS, '        Held::No(Apart::No) if is_own() => Held::No(Apart::Own),\n', ''),
    # A run says its roots, each with why it is one; an import that turns on two of them names them and the page that says what undoes one, and says to undo none (bugs 1080, 1081 and 1127).
    ("roots said: a run does not say its roots", JUDGE, '            .chain([rests::roots(project, &roots)])\n', '            .chain([rests::roots(project, &roots)].into_iter().take(0))\n'),
    ("roots said: why a folder is a root is not said", RESTS, '        format!("`{shown}` ({})", in_short(&root.reason))\n', '        format!("`{shown}` ({})", "a root")\n'),
    ("roots said: a note says each reason whole", RESTS, '        format!("`{shown}` ({})", in_short(&root.reason))\n', '        format!("`{shown}` ({})", root.reason)\n'),
    ("roots said: a reason cut at a colon in a name it quotes", RESTS, "    let outside = |at: &usize| reason[..*at].matches('`').count().is_multiple_of(2);\n    places.find(outside).map_or(reason,", "    let outside = |_: &usize| true;\n    places.find(outside).map_or(reason,"),
    ("roots said: every root a run adds listed", RESTS, '        let mut first: Vec<String> = roots.iter().take(OTHERS).map(said).collect();\n        first.extend((more > 0)', '        let mut first: Vec<String> = roots.iter().take(usize::MAX).map(said).collect();\n        first.extend((more > usize::MAX - 1)'),
    ("roots said: every root that every run has listed", RESTS, '    let each = |roots: &[&Root]| listed(&roots.iter().map(said).collect::<Vec<_>>(), ", ");', '    let each = |roots: &[&Root]| roots.iter().map(said).collect::<Vec<_>>().join(", ");'),
    ("roots said: what one run adds said as every run's", RESTS, '        runs.iter()\n            .all(|run| run.iter().any(|other| other.path == root.path))', '        runs.iter()\n            .any(|run| run.iter().any(|other| other.path == root.path))'),
    ("roots said: a root written whole, not from the working directory", PROJECT, '    let from_here = path.strip_prefix(normal(&project.cwd)).unwrap_or(&path);\n', '    let from_here = &path;\n'),
    ("roots said: an import that turns on two roots does not name them", IMPORTS, '    let roots = if roots.len() > 1 { roots } else { Vec::new() };', '    let roots = if roots.len() > usize::MAX - 1 { roots } else { Vec::new() };'),
    ("roots said: one root named as if an order of it decided", IMPORTS, '    let roots = if roots.len() > 1 { roots } else { Vec::new() };', '    let roots = if !roots.is_empty() { roots } else { Vec::new() };'),
    ("roots said: the root of a file taken by its folder, whatever name the import has", RESOLVE, '            *at < self.roots.len() && module_at(inside, false, &suffixes).as_deref() == Some(name)\n', '            *at < self.roots.len()\n'),
    ("roots said: a finding says to undo a root", IMPORTS, '"{which}{named}; give the modules names of their own. {ROOTS_PAGE} says', '"{which}{named}; give the modules names of their own, or leave the other folder out of the roots. {ROOTS_PAGE} says'),
    ("roots said: the page that says what undoes a root not named", IMPORTS, 'names of their own. {ROOTS_PAGE} says what undoes a root, and when not to"', 'names of their own"'),
    ("roots said: too many roots, and to set the project to one", IMPORTS, 'and the first decides; give the modules names of their own";', 'and the first decides; give the modules names of their own, or set project(root=…) to a folder that holds fewer";'),
    ("roots said: a file no order loads, and to set the project to its folder", MODULES, 'give its package a name of its own".to_owned(),', 'give its package a name of its own, or set project(root=…) to a folder that holds one of them".to_owned(),'),
    ("roots said: a host's words part a cause", IMPORTS, '    said.replace("; ", ", ")\n', '    said.to_owned()\n'),
    ("rests: under how many names the missing are not said", RESTS, 'let fewer = names.len() < modules;', 'let fewer = names.len() > modules;'),
    ("rests: what a file left out bears said to be missing", MODULES, '            || !self.unread_bearing(name).is_empty()\n', ''),
    ("rests: somebody else's package taken for the project's own by a package's module of its name", MODULES, 'named.any(|bearer| !bearer.in_a_package && !imports_it(bearer))', 'named.any(|bearer| !imports_it(bearer))'),
    ("rests: somebody else's package taken for the project's own by a file that imports it", MODULES, 'named.any(|bearer| !bearer.in_a_package && !imports_it(bearer))', 'named.any(|bearer| !bearer.in_a_package)'),
    ("rests: what this Python lacks of the standard library said to be found", RESTS, '                apart = Apart::Python;\n', '                return Held::Yes;\n'),
    ("rests: what is imported for types alone said to be missing", RESTS, '            _ if lacked.for_types => &mut others[1].1,\n', ''),
    ("rests: what is imported for types and to run counted apart", RESTS, 'lacked.for_types &= context.type_checking;', 'lacked.for_types |= context.type_checking;'),
    ("rests: what a `try` allows to be missing said to be missing", RESTS, '            _ if lacked.may_fail => &mut others[2].1,\n', ''),
    ("rests: the missing said by the alphabet", RESTS, '(less, one).cmp(&(more, other))', 'one.cmp(other)'),
    ("rests: every module said to be found beside what is counted apart", RESTS, '        said.push(if apart == 0 {', '        said.push(if apart < usize::MAX {'),
    ("rests: how to install every package not said", RESTS, 'install.map_or_else(String::new, |command| format!(" (`{command}`)"));', 'install.map_or_else(String::new, |_| String::new());'),
    ("rests: of files that import nothing said that all is found", RESTS, '    if imported == 0 {', '    if imported > usize::MAX - 1 {'),
    ("rests: a name the rule found used said to be unchecked", RESTS, '.filter(|name| !used.contains(&name.name));', '.filter(|name| !used.contains(&name.name) || true);'),
    ("rests: a filter that kept nothing taken to prove its name", JUDGE, 'self.names_alone().filter(|_| examined > 0)', 'self.names_alone()'),
    ("rests: a filter of two names taken to prove both", JUDGE, 'PyArgs::Names(names) if names.len() == 1 => names.first(),', 'PyArgs::Names(names) => names.first(),'),
    ("rests: a module the project imports said to be unchecked", DEFINED, '(!modules.imports_module(name)).then(|| Unchecked::declared(name, module))', 'Some(Unchecked::declared(name, module))'),
    ("rests: what is past a name that is there said to be it", DEFINED, '        (Is::There(_, Some(as_far)), true) => {\n            let past', '        (Is::There(what, Some(_)), true) => Some(expired(&declared, name, &what)),\n        (Is::There(_, Some(as_far)), true) => {\n            let past'),
    ("rests: of another platform's name no declaration offered", DEFINED, 'let of_another = declared.filter(|_| of_python);', 'let of_another = declared.filter(|_| of_python && first.is_empty());'),
    ("rests: of another platform's module no declaration offered", IMPORTS, 'if reason == Decline::StdlibByName {', 'if reason == Decline::StdlibByName && name.is_empty() {'),
    ("rests: what a rule looked at counted without its filters", JUDGE, '            examined: u64::try_from(examined)', '            examined: u64::try_from(of)'),
    ("rests: in which files a rule looked not counted", JUDGE, '                files.extend(selected.iter().map(|element| element.place));\n', '                files.extend(selected.first().map(|element| element.place));\n'),
    ("notes: the rule that looked at most said", NOTES, 'one.by_part(other)', 'other.by_part(one)'),
    ("notes: a rule that looked at nothing said to have looked at least", NOTES, '|of| 0 < self.examined && self.examined < of)', '|of| self.examined < of)'),
    ("notes: a rule that looked at everything said to have looked at least", NOTES, '|of| 0 < self.examined && self.examined < of)', '|_| 0 < self.examined)'),
    ("notes: of nine rules each said", NOTES, 'let each = alike.len() <= NAMED;', 'let each = alike.len() <= NAMED + 1;'),
    ("notes: more names said than eight", NOTES, 'let named = &same[..same.len().min(left)];', 'let named = same;'),
    ("notes: the names there is no room for not counted", NOTES, '        if named.len() < same.len() {', '        if named.len() > same.len() {'),
    ("notes: a name said in each line it has", NOTES, 'rules.any(|rule| rule.at_a_part()) && named.insert(one.name)', 'rules.any(|rule| rule.at_a_part()) && (named.insert(one.name) || true)'),
    ("notes: how many rules of a name there are not said", NOTES, '        if self.rules.len() > 1 {', '        if self.rules.len() > usize::MAX - 1 {'),
    ("notes: a name's other numbers not said to be there", NOTES, 'if least && all.rules > self.rules.len() {', 'if least && all.rules < self.rules.len() {'),
    ("notes: the project of a name that is of one alone said", NOTES, '&& all.projects.len() > 1', '&& !all.projects.is_empty()'),
    ("notes: nothing said where every rule looked at everything", NOTES, 'format!("every rule looked at everything{but}: {whole}"),', 'format!("every rule looked at everything{but}{}", &whole[..0]),'),
    ("notes: rules that do not say it not counted", NOTES, '        0 => String::new(),\n        1 => ', '        0.. => String::new(),\n        1 => '),
    ("notes: a rule counted as silent though its host says it", NOTES, '*rules = rules.saturating_sub(1);', '*rules = rules.saturating_sub(0);'),
    ("notes: what two rules list said in two lines", NOTES, '(Told::Together(items), Told::Together(more)) if alike => {', '(Told::Together(items), Told::Together(more)) if alike && more.is_empty() => {'),
    ("notes: two projects' said as one's", NOTES, ' && self.project == other.project;', ';'),
    ("notes: of two projects none named", NOTES, '.filter(|_| several)', '.filter(|_| several && one.is_none())'),
    ("notes: a project named where it is the only one", NOTES, '.filter(|_| several)', '.filter(|_| several || one.is_some())'),
    ("notes: a line of the log that GitHub takes for a command", NOTES, 'text.replace([\'\\r\', \'\\n\'], " ")', 'text.replace([\'\\r\'], " ")'),
    ("notes: a list handed on without what a run joins", NOTES, '                note["listed"] = json!({ "begins": self.text, "items": items });\n', '                let _ = items;\n'),
    ("rests: a file with no facts not said beside the packages", RESTS, "    if without_facts > 0 {", "    if false {"),
    ("rests: a relative import's name taken for a package's", RESTS, "facts.imports.iter().filter(|import| import.level == 0)", "facts.imports.iter().filter(|import| import.level < 9)"),
    ("rests: what is past a name's first attribute not disclosed", DEFINED, "let as_far = (first != inside).then(|| format!(\"{module}.{first}\"));", "let as_far = None;"),
    ("runs: a name one run has said to be not checked", IMPORTS, "        let certain = said.iter().any(Option::is_none);", "        let certain = false;"),
    ("runs: a name no run can tell of not said to be so", IMPORTS, "        let certain = said.iter().any(Option::is_none);", "        let certain = true;"),
    ("runs: what two runs did not check said twice", IMPORTS, "    for fault in faults {\n        if !told.contains(&fault) {", "    for fault in faults {\n        if true {"),
    ("nothing kept: a subject asked of the first run that judges it alone", NOTHING_KEPT, "all.filter(|run| owners.run(*run).judges(place)).collect()", "all.rev().find(|run| owners.run(*run).judges(place)).into_iter().collect()"),
    ("rests: a name of a compiled module not disclosed", DEFINED, "        None => Is::Unsaid(module.to_owned()),", "        None => Is::There(String::new(), None),"),
    ("rests: how many variables are asked no hint not counted", VARIABLES, "            none_asked.insert(at, on_the_word_for);\n", "            none_asked.extend(on_the_word_for.is_empty().then(|| (at, Vec::new())).filter(|_| false));\n"),
    # What makes two configuration findings of a run one (bug 0782): each part of it that the kernel left out until then.
    ("told again: two of two lines taken for one", TOLD_AGAIN, "        line: v.line,\n", "        line: 0,\n"),
    ("told again: two that say two things taken for one", TOLD_AGAIN, "        message: &v.message,\n", "        message: \"\",\n"),
    ("told again: two with two remedies taken for one", TOLD_AGAIN, "        suggestion: v.suggestion.as_deref(),\n", "        suggestion: None,\n"),
    ("told again: how often not counted", TOLD_AGAIN, "if times > 1", "if times > 2"),
    # And which of those given each that is listed is (the review of #446, its B1), said by the kernel and relayed by the seam.
    ("told again: which one is listed not said by its place", TOLD_AGAIN, "            (at, v)\n", "            (at.min(1), v)\n"),
    ("told again: the seam names one listed by its place in the list", CALLS, "at.insert(\"at\".into(), json!(place));", "at.insert(\"at\".into(), json!(listed.iter().position(|(p, _)| p == place)));"),
    # What task 42 adds from the adopter's review of task 43: which filter kept nothing (bug 0858), a declaration that a module is
    # missing (bug 0857), a decorated function's own line (bug 0859), and what is said of a waiver that waives nothing.
    ("nothing kept: not said which filter", JUDGE, "            Some(self.kept_nothing(project, (runs, owners), answers)?)\n", "            None\n"),
    ("nothing kept: a filter blamed where a subject is undecided", JUDGE, "            && subjects.is_empty()\n", ""),
    ("nothing kept: of a rule with a dead glob a filter asked", TERMINAL, "        } else if let Some(dead) = &out.dead_glob {\n            violations.push(dead_glob_violation(&facts, dead));\n", ""),
    ("nothing kept: a file with no facts counted among those read", NOTHING_KEPT, "matches!(file.read, Read::Facts(_));", "matches!(file.read, Read::Facts(_) | Read::Syntax { .. } | Read::Declined(_));"),
    ("nothing kept: a waiver counted as a comment the rule asks for", NOTHING_KEPT, "comment.kind == CommentKind::TypeIgnore", "comment.kind == CommentKind::TypeIgnore || true"),
    ("nothing kept: the filter after the one that kept nothing", NOTHING_KEPT, "asked.get(at + 1)", "asked.get(at)"),
    ("nothing kept: of a filter by what is called, that nothing is decorated so", NOTHING_KEPT, '"call" => "calls"', '"" => "calls"'),
    ("nothing kept: what a filter cannot judge taken as left out", NOTHING_KEPT, "membership(&[&**asks], Op::All, element) != Membership::No", "membership(&[&**asks], Op::All, element) == Membership::Yes"),
    ("nothing kept: how many of all, not of what was left", NOTHING_KEPT, "            among = format!(\"left by {}\", self.written(filter));\n", ""),
    ("nothing kept: one said as several", NOTHING_KEPT, "let none = if before == 1 {", "let none = if before == 0 {"),
    ("nothing kept: a decorator told as any filter is", NOTHING_KEPT, "            PyArgs::Names(names) => {\n                let names", "            PyArgs::Names(names) if names.is_empty() => {\n                let names"),
    ("nothing kept: several names told as one", NOTHING_KEPT, "let mend = if names.len() == 1 {", "let mend = if !names.is_empty() {"),
    ("nothing kept: the glob asked left out", NOTHING_KEPT, "            PyArgs::Glob(glob) => vec![glob],\n", "            PyArgs::Glob(_) => vec![],\n"),
    ("nothing kept: an author's predicate named before the engine's filters", NOTHING_KEPT, "        filters.sort_by_key(|(_, filter)| matches!(filter.args, PyArgs::Written(_)));\n", ""),
    ("nothing kept: an author's predicate told as a filter of the engine's", NOTHING_KEPT, "        if let PyArgs::Written(written) = &filter.args {\n", "        if let PyArgs::Written(written) = &filter.args\n            && written.description.is_empty()\n        {\n"),
    ("nothing kept: an author's predicate asked of no answer", NOTHING_KEPT, "self.predicates(modules, Some(answers), &needed)?", "self.predicates(modules, None, &needed)?"),
    ("nothing kept: an author's predicate mended as a filter", NOTHING_KEPT, "\"correct the predicate\".to_owned()", "\"correct the filter\".to_owned()"),
    ("nothing kept: that it may be meant not said", VACUITY, "\"If that is how it should be, add {}. If not, {mend}. {}\"", "\"{}: {mend}. {}\""),
    ("missing: a module that is there declared missing", DEFINED, "        (Is::Nowhere(_, _, Part::Itself(what)), true) => Some(expired(&declared, name, &what)),\n", "        (Is::Nowhere(_, _, Part::Itself(_)), true) => None,\n"),
    ("missing: a name of a module that is there not disclosed", DEFINED, '            Some(Fault::NotChecked(Unchecked::declared(name, Some(&holder))))\n', '            let _ = holder;\n            None\n'),
    ("missing: a module of a package that is there not disclosed", IMPORTS, "declared_module(name, modules).map(Fault::NotChecked)", "declared_module(name, modules).filter(|_| false).map(Fault::NotChecked)"),
    ("missing: disclosed of a package anyone may add to", DEFINED, '.filter(|(_, found)| !is_open(found, modules));', '.filter(|(_, found)| !is_open(found, modules) || true);'),
    ("frames: the `def` below its decorators not shown", FRAMES, ".max(to as usize)", ""),
    ("frames: as long as the decorators are", PROJECT, "if to.saturating_sub(line) < FRAME_LINES {", "if to.saturating_sub(line) < FRAME_LINES || true {"),
    ("waivers: one above the `def` waives nothing", EXCLUSION, "comment_covers(comment, line) || (!comment.is_block && (line..to).contains(&comment.line))", "comment_covers(comment, line) || (comment.is_block && (line..to).contains(&comment.line))"),
    ("waivers: one inside the function waives it", EXCLUSION, "(line..to).contains(&comment.line))", "(line..=to.max(line)).contains(&comment.line))"),
    ("waivers: that one names no rule not said", EXCLUSION, "        if before.trim().is_empty() && (named", "        if false && before.trim().is_empty() && (named"),
    ("waivers: that one with a blank for its rule names none not said", EXCLUSION, "        if ids.is_empty() && self.lent() {", "        if false && ids.is_empty() && self.lent() {"),
    ("waivers: `<why>` taken for a reason", EXCLUSION, "self.lent() && reason == \"<why>\"", "false && reason == \"<why>\""),
    ("waivers: one of another rule over a finding not said", FILTERS, "        others_said(session, rule_id, comments, &kept);\n", ""),
    ("waivers: one of another rule said over what no waiver reaches", FILTERS, "            !v.bypass_filters && v.file == c.file && comment_covers_to(c, (v.line, v.to_line))\n", "            v.file == c.file && comment_covers_to(c, (v.line, v.to_line))\n"),
    ("waivers: one of another rule said of a finding elsewhere", FILTERS, "            !v.bypass_filters && v.file == c.file && comment_covers_to(c, (v.line, v.to_line))\n", "            !v.bypass_filters && v.file == c.file\n"),
    ("waivers: the file of a notice by its whole path", SESSION, "            crate::words::Language::Python => self.relative(file),", "            crate::words::Language::Python => file.to_owned(),"),
    ("waivers: the file of what is wrong with one by its whole path", WAIVERS, "parse_lexed_comments(lexed, shown, HASH);", "parse_lexed_comments(lexed, if shown.is_empty() { shown } else { file }, HASH);"),
    ("waivers: the line of what was waived not kept", FILTERS, "(comment, w.line));", "(comment, 0));"),
    ("declared empty: told twice where it has expired", TERMINAL, "            && !expired\n", ""),
    # `notExist`, the condition that nothing is selected (plan 0686, task 94): what it finds, on which subjects, which rule asserts
    # cardinality, and which selector that selects nothing is at fault, the kernel's finding of which outranks every declaration.
    # Classes (plan 1235, task 4): which are elements, by which name each is asked, and where one is found.
    ("classes: a function taken for a class", JUDGE, "                    .filter(|(_, def)| matches!(def.kind, DefKind::Class { .. }))", "                    .filter(|_| true)"),
    ("classes: a class asked by its qualified name", JUDGE, "self.0.is_match(&def.name)", "self.0.is_match(&def.qualname)"),
    ("classes: a file that is not read holds none of the name", JUDGE, "            What::Unread => true,\n            What::Class(def, _) =>", "            What::Unread => false,\n            What::Class(def, _) =>"),
    ("classes: a pattern's flags left out", JUDGE, "NameMatches(JsRegex::new(source, flags)?)", 'NameMatches(JsRegex::new(source, &flags.repeat(0))?)'),
    ("classes: a decorated class not shown to its `class`", JUDGE, "if let What::Function(def, _) | What::Class(def, _) = element.what", "if let What::Function(def, _) = element.what"),
    ("classes: one class said as several", NOTHING_KEPT, '            "classes" if count == 1 => return "class".to_owned(),\n', ""),
    ("classes: a pattern not said where it keeps none", NOTHING_KEPT, "        if let PyArgs::Pattern { source, flags } = &filter.args {", "        if let (PyArgs::Pattern { source, flags }, false) = (&filter.args, true) {"),
    ("classes: a pattern that is none taken", PLAN, "            JsRegex::new(&source, &flags).map_err(|e| format!(\"{name}(): {e}\"))?;\n", ""),
    ("classes: a value that is no pattern taken for one", PLAN, 'pattern["regex"].as_str(), ', 'Some(pattern["regex"].as_str().unwrap_or_default()), '),
    ("classes: a pattern whose flags are no text taken", PLAN, 'pattern["flags"].as_str())', 'Some(pattern["flags"].as_str().unwrap_or_default()))'),
    ("classes: a pattern with a backslash written as no raw text", WORDS_KERNEL, "        let source = if raw {", "        let source = if false && raw {"),
    ("classes: a raw text that ends in a backslash", WORDS_KERNEL, " && !source.ends_with('\\\\')", ""),
    ("classes: a raw text that holds a quote", WORDS_KERNEL, " && !source.contains(['\"', '\\n', '\\r'])", ""),
    ("absence: what is selected is no finding", JUDGE, "                Some(format!(\"`{}` should not exist\", shown(element, modules))),", "                None,"),
    ("absence: asked of handlers alone", PLAN, "        name: NOT_EXIST,\n        kind: Kind::Condition,\n        subjects: SUBJECTS,", "        name: NOT_EXIST,\n        kind: Kind::Condition,\n        subjects: &[\"exceptHandlers\"],"),
    ("absence: a rule of it asserts no cardinality", PLAN, "conditions.peek().is_some() && conditions.all(|condition| condition.name == NOT_EXIST)", "false"),
    ("absence: one asked beside another condition asserts cardinality", PLAN, "conditions.all(|condition| condition.name == NOT_EXIST)", "conditions.any(|condition| condition.name == NOT_EXIST)"),
    ("absence: a rule with no condition asserts cardinality", PLAN, "conditions.peek().is_some() && conditions.all(|condition| condition.name == NOT_EXIST)", "conditions.all(|condition| condition.name == NOT_EXIST)"),
    ("absence: a handler shown by the function that holds it", JUDGE, "        What::Handler(handler, _) => handlers::shown(handler),\n        _ => named(element, modules).0,", "        _ => named(element, modules).0,"),
    ("absence: a call shown as a name", JUDGE, "        What::Call(call) => as_called(call),\n        What::Handler(handler, _) => handlers::shown(handler),", "        What::Handler(handler, _) => handlers::shown(handler),"),
    ("absence: a selector at fault passes", JUDGE, "Some((glob, glob.of_absence?))", "Some((glob, glob.of_absence.filter(|_| false)?))"),
    ("absence: a glob of what is not there is a selector at fault", JUDGE, "Some((glob, glob.of_absence?))", "Some((glob, glob.of_absence.unwrap_or_default()))"),
    ("absence: a glob that leaves nothing out is a selector at fault", JUDGE, ".filter(|glob| glob.selects && (!glob.half || self.asserts_cardinality()))", ".filter(|glob| !glob.half || self.asserts_cardinality())"),
    ("absence: no dead glob is at fault", GLOBS, "            said,\n            broken: true,\n            of_absence: Some(\"\"),\n", "            said,\n            broken: false,\n            of_absence: None,\n"),
    ("absence: a glob of what is not there is at fault", GLOBS, "            broken: false,\n            of_absence: None,\n", "            broken: true,\n            of_absence: Some(\"\"),\n"),
    ("absence: a glob of what holds no Python is at fault", GLOBS, "Why::absent(others)", "Why::broken(others)"),
    # Each kind of fault alone (the review of pull request 464, its S2), and the three the review added: `\\` for `/`, a module's name, a
    # filter that leaves out all the rule selects.
    ('absence: a glob whose text can never match is none at fault', GLOBS, 'return Why::broken(format!("{}: {mend}", problem.cause));', 'return Why::absent(format!("{}: {mend}", problem.cause));'),
    ('absence: a glob of what the project leaves out is none at fault', GLOBS, 'return Why::broken(format!(\n            "it matches {} the project\'s ignore leaves out"', 'return Why::absent(format!(\n            "it matches {} the project\'s ignore leaves out"'),
    ('absence: a glob that names a link is none at fault', GLOBS, 'return Why::broken(format!("it names `{}`, {}", left.path, left.reason));', 'return Why::absent(format!("it names `{}`, {}", left.path, left.reason));'),
    ('absence: a glob of what the walk leaves out is none at fault', GLOBS, 'return Why::broken(format!(\n                "it matches {} in `{}`, which the walk leaves out: {}"', 'return Why::absent(format!(\n                "it matches {} in `{}`, which the walk leaves out: {}"'),
    ('absence: a glob that names a folder is none at fault', GLOBS, 'return Why::broken(format!(\n            "it names a folder', 'return Why::absent(format!(\n            "it names a folder'),
    ('absence: a glob that passes over a dot name is none at fault', GLOBS, 'return Why::broken(format!(\n            "`*` and `**` pass over', 'return Why::absent(format!(\n            "`*` and `**` pass over'),
    ('absence: a glob written from the working directory is none at fault', GLOBS, '        return Why::broken(rooted);', '        return Why::absent(rooted);'),
    ('absence: a glob written with backslashes is none at fault', GLOBS, '    if let Some((written, _)) = backslashes_as_separators(glob)\n', '    if let Some((written, _)) = backslashes_as_separators(glob).filter(|_| false)\n'),
    ('absence: a glob written with backslashes, of what is not there, is at fault', GLOBS, '        && matches_any(&written, &kept().collect::<Vec<_>>())?\n', '        && (matches_any(&written, &kept().collect::<Vec<_>>())? || true)\n'),
    ("absence: a module's name where a glob is read is none at fault", GLOBS, '        return Why::broken(as_a_path);', '        return Why::absent(as_a_path);'),
    ("absence: a package's name is read as a file's", GLOBS, '        .any(|file| file.starts_with(&format!("{path}/")))\n', '        .any(|file| file.starts_with(&format!("{path}/")) && false)\n'),
    ("absence: a module's name of what is not there is at fault", GLOBS, '    files.contains(&file.as_str()).then_some(file)', '    Some(file)'),
    # A filter whose text is a selecting glob's own leaves out all it selects; no other covering is asked (the third look at pull request
    # 464: bug 1046).
    ("absence: a selector's own text left out passes", GLOBS, 'text_of(selects) == text_of(glob);', 'false;'),
    ('absence: every file left out is asked', GLOBS, 'text_of(selects) == text_of(glob);', 'text_of(selects) == text_of(glob) || text_of(glob) == "**";'),
    ('absence: a folder left out is asked', GLOBS, 'text_of(selects) == text_of(glob);', 'text_of(selects) == text_of(glob) || text_of(glob).strip_suffix("/**").is_some_and(|path| selects.starts_with(path));'),
    ('absence: a leading dot segment makes another text', GLOBS, '    glob.strip_prefix("./").unwrap_or(glob)\n', '    glob\n'),
    ("absence: a file's name is read as a module's", GLOBS, '|| glob.ends_with(".py") {', '|| false {'),
    ('absence: a filter that leaves out all is said for the filter that kept nothing', JUDGE, '        let covered = match self.asserts_cardinality() && !project.source_empty() {', '        let covered = match !project.source_empty() {'),
    ('absence: a filter that leaves out all is said of a project with no Python', JUDGE, '        let covered = match self.asserts_cardinality() && !project.source_empty() {', '        let covered = match self.asserts_cardinality() {'),
    ("absence: the kernel says a selector at fault of a rule that asserts something", TERMINAL, "        }) if examined == 0 && !evidence.source_empty && rule.asserts_cardinality => {", "        }) if examined == 0 && !evidence.source_empty => {"),
    ("absence: the kernel says a selector at fault of a source that loaded nothing", TERMINAL, "        }) if examined == 0 && !evidence.source_empty && rule.asserts_cardinality => {", "        }) if examined == 0 && rule.asserts_cardinality => {"),
    ("absence: the kernel says a selector at fault of a rule that examined something", TERMINAL, "        }) if examined == 0 && !evidence.source_empty && rule.asserts_cardinality => {", "        }) if !evidence.source_empty && rule.asserts_cardinality => {"),
    ("absence: a declaration outranks a selector at fault", TERMINAL, "        }) if examined == 0 && !evidence.source_empty && rule.asserts_cardinality => {", "        }) if examined == 0 && !evidence.source_empty && rule.asserts_cardinality && rule.expect_empty.is_none() => {"),
    ("absence: emptiness declared over a selector at fault", TERMINAL, "        declared_empty: broken.is_none()\n            && !undecided", "        declared_empty: !undecided"),
    ("absence: a selector at fault not said", TERMINAL, "        } else if let Some((origin, cause, remedy)) = broken {", "        } else if let Some((origin, cause, remedy)) = broken.filter(|_| false) {"),
    ("rule file: its fault at its first line", RULE_FILE, "line.and_then(|line| u32::try_from(line).ok()).unwrap_or(1)", "line.and_then(|line| u32::try_from(line).ok()).map_or(1, |_| 1)"),
    # What a finding says to a Python author (plan 0686, task 43): a cause in two parts, the host's words, the lines shown, and
    # what of the project bears a name nothing holds.
    ("frames: the nothing after the last line's break shown as a line", PROJECT, "if last + 1 == source.len() && line as usize <= ends.len()", "if last + 1 > source.len() && line as usize <= ends.len()"),
    ("frames: none of a finding after the last line's break", PROJECT, " && line as usize <= ends.len() =>", " =>"),
    ("words: what to do left in a cause's message", WORDS, "    let (message, advice) = parted(said);", "    let (message, advice) = (said, None::<&str>);"),
    ("words: a cause parted in a name it quotes", WORDS, "said[..*at].matches('`').count().is_multiple_of(2)", "said.len() >= *at"),
    ("words: another thing to do parted from the first", WORDS, "map_or(PARTS, |_| \", or \")", "map_or(PARTS, |_| PARTS)"),
    ("words: a name that may be nobody's told only to be declared so", WORDS, "if is_said { \"\" } else { \"correct the name, or \" };", "if is_said { \"\" } else { \"\" };"),
    ("rule file: what a preset found left out", RULE_FILE, "Language::Python => attribute_to_rule_file(violations.clone(), met.file),", "Language::Python => attribute_to_rule_file(Vec::new(), met.file),"),
    ("rule file: a finding of no place left with none", RULE_FILE, "Language::Python => attribute_to_rule_file(violations.clone(), met.file),", "Language::Python => violations.clone(),"),
    ("rule file: that it stopped not said", RULE_FILE, "            out.push(self.truncated(met));\n", ""),
    # The findings of a rule file are the kernel's, said in the host's words (task 101).
    ("rule file: the engine's fault said as the file's", RULE_FILE, "Thrown::Fault { subject, message } => vec![self.faulted(met, subject, message)],", "Thrown::Fault { .. } => vec![self.failure(met, error)],"),
    ("rule file: what to do about a file that raised not said", RULE_FILE, "                \"Fix the error named above in this rule file: it is a fault of the rule file, not a finding about the code it checks.\"\n", "                \"\"\n"),
    ("words: the host's spelling not read", PLAN, "Words::of_host(host)?", "Words::of_host(None)?"),
    ("words: a Python comment opened as TypeScript's", PLAN, ".commenting(\"#\")", ".commenting(\"//\")"),
    ("words: the terminal's session says TypeScript's", JUDGE, "    session.words = rule.words.clone();\n", ""),
    ("frames: none for what a condition finds", JUDGE, "            code_frame: file.code_frame(line_of(line)),", "            code_frame: None,"),
    ("frames: none for a cause", JUDGE, "                cause.code_frame = file.and_then(|file| file.code_frame(cause.line));", "                cause.code_frame = file.and(None);"),
    ("frames: the lines cut at `\\n` alone", PROJECT, "            let starts = index.line_starts().iter().skip(1);\n            starts.map(|start| start.to_usize() - 1).collect()", "            let _ = index;\n            source.match_indices('\\n').map(|(at, _)| at).collect()"),
    ("frames: an empty one shown past the last line", PROJECT, "(!frame.is_empty()).then_some(frame)", "Some(frame)"),
    ("bearers: none named", MODULES, "self.stems().0.get(&*first).filter(|_| unheld)", "self.stems().0.get(&*first).filter(|_| unheld && first.is_empty())"),
    ("bearers: named though a root holds the name", MODULES, "self.stems().0.get(&*first).filter(|_| unheld)", "self.stems().0.get(&*first)"),
    # Named, and a root over it spoken of, only where it is why (the architecture review, its finding 2).
    ("bearers: named where it is not why", IMPORTS, "bearer.filter(|_| turns_on_it)", "bearer.filter(|_| turns_on_it || true)"),
    ('bearers: named where another target leaves the import open whatever bears it', IMPORTS, 'let each: Option<Vec<Borne>> = each.collect();', 'let each: Option<Vec<Borne>> = Some(each.flatten().collect());'),
    ("bearers: the file that the rule forbids not named", IMPORTS, "rivals.find(|rival| names_rival(&target.asks, rival) == Answer::Yes)", "rivals.find(|rival| names_rival(&target.asks, rival) == Answer::Unknown)"),
    ("bearers: another file than the one the rule forbids", IMPORTS, "rivals.find(|rival| names_rival(&target.asks, rival) == Answer::Yes)", "rivals.next()"),
    ('bearers: for a cycle, by the first part alone', CYCLES, '            names.iter().find_map(|name| {\n                let whole', '            names.iter().take(0).find_map(|name| {\n                let whole'),
    ('waivers: a silent handler of a rule with no id is offered one', HANDLERS, '        None => format!("{raise}, or {narrow}."),', '        None => format!("{raise}, {narrow}, or waive it: `{} <rule-id>: <why>`.", words.waiver()),'),
    ("correct: a module of the project's that is misspelt is declared missing", DEFINED, '        (Some((module, found)), empty) if !is_open(&found, modules) => {', '        (Some((module, found)), empty) if false && !is_open(&found, modules) => {'),
    ("correct: a function of the project's that is misspelt is declared missing", DEFINED, '        Some(false) if is_open(found, modules) => {', '        Some(false) if true || is_open(found, modules) => {'),
    ('correct: nobody adds to a namespace package', DEFINED, '    matches!(found, Found::Namespace { .. }) && !is_ours(found, modules)', '    false && matches!(found, Found::Namespace { .. }) && !is_ours(found, modules)'),
    ("correct: anyone adds to a namespace package of the project's own", DEFINED, '    matches!(found, Found::Namespace { .. }) && !is_ours(found, modules)', '    matches!(found, Found::Namespace { .. })'),
    ('correct: a name that a finder may serve is only declared', DEFINED, '    let Some((module, found)) = longest(name, modules) else {', '    let Some((module, found)) = longest(name, modules).filter(|_| false) else {'),
    ('correct: what the module has is not said', DEFINED, '    if near.is_empty() {', '    if !near.is_empty() || near.is_empty() {'),
    ("correct: the names in the alphabet's order", DEFINED, '(distance(written, name), name.to_owned())', '(0, name.to_owned())'),
    ('correct: a private name offered for a public one', DEFINED, "!name.starts_with('_') || written.starts_with('_')", '!name.is_empty() || written.is_empty()'),
    ('correct: every name of a module said', DEFINED, '    near.truncate(NAMED);\n', ''),
    ('correct: that there are others is not said', DEFINED, '    let others = if near.len() > NAMED {', '    let others = if near.len() > NAMED && false {'),
    ("correct: a module's functions offered for a module", DEFINED, '    if let (false, Found::File { path, .. }) = (of_modules, found)\n', '    if let (_, Found::File { path, .. }) = (of_modules, found)\n'),
    ("correct: what a module of Python's binds offered for a module", DEFINED, '            .get(module)\n            .filter(|_| !of_modules);', '            .get(module);'),
    ('correct: the modules of a package not offered', DEFINED, '    let mut names = modules.resolver.children(found);\n', '    let mut names = modules.resolver.children(found);\n    names.clear();\n'),
    ('correct: what a module only reads offered', DEFINED, '            symbol.flags.iter().any(bound)\n', '            symbol.flags.iter().any(bound) || symbol.flags.is_empty() || true\n'),
    ('correct: what an installed package has offered', DEFINED, '    if !is_ours(found, modules) {\n        return BTreeSet::new();\n    }\n', ''),
    ('correct: what an installed module defines offered', DEFINED, '    if !is_ours(found, modules) {\n        return None;\n    }\n', ''),
    ('correct: a private class offered to be called', DEFINED, " && !def.name.starts_with('_')\n    })?;", "\n    })?;"),
    ("correct: a method offered as its module's function", DEFINED, "fits && !def.qualname.contains('.') && ", 'fits && '),
    ("correct: a read of what no environment holds is no package's", DEFINED, '            let fix = if wanted.called {', '            let fix = if wanted.called || !wanted.called {'),
    ('correct: what no Python has is installed', DEFINED, '            let fix = if wanted.called {', '            let fix = if false && wanted.called {'),
    ("correct: what of the project's bears a target's name not said", DEFINED, '    let borne = modules.bears(absent);', '    let borne = modules.bears(absent).filter(|_| false);'),
    ("correct: that a name may be another environment's not said", DEFINED, 'declared_where(to_do, "no environment is meant to hold it", declared);', 'declared_where(to_do, "it is so", declared);'),
    ('folder: `__init__` is a part of the name', MODULES, '    parts.pop_if(|last| stem(last) == "__init__");\n', '    parts.pop_if(|last| stem(last) == "__init__" && false);\n'),
    ("folder: another file than the module's gives its folder", MODULES, '    names.then(|| {\n        if over.is_empty() {', '    (names || true).then(|| {\n        if over.is_empty() {'),
    ("folder: the project's own has no name", MODULES, '            ".".to_owned()\n        } else {\n            over.join("/")', '            String::new()\n        } else {\n            over.join("/")'),
    ('folder: not offered where what bears the name is why', IMPORTS, 'or_its_folder(actions, bearer.folder.as_deref(), modules.words)', 'or_its_folder(actions, bearer.folder.as_deref().filter(|_| false), modules.words)'),
    ('folder: not offered for a file of a name that is installed', IMPORTS, "        let folder = modules.root_for(rival, name, name);", "        let folder = modules.root_for(rival, name, name).filter(|_| false);"),
    # A folder is offered where Python, asked with it given, finds the name there (random rules, seed 243515407).
    ("folder: offered without asking what Python finds with it given", MODULES, "is_there.then_some(folder)", "(is_there || true).then_some(folder)"),
    ("folder: asked with it given for the first part of the name alone", MODULES, "folder: self.root_for(path, first, name),", "folder: self.root_for(path, first, first),"),
    ("folder: offered where Python takes the installed one still", MODULES, "Found::File { path, .. } => path.starts_with(&at),", "Found::File { path, .. } => !path.starts_with(&at) || path.starts_with(&at),"),
    ("folder: not offered where what it gives has no `__init__`", MODULES, "portions.iter().any(|path| path.starts_with(&at))", "portions.iter().any(|path| path.starts_with(&at) && false)"),
    ("folder: another root spoken of to a relative import", CYCLES, "                missing: true,\n", "                missing: _,\n"),
    ('folder: not said where the walk leaves it out', IMPORTS, '            let folder = folder_over(unread, name);', '            let folder = folder_over(unread, name).filter(|_| false);'),
    ("folder: given in TypeScript's words", WORDS, '    words.with_list("project", "scriptDirs", &[folder])', '    let _ = words;\n    eess_kernel::words::TYPESCRIPT.with_list("project", "scriptDirs", &[folder])'),
    ('bearers: a folder offered for what only another run holds', MODULES, '(why, Some(WhereBorne::AsSaid))', '(why, Some(WhereBorne::OrItsFolder(INSTALL_OR_CORRECT)))'),
    ("plan: a rule's sentence has its subject as the plan has it", PLAN, '        let mut parts = vec![words(self.subject)];', '        let mut parts = vec![self.subject.to_owned()];'),
    ('plan: a text where a target goes is told of the four', PLAN, 'match args.iter().find_map(Value::as_str) {', 'match args.iter().find_map(Value::as_str).filter(|_| false) {'),
    ("plan: a glob where a target goes is a module's name", TARGETS, '    let made = if is_dotted(text) && !is_file {', '    let made = if is_dotted(text) || !is_file || is_file {'),
    ('plan: a file where a target goes is a module of its name', TARGETS, 'if is_dotted(text) && !is_file {', 'if is_dotted(text) && (is_file || !is_file) {'),
    ('no facts: that the comment must go is not said', LIB, '=> "save it as UTF-8 and remove the `coding` comment",', '=> "save it as UTF-8",'),
    ("no facts: the path to leave out is the working directory's", PROJECT, 'words.with_list("project", "ignore", &[&self.path]);', 'words.with_list("project", "ignore", &[&self.file]);'),
    ("rule: what to do with a file of Python 2 parted in the parser's words", PROJECT, "message.matches('`').count().is_multiple_of(2)", "message.matches('`').count() < 99"),
    ("bearers: the last by its path", PROJECT, "Some(first) if path < first.as_str()", "Some(first) if path > first.as_str()"),
    ("bearers: named by a file far under the folder that bears it", PROJECT, "said(stem, &path[..ends]);", "said(stem, &path[..ends.max(path.len())]);"),
    ("calls: a dotted name written over lines named so", WORDS, "parts.is_empty() || !written.contains(['\\n', '\\r'])", "true"),
    ("calls: a name on one line not named as it is written", WORDS, "parts.is_empty() || !written.contains(['\\n', '\\r'])", "parts.is_empty()"),
    ("cycles: an import by name written over lines named so", IMPORTS, "let written = on_one_line(&read.name, &read.parts);", "let written = read.name.clone();"),
    ("waivers: one after another instruction dropped in silence", EXCLUSION, "            self.not_read(body.unwrap_or_default(), line_num);\n", ""),
    # What JSX has for a comment between two tags (bug 1171).
    ("waivers in braces: read in a file that holds no JSX", EXCLUSION, "class.code && may_hold_jsx(file_path)", "class.code"),
    ("waivers in braces: said with `//`", EXCLUSION, 'if introducer == BRACES { " */}" }', 'if false { " */}" }'),
    ("waivers in braces: a comment that explains one read", MASK, '&& words.starts_with(b"eess-exclude"))', '&& words.windows(12).any(|w| w == b"eess-exclude"))'),
    ("waivers in braces: one behind code read", MASK, '(bytes[..open].trim_ascii_end().ends_with(b"{")\n        && ', "("),
    ("waivers in braces: one before code read", MASK, '        && after.starts_with(b"}")\n', ""),
    ("waivers in braces: the line of its comment covered, not the line after its braces", MASK, "bytes[..ends].iter()", "bytes[..i].iter()"),
    ("waivers in braces: one behind a closing tag lost", MASK, 'bytes[..at].ends_with(b"<")', "false"),
    ("waivers in braces: one behind a tag that closes itself behind quotes lost", MASK, "Some(b'\"' | b'\\'') => ends,", "Some(b'\"' | b'\\'') => false,"),
    ("waivers in braces: one behind a tag that closes itself behind braces lost", MASK, "Some(b'}') => ends && value,", "Some(b'}') => false,"),
    ("waivers in braces: an expression behind a block taken for a tag's end", MASK, "Some(b'}') => ends && value,", "Some(b'}') => ends,"),
    ("waivers in braces: every slash behind an attribute's value taken for a tag's", MASK, "let ends = bytes.get(at + 1) == Some(&b'>');", "let ends = true;"),
    ("waivers in braces: a spread's braces taken for a block's", MASK, 'braces.push(spread || ', 'braces.push('),
    ("waivers in braces: any brace closed taken for the value's", MASK, "value = braces.pop() == Some(true);", "value |= braces.pop() == Some(true);"),
    # What eess-ts blanks before the kernel looks for comments (bugs 1171, 1174, 1175 and 1176).
    ("eess-ts's mask: a glob in a line comment opens a block comment", TS_READER, 'Some(b\'/\') => from(&bytes, slash, b"\\n").unwrap_or(bytes.len()),', "Some(b'/') => slash + 1,"),
    ("eess-ts's mask: block comments left to the kernel", TS_READER, "                    blank(&mut bytes, slash, close);", "                    blank(&mut bytes, slash, slash);"),
    ("eess-ts's mask: the slash of a tag left", TS_READER, "blank(&mut bytes, slash, slash + 1);", "blank(&mut bytes, slash, slash);"),
    ("eess-ts's mask: the slash of an id blanked in a file of another language", TS_READER, "    if !json::is_code(path) {\n", "    if json::is_json(path) {\n"),
    ("eess-ts's mask: a comment beside a literal taken for one alone in its braces", TS_READER, "jsx_waiver_ends(source.as_bytes(), slash, close)", "jsx_waiver_ends(&bytes, slash, close)"),
    ("eess-ts's mask: what stands in a template's hole blanked with its text", TS_READER, "        let behind = if it.tail { 1 } else { 2 };", "        let behind = if it.tail { 1 } else { 40 };"),
    ("eess-ts's mask: the backtick that opens a template left", TS_READER, "self.spans.push((it.span.start - 1, ", "self.spans.push((it.span.start, "),
    ("eess-ts's mask: the backtick that ends a template left", TS_READER, "        let behind = if it.tail { 1 } else { 2 };", "        let behind = if it.tail { 0 } else { 2 };"),
    ("eess-ts's mask: the line that names an interpreter read", TS_READER, 'if source.starts_with("#!") {', 'if source.starts_with("#!!") {'),
    ("eess-ts's mask of what does not parse: a template's head left", f"{TS_MASK}/expressions.rs", "        self.literal();\n        self.next_token();", "        self.next_token();"),
    ("eess-ts's mask of what does not parse: a template's text behind a hole left", f"{TS_MASK}/expressions.rs", "            self.literal();\n            let middle", "            let middle"),
    ("eess-ts's mask of what does not parse: a template type's head left", f"{TS_MASK}/types.rs", "        self.literal();\n        self.token_node", "        self.token_node"),
    ("eess-ts's mask of what does not parse: a template type's text behind a hole left", f"{TS_MASK}/types.rs", "            self.literal();\n            let middle", "            let middle"),
    ("waivers: another rule told of one that is not read", FILTERS, " && warning.rule_id != ctx.id {", " && false {"),
    ("undecided: what to do left out of a cause's fix", UNDECIDED, "u.advice.as_deref().map_or_else(", "None::<&str>.map_or_else("),
    ("undecided: `.select()` says no more what to do", UNDECIDED, "Some(advice) => format!(\"{}; {advice}\", first.message),", "Some(_) => first.message.clone(),"),
    ("read once: the project's own files are parsed again for what an import reaches", PROJECT, "        reading.facts(&absolute, version, || match &read {", "        Reading::new().facts(&absolute, version, || match &read {"),
    # What a root that holds nothing of what is asked costs (bug 0934): nothing.
    ("many roots: what is over a path is looked for among every root", RESOLVE, "        path.ancestors().flat_map(move |over| {", "        let every = self.roots.iter().map(|_| Path::new(\"\"));\n        path.ancestors().chain(every).flat_map(move |over| {"),
    ("many roots: the root a file is of is the shortest over it", RESOLVE, "        over.find(|at| *at < self.roots.len())", "        over.filter(|at| *at < self.roots.len()).last()"),
    ("many roots: an entry of the path is the root a file is of", RESOLVE, "        over.find(|at| *at < self.roots.len())", "        over.next()"),
    ("many roots: a name is looked for in every root", RESOLVE, "        named.chain(files).copied().collect()", "        let every = 0..self.roots.len();\n        named.chain(files).copied().chain(every).collect()"),
    ("many roots: a root that is a file is passed over", RESOLVE, "        named.chain(files).copied().collect()", "        named.chain(files.iter().filter(|_| false)).copied().collect()"),
    ("many roots: a name is looked for by a file's whole name", RESOLVE, "move |suffix| file.strip_suffix(suffix)", "move |suffix| suffix.get(..0).and(Some(file.as_str()))"),
    ("many roots: a file is looked for by what stands before its first dot", RESOLVE, "move |suffix| file.strip_suffix(suffix)", "move |suffix| suffix.get(..0).and(file.split('.').next())"),
    ("many roots: a folder is not looked for", RESOLVE, "modules.chain(listing.dirs.iter().map(String::as_str))", "modules.chain(listing.dirs.iter().map(String::as_str).take(0))"),
    ("many roots: a root is taken as it is spelled", RESOLVE, "            root.path = normal(&root.path);\n", "            let _ = normal(&root.path);\n"),
    ("many roots: what says where a name is weighs nothing", RESOLVE, "KEPT_ANSWER * (found + other + names)", "KEPT_ANSWER * (found + other + names.min(0))"),
    # The character names of each version's Unicode, and the escapes a string may hold (task 6).
    ("characters: a name newer than the version's Unicode read", CHARACTERS, "newer.max().is_none_or(|since| since <= version)", "newer.max().is_none_or(|_| true)"),
    ("characters: a new alias of an old character read by an older version", CHARACTERS, ".find(|&&(alias, _)| alias == name_in_capitals)", ".find(|&&(alias, _)| alias.is_empty())"),
    ("characters: a made name in small letters read by 3.12", CHARACTERS, "            name == name_in_capitals\n", "            true\n"),
    ("characters: a made name in small letters refused after 3.12", CHARACTERS, "let as_written = if version == PyVersion::Py312 {", "let as_written = if version >= PyVersion::Py312 {"),
    ("characters: a code point's leading zero read after 3.12", CHARACTERS, "            !rest.starts_with('0')\n", "            true\n"),
    ("escapes: a name asked of the newest Unicode", ESCAPES, "characters::reads(name, version)", "characters::reads(name, PyVersion::Py315)"),
    ("escapes: a raw string's format spec left to 3.13's reading by 3.12", ESCAPES, 'b"NxuU"', 'b"N"'),
    ("escapes: a raw string's format spec decoded after 3.12", ESCAPES, "            if !raw || version == PyVersion::Py312 =>", "            if true =>"),
    ("escapes: a raw f-string's own text decoded", ESCAPES, "Some(bad)) if !is_raw(*token) => {", "Some(bad)) => {"),
    ("escapes: a raw string decoded", ESCAPES, "TokenKind::String if !raw => {", "TokenKind::String => {"),
    ("escapes: a string found by the end of Ruff's error", ESCAPES, "error.location.start().to_usize().checked_sub(1)", "error.location.start().to_usize().checked_sub(0)"),
    ("escapes: a format spec's text reported as the string's own", ESCAPES, "message: bad.why.clone().into(),", "message: bad.refused(token.start()).message,"),
    ("escapes: the last of a string's texts reported", ESCAPES, "first.get_or_insert(bad);", "*first = Some(bad);"),
    ("escapes: a field never closed", ESCAPES, "open.pop_if(|open| matches!(open, Open::Brace));", ""),
    ("escapes: a string in a field closes the one around it", ESCAPES, "Open::String(None) => break,", "Open::String(None) => {}"),
    ("escapes: a doubled brace counted as two", ESCAPES, "chars.next_if(|(_, next)| *next == c)", "chars.next_if(|_| false)"),
    ("escapes: a brace after a backslash no brace", ESCAPES, "'\\\\' if !matches!(chars.peek(), Some((_, '{' | '}'))) => {", "'\\\\' => {"),
    ("escapes: a text not cut after a name", ESCAPES, "if named && let Some((close, _))", "if false && let Some((close, _))"),
    ("escapes: a character outside ASCII counted as one", ESCAPES, 'buffer.push_str(&format!("{:08x}", u32::from(c)));', ""),
    ("escapes: a backslash before one written as it is", ESCAPES, 'None => buffer.push_str("u005c"),', "None => {}"),
    ("escapes: a line break of two characters counted as two", ESCAPES, "chars.next_if_eq(&'\\n');", ""),
    ("escapes: a code point past Unicode's last read", ESCAPES, "if code > u32::from(char::MAX) {", "if false {"),
    ("escapes: a bytes literal's words those of a string", ESCAPES, 'kind: "value error",', 'kind: "unicode error",'),
    ("escapes: Ruff's error of an escape answered at its own place", LIB, "escape.is_none() || !escapes::is_escape(error)", "true"),
    ("escapes: Ruff's error of an escape not found dropped", LIB, "escape.is_none() || !escapes::is_escape(error)", "!escapes::is_escape(error)"),
    ("escapes: a string's escape hides an earlier error", LIB, ".min_by_key(|refused| refused.offset)\n        .filter(", ".min_by_key(|refused| std::cmp::Reverse(refused.offset))\n        .filter("),
    # What a source's bytes are in (task 8, decision 3).
    # The grammar of each version (plan 0686, task 7a).
    ("grammar: every version reads the newest's", LIB, "parse_unchecked_source_as(source, PySourceType::Python, version.grammar())", "parse_unchecked_source_as(source, PySourceType::Python, PythonVersion::PY315)"),
    ("grammar: what a version has not is read", LIB, "        .chain(grammar::first_refused(&parsed))\n", ""),
    ("grammar: `lazy` reported at itself", GRAMMAR, "(INVALID_SYNTAX, past(tokens, start, TokenKind::Lazy))", "(INVALID_SYNTAX, start)"),
    ("grammar: a t-string reported at its letters", GRAMMAR, "start + prefix.unwrap_or_default()", "start + prefix.map(|_| TextSize::default()).unwrap_or_default()"),
    ("grammar: an unpacking of a dict worded as a list's", GRAMMAR, "let of_a_dict = stars == Some(TokenKind::DoubleStar);", "let of_a_dict = false && stars == Some(TokenKind::DoubleStar);"),
    ("grammar: one type and a comma worded as many", GRAMMAR, "match one_and_a_comma(tokens, error.range) {", "match one_and_a_comma(tokens, error.range).filter(|_| false) {"),
    ("grammar: two types stopped at their comma", GRAMMAR, "        if comma.is_some() {\n            return None;\n        }\n", ""),
    ("grammar: a comma in brackets taken for the tuple's", GRAMMAR, "TokenKind::Comma if nested == 0 =>", "TokenKind::Comma =>"),
    ("grammar: a keyword in parentheses reported at them", GRAMMAR, "(KEYWORD_IN_PARENTHESES, past(tokens, start, TokenKind::Lpar))", "(KEYWORD_IN_PARENTHESES, start)"),
    ("grammar: a type parameter's default read by 3.12", CHECKS, "let has_defaults = self.version >= PyVersion::Py313;", "let has_defaults = true;"),
    ("grammar: a type parameter's default read by no version", CHECKS, "let has_defaults = self.version >= PyVersion::Py313;", "let has_defaults = false;"),
    ("grammar: a function's type parameters reported at the default", CHECKS, "                Stmt::FunctionDef(_) => Some(Refused {\n                    message: \"expected '('\".into(),\n                    offset: params.start(),\n                }),\n", ""),
    ("grammar: a type's parameters no subscript", CHECKS, "Stmt::TypeAlias(_) => as_a_subscript(self.tokens, params),", "Stmt::TypeAlias(_) => as_a_subscript(self.tokens, params).filter(|_| false),"),
    ("grammar: a subscript read past a `**P`", CHECKS, "(TypeParam::ParamSpec(_), _) | (_, Some(TokenKind::Star)) => return None,", "(_, Some(TokenKind::Star)) => return None,\n            (TypeParam::ParamSpec(_), _) => continue,"),
    ("grammar: a bound before the default an assignment", CHECKS, "if param.bound.is_some() || matches!(value, TokenKind::Not | TokenKind::Lambda) {", "if matches!(value, TokenKind::Not | TokenKind::Lambda) {"),
    ("grammar: a `lambda` in a subscript an assignment", CHECKS, "if param.bound.is_some() || matches!(value, TokenKind::Not | TokenKind::Lambda) {", "if param.bound.is_some() {"),
    # The forms Ruff's parser reads and no version does.
    ("forms: a `yield` a part of what follows", CHECKS, "next(expr.end()).filter(|next| continues_an_expression(next.kind()))", "next(expr.end()).filter(|_| false)"),
    ("forms: a source with a `:=` and no `yield` not walked", CHECKS, '[b"yield".as_slice(), b":="]', '[b"yield".as_slice(), b"yield"]'),
    ("forms: the target of a `:=` in parentheses", CHECKS, "Expr::Named(named) => next(named.target.end())\n                .filter(|next| next.kind() == TokenKind::Rpar)", "Expr::Named(named) => next(named.target.end())\n                .filter(|_| false)"),
    ("forms: an attribute of a name in parentheses annotated", CHECKS, "            Stmt::AnnAssign(stmt) => self.annotated(stmt),\n", ""),
    ("forms: an attribute of a call in parentheses not annotated", CHECKS, "if is_a_target && part.range()", "if part.range()"),
    ("forms: a name in parentheses not annotated", CHECKS, "if is_a_target && part.range() != stmt.target.range() {", "if is_a_target {"),
    ("forms: an item of a call not looked into", CHECKS, "                Expr::Call(call) => &call.func,\n", ""),
    ("forms: two patterns with no comma between", CHECKS, ".filter(|token| token.kind() != TokenKind::Comma);", ".filter(|_| false);"),
    ("forms: the class of a pattern in parentheses", CHECKS, "                self.in_parentheses(class.cls.end());\n", ""),
    ("forms: a class pattern of a wildcard", CHECKS, "                self.name(&class.cls);\n", ""),
    ("forms: a value pattern of a wildcard", CHECKS, "name @ Expr::Attribute(_) => self.name(name),", "Expr::Attribute(_) => {}"),
    ("forms: `_` for a class pattern's first keyword", CHECKS, '&& keyword.attr.id == "_"', '&& keyword.attr.id == "__"'),
    ("forms: `_` for no class pattern's keyword", CHECKS, "(arguments.patterns.last(), arguments.keywords.first())", "(Some(()), arguments.keywords.first())"),
    ("forms: a class pattern's keyword in parentheses", CHECKS, "                    self.in_parentheses(keyword.attr.end());\n", ""),
    ("forms: a complex number's real part in parentheses", CHECKS, "        self.in_parentheses(number.left.end());\n", ""),
    ("forms: a complex number's imaginary part in parentheses", CHECKS, ".filter(|token| token.kind() == TokenKind::Lpar);", ".filter(|_| false);"),
    ("forms: a mapping's key not looked at", CHECKS, "                    self.complex(key);\n", "                    let _ = key;\n"),
    # What CPython's tokenizer says.
    ("tokenizer: its own error in Ruff's words", LIB, "if let Some(own) = tokenizer::own_error(source, parsed.tokens(), error, version) {", "if let Some(own) = tokenizer::own_error(source, parsed.tokens(), error, version).filter(|_| false) {"),
    ("tokenizer: a parser's error not held back", LIB, "Err(held_back.unwrap_or(refused).into())", "Err(held_back.filter(|_| false).unwrap_or(refused).into())"),
    ("tokenizer: an unexpected indent held back for an error below it", LIB, "ParseErrorType::UnexpectedIndentation => {", "ParseErrorType::UnexpectedIndentation if errors.is_empty() => {"),
    ("tokenizer: a form no version has not held back", LIB, "        (Some(refused), _) => refused,\n", "        (Some(refused), _) => return Err(refused.into()),\n"),
    ("tokenizer: a character handed on is its own error", TOKENIZER, "LexicalErrorType::UnrecognizedToken { tok } if tok.is_ascii_graphic() => return None,", "LexicalErrorType::UnrecognizedToken { tok } if tok.is_ascii_graphic() && false => return None,"),
    ("tokenizer: a string in triple quotes said to be in one", TOKENIZER, ".is_some_and(StringFlags::is_triple_quoted);", ".is_some_and(|_| false);"),
    ("tokenizer: a string's last line one below", TOKENIZER, "read.strip_suffix(['\\n', '\\r']).unwrap_or(read);", "read;"),
    ("tokenizer: tabs reported at the line's end", TOKENIZER, "source.line_start(range.end())),\n", "source.line_end(range.end())),\n"),
    ("tokenizer: an unindent reported at the line's start", TOKENIZER, "(lexical.to_string(), source.line_end(range.end())),", "(lexical.to_string(), source.line_start(range.end())),"),
    ("tokenizer: a number's error at its start", TOKENIZER, "(words.to_string(), range.end() - TextSize::new(1))", "(words.to_string(), range.start())"),
    ("tokenizer: a break in a spec at the spec's start", TOKENIZER, "            range.end(),\n        )),", "            range.start(),\n        )),"),
    ("tokenizer: a break after a field of a spec one in the spec", TOKENIZER, "NewlineInFormatSpec if !after_a_field =>", "NewlineInFormatSpec if true || !after_a_field =>"),
    ("tokenizer: a field the source ends in an unterminated string", TOKENIZER, "if in_a_field && !triple && range.end() == source.text_len() {", "if false {"),
    ("tokenizer: an unterminated f-string at its end", TOKENIZER, ".map_or(range.start(), Ranged::start);\n            Some(", ".map_or(range.start(), |_| range.start());\n            Some("),
    ("tokenizer: a bracket closed by another", TOKENIZER, "if opened.is_none_or(|bracket| bracket.kind() != kind) {", "if opened.is_none() {"),
    ("tokenizer: a bracket that closes none", TOKENIZER, "if opened.is_none_or(|bracket| bracket.kind() != kind) {", "if opened.is_some_and(|bracket| bracket.kind() != kind) {"),
    ("tokenizer: a bracket closed on a line below with no line", TOKENIZER, "if line(opened) != line(closing) {", "if false {"),
    ("tokenizer: a line in a bracket indented", TOKENIZER, "Some((_, Held::Indentation)) if !open.is_empty() => {}", "Some((_, Held::Indentation)) if false => {}"),
    ("tokenizer: an error it does not say said", TOKENIZER, "            _ => Held::Unsaid,", "            _ => Held::Said(own),"),
    ("tokenizer: an indentation's error said", TOKENIZER, "            ) => Held::Indentation,", "            ) => Held::Said(own),"),
    ("tokenizer: an error on the bracket's line below it", TOKENIZER, "    below.then(|| Refused {", "    (below || true).then(|| Refused {"),
    ("tokenizer: no bracket never closed", TOKENIZER, "    below.then(|| Refused {", "    (below && false).then(|| Refused {"),
    ("tokenizer: the line's end a token below the bracket", TOKENIZER, ".find(|token| !ends_a_line(token.kind()))", ".find(|_| true)"),
    # The characters of a name, and those printed.
    ("characters: a name of the newest Unicode", LIB, "let newer = characters::first_refused(source, parsed.tokens(), version);", "let newer = characters::first_refused(source, parsed.tokens(), version).filter(|_| false);"),
    ("characters: a name's character below an error not held back", LIB, "refused.offset, newer, version)", "refused.offset, newer.filter(|_| false), version)"),
    ("characters: a name's character above an error passed", LIB, "if first.is_none_or(|first| newer.offset < first) =>", "if first.is_none() =>"),
    ("characters: a name reported at its start", CHARACTERS, "offset: token.start() + name[..at].text_len(),", "offset: token.start() + name[..at.min(0)].text_len(),"),
    ("characters: one a version has not printed", CHARACTERS, ".is_some_and(|since| since <= version)\n    };", ".is_some()\n    };"),
    ("characters: a control character printed", CHARACTERS, "        character.is_ascii_graphic()\n", "        true\n"),
    # The lexer as CPython's (patches 6 to 9).
    ("lexer: a tab of two columns", INDENTATION, "const TAB_SIZE: u32 = 8;", "const TAB_SIZE: u32 = 2;"),
    ("lexer: tabs and spaces an unindent", INDENTATION, "            LexicalErrorType::TabError\n", "            LexicalErrorType::IndentationError\n"),
    ("lexer: an unindent that matches none tabs and spaces", INDENTATION, "if closes && level.column < indentation.column {", "if false {"),
    ("lexer: a level closed before not counted", LEXER, "                self.pending_indentation = Some(indentation);\n\n                if self.indentations.dedent_one(indentation).is_err() {\n                    return Some(self.push_error(LexicalError::new(\n                        // eess-py-native patch 6: which of the two errors it is.\n                        self.indentations.mismatch(indentation, true),", "                self.pending_indentation = Some(indentation);\n\n                if self.indentations.dedent_one(indentation).is_err() {\n                    return Some(self.push_error(LexicalError::new(\n                        // eess-py-native patch 6: which of the two errors it is.\n                        self.indentations.mismatch(indentation, false),"),
    ("lexer: tabs before a backslash counted", INDENTATION, "character: Character(self.column.0),", "character: self.character,"),
    ("lexer: a break in a spec an error in 3.12", LEXER, "self.line_break_ends_format_spec = version < PythonVersion::PY313;", "self.line_break_ends_format_spec = false;"),
    ("lexer: a break ends a spec in every version", LEXER, "self.line_break_ends_format_spec = version < PythonVersion::PY313;", "self.line_break_ends_format_spec = true;"),
    ("lexer: a break ends a spec after a field in it", LEXER, "&& !self.source[..start.to_usize()].ends_with('}') =>", "=>"),
    ("lexer: a name right after a number", LEXER, "[next, ..] => !(next.is_ascii_alphanumeric() || *next == b'_'),", "[_, ..] => true,"),
    ("lexer: no keyword right after a number", LEXER, "            | [b'i', b'f' | b'n' | b's', ..]\n", ""),
    ("lexer: a digit of another radix", LEXER, "[digit @ b'0'..=b'9', ..] if kind != \"decimal\" && kind != \"imaginary\" => {", "[digit @ b'0'..=b'9', ..] if false => {"),
    ("lexer: a `_` after a point one after a digit", LEXER, "!number_so_far.ends_with(['.', 'j', 'J']);", "!number_so_far.ends_with(['j', 'J']);"),
    ("lexer: a `_` that no digit follows", LEXER, "            _ if goes_on => false,\n", ""),
    ("lexer: digits after a point and a `_`", LEXER, "            if self.cursor.first() != '_' {\n                self.radix_run(Radix::Decimal);\n            }\n", "            self.radix_run(Radix::Decimal);\n"),
    ("lexer: an exponent with a sign and no digits", LEXER, "            [b'e' | b'E', b'-' | b'+', ..] => {", "            [b'e' | b'E', b'-' | b'+', ..] if false => {"),
    ("lexer: a leading zero before a `_`", LEXER, "            && self.cursor.first() != '_'\n", ""),
    ("lexer: a class pattern's keyword named `_`", f"{PARSER}/parser/pattern.rs", 'id: Name::new_static("_"),', 'id: Name::empty(),'),
    ("parser: an operation after parentheses not in them", EXPRESSION, "            left.is_parenthesized = false;\n", ""),
    ("parser: any expression after a generator's `*`", EXPRESSION, "\n                .with_any_starred_before_for(),", ","),
    ("parser: any expression after a comprehension's `**`", EXPRESSION, "self.parse_expression_with_bitwise_or_precedence_unless_for(true);", "self.parse_expression_with_bitwise_or_precedence();"),
    ("parser: any expression after a `*` only before a `for`", EXPRESSION, "        if any_before_for && matches!(self.current_token_kind(), TokenKind::Async | TokenKind::For)\n", "        if any_before_for\n"),
    ("parser: any expression after a `*` in every display", EXPRESSION, "        if any_before_for && matches!(self.current_token_kind(), TokenKind::Async | TokenKind::For)\n", "        if matches!(self.current_token_kind(), TokenKind::Async | TokenKind::For)\n"),
    ("text: a NUL byte read", TEXT, "if memchr::memchr(0, bytes).is_some() {", "if false {"),
    ("text: a byte-order mark kept in the text", TEXT, "Some(rest) => (true, rest),", "Some(_) => (true, bytes),"),
    ("text: a second byte-order mark taken off too", TEXT, "if text.starts_with('\\u{feff}') {", "if false {"),
    ("text: a cookie that contradicts the byte-order mark obeyed", TEXT, 'if marked && normal != "utf-8" {', "if false {"),
    ("text: a cookie of another codec read as ASCII's", TEXT, 'if !finds(&["ascii"], &ASCII, name, version) {', "if false {"),
    ("text: an ASCII cookie declined as another codec", TEXT, 'if !finds(&["ascii"], &ASCII, name, version) {', "if true {"),
    ("text: an ASCII cookie over any body read", TEXT, "if let Some(message) = not_ascii(bytes) {", "if let Some(message) = not_ascii(bytes).filter(|_| false) {"),
    ("text: a line break of two bytes counted as two", TEXT, 'find_iter(before, b"\\r\\n")', 'find_iter(before, b"\\0")'),
    ("text: a cookie on the second line after code", TEXT, 'if !first.is_empty() && !first.starts_with(b"#") {', "if false {"),
    ("text: no cookie on the second line", TEXT, "    named(first_line(rest).0)\n", "    None\n"),
    ("text: no cookie on the second line after a blank one", TEXT, "if !first.is_empty() && !first.starts_with", "if !first.starts_with"),
    ("text: a line ended by a line feed alone", TEXT, "matches!(byte, b'\\n' | b'\\r')", "matches!(byte, b'\\n')"),
    ("text: a form feed no blank", TEXT, "b' ' | b'\\t' | b'\\x0c'", "b' ' | b'\\t'"),
    ("text: no cookie after an equals sign", TEXT, '.or_else(|| after.strip_prefix(b"="))?', '?'),
    ("text: a cookie's blanks part of its name", TEXT, "let name = after.get(blanks.count()..)?;", "let name = after.get(blanks.count().min(0)..)?;"),
    ("text: a cookie with no name", TEXT, "utf_8(name.get(..length.count())?).filter(|name| !name.is_empty())", "utf_8(name.get(..length.count())?)"),
    ("text: a cookie in code", TEXT, '    comment.strip_prefix(b"#")?;\n', ""),
    ("text: a package's list read past its cookie", DISK, "let text = crate::text(&bytes, version).ok()?;", "let text = std::str::from_utf8(&bytes).ok()?;"),
    ("text: a package's list read as 3.12 reads it", DISK, "let text = crate::text(&bytes, version).ok()?;", "let text = crate::text(&bytes, PyVersion::Py312).ok()?;"),
    ("text: a package in another codec read as what it is in UTF-8", RESOLVE, "let source = self.reading.text(at, self.version);", "let source = self.reading.bytes(at).map(|source| String::from_utf8_lossy(&source).into_owned());"),
    ("escapes: `\\\\u` in a raw format spec read by 3.12", ESCAPES, 'b"NxuU"', 'b"Nx"'),
    ("text: `utf-88` read as UTF-8", TEXT, "rest.is_empty() || rest.starts_with('-')", "true"),
    ("text: what follows UTF-8's name after a dash not read off", TEXT, "rest.is_empty() || rest.starts_with('-')", "rest.is_empty()"),
    ("text: Latin-1 named as it is written", TEXT, '["latin-1", "iso-8859-1", "iso-latin-1"].into_iter().any(is)', "false"),
    ("text: an alias read by a version before it", TEXT, "alias == name && since <= version", "alias == name"),
    ("text: an alias with a dot not found", TEXT, """ || known(&spelled.replace('.', "_"))""", ""),
    ("text: a codec's own name found with a dot in it", TEXT, "modules.contains(&spelled.as_str())", """modules.contains(&spelled.replace('.', "_").as_str())"""),
    ("text: two dashes in a codec's name not read as one", TEXT, ".filter(|part| !part.is_empty())", ".filter(|_| true)"),
    # What CPython refuses when it compiles (task 7, part (b)): the `__future__` imports, the symbol table as it is built,
    # a declaration that cannot be meant, and the code; each branch is held by a pair of recorded cases.
    ("refused: the table's errors not asked", SCOPES, "    if let Some(refused) = walk.refusals.table {", "    if let Some(refused) = walk.refusals.table.filter(|_| false) {"),
    ("refused: the code's errors not asked", SCOPES, "    if let Some(refused) = walk.refusals.code {", "    if let Some(refused) = walk.refusals.code.filter(|_| false) {"),
    ("refused: a declaration's error after the code's", SCOPES, "    )?;\n    if let Some(refused) = walk.refusals.code {", "    ).or_else(|refused| walk.refusals.code.take().map_or(Err(refused), Err))?;\n    if let Some(refused) = walk.refusals.code {"),
    ("refused: the table's last error said", REFUSALS, "            Stage::Table => (&mut self.refusals.table, false),", "            Stage::Table => (&mut self.refusals.table, true),"),
    ("refused: the code of what is never evaluated made", REFUSALS, "            Stage::Code if !self.evaluated => return,\n", ""),
    ("refused: the code's first met said", REFUSALS, "                let earlier = kept.as_ref().is_some_and(|kept| offset < kept.offset);", "                let earlier = false;"),
    ("refused: what 3.14's table refuses, its code's", REFUSALS, "        if self.version < PyVersion::Py314 {\n            Stage::Code", "        if true {\n            Stage::Code"),
    ("refused: what 3.13's code refuses, its table's", REFUSALS, "        if self.version < PyVersion::Py314 {\n            Stage::Code", "        if false {\n            Stage::Code"),
    ("future: an unknown feature read", REFUSALS, "            } else if !FEATURES.contains(&feature) {", "            } else if false {"),
    ("future: braces in the common words", REFUSALS, "                    \"braces\" => Cow::Borrowed(\"not a chance\"),\n", ""),
    ("future: the first import ends them", REFUSALS, "        if !of_future(from, version) {\n            break;\n        }", "        if !of_future(from, version) {\n            continue;\n        }"),
    ("future: a late one read", REFUSALS, "            self.refuse(self.since_3_14(), LATE_FUTURE, from.start());", "            let _ = LATE_FUTURE;"),
    ("future: every one late", REFUSALS, "self.futures.last.is_none_or(|last| last < from.start())", "true"),
    ("future: one with none before it read", REFUSALS, "self.futures.last.is_none_or(|last| last < from.start())", "self.futures.last.is_some_and(|last| last < from.start())"),
    ("future: a package's own read as Python's after 3.12", CHECKS, "    named && (from.level == 0 || version == PyVersion::Py312)", "    named"),
    ("future: a package's own not read as Python's by 3.12", CHECKS, "    named && (from.level == 0 || version == PyVersion::Py312)", "    named && from.level == 0"),
    ("future: a lazy one read", CHECKS, "            Stmt::ImportFrom(from) if self.lazy_future(from) =>", "            Stmt::ImportFrom(from) if self.lazy_future(from) && false =>"),
    ("future: a lazy one before 3.15 in 3.15's words", CHECKS, "from.is_lazy && self.version >= PyVersion::Py315 && of_future", "from.is_lazy && of_future"),
    ("debug: a value for it taken", REFUSALS, "        if name == \"__debug__\" {\n            let message", "        if false {\n            let message"),
    ("debug: deleted in the words of a value", REFUSALS, "            let message = if deleted {", "            let message = if false {"),
    ("debug: a statement's place not said before 3.14", REFUSALS, "        if self.since_3_14() == Stage::Code {\n            self.shadows_debug(name, false, at);", "        if false {\n            self.shadows_debug(name, false, at);"),
    ("debug: a statement's place said from 3.14", REFUSALS, "        if self.since_3_14() == Stage::Code {\n            self.shadows_debug(name, false, at);", "        if true {\n            self.shadows_debug(name, false, at);"),
    ("debug: a name bound to it taken", SCOPES, "            self.shadows_debug(name, false, at);\n        }\n        if self.current.in_target {", "        }\n        if self.current.in_target {"),
    ("debug: deleting it taken", SCOPES, "                    self.shadows_debug(id, true, name.start());", ""),
    ("debug: an attribute of the name taken", SCOPES, "                if attribute.ctx == ExprContext::Store\n", "                if false\n"),
    ("debug: deleting an attribute of the name taken", SCOPES, "                    || deleted && self.since_3_14() == Stage::Table\n", "                    || false\n"),
    ("debug: deleting an attribute refused before 3.14", SCOPES, "                    || deleted && self.since_3_14() == Stage::Table\n", "                    || deleted\n"),
    ("debug: adding to an attribute refused before 3.14", SCOPES, "            Expr::Attribute(target) if self.since_3_14() == Stage::Code => {", "            Expr::Attribute(target) if false => {"),
    ("debug: an argument of the name taken", SCOPES, "                self.shadows_debug(name.id.as_str(), false, keyword.start());", "                let _ = name;"),
    ("debug: an import of the name placed at its alias", SCOPES, "            self.debug_by_the_statement(bound, import.start());\n", ""),
    ("debug: an import from a module placed at its alias", SCOPES, "            self.debug_by_the_statement(bound, from.start());\n", ""),
    ("debug: an alias of the name placed at the name", SCOPES, "                    self.debug_by_the_statement(name.id.as_str(), alias.start());", "                    let _ = name;"),
    ("debug: annotated in parentheses taken", SCOPES, "                    self.debug_by_the_statement(id, assign.start());", ""),
    ("debug: a class pattern's keyword of the name taken", CODE, "            self.shadows_debug(name, false, place);\n", ""),
    ("parameters: one twice", REFUSALS, "        if used.parameter {\n            let what", "        if false {\n            let what"),
    ("parameters: 3.15's words before it", REFUSALS, "            let what = if self.version < PyVersion::Py315 {", "            let what = if false {"),
    ("parameters: one twice placed at its star", SCOPES, "(parameter.name.id.as_str(), parameter.name.start());", "(parameter.name.id.as_str(), parameter.start());"),
    ("parameters: a starred one before the keyword-only", SCOPES, "        for parameter in with_a_default.chain(starred(parameters)) {", "        for parameter in starred(parameters).chain(with_a_default) {"),
    ("parameters: a type's twice", REFUSALS, "        if used.type_parameter {", "        if false {"),
    ("parameters: a type's of the compiler's name", REFUSALS, "        if name == \"__classdict__\" {", "        if false {"),
    ("parameters: a type's with no default after one with one", CODE, "        for param in after.filter(|param| param.default().is_none()) {", "        for param in after.filter(|_| false) {"),
    ("parameters: a type's with no default before one refused", CODE, "params.iter().skip(defaulted.unwrap_or(params.len()));", "params.iter().skip(defaulted.map_or(params.len(), |_| 0));"),
    ("declared: `__debug__` used before", REFUSALS, "            \"__debug__\" => false,\n", ""),
    ("declared: `super` no use of the class", REFUSALS, "            \"__class__\" if self.current.function_like() && self.used(\"super\").referenced => true,\n", ""),
    ("declared: `super` in a class a use of it", REFUSALS, "            \"__class__\" if self.current.function_like() && self.used", "            \"__class__\" if self.used"),
    ("declared: a parameter", REFUSALS, "        let message = if used.parameter {", "        let message = if false {"),
    ("declared: after a use", REFUSALS, "        } else if referenced {", "        } else if false {"),
    ("declared: after an annotation", REFUSALS, "        } else if used.annotated {", "        } else if false {"),
    ("declared: after a value", REFUSALS, "        } else if used.assigned {", "        } else if false {"),
    ("declared: after an import in a module", REFUSALS, "        } else if used.assigned {", "        } else if used.assigned || used.imported {"),
    ("declared: then annotated", REFUSALS, "        if self.current.block != Block::Module {\n            let message = format!(\"annotated", "        if false {\n            let message = format!(\"annotated"),
    ("declared: then annotated in a module", REFUSALS, "        if self.current.block != Block::Module {\n            let message = format!(\"annotated", "        if true {\n            let message = format!(\"annotated"),
    ("declared: annotated in parentheses refused", SCOPES, "                if assign.simple {\n                    self.annotated_elsewhere", "                if true {\n                    self.annotated_elsewhere"),
    ("declared: nonlocal and global taken", SCOPES, "        if used.nonlocal {\n            return Err(format!(\"name '{name}' is nonlocal and global\"));\n        }\n", ""),
    ("declared: nonlocal in a module taken", SCOPES, "            None => Err(\"nonlocal declaration not allowed at module level\".to_owned()),", "            None => Ok(Resolved::Free),"),
    ("declared: nonlocal with no binding taken", SCOPES, "            Some(bound) if !bound.contains(name) => {", "            Some(bound) if !bound.contains(name) && false => {"),
    ("declared: nonlocal of a type parameter taken", SCOPES, "            Some(_) if type_params.contains(name) =>", "            Some(_) if false =>"),
    ("declared: a name bound over a type parameter still one", SCOPES, "            type_params.remove(name);\n", ""),
    ("declared: a type parameter known as none", SCOPES, "            type_params.insert(name.to_owned());\n", ""),
    ("declared: the last of two refused said", SCOPES, ".min_by_key(|&(at, _)| at) {", ".max_by_key(|&(at, _)| at) {"),
    ("declared: a class's own names bound for it", SCOPES, "        new_bound.extend(of_a_class(version)", "        new_bound.extend(COMPILER_NAMES.into_iter().take(1)"),
    ("hidden: a `yield`, an `await` or a `:=` read in one", REFUSALS, "        let message = format!(\"{what} cannot be used within {place}\");\n        self.refuse(Stage::Table, message, at);", "        let message = format!(\"{what} cannot be used within {place}\");\n        let _ = (message, at);"),
    ("hidden: a default called a bound after 3.12", REFUSALS, "            Hides::TypeVariable(_) if self.version == PyVersion::Py312 =>", "            Hides::TypeVariable(_) =>"),
    ("hidden: a constraint by its name on 3.12", REFUSALS, "            Hides::TypeVariable(_) if self.version == PyVersion::Py312 => \"a TypeVar bound\",\n", ""),
    ("hidden: a `yield` in one read", SCOPES, "            Expr::Yield(ExprYield { value, .. }) => {\n                self.not_in_a_hidden_scope(\"yield expression\", expr.start());\n", "            Expr::Yield(ExprYield { value, .. }) => {\n"),
    ("hidden: a `yield from` in one read", SCOPES, "            Expr::YieldFrom(from) => {\n                self.not_in_a_hidden_scope(\"yield expression\", expr.start());\n", "            Expr::YieldFrom(from) => {\n"),
    ("hidden: an `await` in one read", SCOPES, "                self.not_in_a_hidden_scope(\"await expression\", expr.start());\n", ""),
    ("hidden: a `:=` in one read", SCOPES, "                self.not_in_a_hidden_scope(\"named expression\", named.start());\n", ""),
    ("hidden: a constraint called a bound", SCOPES, "            Some(Expr::Tuple(_)) => \"a TypeVar constraint\",\n", ""),
    ("hidden: a lambda or a comprehension in a class's read by 3.12", REFUSALS, "        if self.version == PyVersion::Py312 && self.current.can_see_class {", "        if false {"),
    ("hidden: one in no class's refused", REFUSALS, "        if self.version == PyVersion::Py312 && self.current.can_see_class {", "        if self.version == PyVersion::Py312 && matches!(self.current.block, Block::Hidden(_)) {"),
    ("hidden: one in a string's annotation of a class's generic method refused", SCOPES, "&& self.current.can_see_class && self.evaluated;", "&& self.current.can_see_class;"),
    ("hidden: one in a class's refused after 3.12", REFUSALS, "        if self.version == PyVersion::Py312 && self.current.can_see_class {", "        if self.current.can_see_class {"),
    ("hidden: a lambda in a class's read by 3.12", SCOPES, "        self.not_in_a_class_scope(\"lambda\", lambda.start());\n", ""),
    ("hidden: a comprehension in a class's read by 3.12", SCOPES, "        self.not_in_a_class_scope(\"comprehension\", at);\n", ""),
    ("named: in what is gone through", REFUSALS, "        if self.current.in_iterable {", "        if false {"),
    ("named: in a scope in what is gone through", SCOPES, "        node.in_iterable = self.current.in_iterable;\n", ""),
    ("named: what is gone through never left", SCOPES, "        self.current.in_iterable = was;\n", ""),
    ("named: a target of a `:=` gone through", REFUSALS, "        if used.declared_global || used.nonlocal {\n            let message = format!(\n                \"comprehension", "        if false {\n            let message = format!(\n                \"comprehension"),
    ("named: what this comprehension goes through", SCOPES, "        if self.current.iterates(&entered) {", "        if false {"),
    ("named: what one around goes through", SCOPES, "                if scope.iterates(&entered) {", "                if false {"),
    ("named: any name of a comprehension what it goes through", SCOPES, "used.is_some_and(|used| used.iterated && used.assigned)", "used.is_some_and(|used| used.assigned)"),
    ("named: in a class or a hidden scope", SCOPES, "                    return self.named_in_no_function(block, at);", "                    let _ = Self::named_in_no_function; let _ = block; return;"),
    ("named: in a class in an alias's words", REFUSALS, "            Block::Class => \"in a class body\",\n", ""),
    ("named: in an alias in a bound's words", REFUSALS, "            Block::Hidden(Hides::TypeAlias) => \"in a type alias\",\n", ""),
    ("named: in a generic's bases in a bound's words", REFUSALS, "            Block::Hidden(Hides::TypeParameters) => \"within the definition of a generic\",\n", ""),
    ("place: a `return` anywhere", CODE, "            self.refuse(Stage::Code, \"'return' outside function\", at);", "            let _ = at;"),
    ("place: a value from an async generator", CODE, "            .filter(|_| function.asynchronous && function.yields)", "            .filter(|_| false)"),
    ("place: a value from a generator refused", CODE, "            .filter(|_| function.asynchronous && function.yields)", "            .filter(|_| function.yields)"),
    ("place: a value from an async function refused", CODE, "            .filter(|_| function.asynchronous && function.yields)", "            .filter(|_| function.asynchronous)"),
    ("place: the last value from an async generator said", CODE, "            self.current.returns.get_or_insert(at);", "            self.current.returns = Some(at);"),
    ("place: any `return` in an async generator refused", CODE, "        if value.is_some() {\n            self.current.returns", "        if true {\n            self.current.returns"),
    ("place: a `yield` anywhere", CODE, "            self.refuse(Stage::Code, format!(\"'{what}' outside function\"), at);", "            let _ = at;"),
    ("place: a `yield from` in an async function", CODE, "        } else if what == \"yield from\" && self.current.asynchronous {", "        } else if false {"),
    ("place: a `yield` in an async function refused", CODE, "        } else if what == \"yield from\" && self.current.asynchronous {", "        } else if self.current.asynchronous {"),
    ("place: a `break` or a `continue` anywhere", CODE, "            None => self.refuse(Stage::Code, outside, at),", "            None => {\n                let _ = outside;\n            }"),
    ("place: a loop's `else` in the loop", SCOPES, "        self.current.leaves = was;\n        self.visit_body(orelse);", "        self.visit_body(orelse);\n        self.current.leaves = was;"),
    ("place: a loop never left", SCOPES, "        self.current.leaves = was;\n", "        let _ = was;\n"),
    ("place: a `yield` in a comprehension", REFUSALS, "            _ if !self.current.comprehension() => return,\n", "            _ => return,\n            #[expect(unreachable_patterns)]\n"),
    ("place: a list comprehension's in a generator's words", REFUSALS, "            \"listcomp\" => \"list comprehension\",\n", ""),
    ("place: a set comprehension's in a generator's words", REFUSALS, "            \"setcomp\" => \"set comprehension\",\n", ""),
    ("place: a dict comprehension's in a generator's words", REFUSALS, "            \"dictcomp\" => \"dict comprehension\",\n", ""),
    ("place: 3.15's names of the comprehensions not read", REFUSALS, "self.current.name.trim_matches(['<', '>'])", "self.current.name.as_str()"),
    ("place: a `yield` in a comprehension read", SCOPES, "                self.current.yields = true;\n                self.yield_in_a_comprehension(expr.start());\n            }\n            Expr::YieldFrom", "                self.current.yields = true;\n            }\n            Expr::YieldFrom"),
    ("place: a `yield from` in a comprehension read", SCOPES, "                self.current.yields = true;\n                self.yield_in_a_comprehension(expr.start());\n            }\n            Expr::Await", "                self.current.yields = true;\n            }\n            Expr::Await"),
    ("place: a `yield` leaves no generator", SCOPES, "                self.current.yields = true;\n                self.yield_in_a_comprehension(expr.start());\n            }\n            Expr::YieldFrom", "                self.yield_in_a_comprehension(expr.start());\n            }\n            Expr::YieldFrom"),
    ("place: `await` in a module", REFUSALS, "        let message = if !self.current.function_like() {", "        let message = if false {"),
    ("place: `await` in a function", REFUSALS, "        } else if !self.current.asynchronous && !self.current.comprehension() {", "        } else if false {"),
    ("place: `await` in a comprehension refused", REFUSALS, "        } else if !self.current.asynchronous && !self.current.comprehension() {", "        } else if !self.current.asynchronous {"),
    ("place: `async for` and `async with` anywhere", REFUSALS, "        if !self.current.asynchronous {\n            let message = format!(\"'{what}'", "        if false {\n            let message = format!(\"'{what}'"),
    ("place: `async for` anywhere", SCOPES, "                    self.async_outside(\"async for\", each.start());", ""),
    ("place: `async with` anywhere", SCOPES, "                    self.async_outside(\"async with\", with.start());", ""),
    ("place: an async function not one", SCOPES, "            node.asynchronous = function.is_async;\n", ""),
    ("place: a comprehension that awaits not seen", SCOPES, "                self.current.awaits = true;\n            }\n            Expr::Attribute", "            }\n            Expr::Attribute"),
    ("place: an async comprehension not seen", SCOPES, "                walk.current.awaits |= clause.is_async;\n", ""),
    ("place: an async generator refused", SCOPES, "        if awaits && !generator {", "        if awaits {"),
    ("place: a comprehension that awaits refused anywhere", REFUSALS, "        if self.current.asynchronous || self.current.comprehension() {", "        if self.current.comprehension() {"),
    ("place: one in a comprehension refused there", REFUSALS, "        if self.current.asynchronous || self.current.comprehension() {", "        if self.current.asynchronous {"),
    ("place: one in a comprehension not passed on", REFUSALS, "            self.current.awaits = true;\n        } else {\n            let message = \"asynchronous", "        } else {\n            let message = \"asynchronous"),
    ("import: `*` in a function", REFUSALS, "        if self.current.block != Block::Module {\n            self.refuse(Stage::Table, TOP_LEVEL_STAR, at);", "        if false {\n            self.refuse(Stage::Table, TOP_LEVEL_STAR, at);"),
    ("import: a lazy one in a `try`", REFUSALS, "            _ if self.current.in_try => \"try/except blocks\",\n", ""),
    ("import: a lazy one in a function", REFUSALS, "            Block::Function => \"functions\",\n", ""),
    ("import: a lazy one in a class", REFUSALS, "            Block::Class => \"classes\",\n", ""),
    ("import: a lazy `*`", REFUSALS, "            _ if star => {\n                return self.refuse(Stage::Table, \"lazy from ... import * is not allowed\", at);\n            }\n", ""),
    ("import: a `try` never left", SCOPES, "        self.current.in_try = was;\n", ""),
    ("import: a lazy import anywhere", SCOPES, "            self.lazy_import(\"import\", false, import.start());", ""),
    ("import: a lazy import from a module anywhere", SCOPES, "            self.lazy_import(\"from ... import\", star, from.start());", "            let _ = star;"),
    ("once: `except:` before another", CODE, "            if clause.type_.is_none() {", "            if false {"),
    ("once: `except:` last refused", CODE, "        for handler in before {", "        for handler in handlers {\n            let _ = before;"),
    ("once: a keyword twice", CODE, "                let message = format!(\"keyword argument repeated: {}\", name.id);\n                self.refuse(Stage::Code, message, keyword.start());", "                let _ = keyword;"),
    ("once: two starred targets", CODE, "            (_, Some(_)) => \"multiple starred expressions in assignment\",\n", ""),
    ("once: a starred target refused", CODE, "            (_, Some(_)) => \"multiple starred expressions in assignment\",", "            (Some(_), _) => \"multiple starred expressions in assignment\","),
    ("starred: a target alone in a value's words", CODE, "            ExprContext::Store => STARRED_TARGET,", "            ExprContext::Store if false => STARRED_TARGET,\n            ExprContext::Store => STARRED,"),
    ("starred: one alone read", SCOPES, "                self.starred_alone(starred.ctx, expr.start());\n", ""),
    ("starred: two targets read", SCOPES, "                    self.starred_targets(elts, expr.start());", ""),
    ("starred: values unpacked refused", SCOPES, "                if *ctx == ExprContext::Store {\n                    self.starred_targets", "                if true {\n                    self.starred_targets"),
    ("starred: what may be unpacked refused", SCOPES, "        Expr::Starred(starred) => &starred.value,\n        expr => expr,\n    }\n}\n\n/// The parameters with a star", "        expr => expr,\n    }\n}\n\n/// The parameters with a star"),
    ("pattern: one that takes all before another", CODE, "            self.refuse(Stage::Code, message, takes_all.range.start());", "            let _ = message;"),
    ("pattern: a case that takes all before another", SCOPES, "                self.patterns_after_one_that_takes_all(taken.map(|case| &case.pattern));", "                drop(taken);"),
    ("pattern: a case with a guard takes all", SCOPES, "before_the_last.filter(|case| case.guard.is_none());", "before_the_last.filter(|_| true);"),
    ("pattern: the last case refused", SCOPES, "cases.iter().take(cases.len().saturating_sub(1));", "cases.iter().take(cases.len());"),
    ("pattern: one in an or-pattern takes all", SCOPES, "                self.patterns_after_one_that_takes_all(before_the_last);", "                drop(before_the_last);"),
    ("pattern: the last in an or-pattern refused", SCOPES, "patterns.iter().take(patterns.len().saturating_sub(1));", "patterns.iter().take(patterns.len());"),
    ("pattern: two starred", CODE, "            (_, Some(_)) => \"multiple starred names in sequence pattern\",\n", ""),
    ("pattern: a keyword twice", CODE, "            if keywords.iter().take(at).any(|other| other.attr.id == *name) {", "            if false {"),
    ("order: a definition placed at its decorator", SCOPES, "        let Some(last) = decorators.last() else {\n            return start;\n        };", "        let Some(last) = decorators.last().filter(|_| false) else {\n            return start;\n        };"),
    ("order: a dict's values with their keys", SCOPES, "                keys.chain(dict.items.iter().map(|item| &item.value))\n                    .for_each(|expr| self.visit_expr(expr));", "                drop(keys);\n                dict.items.iter().flat_map(|item| item.key.iter().chain([&item.value])).for_each(|expr| self.visit_expr(expr));"),
    ("order: a dict comprehension's key first", SCOPES, "[value].into_iter().chain(comp.key.as_deref()).collect();", "comp.key.as_deref().into_iter().chain([value]).collect();"),
    ("order: an assignment's value first", SCOPES, "                for target in &assign.targets {\n                    self.visit_expr(target);\n                }\n                self.visit_expr(&assign.value);", "                self.visit_expr(&assign.value);\n                for target in &assign.targets {\n                    self.visit_expr(target);\n                }"),
    ("order: the keyword-only parameters' annotations in their place", SCOPES, "            .chain(starred(of))\n            .chain(of.kwonlyargs.iter().map(|parameter| &parameter.parameter))", "            .chain(of.kwonlyargs.iter().map(|parameter| &parameter.parameter))\n            .chain(starred(of))"),
    # What is left of those that one place shows (task 7, part (c)).
    ("star handler: what leaves a loop around one read", CODE, "            Some(Leaves::StarHandler) => self.refuse(Stage::Code, IN_A_STAR_HANDLER, at),", "            Some(Leaves::StarHandler) => {}"),
    ("star handler: a `return` in one read", CODE, "        } else if self.current.in_star_handler {", "        } else if false {"),
    ("star handler: any handler taken for one", SCOPES, "        if stmt.is_star {\n            self.current.leaves", "        if true {\n            self.current.leaves"),
    ("star handler: never left", SCOPES, "        (self.current.leaves, self.current.in_star_handler) = was;", "        let _ = was;"),
    ("star handler: a loop in one not left alone", SCOPES, "        let was = self.current.leaves.replace(Leaves::Loop);", "        let was = self.current.leaves;\n        self.current.leaves = was.or(Some(Leaves::Loop));"),
    ("star handler: a constant returned placed at its `return`", CODE, "                constant.map_or(at, Ranged::start),", "                constant.map_or(at, |_| at),"),
    ("star handler: a constant on a line below named there", CODE, "                value.is_literal_expr() && self.line(value.start()) == self.line(at)", "                value.is_literal_expr()"),
    ("star handler: any value returned named", CODE, "                value.is_literal_expr() && self.line", "                self.line"),
    ("pattern: an f-string read", CODE, "        if value.is_f_string_expr() || value.is_t_string_expr() {", "        if value.is_t_string_expr() {"),
    ("pattern: a t-string read", CODE, "        if value.is_f_string_expr() || value.is_t_string_expr() {", "        if value.is_f_string_expr() {"),
    ("pattern: a mapping's keys not asked", SCOPES, "                for key in &mapping.keys {\n                    self.matched(\"mapping pattern keys\", key, pattern.start());\n                }", "                let _ = mapping;"),
    ("pattern: a star after too many", CODE, "            (Some((before, true)), None) if before > BEFORE_A_STAR => {", "            (Some((before, true)), None) if before > BEFORE_A_STAR && false => {"),
    ("pattern: a star with no name after too many refused", CODE, "            (Some((before, true)), None) if before", "            (Some((before, _)), None) if before"),
    ("starred: a target after too many", CODE, "            (Some((before, _)), _) if before > BEFORE_A_STAR => {", "            (Some((before, _)), _) if before > BEFORE_A_STAR && false => {"),
    ("starred: a second target said before too many", CODE, "            (Some((before, _)), _) if before > BEFORE_A_STAR => {", "            (Some((before, _)), None) if before > BEFORE_A_STAR => {"),
    ("starred: one too many read", CODE, "const BEFORE_A_STAR: usize = 255;", "const BEFORE_A_STAR: usize = 256;"),
    ("starred: the last that may stand refused", CODE, "const BEFORE_A_STAR: usize = 255;", "const BEFORE_A_STAR: usize = 254;"),
    ("digits: any number read", CHECKS, "    checks.found(too_many_digits(source, tokens));\n", ""),
    ("digits: one too many read", CHECKS, "const MOST_DIGITS: usize = 4300;", "const MOST_DIGITS: usize = 4301;"),
    ("digits: the last that may stand refused", CHECKS, "|| digits <= MOST_DIGITS;", "|| digits < MOST_DIGITS;"),
    ("digits: an underscore counted", CHECKS, "written.bytes().filter(|&byte| byte != b'_').count();", "written.bytes().count();"),
    ("digits: zeros, and other bases, refused", CHECKS, "        let read = written.starts_with('0') || digits", "        let read = digits"),
    ('under a class: a method under two underscores is of its objects', CLASSES, '    if attribute.starts_with("__") && attribute.ends_with("__") {', '    if attribute.is_empty() {'),
    ('under a class: a base is not asked', CLASSES, '        waiting.extend(bases(&class, modules)?);\n', '        waiting.extend(bases(&class, modules).filter(|_| false)?);\n'),
    ('under a class: a base that is not read is none', CLASSES, '        waiting.extend(bases(&class, modules)?);\n', '        waiting.extend(bases(&class, modules).unwrap_or_default());\n'),
    ("under a class: what an annotation announces is the object's, whatever makes the class", CLASSES, '        Some(OfAnObject::Attribute) if more.to_the_class => None,\n', ''),
    ('under a class: a class that may be given names has none it lacks', CLASSES, '        None if more.to_the_class || more.to_an_object ||', '        None if more.to_an_object ||'),
    ('under a class: an object that may be given names has none it lacks', CLASSES, '        None if more.to_the_class || more.to_an_object ||', '        None if more.to_the_class ||'),
    ('under a class: what every class has by `type` is lacking', CLASSES, ' || OF_A_METACLASS.contains(&attribute) => {', ' => {'),
    ('under a class: one of two bindings decides', CLASSES, '        let (defined, imports) = bound(&facts, &first)?;\n        if !defined && imports.is_empty() {', '        let (defined, mut imports) = bound(&facts, &first)?;\n        imports.truncate(1);\n        if !defined && imports.is_empty() {'),
    ('under a class: a name assigned again is the class', CLASSES, '        assigned || more || defined && !is_a_class(facts, name)', '        more || defined && !is_a_class(facts, name)'),
    ('under a class: a module of another platform may give the name', CLASSES, '        if resolution.found == Found::Stdlib {', '        if false {'),
    ('under a class: a `*` import that may give the name does not', CLASSES, '        } else if is_there.is_none() && !leaves_out(', '        } else if false && !leaves_out('),
    ('under a class: a `*` import that lists its names may give any', CLASSES, '        } else if is_there.is_none() && !leaves_out(&given, &resolution.found, name, modules) {', '        } else if is_there.is_none() {'),
    ('under a class: a value of the class is an attribute of its objects', CLASSES, '    if fields.any(|field| field.has_value || field', '    if fields.any(|field| field'),
    ('under a class: a `ClassVar` is an attribute of its objects', CLASSES, '.is_some_and(of_the_class)) {', '.is_some_and(of_the_class) && false) {'),
    ('under a class: an annotation alone says nothing', CLASSES, '        None if annotated => Some(Own::Annotated),\n', ''),
    ('under a class: what else binds a name in the class is not seen', CLASSES, '        None => (!binds(&facts.scopes, &class.qualname, attribute)).then_some(Own::Nothing),', '        None => Some(Own::Nothing),'),
    ("under a class: a name given to the class is its objects'", CLASSES, '    let may_be = stores.on_the_class ||', '    let may_be ='),
    ('under a class: a name given by another name of the class is not seen', CLASSES, 'stores.on_the_class || stores.more.to_the_class && stores.on_another;', 'stores.on_the_class;'),
    ('under a class: a slot says nothing', CLASSES, '                    self.on_self |= slots.texts.iter().any(|slot| slot == self.name);\n', ''),
    ('under a class: slots that are not read hold no more', CLASSES, '                    self.more.to_an_object |= slots.more;\n', ''),
    ("under a class: `self` of every class is the class's", CLASSES, 'it.name == name.id.as_str() && it.of_the_class == of_the_class)', 'it.name == name.id.as_str() && of_the_class)'),
    ('under a class: `cls` is no class', CLASSES, '                    || self.is_receiver(expression, true)\n', ''),
    ('under a class: `__class__` is no class', CLASSES, '                    || name.id == "__class__" && self.in_the_class()\n', ''),
    ('under a class: `type(self)` is no class', CLASSES, '            _ => object_of(expression).is_some_and(|object| self.is_receiver(object, true)),', '            _ => false,'),
    ('under a class: the class of any object is not seen given a name', CLASSES, 'self.is_the_class(on) || object_of(on).is_some();', 'self.is_the_class(on);'),
    ('under a class: `setattr` gives nothing', CLASSES, '                    "setattr" | "vars" => self.is_its_own(call.arguments.args.first()),\n', ''),
    ('under a class: `setattr` on another object gives names', CLASSES, '                    "setattr" | "vars" => self.is_its_own(call.arguments.args.first()),', '                    "setattr" | "vars" => true,'),
    ('under a class: code that is run gives nothing', CLASSES, '                    "exec" | "eval" => self.in_the_class(),\n', ''),
    ('under a class: `__dict__` gives nothing', CLASSES, '                    "__dict__" => self.is_its_own(Some(on)),\n', ''),
    ('under a class: `__dict__` of another object gives names', CLASSES, '                    "__dict__" => self.is_its_own(Some(on)),', '                    "__dict__" => true,'),
    ('under a class: `object.__setattr__` gives nothing', CLASSES, '                    "__setattr__" => self.in_the_class(),\n', ''),
    ('under a class: a class handed on is given nothing', CLASSES, '            _ if self.is_the_class(expression) => self.more.to_the_class = true,\n', ''),
    ('under a class: what only reads a class may give it names', CLASSES, '                if only_asks.contains(&called) {', '                if false {'),
    ('under a class: a function read off another only reads the class', CLASSES, 'Expr::Attribute(attribute) => (attribute.attr.as_str(), ONLY_ASK_OF),', 'Expr::Attribute(attribute) => (attribute.attr.as_str(), ONLY_ASK),'),
    ("under a class: a class in a text's values is handed on", CLASSES, '            Expr::BinOp(operation) if operation.op == Operator::Mod => {', '            Expr::BinOp(operation) if operation.op == Operator::Mod && self.within.is_empty() => {'),
    ('under a class: a class in an annotation is handed on', CLASSES, "    fn visit_annotation(&mut self, _: &'a Expr) {}\n", ''),
    ('under a class: a decorator is not read', CLASSES, '            decorators.for_each(|decorator| self.visit_expr(&decorator.expression));\n', '            let _ = decorators;\n'),
    ('under a class: a decorator that nobody knows, and a metaclass, give the class nothing', CLASSES, '        to_the_class: !is_plain || has', '        to_the_class: is_plain && !is_plain || has'),
    ('under a class: a metaclass gives the class nothing', CLASSES, '        }) && keywords.all(|keyword| {', '        }) && keywords.take(0).all(|keyword| {'),
    ('under a class: `ABCMeta` gives the class names', CLASSES, '                &["abc.ABCMeta"],', '                &[],'),
    ('under a class: `__init_subclass__` gives nothing', CLASSES, ' || has("__init_subclass__"),', ','),
    ('under a class: `__getattr__` serves nothing', CLASSES, '        to_an_object: has("__getattr__") ||', '        to_an_object:'),
    ('under a class: a first parameter of any name makes a method', CLASSES, '    if first.name != "self" || !positional {', '    if !positional {'),
    ('under a class: a `*self` makes a method', CLASSES, '    if first.name != "self" || !positional {', '    if first.name != "self" {'),
    ('under a class: a decorator that nobody knows leaves a method', CLASSES, '        } else if !LEAVE_A_METHOD.contains(&known) {', '        } else if false {'),
    ('under a class: a base that gives nothing is not read', CLASSES, '            if qualified.is_some_and(|name| GIVE_NOTHING.contains(&name)) {', '            if false {'),
    ("under a class: a relative import's module is no base's", CLASSES, '                match resolution.submodule {', '                match resolution.submodule.filter(|_| false) {'),
    ('under a class: what an object has passes', DEFINED, '        (Is::OfAnObject(what), false) => Some(', '        (Is::OfAnObject(what), false) if what.is_empty() => Some('),
    ('under a class: a name an object has may be declared missing', DEFINED, '        (Is::There(what, None) | Is::OfAnObject(what), true) => {', '        (Is::OfAnObject(_), true) => None,\n        (Is::There(what, None), true) => {'),
    ("under a class: a name that no class has passes", DEFINED, "        Some(Under::Nothing) => {", "        Some(Under::Nothing) if !attribute.is_empty() => {}\n        Some(Under::Nothing) => {"),
    ("under a class: a name declared missing from a class said to be from nowhere", DEFINED, "                Part::Holder(class.to_owned()),", "                Part::Nothing,"),
    ('under a class: an `except` that names the class hands it on', CLASSES, '        let ExceptHandler::ExceptHandler(handler) = handler;\n', '        let ExceptHandler::ExceptHandler(handler) = handler;\n        handler.type_.iter().for_each(|named| self.visit_expr(named));\n'),
    ('under a class: what an `except` does is not read', CLASSES, '        self.visit_body(&handler.body);\n', '        self.visit_body(&handler.body[..0]);\n'),
    ('under a class: what only asks is not read in its keywords', CLASSES, '                    let given = call.arguments.args.iter().chain(keywords);', '                    let given = call.arguments.args.iter().chain(keywords.take(0));'),
    ('under a class: a class met by a second way is not known', CLASSES, '        if !met.insert((path.clone(), first.clone())) {\n            continue;', '        if !met.insert((path.clone(), first.clone())) {\n            return None;'),
    ('under a class: a base inside a class taken from elsewhere is not read', CLASSES, '                    None => classes(\n                        &module,\n                        &resolution.found,\n                        &format!("{taken}.{rest}"),\n                        modules,\n                    )?,', '                    None => return None,'),
    # A read of a name through an import, which counts as an import of what it reads (bug 0979).
    ('reads: none counts as an import', CYCLES, '        self.link_reads(node, at, facts, known);\n', ''),
    ("reads: a name of two values is the import's", CYCLES, 'let mut doubt = reading.given.map(|name| {', 'let mut doubt = reading.given.filter(|_| false).map(|name| {'),
    ('reads: one is surer than the import it goes through', CYCLES, '            doubt = doubt.or_else(|| statement.clone());', '            let _ = statement;'),
    ('reads: why it is not known is said of an import', CYCLES, 'let why = why.replacen("what `` imports is not known", &not_known, 1);', 'let why = why.clone();'),
    ('reads: one that is not known leads there for certain', CYCLES, '            if doubt.is_some() {\n', '            if false {\n'),
    ('reads: what a statement leads to is a way of it too', CYCLES, 'let own = one.ways.iter().map(|way| way - led);', 'let own = one.ways.iter().map(|way| way | led);'),
    ('reads: what may be any module leads nowhere', CYCLES, '            link.any |= one.any;\n', ''),
    ('reads: the cause of what an import does not say is at the top of the file', CYCLES, '                Some((link.line, why))\n', '                Some((1, why))\n'),
    ('reads: each of two that lead to one is said', CYCLES, '            if !led.holds(&link) {', '            if true {'),
    ('reads: one that may be any module is said beside its import', CYCLES, '            && (self.any || !link.any)', '            && !link.any'),
    ('reads: one that alone may be any module is not said', CYCLES, '            && (self.any || !link.any)', ''),
    ('reads: one that may lead elsewhere is not said', CYCLES, '            && link.possible().is_subset(&self.possible)\n', ''),
    ('reads: one that leads for certain where a statement may is not said', CYCLES, '        link.certain().is_subset(&self.certain)\n            && ', '        '),
    ('reads: the advice of an import is given for one', CYCLES, '                let how = match link.read {', '                let how = match false {'),
    ("reads: a cycle by one is said to be an import's", CYCLES, 'if link.read { "the read of " } else { "" }', 'if false { "the read of " } else { "" }'),
    ('reads: one for type checking alone counts', READS, '        if read.type_checking || read.resolved.lookup.is_none() {', '        if read.resolved.lookup.is_none() {'),
    ('reads: an annotation that is never evaluated counts', READS, '        if read.type_checking || read.resolved.lookup.is_none() {', '        if read.type_checking {'),
    ('reads: one in a function counts where deferred imports do not', READS, '        if ignoring && later {', '        if false {'),
    ('reads: what is imported for type checking alone is loaded', READS, '            if import.context.type_checking {', '            if false {'),
    ('reads: what a statement loads is loaded wherever it stands', READS, '    by.any(|made| made.contains(&read.at))', '    by.next().is_some()'),
    ('reads: the import that gives a name has not been made', READS, '                || is_given([&statements.modules, &statements.taken], &to, givers);', ';'),
    ('reads: what one of the imports that give a name loads is loaded by each', READS, '(givers.iter()).all(|giver|', '(givers.iter()).any(|giver|'),
    ('reads: a statement is made before what stands above it', FACTS, '            alias.start().to_usize()..end.to_usize(),', '            0..end.to_usize(),'),
    ('reads: a statement is made for what stands behind its block', FACTS, '        let end = body.last().map_or(around.0, Ranged::end);', '        let end = TextSize::of(self.source);'),
    ('reads: a statement below a block is made for nothing', FACTS, '        self.block = around;', '        let _ = around;'),
    ('reads: a statement in the body of a `try` is made for nothing in its `else`', FACTS, '        self.visit_block(&stmt.body, &stmt.orelse);', '        self.visit_body(&stmt.body);'),
    ('reads: a statement in the body of a `try` is made for its handlers', FACTS, '(end, after.unwrap_or_default());', '(end, after.map_or_else(TextRange::default, |after| TextRange::new(end, after.end())));'),
    ('reads: a statement under an `if` in the body of a `try` is made for its `else`', FACTS, '(end, after.unwrap_or_default());', '(end, after.unwrap_or(around.1));'),
    ('reads: one that asks for another module is not looked into', READS, 'by.clone(), asks))', 'by.clone(), Vec::<(Option<String>, Option<String>)>::new()))'),
    ('reads: one is asked for by a function alone', READS, '!asked.insert((sure, later, by', '!asked.insert((sure, false, by'),
    ('reads: what a function imports is led to as the module loads', CYCLES, '            link.later = later;', '            link.later = false;'),
    ('reads: what a function reads is led to as the module loads', CYCLES, '(link.read, link.later) = (true, reading.later);', '(link.read, link.later) = (true, false);'),
    ('reads: what a function imports is led to for a read made before it', CYCLES, '        if !link.later {', '        if true {'),
    ("reads: what a function imports is not led to for a function's read", CYCLES, '        if later { &self.every } else { &self.loading }', '        if false { &self.every } else { &self.loading }'),
    ('reads: `import a.b as c` binds `a`', READS, '                (None, None) => first_name(&module),', '                (None, _) => first_name(&module),'),
    ('reads: `import a.b` binds `a.b`', READS, '                (None, None) => first_name(&module),', '                (None, None) => module.clone(),'),
    ('reads: a package over a module that is loaded is not loaded', READS, '        for loaded in over.chain([module]) {', '        for loaded in over.take(0).chain([module]) {'),
    ('reads: what a `from` import takes is not loaded', READS, '                || !taken.either && is_made(statements.taken.get(&to), read)\n', ''),
    ('reads: what a `from` import may take is loaded', READS, '!taken.either && is_made(statements.taken.get(&to), read)', 'is_made(statements.taken.get(&to), read)'),
    ('reads: a relative import is of no package by the path alone', READS, '            let located = modules.located(file, import);', '            let located = std::borrow::Cow::Borrowed(import);'),
    ('reads: a module by the path alone has no package that runs', READS, '    let own = modules.name_of(file).unwrap_or_default();', '    let own = modules.resolver.module_of(file).map_or_else(String::new, |(own, _)| own);'),
    ('reads: a package over the module that reads has run', READS, '            let is_over = self.own.starts_with(&format!("{to}."));', '            let is_over = false;'),
    ('reads: a module that a statement loads is asked for as one over the reader is', READS, '            let is_over = self.own.starts_with(&format!("{to}."));', '            let is_over = true;'),
    ('reads: a name that a package sets itself is its module', READS, ' && other.takes != Takes::Bound', ''),
    ('reads: a module that no statement loads asks nothing of its package', READS, '            if !taken.is_module || !is_loaded {', '            if !taken.is_module {'),
    ('reads: a name of a package asks nothing of it', READS, '            if !taken.is_module || !is_loaded {', '            if !is_loaded {'),
    ("reads: a name that is given another too is an import's alone", READS, '    resolved.aliases.is_empty() && !resolved.value', '    !resolved.value'),
    ("reads: a name that is given a value too is an import's alone", READS, '    resolved.aliases.is_empty() && !resolved.value', '    resolved.aliases.is_empty()'),
    ('author: an element without an answer is passed over', AUTHOR, '            if values.len() != asked.len() {', '            if values.len() > asked.len() {'),
    ('author: one answer too many is passed over', AUTHOR, '            if values.len() != asked.len() {', '            if values.len() < asked.len() {'),
    ('author: what is none of the three answers is a no', AUTHOR, '        _ => None,\n    }\n}', '        _ => Some(Said::No),\n    }\n}'),
    ('author: a list of no cause is an answer', AUTHOR, '        Value::Array(causes) if !causes.is_empty() => {', '        Value::Array(causes) => {'),
    ('author: a cause that says nothing is one', AUTHOR, '                (!cause.message.trim().is_empty()).then_some(Undecided {', '                true.then_some(Undecided {'),
    ('author: a cause with more to it is read as one', AUTHOR, '#[serde(deny_unknown_fields)]\nstruct Cause {', 'struct Cause {'),
    ('author: a function is asked of an element again', AUTHOR, '            .filter(|about| !said.contains_key(&about.nth))', '            .filter(|_| true)'),
    ('author: what two functions say is one', AUTHOR, '        let said = self.said.entry(written.id).or_default();', '        let said = self.said.entry(written.id.min(0)).or_default();'),
    ('author: a call asks of all at once', AUTHOR, 'const AT_ONCE: usize = 2048;', 'const AT_ONCE: usize = 1 << 20;'),
    ('author: a condition is read as a filter', AUTHOR, '            Some(_) => Kind::Condition,', '            Some(_) => Kind::Filter,'),
    ('author: what a function carries that nothing reads passes', AUTHOR, '        if let Some(other) = given.keys().find(|key| !known.contains(&key.as_str())) {', '        if let Some(other) = given.keys().find(|key| key.is_empty()) {'),
    ('author: an empty description passes', AUTHOR, '            text.filter(|text| !text.trim().is_empty())', '            text'),
    ('author: a condition over the whole selection is judged', AUTHOR, '            (Some("predicate"), None) | (Some("condition"), Some(_)) => {}', '            (Some("predicate"), None) | (Some("condition"), _) => {}'),
    ("author: a predicate with a finding's words is one", AUTHOR, '            (Some("predicate"), None) | (Some("condition"), Some(_)) => {}', '            (Some("predicate"), _) | (Some("condition"), Some(_)) => {}'),
    ('author: what a predicate cannot judge is no cause', JUDGE, '            Some(Said::Unknown(causes)) => at_it(causes, element, self.modules),', '            Some(Said::Unknown(_)) => Vec::new(),'),
    ('author: what a condition cannot judge is no cause', JUDGE, '                    judged.causes.extend(at_it(causes, element, modules));\n', ''),
    ('author: a cause stands where the host says', JUDGE, '        line: line_of(line),\n        element: name.clone(),\n        ..said.clone()', '        ..said.clone()'),
    ('author: a cause goes by the name the host gives', JUDGE, '        element: name.clone(),\n        ..said.clone()', '        ..said.clone()'),
    ('author: a cause is in the file the host says', JUDGE, '    let at = |said: &Undecided| Undecided {\n        file: element.file.named(),\n', '    let at = |said: &Undecided| Undecided {\n'),
    ('author: a call has no record to be asked by', JUDGE, '            What::Call(call) => Of::Call(call),\n', ''),
    ('author: what is of one file is cut from the text of the first', AUTHOR, '                .chunk_by(|one, next| std::ptr::eq(one.file, next.file))', '                .chunk_by(|_, _| true)'),
    ('author: a call is refused by a name it may not have', AUTHOR, 'format!("the call at {}:{}", self.file.path, call.line)', 'format!("`{}`", call.callee)'),
    ('author: a predicate that was not asked says no', JUDGE, '            None => vec![not_asked(self.written, element, self.modules)],', '            None => Vec::new(),'),
    ('author: a condition that was not asked holds', JUDGE, '                None => judged.causes.push(not_asked(written, element, modules)),', '                None => {}'),
    ('author: an element a filter cannot judge is not asked about', JUDGE, '                        && membership(&filters, Op::All, element) != Membership::No;', '                        && membership(&filters, Op::All, element) == Membership::Yes;'),
    ("author: what the engine's filters leave out is asked about", JUDGE, '                        && membership(&filters, Op::All, element) != Membership::No;', '                        ;'),
    ('author: what an earlier predicate leaves out is asked about', JUDGE, '            about.retain(|about| answers.of(written, about.nth) != Some(&Said::No));\n', ''),
    ('author: a condition of a rule that asserts nothing is asked', JUDGE, '        if self.asserts_nothing().is_none() {\n            self.ask_conditions', '        if true {\n            self.ask_conditions'),
    ('author: a condition is asked of what the first run selects alone', JUDGE, 'picked.iter().flat_map(|run| &run.selected)', 'picked.iter().take(1).flat_map(|run| &run.selected)'),
    ('author: a condition is asked twice of what two runs select', JUDGE, '        selected.dedup_by_key(|element| element.nth);\n', ''),
    ('author: an element with no record passes a predicate', JUDGE, '        if matches!(element.what, What::Unread) {\n            return Vec::new();\n        }\n        match said_of', '        if element.about().is_none() {\n            return Vec::new();\n        }\n        match said_of'),
    ('author: an element with no record holds of a condition', JUDGE, '            match said_of(written, element, answers) {', '            if element.about().is_none() {\n                continue;\n            }\n            match said_of(written, element, answers) {'),
    ('author: what a function threw is a refusal', JUDGE, '            threw @ Stopped::Threw(_) => threw,', '            Stopped::Threw(why) => Stopped::Refused(why),'),
    ("author: a selection asks no function of the author's", JUDGE, '        let answers = rule.ask_predicates(project, &modules, &kept.owners, host)?;\n        let selected', '        let answers = Answers::default();\n        let selected'),
    ("held: what a call of a dotted name gives a name is told from what no name says (bug 1009)", SCOPES, "        Expr::Call(call) if is_loaded_name(&call.func) => Some(Assigned::Held(call.start())),\n", ""),
    ("held: a name given an item's or a tuple's value too is not said to be given calls alone", NAMES, "    !assigned.iter().any(other)", "    true"),
    ("held: `__import__` of a dotted name returns the first of its packages", IMPORTS, "        Names::Yes(_) => [returned(&call.as_import, false, None), None],", "        Names::Yes(_) => [returned(&call.as_import, true, None), None],"),
    ("held: `__import__` with a `fromlist` returns the module itself", IMPORTS, "            ByName::From(module, _) | ByName::Of(module) if !itself => (module, true),", "            ByName::From(module, _) | ByName::Of(module) if !itself => (module, false),"),
    ("held: a call whose function is being asked is not asked again", MODULES, "        if !self.holding.borrow_mut().insert(key.clone()) {", "        if !self.holding.borrow_mut().insert(key.clone()) && false {"),
    ("held: a name that is the module is what no call gives", WAYS, "        let told = if held.is_empty() { told } else { &followed };", "        let told = if true { told } else { &followed };"),
    ("held: a name given what another call returns too holds what no name says", WAYS, "        let alone = told.held_alone && held.len() == told.held.len();", "        let alone = told.held_alone;"),
    ("held: a name that is the module alone holds no value", WAYS, "            value: told.value && !alone,", "            value: told.value,"),
    ("held: the module stands beside what else the name is given", WAYS, "            followed: true,", "            followed: false,"),

    ("taken: what is taken of a call of a dotted name is a read (bug 1012)", FACTS, "            let dotted = is_dotted(&attribute.value) || taken_of_a_call(expr).is_some();", "            let dotted = is_dotted(&attribute.value);"),
    ("taken: the call that something is taken of is the one within", FACTS, "            true => resolution.held_at.iter().filter_map(within).collect(),", "            true => resolution.held_at.iter().filter_map(call_at).collect(),"),
    ("taken: of two reads that start at one place a name is given the one around", FACTS, "        let index = places.partition_point(|reference| reference < place);", "        let index = places.partition_point(|reference| reference <= place).saturating_sub(1);"),
    ("taken: the call is read for what it holds", FACTS, "            if let Some(call) = the_call_under(expr) {\n                self.visit_expr(call);\n            }", "            if let Some(_call) = the_call_under(expr) {}"),
    ("taken: a decorator's call is the one around the call it is taken of, so it is recorded first", FACTS, "            self.called_as_a_decorator(&decorator.expression);\n            self.visit_decorator(decorator);\n        }\n        if let Some(type_params) = &function.type_params {", "            self.visit_decorator(decorator);\n            self.called_as_a_decorator(&decorator.expression);\n        }\n        if let Some(type_params) = &function.type_params {"),
    ("taken: a class's decorator is recorded before the call it is taken of too", FACTS, "            self.called_as_a_decorator(&decorator.expression);\n            self.visit_decorator(decorator);\n        }\n        if let Some(type_params) = &class.type_params {", "            self.visit_decorator(decorator);\n            self.called_as_a_decorator(&decorator.expression);\n        }\n        if let Some(type_params) = &class.type_params {"),
    ("taken: what a call returns is a function's own name, which no `*` import gives", FACTS, "            in_a_function: true,", "            in_a_function: false,"),
    ("held: a call that may be of a function that imports by name gives the module in doubt", IMPORTS, "            Some(why) => Held::Perhaps(import, why.to_owned()),", "            Some(_) => return None,"),
    ("held: such a call is read as `import_module` reads what it is given", IMPORTS, "            returned(&call.as_import_module, true, Some(why)),", "            None,"),
    ("held: and as `__import__` reads it", IMPORTS, "            returned(&call.as_import, false, Some(why)),", "            None,"),
    ("held: the doubt is a way that is doubted", WAYS, "                        ways.add(to, Stand::DOUBTED, Some(&why.as_str().into()));", "                        ways.add(to, Stand::SURE, None);"),
    ("held: a call that writes a module's name and not the rest gives what is not known", IMPORTS, "                return Some(Held::NotKnown(doubt.map_or(unwritten, str::to_owned)));", "                return None;"),
    ("held: what is not known is said whatever is asked for", WAYS, "                    lacked: None,\n                    unread: true,\n                }),", "                    lacked: None,\n                    unread: false,\n                }),"),
    ("held: a module that nobody knows is no doubt where nothing is taken of it", MEANT, "                (gap.unread && (gap.part.is_some() || of_a_module)).then(|| gap.why.to_string())", "                gap.unread.then(|| gap.why.to_string())"),
    ("held: read alone it is the doubt where a module is asked for", MEANT, "        let of_a_module = asked.names.iter().any(is_a_module);", "        let of_a_module = false;"),
    ("held: `__import__` of a name with no dot returns that module whatever its `fromlist`", FACTS, "            Some(None) if !name.contains('.') => ByName::Of(name),", "            Some(None) if false => ByName::Of(name),"),
    ("held: of a name with dots it is not known which module the call returns", FACTS, "            Some(None) if !name.contains('.') => ByName::Of(name),", "            Some(None) => ByName::Of(name),"),
]


def copy_tree(into: pathlib.Path) -> None:
    # Fresh timestamps (`shutil.copy`, not `copy2`): a copy that kept the sources' would look older
    # than the last run's sabotaged build in the target folder, and Cargo would take that build.
    for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "clippy.toml"):
        shutil.copy(NATIVE / name, into / name)
    for name in ("crates", "vendor", "conformance/replay", "conformance/cases/py-facts", "conformance/cases/py-names",
                 "conformance/cases/py-parse", "conformance/cases/py-patterns", "conformance/cases/py-resolve", "conformance/cases/py-rules"):
        # Links kept as links: the resolution fixture holds a dangling one on purpose.
        shutil.copytree(NATIVE / name, into / name, copy_function=shutil.copy, symlinks=True)
    # The one recorded file the kernel's unit tests build in (`report.rs`).
    (into / "conformance/cases/kernel").mkdir(parents=True)
    shutil.copy(NATIVE / "conformance/cases/kernel/dispatchRule.json", into / "conformance/cases/kernel/dispatchRule.json")


# The seconds one command of a row may take, so that a row that never ends stops: so many times what the whole baseline of the same
# run took, which holds its first build, and never under the least. A number of its own meant another thing on each machine: a
# busy one ran past it with no test that failed, and the row was called red (bug 1217).
TIMES, LEAST = 4, 600


def longest_of(baseline: float) -> float:
    """The seconds a command of a row may take, by what the baseline took."""
    return max(LEAST, TIMES * baseline)


def of_seam(path: str) -> bool:
    """Whether the seam's tests are the ones that must go red under a row that breaks this file."""
    return path.startswith((SEAM, POOL))


def of_corpora(path: str) -> bool:
    """Whether what a row breaks is how eess-md's engine names a corpus, which its own tests and the seam's hold."""
    return path.startswith(MD) or path == f"{SEAM}/src/md.rs"


def run(tree: pathlib.Path, target: str, broken: str = "", longest: float | None = None) -> subprocess.CompletedProcess:
    """The crate's unit tests and its case runners, then the kernel's walk and reader tests: red if
    either is. For a row that breaks the seam or a library's pool (`broken`, its file), the seam's tests
    alone, for one that breaks what eess-gherkin, eess-mermaid or eess-crossvalidate answers the kernel's end of a rule, the seam's
    of that, and for one that
    breaks how eess-md names a corpus, that crate's and the seam's of it: no other crate's reach it. For one
    that breaks which finding the seam names as listed or in use, its tests of that alone, which no other test asks. For one that
    breaks how a receipt handed as columns is filtered, the seam's tests, which hand one; for one that
    breaks how a run, a baseline, a fix or a preset ends over its waivers, or how a rule's list is read and said, the kernel's tests of that, and for one that
    breaks which files eess-ts's source of waivers names, or which an import alone brought in, that crate's tests of it, and for one that
    breaks what eess-ts blanks before its waivers are read, that crate's tests of its reader. Each command of it takes `longest` seconds
    at most, where that is given (`subprocess.TimeoutExpired`)."""
    env = dict(os.environ, CARGO_TARGET_DIR=target)
    if broken in (GHERKIN, MERMAID, CROSSVALIDATE):
        return subprocess.run(
            ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-seam", "--test", "seam", "recorded_context"],
            cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
        )
    if of_corpora(broken):
        held = subprocess.run(
            ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-md-native", "--lib", "--", "cmd::", "written_tests::", "adr_rule::"],
            cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
        )
        if held.returncode != 0:
            return held
        return subprocess.run(
            ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-seam", "--test", "seam", "named_corpora"],
            cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
        )
    if broken == TS_READER or broken.startswith(TS_MASK):
        return subprocess.run(
            ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-ts-native", "--lib", "reader::tests::"],
            cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
        )
    if broken in (TS_WAIVERS, TS_SERVE, TS_PROJECT, TS_HELD):
        return subprocess.run(
            ["cargo", "test", "-q", "--offline", "--locked", "-p", "eess-ts-native", "--lib", "--", "a_waiver_that_waives_nothing_is_found", "brought_into_a_project_taken_in_hand"],
            cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
        )
    if broken in (CLI, REPORT, SESSION, FILTERS, KERNEL_WORDS, READER):
        ends = subprocess.run(
            ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-kernel-native", "--lib", "--", "waiver", "did_not_judge", "takes_the_finding_first", "entry", "exclusion_in_use", "exclusions_that_suppress", "silent_declares", "the_shared_steps_are_read", "a_pattern_is_written"],
            cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
        )
        if ends.returncode != 0 or broken in (CLI, REPORT, KERNEL_WORDS):
            return ends
    if broken == CALLS:
        return subprocess.run(
            ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-seam", "--lib", "--test", "seam", "--", "each_configuration_finding_listed", "a_door_that_ends_no_run"],
            cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
        )
    threads = ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-seam", "--test", "threads"]
    if of_seam(broken) or broken == ROWS_FILTERED:
        seam = subprocess.run([*threads, "--lib"], cwd=tree, env=env, capture_output=True, text=True, timeout=longest)
        if seam.returncode != 0:
            return seam
        return subprocess.run(
            ["cargo", "test", "-q", "--offline", "--locked", "-p", "eess-kernel-native", "--test", "pool_started"],
            cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
        )
    if broken in (DOOR, DERIVED):
        # The kernel's own tests of the two first: they hold nearly all of their rows and end in seconds, and the laws take minutes.
        door = subprocess.run(
            ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-kernel-native", "--lib", "--", "door::", "derived::"],
            cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
        )
        if door.returncode != 0:
            return door
    crate = subprocess.run(
        ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-py-native", "--lib", "--test", "parse_cases", "--test", "facts_cases",
         "--test", "resolve_cases", "--test", "resolve_limits", "--test", "rule_cases", "--test", "words", "--test", "rests", "--test", "reads_once", "--test", "parses_once", "--test", "readings_once", "--test", "one_read_held", "--test", "author"],
        cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
    )
    if crate.returncode != 0:
        return crate
    # The laws take longest, so they are asked only of a row the cases pass.
    laws = subprocess.run(
        ["cargo", "test", "-q", "--offline", "--locked", "--no-fail-fast", "-p", "eess-py-native", "--test", "rule_laws", "--test", "rule_runs"],
        cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
    )
    if laws.returncode != 0:
        return laws
    # Not the one that reads this repository's records, which the copy has none of: it would be red whatever the row breaks.
    kernel = subprocess.run(
        ["cargo", "test", "-q", "--offline", "--locked", "-p", "eess-kernel-native", "--lib", "--", "file_walk", "recorded_rule", "terminal",
         "exclusion_comments", "derived::", "door::", "filters::", "glob_syntax::", "undecided::", "notes::", "dedupe::", "jsre::", "bounded::", "words::", "--skip", "both_copies_filter_as_eess_does"],
        cwd=tree, env=env, capture_output=True, text=True, timeout=longest,
    )
    if kernel.returncode != 0:
        return kernel
    # What only a thread that is not the library's own tells: a part asked for where no pool is named.
    return subprocess.run(threads, cwd=tree, env=env, capture_output=True, text=True, timeout=longest)


RED, SURVIVED, NO_ANSWER = "red", "SURVIVED", "NO ANSWER"


def answer_of(ask) -> tuple[str, str, list[str]]:
    """What a row's run says of it: what it is, by what, and every test that failed. It is red only by a test that failed or a comparison
    that differs, and by its name: a run that ends in another way (past its time, in a build that fails, killed) says nothing of whether
    any test holds the rule, and is no answer (bug 1217)."""
    try:
        result = ask()
    except subprocess.TimeoutExpired as past:
        return NO_ANSWER, f"ran past {past.timeout:.0f} s", []
    if result.returncode == 0:
        return SURVIVED, "", []
    out = result.stdout + result.stderr
    if "could not compile" in out:
        return NO_ANSWER, "did not build", []
    # Every test the row reds (`--no-fail-fast`), so which suite holds it can be read here: one that panics, one that runs out of
    # its stack, and one that ends in an error, which only the harness's own list names.
    listed = [name for held in re.findall(r"^failures:\n((?:    \S+\n)+)", out, re.M) for name in held.split()]
    held = sorted({*re.findall(r"thread '([^']+)'[^\n]*(?:panicked|has overflowed its stack)", out), *listed})
    differ = re.search(r"\b[1-9]\d* of \d+ differ", out)
    # Which test, and its first line of complaint, when no comparison counted.
    panicked = re.search(r"thread '([^']+)'[^\n]*panicked at [^\n]*\n([^\n]*)", out)
    by = differ.group(0) if differ else f"{panicked.group(1)}: {panicked.group(2)[:60]}" if panicked else held[0] if held else ""
    last = next((line for line in reversed(out.splitlines()) if line.strip()), "")
    return (RED, by, held) if by else (NO_ANSWER, f"no test named, exit {result.returncode}: {last.strip()[:80]}", [])


def dead_rows(rows: list[tuple[str, str, str, str]], read) -> list[str]:
    """Each row whose text its file holds other than exactly once, with how many times."""
    texts = {path: read(path) for path in {row[1] for row in rows}}
    return [f"{what} ({path}: {texts[path].count(old)} times)" for what, path, old, _ in rows if texts[path].count(old) != 1]


# A coarse floor, for a run with no base to read the rows of (a push, where the merge base is the head itself): a
# matrix emptied, or cut to a few, guards nothing and must not pass `--check` (the enforcement review of #399, its
# I3). It is not the number of rows and is not raised with each row: that number was written here by hand, every
# branch that added a row edited it, and two that raised it to one number merged with no conflict and left it too low.
# What holds each row is `gone`, against the merge base. Raise this at a release, never lower it to pass.
FLOOR = 1500

# The rows taken out on purpose, each with why: `(what the row broke, why it is gone)`. A row the merge base holds
# and the matrix no longer does is a fault unless it is named here, so a row cannot leave unseen. A row given another
# name is retired as `"renamed: <its new name>"`, and that name must be a row the base did not hold, claimed by this
# retirement alone. A reason is never blank, and one reason retires at most `SHARED` rows: that limit is against a
# pasted reason, no more, for nothing here can judge what a reason says. What a reader has against a cut is the
# number the OK line prints (`N held, M retired`) and the names in the diff. An entry may be deleted once the base no longer holds its row, which is
# housekeeping and never needed for green: one left behind names nothing and is not a fault, a `renamed:` one too (its new
# name is judged only while the base still holds the old), for a fault there would red every open branch the day after
# its row's pull request merged, and a misspelt name is seen at once: its row is then reported gone.
RETIRED: list[tuple[str, str]] = [
    ("waivers: a rule's over columns not read from the request's folder", "a receipt in columns and one as it comes read their waivers in one place since plan 1094 (`Sources`), which the row \"waivers: a rule's not read from the request's folder\" breaks for both"),
    ('waivers: what to do about a stale one not said', "by the owner's decision of 2026-12-28 (ADR-028): a waiver that waives nothing is a finding and no longer the notice whose remedy for a Python author this row broke; the finding's remedy is held by the rows `stale waivers: …`"),
    ("exclusions: what to do about one that waives nothing not said", "the notice whose remedy for a Python author it broke is a finding now (ADR-028 clause 6, bug 1124): \"a list: told only to delete the entry\" breaks its words"),
    ("terminal: an unused exclusion noted nowhere", "an entry of `.excluding()` that matches no finding is a finding and no longer a notice (ADR-028 clause 6, bug 1124): the rows \"a list: …\" break it"),
    ("variables: a class that is its own base asked for ever", "renamed: heritage: a class is a base of its own"),
    ('targets: a stale declaration taken', 'renamed: targets: a stale declaration is no finding'),
    ('defined: a module given by importlib.import_module gives itself nothing', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the guess that a module may give itself names (`may_add`) is gone with its readers; the row broke it so that a module given by importlib.import_module gives itself nothing"),
    ('binds: a name a module may give itself and binds nowhere is taken as not bound', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the guess that a module may give itself names (`may_add`) is gone with its readers; the row broke it so that a name a module may give itself and binds nowhere is taken as not bound"),
    ('stores: a name that a package imports a module of its own by is not asked of what is set', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a name that a package imports a module of its own by is not asked of what is set"),
    ('stores: the names walk asks what is set', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that the names walk asks what is set"),
    ('stores: what is said first is what sets it last', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what is said first is what sets it last"),
    ('stores: of two modules what is said is what sets it last', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that of two modules what is said is what sets it last"),
    ('stores: a file that lies under no root sets nothing', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a file that lies under no root sets nothing"),
    ("stores: a name set in a module's __dict__ is not set on it", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a name set in a module's __dict__ is not set on it"),
    ("stores: a module's own function sets nothing on it by its globals", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a module's own function sets nothing on it by its globals"),
    ("stores: any name set by a function's globals is __package__", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that any name set by a function's globals is __package__"),
    ("stores: what sets the __package__ of any thing sets the module's", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what sets the __package__ of any thing sets the module's"),
    ("stores: any item of a function's is one of its globals", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that any item of a function's is one of its globals"),
    ("stores: a function that is imported too is the module's own", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a function that is imported too is the module's own"),
    ("stores: a function within another is the module's of its name", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a function within another is the module's of its name"),
    ("stores: a function that is given what a call gives is the module's own", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a function that is given what a call gives is the module's own"),
    ("stores: a function that is given another is the module's own", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a function that is given another is the module's own"),
    ("stores: a decorated function is the module's own", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a decorated function is the module's own"),
    ('stores: a class is a function', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a class is a function"),
    ('stores: a function that is defined again is the first', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a function that is defined again is the first"),
    ('stores: one of two modules is the module', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that one of two modules is the module"),
    ('stores: what may be anything else is the module', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what may be anything else is the module"),
    ('stores: what may be a value is the module', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what may be a value is the module"),
    ("stores: a function by a module's name is the module", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a function by a module's name is the module"),
    ('stores: what is not known is the module', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what is not known is the module"),
    ('stores: what a name is under another order of the roots than the first is not asked', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what a name is under another order of the roots than the first is not asked"),
    ('stores: a module under one order of the roots alone is none', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a module under one order of the roots alone is none"),
    ('stores: setattr sets no name', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that setattr sets no name"),
    ('stores: any setattr of a name sets it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that any setattr of a name sets it"),
    ('stores: any item set sets a name', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that any item set sets a name"),
    ('stores: what is set in __globals__ is not read', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what is set in __globals__ is not read"),
    ('stores: what is set in __dict__ is not read', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what is set in __dict__ is not read"),
    ("stores: vars of two things gives the first's names", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that vars of two things gives the first's names"),
    ('stores: setdefault sets no name', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that setdefault sets no name"),
    ('stores: update sets no name', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that update sets no name"),
    ('stores: the keys that update is given are not read', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that the keys that update is given are not read"),
    ('stores: the keywords that update is given are not read', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that the keywords that update is given are not read"),
    ("stores: a name the project sets on a package is the package's module", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a name the project sets on a package is the package's module"),
    ('stores: what a `*` import gives is not known where the name is set on the module too', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what a `*` import gives is not known where the name is set on the module too"),
    ('stores: what a `*` import takes from is not asked', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what a `*` import takes from is not asked"),
    ("stores: a relative import is read from the package whatever sets __package__ by a function's globals", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a relative import is read from the package whatever sets __package__ by a function's globals"),
    ('stores: a package with no __init__ is not asked', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a package with no __init__ is not asked"),
    ('stores: a __getattr__ is asked before what is set', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a __getattr__ is asked before what is set"),
    ('stores: what other code sets is there', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what other code sets is there"),
    ('stores: nobody is told to generate the module of a package', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that nobody is told to generate the module of a package"),
    ('stores: a module lacks what is set on it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a module lacks what is set on it"),
    ('stores: a package lacks what is set on it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a package lacks what is set on it"),
    ('stores: a package with no __init__ lacks what is set on it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a package with no __init__ lacks what is set on it"),
    ('stores: a cycle takes the module of a package with no __init__', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a cycle takes the module of a package with no __init__"),
    ('stores: a cycle does not say what set the name', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a cycle does not say what set the name"),
    ('stores: onlyImport does not say what set the name', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that onlyImport does not say what set the name"),
    ('stores: onlyImport says it of the module too', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that onlyImport says it of the module too"),
    ('stores: an annotation alone and an augmented assignment set a name', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that an annotation alone and an augmented assignment set a name"),
    ('stores: what may be the submodule itself is taken instead of it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what may be the submodule itself is taken instead of it"),
    ('stores: only what is written out binds a name nothing else does', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that only what is written out binds a name nothing else does"),
    ('stores: what an assignment gives is never written out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what an assignment gives is never written out"),
    ('stores: a part of what is written out is written out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a part of what is written out is written out"),
    ('stores: whatever an assignment gives is written out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that whatever an assignment gives is written out"),
    ('stores: whatever setattr gives is written out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that whatever setattr gives is written out"),
    ('stores: whatever setdefault gives is written out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that whatever setdefault gives is written out"),
    ('stores: whatever a key of update gives is written out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that whatever a key of update gives is written out"),
    ('stores: whatever a keyword of update gives is written out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that whatever a keyword of update gives is written out"),
    ('stores: what a sign is put before is written out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that what a sign is put before is written out"),
    ('stores: a number with a sign is not written out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a number with a sign is not written out"),
    ('stores: any method called setattr sets a name', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that any method called setattr sets a name"),
    ('stores: a `*` import binds setattr', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that a `*` import binds setattr"),
    ("stores: vars gives no module's names", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the `stores` fact and its readers are gone (a name that code sets on a module from elsewhere, and a `__package__` set through a function's `__globals__`); the row broke them so that vars gives no module's names"),
    ('binds: a module that may give itself names keeps its own __package__', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the guess that a module may give itself names (`may_add`) is gone with its readers; the row broke it so that a module that may give itself names keeps its own __package__"),
    ('own path: a use in no known form read as harmless', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a use in no known form read as harmless"),
    ("own path: the direct argument not asked for, a helper's taken", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that the direct argument not asked for, a helper's taken"),
    ('own path: `iter_modules` known by its spelling', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that `iter_modules` known by its spelling"),
    ('own path: an alias of `iter_modules` not followed', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that an alias of `iter_modules` not followed"),
    ('own path: `path=` not read as the argument', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that `path=` not read as the argument"),
    ('own path: one iterated changes it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that one iterated changes it"),
    ('own path: one iterated in a comprehension changes it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that one iterated in a comprehension changes it"),
    ('own path: a folder of it that is read changes it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a folder of it that is read changes it"),
    ('own path: a slice, or a folder that is set, only read', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a slice, or a folder that is set, only read"),
    ('own path: an annotation with a value assigns nothing', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that an annotation with a value assigns nothing"),
    ('own path: an annotation alone assigns', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that an annotation alone assigns"),
    ('own path: a docstring changes it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a docstring changes it"),
    ('own path: a text that holds its name does nothing', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a text that holds its name does nothing"),
    ('own path: bytes that hold its name do nothing', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that bytes that hold its name do nothing"),
    ('own path: an f-string that holds its name does nothing', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that an f-string that holds its name does nothing"),
    ('own path: the same list in the spec not known', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that the same list in the spec not known"),
    ('own path: a name the walk does not meet not asked of', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a name the walk does not meet not asked of"),
    ('own path: letters of other kinds not read as Python reads them', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that letters of other kinds not read as Python reads them"),
    ('own path: `append` and `extend` replace it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that `append` and `extend` replace it"),
    ('own path: `insert` only adds', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that `insert` only adds"),
    ('own path: `+=` replaces it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that `+=` replaces it"),
    ('own path: an addition takes a replacement back', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that an addition takes a replacement back"),
    ('own path: `exec` not told', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that `exec` not told"),
    ("own path: the module's names as a whole not told", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that the module's names as a whole not told"),
    ('own path: the module itself not told', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that the module itself not told"),
    ("own path: a module's `__getattr__` may set its path", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a module's `__getattr__` may set its path"),
    ("own path: any function is a module's `__getattr__`", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that any function is a module's `__getattr__`"),
    ("own path: a function's own names are the module's", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a function's own names are the module's"),
    ('own path: what does not name it replaces it', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that what does not name it replaces it"),
    ('own path: what may change it unseen passed over', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that what may change it unseen passed over"),
    ('own path: a `*` that gives a path passed over', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a `*` that gives a path passed over"),
    ('own path: every `*` may give one', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that every `*` may give one"),
    ("own path: a `*` of what is put together from others' lists passed over", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a `*` of what is put together from others' lists passed over"),
    ('own path: the lists of others not followed, and so any name in them', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that the lists of others not followed, and so any name in them"),
    ('own path: a list put together from what is not read holds no path', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a list put together from what is not read holds no path"),
    ('own path: a list of another module that is no import of it passed over', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a list of another module that is no import of it passed over"),
    ('own path: a `*` of what is not found gives none', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that a `*` of what is not found gives none"),
    ("own path: any module's spec is the package's own", "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that any module's spec is the package's own"),
    ('own path: an installed package asked what it does not say', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that an installed package asked what it does not say"),
    ('roots: what the use of a path turns on forgotten when it is told again', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): of a package's `__path__` only the two namespace forms are read, and no other use, no unseen change and no `*` import decides anything; the row broke what is gone so that what the use of a path turns on forgotten when it is told again"),
    ('imports: `resolve_name` imports as `import` does', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): an import by a computed name is passed over, and `pkgutil.resolve_name` is asked for no longer; the row broke what is gone so that `resolve_name` imports as `import` does"),
    ('cycles: an import by a computed name imports nothing', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): an import by a computed name is passed over, and `pkgutil.resolve_name` is asked for no longer; the row broke what is gone so that an import by a computed name imports nothing"),
    ('cycles: a computed import in a function has no way out', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): an import by a computed name is passed over, and `pkgutil.resolve_name` is asked for no longer; the row broke what is gone so that a computed import in a function has no way out"),
    ('dead names: a module that writes its names by code has those it writes', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the guess that a module may give itself names (`may_add`) is gone with its readers; the row broke it so that a module that writes its names by code has those it writes"),
    ('dead names: `enum` gives a module nothing', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the guess that a module may give itself names (`may_add`) is gone with its readers; the row broke it so that `enum` gives a module nothing"),
    ('imports: `pkgutil.resolve_name` is no import', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): an import by a computed name is passed over, and `pkgutil.resolve_name` is asked for no longer; the row broke what is gone so that `pkgutil.resolve_name` is no import"),
    ('read once: what a module may give itself is worked out for each import and name', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the guess that a module may give itself names (`may_add`) is gone with its readers; the row broke it so that what a module may give itself is worked out for each import and name"),
    ('read once: what a module may give itself is not read with its facts', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the guess that a module may give itself names (`may_add`) is gone with its readers; the row broke it so that what a module may give itself is not read with its facts"),
    ('read once: a name that begins as one a module gives itself names by is that one', "out of scope by the owner's ruling of 2026-12-23 (ADR-026, amended): the guess that a module may give itself names (`may_add`) is gone with its readers; the row broke it so that a name that begins as one a module gives itself names by is that one"),
    ("author: satisfy on a subject with no record is read", "the check it broke is gone (plan 0686, task 117): `satisfy` is in the table of steps now, whose own check refuses it on another subject"),
    ("frames: a cause's not among the keys a host reads", "the line it broke did nothing and is gone (plan 0686, task 42): a host's object holds a member with a value whether or not the finding's keys name it (`violation::host_object`), and `frames: none for a cause` holds that a cause has a frame"),
    ("stores: what is a module under one order of the roots is it under each", "the line it broke held the decision that bug 0973 turns round: a name that code sets on what is a module under one order of the roots alone counted as set on nothing; the two rows beginning `stores: what a name is under another order` and `stores: a module under one order` hold what counts now"),
    ("own: why a body's own may be another is said of what is around it", "the arm it broke is one with `Node::Itself`'s now (plan 1235, task 5): with the row's text in, the crate's near tests pass and 80 random projects answer alike, for the two could part only where a rule asks for what a module holds"),
    ("ours: a value beside a definition is nothing", "the line it broke did nothing and is gone (plan 1235, task 5): it was read only where a name with a definition is asked what of the project's own it may be (`ItOrOurs`), and there a line below puts the same into `others`; the whole matrix passed with the row's text in"),
]
SHARED = 3

# The recorded rules, held the same way (the enforcement review of #441, its B1): every rule a set's `rules.json`
# names at the merge base is still named, or is retired here with why, as `("<set>: <rule's name>", why)`. Their
# number was written by hand in `packages/py/tests/test_builder.py`; that test keeps a coarse floor of its own, for
# it runs where no history is fetched, and this is where the names are held. `--check` runs nothing of them.
RULES = "native/conformance/cases/py-rules"
RULES_FLOOR = 1300
RULES_RETIRED: list[tuple[str, str]] = []

# The bases declared to hold neither the matrix nor the recorded rules. None is declared since eess-py merged into
# `main` on 2026-12-27 (plan 0686; until then `origin/main` and `main` were named here): `main` is a base like any
# other, its rows and recorded rules are compared, and a base that holds none is a fault there as anywhere. A long
# branch that is to merge into a base which does not hold the matrix yet would name that base here, for as long as
# that is so: against a declared base nothing is compared and the floors alone hold, and `--check` says so. A
# declared base on a pull request whose target it is not is a fault, and so is one that holds some after all, which
# is how this says a name is stale: delete it then. `self_check` asks all of it of a declared name of its own.
HOLDS_NONE: tuple[str, ...] = ()

SELF = "native/crates/eess-py-native/tests/sabotage.py"


class NoBase(Exception):
    """The base could not be read, or read as too little to be one: a fault of `--check`, never a pass."""


def git(*args: str) -> str:
    done = subprocess.run(["git", *args], cwd=NATIVE, capture_output=True, text=True)
    if done.returncode != 0:
        raise NoBase(f"git {' '.join(args)}: {done.stderr.strip() or 'failed'}")
    return done.stdout


def resolves(ref: str) -> bool:
    asked = ["git", "rev-parse", "--verify", "--quiet", f"{ref}^{{commit}}"]
    return subprocess.run(asked, cwd=NATIVE, capture_output=True).returncode == 0


def base() -> tuple[str, str, bool]:
    """The base ref, the merge base with it, and whether that commit is the head itself. The base is read as
    `check:release` reads its own (`scripts/check-release.mjs`): `EESS_RELEASE_BASE`, which must resolve; else the
    pull request's target, which must resolve too; else the first of `origin/eess-py`, `origin/main`, `main` that
    does. A base that cannot be read raises `NoBase`."""
    override, target = os.environ.get("EESS_RELEASE_BASE"), os.environ.get("GITHUB_BASE_REF")
    if override:
        if not resolves(override):
            raise NoBase(f"EESS_RELEASE_BASE='{override}' does not resolve")
        ref = override
    elif target:
        ref = f"origin/{target}"
        if not resolves(ref):
            raise NoBase(f"the pull request's target, {ref} (GITHUB_BASE_REF='{target}'), does not resolve")
    else:
        ref = next((ref for ref in ["origin/eess-py", "origin/main", "main"] if resolves(ref)), "")
        if not ref:
            raise NoBase("no base ref resolves (a shallow clone? CI needs `fetch-depth: 0`); set EESS_RELEASE_BASE=<ref>")
    at = git("merge-base", ref, "HEAD").strip()
    return ref, at, at == git("rev-parse", "HEAD").strip()


def rows_at(at: str, files: list[str]) -> list[str] | None:
    """What each row of the matrix broke at the commit `at`; `None` where it holds no matrix. This file as that commit
    holds it is run for its `ROWS` alone, since its rows are written with its own constants: a matrix that reads its
    rows from other files must read them from that commit's tree here, not from the checkout's (bug 0988)."""
    if SELF not in files:
        return None
    held: dict = {"__name__": "sabotage_at_base", "__file__": __file__}
    try:
        exec(compile(git("show", f"{at}:{SELF}"), f"{at[:8]}:{SELF}", "exec"), held)
        return [row[0] for row in held["ROWS"]]
    except NoBase:
        raise
    except Exception as error:
        raise NoBase(f"the matrix at {at[:8]} does not read: {type(error).__name__}: {error}") from error


def rules_in(read, files: list[str]) -> list[str] | None:
    """Each recorded rule of the sets among `files` (paths from the repository's root), as `<set>: <its name>`, each
    `rules.json` read by `read`; `None` where no set is among them."""
    sets = sorted(path for path in files if path.startswith(f"{RULES}/") and path.endswith("/rules.json") and path.count("/") == RULES.count("/") + 2)
    if not sets:
        return None
    try:
        return [f"{path.split('/')[-2]}: {rule['name']}" for path in sets for rule in json.loads(read(path))["rules"]]
    except (KeyError, TypeError, ValueError) as error:
        raise NoBase(f"a recorded set does not read: {type(error).__name__}: {error}") from error


def read_of(ref: str, what: str, held: list[str] | None, floor: int, target: str | None = None,
            declared: tuple[str, ...] = HOLDS_NONE) -> list[str] | None:
    """What was read at the base, judged before anything is compared with it: `None` (nothing to compare) only for a
    base declared to hold none, and a reading under the floor is no base at all. Either raises `NoBase`: "every one of
    the 0 rows is held" would be a pass built from nothing (ADR-010; the enforcement review of #441, its B2)."""
    # On a pull request (`target`: its `GITHUB_BASE_REF`), a declared base is honoured only where it is the pull
    # request's own target: `EESS_RELEASE_BASE`, which `check:release` reads too in the same job, cannot turn a pull
    # request into `eess-py` into a run on the floors alone (the second review of #441, its S2).
    if ref in declared and target and ref != f"origin/{target}":
        raise NoBase(f"{ref} is declared to hold no {what} (HOLDS_NONE), and the pull request's target is origin/{target}: "
                     "a base that holds none is taken only where it is the target")
    if held is None:
        if ref in declared:
            return None
        raise NoBase(f"{ref} holds no {what} where its merge base with HEAD is, and is not a base declared to hold none (HOLDS_NONE)")
    if ref in declared:
        raise NoBase(f"{ref} is declared to hold no {what} (HOLDS_NONE) and holds {len(held)}: the declaration is stale, delete it")
    if len(held) < floor:
        raise NoBase(f"the base read {len(held)} {what}, fewer than the floor of {floor}: that is not a reading to compare with "
                     "(a branch far behind its base merges the base first)")
    return held


def gone(before: list[str], now: list[str], retired: list[tuple[str, str]], where: str = "RETIRED", a: str = "a row") -> list[str]:
    """What is wrong between the base's names and these: each one the base holds more times than `now` does and
    `retired` does not name; each one `retired` names that `now` still holds; and each retirement with no reason,
    with a reason that more than `SHARED` of them share, or, of a row the base still holds, `renamed:` to a name that
    is not new or that another retirement claims."""
    named = [what for what, _ in retired]
    lost = sorted({what for what in before if before.count(what) > now.count(what) and what not in named})
    reasons = [why.strip() for _, why in retired]
    wrong = [f"{a} of the base is gone and not retired (name it in {where} with why; if it was renamed, with "
             f"`renamed: <its new name>`): {what}" for what in lost]
    wrong += [f"{a} retired and still held ({where}): {what}" for what in named if what in now]
    wrong += [f"{a} retired with no reason ({where}): {what}" for what, why in retired if not why.strip()]
    wrong += [f"one reason retires {reasons.count(why)} rows, more than {SHARED} ({where}): say of each why it is gone: {why}"
              for why in sorted(set(reasons)) if why and reasons.count(why) > SHARED]
    # A rename is to a name that is new: one the base does not hold as often as these do, and one that a single
    # retirement claims. `renamed:` to a row that was always there is a deletion (the second review of #441, its S1).
    # judged while the base still holds the old name: once its pull request is in, the base holds the new name and not
    # the old, and the entry names nothing (it made every branch from `eess-py` red twice, after #447 and after #454).
    renames = [(what, why.strip()[8:].strip()) for what, why in retired if why.strip().startswith("renamed:") and what in before]
    wrong += [f"{a} retired as renamed to a name that is not new, held {now.count(new)} times here and {before.count(new)} at the base ({where}): {what} -> {new}"
              for what, new in renames if now.count(new) <= before.count(new)]
    wrong += [f"{a} retired as renamed to a name another retirement claims ({where}): {what} -> {new}"
              for at, (what, new) in enumerate(renames) if new in [other for _, other in renames[:at]]]
    return wrong


def sources(names: dict) -> dict[str, str]:
    """Each source file this module names in a constant (`JUDGE = ".../judge.rs"`), by the constant's name."""
    return {name: value for name, value in names.items() if name.isupper() and isinstance(value, str) and value.endswith(".rs")}


def unbroken(rows: list[tuple[str, str, str, str]], named: dict[str, str]) -> list[str]:
    """Each source file a constant names that no row breaks: a file whose rows were all cut, or a constant left behind."""
    broken = {path for _, path, _, _ in rows}
    return [f"a source file no row breaks: {name} ({path})" for name, path in named.items() if path not in broken]


def raised(asked) -> bool:
    try:
        asked()
    except NoBase:
        return True
    return False


def self_check() -> list[str]:
    """What is wrong with `--check` itself, each of its judgements asked of a made-up case it must report, so that one
    emptied cannot pass: `dead_rows`, a row whose text its file does not hold and one whose text it holds twice (the
    enforcement review of #399, its I3); `gone`, a row of the base gone and not retired, a retired row still held, a
    retirement with no reason, a reason too many share, a rename to no row, to a row that was always there and to
    one that two claim; `unbroken`, a source file no row breaks; `read_of`, a base that holds nothing and is not
    declared to, one read as too little, one declared to hold none that is not the pull request's target and one
    declared so that holds some (the reviews of #441, B2 and S2); `answer_of`, a run of a row that ends each way it can, and
    `longest_of`, a quick baseline and a slow one (bug 1217); `rules_in`, the names of two sets."""
    texts = {"a.rs": "once twice twice"}
    made = [("absent", "a.rs", "nowhere", "x"), ("twice", "a.rs", "twice", "x"), ("once", "a.rs", "once", "x")]
    found = [row.split(" (")[0] for row in dead_rows(made, texts.__getitem__)]
    wrong = [] if found == ["absent", "twice"] else [f"dead_rows reports {found} of a row absent, one twice and one once"]
    lost = gone(["absent", "kept", "left", "once", "twice", "twice"], ["absent", "twice"], [("left", "its code is gone"), ("absent", "it is not")])
    if [fault.rsplit(": ", 1)[1] for fault in lost] != ["kept", "once", "twice", "absent"]:
        wrong.append(f"gone reports {lost} of three rows gone, one retired and one retired that is held")
    if gone(["absent", "twice"], ["absent", "twice", "once"], []) != []:
        wrong.append("gone reports a row of a matrix that holds every row of its base")
    if gone(["a"], ["b"], [("a", "renamed: b")]) != [] or len(gone(["a"], [], [("a", "renamed: b")])) != 1:
        wrong.append("gone does not tell a row renamed to one that is held from one renamed to none")
    if len(gone(["a", "b"], ["b"], [("a", "renamed: b")])) != 1:
        wrong.append("gone takes a row deleted and called renamed to a row that was always there")
    # The same entry once its pull request is in: the base holds the new name and no longer the old, and nothing is wrong.
    if gone(["b"], ["b"], [("a", "renamed: b")]) != []:
        wrong.append("gone reports a rename whose old name the base no longer holds, which reds every branch from that base")
    if len(gone(["a", "c"], ["b"], [("a", "renamed: b"), ("c", "renamed: b")])) != 1:
        wrong.append("gone takes two rows renamed to one new name")
    if len(gone(["a"], [], [("a", " ")])) != 1:
        wrong.append("gone takes a retirement with no reason")
    many = [(str(n), "tidied") for n in range(SHARED + 1)]
    if len(gone([what for what, _ in many], [], many)) != 1 or gone([what for what, _ in many[1:]], [], many[1:]) != []:
        wrong.append(f"gone does not refuse one reason for more than {SHARED} rows, or refuses it for {SHARED}")
    bare = unbroken(made, sources({"A": "a.rs", "B": "b.rs", "FOLDER": "crates/b", "lower": "c.rs", "N": 1}))
    if bare != ["a source file no row breaks: B (b.rs)"]:
        wrong.append(f"unbroken reports {bare} of one file with rows and one with none")
    three = ["a", "b", "c"]
    if not (raised(lambda: read_of("origin/eess-py", "rows", None, 3)) and raised(lambda: read_of("origin/eess-py", "rows", [], 3))
            and raised(lambda: read_of("origin/eess-py", "rows", three[:2], 3))):
        wrong.append("read_of takes a base that holds nothing, or one read as fewer than the floor, as a base to compare with")
    # A declared base of the self-check's own, for `HOLDS_NONE` may name none (it does since eess-py merged).
    long, named = "origin/long", ("origin/long", "long")
    if not raised(lambda: read_of(long, "rows", None, 3)) or not raised(lambda: read_of("origin/main", "rows", None, 3, "main")):
        wrong.append("read_of takes a base that holds none and is not declared to (HOLDS_NONE)")
    try:
        if read_of(long, "rows", None, 3, declared=named) is not None or read_of("origin/eess-py", "rows", three, 3, "eess-py", named) != three:
            wrong.append("read_of refuses a base declared to hold none, or one read whole")
        if read_of(long, "rows", None, 3, "long", named) is not None or not raised(lambda: read_of(long, "rows", None, 3, "eess-py", named)):
            wrong.append("read_of does not take a base declared to hold none where it is the pull request's target, and only there")
        if not raised(lambda: read_of(long, "rows", three, 3, declared=named)):
            wrong.append("read_of takes a base declared to hold none that holds some")
    except NoBase as error:
        wrong.append(f"read_of refuses a base it is to take: {error}")
    # What a run says of its row, asked of runs that end each way; the first is one that a second's limit stops.
    ended = lambda code, out: lambda: subprocess.CompletedProcess([], code, out, "")  # noqa: E731
    sleeps = lambda: subprocess.run([sys.executable, "-c", "import time; time.sleep(60)"], timeout=0.2)  # noqa: E731
    for ask, expected in (
        (sleeps, (NO_ANSWER, "ran past 0 s", [])),
        (ended(0, "0 of 60 differ"), (SURVIVED, "", [])),
        (ended(101, "error: could not compile `eess-py-native` (lib) due to 1 previous error"), (NO_ANSWER, "did not build", [])),
        (ended(101, "0 of 60 differ\nerror: test failed (signal: 9, SIGKILL: kill)\n"),
         (NO_ANSWER, "no test named, exit 101: error: test failed (signal: 9, SIGKILL: kill)", [])),
        (ended(101, "thread 'a::b' (7) panicked at src/a.rs:1:1:\nnot that\n\nfailures:\n    a::b\n    c\n"), (RED, "a::b: not that", ["a::b", "c"])),
        (ended(101, "\nthread 'a::b' (7) has overflowed its stack\nfatal runtime error: stack overflow\n"), (RED, "a::b", ["a::b"])),
        (ended(101, "failures:\n    c\n"), (RED, "c", ["c"])),
        (ended(101, "3 of 60 differ"), (RED, "3 of 60 differ", [])),
    ):
        if answer_of(ask) != expected:
            wrong.append(f"answer_of says {answer_of(ask)} of a run that is {expected}")
    if (longest_of(10), longest_of(1687)) != (600, 6748):
        wrong.append("longest_of does not give a row four times its baseline, and the least at least")
    sets = {f"{RULES}/b/rules.json": '{"rules": [{"name": "y"}]}', f"{RULES}/a/rules.json": '{"rules": [{"name": "x"}, {"name": "z"}]}'}
    if rules_in(sets.__getitem__, [*sets, f"{RULES}/a/cases.json", f"{RULES}/a/fixture/rules.json"]) != ["a: x", "a: z", "b: y"] or rules_in(sets.__getitem__, ["x"]) is not None:
        wrong.append("rules_in does not name each rule of each set, or names one where there is no set")
    return wrong


def held(what: str, ref: str, at: str, head: bool, before: list[str] | None, now: list[str], retired: list[tuple[str, str]]) -> str:
    """The words of the OK line for one comparison: what was compared with what, and how many were retired."""
    if before is None:
        return f"no {what} compared: {ref} is declared to hold none (the floor alone)"
    left = len([name for name in set(before) if before.count(name) > now.count(name)])
    said = f"{len(before) - left} of the {len(before)} {what} at {ref} (merge base {at[:8]}) held, {left} retired"
    return said + (" (the merge base is HEAD itself: only what is not committed was compared)" if head else "")


def check() -> int:
    """`--check`: every row's text found exactly once in its file in the checkout, each row a change, every row and
    every recorded rule of the merge base held or retired, every source file named here broken by a row, and at least
    the floors of rows and of recorded rules; nothing run."""
    wrong = self_check()
    rows = [row[0] for row in ROWS]
    files = [str(path.relative_to(NATIVE.parent)) for path in sorted((NATIVE.parent / RULES).glob("*/rules.json"))]
    try:
        rules = rules_in(lambda path: (NATIVE.parent / path).read_text(encoding="utf-8"), files) or []
    except NoBase as error:
        rules = []
        wrong.append(f"the checkout's recorded rules: {error}")
    if len(rows) < FLOOR:
        wrong.append(f"the matrix holds {len(rows)} rows, fewer than its floor of {FLOOR}")
    if len(rules) < RULES_FLOOR:
        wrong.append(f"the recorded sets hold {len(rules)} rules, fewer than their floor of {RULES_FLOOR}")
    said = []
    try:
        ref, at, head = base()
        tree = git("ls-tree", "-r", "--name-only", "--full-tree", at).splitlines()
        for what, read, now, retired, floor, where, a in [
            ("rows", lambda: rows_at(at, tree), rows, RETIRED, FLOOR, "RETIRED", "a row"),
            ("recorded rules", lambda: rules_in(lambda path: git("show", f"{at}:{path}"), tree), rules, RULES_RETIRED, RULES_FLOOR, "RULES_RETIRED", "a recorded rule"),
        ]:
            before = read_of(ref, what, read(), floor, os.environ.get("GITHUB_BASE_REF"))
            wrong += gone(before or [], now, retired if before is not None else [], where, a)
            said.append(held(what, ref, at, head, before, now, retired))
    except NoBase as error:
        wrong.append(f"the base cannot be read, so nothing says the matrix and the recorded rules kept what it holds: {error}")
    if len(said) != 2 and not wrong:
        wrong.append("nothing says what the rows and the recorded rules were compared with")
    wrong += unbroken(ROWS, sources(globals()))
    wrong += [f"a row that changes nothing: {what}" for what, _, old, new in ROWS if old == new]
    dead = dead_rows(ROWS, lambda path: (NATIVE / path).read_text())
    wrong += [f"a row that does not apply once guards nothing: {row}" for row in dead]
    for line in wrong:
        print(line, file=sys.stderr)
    if wrong:
        print(f"{len(wrong)} faults in the {len(ROWS)} rows of the sabotage matrix and the {len(rules)} recorded rules ({len(dead)} rows find their text other than once)", file=sys.stderr)
        return 1
    print(f"sabotage rows: OK — {len(ROWS)} rows (floor {FLOOR}), each a change that finds its text once in its file; "
          f"{said[0]}; {len(sources(globals()))} source files, each broken by a row; "
          f"{len(rules)} recorded rules (floor {RULES_FLOOR}); {said[1]}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--target", default=str(NATIVE / "target" / "sabotage"))
    parser.add_argument("--check", action="store_true", help="run nothing: each row's text found once in its file")
    parser.add_argument("only", nargs="*", default=[""])
    args = parser.parse_args()
    if args.check:
        return check()
    shared = {str(NATIVE / "target"), os.environ.get("CARGO_TARGET_DIR", "")}
    if str(pathlib.Path(args.target).resolve()) in {str(pathlib.Path(t).resolve()) for t in shared if t}:
        print("the sabotage copy builds in a target folder of its own, not the checkout's", file=sys.stderr)
        return 2
    rows = [row for row in ROWS if any(only in row[0] for only in args.only)]
    with tempfile.TemporaryDirectory(prefix="eess-py-sabotage-") as tmp:
        tree = pathlib.Path(tmp)
        copy_tree(tree)
        originals = {path: (tree / path).read_text() for path in {row[1] for row in ROWS}}
        dead = dead_rows(rows, lambda path: originals[path])
        for row in dead:
            print(f"row does not apply once: {row}", file=sys.stderr)
        if dead:
            return 2
        started = time.time()
        # The seam's tests where a row breaks it, and the crate's where one breaks anything else. Not bounded: how long it takes
        # is what each row's time is measured by.
        for broken in sorted({SEAM if of_seam(path) else "" for _, path, _, _ in rows}):
            baseline = run(tree, args.target, broken, None)
            if baseline.returncode != 0:
                print("the cases are red before any row:\n" + baseline.stdout + baseline.stderr, file=sys.stderr)
                return 2
        took = time.time() - started
        longest = longest_of(took)
        print(f"baseline green ({took:.0f} s): a row's command has {longest:.0f} s", flush=True)
        said: dict[str, list[str]] = {RED: [], SURVIVED: [], NO_ANSWER: []}
        for what, path, old, new in rows:
            (tree / path).write_text(originals[path].replace(old, new))
            started = time.time()
            try:
                answer, by, held = answer_of(lambda path=path: run(tree, args.target, path, longest))
            finally:
                (tree / path).write_text(originals[path])
            said[answer].append(what)
            verdict = f"{answer}: {by}" if by else answer
            print(f"{verdict:32} {time.time() - started:4.1f} s  {what}" + (f"  [held by: {', '.join(held)}]" if held else ""), flush=True)
    print("; ".join([f"{len(said[RED])} of {len(rows)} rows red", *(f"{len(said[each])} {each}: {', '.join(said[each])}" for each in (SURVIVED, NO_ANSWER) if said[each])]))
    return 0 if len(said[RED]) == len(rows) else 1


if __name__ == "__main__":
    sys.exit(main())
