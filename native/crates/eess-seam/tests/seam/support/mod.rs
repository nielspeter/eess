//! What the seam's integration tests share: the plan schema's validator, and small projects on disk
//! for requests that read files.
pub mod schema;

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// A fresh directory under the system's temporary folder, named for the test and this process.
pub fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("eess-seam-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::canonicalize(&dir).unwrap()
}

/// A TypeScript project of `files` files under `dir`, strict or not.
pub fn ts_project(dir: &Path, files: usize, strict: bool) {
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("tsconfig.json"),
        json!({ "compilerOptions": { "strict": strict }, "include": ["src"] }).to_string(),
    )
    .unwrap();
    for i in 0..files {
        std::fs::write(
            dir.join("src").join(format!("f{i}.ts")),
            format!("export const x{i} = {i}\n"),
        )
        .unwrap();
    }
}

/// A rule's plan: the project's tsconfig requires `strict`.
pub fn strict_plan() -> Value {
    json!({ "chain": [
        { "name": "tsconfig", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] }] },
        { "name": "requires", "args": [{ "strict": true }] },
    ] })
}

/// The envelope of `eess-plan/1` around `body`.
pub fn request(dialect: &str, op: &str, cwd: Option<&Path>, body: Value) -> Value {
    let mut r = json!({ "version": "eess-plan/1", "dialect": dialect, "op": op });
    if let Some(cwd) = cwd {
        r["cwd"] = json!(cwd.to_string_lossy());
    }
    if let Value::Object(fields) = body {
        for (k, v) in fields {
            r[k] = v;
        }
    }
    r
}

/// An answer with its timings blanked: `"ms":<number>` inside the judged text, and the stage timings
/// a command writes to stderr (`[eess-md-native documents]       0 ms  walk`), whose numbers differ
/// between two runs of one request when the machine is loaded.
pub fn blank(answer: &str) -> String {
    let mut out = String::new();
    let mut rest = answer;
    while let Some(i) = rest.find("\\\"ms\\\":") {
        let (head, tail) = rest.split_at(i + "\\\"ms\\\":".len());
        out.push_str(head);
        out.push('0');
        rest = match tail.strip_prefix('{') {
            // `"ms":{…}`: a run's timings by stage.
            Some(inner) => inner.split_once('}').map_or("", |(_, after)| after),
            None => tail.trim_start_matches(|c: char| c.is_ascii_digit() || ".eE+-".contains(c)),
        };
    }
    out.push_str(rest);
    blank_stage_timings(&out)
}

/// `<spaces><digits> ms` becomes ` 0 ms`: the right-aligned milliseconds of a stage timing line.
fn blank_stage_timings(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find(" ms") {
        let (head, tail) = rest.split_at(i);
        let digits = head.len() - head.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 {
            out.push_str(head);
        } else {
            out.push_str(head[..head.len() - digits].trim_end_matches(' '));
            out.push_str(" 0");
        }
        out.push_str(" ms");
        rest = &tail[" ms".len()..];
    }
    out.push_str(rest);
    out
}

/// A small Markdown corpus handed over as text, and a rule over it with one broken link.
pub fn md_requests(id: &str) -> Vec<Value> {
    let text = "# A\n\nSee [b](b.md) and [a](a.md).\n";
    vec![
        request(
            "eess-md",
            "corpus",
            None,
            json!({ "id": id, "root": format!("/__eess_text_corpus__/{id}"), "documents": [["a.md", false, text]],
                "fileIndex": ["a.md"], "roots": ["a.md"], "ignore": [], "texts": { "a.md": text } }),
        ),
        request(
            "eess-md",
            "judge",
            None,
            json!({ "kind": "rule", "plan": { "chain": [
                { "name": "links", "args": [{ "corpus": id }] }, { "name": "that", "args": [] },
                { "name": "areInternal", "args": [] }, { "name": "should", "args": [] },
                { "name": "resolve", "args": [] }, { "name": "rule", "args": [{ "id": "t/links" }] },
                { "name": "because", "args": ["t"] },
            ] } }),
        ),
    ]
}
