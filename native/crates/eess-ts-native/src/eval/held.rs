//! For this folder's tests: `modules(p)` with the steps after it, judged over a project held in memory.
use eess_kernel::Invocation;
use serde_json::{Value, json};

use crate::serve::Link;

/// The project a test holds, its files as paths and texts.
pub(super) struct Held<'a> {
    /// Whether the disk is beneath the texts.
    pub on_disk: bool,
    pub root: &'a str,
    pub options: &'a Value,
    pub files: Vec<(String, &'a str)>,
}

impl<'a> Held<'a> {
    /// `files` in the folder `/p`, with no disk beneath them and `options` of a tsconfig.
    pub(super) fn in_memory(files: &[(&str, &'a str)], options: &'a Value) -> Held<'a> {
        let files = files.iter();
        Held {
            on_disk: false,
            root: "/p",
            options,
            files: files
                .map(|(path, text)| (path.to_string(), *text))
                .collect(),
        }
    }

    /// The findings of `modules(p)` with `steps`; `host` answers what a function of the caller's is asked.
    pub(super) fn found(
        &self,
        steps: Vec<Value>,
        host: impl FnMut(String) -> Result<String, String>,
    ) -> Vec<Value> {
        let said = self.answered("modules", steps, host);
        assert_eq!(said["judged"], true, "{said}");
        said["receipt"]["violations"].as_array().unwrap().clone()
    }

    /// What is answered for a rule that `head` begins, whole.
    pub(super) fn answered(
        &self,
        head: &str,
        steps: Vec<Value>,
        host: impl FnMut(String) -> Result<String, String>,
    ) -> Value {
        self.answered_as(("t/held", None), head, steps, host)
    }

    /// [`Held::answered`], of a rule with the id `id`, and as `terminal` answers where one is named.
    pub(super) fn answered_as(
        &self,
        named: (&str, Option<&str>),
        head: &str,
        steps: Vec<Value>,
        host: impl FnMut(String) -> Result<String, String>,
    ) -> Value {
        self.answered_with(named, (head, None), steps, host)
    }

    /// The same, of a rule whose head takes `more` after the project.
    pub(super) fn answered_with(
        &self,
        (id, terminal): (&str, Option<&str>),
        (head, more): (&str, Option<Value>),
        steps: Vec<Value>,
        mut host: impl FnMut(String) -> Result<String, String>,
    ) -> Value {
        let mut args = vec![json!({ "held": { "id": 1, "version": 1 } })];
        args.extend(more);
        let files = self.files.iter();
        let files: Vec<Value> = files
            .map(|(path, text)| json!({ "path": path, "text": text }))
            .collect();
        let mut chain = vec![json!({ "name": head, "from": "@nielspeter/eess-ts", "args": args })];
        chain.extend(steps);
        let config = format!("{}/tsconfig.json", self.root);
        Link::new(Invocation::at("/")).answer_with(
            &json!({
                "id": id,
                "collect": true,
                "terminal": terminal,
                "plan": { "chain": chain },
                "heldProjects": [{ "id": 1, "version": 1, "tsConfigPath": config, "options": self.options, "disk": self.on_disk, "files": files }],
            }),
            Some(&mut host),
        )
    }
}

/// A step of a chain.
pub(super) fn step(name: &str, args: &Value) -> Value {
    json!({ "name": name, "args": args })
}
