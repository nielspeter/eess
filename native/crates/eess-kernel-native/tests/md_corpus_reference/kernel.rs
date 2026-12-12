//! The kernel's part of a rule's run (`packages/core/src`): the finding a condition builds, the
//! undecided causes, the vacuity findings, and `applyFilters` (the stamp of the rule's metadata and
//! the `eess-exclude` waivers).
use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::{Value, json};

use crate::mention::{self, DirectiveReader, Exclusion, UNSUPPRESSABLE, covers};

pub struct Ctx {
    pub rule: String,
    pub id: String,
    pub because: Option<String>,
    pub suggestion: Option<String>,
}

impl Ctx {
    pub fn new(rule: String, id: &str, because: &str, suggestion: Option<&str>) -> Self {
        Self {
            rule,
            id: id.to_string(),
            because: Some(because.to_string()),
            suggestion: suggestion.map(str::to_string),
        }
    }
    pub fn with_suggestion(&self, suggestion: &str) -> Ctx {
        Ctx {
            rule: self.rule.clone(),
            id: self.id.clone(),
            because: self.because.clone(),
            suggestion: Some(suggestion.to_string()),
        }
    }
}

/// `mdViolation`; `frame` is the document's text when the finding carries a code frame.
pub fn md_violation(
    ctx: &Ctx,
    element: &str,
    file: &str,
    line: usize,
    message: &str,
    frame: Option<&str>,
) -> Value {
    let mut v = json!({ "rule": ctx.rule, "ruleId": ctx.id, "element": element, "file": file, "line": line, "message": message });
    if let Some(because) = &ctx.because {
        v["because"] = because.clone().into();
    }
    if let Some(suggestion) = &ctx.suggestion {
        v["suggestion"] = suggestion.clone().into();
    }
    if let Some(text) = frame {
        v["codeFrame"] = mention::code_frame(text, line).into();
    }
    v
}

/// `declarationViolation`
pub fn declaration_violation(
    ctx: &Ctx,
    element: &str,
    message: &str,
    file: &str,
    line: usize,
) -> Value {
    let mut v = md_violation(ctx, element, file, line, message, None);
    v["bypassFilters"] = true.into();
    v
}

#[derive(Clone)]
pub struct Undecided {
    pub file: String,
    pub line: usize,
    pub element: String,
    pub message: String,
}

fn key_of(v: &Value) -> (String, u64, String) {
    (
        v["file"].as_str().unwrap_or("").to_string(),
        v["line"].as_u64().unwrap_or(0),
        v["message"].as_str().unwrap_or("").to_string(),
    )
}

/// `undecidedViolations`
pub fn undecided_violations(undecided: &[Undecided], ctx: &Ctx, already: &[Value]) -> Vec<Value> {
    let mut seen: HashSet<(String, u64, String)> = already
        .iter()
        .filter(|v| v["bypassFilters"] == true)
        .map(key_of)
        .collect();
    let mut out = Vec::new();
    for u in undecided {
        if !seen.insert((u.file.clone(), u.line as u64, u.message.clone())) {
            continue;
        }
        let mut v = json!({
            "rule": ctx.rule, "ruleId": ctx.id, "element": u.element, "file": u.file, "line": u.line, "message": u.message,
            "suggestion": format!("Fix the cause the message names, so the rule can judge this subject. {UNSUPPRESSABLE}"),
            "bypassFilters": true,
        });
        if let Some(because) = &ctx.because {
            v["because"] = because.clone().into();
        }
        out.push(v);
    }
    out
}

/// `configFinding` of `vacuity-findings.ts`.
fn config_finding(ctx: &Ctx, message: String, suggestion: Option<String>) -> Value {
    let mut v = json!({
        "rule": ctx.rule, "ruleId": ctx.id, "element": ctx.id, "file": "", "line": 0,
        "suggestion": suggestion.unwrap_or_else(|| message.clone()), "message": message, "bypassFilters": true,
    });
    if let Some(because) = &ctx.because {
        v["because"] = because.clone().into();
    }
    v
}

pub fn zero_examined(ctx: &Ctx) -> Value {
    config_finding(
        ctx,
        "this rule examined zero units. Find the cause before acting, since each has its own fix: a dead selector or an empty project (widen the selection, or load the source); subjects written in a form this rule does not read, such as links in a syntax it does not parse (write them in a form the rule reads); a rule that never reaches its own examining seam (fix the rule); or a source that is legitimately empty right now, and only then declare it with .expectEmpty(). Do not suppress this finding.".to_string(),
        None,
    )
}

pub fn dead_glob(ctx: &Ctx, diagnosis: &str) -> Value {
    config_finding(
        ctx,
        format!("this rule examined zero units — {diagnosis}"),
        None,
    )
}

pub fn unmet_expect_non_empty(ctx: &Ctx) -> Value {
    config_finding(
        ctx,
        "this rule declared .expectNonEmpty() but examined zero units — the corpus this rule asserted should never be empty is empty right now. If that's still true, fix the selection (a glob typo, a missing folder); if the corpus legitimately can be empty, remove .expectNonEmpty().".to_string(),
        None,
    )
}

pub fn zero_loaded_source(ctx: &Ctx) -> Value {
    config_finding(
        ctx,
        "this rule's source loaded zero units before any selection ran — an empty project, an unreadable tsconfig, or a glob resolving to nothing. This outranks any .expectEmpty() declaration and any condition satisfied by emptiness: fix the project/source configuration, not the rule.".to_string(),
        None,
    )
}

/// What the kernel writes to stderr while the rules run (`writeStderr`), in order.
pub static LOG: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn note(message: String) {
    LOG.lock().expect("log").push(message);
}

/// The text of a file a finding names, as `fs.readFileSync(file, 'utf-8')` gives it: from the loaded
/// documents where the file is one, else from the disk.
pub struct Texts<'a> {
    pub root: &'a str,
    pub loaded: HashMap<&'a str, &'a str>,
}

impl Texts<'_> {
    pub fn read(&self, file: &str) -> Option<std::borrow::Cow<'_, str>> {
        if file.is_empty() {
            return None;
        }
        let prefix = format!("{}/", self.root);
        let rel = file.strip_prefix(&prefix).unwrap_or(file);
        if !Path::new(rel).is_absolute()
            && let Some(text) = self.loaded.get(rel)
        {
            return Some(std::borrow::Cow::Borrowed(text));
        }
        let path = if Path::new(file).is_absolute() {
            Path::new(file).to_path_buf()
        } else {
            Path::new(self.root).join(file)
        };
        let bytes = std::fs::read(&path).ok()?;
        Some(std::borrow::Cow::Owned(
            String::from_utf8_lossy(&bytes).into_owned(),
        ))
    }
}

fn distinct_files(result: &[Value]) -> Vec<String> {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut files: Vec<String> = Vec::new();
    for v in result {
        let file = v["file"].as_str().unwrap_or("");
        if seen.insert(file) {
            files.push(file.to_string());
        }
    }
    files
}

pub fn suppressed_nothing(id: &str, file: &str, line: usize) -> String {
    format!(
        "[eess] Exclusion comment for '{id}' at {file}:{line} suppressed nothing. It may be stale, or out of reach: a single-line directive covers only the NEXT line. eess-exclude-start/-end covers a region instead."
    )
}

pub fn undocumented_finding(id: &str, file: &str, line: usize) -> Value {
    json!({
        "rule": id, "ruleId": id,
        "element": format!("{id}@{file}:{line}"), "file": file, "line": line,
        "message": "This exclusion states no reason, so nothing records why the rule is waived here — and it is silently suppressing a real finding.",
        "suggestion": format!("Add a reason: // eess-exclude {id}: <why>. A reason is prose and nothing verifies it, so this raises the cost of a suppression rather than preventing one — the audience is the reviewer reading the diff. If the exemption is not justifiable, delete it and fix the finding instead. {UNSUPPRESSABLE}"),
        "severity": "error", "bypassFilters": true,
    })
}

/// `applyFilters` for a rule with no id: nothing is stamped or waived; the kernel only writes what
/// it read of the directives in the files the findings name.
pub fn apply_filters_no_id(
    texts: &Texts,
    result: &[Value],
    described: &str,
    reader: &DirectiveReader,
) {
    if result.is_empty() {
        return;
    }
    let mut by_file: Vec<(String, Vec<usize>)> = Vec::new();
    for file in distinct_files(result) {
        let Some(text) = texts.read(&file) else {
            continue;
        };
        let parsed = reader.parse(&text);
        for w in &parsed.warnings {
            note(format!("[eess] {}", w.message(&file)));
        }
        if !parsed.exclusions.is_empty() {
            by_file.push((
                file.clone(),
                parsed.exclusions.iter().map(|c| c.line).collect(),
            ));
        }
    }
    let label = crate::re::collapse(described).replace('"', "\\\"");
    let named = if label.is_empty() || described == "unnamed" {
        String::new()
    } else {
        format!(" (\"{label}\")")
    };
    for (file, lines) in by_file {
        let at = if lines.len() == 1 {
            format!("line {}", lines[0])
        } else {
            format!(
                "lines {}",
                lines
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        note(format!(
            "[eess] This rule{named} declares no id, so no exclusion comment can apply to it — a comment matches a violation by rule id. {file} has a directive at {at}. If one was meant for this rule, give the rule an id with .rule({{ id: '<your-id>' }}); directives naming other rules are not this rule's to honour."
        ));
    }
}

/// `applyFilters` for a rule with an id and no `.excluding()`.
pub fn apply_filters(
    texts: &Texts,
    mut result: Vec<Value>,
    ctx: &Ctx,
    reader: &DirectiveReader,
) -> Vec<Value> {
    if result.is_empty() {
        return result;
    }
    for v in &mut result {
        if v.get("ruleId").is_none() {
            v["ruleId"] = ctx.id.clone().into();
        }
        if v.get("because").is_none()
            && let Some(because) = &ctx.because
        {
            v["because"] = because.clone().into();
        }
        if v.get("suggestion").is_none()
            && let Some(suggestion) = &ctx.suggestion
        {
            v["suggestion"] = suggestion.clone().into();
        }
    }
    let files = distinct_files(&result);
    let mut comments: Vec<(String, Vec<Exclusion>)> = Vec::new();
    let mut undocumented: Vec<(String, usize)> = Vec::new();
    for file in &files {
        let Some(text) = texts.read(file) else {
            continue;
        };
        let parsed = reader.parse(&text);
        for w in &parsed.warnings {
            match w {
                crate::mention::Warning::Undocumented { line, .. } => {
                    undocumented.push((file.clone(), *line))
                }
                crate::mention::Warning::Malformed(m) => note(format!("[eess] {m}")),
            }
        }
        if !parsed.exclusions.is_empty() {
            comments.push((file.clone(), parsed.exclusions));
        }
    }
    let id = &ctx.id;
    if !comments.is_empty() {
        let at: HashMap<&str, usize> = comments
            .iter()
            .enumerate()
            .map(|(i, c)| (c.0.as_str(), i))
            .collect();
        let mut spent: Vec<Vec<bool>> = comments.iter().map(|c| vec![false; c.1.len()]).collect();
        result.retain(|v| {
            if v["bypassFilters"] == true {
                return true;
            }
            let line = v["line"].as_u64().unwrap_or(0) as usize;
            let rule_id = v["ruleId"].as_str().unwrap_or("");
            if rule_id.is_empty() {
                return true;
            }
            let Some(&f) = at.get(v["file"].as_str().unwrap_or("")) else {
                return true;
            };
            let mut excluded = false;
            for (k, c) in comments[f].1.iter().enumerate() {
                if c.rule_id == rule_id && covers(c, line) {
                    excluded = true;
                    spent[f][k] = true;
                }
            }
            !excluded
        });
        for (f, (file, cs)) in comments.iter().enumerate() {
            for (k, c) in cs.iter().enumerate() {
                if &c.rule_id == id && !spent[f][k] {
                    note(suppressed_nothing(id, file, c.line));
                }
            }
        }
    }
    for (file, line) in undocumented {
        result.push(undocumented_finding(id, &file, line));
    }
    result
}
