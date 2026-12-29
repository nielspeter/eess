//! `eess-ts check --watch`, native (finding 3900): the watch branch of `handleCheck`
//! (`packages/ts/src/cli/index.ts`), `watchAndRerun` and `RunScheduler` (`packages/core/src/watch.ts`),
//! and the watcher Node 24 gives `fs/promises.watch(dir, { recursive: true })` on Linux
//! (`internal/fs/recursive_watch` over libuv's inotify), event for event. A folder moved into, out
//! of or within the watched folder is a change, and a rule file is watched through its folder, so
//! a save that renames a new file over it is seen (finding 6096; stock 8595143 misses both, eess
//! bug 0676, finding 3901).
//!
//! Each run is this program's `check` as a child process with the same stdout and stderr: eess-ts's
//! run is a full re-run too (its project cache reset, the rule file imported afresh). A run that
//! cannot be answered as eess-ts would ends the watch with its decline (exit 2), and so does a cycle
//! after the `.ts` rule file changed while its plan was not recorded again: this program judges the
//! plan, not the rule file.
//!
//! Elsewhere than Linux, `--watch` is declined by name.
use std::process::ExitCode;

use super::{Args, End, finish};

/// Set on each check a watch runs: a run that stops on an error declines (exit 2), so that the watch
/// ends with it instead of printing what eess-ts would not.
pub const RUN_MARKER: &str = eess_ts_native::check::WATCH_RUN;

/// Whether this process is a check a watch runs.
pub fn is_run() -> bool {
    std::env::var_os(RUN_MARKER).is_some()
}

/// `eess-ts check --watch …` (`args` holds `check` among its positionals).
#[cfg(not(target_os = "linux"))]
pub fn run(_args: &Args) -> ExitCode {
    finish(
        End::Decline(
            "check --watch elsewhere than Linux: this program sees file changes through inotify only (finding 3900)"
                .to_string(),
        ),
        "",
        "",
    )
}

/// `eess-ts check --watch …` (`args` holds `check` among its positionals).
#[cfg(target_os = "linux")]
pub fn run(args: &Args) -> ExitCode {
    // What eess-ts answers before it watches: a config it would load, a bad --format, no rule files.
    if let Some(reason) = super::config_file(args) {
        return finish(End::Decline(reason), "", "");
    }
    let formats = ["terminal", "json", "github", "auto"];
    if let Some(error) = super::invalid_format("check", args.string("format"), &formats) {
        return finish(End::Exit(1), "", &error);
    }
    let plans = args.positionals.get(1..).unwrap_or_default();
    if plans.is_empty() {
        let error = eess_kernel::cli::no_rule_files("eess-ts.config.ts");
        return finish(End::Exit(1), "", &format!("{error}\n"));
    }
    match linux::watch(args, plans) {
        Ok(code) => ExitCode::from(code),
        Err(reason) => finish(End::Decline(reason), "", ""),
    }
}

/// Stock's `TS_FILE_RE`: `/\.[cm]?tsx?$/` (pinned by the recorded `extensions`, `js` and `atomic` sessions).
/// The watch of eess-ts is its own (`packages/ts/src/cli/watch.ts`) and sees JavaScript too (bug 1164). Only the Linux watcher calls it (finding 4252).
#[cfg(target_os = "linux")]
pub fn is_ts_file(name: &str) -> bool {
    let name = name.strip_suffix('x').unwrap_or(name);
    name.strip_suffix("ts")
        .is_some_and(|rest| rest.ends_with('.') || rest.ends_with(".c") || rest.ends_with(".m"))
}

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::{HashMap, HashSet};
    use std::ffi::{OsStr, OsString};
    use std::io::{Read, Write};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::net::UnixStream;
    use std::os::unix::process::ExitStatusExt;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, ExitStatus};
    use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
    use std::time::{Duration, Instant, SystemTime};

    use inotify::{EventMask, Inotify, WatchDescriptor, WatchMask, Watches};
    use serde_json::Value;
    use signal_hook::consts::{SIGINT, SIGTERM};

    use super::{Args, RUN_MARKER, is_ts_file};

    /// `DEFAULT_DEBOUNCE_MS`.
    const DEBOUNCE: Duration = Duration::from_millis(250);
    /// How often a running check is asked whether it has ended.
    const POLL: Duration = Duration::from_millis(5);
    /// How long a check that died by SIGINT or SIGTERM waits for that signal to reach this process
    /// too (a terminal's Ctrl-C reaches the whole process group).
    const GRACE: Duration = Duration::from_millis(500);
    /// A test's hook, unset in use: a file whose writes (`IN_CLOSE_WRITE`) this watch reads on the same
    /// inotify queue as the project's events. Once it has read one, and the debounce, the runs and
    /// any queued re-run it was behind have ended, it answers `<the file's text> <how many times it
    /// has said "Watching for changes...">` in `<file>.seen`: every change made before the write has
    /// been seen and answered (`tests/watch_runs.rs`; finding 4179).
    const FENCE: &str = "EESS_TS_NATIVE_WATCH_FENCE";
    /// `config.watchDirs ?? ['src']`: this program declines any config file, so always `src`.
    const WATCH_DIRS: [&str; 1] = ["src"];
    /// libuv's `uv_fs_event_start` on Linux.
    fn mask() -> WatchMask {
        WatchMask::ATTRIB
            | WatchMask::CREATE
            | WatchMask::MODIFY
            | WatchMask::DELETE
            | WatchMask::DELETE_SELF
            | WatchMask::MOVE_SELF
            | WatchMask::MOVED_FROM
            | WatchMask::MOVED_TO
    }

    const ENOENT: i32 = 2;
    const EPERM: i32 = 1;
    const EACCES: i32 = 13;
    const ENOTDIR: i32 = 20;
    const EMFILE: i32 = 24;
    const ENOSPC: i32 = 28;
    const ENAMETOOLONG: i32 = 36;
    const ELOOP: i32 = 40;

    /// What reaches the loop: inotify's events (one `read`), a signal, or the reader's failure.
    enum Msg {
        Events(Vec<Raw>),
        Signal(i32),
        ReadFailed(String),
    }

    /// One inotify event.
    struct Raw {
        wd: i32,
        mask: EventMask,
        name: Option<OsString>,
    }

    /// A rule file as eess-ts was given it, and the plan this program judges in its place.
    struct RuleFile {
        given: String,
        absolute: PathBuf,
        plan: PathBuf,
        /// The plan as the last run read it.
        seen: Option<PlanState>,
        /// Whether its watch reported a change since the last run.
        changed: bool,
    }

    #[derive(PartialEq)]
    struct PlanState {
        bytes: Vec<u8>,
        modified: Option<SystemTime>,
    }

    fn plan_state(path: &Path) -> Option<PlanState> {
        let bytes = std::fs::read(path).ok()?;
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        Some(PlanState { bytes, modified })
    }

    /// `path.resolve(p)`.
    fn absolute(path: &str) -> Result<PathBuf, String> {
        let cwd = std::env::current_dir().map_err(|e| format!("the working directory: {e}"))?;
        Ok(cwd.join(path))
    }

    /// The rule file a plan stands for: its `file`, or (a plan that is a bare list) the plan's own
    /// path without `.plan.json`, when that file exists.
    fn rule_file_of(plan: &str) -> Result<String, String> {
        let text = std::fs::read_to_string(plan).map_err(|e| format!("the plan {plan}: {e}"))?;
        let value: Value =
            serde_json::from_str(&text).map_err(|e| format!("the plan {plan}: {e}"))?;
        if let Some(file) = value.get("file").and_then(Value::as_str) {
            return Ok(file.to_string());
        }
        let source = plan.trim_end_matches(".plan.json");
        if Path::new(source).exists() {
            return Ok(source.to_string());
        }
        Err(format!(
            "the plan {plan} does not name its rule file (`file`) and {source} does not exist, so which file eess-ts would watch is unknown"
        ))
    }

    /// `process.stdout.write(text)`.
    fn say(text: &str) -> Result<(), String> {
        let mut out = std::io::stdout().lock();
        out.write_all(text.as_bytes())
            .and_then(|()| out.flush())
            .map_err(|e| format!("stdout: {e}"))
    }

    /// `console.error(line)`.
    fn complain(line: &str) -> Result<(), String> {
        let mut err = std::io::stderr().lock();
        writeln!(err, "{line}")
            .and_then(|()| err.flush())
            .map_err(|e| format!("stderr: {e}"))
    }

    /// The message of the error Node throws for a failed `syscall` on `path` (`UVException`), or
    /// why this program cannot say it.
    fn uv_message(error: &std::io::Error, syscall: &str, path: &Path) -> Result<String, String> {
        let (code, text) = match error.raw_os_error() {
            Some(ENOENT) => ("ENOENT", "no such file or directory"),
            Some(EACCES) => ("EACCES", "permission denied"),
            Some(EPERM) => ("EPERM", "operation not permitted"),
            Some(ENOTDIR) => ("ENOTDIR", "not a directory"),
            Some(EMFILE) => ("EMFILE", "too many open files"),
            Some(ENOSPC) if syscall == "watch" => {
                ("ENOSPC", "System limit for number of file watchers reached")
            }
            Some(ENOSPC) => ("ENOSPC", "no space left on device"),
            Some(ENAMETOOLONG) => ("ENAMETOOLONG", "name too long"),
            Some(ELOOP) => ("ELOOP", "too many symbolic links encountered"),
            _ => {
                return Err(format!(
                    "{syscall} {}: {error}, an error whose message in Node this program does not know",
                    path.display()
                ));
            }
        };
        Ok(format!(
            "{code}: {text}, {syscall} '{}'",
            path.to_string_lossy()
        ))
    }

    /// What Node's watcher throws: its message, or why this program cannot say it.
    enum Thrown {
        Message(String),
        Unsayable(String),
    }

    fn thrown(error: &std::io::Error, syscall: &str, path: &Path) -> Thrown {
        match uv_message(error, syscall, path) {
            Ok(message) => Thrown::Message(message),
            Err(reason) => Thrown::Unsayable(reason),
        }
    }

    /// The checks a watch runs: this program's `check`, as eess-ts's watch calls `runCheck`.
    struct Check {
        program: PathBuf,
        args: Vec<String>,
    }

    impl Check {
        fn new(args: &Args, plans: &[String]) -> Result<Self, String> {
            let program = std::env::current_exe()
                .map_err(|e| format!("this program's own path, to run each check: {e}"))?;
            // `checkArgs`: the format (auto unless given), the baseline, --changed and its base;
            // never --fix or --apply.
            let format = args.string("format").unwrap_or("auto");
            let mut run = vec![
                "check".to_string(),
                "--format".to_string(),
                format.to_string(),
            ];
            for option in ["matchers", "baseline", "base"] {
                if let Some(value) = args.string(option) {
                    run.push(format!("--{option}"));
                    run.push(value.to_string());
                }
            }
            if args.flag("changed") {
                run.push("--changed".to_string());
            }
            run.extend(plans.iter().cloned());
            Ok(Self { program, args: run })
        }

        fn spawn(&self) -> Result<Child, String> {
            Command::new(&self.program)
                .args(&self.args)
                .env(RUN_MARKER, "1")
                .spawn()
                .map_err(|e| format!("the check could not be started: {e}"))
        }
    }

    /// A signal, as a message to the loop (through signal-hook's self-pipe).
    fn listen(signal: i32, tx: Sender<Msg>) -> Result<(), String> {
        let (mut read, write) =
            UnixStream::pair().map_err(|e| format!("a pipe for signal {signal}: {e}"))?;
        signal_hook::low_level::pipe::register(signal, write)
            .map_err(|e| format!("a handler for signal {signal}: {e}"))?;
        std::thread::spawn(move || {
            let mut byte = [0u8; 1];
            loop {
                match read.read(&mut byte) {
                    Ok(0) => break,
                    Ok(_) => {
                        if tx.send(Msg::Signal(signal)).is_err() {
                            break;
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(_) => break,
                }
            }
        });
        Ok(())
    }

    /// `handleCheck`'s watch: the first run, then `watchAndRerun`. `Ok`: the exit code; `Err`: a decline.
    pub fn watch(args: &Args, plans: &[String]) -> Result<u8, String> {
        let check = Check::new(args, plans)?;
        let rules = plans
            .iter()
            .map(|plan| {
                let given = rule_file_of(plan)?;
                Ok(RuleFile {
                    absolute: absolute(&given)?,
                    given,
                    plan: PathBuf::from(plan),
                    seen: None,
                    changed: false,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let (tx, rx) = channel();
        // Before the first run ends eess-ts has no SIGINT handler, and it never has one for
        // SIGTERM: both end it by the signal. They are caught here only to end the check with it.
        listen(SIGINT, tx.clone())?;
        listen(SIGTERM, tx.clone())?;
        let mut session = Session {
            check,
            rules,
            rx,
            tx,
            child: None,
            timer: None,
            pending: false,
            armed: false,
            watching: None,
            fence: std::env::var_os(FENCE).map(|file| Fence {
                file: PathBuf::from(file),
                wd: None,
                seen: None,
            }),
            said: 0,
        };
        session.watch()
    }

    struct Session {
        check: Check,
        rules: Vec<RuleFile>,
        rx: Receiver<Msg>,
        tx: Sender<Msg>,
        child: Option<Child>,
        /// The debounce: when it ends, and the change that names the cycle.
        timer: Option<(Instant, String)>,
        /// `_pendingRerun`.
        pending: bool,
        /// Whether SIGINT is eess-ts's handler's (exit 0) yet.
        armed: bool,
        watching: Option<Watching>,
        fence: Option<Fence>,
        /// How many times this watch has said `Watching for changes...`.
        said: usize,
    }

    /// The `FENCE` file, its watch, and its text as last read and not yet answered.
    struct Fence {
        file: PathBuf,
        wd: Option<i32>,
        seen: Option<String>,
    }

    /// What a counted event names.
    enum Counted {
        File(String),
        Rule(usize),
    }

    impl Session {
        fn watch(&mut self) -> Result<u8, String> {
            say("eess-ts — watching for changes\n\n")?;
            self.begin_run()?;
            while self.child.is_some() {
                if let Some(code) = self.turn()? {
                    return Ok(code);
                }
            }
            // eess-ts prints this line, then starts watching, before it reads any event; started
            // first here, so that a change made once the line is out is seen. Its watcher errors
            // come after the line (`console.error` in the `for await` that failed).
            let (mut watching, errors) = Watching::start(&self.rules, self.tx.clone())?;
            // Added last, so that the project's watches are numbered as without it.
            if let Some(fence) = self.fence.as_mut() {
                let wd = watching
                    .lp
                    .watches
                    .add(&fence.file, WatchMask::CLOSE_WRITE)
                    .map_err(|e| format!("watching {}: {e}", fence.file.display()))?;
                fence.wd = Some(wd.get_watch_descriptor_id());
            }
            self.watching = Some(watching);
            self.said += 1;
            say("\nWatching for changes...\n")?;
            for line in errors {
                complain(&line)?;
            }
            self.armed = true;
            loop {
                if let Some(code) = self.turn()? {
                    return Ok(code);
                }
            }
        }

        /// One turn of the loop. `Some`: the process ends with that code.
        fn turn(&mut self) -> Result<Option<u8>, String> {
            // Node's event loop ends when nothing is left to wait for: no run, no debounce, no watcher.
            if self.child.is_none()
                && self.timer.is_none()
                && self.watching.as_ref().is_some_and(|w| !w.alive())
            {
                return Ok(Some(0));
            }
            let mut wait = Duration::from_secs(3600);
            if let Some((due, _)) = &self.timer {
                wait = wait.min(due.saturating_duration_since(Instant::now()));
            }
            if self.child.is_some() {
                wait = wait.min(POLL);
            }
            match self.rx.recv_timeout(wait) {
                Ok(Msg::Events(batch)) => self.events(batch)?,
                Ok(Msg::Signal(signal)) => return self.signal(signal).map(Some),
                Ok(Msg::ReadFailed(error)) => {
                    return Err(format!("reading inotify's events: {error}"));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("the threads that listen for signals ended".to_string());
                }
            }
            if let Some(child) = self.child.as_mut()
                && let Some(status) = child
                    .try_wait()
                    .map_err(|e| format!("waiting for the check: {e}"))?
            {
                self.child = None;
                if let Some(code) = self.ended(status)? {
                    return Ok(Some(code));
                }
                if self.watching.is_some() {
                    if self.pending {
                        self.execute("(queued change)")?;
                    } else {
                        self.said += 1;
                        say("\nWatching for changes...\n")?;
                    }
                }
            }
            if self
                .timer
                .as_ref()
                .is_some_and(|(due, _)| Instant::now() >= *due)
                && let Some((_, trigger)) = self.timer.take()
            {
                if self.child.is_some() {
                    self.pending = true;
                } else {
                    self.execute(&trigger)?;
                }
            }
            if self.child.is_none() && self.timer.is_none() {
                self.answer_fence()?;
            }
            Ok(None)
        }

        /// `FENCE`'s answer, once nothing is left to run.
        fn answer_fence(&mut self) -> Result<(), String> {
            let Some(fence) = self.fence.as_mut() else {
                return Ok(());
            };
            let Some(seen) = fence.seen.take() else {
                return Ok(());
            };
            let mut answer = fence.file.clone().into_os_string();
            answer.push(".seen");
            let mut written = answer.clone();
            written.push(".tmp");
            std::fs::write(&written, format!("{seen} {}", self.said))
                .and_then(|()| std::fs::rename(&written, &answer))
                .map_err(|e| format!("answering {}: {e}", fence.file.display()))
        }

        fn events(&mut self, batch: Vec<Raw>) -> Result<(), String> {
            let Some(watching) = self.watching.as_mut() else {
                return Ok(());
            };
            let mut counted = Vec::new();
            for raw in batch {
                if let Some(fence) = self.fence.as_mut()
                    && fence.wd == Some(raw.wd)
                {
                    let text = std::fs::read_to_string(&fence.file)
                        .map_err(|e| format!("reading {}: {e}", fence.file.display()))?;
                    fence.seen = Some(text);
                    continue;
                }
                watching.dispatch(raw, &mut counted)?;
            }
            for event in counted {
                // `scheduler.schedule(name)`: the debounce starts again, named by this change.
                let name = match event {
                    Counted::File(name) => name,
                    Counted::Rule(i) => {
                        let Some(rule) = self.rules.get_mut(i) else {
                            continue;
                        };
                        rule.changed = true;
                        Path::new(&rule.given)
                            .file_name()
                            .map_or(rule.given.clone(), |n| n.to_string_lossy().into_owned())
                    }
                };
                self.timer = Some((Instant::now() + DEBOUNCE, name));
            }
            Ok(())
        }

        /// `executeRun(trigger)`.
        fn execute(&mut self, trigger: &str) -> Result<(), String> {
            if let Some(rule) = self
                .rules
                .iter()
                .find(|r| r.changed && plan_state(&r.plan) == r.seen)
            {
                return Err(format!(
                    "the rule file {} changed and its plan {} was not recorded again: this program judges the plan, not the rule file (finding 3900)",
                    rule.given,
                    rule.plan.display()
                ));
            }
            self.pending = false;
            say(&format!("\x1B[2J\x1B[HChange detected: {trigger}\n\n"))?;
            self.begin_run()
        }

        fn begin_run(&mut self) -> Result<(), String> {
            for rule in &mut self.rules {
                rule.seen = plan_state(&rule.plan);
                rule.changed = false;
            }
            self.child = Some(self.check.spawn()?);
            Ok(())
        }

        /// A check ended. `Some`: the watch ends with that code.
        fn ended(&mut self, status: ExitStatus) -> Result<Option<u8>, String> {
            match (status.code(), status.signal()) {
                // A report: eess-ts ignores what the run's exit code would be.
                (Some(0 | 1), _) => Ok(None),
                // The check declined (it said why): the watch ends with it.
                (Some(2), _) => Ok(Some(2)),
                (_, Some(signal)) if signal == SIGINT || signal == SIGTERM => {
                    // A terminal's Ctrl-C reaches this process too: wait for it.
                    let until = Instant::now() + GRACE;
                    while let Some(left) = until.checked_duration_since(Instant::now()) {
                        match self.rx.recv_timeout(left) {
                            Ok(Msg::Signal(own)) => return self.signal(own).map(Some),
                            Ok(Msg::Events(batch)) => self.events(batch)?,
                            Ok(Msg::ReadFailed(error)) => {
                                return Err(format!("reading inotify's events: {error}"));
                            }
                            Err(_) => break,
                        }
                    }
                    Err(format!("the check was ended by signal {signal}"))
                }
                (code, signal) => Err(format!(
                    "the check ended with {}",
                    code.map_or_else(
                        || format!("signal {}", signal.unwrap_or_default()),
                        |c| format!("exit code {c}")
                    )
                )),
            }
        }

        /// SIGINT after the first run is eess-ts's handler: exit 0, nothing printed. Any other
        /// signal ends this process by that signal, as it ends eess-ts.
        fn signal(&mut self, signal: i32) -> Result<u8, String> {
            if let Some(mut child) = self.child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            if signal == SIGINT && self.armed {
                return Ok(0);
            }
            let _ = std::io::stdout().flush();
            signal_hook::low_level::emulate_default_handler(signal)
                .map_err(|e| format!("ending by signal {signal}: {e}"))?;
            Ok(u8::try_from(128 + signal).unwrap_or(1))
        }
    }

    /// What one libuv `uv_fs_event_t` does with an event on its watch.
    #[derive(Clone)]
    enum Callback {
        /// The recursive watcher's watch of a folder (`#onFolderEvent`).
        Folder(usize, PathBuf),
        /// Its watch of a symbolic link (`'rename'` of the link).
        Link(usize, PathBuf),
        /// Its watch of a root that is a file (`#watchRootFile`).
        RootFile(usize, PathBuf),
        /// A rule file's folder's `fs/promises.watch(dirname(file))`: an event of the file's name
        /// counts.
        Rule(usize, OsString),
    }

    struct Handle {
        callback: Callback,
        wd: i32,
        open: bool,
    }

    /// libuv's watcher list of one watch descriptor: the path it was first added by (a nameless
    /// event is named by that path's basename), and its handles in order.
    struct List {
        wd: WatchDescriptor,
        path: PathBuf,
        handles: Vec<usize>,
    }

    /// libuv's inotify side: one inotify instance, a watcher list per watch descriptor.
    struct Loop {
        watches: Watches,
        lists: HashMap<i32, List>,
        handles: Vec<Handle>,
        /// The list whose handles an event is being given to: emptied, it is freed after.
        iterating: Option<i32>,
    }

    impl Loop {
        /// `uv_fs_event_start`.
        fn start(&mut self, path: &Path, callback: Callback) -> std::io::Result<usize> {
            let wd = self.watches.add(path, mask())?;
            let id = wd.get_watch_descriptor_id();
            let handle = self.handles.len();
            self.handles.push(Handle {
                callback,
                wd: id,
                open: true,
            });
            self.lists
                .entry(id)
                .or_insert_with(|| List {
                    wd,
                    path: path.to_path_buf(),
                    handles: Vec::new(),
                })
                .handles
                .push(handle);
            Ok(handle)
        }

        /// `uv_fs_event_stop`.
        fn stop(&mut self, handle: usize) {
            let Some(h) = self.handles.get_mut(handle).filter(|h| h.open) else {
                return;
            };
            h.open = false;
            let id = h.wd;
            if let Some(list) = self.lists.get_mut(&id) {
                list.handles.retain(|other| *other != handle);
                if list.handles.is_empty() && self.iterating != Some(id) {
                    self.free(id);
                }
            }
        }

        fn free(&mut self, id: i32) {
            if let Some(list) = self.lists.remove(&id) {
                // Gone already when the kernel removed it (`IN_IGNORED`): libuv ignores that too.
                let _ = self.watches.remove(list.wd);
            }
        }

        fn open_handles(&self) -> usize {
            self.handles.iter().filter(|h| h.open).count()
        }
    }

    /// The watchers `watchAndRerun` starts.
    struct Watching {
        lp: Loop,
        trees: Vec<Tree>,
    }

    impl Watching {
        /// The watches of `watchDirs` and of the rule files, in eess-ts's order, and for each that
        /// failed to start, `Watcher error on <label>: <message>`.
        fn start(rules: &[RuleFile], tx: Sender<Msg>) -> Result<(Self, Vec<String>), String> {
            let mut inotify = Inotify::init().map_err(|e| format!("inotify: {e}"))?;
            let watches = inotify.watches();
            std::thread::spawn(move || {
                // libuv reads 4096 bytes at a time.
                let mut buffer = [0u8; 4096];
                loop {
                    let batch = match inotify.read_events_blocking(&mut buffer) {
                        Ok(events) => events
                            .map(|e| Raw {
                                wd: e.wd.get_watch_descriptor_id(),
                                mask: e.mask,
                                name: e.name.map(OsStr::to_os_string),
                            })
                            .collect(),
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(e) => {
                            let _ = tx.send(Msg::ReadFailed(e.to_string()));
                            break;
                        }
                    };
                    if tx.send(Msg::Events(batch)).is_err() {
                        break;
                    }
                }
            });
            let mut watching = Watching {
                lp: Loop {
                    watches,
                    lists: HashMap::new(),
                    handles: Vec::new(),
                    iterating: None,
                },
                trees: Vec::new(),
            };
            let mut errors = Vec::new();
            for dir in WATCH_DIRS {
                let index = watching.trees.len();
                let mut tree = Tree::new(index, absolute(dir)?);
                match tree.start(&mut watching.lp) {
                    Ok(()) => {}
                    Err(Thrown::Message(message)) => {
                        errors.push(format!("Watcher error on {dir}: {message}"))
                    }
                    Err(Thrown::Unsayable(reason)) => return Err(reason),
                }
                watching.trees.push(tree);
            }
            for (i, rule) in rules.iter().enumerate() {
                // The folder, not the file: an editor's atomic save renames a new file over it, and
                // a watch of the file stays on the replaced one (eess bug 0676).
                let folder = rule.absolute.parent().unwrap_or(&rule.absolute);
                let name = rule.absolute.file_name().unwrap_or_default().to_os_string();
                if let Err(error) = watching.lp.start(folder, Callback::Rule(i, name)) {
                    let message = uv_message(&error, "watch", folder)?;
                    errors.push(format!("Watcher error on {}: {message}", rule.given));
                }
            }
            Ok((watching, errors))
        }

        /// Whether a watcher is left: a handle libuv still holds (a rule file's stays after the
        /// kernel dropped its watch, as libuv's does).
        fn alive(&self) -> bool {
            self.lp.open_handles() > 0
        }

        /// One inotify event, as libuv gives it to each handle on its watch descriptor and as each
        /// handle's callback passes it on. Each callback is one turn of Node's loop: of what it emits,
        /// eess's `for await` sees only the first.
        fn dispatch(&mut self, raw: Raw, counted: &mut Vec<Counted>) -> Result<(), String> {
            if raw.mask.contains(EventMask::Q_OVERFLOW) {
                return Err(
                    "the kernel's inotify queue overflowed: which events eess-ts would have seen is unknowable"
                        .to_string(),
                );
            }
            // A stale event: no handle is left on its watch.
            let Some(list) = self.lp.lists.get(&raw.wd) else {
                return Ok(());
            };
            let name = raw.name.unwrap_or_else(|| {
                list.path
                    .file_name()
                    .map(OsStr::to_os_string)
                    .unwrap_or_default()
            });
            let handles = list.handles.clone();
            self.lp.iterating = Some(raw.wd);
            let mut result = Ok(());
            for handle in handles {
                let Some(callback) = self
                    .lp
                    .handles
                    .get(handle)
                    .filter(|h| h.open)
                    .map(|h| h.callback.clone())
                else {
                    continue;
                };
                let mut emits = Vec::new();
                let tree_of = match &callback {
                    Callback::Folder(t, _) | Callback::Link(t, _) | Callback::RootFile(t, _) => {
                        Some(*t)
                    }
                    Callback::Rule(..) => None,
                };
                let (trees, lp) = (&mut self.trees, &mut self.lp);
                let done = match callback {
                    Callback::Rule(i, file) => {
                        if name == file {
                            counted.push(Counted::Rule(i));
                        }
                        Ok(())
                    }
                    Callback::Folder(t, folder) => trees.get_mut(t).map_or(Ok(()), |tree| {
                        tree.on_folder_event(lp, &folder, &name, &mut emits)
                    }),
                    Callback::Link(t, file) => {
                        if let Some(tree) = trees.get(t) {
                            tree.emit(&mut emits, &file);
                        }
                        Ok(())
                    }
                    Callback::RootFile(t, file) => trees.get_mut(t).map_or(Ok(()), |tree| {
                        tree.on_root_file_event(lp, &file, &mut emits)
                    }),
                };
                if let Err(thrown) = done {
                    let reason = match thrown {
                        Thrown::Message(message) | Thrown::Unsayable(message) => message,
                    };
                    result = Err(format!(
                        "eess-ts's watcher throws while it handles a file event ({reason}), which ends eess-ts with Node's stack trace"
                    ));
                    break;
                }
                // The consumer: `event.filename && (watchedFileRe.test(event.filename) ||
                // folderCameOrWent(…))`.
                if let Some(first) = emits.into_iter().next()
                    && (is_ts_file(&first)
                        || tree_of
                            .and_then(|t| self.trees.get_mut(t))
                            .is_some_and(|tree| tree.folder_came_or_went(&first)))
                {
                    counted.push(Counted::File(first));
                }
            }
            self.lp.iterating = None;
            if self
                .lp
                .lists
                .get(&raw.wd)
                .is_some_and(|l| l.handles.is_empty())
            {
                self.lp.free(raw.wd);
            }
            result
        }
    }

    /// What `lstat` or a directory entry says a path is.
    #[derive(Clone, Copy)]
    enum Kind {
        Link,
        Dir,
        Other,
    }

    fn kind_of(file_type: std::fs::FileType) -> Kind {
        if file_type.is_symlink() {
            Kind::Link
        } else if file_type.is_dir() {
            Kind::Dir
        } else {
            Kind::Other
        }
    }

    /// `lstatSync(file, { throwIfNoEntry: false })`: nothing for ENOENT alone.
    fn lstat(file: &Path) -> Result<Option<Kind>, Thrown> {
        match std::fs::symlink_metadata(file) {
            Ok(meta) => Ok(Some(kind_of(meta.file_type()))),
            Err(e) if e.raw_os_error() == Some(ENOENT) => Ok(None),
            Err(e) => Err(thrown(&e, "lstat", file)),
        }
    }

    /// `statSync(file, { throwIfNoEntry: false })`: nothing for ENOENT and ENOTDIR (measured).
    fn stat(file: &Path) -> Result<Option<std::fs::Metadata>, Thrown> {
        match std::fs::metadata(file) {
            Ok(meta) => Ok(Some(meta)),
            Err(e) if matches!(e.raw_os_error(), Some(ENOENT | ENOTDIR)) => Ok(None),
            Err(e) => Err(thrown(&e, "stat", file)),
        }
    }

    /// `foldersUnder(root)`: every folder under `root` (a symbolic link to one is not followed), by
    /// its path relative to it; nothing where it cannot be read.
    fn folders_under(root: &Path) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut stack = vec![PathBuf::new()];
        while let Some(under) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(root.join(&under)) else {
                continue;
            };
            for entry in entries.flatten() {
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    let rel = under.join(entry.file_name());
                    found.push(rel.clone());
                    stack.push(rel);
                }
            }
        }
        found
    }

    /// `readdirSync(folder, { withFileTypes: true })`: libuv's `scandir`, sorted by `strcmp`.
    fn read_dir(folder: &Path) -> std::io::Result<Vec<(OsString, Kind)>> {
        let mut listed = Vec::new();
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            listed.push((entry.file_name(), kind_of(entry.file_type()?)));
        }
        listed.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        Ok(listed)
    }

    /// Node's `FSWatcher` of `internal/fs/recursive_watch` (the non-native recursive watcher on
    /// Linux): one watch per folder and per symbolic link, the entries it knows, and the events it
    /// emits for what it finds.
    struct Tree {
        index: usize,
        root: PathBuf,
        /// The folders under the root the watch knows, by their paths relative to it (eess's
        /// `foldersUnder`, kept up to date by [`Tree::folder_came_or_went`]).
        folders: HashSet<PathBuf>,
        closed: bool,
        entries: HashSet<PathBuf>,
        watchers: HashMap<PathBuf, usize>,
        links: HashSet<PathBuf>,
    }

    impl Tree {
        fn new(index: usize, root: PathBuf) -> Self {
            let folders = folders_under(&root).into_iter().collect();
            Self {
                index,
                root,
                folders,
                closed: false,
                entries: HashSet::new(),
                watchers: HashMap::new(),
                links: HashSet::new(),
            }
        }

        /// `[kFSWatchStart]`: a failure closes the watcher and is thrown.
        fn start(&mut self, lp: &mut Loop) -> Result<(), Thrown> {
            let root = self.root.clone();
            let started = match std::fs::metadata(&root) {
                Err(e) => Err(thrown(&e, "stat", &root)),
                Ok(meta) if meta.is_dir() => self.scan_folder(lp, &root, true, &mut Vec::new()),
                Ok(_) => self.watch_root_file(lp, &root),
            };
            if started.is_err() {
                self.close(lp);
            }
            started
        }

        fn close(&mut self, lp: &mut Loop) {
            if self.closed {
                return;
            }
            self.closed = true;
            for (_, handle) in self.watchers.drain() {
                lp.stop(handle);
            }
            self.entries.clear();
            self.links.clear();
        }

        /// `folderCameOrWent(root, name, folders)`: whether `name` (relative to the root) is a folder
        /// now, or was one the watch knew (eess bug 0676: Node reports a folder moved in, out or
        /// within by its own name, which no file pattern matches, and drops the events of the files
        /// a moved-in folder brings).
        fn folder_came_or_went(&mut self, name: &str) -> bool {
            let at = self.root.join(name);
            if at.is_dir() {
                self.folders.insert(PathBuf::from(name));
                for rel in folders_under(&at) {
                    self.folders.insert(Path::new(name).join(rel));
                }
                return true;
            }
            if !self.folders.contains(Path::new(name)) {
                return false;
            }
            self.folders
                .retain(|known| !known.starts_with(Path::new(name)));
            true
        }

        /// `#emit(eventType, file)`: the file relative to the root.
        fn emit(&self, emits: &mut Vec<String>, file: &Path) {
            let relative = file
                .strip_prefix(&self.root)
                .map(|r| r.to_string_lossy().into_owned())
                .unwrap_or_else(|_| file.to_string_lossy().into_owned());
            emits.push(relative);
        }

        fn forget(&mut self, lp: &mut Loop, file: &Path) {
            if let Some(handle) = self.watchers.remove(file) {
                lp.stop(handle);
            }
            self.entries.remove(file);
            self.links.remove(file);
            let children: Vec<PathBuf> = self
                .entries
                .iter()
                .filter(|e| e.starts_with(file) && e.as_path() != file)
                .cloned()
                .collect();
            for child in children {
                self.entries.remove(&child);
                self.links.remove(&child);
                if let Some(handle) = self.watchers.remove(&child) {
                    lp.stop(handle);
                }
            }
        }

        /// `#watch(file, onChange)`: `false` for a file gone before it could be watched.
        fn watch(
            &mut self,
            lp: &mut Loop,
            file: &Path,
            callback: Callback,
        ) -> Result<bool, Thrown> {
            if self.closed {
                return Ok(false);
            }
            if self.watchers.contains_key(file) {
                return Ok(true);
            }
            match lp.start(file, callback) {
                Ok(handle) => {
                    self.watchers.insert(file.to_path_buf(), handle);
                    Ok(true)
                }
                Err(e) if e.raw_os_error() == Some(ENOENT) && file != self.root => Ok(false),
                Err(e) => Err(thrown(&e, "watch", file)),
            }
        }

        /// `#scanFolder(folder, initial)`.
        fn scan_folder(
            &mut self,
            lp: &mut Loop,
            folder: &Path,
            initial: bool,
            emits: &mut Vec<String>,
        ) -> Result<(), Thrown> {
            let callback = Callback::Folder(self.index, folder.to_path_buf());
            if !self.watch(lp, folder, callback)? {
                self.forget(lp, folder);
                return Ok(());
            }
            let listed = match read_dir(folder) {
                Ok(listed) => listed,
                Err(e) if matches!(e.raw_os_error(), Some(ENOENT | ENOTDIR)) => {
                    if folder == self.root && initial {
                        return Err(thrown(&e, "scandir", folder));
                    }
                    if !initial && !self.closed {
                        self.emit(emits, folder);
                    }
                    self.forget(lp, folder);
                    return Ok(());
                }
                // `this.emit('error', error)` with no listener: thrown.
                Err(e) => return Err(thrown(&e, "scandir", folder)),
            };
            for (name, kind) in listed {
                if self.closed {
                    break;
                }
                let file = folder.join(&name);
                if !self.entries.contains(&file) {
                    self.add_entry(lp, &file, kind, initial, emits)?;
                }
            }
            Ok(())
        }

        /// `#addEntry(file, entry, initial)`.
        fn add_entry(
            &mut self,
            lp: &mut Loop,
            file: &Path,
            kind: Kind,
            initial: bool,
            emits: &mut Vec<String>,
        ) -> Result<(), Thrown> {
            self.entries.insert(file.to_path_buf());
            if !initial {
                self.emit(emits, file);
            }
            match kind {
                Kind::Link => {
                    self.links.insert(file.to_path_buf());
                    let callback = Callback::Link(self.index, file.to_path_buf());
                    if !self.watch(lp, file, callback)? {
                        self.forget(lp, file);
                    }
                }
                Kind::Dir => self.scan_folder(lp, file, initial, emits)?,
                // On Linux a folder's watch reports its entries.
                Kind::Other => {}
            }
            Ok(())
        }

        /// `#onFolderEvent(folder, filename)`.
        fn on_folder_event(
            &mut self,
            lp: &mut Loop,
            folder: &Path,
            filename: &OsStr,
            emits: &mut Vec<String>,
        ) -> Result<(), Thrown> {
            if self.closed {
                return Ok(());
            }
            let file = folder.join(filename);
            if !self.entries.contains(&file) {
                match lstat(&file)? {
                    Some(kind) => self.add_entry(lp, &file, kind, false, emits)?,
                    None => {
                        if folder == self.root && stat(folder)?.is_none() {
                            self.emit(emits, folder);
                            self.forget(lp, folder);
                        }
                    }
                }
                return Ok(());
            }
            self.on_entry_event(lp, &file, emits)
        }

        /// `#onEntryEvent(file)`.
        fn on_entry_event(
            &mut self,
            lp: &mut Loop,
            file: &Path,
            emits: &mut Vec<String>,
        ) -> Result<(), Thrown> {
            if self.closed {
                return Ok(());
            }
            match stat(file)? {
                None => {
                    self.emit(emits, file);
                    self.forget(lp, file);
                }
                Some(_) if self.links.contains(file) => self.emit(emits, file),
                Some(meta) if meta.is_dir() => self.scan_folder(lp, file, false, emits)?,
                Some(_) => self.emit(emits, file),
            }
            Ok(())
        }

        /// `#watchRootFile(file)`.
        fn watch_root_file(&mut self, lp: &mut Loop, file: &Path) -> Result<(), Thrown> {
            self.entries.insert(file.to_path_buf());
            let callback = Callback::RootFile(self.index, file.to_path_buf());
            if !self.watch(lp, file, callback)? {
                self.forget(lp, file);
            }
            Ok(())
        }

        /// The callback `#watchRootFile` gives its watch.
        fn on_root_file_event(
            &mut self,
            lp: &mut Loop,
            file: &Path,
            emits: &mut Vec<String>,
        ) -> Result<(), Thrown> {
            if self.closed {
                return Ok(());
            }
            if stat(file)?.is_none() {
                self.emit(emits, file);
                self.forget(lp, file);
            } else {
                // `this.emit('change', 'change', pathBasename(file))`
                emits.push(
                    file.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                );
            }
            Ok(())
        }
    }

    #[cfg(test)]
    mod tests {
        use super::Tree;

        /// A folder moved into, out of or within the watched folder is a change, by its own name,
        /// as eess's fixed watch reads it (finding 6096, eess bug 0676); a file of another kind is
        /// not, and a name that was never a folder is not when it goes.
        #[test]
        fn a_folder_that_came_or_went_is_a_change() {
            let root =
                std::env::temp_dir().join(format!("eess-watch-folders-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("infra/deep")).unwrap();
            std::fs::write(root.join("notes.md"), "x").unwrap();
            let mut tree = Tree::new(0, root.clone());
            // Moved out: gone, and known.
            std::fs::rename(root.join("infra"), root.with_extension("out")).unwrap();
            assert!(tree.folder_came_or_went("infra"));
            assert!(
                !tree.folder_came_or_went("infra/deep"),
                "forgotten with its folder"
            );
            // Moved in: a folder now, its folders known after.
            std::fs::rename(root.with_extension("out"), root.join("sub2")).unwrap();
            assert!(tree.folder_came_or_went("sub2"));
            std::fs::remove_dir_all(root.join("sub2")).unwrap();
            assert!(tree.folder_came_or_went("sub2/deep"));
            // A file is not a folder, before or after it goes.
            assert!(!tree.folder_came_or_went("notes.md"));
            std::fs::remove_file(root.join("notes.md")).unwrap();
            assert!(!tree.folder_came_or_went("notes.md"));
            let _ = std::fs::remove_dir_all(&root);
        }
    }
}
