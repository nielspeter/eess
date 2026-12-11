//! `eess-ts check --watch` sessions, replayed from recorded cases with no Node
//! (`native/conformance/cases/eess-ts-watch/watch.json`, schema `eess-watch-cases/1`, recorded by
//! `proto/conformance/record/ts-watch.mjs`; finding 3900). Each case is a small project, the watch
//! started on it, a script of file changes (each step's changes, then a wait until the cycles it
//! caused have ended), and SIGINT (or SIGTERM). The built binary is driven through the same script on the
//! recorded plans; its stdout, stderr (the elapsed time blanked) and exit code are compared with the
//! real CLI's, the temporary folder written `<ROOT>`.
//!
//! No step depends on the clock (finding 4179): the watch is stopped while a step's changes are made,
//! so it reads them as one burst however long they took, and the end of a step is the watch's own
//! answer to a fence written after them (`EESS_TS_NATIVE_WATCH_FENCE`, `src/cli/watch.rs`). Its 250 ms
//! debounce is untouched.
//!
//!   cargo test --offline -p eess-ts-native --test watch_runs -- --nocapture
//!   (WATCH_ONLY=<label>: one case; WATCH_KEEP=1: keep the staged folders; WATCH_CASES=<file>:
//!   another case file)
#![cfg(target_os = "linux")]
#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]

use std::collections::BTreeMap;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

#[path = "../../../conformance/replay/decided.rs"]
mod decided;
#[path = "../../../conformance/replay/scratch.rs"]
mod scratch;

const WATCHING: &str = "Watching for changes...";
const CHANGE: &str = "Change detected:";
/// The watch's fence (`src/cli/watch.rs`).
const FENCE: &str = "EESS_TS_NATIVE_WATCH_FENCE";
/// Only to catch a hang: how long any one wait of a session may take.
const HANG: Duration = Duration::from_secs(60);

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn cases_file() -> Value {
    let path = std::env::var_os("WATCH_CASES").map_or_else(
        || repo().join("native/conformance/cases/eess-ts-watch/watch.json"),
        PathBuf::from,
    );
    serde_json::from_str(&std::fs::read_to_string(&path).expect("the case file")).expect("JSON")
}

fn known() -> BTreeMap<String, String> {
    let path = repo().join("native/conformance/cases/eess-ts-watch/known-differences.json");
    let value: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("known differences"))
            .expect("JSON");
    value["suites"]["eess-ts-watch"]
        .as_object()
        .expect("the suite")
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
        .collect()
}

/// What a session answered.
#[derive(Clone, Debug)]
struct Answer {
    stdout: String,
    stderr: String,
    exit: Option<i32>,
    signal: Option<i32>,
    cycles: Vec<usize>,
}

/// `kill -<signal> <pid>`.
fn kill(signal: &str, pid: u32) {
    let pid = pid.to_string();
    let sent = Command::new("kill").args([signal, &pid]).status().unwrap();
    assert!(sent.success(), "kill {signal} {pid}");
}

/// The watch, stopped (SIGSTOP) while a step's changes are made: inotify queues their events, and
/// once it runs again (SIGCONT, on drop) it reads them as one burst, however long making them took.
/// eess-ts's steps were recorded as bursts well inside its debounce.
struct Stopped(u32);

impl Stopped {
    /// Returns once every thread of the watch has stopped (or it has ended): none can read an
    /// event of the step before the last is made.
    fn new(pid: u32) -> Self {
        kill("-STOP", pid);
        let stopped = Stopped(pid);
        let deadline = Instant::now() + HANG;
        let tasks = PathBuf::from(format!("/proc/{pid}/task"));
        while !std::fs::read_dir(&tasks).is_ok_and(|threads| {
            threads.flatten().all(|thread| {
                // `tid (comm) S …`: the state follows the last parenthesis.
                std::fs::read_to_string(thread.path().join("stat")).is_ok_and(|stat| {
                    stat.rsplit_once(')')
                        .and_then(|(_, rest)| rest.split_whitespace().next())
                        .is_some_and(|state| ["T", "Z", "X"].contains(&state))
                })
            })
        }) && tasks.exists()
        {
            assert!(Instant::now() < deadline, "the watch {pid} did not stop");
            std::thread::sleep(Duration::from_millis(1));
        }
        stopped
    }
}

impl Drop for Stopped {
    fn drop(&mut self) {
        let _ = Command::new("kill")
            .args(["-CONT", &self.0.to_string()])
            .status();
    }
}

/// One of the script's file changes, under the case's folder.
fn act(root: &Path, action: &Value) {
    let at = |key: &str| root.join(action[key].as_str().expect("a path"));
    match action["op"].as_str().expect("op") {
        "write" => std::fs::write(at("path"), action["text"].as_str().unwrap()).unwrap(),
        "append" => {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .append(true)
                .open(at("path"))
                .unwrap();
            file.write_all(action["text"].as_str().unwrap().as_bytes())
                .unwrap();
        }
        "unlink" => std::fs::remove_file(at("path")).unwrap(),
        "rmdir" => std::fs::remove_dir(at("path")).unwrap(),
        "mkdir" => std::fs::create_dir(at("path")).unwrap(),
        "rename" => std::fs::rename(at("from"), at("to")).unwrap(),
        "chmod" => {
            let mode = u32::from_str_radix(action["mode"].as_str().unwrap(), 8).unwrap();
            std::fs::set_permissions(at("path"), std::fs::Permissions::from_mode(mode)).unwrap();
        }
        "touch" => {
            let now = SystemTime::now();
            let file = std::fs::File::open(at("path")).unwrap();
            file.set_times(
                std::fs::FileTimes::new()
                    .set_accessed(now)
                    .set_modified(now),
            )
            .unwrap();
        }
        other => panic!("unknown action {other}"),
    }
}

/// Stage the case at `stage` (made empty first): its files, and the plan as recorded.
fn stage_case(case: &Value, plans: &Value, stage: &Path) -> PathBuf {
    let _ = std::fs::remove_dir_all(stage);
    std::fs::create_dir_all(stage).unwrap();
    let root = std::fs::canonicalize(stage).unwrap();
    for (rel, text) in case["files"].as_object().unwrap() {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text.as_str().unwrap()).unwrap();
    }
    let plan = &plans[case["plan"].as_str().unwrap()];
    std::fs::create_dir_all(root.join("plans")).unwrap();
    std::fs::write(root.join("plans/arch.plan.json"), plan.as_str().unwrap()).unwrap();
    // Beside the project, outside anything the watch watches.
    std::fs::write(root.join(".fence"), "").unwrap();
    root
}

/// Drive the binary through the case's script. `replan`: write each step's plan as recorded (what a
/// stand-in that records the rule file again would do).
fn session(case: &Value, plans: &Value, stage: &Path, replan: bool) -> Answer {
    let root = stage_case(case, plans, stage);
    let token = root.to_string_lossy().into_owned();
    let args: Vec<String> = case["args"]["native"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a.as_str().unwrap().replace("<ROOT>", &token))
        .collect();
    let mut command = Command::new(env!("CARGO_BIN_EXE_eess-ts-native"));
    command
        .args(&args)
        .current_dir(root.join(case["cwd"].as_str().unwrap()))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for name in [
        "CI",
        "GITHUB_ACTIONS",
        "FORCE_COLOR",
        "NO_COLOR",
        "TERM",
        "EESS_TS_NATIVE_WATCH_RUN",
    ] {
        command.env_remove(name);
    }
    for (k, v) in case["env"].as_object().unwrap() {
        command.env(k, v.as_str().unwrap());
    }
    let fence = root.join(".fence");
    command.env(FENCE, &fence);
    let mut child = command.spawn().expect("the binary starts");
    let printed = Arc::new(Mutex::new((String::new(), String::new())));
    let readers: Vec<_> = [
        (
            Box::new(child.stdout.take().unwrap()) as Box<dyn Read + Send>,
            true,
        ),
        (Box::new(child.stderr.take().unwrap()), false),
    ]
    .into_iter()
    .map(|(mut pipe, out)| {
        let printed = Arc::clone(&printed);
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            loop {
                let n = pipe.read(&mut buffer).unwrap_or(0);
                if n == 0 {
                    break;
                }
                let mut p = printed.lock().unwrap();
                let text = String::from_utf8_lossy(&buffer[..n]).into_owned();
                if out {
                    p.0.push_str(&text)
                } else {
                    p.1.push_str(&text)
                }
            }
        })
    })
    .collect();
    let count = |what: &str| printed.lock().unwrap().0.matches(what).count();
    let ended = |child: &mut std::process::Child| child.try_wait().unwrap().is_some();
    // Until `ok`, the watch's end, or a hang (the watch is killed: its answer then differs).
    let until = |child: &mut std::process::Child, ok: &dyn Fn() -> bool| {
        let deadline = Instant::now() + HANG;
        while !ok() && !ended(child) {
            if Instant::now() >= deadline {
                let _ = child.kill();
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    let mut fences = 0;
    // The watch's answer to fence `n`: every change made before it seen, its cycles run, and what
    // they printed read here.
    let answered = |n: usize| {
        let mut seen = fence.clone().into_os_string();
        seen.push(".seen");
        std::fs::read_to_string(&seen)
            .ok()
            .and_then(|text| {
                let (fence, said) = text.split_once(' ')?;
                Some(fence == n.to_string() && count(WATCHING) >= said.parse::<usize>().ok()?)
            })
            .unwrap_or(false)
    };
    until(&mut child, &|| count(WATCHING) >= 1);
    let mut cycles = Vec::new();
    for step in case["steps"].as_array().unwrap() {
        if ended(&mut child) {
            break;
        }
        {
            let _stopped = Stopped::new(child.id());
            for action in step["actions"].as_array().unwrap() {
                act(&root, action);
            }
            if replan && let Some(version) = step["replan"].as_str() {
                std::fs::write(
                    root.join("plans/arch.plan.json"),
                    plans[version].as_str().unwrap(),
                )
                .unwrap();
            }
            fences += 1;
            std::fs::write(&fence, fences.to_string()).unwrap();
        }
        until(&mut child, &|| answered(fences));
        // Once more: what the cycles' own runs changed is seen too, so nothing more is to come.
        fences += 1;
        std::fs::write(&fence, fences.to_string()).unwrap();
        until(&mut child, &|| answered(fences));
        cycles.push(count(CHANGE));
    }
    if !ended(&mut child) {
        let signal = match case["stop"].as_str().unwrap() {
            "SIGINT" => "-INT",
            "SIGTERM" => "-TERM",
            other => panic!("a recorded stop {other}"),
        };
        kill(signal, child.id());
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            break child.wait().unwrap();
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    for reader in readers {
        reader.join().unwrap();
    }
    if std::env::var_os("WATCH_KEEP").is_none() {
        let _ = std::fs::remove_dir_all(&root);
        // The process's folder, once its last session is gone.
        let _ = std::fs::remove_dir(root.parent().unwrap());
    }
    let p = printed.lock().unwrap();
    Answer {
        stdout: p.0.replace(&token, "<ROOT>"),
        stderr: p.1.replace(&token, "<ROOT>"),
        exit: status.code(),
        signal: status.signal(),
        cycles,
    }
}

/// The recorded blank, as `String.replace` with a global pattern applies it.
fn blanked(file: &Value, text: &str) -> String {
    let rule = &file["blank"];
    let re = regress::Regex::with_flags(
        rule["pattern"].as_str().unwrap(),
        rule["flags"].as_str().unwrap(),
    )
    .unwrap();
    let replacement = rule["replacement"].as_str().unwrap();
    let mut out = String::new();
    let mut at = 0;
    for m in re.find_iter(text) {
        out.push_str(&text[at..m.range().start]);
        out.push_str(replacement);
        at = m.range().end;
    }
    out.push_str(&text[at..]);
    out
}

/// What differs between the recorded answer and `answer`.
fn differences(file: &Value, case: &Value, answer: &Answer) -> Vec<String> {
    let mut found = Vec::new();
    let recorded_cycles: Vec<usize> = case["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["cycles"].as_u64().unwrap() as usize)
        .collect();
    if answer.cycles != recorded_cycles {
        found.push(format!(
            "cycles after each step: {:?}, recorded {recorded_cycles:?}",
            answer.cycles
        ));
    }
    let exit = case["exit"].as_i64().map(|c| c as i32);
    let signal = case["signal"].as_str().map(|s| match s {
        "SIGINT" => 2,
        "SIGTERM" => 15,
        other => panic!("a recorded signal {other}"),
    });
    if (answer.exit, answer.signal) != (exit, signal) {
        found.push(format!(
            "exit {:?} signal {:?}, recorded exit {exit:?} signal {signal:?}",
            answer.exit, answer.signal
        ));
    }
    if answer.stdout != case["stdout"].as_str().unwrap() {
        found.push(format!(
            "stdout:\n{:?}\nrecorded:\n{:?}",
            answer.stdout,
            case["stdout"].as_str().unwrap()
        ));
    }
    let stderr = blanked(file, &answer.stderr);
    let recorded = blanked(file, case["stderr"].as_str().unwrap());
    if stderr != recorded {
        found.push(format!("stderr:\n{stderr}\nrecorded:\n{recorded}"));
    }
    found
}

/// Each test process stages in a folder of its own: other work may run this crate's tests at the
/// same time.
fn stage_dir(label: &str) -> PathBuf {
    scratch::scratch(&repo())
        .join("slices/replay/eess-ts-watch")
        .join(std::process::id().to_string())
        .join(label)
}

#[test]
fn watch_sessions_answer_as_eess_ts() {
    let started = Instant::now();
    let file = Arc::new(cases_file());
    let known = known();
    let only = std::env::var("WATCH_ONLY").ok();
    let cases: Vec<Value> = file["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| only.as_deref().is_none_or(|o| c["label"] == o))
        .cloned()
        .collect();
    assert!(!cases.is_empty(), "no case to replay");
    // Every session in its own folder and process, all at once: they wait more than they work.
    let handles: Vec<_> = cases
        .into_iter()
        .map(|case| {
            let file = Arc::clone(&file);
            std::thread::spawn(move || {
                let label = case["label"].as_str().unwrap().to_string();
                let answer = session(&case, &file["plans"], &stage_dir(&label), true);
                let found = differences(&file, &case, &answer);
                let native = serde_json::json!({
                    "cycles": answer.cycles,
                    "exit": answer.exit,
                    "signal": answer.signal,
                    "stdout": answer.stdout,
                    "stderr": blanked(&file, &answer.stderr),
                });
                (label, found, native)
            })
        })
        .collect();
    let mut failures = Vec::new();
    let (mut identical, mut listed, mut pinned) = (0, 0, 0);
    let mut labels = Vec::new();
    // The sessions the native release answers otherwise on purpose, pinned (finding 6127).
    let mut decided = decided::Decided::load(
        &repo().join("native/conformance/cases/eess-ts-watch"),
        &["suites", "eess-ts-watch"],
    );
    for handle in handles {
        let (label, found, native) = handle.join().unwrap();
        labels.push(label.clone());
        let is_listed = known.contains_key(&label);
        decided.judge(&label, Ok(!found.is_empty()), is_listed, &|| native.clone());
        match (found.is_empty(), is_listed, decided.contains(&label)) {
            (true, false, _) => identical += 1,
            (true, true, _) => failures.push(format!(
                "{label}: listed as a known difference, but identical"
            )),
            (false, true, true) => failures.push(format!(
                "{label}: listed as a known difference and decided: an intended change is pinned in decided.json, never known"
            )),
            (false, true, false) => listed += 1,
            (false, false, true) => pinned += 1,
            (false, false, false) => {
                failures.push(format!("{label}:\n  {}", found.join("\n  ")))
            }
        }
    }
    failures.extend(decided.finish(only.is_none()));
    // An entry naming no session hides nothing now, and whatever it comes to name (finding 0014).
    if only.is_none() {
        failures.extend(
            known
                .keys()
                .filter(|key| !labels.contains(key))
                .map(|key| format!("{key}: listed as a known difference, but names no session")),
        );
    }
    eprintln!(
        "eess-ts-watch: {identical} identical, {pinned} decided, {listed} known, {} failing, {:.1} s; {}",
        failures.len(),
        started.elapsed().as_secs_f64(),
        decided.summary()
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn case(label: &str) -> (Value, Value) {
    let file = cases_file();
    let case = file["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["label"] == label)
        .cloned()
        .unwrap();
    (file, case)
}

/// The replay fails on a changed answer: the recorded stdout, stderr, exit code or cycles changed in
/// turn, the same session differs each time.
#[test]
fn a_changed_answer_is_a_difference() {
    let (file, case) = case("modify");
    let answer = session(&case, &file["plans"], &stage_dir("modify-changed"), true);
    assert!(differences(&file, &case, &answer).is_empty());
    let changed = |edit: &dyn Fn(&mut Value)| {
        let mut case = case.clone();
        edit(&mut case);
        differences(&file, &case, &answer)
    };
    let stdout = case["stdout"].as_str().unwrap();
    assert!(stdout.contains("Change detected: domain/a.ts"));
    let renamed = stdout.replace(
        "Change detected: domain/a.ts",
        "Change detected: domain/b.ts",
    );
    assert!(!changed(&|c| c["stdout"] = Value::from(renamed.clone())).is_empty());
    let stderr = case["stderr"]
        .as_str()
        .unwrap()
        .replace("1 violation", "2 violations");
    assert!(!changed(&|c| c["stderr"] = Value::from(stderr.clone())).is_empty());
    assert!(!changed(&|c| c["exit"] = Value::from(1)).is_empty());
    assert!(!changed(&|c| c["steps"][0]["cycles"] = Value::from(2)).is_empty());
}

/// A rule file that changed while its plan was not recorded again: the next cycle is declined by
/// name (this program judges the plan), after what the watch said before it.
#[test]
fn a_rule_file_changed_without_its_plan_declines() {
    let (file, case) = case("rule-modify");
    let answer = session(
        &case,
        &file["plans"],
        &stage_dir("rule-modify-unplanned"),
        false,
    );
    assert_eq!(answer.exit, Some(2), "{answer:?}");
    assert_eq!(
        answer.stdout,
        "eess-ts — watching for changes\n\n\nWatching for changes...\n"
    );
    assert!(
        answer.stderr.ends_with(
            "eess-ts-native: the rule file arch.rules.ts changed and its plan <ROOT>/plans/arch.plan.json was not recorded again: this program judges the plan, not the rule file (finding 3900)\n"
        ),
        "{}",
        answer.stderr
    );
}
