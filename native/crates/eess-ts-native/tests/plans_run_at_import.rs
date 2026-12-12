//! A rule file that calls a terminal while it loads (`….check()` at module scope) is run by eess-ts
//! at import: it throws, or reports the rule it ran, and eess-ts says so (`doctor`: `… executes its
//! rules at import and threw`; `check`: a load failure). A recorded plan does not run it, so its
//! plan reads as a file that loaded and holds no rule (finding 2703). Every command that reads plans
//! must decline such a plan by name, never answer from it: before the guard, `check` said the file
//! "loaded without error but contributed no rules", `explain` printed no rules with exit 0, and
//! `baseline` and `check --fix` answered from the empty file too.
//!
//! The plan is case `c2` of `native/conformance/cases/eess-ts-cli-tests/commands.json`
//! (`doctor.test.ts > runDoctor > exits non-zero when a rule file throws at import`), its file
//! renamed into the test's own folder.
//!
//!   cargo test --offline -p eess-ts-native --test plans_run_at_import

use std::process::Command;

#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

const PLAN: &str = r#"{
 "file": "selfexec.rules.ts",
 "default": "array",
 "rules": [],
 "terminalsAtImport": [
  "check"
 ]
}"#;

#[test]
fn every_command_that_reads_plans_declines_a_rule_file_that_runs_a_rule_at_import() {
    let dir = stage_root::temp_dir().join(format!("eess-ts-runs-at-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let plan = dir.join("selfexec.rules.ts.plan.json");
    std::fs::write(&plan, PLAN).unwrap();
    let plan = plan.display().to_string();
    let lines: [&[&str]; 8] = [
        &["check", "--format", "terminal"],
        &["check", "--format", "json"],
        &["check"],
        &["baseline", "--output", "arch-baseline.json"],
        &["check", "--fix"],
        &["check", "--fix", "--apply"],
        &["explain"],
        &["doctor"],
    ];
    let mut answered = Vec::new();
    for line in lines {
        let out = Command::new(env!("CARGO_BIN_EXE_eess-ts-native"))
            .args(line)
            .arg(&plan)
            .current_dir(&dir)
            .env("NO_COLOR", "1")
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        // `check` with no --format is the harness's JSON: the file is listed as skipped, by reason.
        let declined = if line == ["check"] {
            stdout.contains("\"skipped\":[{")
                && stdout.contains("terminal(s) while it loads")
                && stdout.contains("\"judged\":[]")
        } else {
            out.status.code() == Some(2)
                && stdout.is_empty()
                && stderr.starts_with("eess-ts-native: ")
                && stderr.contains("terminal(s) while it loads")
        };
        if !declined {
            answered.push(format!(
                "{}: exit {:?}\n--- stdout\n{stdout}--- stderr\n{stderr}",
                line.join(" "),
                out.status.code()
            ));
        }
    }
    // A decline leaves no file behind.
    let written = dir.join("arch-baseline.json").exists();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        answered.is_empty(),
        "answered from a plan that cannot see the rule run at import:\n{}",
        answered.join("\n")
    );
    assert!(
        !written,
        "baseline wrote a file for a plan it should decline"
    );
}
