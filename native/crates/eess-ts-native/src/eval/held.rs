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

impl Held<'_> {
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
        mut host: impl FnMut(String) -> Result<String, String>,
    ) -> Value {
        let files = self.files.iter();
        let files: Vec<Value> = files
            .map(|(path, text)| json!({ "path": path, "text": text }))
            .collect();
        let mut chain = vec![
            json!({ "name": head, "from": "@nielspeter/eess-ts", "args": [{ "held": { "id": 1, "version": 1 } }] }),
        ];
        chain.extend(steps);
        let config = format!("{}/tsconfig.json", self.root);
        Link::new(Invocation::at("/")).answer_with(
            &json!({
                "id": "t/held",
                "collect": true,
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
