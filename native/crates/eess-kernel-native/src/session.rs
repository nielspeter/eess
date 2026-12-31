//! One run's state: what JavaScript keeps in module variables and writes to the process's streams.
//! (`stderr.ts`, `comment-suppression.ts`, `edge-coverage.ts`, `diff-disclosure.ts`, the
//! emission counter of `report.ts`.)
use crate::notes::Note;
use crate::source_roots::SourceText;
use crate::violation::Collision;

/// One finding a comment waived; written as the run state answers it, `{"ruleId", "file"}`, and
/// `"comment"` where the waiver's comment opens with other than `//` (plan 0686, task 43).
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suppression {
    pub rule_id: String,
    /// The waived finding's `file`, or for one the host holds, [`kept_file_name`] of its number.
    pub file: String,
    /// What opens the comment that waived it (`#` in Python): what the run's notice names.
    #[serde(skip_serializing_if = "is_slashes")]
    pub comment: &'static str,
    /// The waived finding's line, where the comment opens so: a waiver that trails a statement waives the next line's
    /// finding, which a notice of the file alone does not show its author (plan 0686, task 42). 0: not said.
    #[serde(skip_serializing_if = "is_no_line")]
    pub line: u32,
    /// The waiver comments that waived it, each by the id it names and its line in `file`: a waiver one rule of the
    /// run spent is in use, whatever another rule of that id finds under it (ADR-028). Never in a report; a terminal
    /// that hands its suppressions to the run apart says them beside each ([`Suppression::relayed`]).
    #[serde(skip)]
    pub waivers: Vec<(String, u32)>,
}

impl Suppression {
    /// The suppression as a terminal hands it to the run that reports it (the seam's `state`, `record`): what a report
    /// says of it, and the waivers that made it where there are any.
    pub fn relayed(&self) -> serde_json::Value {
        self.with_waivers(serde_json::json!(self))
    }

    /// [`Suppression::relayed`] by the rule and the file alone, as stock's `recordCommentSuppression` keeps one: what
    /// eess-ts's and eess-md's engines hand their hosts.
    pub fn relayed_as_stock(&self) -> serde_json::Value {
        self.with_waivers(serde_json::json!({ "ruleId": self.rule_id, "file": self.file }))
    }

    fn with_waivers(&self, mut said: serde_json::Value) -> serde_json::Value {
        if !self.waivers.is_empty() {
            said["waivers"] = serde_json::json!(self.waivers);
        }
        said
    }
}

/// An entry of `.excluding()` that excused a finding of its rule in this run: the rule's id, and the entry as its author
/// wrote it. Another rule of that id whose entry of that text matched nothing is not told so where the run is seen
/// (ADR-028 clause 7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedExclusion {
    pub rule_id: String,
    pub entry: String,
}

impl UsedExclusion {
    /// The entry as a terminal hands it to the run that ends it, in the list of what the rule's filters took, beside its
    /// comments' ([`Suppression::relayed`]): no report names it.
    fn relayed(&self) -> serde_json::Value {
        serde_json::json!({ "ruleId": self.rule_id, "excluded": self.entry })
    }
}

fn is_no_line(line: &u32) -> bool {
    *line == 0
}

fn is_slashes(comment: &&'static str) -> bool {
    *comment == crate::exclusion_comments::SLASHES
}

/// What the run's comment suppression of a `file` the host holds names as its file (finding 5887):
/// never a path (it holds a NUL). The host keeps the caller's value under its number, and writes it
/// where a later report reads it, as stock keeps the caller's value (`recordCommentSuppression`).
const KEPT_FILE: &str = "\u{0}eess-native kept file ";

/// The name of the run's kept file `kept`.
pub fn kept_file_name(kept: u64) -> String {
    format!("{KEPT_FILE}{kept}")
}

/// The number of the kept file `file` names, where it names one.
pub fn kept_file_place(file: &str) -> Option<u64> {
    file.strip_prefix(KEPT_FILE)?.parse().ok()
}

/// `UntestedReason`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UntestedReason {
    NoEdges,
    AllFiltered,
    NoneMatched,
}

/// `EdgeCoverage`
#[derive(Clone, Debug, PartialEq)]
pub struct EdgeCoverage {
    pub rule: String,
    pub subjects: u64,
    pub edges: u64,
    pub reason: UntestedReason,
}

pub struct Session {
    /// The process's working directory: what a report's paths are written relative to.
    pub cwd: String,
    /// Whether the terminal format writes colour (`ansi.ts`).
    pub color: bool,
    /// The repository's folder, where the run's environment says it (`GITHUB_WORKSPACE`): what the
    /// github format's annotations name their files from (bug 1091). None outside a GitHub
    /// Actions run, and there a file is named from the working folder.
    pub workspace: Option<String>,
    pub stdout: String,
    pub stderr: String,
    /// Each write, in order (one entry per `process.stdout.write` / `process.stderr.write` call):
    /// what a test that counts writes, or reads one write's text, sees.
    stdout_writes: Vec<String>,
    stderr_writes: Vec<String>,
    suppressions: Vec<Suppression>,
    used_exclusions: Vec<UsedExclusion>,
    /// What the run's verdict rests on, each once ([`crate::notes`]).
    notes: Vec<Note>,
    coverage: Vec<EdgeCoverage>,
    diff_noticed: bool,
    /// `violationsWritten()`: how many violations any emitter has written.
    pub violations_written: usize,
    pub collisions: Vec<Collision>,
    /// The source-text registry (`source-roots.ts`): realm state in JavaScript, held here.
    pub source_text: SourceText,
    /// The findings written carry half of a surrogate pair alone ([`crate::carried`], finding
    /// 5400): a JSON report writes each as `JSON.stringify` does (`\udXXX`).
    pub carrying: bool,
    /// What writing a report's member the host holds threw (finding 5759): the report is not
    /// written, and the host throws it after what was written before ([`Session::take_raised`]).
    raised: Option<crate::violation::Thrown>,
    /// The words of the rule whose terminal this session is (plan 0686, task 43): what opens the
    /// comments its waivers are written in, which each suppression it records names.
    pub words: crate::words::Words,
    /// Whether each write is also kept in its stream's whole text (`stdout`, `stderr`): not where
    /// the session's writes are all that is read of it ([`Session::writes_only`]).
    streams: bool,
}

/// How many identities the suppressed-by-comment notice lists.
const LISTED: usize = 5;

impl Session {
    pub fn new(cwd: impl Into<String>) -> Self {
        Self {
            cwd: cwd.into(),
            color: false,
            workspace: None,
            stdout: String::new(),
            stderr: String::new(),
            stdout_writes: Vec::new(),
            stderr_writes: Vec::new(),
            suppressions: Vec::new(),
            used_exclusions: Vec::new(),
            notes: Vec::new(),
            coverage: Vec::new(),
            diff_noticed: false,
            violations_written: 0,
            collisions: Vec::new(),
            source_text: SourceText::default(),
            carrying: false,
            raised: None,
            words: crate::words::TYPESCRIPT,
            streams: true,
        }
    }

    /// From now, each write is kept as a write only, not also in its stream's whole text, which
    /// stays empty: for a host that reads only the writes (the seam's kernel; finding 6184, where a
    /// report of ten megabytes was held twice).
    pub fn writes_only(&mut self) {
        self.streams = false;
    }

    /// Writes `report` (made by `write`), or, where making it threw, keeps what it threw
    /// ([`Session::take_raised`]) and writes nothing.
    pub fn write_made<T>(
        &mut self,
        made: Result<T, crate::violation::Thrown>,
        write: impl FnOnce(&mut Self, T),
    ) {
        match made {
            Ok(report) => write(self, report),
            Err(thrown) => {
                self.raised.get_or_insert(thrown);
            }
        }
    }

    /// Hands `writer` the writes made so far, before a report of `violations` that holds a member
    /// the host writes (finding 5759).
    pub fn before_report(
        &self,
        violations: &[crate::violation::Violation],
        writer: Option<&dyn crate::violation::MemberWriter>,
    ) {
        if let Some(w) =
            writer.filter(|_| crate::violation::holds_written(violations) || self.keeps_files())
        {
            w.before(&self.writes_in_order());
        }
    }

    /// [`Session::before_report`] of a report's findings each read where it lies: those of a
    /// receipt's columns hold no member the host holds (finding 6184).
    pub fn before_report_of(
        &self,
        shown: &[crate::rows::Shown<'_>],
        writer: Option<&dyn crate::violation::MemberWriter>,
    ) {
        let holds = shown
            .iter()
            .filter_map(crate::rows::Shown::found)
            .any(|v| crate::violation::holds_written(std::slice::from_ref(v)));
        if let Some(w) = writer.filter(|_| holds || self.keeps_files()) {
            w.before(&self.writes_in_order());
        }
    }

    /// Keeps what the run threw (the first), to be thrown after what was written before it: the
    /// terminal writes nothing more ([`Session::has_raised`]).
    pub fn raise(&mut self, thrown: crate::violation::Thrown) {
        self.raised.get_or_insert(thrown);
    }

    /// Whether the run threw ([`Session::raise`]) and is not yet asked what.
    pub fn has_raised(&self) -> bool {
        self.raised.is_some()
    }

    /// What writing a report threw since last asked, if anything.
    pub fn take_raised(&mut self) -> Option<crate::violation::Thrown> {
        self.raised.take()
    }

    /// A JSON report's text as the session writes it: carried lone halves as `JSON.stringify`
    /// writes them ([`Session::carrying`]).
    pub fn json_report(&self, text: String) -> String {
        if self.carrying {
            crate::carried::json_escaped(&text).into_owned()
        } else {
            text
        }
    }

    /// A session for a run invoked as `run` says: its working directory, and colour as `ansi.ts`
    /// decides it.
    pub fn for_invocation(run: &crate::Invocation) -> Self {
        let mut session = Self::new(run.cwd.clone());
        let no_color = run.var("NO_COLOR").is_some_and(|v| !v.is_empty());
        let forced = run.var("FORCE_COLOR").is_some_and(|v| v != "0");
        session.color = !no_color && (forced || run.stdout_is_terminal);
        session.workspace = run
            .var("GITHUB_WORKSPACE")
            .filter(|folder| !folder.is_empty())
            .map(str::to_string);
        session
    }

    /// `writeStderr`: one line, with the line break added when the message has none.
    pub fn write_stderr(&mut self, message: &str) {
        let line = if message.ends_with('\n') {
            message.to_string()
        } else {
            format!("{message}\n")
        };
        self.write_stderr_owned(line);
    }

    /// [`Session::write_stderr`] of a text made for it, not copied first (a report of 100,000
    /// findings is ten megabytes, finding 6184).
    pub fn write_stderr_owned(&mut self, mut line: String) {
        if !line.ends_with('\n') {
            line.push('\n');
        }
        if self.streams {
            self.stderr.push_str(&line);
        }
        self.stderr_writes.push(line);
    }

    /// One `process.stdout.write(text)`.
    pub fn write_stdout(&mut self, text: &str) {
        self.write_stdout_owned(text.to_string());
    }

    /// [`Session::write_stdout`] of a text made for it, not copied first (finding 6184).
    pub fn write_stdout_owned(&mut self, text: String) {
        if self.streams {
            self.stdout.push_str(&text);
        }
        self.stdout_writes.push(text);
    }

    /// Each write to stdout so far, in order.
    pub fn stdout_writes(&self) -> &[String] {
        &self.stdout_writes
    }

    /// Each write to stderr so far, in order.
    pub fn stderr_writes(&self) -> &[String] {
        &self.stderr_writes
    }

    /// Each write so far, as `(stream, text)`: stderr's, then stdout's. That is the order they were
    /// made in for every terminal of the kernel (`executeCheck`, `executeWarn`, `reportViolations`,
    /// `finishPreset`, each dialect's `writeReport`): its notices go to stderr before its one
    /// report, the only write that may go to stdout.
    pub fn writes_in_order(&self) -> Vec<(&'static str, &str)> {
        let stderr = self.stderr_writes.iter().map(|w| ("stderr", w.as_str()));
        let stdout = self.stdout_writes.iter().map(|w| ("stdout", w.as_str()));
        stderr.chain(stdout).collect()
    }

    /// Each write, in [`Session::writes_in_order`]'s order, taken: the session holds none after
    /// (finding 6184: a terminal's answer hands the report on rather than copying it).
    pub fn take_writes(&mut self) -> Vec<(&'static str, String)> {
        let stderr = std::mem::take(&mut self.stderr_writes)
            .into_iter()
            .map(|w| ("stderr", w));
        let stdout = std::mem::take(&mut self.stdout_writes)
            .into_iter()
            .map(|w| ("stdout", w));
        stderr.chain(stdout).collect()
    }

    /// Move what `other` wrote (both streams, and each write) into this session.
    pub fn take_output_from(&mut self, other: &mut Session) {
        self.stdout = std::mem::take(&mut other.stdout);
        self.stderr = std::mem::take(&mut other.stderr);
        self.stdout_writes = std::mem::take(&mut other.stdout_writes);
        self.stderr_writes = std::mem::take(&mut other.stderr_writes);
    }

    /// Take in, after what this session holds, what `other` wrote and recorded: a stretch of the
    /// same run done apart and earlier (a rule file's import, run before its report is begun).
    /// Both streams write for write, the comment suppressions in order, the edge coverage merged as
    /// `recordEdgeCoverage` merges each run, the diff notice, the violations written and the glob
    /// collisions. Not the source-text registry, which only a Markdown corpus fills.
    pub fn append(&mut self, other: Session) {
        self.stdout.push_str(&other.stdout);
        self.stderr.push_str(&other.stderr);
        self.stdout_writes.extend(other.stdout_writes);
        self.stderr_writes.extend(other.stderr_writes);
        self.suppressions.extend(other.suppressions);
        for used in other.used_exclusions {
            self.exclusion_used(&used.rule_id, &used.entry);
        }
        other.notes.into_iter().for_each(|note| self.note(note));
        for c in other.coverage {
            self.record_edge_coverage(&c.rule, c.subjects, c.edges, c.reason);
        }
        self.diff_noticed |= other.diff_noticed;
        self.violations_written += other.violations_written;
        self.collisions.extend(other.collisions);
    }

    /// Take what both streams hold, `(stdout, stderr)`, and empty them as [`Session::flush`] does,
    /// without writing to the process: for a caller that writes them itself, or hands them on.
    pub fn take_streams(&mut self) -> (String, String) {
        self.stdout_writes.clear();
        self.stderr_writes.clear();
        (
            std::mem::take(&mut self.stdout),
            std::mem::take(&mut self.stderr),
        )
    }

    /// Write both streams to the process and empty them.
    pub fn flush(&mut self) {
        use std::io::Write;
        let _ = std::io::stdout().write_all(self.stdout.as_bytes());
        let _ = std::io::stderr().write_all(self.stderr.as_bytes());
        self.stdout.clear();
        self.stderr.clear();
        self.stdout_writes.clear();
        self.stderr_writes.clear();
    }

    // ---- comment-suppression.ts ----

    pub fn record_comment_suppression(&mut self, rule_id: &str, file: &str) {
        let comment = self.words.comment();
        self.record_comment_suppression_in(rule_id, file, (comment, 0));
    }

    /// [`Session::record_comment_suppression`] of a waiver in a comment opened by `comment`, of a finding at `line`, which
    /// is kept of a comment that is not TypeScript's.
    pub fn record_comment_suppression_in(
        &mut self,
        rule_id: &str,
        file: &str,
        (comment, line): (&'static str, u32),
    ) {
        self.suppressions.push(Suppression {
            rule_id: rule_id.to_string(),
            file: file.to_string(),
            comment,
            line: if is_slashes(&comment) { 0 } else { line },
            waivers: Vec::new(),
        });
    }

    /// The waiver comments that made the suppression recorded last, each by the id it names and its line.
    pub fn spent_by(&mut self, waivers: Vec<(String, u32)>) {
        if let Some(last) = self.suppressions.last_mut() {
            last.waivers = waivers;
        }
    }

    /// Whether a rule of this run spent the waiver of `rule_id` at `line` of `file`: it waived a finding there.
    pub fn was_spent(&self, rule_id: &str, file: &str, line: u32) -> bool {
        let made = |s: &Suppression| {
            s.file == file
                && s.waivers
                    .iter()
                    .any(|(id, at)| id == rule_id && *at == line)
        };
        self.suppressions.iter().any(made)
    }

    /// That a rule of the id `rule_id` excused a finding by the entry `entry` of its `.excluding()`: kept once.
    pub fn exclusion_used(&mut self, rule_id: &str, entry: &str) {
        if !self.was_used(rule_id, entry) {
            self.used_exclusions.push(UsedExclusion {
                rule_id: rule_id.to_owned(),
                entry: entry.to_owned(),
            });
        }
    }

    /// Whether a rule of this run excused a finding by that entry.
    pub fn was_used(&self, rule_id: &str, entry: &str) -> bool {
        self.used_exclusions
            .iter()
            .any(|used| used.rule_id == rule_id && used.entry == entry)
    }

    /// The entries of `.excluding()` in use, as a terminal hands them on ([`UsedExclusion`]).
    pub fn used_exclusions_relayed(&self) -> impl Iterator<Item = serde_json::Value> + '_ {
        self.used_exclusions.iter().map(UsedExclusion::relayed)
    }

    /// `file` as a notice names it: from the working directory where the host is Python, as its report names a finding's, and
    /// as it is where it is TypeScript, whose notices are stock's.
    pub(crate) fn shown(&self, file: &str) -> String {
        match self.words.language() {
            crate::words::Language::Python => self.relative(file),
            crate::words::Language::TypeScript => file.to_owned(),
        }
    }

    fn relative(&self, file: &str) -> String {
        if file.is_empty() {
            return String::new();
        }
        crate::paths::relative(&self.cwd, &self.cwd, file)
    }

    pub fn comment_suppressions(&self) -> &[Suppression] {
        &self.suppressions
    }

    /// What the run's verdict rests on, in the order it was noted.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub(crate) fn notes_mut(&mut self) -> &mut Vec<Note> {
        &mut self.notes
    }

    /// The number the next comment suppression of a `file` the host holds is kept under (finding
    /// 5887): its place among the run's suppressions, so a number is never given twice before a
    /// reset, and the host's copy of it is the value kept last under that number.
    pub fn next_kept(&self) -> u64 {
        u64::try_from(self.suppressions.len()).unwrap_or(u64::MAX)
    }

    /// Whether a suppression of the run names a `file` the host keeps (finding 5887).
    pub fn keeps_files(&self) -> bool {
        self.suppressions
            .iter()
            .any(|s| kept_file_place(&s.file).is_some())
    }

    /// Forgets what the run's filters took, what comments waived, what exclusions excused and what its verdict rested on: a run
    /// begins, and a process may make several (`eess-ts check --watch`, a test that calls `checkAll()` twice).
    pub fn reset_comment_suppression(&mut self) {
        self.suppressions.clear();
        self.used_exclusions.clear();
        self.notes.clear();
    }

    /// `commentSuppressionNotice`, where no host writes a kept file (none is kept without one).
    pub fn comment_suppression_notice(&self) -> Option<String> {
        self.comment_suppression_notice_with(None)
            .unwrap_or_else(|thrown| Some(thrown.message))
    }

    /// `commentSuppressionNotice`: a `file` the host keeps written by `writer` where the notice
    /// reads it (`${s.file}`, finding 5887), or what writing it threw.
    pub fn comment_suppression_notice_with(
        &self,
        writer: Option<&dyn crate::violation::MemberWriter>,
    ) -> Result<Option<String>, crate::violation::Thrown> {
        if self.suppressions.is_empty() {
            return Ok(None);
        }
        let total = self.suppressions.len();
        // Each kind of comment the waivers were written in, in the order first met.
        let mut comments: Vec<&str> = Vec::new();
        for s in &self.suppressions {
            if !comments.contains(&s.comment) {
                comments.push(s.comment);
            }
        }
        let mut lines = vec![format!(
            "[eess] {total} {} suppressed by inline {} eess-exclude comments. They are exemptions, not passes:",
            if total == 1 { "finding" } else { "findings" },
            comments.join(" and ")
        )];
        let mut by_identity: Vec<(String, usize)> = Vec::new();
        for s in &self.suppressions {
            let file = match kept_file_place(&s.file) {
                Some(kept) => writer
                    .ok_or_else(crate::violation::unheld)?
                    .kept_text(kept, crate::violation::Writing::Template)?,
                None if s.file.is_empty() => "(no file)".to_string(),
                None => s.file.clone(),
            };
            let key = if s.line == 0 {
                format!("{} in {file}", s.rule_id)
            } else {
                format!("{} in {}:{}", s.rule_id, self.relative(&file), s.line)
            };
            match by_identity.iter_mut().find(|(k, _)| *k == key) {
                Some((_, n)) => *n += 1,
                None => by_identity.push((key, 1)),
            }
        }
        for (key, n) in by_identity.iter().take(LISTED) {
            lines.push(if *n > 1 {
                format!("  - {key} ({n}×)")
            } else {
                format!("  - {key}")
            });
        }
        if by_identity.len() > LISTED {
            lines.push(format!("  - …and {} more", by_identity.len() - LISTED));
        }
        Ok(Some(lines.join("\n")))
    }

    // ---- edge-coverage.ts ----

    /// `recordEdgeCoverage`: the most subjects and the fewest edges any run of the rule saw.
    pub fn record_edge_coverage(
        &mut self,
        rule: &str,
        subjects: u64,
        edges: u64,
        reason: UntestedReason,
    ) {
        match self.coverage.iter_mut().find(|c| c.rule == rule) {
            Some(prior) => {
                if prior.edges > edges {
                    prior.reason = reason;
                }
                prior.subjects = prior.subjects.max(subjects);
                prior.edges = prior.edges.min(edges);
            }
            None => self.coverage.push(EdgeCoverage {
                rule: rule.to_string(),
                subjects,
                edges,
                reason,
            }),
        }
    }

    /// Every rule's edge coverage this session recorded, merged as `recordEdgeCoverage` merges it:
    /// what a dialect's terminal judged apart hands its host's run.
    pub fn edge_coverage(&self) -> &[EdgeCoverage] {
        &self.coverage
    }

    /// `untestedRules`
    pub fn untested_rules(&self) -> Vec<EdgeCoverage> {
        self.coverage
            .iter()
            .filter(|c| c.subjects > 0 && c.edges == 0)
            .cloned()
            .collect()
    }

    pub fn reset_edge_coverage(&mut self) {
        self.coverage.clear();
    }

    /// `edgeCoverageNotice`
    pub fn edge_coverage_notice(&self) -> Option<String> {
        let untested = self.untested_rules();
        if untested.is_empty() {
            return None;
        }
        let because = |reason: UntestedReason| match reason {
            UntestedReason::NoEdges => {
                "those subjects have no imports at all, which is correct for a dependency-free module and means the rule certified nothing otherwise"
            }
            UntestedReason::AllFiltered => {
                "those subjects DO have imports — every one was excluded by `ignoreTypeImports` before the check saw it, so the allowlist was never consulted"
            }
            UntestedReason::NoneMatched => {
                "those subjects have imports, and none matched the allowlist glob — so either nothing is in scope by design, or the glob is wrong"
            }
        };
        let lines: Vec<String> = untested
            .iter()
            .map(|c| {
                format!(
                    "  - {}\n    {} subject{}, 0 edges tested — {}.",
                    c.rule,
                    c.subjects,
                    if c.subjects == 1 { "" } else { "s" },
                    because(c.reason)
                )
            })
            .collect();
        let count = untested.len();
        Some(format!(
            "[eess] {count} allowlist rule{} passed without testing a single edge:\n{}\n  An allowlist constrains edges, so a subject with none cannot violate it. Only you can tell an intended shape from a rule that certified nothing.",
            if count == 1 { "" } else { "s" },
            lines.join("\n")
        ))
    }

    // ---- diff-disclosure.ts ----

    /// Whether this run has said the diff notice (`activeNotice`'s `noticed`).
    pub fn diff_noticed(&self) -> bool {
        self.diff_noticed
    }

    /// `resetDiffDisclosureForTests()` with `false`; with `true`, a run that said it elsewhere.
    pub fn set_diff_noticed(&mut self, noticed: bool) {
        self.diff_noticed = noticed;
    }

    /// `activeNotice`: said once per run, by the first rule whose findings diff-aware mode removed.
    pub fn active_notice(
        &mut self,
        suppressed: usize,
        changed_files: Option<i64>,
        base_branch: Option<&str>,
    ) -> Option<String> {
        if suppressed == 0 || self.diff_noticed {
            return None;
        }
        self.diff_noticed = true;
        let scope = match changed_files {
            Some(n) if n >= 0 => {
                format!("the {n} {} changed", if n == 1 { "file" } else { "files" })
            }
            _ => "the files changed".to_string(),
        };
        let since = base_branch.map_or(String::new(), |b| format!(" since '{b}'"));
        Some(format!(
            "[eess] Diff-aware mode is active: this run reports only findings in {scope}{since}. Findings in unchanged files are suppressed and will not appear, however many there are. Remove `diff` from the check options to see every finding."
        ))
    }
}

/// `suppressionNotice`: what a run that counts across every rule says after diff-aware mode.
pub fn suppression_notice(
    suppressed: usize,
    changed_files: Option<i64>,
    base_branch: Option<&str>,
) -> Option<String> {
    if suppressed == 0 {
        return None;
    }
    let findings = if suppressed == 1 {
        "finding"
    } else {
        "findings"
    };
    let scope = match changed_files {
        Some(n) if n >= 0 => format!(
            " outside the {n} changed {}",
            if n == 1 { "file" } else { "files" }
        ),
        _ => " outside the changed files".to_string(),
    };
    let since = base_branch.map_or(String::new(), |b| format!(" (diffed against '{b}')"));
    Some(format!(
        "[eess] Diff-aware mode suppressed {suppressed} {findings}{scope}{since}. Those findings are real and still present — this run did not check them. Re-run without diff-aware mode to see every finding."
    ))
}

/// An edge coverage as `tests/eess_pool/record.mjs` writes eess's (`reason` by its name).
#[cfg(test)]
pub(crate) fn edge_coverage_of(c: &serde_json::Value) -> EdgeCoverage {
    let reason = match c["reason"].as_str() {
        Some("all-filtered") => UntestedReason::AllFiltered,
        Some("none-matched") => UntestedReason::NoneMatched,
        _ => UntestedReason::NoEdges,
    };
    EdgeCoverage {
        rule: c["rule"].as_str().unwrap_or_default().into(),
        subjects: c["subjects"].as_u64().unwrap_or_default(),
        edges: c["edges"].as_u64().unwrap_or_default(),
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// A host that says how many writes it was handed before each report.
    struct Before(std::cell::RefCell<Vec<usize>>);

    impl crate::violation::MemberWriter for Before {
        fn text(
            &self,
            _: u64,
            _: crate::violation::Writing,
        ) -> Result<String, crate::violation::Thrown> {
            Ok(String::new())
        }
        fn json(&self, _: u64, _: &str) -> Result<Option<Value>, crate::violation::Thrown> {
            Ok(None)
        }
        fn before(&self, writes: &[(&'static str, &str)]) {
            self.0.borrow_mut().push(writes.len());
        }
    }

    /// Finding 5887: a report whose run waived a finding by a `file` the host keeps hands the host
    /// the writes made so far first, where the JSON report's suppressions write that file, though
    /// none of its findings holds a member; a run that keeps no file hands it nothing.
    #[test]
    fn a_report_after_a_kept_file_s_suppression_hands_the_host_the_writes_first() {
        let plain = crate::violation::Violation {
            rule: "r".into(),
            file: "a.ts".into(),
            ..crate::violation::Violation::default()
        };
        for (file, handed) in [(kept_file_name(0), vec![1]), ("a.ts".to_string(), vec![])] {
            let host = Before(std::cell::RefCell::new(Vec::new()));
            let mut session = Session::new("/r");
            session.write_stderr("said before\n");
            session.record_comment_suppression("r", &file);
            session.before_report(std::slice::from_ref(&plain), Some(&host));
            assert_eq!(*host.0.borrow(), handed, "{file:?}");
        }
    }

    /// eess's answers for the run state a session holds (`tests/eess_pool/record.mjs`, from
    /// eess-main's packages/core).
    fn eess() -> Value {
        let doc: Value =
            serde_json::from_str(include_str!("../tests/eess_pool/session.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        doc
    }

    fn reason(name: &str) -> UntestedReason {
        match name {
            "no-edges" => UntestedReason::NoEdges,
            "all-filtered" => UntestedReason::AllFiltered,
            "none-matched" => UntestedReason::NoneMatched,
            other => panic!("no reason {other}"),
        }
    }

    /// An optional argument as eess's recorder wrote it: `null` when left out.
    fn optional(v: &Value) -> Option<i64> {
        v.as_i64()
    }

    /// `ansi.ts`: colour is on, for each environment and stdout eess was run with, exactly when
    /// eess's `bold` wrote an escape.
    #[test]
    fn colour_is_decided_as_ansi_decides_it() {
        let cases = eess()["colour"].as_array().unwrap().clone();
        assert_eq!(cases.len(), 30);
        for case in cases {
            let run = crate::Invocation {
                cwd: "/r".into(),
                env: serde_json::from_value(case["env"].clone()).unwrap(),
                stdout_is_terminal: case["terminal"] == true,
            };
            assert_eq!(
                Session::for_invocation(&run).color,
                case["bold"] != "x",
                "{case}"
            );
        }
    }

    /// `commentSuppressionNotice` after each list of suppressions eess was given.
    #[test]
    fn the_suppression_notice_is_eess_s() {
        for case in eess()["suppressed"].as_array().unwrap() {
            let mut session = Session::new("/r");
            for call in case["calls"].as_array().unwrap() {
                session.record_comment_suppression(
                    call[0].as_str().unwrap(),
                    call[1].as_str().unwrap(),
                );
            }
            assert_eq!(
                session.comment_suppression_notice().as_deref(),
                case["notice"].as_str(),
                "{case}"
            );
        }
    }

    /// The notice names what opens the comments that waived, each kind once: `//` alone reads as it did before a dialect
    /// lent comments of another (plan 0686, task 43).
    #[test]
    fn the_suppression_notice_names_the_comments_that_waived() {
        let said = |comments: &[&'static str]| {
            let mut session = Session::new("/r");
            for comment in comments {
                session.record_comment_suppression_in("r", "/r/a", (comment, 4));
            }
            let notice = session.comment_suppression_notice().unwrap();
            // A finding's line and its file as a report names it, where the comment is not TypeScript's.
            let places = ["\n  - r in /r/a", "\n  - r in a:4"];
            let of = |comment: &str| notice.contains(places[usize::from(comment == "#")]);
            assert!(comments.iter().all(|comment| of(comment)), "{notice}");
            notice.lines().next().unwrap_or_default().to_owned()
        };
        assert_eq!(
            said(&["//"]),
            "[eess] 1 finding suppressed by inline // eess-exclude comments. They are exemptions, not passes:"
        );
        assert!(
            said(&["#", "#"]).contains("2 findings suppressed by inline # eess-exclude comments")
        );
        assert!(said(&["#", "//", "#"]).contains("inline # and // eess-exclude comments"));
        // What a terminal records is written as its rule's files write a comment, and `//` is not said.
        let mut session = Session::new("/r");
        session.record_comment_suppression("r", "a.ts");
        session.words = crate::words::TYPESCRIPT.commenting("#");
        session.record_comment_suppression("r", "a.py");
        assert_eq!(
            serde_json::to_value(session.comment_suppressions()).unwrap(),
            serde_json::json!([{ "ruleId": "r", "file": "a.ts" }, { "ruleId": "r", "file": "a.py", "comment": "#" }])
        );
    }

    /// `untestedRules` and `edgeCoverageNotice` after each list of `recordEdgeCoverage` calls eess
    /// was given; a session's edge coverage is every rule's record, untested or not.
    #[test]
    fn edge_coverage_merges_and_is_noticed_as_eess_does() {
        for case in eess()["edges"].as_array().unwrap() {
            let mut session = Session::new("/r");
            let mut rules: Vec<&str> = Vec::new();
            for call in case["calls"].as_array().unwrap() {
                let rule = call[0].as_str().unwrap();
                session.record_edge_coverage(
                    rule,
                    call[1].as_u64().unwrap(),
                    call[2].as_u64().unwrap(),
                    reason(call[3].as_str().unwrap()),
                );
                if !rules.contains(&rule) {
                    rules.push(rule);
                }
            }
            let untested: Vec<EdgeCoverage> = case["untested"]
                .as_array()
                .unwrap()
                .iter()
                .map(edge_coverage_of)
                .collect();
            assert_eq!(session.untested_rules(), untested, "{case}");
            assert_eq!(
                session.edge_coverage_notice().as_deref(),
                case["notice"].as_str(),
                "{case}"
            );
            let held: Vec<&str> = session
                .edge_coverage()
                .iter()
                .map(|c| c.rule.as_str())
                .collect();
            assert_eq!(held, rules);
        }
    }

    /// `activeNotice`, each list of calls from a fresh run (said once), and `suppressionNotice`.
    #[test]
    fn the_diff_notices_are_eess_s() {
        let doc = eess();
        for calls in doc["said"].as_array().unwrap() {
            let mut session = Session::new("/r");
            for case in calls.as_array().unwrap() {
                let call = &case["call"];
                let suppressed = usize::try_from(call[0].as_u64().unwrap()).unwrap();
                let notice =
                    session.active_notice(suppressed, optional(&call[1]), call[2].as_str());
                assert_eq!(notice.as_deref(), case["notice"].as_str(), "{case}");
                assert_eq!(
                    session.diff_noticed(),
                    notice.is_some() || suppressed > 0,
                    "{case}"
                );
            }
        }
        for case in doc["counted"].as_array().unwrap() {
            let call = &case["call"];
            let suppressed = usize::try_from(call[0].as_u64().unwrap()).unwrap();
            assert_eq!(
                suppression_notice(suppressed, optional(&call[1]), call[2].as_str()).as_deref(),
                case["notice"].as_str(),
                "{case}"
            );
        }
    }

    /// A run that said the diff notice elsewhere does not say it again; one told it did not, does.
    #[test]
    fn a_run_told_the_notice_was_said_does_not_say_it() {
        let mut session = Session::new("/r");
        assert!(!session.diff_noticed());
        session.set_diff_noticed(true);
        assert!(session.diff_noticed());
        assert_eq!(session.active_notice(1, None, None), None);
        session.set_diff_noticed(false);
        assert!(session.active_notice(1, None, None).is_some());
    }

    /// Each write in order, stderr's before stdout's, with its stream.
    #[test]
    fn writes_are_listed_stderr_first_with_their_stream() {
        let mut session = Session::new("/r");
        session.write_stdout("report");
        session.write_stderr("notice");
        session.write_stdout("more");
        session.write_stderr("second\n");
        assert_eq!(
            session.writes_in_order(),
            vec![
                ("stderr", "notice\n"),
                ("stderr", "second\n"),
                ("stdout", "report"),
                ("stdout", "more"),
            ]
        );
    }

    /// What another session wrote moves here, replacing what this one held, and leaves it empty.
    #[test]
    fn output_taken_from_another_session_replaces_and_empties_it() {
        let mut here = Session::new("/r");
        here.write_stdout("old");
        here.write_stderr("old");
        let mut other = Session::new("/r");
        other.write_stdout("out");
        other.write_stderr("err");
        here.take_output_from(&mut other);
        assert_eq!(
            (here.stdout.as_str(), here.stderr.as_str()),
            ("out", "err\n")
        );
        assert_eq!(here.stdout_writes(), ["out"]);
        assert_eq!(here.stderr_writes(), ["err\n"]);
        assert_eq!((other.stdout.as_str(), other.stderr.as_str()), ("", ""));
        assert!(other.stdout_writes().is_empty() && other.stderr_writes().is_empty());
    }

    /// Taking the streams hands back both texts and leaves both streams, and their writes, empty.
    #[test]
    fn taking_the_streams_empties_them() {
        let mut session = Session::new("/r");
        session.write_stdout("out");
        session.write_stderr("err");
        assert_eq!(
            session.take_streams(),
            ("out".to_string(), "err\n".to_string())
        );
        assert_eq!(session.take_streams(), (String::new(), String::new()));
        assert!(session.writes_in_order().is_empty());
    }

    /// Flushing empties the session. (Its writes are held with no text, so nothing reaches the test's
    /// own streams.)
    #[test]
    fn flushing_empties_the_session() {
        let mut session = Session::new("/r");
        session.stdout_writes.push(String::new());
        session.stderr_writes.push(String::new());
        session.flush();
        assert!(session.writes_in_order().is_empty());
    }

    /// A stretch run apart that said the diff notice leaves it said, and one that did not leaves a
    /// said notice said.
    #[test]
    fn an_appended_stretch_keeps_the_diff_notice_said() {
        let mut said = Session::new("/r");
        said.set_diff_noticed(true);
        let mut joined = Session::new("/r");
        joined.append(said);
        assert!(joined.diff_noticed());
        joined.append(Session::new("/r"));
        assert!(joined.diff_noticed());
    }

    /// What a stretch run apart noted is said once with what the run notes itself, however many of the two note it.
    #[test]
    fn an_appended_stretch_keeps_what_it_noted_once() {
        let note = |text: &str| Note::says(text.to_owned());
        let mut apart = Session::new("/r");
        apart.note(note("read 2 files"));
        apart.note(note("2 imports not known"));
        let mut joined = Session::new("/r");
        joined.note(note("read 2 files"));
        joined.append(apart);
        let said: Vec<&str> = joined.notes().iter().map(|n| n.text.as_str()).collect();
        assert_eq!(said, ["read 2 files", "2 imports not known"]);
    }

    /// An entry of `.excluding()` a rule used is kept once, by its rule's id, for the run alone: a stretch run apart brings
    /// its own, a terminal relays each, no notice or report counts it, and the next run starts without it (ADR-028 clause 7).
    #[test]
    fn an_exclusion_in_use_is_kept_once_for_the_run() {
        let mut apart = Session::new("/r");
        apart.exclusion_used("a/rule", "'x'");
        apart.exclusion_used("a/rule", "/y/");
        let mut run = Session::new("/r");
        run.exclusion_used("a/rule", "'x'");
        run.append(apart);
        let relayed: Vec<serde_json::Value> = run.used_exclusions_relayed().collect();
        assert_eq!(
            relayed,
            [
                serde_json::json!({ "ruleId": "a/rule", "excluded": "'x'" }),
                serde_json::json!({ "ruleId": "a/rule", "excluded": "/y/" })
            ]
        );
        assert!(run.was_used("a/rule", "'x'"));
        assert!(!run.was_used("b/rule", "'x'") && !run.was_used("a/rule", "/x/"));
        assert!(
            run.comment_suppressions().is_empty() && run.comment_suppression_notice().is_none()
        );
        run.reset_comment_suppression();
        assert!(!run.was_used("a/rule", "'x'"));
    }

    /// Two runs of one process (`eess-ts check --watch`): the second says what it rests on, and not the first's again.
    #[test]
    fn a_run_begins_with_no_note_of_the_one_before() {
        let mut session = Session::new("/r");
        for read in ["read 2 files", "read 3 files"] {
            session.reset_comment_suppression();
            session.note(Note::says(read.to_owned()));
        }
        assert_eq!(session.notes(), [Note::says("read 3 files".to_owned())]);
    }

    #[test]
    fn a_stretch_run_apart_is_appended_as_if_it_ran_first() {
        // In one session: the import's stretch, then the report's.
        let mut whole = Session::new("/r");
        whole.write_stderr("warned at import");
        whole.record_comment_suppression("a/rule", "src/a.ts");
        whole.record_edge_coverage("a/rule", 3, 0, UntestedReason::NoEdges);
        whole.violations_written += 2;
        whole.write_stderr("reported");
        whole.record_comment_suppression("b/rule", "src/b.ts");
        whole.record_edge_coverage("a/rule", 5, 2, UntestedReason::AllFiltered);
        // The import's stretch run apart, then appended before the report's.
        let mut apart = Session::new("/r");
        apart.write_stderr("warned at import");
        apart.record_comment_suppression("a/rule", "src/a.ts");
        apart.record_edge_coverage("a/rule", 3, 0, UntestedReason::NoEdges);
        apart.violations_written += 2;
        let mut joined = Session::new("/r");
        joined.append(apart);
        joined.write_stderr("reported");
        joined.record_comment_suppression("b/rule", "src/b.ts");
        joined.record_edge_coverage("a/rule", 5, 2, UntestedReason::AllFiltered);
        assert_eq!(joined.stderr, whole.stderr);
        assert_eq!(joined.stderr_writes(), whole.stderr_writes());
        assert_eq!(joined.comment_suppressions(), whole.comment_suppressions());
        assert_eq!(joined.untested_rules(), whole.untested_rules());
        assert_eq!(joined.edge_coverage_notice(), whole.edge_coverage_notice());
        assert_eq!(joined.violations_written, whole.violations_written);
    }
}
