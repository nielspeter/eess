//! The command line's TypeScript checker: a host process that answers the type reads of a rule
//! (decision 4344, findings 4680 and 4682) where no adopter's process calls the engine. Named by
//! the command line's own `EESS_TS_CHECKER` (read by `main`, never a host's: a host answers type
//! reads itself), a command line (split on whitespace, no shell), started on the first rule
//! that reads a type and kept for the run. It is handed each request as eess-ts's own host is
//! (`eess-plan/1`, `eess-ts-host-call`), one JSON line in and one JSON line out, each element by
//! its span ([`crate::host_view::Sent::spans`]): it holds no views. With no such command, a rule
//! that reads a type is declined by name, as before (`… needs the type checker`).
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use crate::{eval, host_view, loading, project, rest};

/// The variable that names the checker's command line.
pub const CHECKER: &str = "EESS_TS_CHECKER";

/// The checker's process, once started, and what it was handed.
pub struct Checker {
    command: String,
    cwd: String,
    process: Option<Process>,
    sent: host_view::Sent,
}

struct Process {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Checker {
    /// The checker a command line names, if any, run in `cwd`: not started until a rule asks it.
    pub fn of(command: Option<&str>, cwd: &str) -> Option<Checker> {
        let command = command?.trim();
        (!command.is_empty()).then(|| Checker {
            command: command.to_string(),
            cwd: cwd.to_string(),
            process: None,
            sent: host_view::Sent::spans(),
        })
    }

    fn started(&mut self) -> Result<&mut Process, String> {
        if self.process.is_none() {
            let mut words = self.command.split_whitespace();
            let program = words
                .next()
                .ok_or_else(|| format!("{CHECKER} names no command"))?;
            let mut child = Command::new(program)
                .args(words)
                .current_dir(&self.cwd)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn()
                .map_err(|e| format!("TypeScript's checker ({CHECKER}) did not start: {e}"))?;
            let stdin = child
                .stdin
                .take()
                .ok_or("TypeScript's checker has no input")?;
            let stdout = BufReader::new(
                child
                    .stdout
                    .take()
                    .ok_or("TypeScript's checker has no output")?,
            );
            self.process = Some(Process {
                child,
                stdin,
                stdout,
            });
        }
        self.process
            .as_mut()
            .ok_or_else(|| "TypeScript's checker did not start".to_string())
    }

    /// One request, one answer: a line each.
    fn call(&mut self, request: &str) -> Result<String, String> {
        let process = self.started()?;
        let lost = |e: std::io::Error| format!("TypeScript's checker ({CHECKER}) is gone: {e}");
        process.stdin.write_all(request.as_bytes()).map_err(lost)?;
        process.stdin.write_all(b"\n").map_err(lost)?;
        process.stdin.flush().map_err(lost)?;
        let mut line = String::new();
        let read = process.stdout.read_line(&mut line).map_err(lost)?;
        if read == 0 {
            return Err(format!(
                "TypeScript's checker ({CHECKER}) ended without an answer"
            ));
        }
        Ok(line.trim_end().to_string())
    }

    /// The checker, its later requests' projects named relative to `cwd` (its process stays where it
    /// started): one checker for the rules of several working directories (the conformance runner).
    pub fn named_from(&mut self, cwd: &str) -> &mut Checker {
        cwd.clone_into(&mut self.cwd);
        self
    }

    /// One request, as JSON, and the checker's answer: for a caller that names the elements itself,
    /// as an elements call's host does (`elements_only::judge_with`; the conformance runners).
    pub fn ask(&mut self, request: &serde_json::Value) -> Result<serde_json::Value, String> {
        let line = self.call(&request.to_string())?;
        serde_json::from_str(&line)
            .map_err(|e| format!("TypeScript's checker ({CHECKER}) answered other than JSON: {e}"))
    }

    /// Asks the checker what the rule reads of types, before it is judged; `Err` is the rule's
    /// decline.
    pub fn answer(
        &mut self,
        rule: &eval::Rule,
        project: &project::Project,
        world: &rest::World,
        unused: &HashMap<String, Vec<(String, u32)>>,
    ) -> Result<(), String> {
        let texts: HashMap<&str, &str> = project
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.facts.source.as_str()))
            .collect();
        let source = |path: &str| texts.get(path).map(ToString::to_string);
        let named = host_view::project_field(
            &loading::key_value(eval::project_key(rule)),
            &self.cwd.clone(),
        );
        let mut sent = std::mem::take(&mut self.sent);
        let mut host = |request: String| self.call(&request);
        let mut ask = host_view::Asking {
            host: &mut host,
            source: &source,
            sent: &mut sent,
            project: named,
            own_nodes: false,
        };
        let asked = crate::serve::selection_answered(rule, project, world, unused, &mut ask)
            .and_then(|calls| host_view::answer(rule, &calls, &mut ask));
        self.sent = sent;
        let _ = rule.hosted.set(asked?);
        Ok(())
    }
}

impl Drop for Checker {
    fn drop(&mut self) {
        if let Some(mut process) = self.process.take() {
            // Its input closed, the checker ends; it is waited for, not left behind.
            drop(process.stdin);
            let _ = process.child.wait();
        }
    }
}
