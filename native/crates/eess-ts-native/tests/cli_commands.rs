//! eess-ts's commands other than `check`'s report, replayed from recorded cases with no Node
//! (`native/conformance/cases/eess-ts-cli-commands/commands.json`, schema `eess-run-cases/1`):
//! `explain` in every format, `doctor`, `init`, and `check --fix` without and with `--apply`, on the
//! clean repository and on planted states. Stdout, stderr and the exit code are compared with the
//! real CLI's, and a file the run writes is compared after it (a run that can write several is
//! recorded once per file). A run this engine declines (exit 2, `eess-ts-native: <reason>`) differs,
//! and is listed with its reason in `known-differences.json`. Re-record with
//! `node proto/conformance/record/ts-cli-commands.mjs`.
//!
//! `explain --format json` prints when it ran (`generatedAt`): the recorder blanked it in the
//! recorded stdout (`stdoutBlank`), and the binary runs here behind a wrapper that blanks its stdout
//! the same way, keeping its exit code and stderr.
//!
//!   cargo test --offline -p eess-ts-native --test cli_commands -- --nocapture
//!   CLI_COMMANDS_BIN=<another binary>: what the wrapper runs (how a red is proved; RUNS_BIN would
//!   bypass the wrapper). RUNS_ONLY, RUNS_JOBS, RUNS_KEEP, RUNS_STAGE, EESS_ROOT: see
//!   native/conformance/replay/runs.rs.
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

#[path = "../../../conformance/replay/runs.rs"]
mod runs;

use std::path::PathBuf;

/// The blank the wrapper applies to stdout, as the recorder wrote it.
const STDOUT_BLANK: (&str, &str, &str) =
    (r#""generatedAt": "[^"]*""#, "g", r#""generatedAt": "T""#);

/// A recorded blank (a JavaScript pattern and flags), by regress, as `String.replace` applies it.
fn blank(pattern: &str, flags: &str, replacement: &str, text: &str) -> String {
    let re = regress::Regex::with_flags(pattern, flags.replace('g', "").as_str())
        .expect("the blank pattern");
    match re.find(text) {
        Some(m) => {
            let r = m.range();
            let group = |i: usize| m.group(i).map(|g| text[g].to_string());
            format!(
                "{}{}{}",
                &text[..r.start],
                runs::expand(replacement, &group),
                &text[r.end..]
            )
        }
        None => text.to_string(),
    }
}

/// A shell script that runs `binary` with its arguments and blanks `generatedAt` in its stdout.
fn wrapper(binary: &str) -> PathBuf {
    let dir = runs::scratch::scratch(&runs::repo_root()).join("cli-commands-replay");
    std::fs::create_dir_all(&dir).expect("the wrapper's folder");
    let script = dir.join("blank-stdout.sh");
    let text = format!(
        "#!/bin/sh\n# written by crates/eess-ts-native/tests/cli_commands.rs: the binary, its stdout's generatedAt blanked\nout=$(mktemp \"{dir}/stdout.XXXXXX\") || exit 99\n'{binary}' \"$@\" > \"$out\"\ncode=$?\nsed -E 's/\"generatedAt\": \"[^\"]*\"/\"generatedAt\": \"T\"/g' \"$out\"\nrm -f \"$out\"\nexit $code\n",
        dir = dir.display(),
    );
    std::fs::write(&script, text).expect("the wrapper");
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
        .expect("the wrapper's mode");
    script
}

#[test]
fn ts_cli_commands_replayed() {
    let cases =
        runs::repo_root().join("native/conformance/cases/eess-ts-cli-commands/commands.json");
    let file: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&cases).expect("the case file"))
            .expect("JSON");
    let recorded = &file["stdoutBlank"];
    assert_eq!(
        (
            recorded["pattern"].as_str(),
            recorded["flags"].as_str(),
            recorded["replacement"].as_str()
        ),
        (
            Some(STDOUT_BLANK.0),
            Some(STDOUT_BLANK.1),
            Some(STDOUT_BLANK.2)
        ),
        "the recorder blanks stdout otherwise than the wrapper does"
    );
    let binary = std::env::var("CLI_COMMANDS_BIN")
        .unwrap_or_else(|_| env!("CARGO_BIN_EXE_eess-ts-native").to_string());
    let script = wrapper(&binary);
    let outcome = runs::replay(
        "eess-ts-cli-commands",
        "commands",
        &script.display().to_string(),
        Some(blank),
    );
    runs::assert_clean(&outcome);
}
