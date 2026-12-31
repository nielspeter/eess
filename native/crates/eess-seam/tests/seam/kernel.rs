//! The kernel's operations over the seam (finding 4285): a receipt filtered and reported by the
//! native kernel, the run's state kept on the handle, and every request and answer line the
//! schema's.
use std::path::{Path, PathBuf};

use crate::support::schema::Schema;
use crate::support::{request, scratch};
use eess_seam::Engine;
use serde_json::{Value, json};

fn schema() -> Schema {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/eess-plan-1.schema.json");
    Schema::read(&path)
}

/// Judges `body` as the kernel's `op` in `dir`, checks the request and its answer line against the
/// schema, and answers the line.
fn ask(engine: &Engine, schema: &Schema, dir: &Path, op: &str, body: Value) -> Value {
    let r = request("eess", op, Some(dir), body);
    schema
        .check("request", &r)
        .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
    let answer: Value = serde_json::from_str(&engine.judge(&r.to_string())).unwrap();
    schema.check("answer", &answer).unwrap();
    assert_eq!(answer["exit"], 0, "{answer}");
    assert_eq!(
        answer["stderr"], "",
        "the kernel's writes are in its line: {answer}"
    );
    let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    let def = if op == "state" {
        "eess-state-said"
    } else {
        "eess-kernel-said"
    };
    schema
        .check(def, &line)
        .unwrap_or_else(|e| panic!("a line outside the schema: {e}\n{line}"));
    line
}

fn finding(file: &Path, line: u32, element: &str) -> Value {
    json!({ "rule": "a rule", "element": element, "file": file, "line": line, "message": "is wrong" })
}

fn writes(line: &Value) -> Vec<(String, String)> {
    line["writes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| (w[0].as_str().unwrap().into(), w[1].as_str().unwrap().into()))
        .collect()
}

/// A folder with `a.ts`, which waives `my/rule` on its line 3, and `plain.ts`, which waives nothing.
fn fixture(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let dir = scratch(name);
    let file = dir.join("a.ts");
    std::fs::write(
        &file,
        "const a = 1\n// eess-exclude my/rule: accepted here\nconst b = 2\nconst c = 3\n",
    )
    .unwrap();
    let plain = dir.join("plain.ts");
    std::fs::write(
        &plain,
        "const a = 1\nconst b = 2\nconst c = 3\nconst d = 4\n",
    )
    .unwrap();
    (dir, file, plain)
}

/// `check` over a receipt: `.excluding()` and an `eess-exclude` comment remove what they match, the
/// pattern that matches nothing is a finding of the kernel's own (ADR-028), the rule's metadata is stamped
/// where it was absent, the report is written, and what is left is thrown, each finding named as the
/// receipt's own.
#[test]
fn check_filters_reports_and_throws_the_receipts_own_findings() {
    let (schema, engine) = (schema(), Engine::new());
    let (dir, file, _) = fixture("kernel-check");
    let receipt = json!({ "violations": [
        finding(&file, 1, "A"),
        finding(&file, 3, "B"),
        finding(&file, 4, "C"),
    ], "evidence": { "examined": 3 } });
    let rule = json!({ "id": "my/rule", "reason": "it matters", "docs": "https://d", "exclusions": [{ "text": "A" }, { "regex": "^Z", "flags": "" }], "silent": [] });
    let line = ask(
        &engine,
        &schema,
        &dir,
        "terminal",
        json!({ "terminal": "check", "receipt": receipt, "rule": rule }),
    );
    let w = writes(&line);
    assert_eq!(w.len(), 1, "{line}");
    assert_eq!(w[0].0, "stderr");
    assert!(
        w[0].1.starts_with("Architecture Violation [1 of 2]"),
        "{}",
        w[0].1
    );
    assert_eq!(line["result"], Value::Null);
    let mut line = line;
    let made = line["threw"]["violations"][1].take();
    line["threw"]["violations"].as_array_mut().unwrap().pop();
    let made = &made["violation"];
    assert_eq!(made["element"], "/^Z/", "{made}");
    assert_eq!(made["bypassFilters"], true, "{made}");
    assert_eq!(
        line["threw"],
        json!({ "violations": [{ "at": 2, "set": { "ruleId": "my/rule", "because": "it matters", "docs": "https://d" } }], "reason": "it matters", "evidence": null, "from": "terminal" })
    );
    // The waiver is the run's: the state says it, and so does a later JSON report.
    let state = ask(&engine, &schema, &dir, "state", json!({ "read": true }));
    assert_eq!(
        state["suppressions"],
        json!([{ "ruleId": "my/rule", "file": file }])
    );
    assert!(
        state["commentNotice"]
            .as_str()
            .unwrap()
            .starts_with("[eess] 1 finding suppressed by inline // eess-exclude comments."),
        "{state}"
    );
    assert_eq!(state["written"], 2);
    let json_report = ask(
        &engine,
        &schema,
        &dir,
        "report",
        json!({ "receipt": { "violations": [finding(&file, 4, "C")], "evidence": { "examined": 1 } }, "format": "json" }),
    );
    let (stream, text) = &writes(&json_report)[0];
    assert_eq!(stream, "stdout");
    let doc: Value = serde_json::from_str(text).unwrap();
    assert_eq!(
        doc["commentSuppressed"],
        json!([{ "ruleId": "my/rule", "file": file }])
    );
    assert_eq!(doc["summary"]["examined"], 1);
}

/// `violations()` hands back the receipt's own findings, stamped, with its evidence, and writes
/// nothing but the filters' notices; a rule with nothing left passes `check` in silence.
#[test]
fn violations_keeps_the_evidence_and_a_clean_check_passes() {
    let (schema, engine) = (schema(), Engine::new());
    let (dir, _, file) = fixture("kernel-violations");
    let receipt = json!({ "violations": [finding(&file, 1, "A")], "evidence": { "examined": 4, "declaredEmpty": true } });
    let line = ask(
        &engine,
        &schema,
        &dir,
        "terminal",
        json!({ "terminal": "violations", "receipt": receipt, "rule": { "reason": "why" } }),
    );
    assert_eq!(writes(&line), vec![]);
    assert_eq!(
        line["result"],
        json!({ "violations": [{ "at": 0, "set": { "because": "why" } }], "evidence": { "examined": 4, "declaredEmpty": true } })
    );
    let clean = ask(
        &engine,
        &schema,
        &dir,
        "terminal",
        json!({ "terminal": "check", "receipt": { "violations": [], "evidence": { "examined": 2 } }, "rule": {} }),
    );
    assert_eq!(
        (clean["writes"].clone(), clean["threw"].clone()),
        (json!([]), Value::Null)
    );
    // A receipt the evidence gate refuses at the report: `reportViolations` throws, not the check.
    let expired = ask(
        &engine,
        &schema,
        &dir,
        "terminal",
        json!({ "terminal": "check", "receipt": { "violations": [finding(&file, 1, "A")], "evidence": { "examined": 1, "declaredEmpty": true } }, "rule": {} }),
    );
    assert_eq!(expired["threw"]["from"], "report", "{expired}");
    assert_eq!(
        expired["threw"]["violations"][1]["violation"]["rule"], "emitter/expired-declaration",
        "{expired}"
    );
}

/// `warn`: the findings are written as warnings and only a configuration finding is thrown; as json,
/// the document says how many units were examined while it is still the receipt.
#[test]
fn warn_writes_and_throws_only_what_it_cannot_soften() {
    let (schema, engine) = (schema(), Engine::new());
    let (dir, _, file) = fixture("kernel-warn");
    let mut configuration = finding(&file, 0, "cfg");
    configuration["bypassFilters"] = json!(true);
    let receipt = json!({ "violations": [finding(&file, 1, "A"), configuration], "evidence": { "examined": 2 } });
    let line = ask(
        &engine,
        &schema,
        &dir,
        "terminal",
        json!({ "terminal": "warn", "receipt": receipt, "rule": {}, "format": "json" }),
    );
    let w = writes(&line);
    assert_eq!(w.len(), 1, "{line}");
    assert_eq!(w[0].0, "stderr");
    let doc: Value = serde_json::from_str(&w[0].1).unwrap();
    assert_eq!(doc["summary"]["examined"], 2, "{doc}");
    assert_eq!(line["threw"]["violations"], json!([{ "at": 1 }]));
}

/// A baseline the host read and a diff it made are handed over by what they hold; the diff's notice
/// is said once a run.
#[test]
fn a_baseline_and_a_diff_narrow_and_the_notice_is_said_once() {
    let (schema, engine) = (schema(), Engine::new());
    let (dir, _, file) = fixture("kernel-narrow");
    let other = dir.join("b.ts");
    std::fs::write(&other, "const d = 4\n").unwrap();
    let known: eess_kernel::Violation = serde_json::from_value(finding(&file, 1, "known")).unwrap();
    let hash = eess_kernel::baseline::hash_violation(&known, None);
    let receipt = json!({ "violations": [
        finding(&file, 1, "known"),
        finding(&file, 4, "new"),
        finding(&other, 1, "unchanged file"),
    ], "evidence": { "examined": 3 } });
    let body = |receipt: &Value| {
        json!({ "terminal": "check", "receipt": receipt, "rule": {},
            "baseline": { "known": [hash], "root": null, "accepted": [] },
            "diff": { "changed": [file], "baseBranch": "main" } })
    };
    let line = ask(&engine, &schema, &dir, "terminal", body(&receipt));
    let w = writes(&line);
    assert!(
        w[0].1.starts_with("[eess] Diff-aware mode is active: this run reports only findings in the files changed. "),
        "the kernel's notice names no count of files: {}",
        w[0].1
    );
    assert_eq!(line["threw"]["violations"], json!([{ "at": 1 }]));
    let again = ask(&engine, &schema, &dir, "terminal", body(&receipt));
    assert!(
        !writes(&again)
            .iter()
            .any(|(_, t)| t.contains("Diff-aware mode is active")),
        "said once a run"
    );
    // Forgotten with the reset `resetDiffDisclosureForTests` asks for; kept by `clear()`.
    engine.clear().unwrap();
    let state = ask(&engine, &schema, &dir, "state", json!({ "read": true }));
    assert_eq!(state["diffNoticed"], true, "{state}");
    ask(
        &engine,
        &schema,
        &dir,
        "state",
        json!({ "reset": "diff-disclosure" }),
    );
    let active = ask(
        &engine,
        &schema,
        &dir,
        "state",
        json!({ "active": { "suppressed": 2, "changedFiles": 1, "baseBranch": "dev" } }),
    );
    assert_eq!(
        active["notice"],
        "[eess] Diff-aware mode is active: this run reports only findings in the 1 file changed since 'dev'. Findings in unchanged files are suppressed and will not appear, however many there are. Remove `diff` from the check options to see every finding."
    );
}

/// A file the host's source-text registry claims is read from what the host hands over, or reported
/// as unreadable (ADR-024), never read from the disk.
#[test]
fn a_claimed_files_waivers_come_from_the_host() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-claimed");
    let receipt = json!({ "violations": [
        finding(Path::new("/claimed/a.md"), 3, "A"),
        finding(Path::new("/claimed/b.md"), 1, "B"),
    ], "evidence": { "examined": 2 } });
    let line = ask(
        &engine,
        &schema,
        &dir,
        "terminal",
        json!({ "terminal": "violations", "receipt": receipt, "rule": { "id": "my/rule" },
            "sources": {
                "/claimed/a.md": { "text": "x\n<!-- eess-exclude my/rule: fine -->\nthe line\n" },
                "/claimed/b.md": { "cause": "the registry is malformed", "remedy": "register it properly" },
            } }),
    );
    let kept = line["result"]["violations"].as_array().unwrap();
    assert_eq!(kept.len(), 2, "{line}");
    assert_eq!(kept[0]["at"], 1);
    let refused = &kept[1]["violation"];
    assert_eq!(refused["element"], "my/rule@/claimed/b.md", "{line}");
    assert_eq!(
        refused["message"],
        "This rule's waivers for '/claimed/b.md' were not read: the registry is malformed."
    );
}

/// `finishPreset`: a bare array meets the evidence gate; `return` writes nothing, `throw` writes the
/// report and throws the gated receipt, `warn` throws only what it cannot soften.
#[test]
fn finish_preset_gates_and_delivers_by_its_mode() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-preset");
    let bare = json!({ "violations": [], "evidence": null });
    let returned = ask(
        &engine,
        &schema,
        &dir,
        "finish-preset",
        json!({ "receipt": bare, "report": "return" }),
    );
    assert_eq!(returned["writes"], json!([]));
    assert_eq!(
        returned["result"]["violations"][0]["violation"]["rule"],
        "emitter/no-receipt"
    );
    let receipt = json!({ "violations": [finding(&dir.join("x.ts"), 1, "A")], "evidence": { "examined": 1 } });
    let thrown = ask(
        &engine,
        &schema,
        &dir,
        "finish-preset",
        json!({ "receipt": receipt, "format": "github", "reason": "r" }),
    );
    assert_eq!(writes(&thrown)[0].0, "stdout");
    assert!(writes(&thrown)[0].1.starts_with("::error "), "{thrown}");
    assert_eq!(
        thrown["threw"],
        json!({ "violations": [{ "at": 0 }], "reason": "r", "evidence": { "examined": 1 } })
    );
    let warned = ask(
        &engine,
        &schema,
        &dir,
        "finish-preset",
        json!({ "receipt": receipt, "report": "warn" }),
    );
    assert_eq!(warned["threw"], Value::Null);
    assert_eq!(warned["result"]["violations"], json!([{ "at": 0 }]));
    let state = ask(&engine, &schema, &dir, "state", json!({ "read": true }));
    assert_eq!(state["written"], 2, "{state}");
}

/// What a dialect's terminal did on another handle joins the run; a reset forgets it.
#[test]
fn the_run_takes_in_and_forgets_suppressions() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-state");
    let state = ask(
        &engine,
        &schema,
        &dir,
        "state",
        json!({ "record": [{ "ruleId": "a", "file": "" }, { "ruleId": "a", "file": "" }], "diffNoticed": true }),
    );
    assert_eq!(state["suppressions"].as_array().map(Vec::len), Some(2));
    assert_eq!(state["diffNoticed"], true);
    let read = ask(&engine, &schema, &dir, "state", json!({ "read": true }));
    assert_eq!(
        read["commentNotice"],
        "[eess] 2 findings suppressed by inline // eess-exclude comments. They are exemptions, not passes:\n  - a in (no file) (2×)"
    );
    assert_eq!(read["notice"], Value::Null);
    // Edge coverage, as `recordEdgeCoverage` keeps it: the most subjects, the fewest edges.
    ask(
        &engine,
        &schema,
        &dir,
        "state",
        json!({ "coverage": [
            { "rule": "only/x", "subjects": 2, "edges": 1, "reason": "none-matched" },
            { "rule": "only/x", "subjects": 3, "edges": 0, "reason": "all-filtered" },
            { "rule": "only/y", "subjects": 1, "edges": 4 },
        ] }),
    );
    let covered = ask(&engine, &schema, &dir, "state", json!({ "read": true }));
    assert_eq!(
        covered["untested"],
        json!([{ "rule": "only/x", "subjects": 3, "edges": 0, "reason": "all-filtered" }])
    );
    assert!(
        covered["coverageNotice"]
            .as_str()
            .unwrap()
            .starts_with("[eess] 1 allowlist rule passed without testing a single edge:\n  - only/x\n    3 subjects, 0 edges tested — those subjects DO have imports"),
        "{covered}"
    );
    let notice = ask(
        &engine,
        &schema,
        &dir,
        "state",
        json!({ "suppression": { "suppressed": 1 } }),
    );
    assert_eq!(
        notice["notice"],
        "[eess] Diff-aware mode suppressed 1 finding outside the changed files. Those findings are real and still present — this run did not check them. Re-run without diff-aware mode to see every finding."
    );
    let reset = ask(
        &engine,
        &schema,
        &dir,
        "state",
        json!({ "reset": "edge-coverage" }),
    );
    assert_eq!(reset["untested"], json!([]));
    let reset = ask(
        &engine,
        &schema,
        &dir,
        "state",
        json!({ "reset": "comment-suppression" }),
    );
    assert_eq!(reset["suppressions"], json!([]));
}

/// eess-mermaid's command reports each rule as it comes, and says after its summary how much each looked at (plan 1285): each run
/// its own, for a watched one is followed by another on the same handle. A document in JSON would have said it of its rule.
#[test]
fn a_run_that_reports_each_rule_says_at_its_end_what_each_looked_at() {
    let (engine, dir) = (Engine::new(), scratch("reported-run"));
    let asked = |format: &str, member: &str, value: Value, file: Option<&str>| {
        let mut body = json!({ "run": "eess-mermaid", "format": format });
        body[member] = value;
        if let Some(file) = file {
            body["file"] = json!(file);
        }
        let ran = engine.judge(&request("eess", "run", Some(&dir), body).to_string());
        let ran: Value = serde_json::from_str(&ran).unwrap();
        assert_eq!(ran["exit"], 0, "{ran}");
        writes(&serde_json::from_str(ran["stdout"].as_str().unwrap()).unwrap())
    };
    let run = |format: &str| {
        asked(format, "begin", json!(true), None);
        for (id, examined) in [("a", 2), ("b", 9)] {
            let looked = json!([{ "rule": "r", "ruleId": id, "examined": examined, "of": 9, "unit": "diagram classes" }]);
            let receipt =
                json!({ "violations": [], "evidence": { "examined": examined, "looked": looked } });
            assert_eq!(asked(format, "receipt", receipt, Some("m.rules.ts")), []);
        }
        let ended = asked(format, "finish", json!({ "files": 1, "started": 0 }), None);
        let texts = ended
            .iter()
            .map(|(stream, text)| format!("{stream}: {text}"));
        texts.collect::<String>()
    };
    let lines = "  what each rule looked at:\n    2 of 9 diagram classes: `a`\n    all 9 diagram classes: `b`\n";
    for _ in 0..2 {
        let said = run("terminal");
        assert!(
            said.contains("2 rules across 1 file \u{b7} 0 failing")
                && said.ends_with(&format!("stderr: {lines}")),
            "{said}"
        );
    }
    assert_eq!(run("github"), format!("stdout: {lines}"));
    assert_eq!(run("json"), "");
}

/// The words of a request are its own `host`'s (plan 0686, task 43): a handle that ran another language's rules
/// between two requests answers the second as the first, and a request with a `host` is said in it.
#[test]
fn the_words_of_a_host_are_its_requests_and_not_the_handles() {
    let (schema, engine) = (schema(), Engine::new());
    let (dir, file, _) = fixture("kernel-words");
    let python = json!({ "language": "python", "spelling": { "excluding": "excluding" } });
    // A declaration that is not true any longer: a finding that says what does not suppress it.
    let expired = json!({ "violations": [], "evidence": { "examined": 1, "declaredEmpty": true } });
    let waived = json!({ "violations": [finding(&file, 3, "B")], "evidence": { "examined": 1 } });
    let of = |body: &Value, host: Option<&Value>| {
        let mut body = body.clone();
        if let Some(host) = host {
            body["host"] = host.clone();
        }
        body
    };
    let bodies = [
        ("report", json!({ "receipt": expired })),
        ("finish-preset", json!({ "receipt": expired })),
        (
            "terminal",
            json!({ "terminal": "check", "receipt": waived, "rule": { "id": "my/rule" } }),
        ),
        ("state", json!({ "read": true })),
        ("state", json!({ "reset": "comment-suppression" })),
    ];
    let asked = |host: Option<&Value>| -> Vec<Value> {
        let answered = bodies.iter().map(|(op, body)| {
            let mut answer = ask(&engine, &schema, &dir, op, of(body, host));
            // How many findings the run has written counts on, whoever asks.
            answer.as_object_mut().unwrap().remove("written");
            answer
        });
        answered.collect()
    };
    let before = asked(None);
    let between = asked(Some(&python));
    let run = request(
        "eess",
        "run",
        Some(&dir),
        json!({ "run": "eess", "format": "terminal", "started": 0, "host": python,
                "ruleFiles": [{ "file": "rules.py", "builders": [{ "receipt": waived }] }] }),
    );
    let ran: Value = serde_json::from_str(&engine.judge(&run.to_string())).unwrap();
    assert_eq!(ran["exit"], 0, "{ran}");
    let after = asked(None);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(before, after);
    let said = |answers: &[Value]| serde_json::to_string(answers).unwrap();
    assert!(said(&before).contains("a `// eess-exclude` comment"));
    assert!(said(&before).contains(".asSeverity('warn')"));
    let between = said(&between);
    assert!(between.contains("No waiver applies to this."), "{between}");
    assert!(!between.contains("asSeverity"), "{between}");
}

/// The run's list of suppressions says what opened each waiver's comment and the waived finding's line, where it is not
/// `//`: a host hands the list on (`record`), and a list without them would make a `#` waiver a `//` one, of no line.
#[test]
fn a_suppression_is_handed_back_with_what_opened_its_comment() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-comment");
    let recorded = json!([{ "ruleId": "a", "file": "a.py", "comment": "#", "line": 3 }, { "ruleId": "b", "file": "b.ts" }]);
    let state = ask(
        &engine,
        &schema,
        &dir,
        "state",
        json!({ "record": recorded }),
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(state["suppressions"], recorded);
    let notice = state["commentNotice"].as_str().unwrap();
    assert!(
        notice.contains("inline # and // eess-exclude comments"),
        "{notice}"
    );
    assert!(
        notice.contains("  - a in a.py:3\n") && notice.contains("  - b in b.ts"),
        "{notice}"
    );
}

/// A `silent()` exclusion with a reason that matches nothing says nothing, one with none (`unstated`) is told that a
/// reason is missing, a field the receipt's finding already has is not stamped over, and `format: "terminal"` is the
/// default's report.
#[test]
fn a_silent_exclusion_and_a_findings_own_fields_are_left_alone() {
    let (schema, engine) = (schema(), Engine::new());
    let (dir, _, file) = fixture("kernel-silent");
    let mut own = finding(&file, 1, "A");
    own["ruleId"] = json!("its/own");
    own["because"] = json!("its own reason");
    let body = |id: &str, silent: Value| {
        json!({ "terminal": "violations", "format": "terminal",
            "receipt": { "violations": [own.clone()], "evidence": { "examined": 1 } },
            "rule": { "id": id, "reason": "the rule's", "exclusions": [{ "text": "Z" }], "silent": silent } })
    };
    let quiet = ask(
        &engine,
        &schema,
        &dir,
        "terminal",
        body("my/silent", json!([0])),
    );
    assert_eq!(writes(&quiet), vec![], "{quiet}");
    assert_eq!(quiet["result"]["violations"], json!([{ "at": 0 }]));
    let said = ask(
        &engine,
        &schema,
        &dir,
        "terminal",
        body("my/said", json!([])),
    );
    assert_eq!(writes(&said), vec![], "{said}");
    let nothing = |line: &Value| {
        let violations = line["result"]["violations"].as_array().unwrap();
        let [_, made] = violations.as_slice() else {
            panic!("not the receipt's finding and one of the kernel's: {line}");
        };
        let message = made["violation"]["message"].as_str().unwrap();
        assert!(
            message.starts_with("This exclusion excludes nothing: 'Z'"),
            "{line}"
        );
        message.contains("states no reason")
    };
    assert!(!nothing(&said));
    let mut unstated = body("my/unstated", json!([]));
    unstated["rule"]["unstated"] = json!([0]);
    assert!(nothing(&ask(&engine, &schema, &dir, "terminal", unstated)));
}

/// `warn` over findings it can soften throws nothing and returns nothing: the report is written.
#[test]
fn a_warn_with_nothing_to_throw_returns_empty() {
    let (schema, engine) = (schema(), Engine::new());
    let (dir, _, file) = fixture("kernel-warn-clean");
    let line = ask(
        &engine,
        &schema,
        &dir,
        "terminal",
        json!({ "terminal": "warn", "receipt": { "violations": [finding(&file, 1, "A")], "evidence": { "examined": 1 } }, "rule": {} }),
    );
    assert_eq!(line["threw"], Value::Null, "{line}");
    assert_eq!(
        line["result"],
        json!({ "violations": [], "evidence": null })
    );
    let w = writes(&line);
    assert_eq!(w.len(), 1, "{line}");
    assert_eq!(w[0].0, "stderr");
}

/// The state names each reason a rule went untested, and a notice for nothing suppressed is none.
#[test]
fn the_state_names_every_untested_reason_and_no_notice_for_nothing() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-reasons");
    let state = ask(
        &engine,
        &schema,
        &dir,
        "state",
        json!({ "coverage": [
            { "rule": "only/a", "subjects": 1, "edges": 0, "reason": "no-edges" },
            { "rule": "only/b", "subjects": 2, "edges": 0, "reason": "none-matched" },
        ], "active": { "suppressed": 0, "changedFiles": 1 }, "suppression": { "suppressed": 0 } }),
    );
    assert_eq!(
        state["untested"],
        json!([
            { "rule": "only/a", "subjects": 1, "edges": 0, "reason": "no-edges" },
            { "rule": "only/b", "subjects": 2, "edges": 0, "reason": "none-matched" },
        ])
    );
    assert_eq!(state["notice"], Value::Null, "{state}");
}

/// What the kernel cannot read is declined by a reason, never guessed at.
#[test]
fn what_the_kernel_cannot_read_is_declined() {
    let engine = Engine::new();
    let dir = scratch("kernel-declined");
    let answer =
        |r: Value| -> Value { serde_json::from_str(&engine.judge(&r.to_string())).unwrap() };
    let no_cwd = answer(request("eess", "state", None, json!({ "read": true })));
    assert_eq!(no_cwd["declined"], "no-working-directory", "{no_cwd}");
    let gone = answer(request(
        "eess",
        "state",
        Some(&dir.join("not-there")),
        json!({ "read": true }),
    ));
    assert_eq!(gone["declined"], "no-working-directory", "{gone}");
    let a_file = dir.join("a-file");
    std::fs::write(&a_file, "").unwrap();
    let not_a_dir = answer(request(
        "eess",
        "state",
        Some(&a_file),
        json!({ "read": true }),
    ));
    assert_eq!(not_a_dir["declined"], "no-working-directory", "{not_a_dir}");
    for (op, body, detail) in [
        (
            "terminal",
            json!({ "terminal": "check", "receipt": { "violations": [], "evidence": { "examined": 1 } }, "rule": { "exclusions": [{ "glob": "*.ts" }] } }),
            r#"an exclusion that is neither text nor a pattern: {"glob":"*.ts"}"#,
        ),
        (
            "state",
            json!({ "record": [{ "ruleId": "a", "file": 1 }] }),
            r#"a suppression that is not one: {"ruleId":"a","file":1}"#,
        ),
        // A comment no dialect opens one with would be handed on as `//`, and the notice name the wrong one.
        (
            "state",
            json!({ "record": [{ "ruleId": "a", "file": "a.lua", "comment": "--" }] }),
            r#"a suppression whose comment is none: {"ruleId":"a","file":"a.lua","comment":"--"}"#,
        ),
        // Written without it, the notice would send its reader to line 0.
        (
            "state",
            json!({ "record": [{ "ruleId": "a", "file": "a.py", "comment": "#", "line": "3" }] }),
            r##"a suppression whose line is none: {"ruleId":"a","file":"a.py","comment":"#","line":"3"}"##,
        ),
        // A host the kernel has no words for is told so, in whatever it asks, and never answered in TypeScript's.
        (
            "state",
            json!({ "read": true, "host": { "language": "lua" } }),
            r#"a `host` whose `language` is not "typescript" or "python": {"language":"lua"}"#,
        ),
        (
            "terminal",
            json!({ "terminal": "check", "receipt": { "violations": [], "evidence": { "examined": 1 } }, "rule": {}, "host": { "language": "python" } }),
            r#"a `host` with no `spelling` of its steps (an object of texts): {"language":"python"}"#,
        ),
    ] {
        let a = answer(request("eess", op, Some(&dir), body.clone()));
        assert_eq!(
            (a["declined"].as_str(), a["detail"].as_str()),
            (Some("operation-not-read"), Some(detail)),
            "{op} {body}: {a}"
        );
    }
    for (op, body) in [
        ("nothing", json!({})),
        ("terminal", json!({ "terminal": "check", "rule": {} })),
        (
            "terminal",
            json!({ "terminal": "sometimes", "receipt": { "violations": [], "evidence": null }, "rule": {} }),
        ),
        (
            "terminal",
            json!({ "terminal": "check", "receipt": { "violations": [], "evidence": { "examined": 1 } }, "rule": { "exclusions": [{ "regex": "(", "flags": "" }] } }),
        ),
        (
            "terminal",
            json!({ "terminal": "violations", "receipt": { "violations": [], "evidence": { "examined": 1 } }, "rule": {}, "diff": { "changed": null, "baseBranch": "main" } }),
        ),
        (
            "finish-preset",
            json!({ "receipt": { "violations": [], "evidence": null }, "report": "loudly" }),
        ),
        (
            "report",
            json!({ "receipt": { "violations": [], "evidence": null }, "format": "xml" }),
        ),
        ("state", json!({ "reset": "everything" })),
        (
            "state",
            json!({ "coverage": [{ "rule": "r", "subjects": 1, "edges": 0, "reason": "maybe" }] }),
        ),
    ] {
        let a = answer(request("eess", op, Some(&dir), body.clone()));
        assert_eq!(a["declined"], "operation-not-read", "{op} {body}: {a}");
    }
}

#[test]
fn a_receipt_that_is_not_one_is_refused_and_a_diff_notice_names_the_changed_files() {
    let (dir, _, _) = fixture("kernel-receipt-not-one");
    let r = request(
        "eess",
        "terminal",
        Some(&dir),
        json!({ "terminal": "check", "receipt": "nothing", "rule": {} }),
    );
    let a: Value = serde_json::from_str(&Engine::new().judge(&r.to_string())).unwrap();
    assert_eq!(a["declined"], "operation-not-read", "{a}");
    assert!(
        a["detail"]
            .as_str()
            .unwrap()
            .starts_with("a receipt that is not one: "),
        "{a}"
    );
    let notice = ask(
        &Engine::new(),
        &schema(),
        &dir,
        "state",
        json!({ "suppression": { "suppressed": 2, "changedFiles": 3, "baseBranch": "dev" } }),
    );
    let said = notice["notice"].as_str().unwrap();
    assert!(said.contains("suppressed 2 findings"), "{said}");
}

/// Judges the kernel's `rule` with `host` answering its calls, every host call checked against the
/// schema's `eess-kernel-host-call` and the line against `eess-kernel-rule-said`.
fn rule_said(
    engine: &Engine,
    schema: &Schema,
    dir: &Path,
    plan: Value,
    host: &mut dyn FnMut(&Value) -> Value,
) -> Value {
    let r = request("eess", "rule", Some(dir), json!({ "plan": plan }));
    schema
        .check("request", &r)
        .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
    let text = engine.judge_with(&r.to_string(), &mut |call: String| {
        let call: Value = serde_json::from_str(&call).unwrap();
        schema
            .check("eess-kernel-host-call", &call)
            .unwrap_or_else(|e| panic!("a host call outside the schema: {e}\n{call}"));
        Ok(host(&call).to_string())
    });
    let answer: Value = serde_json::from_str(&text).unwrap();
    schema.check("answer", &answer).unwrap();
    let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    schema
        .check("eess-kernel-rule-said", &line)
        .unwrap_or_else(|e| panic!("a line outside the schema: {e}\n{line}"));
    line
}

fn indices(call: &Value) -> Vec<usize> {
    call["elements"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i.as_u64().unwrap() as usize)
        .collect()
}

/// A builder extending the kernel's `RuleBuilder` outside eess (finding 4630): the kernel selects
/// through the caller's predicate, evaluates its condition over the selection, names the caller's
/// own findings by the order returned, and answers `select()`; a correspondence is matched and
/// reported by the kernel, its `identify` and keys called back; a throw is the caller's.
#[test]
fn a_kernel_rule_calls_the_callers_functions_back_and_names_their_findings() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-rule");
    let names = ["alpha", "beta", "apex"];
    let mut host = |call: &Value| -> Value {
        match call["call"].as_str() {
            Some("select") => json!({
                "admitted": (0..names.len()).filter(|i| names[*i].starts_with('a')).collect::<Vec<_>>(),
                "undecided": [],
            }),
            Some("evaluate") => {
                let at = indices(call);
                assert_eq!(call["context"]["ruleId"], "w/none");
                json!({
                    "violations": at.iter().map(|i| json!({ "rule": call["context"]["rule"], "element": names[*i], "file": "w.ts", "line": 3, "message": "should not exist" })).collect::<Vec<_>>(),
                    "keys": at.iter().map(|_| json!(["rule", "element", "file", "line", "message"])).collect::<Vec<_>>(),
                })
            }
            other => panic!("not asked: {other:?}"),
        }
    };
    let plan = json!({
        "kind": "rule", "class": "WidgetRules", "describe": { "rule": "that named /^a/ should not exist", "id": "w/none" },
        "id": "w/none", "hooks": [], "elements": 3,
        "predicates": [{ "description": "named /^a/" }],
        "conditions": [{ "description": "not exist", "cardinality": true }],
        "reachedShould": true, "misplaced": [],
    });
    let line = rule_said(&engine, &schema, &dir, plan.clone(), &mut host);
    assert_eq!(
        line,
        json!({ "judged": true, "violations": [{ "host": 0, "to": 2 }], "evidence": { "examined": 2 } })
    );
    let mut select = plan.clone();
    select["select"] = json!(true);
    let line = rule_said(&engine, &schema, &dir, select, &mut host);
    assert_eq!(line, json!({ "judged": true, "elements": [0, 2] }));
    // Nothing selected, and the condition asserts cardinality: declared empty, no finding.
    let mut none = plan.clone();
    none["predicates"] = json!([{ "description": "named /^z/" }]);
    let mut nothing = |_: &Value| json!({ "admitted": [], "undecided": [] });
    let line = rule_said(&engine, &schema, &dir, none, &mut nothing);
    assert_eq!(
        line,
        json!({ "judged": true, "violations": [], "evidence": { "examined": 0, "declaredEmpty": true } })
    );
    let mut throws = |_: &Value| json!({ "threw": "the caller's predicate threw" });
    let line = rule_said(&engine, &schema, &dir, plan, &mut throws);
    assert_eq!(
        line,
        json!({ "judged": false, "threw": "the caller's predicate threw" })
    );

    let (left, right) = (["Order", "Invoice"], ["Order"]);
    let mut corr = |call: &Value| -> Value {
        let side: &[&str] = if call["side"] == "left" {
            &left
        } else {
            &right
        };
        let at = indices(call);
        match call["call"].as_str() {
            Some("key") => json!({ "values": at.iter().map(|i| side[*i]).collect::<Vec<_>>() }),
            Some("identify") => {
                json!({ "values": at.iter().map(|i| json!({ "name": side[*i], "file": "d.mmd", "line": 2 })).collect::<Vec<_>>() })
            }
            other => panic!("not asked: {other:?}"),
        }
    };
    let line = rule_said(
        &engine,
        &schema,
        &dir,
        json!({
            "kind": "correspondence", "class": "CorrespondenceBuilder", "describe": { "rule": "c/x", "id": "c/x" },
            "id": "c/x", "hooks": [],
            "left": { "label": "diagram class", "ids": [0, 1], "sourceEmpty": false },
            "right": { "label": "code class", "ids": [2], "sourceEmpty": false },
            "matchBy": false, "suggest": { "left": false, "right": false },
            "checks": [{ "check": "complete", "direction": "left-to-right", "fn": 0 }],
        }),
        &mut corr,
    );
    // A right-to-left `preserveRelations()` compares no left element (`correspondence.ts`
    // `relations`: `direction !== 'right-to-left'`, bug 0084): the host is asked for no relations
    // (`corr` answers none), and nothing is examined.
    let one_way = rule_said(
        &engine,
        &schema,
        &dir,
        json!({
            "kind": "correspondence", "class": "CorrespondenceBuilder", "describe": { "rule": "c/x", "id": "c/x" },
            "id": "c/x", "hooks": [],
            "left": { "label": "diagram class", "ids": [0, 1], "sourceEmpty": false },
            "right": { "label": "code class", "ids": [2], "sourceEmpty": false },
            "matchBy": false, "suggest": { "left": false, "right": false },
            "checks": [{ "check": "relations", "direction": "right-to-left", "fn": 1 }],
        }),
        &mut corr,
    );
    assert_eq!(one_way["violations"], json!([]), "{one_way}");
    assert_eq!(one_way["evidence"]["examined"], 0, "{one_way}");
    assert_eq!(
        line["evidence"],
        json!({ "examined": 2, "looked": [{
            "rule": "correspondence", "ruleId": "c/x", "examined": 2, "unit": "subjects",
            "sides": [{ "label": "diagram class", "count": 2 }, { "label": "code class", "count": 1 }],
        }] })
    );
    let made = &line["violations"][0]["violation"];
    assert_eq!(
        made["message"],
        "diagram class \"Invoice\" has no matching code class"
    );
    assert_eq!(made["ruleId"], "c/x");
    assert_eq!(
        made["keys"],
        json!([
            "rule",
            "ruleId",
            "element",
            "file",
            "line",
            "message",
            "codeFrame"
        ])
    );
}

/// What a function of a correspondence answered that is of another kind is refused at the seam's own
/// door, whichever host stands behind it (bugs 1076 and 1077): a match that is no boolean, which read
/// as "no match" left a rule of relations alone green and declared empty, and relations that are no
/// list. The line names the reason a host declines by.
#[test]
fn a_kernel_rule_refuses_an_answer_of_another_kind_at_the_seam() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-rule-another-kind");
    let plan = |match_by: bool| {
        json!({
            "kind": "correspondence", "class": "CorrespondenceBuilder", "describe": { "rule": "c/x", "id": "c/x" },
            "id": "c/x", "hooks": [],
            "left": { "label": "L", "ids": [0], "sourceEmpty": false },
            "right": { "label": "R", "ids": [1], "sourceEmpty": false },
            "matchBy": match_by, "suggest": { "left": false, "right": false },
            "checks": [{ "check": "relations", "fn": 0 }],
        })
    };
    let said = |match_by: bool, matched: Value, left: Value| {
        let mut host = |call: &Value| -> Value {
            match call["call"].as_str() {
                Some("match") => json!({ "values": [matched] }),
                Some("key") => json!({ "values": ["a"] }),
                Some("relations") if call["side"] == "left" => json!({ "values": [left] }),
                Some("relations") => json!({ "values": [[]] }),
                Some("identify") => json!({ "values": [{ "name": "a" }] }),
                other => panic!("not asked: {other:?}"),
            }
        };
        rule_said(&engine, &schema, &dir, plan(match_by), &mut host)
    };
    let found = said(true, json!(true), json!(["x"]));
    assert_eq!(
        found["violations"].as_array().map(Vec::len),
        Some(1),
        "{found}"
    );
    for matched in [json!("yes"), json!(1), Value::Null] {
        let line = said(true, matched, json!(["x"]));
        assert_eq!(line["judged"], false, "{line}");
        assert!(
            line["reason"]
                .as_str()
                .unwrap()
                .starts_with("value-not-data: a match that is neither true nor false: "),
            "{line}"
        );
    }
    for left in [json!("x"), Value::Null, json!(5), json!(false)] {
        let line = said(false, json!(true), left);
        assert!(
            line["judged"] == false
                && line["reason"]
                    .as_str()
                    .unwrap()
                    .starts_with("value-not-data: relations that are not a list: "),
            "{line}"
        );
    }
    // An honest empty answer is an element related to nothing: judged, and nothing found.
    let none = said(false, json!(true), json!([]));
    assert_eq!(
        (&none["violations"], &none["evidence"]["examined"]),
        (&json!([]), &json!(1)),
        "{none}"
    );
}

/// Judges the kernel's `rule` asked with its context (`"context": true`, plan 1075), `host` answering
/// its calls: the request, each host call and the line (`eess-context-said`) held to the schema.
fn context_said(
    engine: &Engine,
    schema: &Schema,
    dir: &Path,
    body: Value,
    host: &mut dyn FnMut(&Value) -> Value,
) -> Value {
    let r = request("eess", "rule", Some(dir), body);
    schema
        .check("request", &r)
        .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
    let text = engine.judge_with(&r.to_string(), &mut |call: String| {
        let call: Value = serde_json::from_str(&call).unwrap();
        schema
            .check("eess-kernel-host-call", &call)
            .unwrap_or_else(|e| panic!("a host call outside the schema: {e}\n{call}"));
        Ok(host(&call).to_string())
    });
    let answer: Value = serde_json::from_str(&text).unwrap();
    schema.check("answer", &answer).unwrap();
    let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    schema
        .check("eess-context-said", &line)
        .unwrap_or_else(|e| panic!("a line outside the schema: {e}\n{line}"));
    line
}

/// A correspondence of a host that keeps a rule as its steps (plan 1075): asked with its context,
/// the kernel reads the steps and answers the receipt and the rule as its `terminal` takes them,
/// which is every dialect's answer. Handed on unread, the terminal fails by the finding under the
/// rule's id and reason, and passes where the rule's `excluding()` waives it: no exclusion is lost
/// between the two. A finding of the kernel's own names the step as the request's host spells it.
#[test]
fn a_kernel_rule_asked_with_its_context_answers_the_rule_its_steps_say() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-rule-context");
    let (left, right) = (["Order", "Invoice"], ["Order"]);
    let mut corr = |call: &Value| -> Value {
        let side: &[&str] = if call["side"] == "left" {
            &left
        } else {
            &right
        };
        let at = indices(call);
        match call["call"].as_str() {
            Some("key") => json!({ "values": at.iter().map(|i| side[*i]).collect::<Vec<_>>() }),
            Some("identify") => {
                json!({ "values": at.iter().map(|i| json!({ "name": side[*i], "file": "d.mmd", "line": 2 })).collect::<Vec<_>>() })
            }
            other => panic!("not asked: {other:?}"),
        }
    };
    let python =
        json!({ "language": "python", "spelling": { "expectNonEmpty": "expect_non_empty" } });
    let asked = |ids: (Value, Value), steps: Value| {
        json!({
            "context": true, "host": python,
            "plan": {
                "kind": "correspondence", "class": "CorrespondenceBuilder", "hooks": [],
                "left": { "label": "diagram class", "ids": ids.0, "sourceEmpty": false },
                "right": { "label": "code class", "ids": ids.1, "sourceEmpty": false },
                "matchBy": false, "suggest": { "left": false, "right": false },
                "steps": steps,
            },
        })
    };
    let step = |name: &str, args: Value| json!({ "name": name, "args": args });
    let written = |excluded: Value| {
        json!([
            step("should", json!([])),
            step("beComplete", json!([{ "direction": "left-to-right" }])),
            step("because", json!(["an earlier reason"])),
            step(
                "rule",
                json!([{ "id": "c/x", "because": "they are one model", "suggestion": "add the class", "docs": "https://d" }])
            ),
            step("excluding", excluded),
            step("expectAllExcluded", json!([])),
        ])
    };
    let silent = json!({ "chain": [{ "name": "silent", "from": "@nielspeter/eess", "args": [{ "regex": "^old", "flags": "i" }, "only one of the models has it"] }] });
    let line = context_said(
        &engine,
        &schema,
        &dir,
        asked(
            (json!([0, 1]), json!([2])),
            written(json!(["Legacy", silent])),
        ),
        &mut corr,
    );
    assert_eq!(
        line["rule"],
        json!({
            "id": "c/x", "reason": "they are one model", "suggestion": "add the class", "docs": "https://d",
            "describe": "c/x",
            "exclusions": [{ "text": "Legacy" }, { "regex": "^old", "flags": "i" }],
            "silent": [1], "expectAllExcluded": true,
        }),
        "{line}"
    );
    assert_eq!(
        line["receipt"]["evidence"],
        json!({ "examined": 2, "looked": [{
            "rule": "correspondence", "ruleId": "c/x", "examined": 2, "unit": "subjects",
            "sides": [{ "label": "diagram class", "count": 2 }, { "label": "code class", "count": 1 }],
        }] }),
        "{line}"
    );
    let found = line["receipt"]["violations"].as_array().unwrap();
    assert_eq!(found.len(), 1, "{line}");
    assert_eq!(
        found[0]["message"],
        "diagram class \"Invoice\" has no matching code class"
    );
    // Handed on as it came.
    let ended = |line: &Value| {
        ask(
            &engine,
            &schema,
            &dir,
            "terminal",
            json!({ "terminal": "check", "env": {}, "receipt": line["receipt"], "rule": line["rule"], "host": python }),
        )
    };
    let failed = ended(&line);
    assert_eq!(failed["threw"]["violations"][0]["at"], 0, "{failed}");
    assert!(
        failed["writes"].to_string().contains("they are one model"),
        "{failed}"
    );
    let waived = context_said(
        &engine,
        &schema,
        &dir,
        asked((json!([0, 1]), json!([2])), written(json!(["Invoice"]))),
        &mut corr,
    );
    assert_eq!(waived["rule"]["exclusions"], json!([{ "text": "Invoice" }]));
    let passed = ended(&waived);
    assert_eq!(
        (&passed["threw"], &passed["result"]["violations"]),
        (&Value::Null, &json!([])),
        "{passed}"
    );
    // Two sides that hold nothing, and a rule that declared they would not: the kernel's own
    // finding, which names the declaration as the host writes it, under the name of a rule with
    // no id.
    let empty = context_said(
        &engine,
        &schema,
        &dir,
        asked(
            (json!([]), json!([])),
            json!([
                step("beComplete", json!([])),
                step("expectNonEmpty", json!([]))
            ]),
        ),
        &mut corr,
    );
    assert_eq!(empty["rule"]["describe"], "unnamed", "{empty}");
    // The schema says the two go together: steps asked without their context, the context of a plan
    // of facts, and a plan of steps that describes itself as well are no request of it.
    let mut alone = asked((json!([]), json!([])), json!([]));
    alone.as_object_mut().unwrap().remove("context");
    let mut of_facts = asked((json!([]), json!([])), json!([]));
    of_facts["plan"].as_object_mut().unwrap().remove("steps");
    of_facts["plan"]["describe"] = json!({ "rule": "c/x" });
    let mut twice = asked((json!([]), json!([])), json!([]));
    twice["plan"]["describe"] = json!({ "rule": "c/x" });
    for (body, why) in [
        (alone, "asked without its context"),
        (of_facts, "holds no `steps`"),
        (twice, "says `describe` beside the `steps`"),
    ] {
        let r = request("eess", "rule", Some(&dir), body);
        assert!(schema.check("request", &r).is_err(), "in the schema: {r}");
        let answer: Value = serde_json::from_str(&engine.judge(&r.to_string())).unwrap();
        let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
        assert_eq!(line["judged"], false, "{line}");
        assert!(line["reason"].as_str().unwrap().contains(why), "{line}");
    }
    let said = empty["receipt"]["violations"][0]["message"]
        .as_str()
        .unwrap();
    assert!(said.contains("declared .expect_non_empty()"), "{said}");
}

/// `applyFixes` (finding 4631): a relative file read from `cwd`, the edits applied end to start and
/// written, identical fixes one edit, and a file that cannot be read answered as Node's error.
#[test]
fn apply_fixes_writes_the_edits_and_answers_a_failed_read_as_nodes_error() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-apply-fixes");
    std::fs::write(dir.join("a.md"), "see [x](old.md) and [y](old.md)\n").unwrap();
    let fix = |start: u64, describe: &str| json!({ "file": "a.md", "start": start, "end": start + 6, "replacement": "new.md", "describe": describe });
    let ask = |fixes: Value, write: bool| -> Value {
        let r = request(
            "eess",
            "apply-fixes",
            Some(&dir),
            json!({ "fixes": fixes, "write": write }),
        );
        schema
            .check("request", &r)
            .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
        let answer: Value = serde_json::from_str(&engine.judge(&r.to_string())).unwrap();
        schema.check("answer", &answer).unwrap();
        let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
        schema
            .check("eess-apply-fixes-said", &line)
            .unwrap_or_else(|e| panic!("a line outside the schema: {e}\n{line}"));
        line
    };
    let fixes = json!([fix(8, "first"), fix(24, "second"), fix(8, "first again")]);
    assert_eq!(
        ask(fixes.clone(), false),
        json!({ "applied": 2, "skipped": 0, "files": ["a.md"], "descriptions": ["first", "second"] })
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("a.md")).unwrap(),
        "see [x](old.md) and [y](old.md)\n",
        "a dry run writes nothing"
    );
    ask(fixes, true);
    assert_eq!(
        std::fs::read_to_string(dir.join("a.md")).unwrap(),
        "see [x](new.md) and [y](new.md)\n"
    );
    let gone =
        json!([{ "file": "gone.md", "start": 0, "end": 1, "replacement": "x", "describe": "d" }]);
    assert_eq!(
        ask(gone, false),
        json!({ "error": "ENOENT: no such file or directory, open 'gone.md'", "code": "ENOENT", "syscall": "open", "errno": -2, "path": "gone.md" })
    );
}

/// `{"op":"call"}` (finding 5201): the kernel's own functions a host exports under eess's name, each
/// answered by the kernel library, a mask the caller wrote called back on the host, and anything
/// else refused by name. What each answers is pinned against eess's recorded calls by
/// `eess-kernel-native`'s `kernel_cases`; this pins the operation.
#[test]
fn the_kernels_exported_functions_are_called_and_a_callers_mask_is_called_back() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-call");
    let said = |function: &str, args: Value, host: Option<&mut eess_seam::HostFn<'_>>| -> Value {
        let r = request(
            "eess",
            "call",
            Some(&dir),
            json!({ "function": function, "args": args }),
        );
        schema
            .check("request", &r)
            .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
        let text = match host {
            Some(host) => engine.judge_with(&r.to_string(), host),
            None => engine.judge(&r.to_string()),
        };
        let answer: Value = serde_json::from_str(&text).unwrap();
        schema.check("answer", &answer).unwrap();
        answer
    };
    let value = |function: &str, args: Value| -> Value {
        let answer = said(function, args, None);
        let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
        schema
            .check("eess-call-said", &line)
            .unwrap_or_else(|e| panic!("a line outside the schema: {e}\n{line}"));
        line["value"].clone()
    };
    let v = json!({ "rule": "a rule", "ruleId": "my/rule", "element": "x", "file": dir.join("a.ts"), "line": 2, "message": "is wrong" });
    assert_eq!(
        value(
            "formatViolations",
            json!([[v], "because", { "codeFrames": false }])
        ),
        json!(
            "Architecture Violation [1 of 1]\n\n  Rule: my/rule — a rule\n\n  is wrong\n  a.ts:2 — x\n  Why: because"
        )
    );
    assert_eq!(
        value("formatViolationsPlain", json!([[v]])),
        json!(format!(
            "Architecture violation (1 found)\n\n  [1/1] [my/rule] x: is wrong ({}:2)",
            dir.join("a.ts").display()
        ))
    );
    assert_eq!(
        value("formatViolationsGitHub", json!([[v], "warning"])),
        json!("::warning file=a.ts,line=2,title=Architecture Violation%3A my/rule::is wrong")
    );
    let json_report: Value = serde_json::from_str(
        value(
            "formatViolationsJson",
            json!([{ "violations": [v], "evidence": { "examined": 7 } }]),
        )
        .as_str()
        .unwrap(),
    )
    .unwrap();
    assert_eq!(json_report["summary"]["examined"], 7);
    assert_eq!(json_report["violations"][0]["ruleId"], "my/rule");
    assert_eq!(
        value(
            "generateCodeFrame",
            json!(["a\nb\nc", 2, { "contextLines": 0 }])
        ),
        json!("  > 2 | b")
    );
    assert_eq!(value("generateCodeFrame", json!(["a\nb", 9])), json!(""));
    let source = "// eess-exclude my/rule: it is fine\nconst x = 1\n";
    let parsed = value("parseExclusionComments", json!([source, "a.ts"]));
    assert_eq!(parsed["exclusions"][0]["ruleId"], "my/rule");
    assert_eq!(parsed["exclusions"][0]["line"], 1);
    assert_eq!(
        value(
            "isExcludedByComment",
            json!([{ "rule": "r", "ruleId": "my/rule", "element": "x", "file": "a.ts", "line": 2, "message": "m" }, parsed["exclusions"]])
        ),
        json!(true)
    );

    // A mask the caller wrote is called back: here it blanks the comment, so nothing is excluded.
    let mut asked = Vec::new();
    let mut host = |call: String| -> Result<String, String> {
        let call: Value = serde_json::from_str(&call).unwrap();
        asked.push(call["call"].clone());
        Ok(json!({ "value": call["text"].as_str().unwrap().replace("eess-exclude", "eess-xxxxxxx") }).to_string())
    };
    let answer = said(
        "parseExclusionComments",
        json!([source, "a.ts", { "mask": true }]),
        Some(&mut host),
    );
    let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(line["value"]["exclusions"], json!([]));
    assert_eq!(asked, vec![json!("mask")]);
    // Without a host the caller's mask cannot run: refused, never parsed without it.
    let refused = said(
        "parseExclusionComments",
        json!([source, "a.ts", { "mask": true }]),
        None,
    );
    assert!(refused.get("declined").is_some(), "{refused}");
    let refused = said("formatViolations", json!(["not a list"]), None);
    assert!(refused.get("declined").is_some(), "{refused}");
}

/// Asks the kernel's `call` of `function` in `dir`, every request and line the schema's: the line.
fn called(engine: &Engine, schema: &Schema, dir: &Path, function: &str, args: Value) -> Value {
    let r = request(
        "eess",
        "call",
        Some(dir),
        json!({ "function": function, "args": args }),
    );
    schema
        .check("request", &r)
        .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
    let answer: Value = serde_json::from_str(&engine.judge(&r.to_string())).unwrap();
    schema.check("answer", &answer).unwrap();
    assert_eq!(answer["exit"], 0, "{function}: {answer}");
    let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    schema
        .check("eess-call-said", &line)
        .unwrap_or_else(|e| panic!("a line outside the schema: {e}\n{line}"));
    line
}

/// The review of #446, its B1: a finding that is listed is named by its own place, whatever is told again before it. The place
/// was looked for by rule, subject and file alone, so the one named was another, and what was listed was a finding told twice.
#[test]
fn each_configuration_finding_listed_is_named_by_its_own_place() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-listed-once");
    let a = json!({ "rule": "r", "ruleId": "x/dead", "element": "glob", "file": "rules.ts", "line": 3, "message": "dead",
        "suggestion": "Install it.", "bypassFilters": true });
    let other = |key: &str, value: Value| {
        let mut b = a.clone();
        b[key] = value;
        b
    };
    let note = "Reported 2 times in this run under this rule id and subject; listed once.";
    let twice = |at: usize, v: &Value| {
        let told = |key: &str| format!("{} {note}", v[key].as_str().unwrap());
        json!({ "at": at, "message": told("message"), "suggestion": told("suggestion") })
    };
    for b in [
        other("line", json!(4)),
        other("message", json!("dead too")),
        other("suggestion", json!("Correct the name.")),
    ] {
        for (given, listed) in [
            (json!([a, a, b]), json!([twice(0, &a), { "at": 2 }])),
            (json!([a, a, b, b]), json!([twice(0, &a), twice(2, &b)])),
            (json!([a, b, a]), json!([twice(0, &a), { "at": 1 }])),
            (json!([a, b, b]), json!([{ "at": 0 }, twice(1, &b)])),
        ] {
            let args = json!([given]);
            let said = called(&engine, &schema, &dir, "dedupeConfigFindings", args);
            assert_eq!(said["value"], listed, "of {given}");
        }
    }
}

/// Finding 5209: the kernel's functions that read or judge, each answered by the kernel library
/// over the seam, a list of the caller's own violations answered by their places.
#[test]
fn the_kernels_reading_and_judging_functions_are_called() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-reading-calls");
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    std::fs::write(dir.join("package.json"), r#"{ "name": "the-repo" }"#).unwrap();
    let value = |function: &str, args: Value| {
        called(&engine, &schema, &dir, function, args)["value"].clone()
    };
    let root = dir.to_str().unwrap().to_string();
    let a = finding(&dir.join("a.ts"), 1, "A");
    let b = finding(&dir.join("b.ts"), 2, "B");

    // The baseline: written, read back, and asked; a configuration finding is refused by its place.
    let config = json!({ "rule": "r", "element": "E", "file": "", "line": 0, "message": "dead", "bypassFilters": true });
    let path = dir.join("base.json");
    let written = called(
        &engine,
        &schema,
        &dir,
        "generateBaseline",
        json!([[a, config], path]),
    );
    assert_eq!(written["value"]["refused"], json!([1]));
    assert!(
        written["value"]["reason"]
            .as_str()
            .unwrap()
            .contains("1 configuration finding(s) not baselined")
    );
    assert!(
        writes(&written)[0]
            .1
            .starts_with("not baselined, (no file) [r]: dead")
    );
    let held = value("withBaseline", json!([path]));
    assert_eq!(held["known"].as_array().unwrap().len(), 1);
    assert_eq!(held["root"], json!(root));
    assert_eq!(value("Baseline.isKnown", json!([held, a])), json!(true));
    assert_eq!(value("Baseline.isKnown", json!([held, b])), json!(false));
    assert_eq!(
        value("Baseline.filterNew", json!([held, [a, b, a]])),
        json!([1])
    );
    std::fs::write(dir.join("not-one.json"), "{}").unwrap();
    let invalid = called(
        &engine,
        &schema,
        &dir,
        "withBaseline",
        json!(["not-one.json"]),
    );
    assert_eq!(invalid["value"]["known"], json!([]));
    assert!(
        writes(&invalid)[0]
            .1
            .contains("Invalid baseline file format")
    );
    std::fs::write(dir.join("not-json.json"), "{").unwrap();
    assert_eq!(
        value("withBaseline", json!(["not-json.json"]))["error"]["name"],
        "SyntaxError"
    );
    // A message quoting half of an emoji comes whole as its UTF-16 code units (finding 5341).
    std::fs::write(dir.join("emoji.json"), "\u{1F600}").unwrap();
    let emoji = &value("withBaseline", json!(["emoji.json"]))["error"];
    assert_eq!(emoji["units"][18], json!(0xd83d));
    assert_eq!(emoji["units"][19], json!(u16::from(b'\'')));
    // A path that exists and cannot be read: Node's `fs` error, its own fields (finding 5340).
    std::fs::create_dir_all(dir.join("folder.json")).unwrap();
    assert_eq!(
        value("withBaseline", json!(["folder.json"]))["error"],
        json!({ "name": "Error", "message": "EISDIR: illegal operation on a directory, read", "errno": -21, "code": "EISDIR", "syscall": "read" })
    );

    // The diff filter: git cannot say in a folder that is no repository's, so it keeps everything.
    let filter = json!({ "changed": [dir.join("b.ts")], "baseBranch": "main" });
    assert_eq!(
        value(
            "DiffFilter.filterToChanged",
            json!([filter, [a, b, config]])
        ),
        json!([1, 2])
    );
    let unknown = json!({ "changed": null, "baseBranch": "main" });
    assert_eq!(
        value("DiffFilter.filterToChanged", json!([unknown, [a]])),
        Value::Null
    );
    let no_git = called(
        &engine,
        &schema,
        &dir,
        "diffAware",
        json!(["no-such-branch"]),
    );
    assert_eq!(
        no_git["value"],
        json!({ "changed": null, "baseBranch": "no-such-branch" })
    );
    assert!(
        writes(&no_git)[0]
            .1
            .starts_with("[eess] Could not run git diff against 'no-such-branch'")
    );

    // The identity root and the portable forms.
    assert_eq!(
        value("discoverIdentityRoot", json!([dir.join("src")])),
        json!(root)
    );
    assert_eq!(
        value("toPortablePath", json!([dir.join("src/x.ts"), root])),
        json!("src/x.ts")
    );
    assert_eq!(
        value(
            "normalizeIdentityText",
            json!([format!("at {root}/x"), root])
        ),
        json!("at <root>x")
    );
    assert_eq!(
        value("discoverNamedRepository", json!([dir.join("src")])),
        json!({ "root": root, "name": "the-repo" })
    );
    assert_eq!(
        value(
            "portableTokens",
            json!([format!("{root}/a.ts::{root}/b.ts::x"), { "root": root, "name": "the-repo" }])
        ),
        json!("<root:the-repo>/a.ts::<root:the-repo>/b.ts::x")
    );

    // The violation helpers.
    assert_eq!(
        value("severityFor", json!([config, "warn"])),
        json!("error")
    );
    assert_eq!(value("severityFor", json!([a, "warn"])), json!("warn"));
    assert_eq!(value("subjectOf", json!([a])), json!("A::is wrong"));
    assert_eq!(
        value(
            "portableSubjectOf",
            json!([{ "rule": "r", "element": "e", "file": "f", "line": 1, "message": "m", "identity": format!("{root}/a.ts") }, root])
        ),
        json!("<root>a.ts")
    );
    assert_eq!(
        value(
            "isEmitterFinding",
            json!([{ "rule": "emitter/no-receipt" }])
        ),
        json!(true)
    );
    assert_eq!(
        value(
            "isEmitterFinding",
            json!([{ "ruleId": "my/rule", "rule": "emitter/no-receipt" }])
        ),
        json!(false)
    );
    let twice = json!({ "rule": "r", "ruleId": "x/dead", "element": "glob", "file": "", "line": 0, "message": "dead", "bypassFilters": true });
    let deduped = value("dedupeConfigFindings", json!([[twice, a, twice]]));
    assert_eq!(deduped[0]["at"], 0);
    assert!(
        deduped[0]["message"]
            .as_str()
            .unwrap()
            .ends_with("Reported 2 times in this run under this rule id and subject; listed once.")
    );
    assert_eq!(deduped[1], json!({ "at": 1 }));
    assert_eq!(deduped.as_array().unwrap().len(), 2);

    // The glob-text faults, a path universe's views, the assertion advice.
    assert_eq!(
        value("globTextFault", json!(["src/**", "file-path"])),
        json!("unanchored")
    );
    assert_eq!(
        value(
            "globTextFault",
            json!(["/src/**", "file-path", "repo-relative"])
        ),
        json!("anchored")
    );
    assert_eq!(
        value("repoRelativeCorrection", json!(["/src/**", "anchored"])),
        json!("src/**")
    );
    assert_eq!(
        value("viewsFor", json!([{}, "parent-dir", true])),
        json!([
            "parentDirs",
            "tsconfigRelativeParentDirs",
            "repoRelativeParentDirs"
        ])
    );
    assert_eq!(value("viewsFor", json!([{}, "literal", true])), json!([]));
    assert!(
        value(
            "assertionAdviceFor",
            json!([{ "reachedShould": false, "misplaced": [], "conditionCount": 0 }])
        )
        .as_str()
        .unwrap()
        .starts_with("This rule never reached .should()")
    );

    // Subjects a predicate could not judge: one finding per cause, and a door's refusal.
    let cause = json!({ "file": "/a.md", "line": 3, "element": "a.md", "message": "status cannot be read" });
    let made = value(
        "undecidedViolations",
        json!([[cause, cause], { "rule": "docs", "ruleId": "d/s" }, []]),
    );
    assert_eq!(made.as_array().unwrap().len(), 1);
    assert_eq!(made[0]["ruleId"], "d/s");
    assert_eq!(made[0]["bypassFilters"], true);
    assert_eq!(
        made[0]["keys"],
        json!([
            "rule",
            "ruleId",
            "element",
            "file",
            "line",
            "message",
            "suggestion",
            "bypassFilters"
        ])
    );
    let refused = value("refuseUndecided", json!([[cause, cause], "select()"]));
    assert_eq!(refused["subject"], "select()");
    assert!(refused["message"].as_str().unwrap().contains(
        "a.md: status cannot be read (and 1 more). Fix the cause, or use the rule's check()"
    ));
    assert_eq!(
        value("refuseUndecided", json!([[], "select()"])),
        Value::Null
    );
}

/// Finding 5252: a check option `diff` or `baseline` the caller wrote (`{"caller": true}`) is
/// called back with the findings left, as refs into the receipt; what it keeps is what the terminal
/// goes on with, and the diff notice counts what it removed. With no host, or a filter that threw,
/// the terminal is refused.
#[test]
fn check_options_the_caller_wrote_are_called_back() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-caller-filters");
    let a = finding(&dir.join("a.ts"), 1, "A");
    let b = finding(&dir.join("b.ts"), 2, "B");
    let terminal = |terminal: &str, options: Value| -> Value {
        let mut body = json!({
            "terminal": terminal,
            "receipt": { "violations": [a, b], "evidence": { "examined": 2 } },
            "rule": {},
        });
        for (k, v) in options.as_object().unwrap() {
            body[k] = v.clone();
        }
        request("eess", "terminal", Some(&dir), body)
    };
    let mut asked = Vec::new();
    let r = terminal(
        "warn",
        json!({ "baseline": { "caller": true }, "diff": { "caller": true } }),
    );
    schema
        .check("request", &r)
        .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
    let text = engine.judge_with(&r.to_string(), &mut |call: String| {
        let call: Value = serde_json::from_str(&call).unwrap();
        schema
            .check("eess-kernel-filter-call", &call)
            .unwrap_or_else(|e| panic!("a host call outside the schema: {e}\n{call}"));
        asked.push((
            call["call"].clone(),
            call["violations"].clone(),
            call["receipt"].clone(),
        ));
        // The baseline keeps both (the very list); the diff keeps the second only.
        Ok(match call["call"].as_str().unwrap() {
            "filterNew" => json!({ "kept": [0, 1], "same": true }),
            _ => json!({ "kept": [1], "same": false }),
        }
        .to_string())
    });
    let answer: Value = serde_json::from_str(&text).unwrap();
    let line: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    schema.check("eess-kernel-said", &line).unwrap();
    assert_eq!(
        asked,
        vec![
            (
                json!("filterNew"),
                json!([{ "at": 0, "to": 2 }]),
                json!(true)
            ),
            (
                json!("filterToChanged"),
                json!([{ "at": 0, "to": 2 }]),
                json!(true)
            ),
        ]
    );
    let written: Vec<String> = writes(&line).into_iter().map(|(_, t)| t).collect();
    assert!(
        written[0].starts_with("[eess] Diff-aware mode is active"),
        "{written:?}"
    );
    assert!(written[1].contains("b.ts:2 — B"), "{written:?}");
    assert!(!written.iter().any(|w| w.contains("a.ts:1")), "{written:?}");

    // No host to call a filter the caller wrote on: refused, never judged without it.
    let r = terminal("check", json!({ "diff": { "caller": true } }));
    let refused: Value = serde_json::from_str(&engine.judge(&r.to_string())).unwrap();
    assert!(refused.get("declined").is_some(), "{refused}");
    // A filter that threw: refused (the host throws the caller's own error).
    let text = engine.judge_with(&r.to_string(), &mut |_| {
        Ok(json!({ "threw": "mine" }).to_string())
    });
    let refused: Value = serde_json::from_str(&text).unwrap();
    assert!(
        refused["detail"].as_str().unwrap().contains("mine"),
        "{refused}"
    );
}

/// ADR-025 amendment 3: the predicates a caller wrote, handed as the program its `and()`, `or()` and
/// `not()` made, are compiled by the kernel for a door, and the list runs element by element, each of
/// the caller's functions called where stock's JavaScript calls it; a throw ends the door. What each
/// answers is pinned against stock eess's recorded calls by `eess-kernel-native`'s `kernel_cases`;
/// this pins what the seam hands a host: the list, run over a host's values, and its JavaScript.
#[test]
fn the_callers_predicates_are_compiled_and_run_with_their_functions_called_where_stock_calls_them()
{
    use eess_seam::predicates::{Host, Ran, Stop, VERSION, compile, javascript, run};
    /// p (leaf 0): element 2 undecided (one cause), `test` true on 0 and 3; q (leaf 1, no
    /// `undecided`): `test` true on 3, or the element that throws. Values: booleans, or lists of
    /// causes; the calls logged.
    struct Calls {
        calls: Vec<(char, usize, usize)>,
        throws: Option<usize>,
        memo: Option<(usize, Vec<u8>)>,
    }
    impl Host for Calls {
        type Value = Vec<u8>;
        type Error = String;
        fn length(&mut self) -> Result<usize, String> {
            Ok(4)
        }
        fn present(&mut self, _: usize) -> Result<bool, String> {
            Ok(true)
        }
        fn undecided(&mut self, leaf: usize, e: usize) -> Result<Vec<u8>, String> {
            if leaf == 1 {
                return Ok(vec![]);
            }
            self.calls.push(('u', leaf, e));
            Ok(if e == 2 { vec![2, 9] } else { vec![] })
        }
        fn test(&mut self, leaf: usize, e: usize) -> Result<Vec<u8>, String> {
            self.calls.push(('t', leaf, e));
            if self.throws == Some(e) {
                return Err(format!("threw on {e}"));
            }
            Ok(vec![u8::from(e == 3 || (leaf == 0 && e == 0))])
        }
        fn undecided_member(&mut self, leaf: usize) -> Result<Vec<u8>, String> {
            Ok(vec![u8::from(leaf == 0)])
        }
        fn list(&mut self) -> Result<Vec<u8>, String> {
            Ok(vec![2])
        }
        fn boolean(&mut self, b: bool) -> Result<Vec<u8>, String> {
            Ok(vec![u8::from(b)])
        }
        fn truthy(&mut self, v: &Vec<u8>) -> Result<bool, String> {
            Ok(*v != [0])
        }
        fn is_boolean(&mut self, v: &Vec<u8>, b: bool) -> Result<bool, String> {
            Ok(*v == [u8::from(b)])
        }
        fn has_items(&mut self, v: &Vec<u8>) -> Result<bool, String> {
            Ok(v.len() > 1)
        }
        fn spread(&mut self, into: &mut Vec<u8>, from: &Vec<u8>) -> Result<(), String> {
            into.extend(from.iter().skip(1));
            Ok(())
        }
        fn remembered(&mut self, _: usize, e: usize) -> Result<Option<Vec<u8>>, String> {
            Ok(self.memo.clone().filter(|(at, _)| *at == e).map(|(_, v)| v))
        }
        fn remember(&mut self, _: usize, e: usize, v: &Vec<u8>) -> Result<(), String> {
            self.memo = Some((e, v.clone()));
            Ok(())
        }
        fn refuse(&mut self, v: &Vec<u8>) -> Result<(), String> {
            Err(format!("refused {v:?}"))
        }
    }
    // and(p, not(q)): p three-valued, q two-valued; one memo slot.
    let program = [1, 3, 0, 0, 2, 0, 0, 3, 2, 0, 1, 0];
    let list = compile(&program, 0).unwrap();
    assert_eq!(list[0], VERSION);
    let mut host = Calls {
        calls: Vec::new(),
        throws: None,
        memo: None,
    };
    // Admitted [0], the cause of element 2; the memo holds element 3's `false`.
    assert_eq!(
        run(&list, &mut host),
        Ok(Ran::Partition {
            admitted: vec![0],
            undecided: vec![2, 9]
        })
    );
    let order: Vec<String> = host
        .calls
        .iter()
        .map(|(k, l, e)| format!("{k}{l}{e}"))
        .collect();
    assert_eq!(order.join(" "), "u00 t00 t10 u01 t01 u02 t12 u03 t03 t13");
    assert_eq!(host.memo, Some((3, vec![0])));
    // A throw ends the door: nothing is asked after it, and the memo is what it was then.
    let mut host = Calls {
        calls: Vec::new(),
        throws: Some(0),
        memo: None,
    };
    assert_eq!(run(&list, &mut host), Err(Stop::Host("threw on 0".into())));
    assert_eq!(host.calls.len(), 2);
    assert_eq!(host.memo, None);
    // The JavaScript of the same list; what is not a program or a door is an error, never a panic.
    let js = javascript(&program, 0, false).unwrap();
    assert!(js.contains("predicate.undecided?.(e)??[]"), "{js}");
    assert!(compile(&program, 9).is_err());
    assert!(compile(&[1, 9], 0).is_err());
    assert!(javascript(&program[..5], 3, false).is_err());
}

/// Finding 5291: a pairing of two selections is matched by the kernel, the keys or the matches
/// called back. What each answers is pinned against stock eess's recorded calls by
/// `eess-kernel-native`'s `kernel_cases`; this pins the operation.
#[test]
fn the_callers_pairings_are_judged_with_their_functions_called_back() {
    let (schema, engine) = (schema(), Engine::new());
    let dir = scratch("kernel-predicates");
    let line = |function: &str, args: Value, host: &mut dyn FnMut(&Value) -> Value| -> Value {
        let r = request(
            "eess",
            "call",
            Some(&dir),
            json!({ "function": function, "args": args }),
        );
        schema
            .check("request", &r)
            .unwrap_or_else(|e| panic!("a request outside the schema: {e}\n{r}"));
        let text = engine.judge_with(&r.to_string(), &mut |call: String| {
            Ok(host(&serde_json::from_str(&call).unwrap()).to_string())
        });
        let answer: Value = serde_json::from_str(&text).unwrap();
        schema.check("answer", &answer).unwrap();
        match answer["stdout"].as_str() {
            Some(out) => serde_json::from_str(out).unwrap(),
            None => answer,
        }
    };
    // matchSelections: by key (right first, as eess indexes them), by a predicate, or refused.
    let mut sides = Vec::new();
    let said = line(
        "matchSelections",
        json!([{ "matchBy": false, "leftKey": true, "rightKey": true }, [0, 1, 2], [0, 1]]),
        &mut |call: &Value| {
            sides.push(call["side"].clone());
            match call["side"].as_str() {
                Some("right") => json!({ "values": [1, 1] }),
                _ => json!({ "values": [1, 2, 1] }),
            }
        },
    );
    assert_eq!(sides, vec![json!("right"), json!("left")]);
    assert_eq!(
        said["value"],
        json!({ "pairs": [[0, 0], [0, 1], [2, 0], [2, 1]], "leftUnmatched": [1], "rightUnmatched": [], "leftAmbiguous": [0, 2] }),
        "{said}"
    );
    let said = line(
        "matchSelections",
        json!([{ "matchBy": true, "leftKey": false, "rightKey": false }, [0, 0], [0, 1]]),
        &mut |call: &Value| {
            assert_eq!(call["call"], "matrix");
            json!({ "values": [true, false, false, false] })
        },
    );
    assert_eq!(
        said["value"],
        json!({ "pairs": [[0, 0]], "leftUnmatched": [], "rightUnmatched": [1], "leftAmbiguous": [] }),
        "{said}"
    );
    let said = line(
        "matchSelections",
        json!([{ "matchBy": false, "leftKey": true, "rightKey": false }, [], []]),
        &mut |_| panic!("nothing is called back for options that choose no strategy"),
    );
    assert_eq!(said["value"]["threw"]["name"], "TypeError", "{said}");
    // The two sentences the host keeps as its own text, answered for the test that pins them.
    for (name, text) in [
        ("UNSUPPRESSABLE", eess_kernel::violation::UNSUPPRESSABLE),
        ("DECLARE_INSTEAD", eess_kernel::violation::DECLARE_INSTEAD),
    ] {
        let said = line(name, json!([]), &mut |_| panic!("nothing to call back"));
        assert_eq!(said["value"], text, "{said}");
    }
}

/// A terminal of many findings (finding 6184), its receipt read straight into one where its request
/// names the kernel's terminal near its start, is answered as when every member is read as a
/// `Value` first (the same request with `op` written last): `violations`, `check` and `warn`, over
/// waivers, exclusions, a stale pattern, stamped metadata and both severities.
#[test]
fn a_terminal_of_many_findings_is_answered_as_when_read_whole() {
    let (dir, file, plain) = fixture("kernel-many");
    let found: Vec<Value> = (0..1500)
        .map(|i| {
            let mut f = finding(
                if i % 3 == 0 { &plain } else { &file },
                i % 5,
                &format!("E{i}"),
            );
            if i % 7 == 0 {
                f["ruleId"] = json!("their/rule");
            }
            if i % 11 == 0 {
                f["severity"] = json!("warn");
            }
            f
        })
        .collect();
    let rule = json!({ "id": "my/rule", "reason": "it matters", "docs": "https://d",
        "exclusions": [{ "text": "E10" }, { "regex": "^E2\\d$", "flags": "" }, { "regex": "^Z", "flags": "" }],
        "silent": [] });
    for terminal in ["violations", "check", "warn"] {
        let body = json!({ "terminal": terminal, "receipt": { "violations": found,
            "evidence": { "examined": 1500 } }, "rule": rule });
        let straight = request("eess", "terminal", Some(&dir), body);
        let mut whole = straight.clone();
        let fields = whole.as_object_mut().unwrap();
        let op = fields.shift_remove("op").unwrap();
        fields.insert("op".into(), op);
        let text = straight.to_string();
        assert!(
            text.len() > 64 * 1024 && text[..200].contains(r#""op":"terminal""#),
            "a request the terminal reads straight"
        );
        let (one, two) = (Engine::new(), Engine::new());
        let answer = one.judge(&text);
        assert_eq!(answer, two.judge(&whole.to_string()), "{terminal}");
        // The same findings handed as columns (finding 6184), read from a large request and a
        // small one alike, are answered alike.
        let mut columned = straight.clone();
        columned["receipt"] =
            json!({ "columns": columns_of(&found), "evidence": { "examined": 1500 } });
        assert_eq!(
            Engine::new().judge(&columned.to_string()),
            answer,
            "{terminal}: columns"
        );
        let said: Value = serde_json::from_str(&answer).unwrap();
        let line: Value = serde_json::from_str(said["stdout"].as_str().unwrap()).unwrap();
        // `warn` writes the report, and throws nothing but the finding of the pattern that matches nothing (ADR-028).
        let (part, at_least) = match terminal {
            "violations" => (&line["result"]["violations"], 1000),
            "check" => (&line["threw"]["violations"], 1000),
            _ => (&line["threw"]["violations"], 1),
        };
        // A run of the receipt's own names each of them (`{"at", "to"}`).
        let named: u64 = part.as_array().map_or(0, |list| {
            list.iter()
                .map(|r| match (r["at"].as_u64(), r["to"].as_u64()) {
                    (Some(at), Some(to)) => to - at,
                    _ => 1,
                })
                .sum()
        });
        assert!(named >= at_least, "{terminal}: {part}");
    }
}

/// A receipt whose findings the host holds as plain objects is handed as their count, and the
/// terminal asks for the columns of the members it reads: `violations()` the stamps and where each
/// lies, with what its exclusions test when it has any; `check` and `warn` every member. Each
/// answers as for the findings handed whole (finding 6184); with no host to ask, it is refused.
#[test]
fn a_terminal_asks_for_the_columns_it_reads() {
    let schema = schema();
    let (dir, file, plain) = fixture("kernel-asked");
    let found: Vec<Value> = (0..40)
        .map(|i| {
            let mut f = finding(
                if i % 2 == 0 { &file } else { &plain },
                i % 5,
                &format!("E{i}"),
            );
            if i % 7 == 0 {
                f["ruleId"] = json!("their/rule");
            }
            if i % 3 == 0 {
                f["severity"] = json!("warn");
                f["codeFrame"] = json!(format!("> {i}"));
            }
            f
        })
        .collect();
    let stamps = ["ruleId", "because", "suggestion", "docs", "file", "line"];
    let every = [
        "rule",
        "ruleId",
        "element",
        "file",
        "line",
        "relatedFiles",
        "message",
        "identity",
        "measured",
        "measuredUnit",
        "because",
        "codeFrame",
        "suggestion",
        "docs",
        "severity",
    ];
    let excluding = [&stamps[..], &["element", "message"]].concat();
    for (terminal, exclusions, asked) in [
        ("violations", json!([]), &stamps[..]),
        ("violations", json!([{ "text": "E10" }]), &excluding[..]),
        (
            "check",
            json!([{ "regex": "^E2", "flags": "" }]),
            &every[..],
        ),
        ("warn", json!([]), &every[..]),
    ] {
        let rule = json!({ "id": "my/rule", "reason": "it matters", "exclusions": exclusions, "silent": [] });
        let whole = request(
            "eess",
            "terminal",
            Some(&dir),
            json!({ "terminal": terminal, "rule": rule,
            "receipt": { "violations": found, "evidence": { "examined": 40 } } }),
        );
        let expected = Engine::new().judge(&whole.to_string());
        let r = request(
            "eess",
            "terminal",
            Some(&dir),
            json!({ "terminal": terminal, "rule": rule,
            "receipt": { "columns": { "n": 40 }, "ask": true, "evidence": { "examined": 40 } } }),
        );
        schema.check("request", &r).unwrap();
        let mut names: Vec<String> = Vec::new();
        let answer = Engine::new().judge_with(&r.to_string(), &mut |call: String| {
            let call: Value = serde_json::from_str(&call).unwrap();
            schema.check("eess-kernel-columns-call", &call).unwrap();
            names = call["names"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_str().unwrap().to_string())
                .collect();
            let all = columns_of(&found);
            let mut columns = serde_json::Map::new();
            for (k, v) in all.as_object().unwrap() {
                if k == "n" || names.contains(k) {
                    columns.insert(k.clone(), v.clone());
                }
            }
            Ok(json!({ "columns": columns }).to_string())
        });
        assert_eq!(answer, expected, "{terminal} {exclusions}");
        assert_eq!(names, asked, "{terminal} {exclusions}");
    }
    let r = request(
        "eess",
        "terminal",
        Some(&dir),
        json!({ "terminal": "violations",
        "rule": { "exclusions": [], "silent": [] },
        "receipt": { "columns": { "n": 1 }, "ask": true, "evidence": { "examined": 1 } } }),
    );
    let answer: Value = serde_json::from_str(&Engine::new().judge(&r.to_string())).unwrap();
    assert!(answer.to_string().contains("no host to ask"), "{answer}");
}

/// A terminal over a receipt's columns, judged on the columns where they lie (`violations()`, and
/// `check()` with the terminal format and no baseline or diff, finding 6184), answers as the same
/// terminal over the findings handed whole: the exclusions, every waiver's way (waived, stale,
/// without a reason, under a rule with no id), all excluded and declared so, the evidence gate's
/// findings, and texts past ASCII. Each answer also hands its writes beside its line as asked.
#[test]
fn a_terminal_judged_on_its_columns_answers_as_on_its_findings() {
    let schema = schema();
    let (dir, file, plain) = fixture("kernel-rows");
    let bare = dir.join("bare.ts");
    std::fs::write(&bare, "const a = 1\n// eess-exclude my/rule\nconst b = 2\n").unwrap();
    let found = |lines: u32| -> Vec<Value> {
        (0..12)
            .map(|i| {
                let at = [&file, &plain, &bare][i % 3];
                let mut f = finding(at, (i as u32 * 2) % lines, &format!("E{i} é😀"));
                if i % 5 == 0 {
                    f["ruleId"] = json!("their/rule");
                    f["docs"] = json!("https://their");
                }
                if i % 4 == 0 {
                    f["codeFrame"] = json!(format!("> {i}"));
                    f["suggestion"] = json!(f["message"]);
                }
                f
            })
            .collect()
    };
    let rule = |id: bool, exclusions: Value, all: bool| {
        let mut r = json!({ "reason": "it matters", "suggestion": "fix it", "docs": "https://d",
            "describe": "a rule", "exclusions": exclusions, "silent": [], "expectAllExcluded": all });
        if id {
            r["id"] = json!("my/rule");
        }
        r
    };
    let examined = json!({ "examined": 12 });
    let cases = [
        (
            "violations",
            rule(true, json!([]), false),
            examined.clone(),
            5,
        ),
        (
            "violations",
            rule(false, json!([]), false),
            examined.clone(),
            5,
        ),
        (
            "violations",
            rule(
                true,
                json!([{ "text": "E1 é😀" }, { "regex": "^Z" }]),
                false,
            ),
            examined.clone(),
            5,
        ),
        (
            "violations",
            rule(true, json!([{ "regex": "^E" }]), false),
            examined.clone(),
            5,
        ),
        (
            "violations",
            rule(true, json!([{ "regex": "^E" }]), true),
            examined.clone(),
            5,
        ),
        ("check", rule(true, json!([]), false), examined.clone(), 5),
        ("check", rule(true, json!([]), false), examined.clone(), 1),
        (
            "check",
            rule(false, json!([{ "regex": "E1" }]), false),
            examined.clone(),
            5,
        ),
        (
            "check",
            rule(true, json!([{ "regex": "^E" }]), false),
            examined.clone(),
            5,
        ),
        (
            "check",
            rule(true, json!([{ "regex": "^E" }]), true),
            examined.clone(),
            5,
        ),
        (
            "check",
            rule(true, json!([]), false),
            json!({ "examined": 12, "declaredEmpty": true }),
            5,
        ),
        ("check", rule(true, json!([]), false), Value::Null, 5),
    ];
    for (terminal, rule, evidence, lines) in cases {
        let found = found(lines);
        let n = found.len();
        let whole = request(
            "eess",
            "terminal",
            Some(&dir),
            json!({ "terminal": terminal, "rule": rule,
            "receipt": { "violations": found, "evidence": evidence } }),
        );
        let expected = Engine::new().judge(&whole.to_string());
        let mut asked = request(
            "eess",
            "terminal",
            Some(&dir),
            json!({ "terminal": terminal, "rule": rule,
            "receipt": { "columns": { "n": n }, "ask": true, "evidence": evidence } }),
        );
        let columns = |call: String| -> Result<String, String> {
            let call: Value = serde_json::from_str(&call).unwrap();
            let all = columns_of(&found);
            let mut columns = serde_json::Map::new();
            for (k, v) in all.as_object().unwrap() {
                if k == "n" || call["names"].as_array().unwrap().contains(&json!(k)) {
                    columns.insert(k.clone(), v.clone());
                }
            }
            Ok(json!({ "columns": columns }).to_string())
        };
        let answer = Engine::new().judge_with(&asked.to_string(), &mut |c| columns(c));
        assert_eq!(answer, expected, "{terminal} {rule} {evidence} {lines}");
        // Beside: the same writes, each after the line, named by its length in UTF-16 units.
        asked["beside"] = json!(true);
        schema.check("request", &asked).unwrap();
        let answer: Value = serde_json::from_str(
            &Engine::new().judge_with(&asked.to_string(), &mut |c| columns(c)),
        )
        .unwrap();
        let stdout = answer["stdout"].as_str().unwrap();
        let (head, mut tail) = stdout.split_once('\n').unwrap();
        let mut line: Value = serde_json::from_str(head).unwrap();
        schema.check("eess-kernel-said", &line).unwrap();
        for w in line["writes"].as_array_mut().unwrap() {
            let units = usize::try_from(w[1]["beside"].as_u64().unwrap()).unwrap();
            let mut taken = 0;
            let end = tail
                .char_indices()
                .find(|(_, c)| {
                    taken += c.len_utf16();
                    taken > units
                })
                .map_or(tail.len(), |(at, _)| at);
            w[1] = json!(&tail[..end]);
            tail = &tail[end..];
        }
        assert_eq!(tail, "", "{terminal}");
        let expected: Value = serde_json::from_str(&expected).unwrap();
        let expected: Value = serde_json::from_str(expected["stdout"].as_str().unwrap()).unwrap();
        assert_eq!(
            line, expected,
            "beside: {terminal} {rule} {evidence} {lines}"
        );
    }
    // A terminal the columns are not judged where they lie for (another format, or none that is
    // one) is judged over the findings made of them, and answers as over the findings handed whole.
    for (terminal, format) in [("violations", "nope"), ("check", "nope"), ("check", "json")] {
        let found = found(5);
        let rule = rule(true, json!([]), false);
        let body = |receipt: Value| {
            request(
                "eess",
                "terminal",
                Some(&dir),
                json!({ "terminal": terminal, "rule": rule, "format": format, "receipt": receipt }),
            )
        };
        let whole = body(json!({ "violations": found, "evidence": examined }));
        let asked =
            body(json!({ "columns": { "n": found.len() }, "ask": true, "evidence": examined }));
        let mut calls = 0;
        let answer = Engine::new().judge_with(&asked.to_string(), &mut |_| {
            calls += 1;
            Ok(json!({ "columns": columns_of(&found) }).to_string())
        });
        assert_eq!(
            answer,
            Engine::new().judge(&whole.to_string()),
            "{terminal} {format}"
        );
        assert_eq!(calls, 1, "the columns asked for once: {terminal} {format}");
    }
}

/// `warn()`, the json and github formats, and eess's own `Baseline` and `DiffFilter` over a
/// receipt's columns are judged on the columns where they lie too (finding 6204), and each answers
/// as the same terminal over the findings handed whole: what it writes, returns and throws.
#[test]
fn warn_every_format_and_the_filters_over_columns_answer_as_over_findings() {
    let (dir, file, plain) = fixture("kernel-rows-formats");
    // A waiver with no reason: under a rule with an id, a finding the kernel makes in its place.
    let bare = dir.join("bare.ts");
    std::fs::write(&bare, "const a = 1\n// eess-exclude my/rule\nconst b = 2\n").unwrap();
    let found: Vec<Value> = (0..12)
        .map(|i| {
            let at = [&file, &plain, &bare][i % 3];
            let mut f = finding(at, (i as u32 * 2) % 5, &format!("E{i} é😀"));
            if i % 5 == 0 {
                f["ruleId"] = json!("their/rule");
            }
            if i % 4 == 1 {
                f["severity"] = json!("warn");
            }
            if i % 3 == 0 {
                f["codeFrame"] = json!(format!("> {i}"));
                f["measured"] = json!(i);
                f["measuredUnit"] = json!("ms");
            }
            if i % 6 == 0 {
                f["relatedFiles"] = json!([plain]);
            }
            f
        })
        .collect();
    // Known: every third finding by its hash under the folder as root; one measured finding
    // accepted at or above its measure, one below.
    let root = dir.to_string_lossy().to_string();
    let hash = |i: usize| {
        let v = eess_kernel::violation::from_host(&found[i], None).unwrap();
        eess_kernel::baseline::hash_violation(&v, Some(&root))
    };
    let known: Vec<String> = (0..12).filter(|i| i % 3 == 1).map(hash).collect();
    let baseline = json!({ "known": known, "root": root,
        "accepted": [{ "hash": hash(3), "value": 5 }, { "hash": hash(9), "value": 4 }] });
    let diff = json!({ "changed": [plain], "baseBranch": "main" });
    let rule = json!({ "id": "my/rule", "reason": "it matters", "suggestion": "fix it",
        "docs": "https://d", "describe": "a rule", "exclusions": [{ "regex": "E1 " }], "silent": [] });
    let unexcluding =
        json!({ "id": "my/rule", "describe": "a rule", "exclusions": [], "silent": [] });
    let examined = json!({ "examined": 12 });
    let cases = [
        ("warn", json!({ "rule": unexcluding, "format": "json" })),
        (
            "check",
            json!({ "rule": unexcluding, "baseline": baseline, "format": "json" }),
        ),
        ("warn", json!({})),
        ("warn", json!({ "format": "json" })),
        ("warn", json!({ "format": "github" })),
        ("check", json!({ "format": "json" })),
        ("check", json!({ "format": "github" })),
        ("check", json!({ "baseline": baseline })),
        ("check", json!({ "diff": diff })),
        (
            "check",
            json!({ "baseline": baseline, "diff": diff, "format": "json" }),
        ),
        (
            "warn",
            json!({ "baseline": baseline, "diff": diff, "format": "github" }),
        ),
        ("check", json!({ "format": "auto" })),
    ];
    for (terminal, extra) in cases {
        let body = |receipt: Value| {
            let mut b = json!({ "terminal": terminal, "rule": rule, "receipt": receipt });
            for (k, v) in extra.as_object().unwrap() {
                b[k] = v.clone();
            }
            request("eess", "terminal", Some(&dir), b)
        };
        let whole = body(json!({ "violations": found, "evidence": examined }));
        let asked =
            body(json!({ "columns": { "n": found.len() }, "ask": true, "evidence": examined }));
        let answer = Engine::new().judge_with(&asked.to_string(), &mut |_| {
            Ok(json!({ "columns": columns_of(&found) }).to_string())
        });
        assert_eq!(
            answer,
            Engine::new().judge(&whole.to_string()),
            "{terminal} {extra}"
        );
    }
    // The github format's annotations, on stdout, handed beside the answer line as asked.
    let asked = request(
        "eess",
        "terminal",
        Some(&dir),
        json!({ "terminal": "check", "rule": rule, "format": "github", "beside": true,
            "receipt": { "columns": { "n": found.len() }, "ask": true, "evidence": examined } }),
    );
    let answer: Value =
        serde_json::from_str(&Engine::new().judge_with(&asked.to_string(), &mut |_| {
            Ok(json!({ "columns": columns_of(&found) }).to_string())
        }))
        .unwrap();
    let (head, tail) = answer["stdout"].as_str().unwrap().split_once('\n').unwrap();
    let line: Value = serde_json::from_str(head).unwrap();
    let writes = line["writes"].as_array().unwrap();
    assert_eq!(writes.last().unwrap()[0], "stdout", "{line}");
    assert!(
        tail.ends_with('\n') && tail.contains("::error file=plain.ts"),
        "{tail}"
    );
    let units: u64 = writes
        .iter()
        .map(|w| w[1]["beside"].as_u64().unwrap())
        .sum();
    assert_eq!(units, tail.encode_utf16().count() as u64);
}

/// A rule whose `describe()` the host answers (`{"describe": {"ask": true}}`, finding 6202) is
/// described where the filters read it, once for each terminal here; what the caller's describe
/// throws ends the terminal there, its findings over columns or handed whole alike.
#[test]
fn a_rule_the_host_describes_is_asked_where_the_filters_read_it() {
    let (dir, _file, plain) = fixture("kernel-describe");
    let found: Vec<Value> = (0..3)
        .map(|i| finding(&plain, 1, &format!("E{i}")))
        .collect();
    let rule = json!({ "describe": { "ask": true }, "exclusions": [], "silent": [] });
    for throws in [false, true] {
        for terminal in ["violations", "check", "warn"] {
            let mut answers = Vec::new();
            for receipt in [
                json!({ "violations": found, "evidence": { "examined": 3 } }),
                json!({ "columns": { "n": 3 }, "ask": true, "evidence": { "examined": 3 } }),
            ] {
                let r = request(
                    "eess",
                    "terminal",
                    Some(&dir),
                    json!({ "terminal": terminal, "rule": rule, "receipt": receipt }),
                );
                let mut described = 0;
                let answer = Engine::new().judge_with(&r.to_string(), &mut |call: String| {
                    let call: Value = serde_json::from_str(&call).unwrap();
                    Ok(match call["call"].as_str() {
                        Some("describe") => {
                            described += 1;
                            if throws {
                                json!({ "threw": "describe threw" })
                            } else {
                                json!({ "value": "a rule" })
                            }
                        }
                        _ => json!({ "columns": columns_of(&found) }),
                    }
                    .to_string())
                });
                assert_eq!(described, 1, "{terminal} {throws}");
                answers.push(answer);
            }
            assert_eq!(answers[0], answers[1], "{terminal} {throws}");
            assert_eq!(
                answers[0].contains("describe threw"),
                throws,
                "{}",
                answers[0]
            );
        }
    }
}

/// Findings as the host hands a receipt's columns: one list per member any finding has, `null`
/// where a finding has none.
fn columns_of(found: &[Value]) -> Value {
    let mut columns = serde_json::Map::new();
    columns.insert("n".into(), json!(found.len()));
    for (i, f) in found.iter().enumerate() {
        for (k, v) in f.as_object().unwrap() {
            let column = columns
                .entry(k.clone())
                .or_insert_with(|| json!(vec![Value::Null; found.len()]));
            column[i] = v.clone();
        }
    }
    Value::Object(columns)
}

/// Each run of findings the terminal keeps, one after another and stamped alike, is answered as
/// one (`{"at", "to", "set"?}`); a finding stamped otherwise, or one the filters took out, ends it
/// (finding 6184).
#[test]
fn a_terminals_kept_findings_are_answered_as_runs() {
    let (dir, _file, plain) = fixture("kernel-runs");
    let found: Vec<Value> = (0..6)
        .map(|i| {
            let mut f = finding(&plain, 0, &format!("E{i}"));
            if i == 4 {
                f["ruleId"] = json!("their/rule");
            }
            f
        })
        .collect();
    let rule = json!({ "id": "my/rule", "exclusions": [{ "text": "E2" }], "silent": [] });
    let expected = json!([
        { "at": 0, "to": 2, "set": { "ruleId": "my/rule" } },
        { "at": 3, "set": { "ruleId": "my/rule" } },
        { "at": 4 },
        { "at": 5, "set": { "ruleId": "my/rule" } },
    ]);
    let schema = schema();
    for receipt in [
        json!({ "violations": found, "evidence": { "examined": 6 } }),
        json!({ "columns": columns_of(&found), "evidence": { "examined": 6 } }),
    ] {
        let body = json!({ "terminal": "violations", "rule": rule, "receipt": receipt });
        let line = ask(&Engine::new(), &schema, &dir, "terminal", body);
        assert_eq!(line["result"]["violations"], expected);
    }
}
