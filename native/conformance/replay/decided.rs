//! The decided answers of a case folder (`decided.json`, SCHEMA.md "Decided answers", finding
//! 6127), shared by `known.rs`, `runs.rs` and `gates.rs`. A comparison the native release answers
//! otherwise than stock on purpose is not hidden as "known": its new answer is pinned beside the
//! stock case, with the record that decided it, and the runner compares native's answer with the
//! pinned one. Stock's answer is never edited; the pinned one is the expected answer of that
//! comparison from then on.
//!
//! A decided entry fails the runner when its record is missing or names no record, when native
//! answers it as stock does (the pin would equal stock's), when native's answer is not the pinned
//! one (the message names the record), when it is not judged, or, on a complete run, when no
//! comparison is keyed by it (no longer used). The runner prints the pinned comparisons per record.
//! Two reasons not to judge are not a failure, each given only where the runner's file system could
//! not hold the names the case's recording made: [`NAME_REFUSED`] (macOS's refuse a name that is
//! not UTF-8) and [`NAMES_MERGED`] (macOS's make two names one); the runner prints how many it met.
//!
//! Native's answer equals the pinned one as its JSON text does: an object's keys in the same order too
//! (finding 6128). serde_json keeps the order read (`preserve_order`), but its `Value`s compare
//! equal with their keys in any order, so a change of key order alone would pass `==`; JSON
//! output is compared byte for byte, and so is its pin (as `replay/decided.mjs` compares).
//!
//! `DECIDE_FROM_NATIVE=<file>`: also append, as JSON lines, native's answer to every comparison the
//! known list holds and that differs, for `proto/conformance/decide.mjs`, which pins the entries
//! whose cause is a decided change and leaves the rest known. It never rewrites a pinned answer:
//! regenerating the pins from native is refused (SCHEMA.md).

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// One pinned answer: the record that decided it and the answer (or answers, when the runner
/// compares its key more than once).
struct Pin {
    record: String,
    answer: Value,
}

/// What a run did with one pinned key: its verdicts against stock (`Ok(true)` differs) and
/// native's answers.
#[derive(Default)]
struct Seen {
    verdicts: Vec<Result<bool, String>>,
    answers: Vec<Value>,
}

/// The pinned answers of one section of a `decided.json`, and what became of each this run.
pub struct Decided {
    file: PathBuf,
    section: Vec<String>,
    pins: BTreeMap<String, Pin>,
    problems: Vec<String>,
    /// What became of each decided key.
    seen: BTreeMap<String, Seen>,
    /// With `DECIDE_FROM_NATIVE`: where to append, and native's answers to the known list's keys.
    capture: Option<PathBuf>,
    captured: BTreeMap<String, Vec<Value>>,
    /// The eess clone the runner reads (`EESS_ROOT`), as its answers name it: a pinned and a native
    /// answer are compared with it written [`EESS_TOKEN`], so a pin holds wherever the clone is.
    root: Option<String>,
}

/// What a pinned or recorded answer writes for the eess clone the runners read (`EESS_ROOT`, the
/// token the cases' own inputs use for it): an answer that names a file of the clone names it the
/// same wherever the clone is (finding 6131).
pub const EESS_TOKEN: &str = "<EESS>";

/// The reason a runner gives, first in its `why`, for a comparison it could not stage because this
/// file system refuses a name the recording made: the bytes were not UTF-8 and making it failed with
/// `EILSEQ` (macOS's file systems; Linux's take any bytes). One of the two reasons a decided answer
/// may go unjudged without failing the runner; any other reason still fails it.
pub const NAME_REFUSED: &str = "this file system refuses a name that is not UTF-8";

/// The other: a name the case wrote is not listed by its own spelling where the runner staged it,
/// because the file system made it one with another name the recording kept apart (macOS's ignore
/// case and Unicode normalization: `src/ß` and `src/ss`, `src/api` and `src/Api`), so the staged
/// project is not the recorded one (finding 6200).
pub const NAMES_MERGED: &str = "this file system merged two names the case's recording kept apart";

/// The reason `why` is, of [`NAME_REFUSED`] and [`NAMES_MERGED`], alone or followed by what the
/// file system did; none for any other reason.
fn file_system_reason(why: &str) -> Option<&'static str> {
    [NAME_REFUSED, NAMES_MERGED].into_iter().find(|reason| {
        why.strip_prefix(reason)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(": "))
    })
}

/// The eess clone the runners read, as its answers name it: `EESS_ROOT`, else the default beside
/// the crates; none when it does not exist.
fn eess_root() -> Option<String> {
    let root = std::env::var_os("EESS_ROOT").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../native/eess-stock"),
        PathBuf::from,
    );
    fs::canonicalize(root)
        .ok()
        .map(|p| p.display().to_string())
        .filter(|p| !p.is_empty())
}

/// `value` with `root` written [`EESS_TOKEN`] in every string it holds.
pub fn tokenized(value: &Value, root: &str) -> Value {
    match value {
        Value::String(s) if s.contains(root) => Value::String(s.replace(root, EESS_TOKEN)),
        Value::Array(a) => Value::Array(a.iter().map(|v| tokenized(v, root)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, v)| (k.clone(), tokenized(v, root)))
                .collect(),
        ),
        other => other.clone(),
    }
}

impl Decided {
    /// The pins under `section` (`["cases"]`, `["suites", "<suite>"]`, `[]` for a list keyed at its
    /// top) of `dir`'s `decided.json`; none when the file is absent.
    pub fn load(dir: &Path, section: &[&str]) -> Decided {
        let file = dir.join("decided.json");
        let mut decided = Decided {
            file: file.clone(),
            section: section.iter().map(|s| (*s).to_string()).collect(),
            pins: BTreeMap::new(),
            problems: Vec::new(),
            seen: BTreeMap::new(),
            capture: std::env::var_os("DECIDE_FROM_NATIVE").map(PathBuf::from),
            captured: BTreeMap::new(),
            root: eess_root(),
        };
        let Ok(text) = fs::read_to_string(&file) else {
            return decided;
        };
        let doc = match read(&text) {
            Ok(v) => v,
            Err(e) => {
                decided
                    .problems
                    .push(format!("  {}: not JSON ({e})", file.display()));
                return decided;
            }
        };
        let mut at = &doc;
        for s in section {
            at = &at[*s];
        }
        let Some(entries) = at.as_object() else {
            return decided;
        };
        let records = records_near(dir);
        let bugs = bugs_near(dir);
        for (key, entry) in entries {
            if section.is_empty() && key == "about" {
                continue;
            }
            let answer = match (entry.get("answer"), entry.get("answers")) {
                (Some(a), None) => a.clone(),
                (None, Some(Value::Array(a))) if a.len() > 1 => Value::Array(a.clone()),
                _ => {
                    decided.problems.push(format!(
                        "  {key}: DECIDED WITHOUT AN ANSWER: an entry holds `answer` (or `answers`, two or more)"
                    ));
                    continue;
                }
            };
            let record = entry["record"].as_str().unwrap_or_default().to_string();
            if let Some(why) = record_problem(records.as_ref(), bugs.as_deref(), &record) {
                decided
                    .problems
                    .push(format!("  {key}: DECIDED WITHOUT A RECORD: {why}"));
            }
            decided.pins.insert(key.clone(), Pin { record, answer });
        }
        decided
    }

    /// Whether `key` has a pinned answer.
    pub fn contains(&self, key: &str) -> bool {
        self.pins.contains_key(key)
    }

    /// A comparison of `key`: `verdict` against stock's answer (`Ok(true)` differs, `Ok(false)`
    /// identical, `Err(why)` not judged), and native's answer as the runner compares it, asked of
    /// `answer` only where it differs and is needed: `key` is pinned, or (capturing) the known list
    /// holds it (`listed`).
    pub fn judge(
        &mut self,
        key: &str,
        verdict: Result<bool, &str>,
        listed: bool,
        answer: &dyn Fn() -> Value,
    ) {
        if self.pins.contains_key(key) {
            let seen = self.seen.entry(key.to_string()).or_default();
            if verdict == Ok(true) {
                seen.answers.push(answer());
            }
            seen.verdicts.push(verdict.map_err(str::to_string));
        } else if listed && self.capture.is_some() && verdict == Ok(true) {
            self.captured
                .entry(key.to_string())
                .or_default()
                .push(answer());
        }
    }

    /// The problems of this run, each a line naming the key and its record; `complete` when the
    /// runner made every comparison its list can name. With `DECIDE_FROM_NATIVE`, also appends the
    /// captured answers.
    pub fn finish(&self, complete: bool) -> Vec<String> {
        let mut problems = self.problems.clone();
        for (key, pin) in &self.pins {
            let record = &pin.record;
            let Some(Seen { verdicts, answers }) = self.seen.get(key) else {
                if complete {
                    problems.push(format!(
                        "  {key} ({record}): DECIDED BUT NO LONGER USED: no comparison this runner makes is keyed so; remove the pin, or record the case again"
                    ));
                }
                continue;
            };
            if let Some(Err(why)) = verdicts.iter().find(|v| v.is_err()) {
                if file_system_reason(why).is_none() {
                    problems.push(format!(
                        "  {key} ({record}): DECIDED BUT NOT JUDGED now ({why})"
                    ));
                }
                continue;
            }
            if !verdicts.contains(&Ok(true)) {
                problems.push(format!(
                    "  {key} ({record}): DECIDED BUT EQUAL TO STOCK: native answers as stock 8595143 did, so the pinned answer is not a change; remove the pin"
                ));
                continue;
            }
            let got = match answers.as_slice() {
                [one] => one.clone(),
                many => Value::Array(many.to_vec()),
            };
            let (got, pinned) = match &self.root {
                Some(root) => (tokenized(&got, root), tokenized(&pin.answer, root)),
                None => (got, pin.answer.clone()),
            };
            if !same(&got, &pinned) {
                problems.push(format!(
                    "  {key} ({record}): DECIDED ANSWER CHANGED: native no longer answers what {record} decided; {}",
                    first_difference(&pinned, &got, "answer")
                ));
            }
        }
        if let Some(out) = &self.capture
            && !self.captured.is_empty()
        {
            let mut text = String::new();
            for (key, answers) in &self.captured {
                let line = serde_json::json!({
                    "file": self.file.display().to_string(),
                    "section": self.section,
                    "key": key,
                    "answers": answers,
                });
                text.push_str(&line.to_string());
                text.push('\n');
            }
            let appended = fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(out)
                .and_then(|mut f| f.write_all(text.as_bytes()));
            if let Err(e) = appended {
                problems.push(format!("  DECIDE_FROM_NATIVE {}: {e}", out.display()));
            }
        }
        problems
    }

    /// The pinned comparisons this run met as decided, per record: `finding 6086 12, …`.
    pub fn summary(&self) -> String {
        let mut by: BTreeMap<&str, usize> = BTreeMap::new();
        for (key, pin) in &self.pins {
            if self.seen.contains_key(key) {
                *by.entry(pin.record.as_str()).or_default() += 1;
            }
        }
        let mut unjudged: BTreeMap<&str, usize> = BTreeMap::new();
        for seen in self.seen.values() {
            let reason = seen
                .verdicts
                .iter()
                .find_map(|v| v.as_ref().err().and_then(|why| file_system_reason(why)));
            if let Some(reason) = reason {
                *unjudged.entry(reason).or_default() += 1;
            }
        }
        let refused = if unjudged.is_empty() {
            String::new()
        } else {
            let each: Vec<String> = unjudged
                .iter()
                .map(|(reason, n)| format!("{n} not judged: {reason}"))
                .collect();
            format!(" ({})", each.join("; "))
        };
        if by.is_empty() {
            return format!("decided 0 ({} pinned){refused}", self.pins.len());
        }
        format!(
            "decided {} by record: {}{refused}",
            by.values().sum::<usize>(),
            by.iter()
                .map(|(r, n)| format!("{r} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// A `decided.json` as the cases beside it are read: Node wrote it, so an answer may quote half of a surrogate pair alone
/// (`\udc28`), which serde_json refuses. The half is carried as the engine carries it (`carried.rs`), so it is the same text as
/// native's, and another than U+FFFD.
fn read(text: &str) -> Result<Value, String> {
    let carried = eess_kernel::carried::request(text)?;
    serde_json::from_str(carried.as_deref().unwrap_or(text)).map_err(|e| e.to_string())
}

/// The records a pin or a known entry cites (finding NNNN of the eess-rust lab): the lab's
/// `work/findings` (with `closed/`), or, where the cases moved out of the lab, the index of the
/// lab's records the move wrote beside them (`lab-records.json`, each number's state; finding
/// 6131). The nearest above the case folder.
pub enum Records {
    Folder(PathBuf),
    Index(PathBuf, BTreeMap<String, String>),
}

/// The records nearest above `dir`, if any.
pub fn records_near(dir: &Path) -> Option<Records> {
    let dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    for at in dir.ancestors() {
        let folder = at.join("work/findings");
        if folder.is_dir() {
            return Some(Records::Folder(folder));
        }
        let index = at.join("lab-records.json");
        if let Ok(text) = fs::read_to_string(&index) {
            let doc: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            let states = doc["records"]
                .as_object()
                .map(|m| {
                    m.iter()
                        .filter_map(|(n, s)| s.as_str().map(|s| (n.clone(), s.to_string())))
                        .collect()
                })
                .unwrap_or_default();
            return Some(Records::Index(index, states));
        }
    }
    None
}

impl Records {
    /// The `**State:**` of record `number` (four digits), or why it has none.
    pub fn state(&self, number: &str) -> Result<String, String> {
        match self {
            Records::Index(index, states) => states
                .get(number)
                .cloned()
                .ok_or_else(|| format!("finding {number} has no record in {}", index.display())),
            Records::Folder(folder) => {
                let path = [folder.clone(), folder.join("closed")]
                    .iter()
                    .filter_map(|d| fs::read_dir(d).ok())
                    .flatten()
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .find(|p| {
                        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                            n.starts_with(&format!("{number}-")) && n.ends_with(".md")
                        })
                    })
                    .ok_or_else(|| {
                        format!("finding {number} has no record in {}", folder.display())
                    })?;
                let text = fs::read_to_string(&path).unwrap_or_default();
                Ok(text
                    .lines()
                    .find_map(|l| l.strip_prefix("**State:**"))
                    .map_or("?", str::trim)
                    .to_string())
            }
        }
    }
}

/// The folder of this repository's bug records: the nearest `work/bugs` above `dir`.
pub fn bugs_near(dir: &Path) -> Option<PathBuf> {
    let dir = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    dir.ancestors()
        .map(|at| at.join("work/bugs"))
        .find(|folder| folder.is_dir())
}

/// `text`'s four digits after `prefix`, if it is `<prefix>NNNN`.
fn numbered<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    text.strip_prefix(prefix)
        .filter(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Why `record` names no record: it must be `finding NNNN`, a record of the lab (`Records`), or
/// `bug NNNN`, a bug record of this repository (`work/bugs/` or `work/bugs/fixed/`, `bugs`), as new
/// work cites this repository's records (bug 0811; `replay/decided.mjs` reads them the same way since
/// bug 0725).
fn record_problem(records: Option<&Records>, bugs: Option<&Path>, record: &str) -> Option<String> {
    if let Some(number) = numbered(record, "bug ") {
        let Some(folder) = bugs else {
            return Some(format!("{record} has no record in work/bugs"));
        };
        let found = [folder.to_path_buf(), folder.join("fixed")]
            .iter()
            .filter_map(|d| fs::read_dir(d).ok())
            .flatten()
            .filter_map(Result::ok)
            .any(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|n| n.starts_with(&format!("{number}-")) && n.ends_with(".md"))
            });
        return (!found).then(|| format!("{record} has no record in {}", folder.display()));
    }
    let Some(number) = numbered(record, "finding ") else {
        return Some(format!(
            "`record` is {record:?}, not `finding NNNN` or `bug NNNN` (the record that decided the change)"
        ));
    };
    records?.state(number).err()
}

/// Whether two answers are the same JSON text: equal, with each object's keys in the same order.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((kx, vx), (ky, vy))| kx == ky && same(vx, vy))
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        _ => a == b,
    }
}

/// Where two answers first differ, by path, each side cut short.
fn first_difference(want: &Value, got: &Value, at: &str) -> String {
    match (want, got) {
        (Value::Object(w), Value::Object(g)) => {
            for (k, wv) in w {
                match g.get(k) {
                    Some(gv) if same(gv, wv) => {}
                    Some(gv) => return first_difference(wv, gv, &format!("{at}.{k}")),
                    None => return format!("{at}.{k}: pinned {}, native has none", cut(wv)),
                }
            }
            g.keys()
                .find(|k| !w.contains_key(*k))
                .map(|k| format!("{at}.{k}: native has {}, pinned none", cut(&g[k])))
                .unwrap_or_else(|| {
                    format!(
                        "{at}: keys in another order: pinned {:?}, native {:?}",
                        w.keys().collect::<Vec<_>>(),
                        g.keys().collect::<Vec<_>>()
                    )
                })
        }
        (Value::Array(w), Value::Array(g)) if w.len() == g.len() => w
            .iter()
            .zip(g)
            .enumerate()
            .find(|(_, (a, b))| !same(a, b))
            .map(|(i, (a, b))| first_difference(a, b, &format!("{at}[{i}]")))
            .unwrap_or_else(|| format!("{at}: differs")),
        (Value::String(w), Value::String(g)) => {
            let i = w
                .char_indices()
                .zip(g.chars())
                .find(|((_, a), b)| a != b)
                .map_or(w.len().min(g.len()), |((i, _), _)| i);
            let from = w.floor_char_boundary(i.saturating_sub(40));
            format!(
                "{at} at {i}: pinned {:?}, native {:?}",
                w.get(from..)
                    .unwrap_or_default()
                    .chars()
                    .take(120)
                    .collect::<String>(),
                g.get(g.floor_char_boundary(from)..)
                    .unwrap_or_default()
                    .chars()
                    .take(120)
                    .collect::<String>()
            )
        }
        _ => format!("{at}: pinned {}, native {}", cut(want), cut(got)),
    }
}

fn cut(v: &Value) -> String {
    let text = v.to_string();
    if text.chars().count() > 200 {
        format!("{}…", text.chars().take(200).collect::<String>())
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::{Decided, NAME_REFUSED, NAMES_MERGED};
    use serde_json::json;

    /// A decided answer not judged fails the runner, unless the reason is that the file system
    /// refused a name the recording made, or merged two it kept apart: that reason exactly, alone
    /// or followed by what the file system did.
    #[test]
    fn a_decided_answer_goes_unjudged_only_where_the_file_system_refuses_its_name() {
        let root = std::env::temp_dir().join(format!("decided-refused-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("work/findings/closed")).unwrap();
        std::fs::write(root.join("work/findings/closed/6075-a-decision.md"), "").unwrap();
        let dir = root.join("cases/x");
        std::fs::create_dir_all(&dir).unwrap();
        let pin = json!({ "record": "finding 6075", "cause": "…", "answer": 1 });
        let keys = [
            "refused", "alone", "merged", "other", "inside", "longer", "judged",
        ];
        let cases: serde_json::Map<String, serde_json::Value> = keys
            .iter()
            .map(|k| ((*k).to_string(), pin.clone()))
            .collect();
        std::fs::write(
            dir.join("decided.json"),
            json!({ "cases": cases }).to_string(),
        )
        .unwrap();
        let mut decided = Decided::load(&dir, &["cases"]);
        let one = || json!(1);
        let refused =
            format!("{NAME_REFUSED}: /t/d\u{fffd}/in.md: Illegal byte sequence (os error 92)");
        decided.judge("refused", Err(&refused), false, &one);
        decided.judge("alone", Err(NAME_REFUSED), false, &one);
        let merged = format!("{NAMES_MERGED}: /tmp/eess-locale-FUf2wr/src/ss/odd10.ts");
        decided.judge("merged", Err(&merged), false, &one);
        decided.judge(
            "other",
            Err("/t/d/in.md: Permission denied (os error 13)"),
            false,
            &one,
        );
        decided.judge("inside", Err(&format!("staged: {refused}")), false, &one);
        decided.judge(
            "longer",
            Err(&format!("{NAME_REFUSED}, or so")),
            false,
            &one,
        );
        decided.judge("judged", Ok(true), false, &one);
        let problems = decided.finish(true).join("\n");
        let _ = std::fs::remove_dir_all(&root);
        for key in ["other", "inside", "longer"] {
            assert!(
                problems
                    .lines()
                    .any(|l| l.contains(&format!("{key} (finding 6075): DECIDED BUT NOT JUDGED"))),
                "{key} in\n{problems}"
            );
        }
        assert_eq!(problems.lines().count(), 3, "{problems}");
        assert_eq!(
            decided.summary(),
            format!(
                "decided 7 by record: finding 6075 7 (1 not judged: {NAMES_MERGED}; 2 not judged: {NAME_REFUSED})"
            )
        );
    }

    /// An answer that quotes half of a surrogate pair alone, as Node writes it, is read and compared to the unit; a file that is not
    /// read fails the runner, whichever keys it asks for.
    #[test]
    fn a_decided_answer_may_quote_half_of_a_pair_and_a_file_that_is_not_read_is_a_problem() {
        let root = std::env::temp_dir().join(format!("decided-half-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("work/findings/closed")).unwrap();
        std::fs::write(root.join("work/findings/closed/6086-a-decision.md"), "").unwrap();
        let dir = root.join("cases/x");
        std::fs::create_dir_all(&dir).unwrap();
        let finish = |text: &str| {
            std::fs::write(dir.join("decided.json"), text).unwrap();
            let mut decided = Decided::load(&dir, &["cases"]);
            let half = eess_kernel::carried::stand_in(0xDC28).unwrap();
            decided.judge("same", Ok(true), false, &|| json!(format!("𐐀{half}x")));
            decided.judge("lost", Ok(true), false, &|| json!("𐐀\u{fffd}x"));
            decided.finish(true)
        };
        let pin = r#"{ "record": "finding 6086", "cause": "…", "answer": "𐐀\udc28x" }"#;
        let whole = format!(r#"{{ "cases": {{ "same": {pin}, "lost": {pin} }}, "others": {{}} }}"#);
        let read = finish(&whole);
        let cut_short = finish(&whole[..whole.len() - 1]);
        // The character that a half is carried as: the two cannot be told apart.
        let both = finish(&whole.replace("…", "\u{10dc28}"));
        let _ = std::fs::remove_dir_all(&root);
        let [changed] = &read[..] else {
            panic!("{read:?}");
        };
        assert!(
            changed.contains("lost (finding 6086): DECIDED ANSWER CHANGED"),
            "{changed}"
        );
        for (found, why) in [(cut_short, "EOF"), (both, "half of a surrogate pair alone")] {
            let [found] = &found[..] else {
                panic!("{found:?}");
            };
            assert!(
                found.contains("decided.json: not JSON (") && found.contains(why),
                "{found}"
            );
        }
    }

    /// Each failure rule of a decided answer, on a `decided.json` written beside a records folder.
    #[test]
    fn a_decided_answer_fails_when_it_changes_equals_stock_is_unused_or_has_no_record() {
        let root = std::env::temp_dir().join(format!("decided-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("work/findings/closed")).unwrap();
        std::fs::write(root.join("work/findings/closed/6086-a-decision.md"), "").unwrap();
        std::fs::create_dir_all(root.join("work/bugs/fixed")).unwrap();
        std::fs::write(root.join("work/bugs/fixed/0811-a-fix.md"), "").unwrap();
        let dir = root.join("cases/x");
        std::fs::create_dir_all(&dir).unwrap();
        let pin = |record: &str| json!({ "record": record, "cause": "…", "answer": 1 });
        let doc = json!({ "about": "…", "cases": {
            "kept": pin("finding 6086"),
            "changed": pin("finding 6086"),
            "stock": pin("finding 6086"),
            "unused": pin("finding 6086"),
            "unnamed": pin("bug 0304"),
            "fixed": pin("bug 0811"),
            "unknown": pin("finding 9999"),
            "reordered": { "record": "finding 6086", "cause": "…", "answer": { "a": 1, "b": [{ "c": 2, "d": 3 }] } },
        } });
        std::fs::write(dir.join("decided.json"), doc.to_string()).unwrap();
        let mut decided = Decided::load(&dir, &["cases"]);
        assert!(decided.contains("kept") && !decided.contains("about"));
        let one = || json!(1);
        decided.judge("kept", Ok(true), false, &one);
        decided.judge("changed", Ok(true), false, &|| json!(2));
        decided.judge("stock", Ok(false), false, &one);
        decided.judge("unnamed", Ok(true), false, &one);
        decided.judge("fixed", Ok(true), false, &one);
        decided.judge("unknown", Ok(true), false, &one);
        let reordered: serde_json::Value =
            serde_json::from_str(r#"{ "a": 1, "b": [{ "d": 3, "c": 2 }] }"#).unwrap();
        assert_eq!(
            reordered, doc["cases"]["reordered"]["answer"],
            "== ignores key order"
        );
        decided.judge("reordered", Ok(true), false, &|| reordered.clone());
        let problems = decided.finish(true).join("\n");
        let _ = std::fs::remove_dir_all(&root);
        for (key, what) in [
            ("changed (finding 6086)", "DECIDED ANSWER CHANGED"),
            ("stock (finding 6086)", "DECIDED BUT EQUAL TO STOCK"),
            ("unused (finding 6086)", "DECIDED BUT NO LONGER USED"),
            (
                "unnamed",
                "DECIDED WITHOUT A RECORD: bug 0304 has no record in",
            ),
            ("unknown", "finding 9999 has no record"),
            (
                "reordered (finding 6086)",
                r#"DECIDED ANSWER CHANGED: native no longer answers what finding 6086 decided; answer.b[0]: keys in another order: pinned ["c", "d"], native ["d", "c"]"#,
            ),
        ] {
            assert!(
                problems
                    .lines()
                    .any(|l| l.contains(key) && l.contains(what)),
                "{key}: {what} in\n{problems}"
            );
        }
        assert!(!problems.contains("kept"), "{problems}");
        assert!(!problems.contains("fixed"), "{problems}");
        assert_eq!(problems.lines().count(), 6, "{problems}");
        assert_eq!(
            decided.summary(),
            "decided 7 by record: bug 0304 1, bug 0811 1, finding 6086 4, finding 9999 1"
        );
    }
}
