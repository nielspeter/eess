//! What a run reads of the process that runs it, handed to it as a value (finding 4153).
//!
//! A command line is its own process, so it may read its working directory and environment. A
//! library is in its host's process, where neither is the engine's to read: a host (Node, Python)
//! names the directory a request is judged in. So the engines never ask the process: a command
//! line makes an [`Invocation`] of its process once, in `main` ([`Invocation::of_process`], the only
//! function here that reads the process), and a binding makes one from the request
//! ([`Invocation::at`]).
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Invocation {
    /// The working directory: what `process.cwd()` answers, and what a relative path is read from.
    pub cwd: String,
    /// The environment variables the run is given (`process.env`).
    pub env: BTreeMap<String, String>,
    /// Whether standard output is a terminal (`process.stdout.isTTY`).
    pub stdout_is_terminal: bool,
}

impl Invocation {
    /// This process: its working directory, its environment (a variable whose name or value is
    /// not Unicode is left out, as no engine reads one), and whether its stdout is a terminal.
    pub fn of_process() -> Self {
        use std::io::IsTerminal;
        Self {
            cwd: std::env::current_dir()
                .map(|d| d.to_string_lossy().into_owned())
                .unwrap_or_else(|_| "/".to_string()),
            env: std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
                .collect(),
            stdout_is_terminal: std::io::stdout().is_terminal(),
        }
    }

    /// A run in `cwd`, with no environment variable set and no terminal.
    pub fn at(cwd: impl Into<String>) -> Self {
        Self {
            cwd: cwd.into(),
            ..Self::default()
        }
    }

    /// The variable `name`, when it is set.
    pub fn var(&self, name: &str) -> Option<&str> {
        self.env.get(name).map(String::as_str)
    }

    /// `path` as read from the working directory: itself when absolute.
    pub fn path(&self, path: &str) -> std::path::PathBuf {
        std::path::Path::new(&self.cwd).join(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_path_is_read_from_the_working_directory_and_an_absolute_one_as_given() {
        let run = Invocation::at("/w/x");
        assert_eq!(run.path("a/b.json"), std::path::Path::new("/w/x/a/b.json"));
        assert_eq!(run.path("/abs/c.json"), std::path::Path::new("/abs/c.json"));
        assert_eq!(run.var("CI"), None);
    }

    /// A variable set is read back; this process's invocation is in its working directory.
    #[test]
    fn a_variable_is_read_and_the_process_is_where_it_runs() {
        let mut run = Invocation::at("/w");
        run.env.insert("CI".into(), "true".into());
        assert_eq!(run.var("CI"), Some("true"));
        let here = Invocation::of_process();
        assert_eq!(
            Some(std::path::PathBuf::from(&here.cwd)),
            std::env::current_dir().ok()
        );
        assert!(here.env.contains_key("PATH"));
    }

    /// The run's environment gives the workspace to its session; one that is empty gives none.
    #[test]
    fn a_session_reads_the_workspace_of_its_run() {
        let mut run = Invocation::at("/repo/service");
        assert_eq!(crate::Session::for_invocation(&run).workspace, None);
        run.env
            .insert("GITHUB_WORKSPACE".to_string(), String::new());
        assert_eq!(crate::Session::for_invocation(&run).workspace, None);
        run.env
            .insert("GITHUB_WORKSPACE".to_string(), "/repo".to_string());
        assert_eq!(
            crate::Session::for_invocation(&run).workspace.as_deref(),
            Some("/repo")
        );
    }
}
