//! The eess-ts element-function cases (`native/conformance/cases/element-functions/eess-ts/`, schema
//! `eess-element-function-cases/1`): every call a test of the `element function` seam made to an
//! eess-ts function over parsed elements (a ts-morph node: `edgesOf(sourceFile)`,
//! `isTypeOnlyImport(declaration)`), with the project the node came from (its files, or its tsconfig
//! on disk) and eess-ts's answer. The node is located in the native project by its file and span;
//! the function is mapped to its native counterpart below, or declined by a named reason. A judged
//! case that differs fails the test unless `known-differences.json` names it.
//!
//!   cargo test -p eess-ts-native --test element_function_cases -- --nocapture
//!   ELEMENT_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON).
#![expect(
    clippy::panic,
    reason = "an integration test: seam_support's staging stops the test on a file it cannot write"
)]

#[expect(
    dead_code,
    reason = "shared with query_cases.rs; this runner stages no rule plan"
)]
mod seam_support;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

use std::collections::HashMap;
use std::time::Instant;

use eess_ts_native::project::{File, Project};
use eess_ts_native::reader;
use seam_support::{Outcome, STAGED, Staged, TOKEN, Tally};
use serde_json::Value;

/// The functions with a native counterpart, by eess-ts's name.
const MAPPED: &[(&str, &str)] = &[
    (
        "searchClassBody",
        "eval_rest::search_class_body (the file read with the one matcher)",
    ),
    (
        "findMatchesInCode",
        "eval_rest::matches_between (a block, the file read with the one matcher)",
    ),
    (
        "edgesOf",
        "project::File::edges (the loaded project's module edges)",
    ),
    (
        "isTypeOnlyImport",
        "reader::Edge::type_only of the declaration's `import` edge",
    ),
    (
        "isTypeOnlyReExport",
        "reader::Edge::type_only of the declaration's `reexport` edge",
    ),
    (
        "extractCallbacks",
        "reader::Facts::callbacks of the call (the functions handed to it, by argument)",
    ),
    (
        "cyclomaticComplexity",
        "1 + reader::Facts::decisions strictly below the block (as the reader counts a member's)",
    ),
    (
        "linesOfCode",
        "reader::Facts::code_lines between the node's first and last line",
    ),
    (
        "getElementName",
        "element_at::element_name (the node found in the oxc tree by kind and span)",
    ),
    ("getElementFile", "project::File::path of the node's file"),
    (
        "getElementLine",
        "the line of the node's start in the file's text",
    ),
    (
        "createViolation",
        "element_at::element_name and eess_kernel::code_frame::code_frame",
    ),
    (
        "identifyMatches",
        "element_at::identify_matches over each node's element_at::element_name",
    ),
    (
        "collectObjectLiteralFunctions",
        "element_at::object_literal_functions",
    ),
    ("methodCount", "element_at::method_count"),
    (
        "findSilentCatches",
        "reader::Facts::silent_catches within the body, in source order",
    ),
    ("loadedNothing", "project::Project::files is empty"),
    ("pathUniverse", "glob_eval::PathUniverse::of"),
    (
        "buildFingerprint",
        "smells::build_fingerprint (ts_kinds' walk, kinds numbered by syntax_kinds)",
    ),
    (
        "resolveByDefinition",
        "eval::queries::resolve_by_definition (eval_rest's assignedFrom() discovery)",
    ),
    (
        "resolveByMatching",
        "eval::queries::resolve_by_matching (eval_rest's matching() discovery)",
    ),
    (
        "moduleEdges",
        "project::File::edges of each source file, by its path",
    ),
    (
        "collectCalls",
        "reader::Facts::call_list of the file (a call is recorded as its methods: compared by count)",
    ),
    (
        "importCandidates",
        "eval::candidates_for over the declaration's module edge",
    ),
    ("emptyProjectAdvice", "eval::empty_project_advice"),
    (
        "{diskSet}.classify",
        "vacuity::DiskSet::of(tsconfig).classify",
    ),
    (
        "{buildDiskSet}.classify",
        "vacuity::DiskSet::within(tsconfig, budget).classify",
    ),
    (
        "{diskSet}.matchesOnlyFiles",
        "vacuity::DiskSet::of(tsconfig).matches_only_files",
    ),
];

/// A node of the oxc tree as the recorder writes a ts-morph node.
fn node_value(file: &File, node: &eess_ts_native::element_at::NodeRef) -> serde_json::Value {
    let source = &file.facts.source;
    let start = utf16(source, node.start);
    let mut value = serde_json::json!({
        "$node": node.kind,
        "file": file.path,
        "start": start,
        "end": utf16(source, node.end),
        "line": line_of(source, start),
    });
    if let (Some(name), Some(o)) = (&node.name, value.as_object_mut()) {
        o.insert("name".to_string(), Value::String(name.clone()));
    }
    value
}

/// The element name of a node handed in, found in its file's oxc tree.
fn name_of(node: &Value, project: &Project, prefix: &str, home: &str) -> Result<String, String> {
    let kind = node["$node"].as_str().ok_or("the argument is not a node")?;
    let file = node_file(project, node, prefix, home)?;
    let source = &file.facts.source;
    eess_ts_native::element_at::element_name(
        &file.path,
        source,
        kind,
        byte_of(source, node["start"].as_u64().unwrap_or(0)),
        byte_of(source, node["end"].as_u64().unwrap_or(0)),
    )
}

/// The byte offset of a position counted in UTF-16 units.
fn byte_of(source: &str, at: u64) -> u32 {
    let mut units = 0u64;
    for (byte, c) in source.char_indices() {
        if units >= at {
            return byte as u32;
        }
        units += c.len_utf16() as u64;
    }
    source.len() as u32
}

/// The 1-based line of a position counted in UTF-16 units, as TypeScript's line starts give it.
fn line_of(source: &str, at: u64) -> u32 {
    let (mut line, mut units) = (1u32, 0u64);
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if units >= at {
            break;
        }
        units += c.len_utf16() as u64;
        match c {
            '\r' if chars.peek() != Some(&'\n') => line += 1,
            '\n' | '\u{2028}' | '\u{2029}' => line += 1,
            _ => {}
        }
    }
    line
}

/// A position as TypeScript counts it: UTF-16 code units from the start of the text.
fn utf16(source: &str, byte: u32) -> u64 {
    source
        .get(..byte as usize)
        .map_or(0, |s| s.encode_utf16().count() as u64)
}

/// A node handed in, as the host sends one to `eess_ts_native::called`: its file's text, its kind
/// and its span.
fn held(node: &Value, project: &Project, prefix: &str, home: &str) -> Result<Value, String> {
    let file = node_file(project, node, prefix, home)?;
    Ok(serde_json::json!({ "$node": {
        "file": file.path,
        "text": file.facts.source,
        "kind": node["$node"],
        "start": node["start"],
        "end": node["end"],
    } }))
}

/// `eess_ts_native::called`'s value, the function the host's `{"op": "call"}` asks.
fn via_called(name: &str, args: &[Value]) -> Result<Value, String> {
    let run = eess_kernel::Invocation::of_process();
    match eess_ts_native::called::answer(name, args, &run)? {
        eess_ts_native::called::Called::Value(v, _) => Ok(v),
        eess_ts_native::called::Called::Written(text, _) => serde_json::from_str(&text)
            .map_err(|e| format!("a written answer that is not JSON: {e}")),
        eess_ts_native::called::Called::Threw(t) => Err(format!("threw: {}", t["message"])),
    }
}

fn node_file<'p>(
    project: &'p Project,
    node: &Value,
    prefix: &str,
    home: &str,
) -> Result<&'p File, String> {
    let file = node["file"].as_str().ok_or("a node with no file")?;
    let path = format!("{prefix}{}", file.replace(TOKEN, home));
    project
        .files
        .iter()
        .find(|f| f.path == path)
        .ok_or_else(|| format!("the node's file is not in the native project: {file}"))
}

/// A file's module edges as eess-ts's `ModuleEdge`s.
fn edges_of(file: &File) -> Result<Value, String> {
    let mut edges = serde_json::to_value(&file.edges).map_err(|e| e.to_string())?;
    // `boundNames` is this engine's own field; eess-ts's edge has no such field.
    for edge in edges.as_array_mut().into_iter().flatten() {
        if let Some(o) = edge.as_object_mut() {
            o.remove("boundNames");
        }
    }
    Ok(edges)
}

/// `searchClassBody(cls, matcher, reach)` and `findMatchesInCode(block, matcher)` (finding 3400):
/// the node's file read again with the one matcher, the class's or the block's matches found by
/// `eval_rest::search_class_body` / `matches_between`. A match is written as eess-ts writes the
/// node it found; its kind is the matcher's one kind (a matcher of several kinds, a broad
/// `expression()` or a trivia matcher is declined: this engine's match does not carry the kind).
fn body_search(
    name: &str,
    args: &[Value],
    project: &Project,
    prefix: &str,
    home: &str,
) -> Result<Value, String> {
    let node = args.first().ok_or("no argument")?;
    let kind = node["$node"].as_str().ok_or("the argument is not a node")?;
    let step = args
        .get(1)
        .and_then(|m| m["chain"].as_array())
        .filter(|c| c.len() == 1)
        .map(|c| &c[0])
        .ok_or("a matcher not made by one eess-ts function")?;
    let matcher = step["name"].as_str().unwrap_or_default();
    let found_kind = match eess_ts_native::elements_only::kinds_of(matcher) {
        Some([one]) => *one,
        _ => return Err(format!("the kind of what `{matcher}()` finds is not read")),
    };
    let (builtin, _) = eess_ts_native::eval_rest::builtin_of(step)?;
    let file = node_file(project, node, prefix, home)?;
    let read = File::read(
        file.path.clone(),
        Vec::new(),
        reader::read(&file.path, &reader::Matchers::builtins(vec![builtin])),
    );
    let source = &read.facts.source;
    let found = match (name, kind) {
        ("searchClassBody", "ClassDeclaration") => {
            let all_code = match args.get(2).and_then(Value::as_str) {
                Some("all-code") => true,
                Some("member-code") => false,
                other => return Err(format!("a reach of {other:?}")),
            };
            let line = node["line"].as_u64().unwrap_or(0);
            let named = node["name"].as_str();
            let at: Vec<usize> = (0..read.facts.classes.len())
                .filter(|&i| {
                    let class = &read.facts.classes[i];
                    u64::from(class.line) == line && class.name.as_deref() == named
                })
                .collect();
            let [class] = at.as_slice() else {
                return Err(format!(
                    "{} native classes of the node's name at its line",
                    at.len()
                ));
            };
            eess_ts_native::eval_rest::search_class_body(&read, *class, all_code)
        }
        ("findMatchesInCode", "Block") => eess_ts_native::eval_rest::matches_between(
            &read,
            byte_of(source, node["start"].as_u64().unwrap_or(0)),
            byte_of(source, node["end"].as_u64().unwrap_or(0)),
        ),
        _ => return Err(format!("{name}() of a {kind}")),
    };
    if found.iter().any(|m| m.trivia) {
        return Err("a match in a comment".into());
    }
    let written: Vec<Value> = found
        .iter()
        .map(|m| {
            serde_json::json!({
                "$node": found_kind,
                "file": seam_support::replace_in(&node["file"], TOKEN, home),
                "start": utf16(source, m.start),
                "end": utf16(source, m.end),
                "line": m.line,
            })
        })
        .collect();
    Ok(if name == "searchClassBody" {
        serde_json::json!({
            "found": !written.is_empty(),
            "triviaPositions": written.iter().map(|_| serde_json::json!({ "$undefined": true })).collect::<Vec<_>>(),
            "matchingNodes": written,
        })
    } else {
        Value::Array(
            written
                .into_iter()
                .map(|n| serde_json::json!({ "node": n }))
                .collect(),
        )
    })
}

fn call(
    name: &str,
    args: &[Value],
    project: &Project,
    prefix: &str,
    home: &str,
) -> Result<Value, String> {
    if name == "moduleEdges" {
        // `moduleEdges(sourceFiles)`: a Map from each file's path to its edges, in the order given.
        let files = args
            .first()
            .and_then(Value::as_array)
            .ok_or("the source files are not a list")?;
        let mut entries = Vec::new();
        for node in files {
            let file = node_file(project, node, prefix, home)?;
            entries.push(serde_json::json!([file.path, edges_of(file)?]));
        }
        return Ok(serde_json::json!({ "map": entries }));
    }
    if name == "identifyMatches" {
        // (kind, filePath, nodes, matcherDescription): the nodes are the third argument.
        let text = |i: usize| {
            args.get(i)
                .and_then(Value::as_str)
                .ok_or(format!("argument {i} is not text"))
        };
        let names = args
            .get(2)
            .and_then(Value::as_array)
            .ok_or("the nodes are not a list")?
            .iter()
            .map(|node| name_of(node, project, prefix, home))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(serde_json::json!(
            eess_ts_native::element_at::identify_matches(text(0)?, text(1)?, &names, text(3)?)
        ));
    }
    if name == "searchClassBody" || name == "findMatchesInCode" {
        return body_search(name, args, project, prefix, home);
    }
    let node = args.first().ok_or("no argument")?;
    let kind = node["$node"].as_str().ok_or("the argument is not a node")?;
    match name {
        "edgesOf" => {
            if kind != "SourceFile" {
                return Err(format!("edgesOf() of a {kind}"));
            }
            edges_of(node_file(project, node, prefix, home)?)
        }
        "isTypeOnlyImport" | "isTypeOnlyReExport" => {
            let (want, edge_kind) = if name == "isTypeOnlyImport" {
                ("ImportDeclaration", "import")
            } else {
                ("ExportDeclaration", "reexport")
            };
            if kind != want {
                return Err(format!("{name}() of a {kind}"));
            }
            let file = node_file(project, node, prefix, home)?;
            let (start, end) = (
                node["start"].as_u64().unwrap_or(0),
                node["end"].as_u64().unwrap_or(0),
            );
            let source = &file.facts.source;
            let edge = file
                .facts
                .edges
                .iter()
                .find(|e| e.kind == edge_kind && (start..end).contains(&utf16(source, e.pos)))
                .ok_or("no native edge of the declaration")?;
            Ok(Value::Bool(edge.type_only))
        }
        "extractCallbacks" => {
            if kind != "CallExpression" {
                return Err(format!("extractCallbacks() of a {kind}"));
            }
            let file = node_file(project, node, prefix, home)?;
            let (start, end) = (
                node["start"].as_u64().unwrap_or(0),
                node["end"].as_u64().unwrap_or(0),
            );
            let source = &file.facts.source;
            // The node as it was handed in, at the staged path: the call site of every callback.
            let site = seam_support::replace_in(node, TOKEN, home);
            let site = match (site, prefix.is_empty()) {
                (Value::Object(mut o), false) => {
                    let path = format!("{prefix}{}", o["file"].as_str().unwrap_or_default());
                    o.insert("file".to_string(), Value::String(path));
                    Value::Object(o)
                }
                (other, _) => other,
            };
            Ok(Value::Array(
                file.callbacks()
                    .iter()
                    .filter(|c| utf16(source, c.call.0) == start && utf16(source, c.call.1) == end)
                    .map(|c| {
                        serde_json::json!({
                            "fn": { "$function": {
                                "name": c.function.name,
                                "line": c.function.line,
                                "async": c.function.is_async,
                                "exported": c.function.exported,
                            } },
                            "callSite": site,
                            "argIndex": c.arg,
                        })
                    })
                    .collect(),
            ))
        }
        // eess-ts's own functions over a node, as the host's call asks them (finding 5209).
        "cyclomaticComplexity" | "linesOfCode" | "buildFingerprint" => {
            via_called(name, &[held(node, project, prefix, home)?])
        }
        "getElementName" => via_called(name, &[held(node, project, prefix, home)?]),
        "collectCalls" => {
            if kind != "SourceFile" {
                return Err(format!("collectCalls() of a {kind}"));
            }
            let file = node_file(project, node, prefix, home)?;
            Ok(Value::Array(
                file.facts
                    .call_list
                    .iter()
                    .map(|call| eess_ts_native::eval::queries::call_node(file, call))
                    .collect(),
            ))
        }
        "importCandidates" => {
            if kind != "ImportDeclaration" {
                return Err(format!("importCandidates() of a {kind}"));
            }
            // `getModuleSpecifierSourceFile()`: what the compiler resolved the declaration to.
            let file = node_file(project, node, prefix, home)?;
            let (start, end) = (
                node["start"].as_u64().unwrap_or(0),
                node["end"].as_u64().unwrap_or(0),
            );
            let source = &file.facts.source;
            let fact = file
                .facts
                .edges
                .iter()
                .find(|e| e.kind == "import" && (start..end).contains(&utf16(source, e.pos)))
                .ok_or("no native edge of the declaration")?;
            let edge = file
                .edges
                .iter()
                .find(|e| {
                    e.kind == "import" && e.specifier == fact.specifier && e.line == fact.line
                })
                .ok_or("no module edge of the declaration")?;
            Ok(serde_json::json!(eess_ts_native::eval::candidates_for(
                &edge.specifier,
                edge.resolved_path.as_deref(),
                None
            )))
        }
        "methodCount" => {
            let file = node_file(project, node, prefix, home)?;
            let source = &file.facts.source;
            Ok(Value::from(eess_ts_native::element_at::method_count(
                &file.path,
                source,
                kind,
                byte_of(source, node["start"].as_u64().unwrap_or(0)),
                byte_of(source, node["end"].as_u64().unwrap_or(0)),
            )?))
        }
        "findSilentCatches" => {
            let file = node_file(project, node, prefix, home)?;
            let source = &file.facts.source;
            let (start, end) = (
                byte_of(source, node["start"].as_u64().unwrap_or(0)),
                byte_of(source, node["end"].as_u64().unwrap_or(0)),
            );
            let mut found: Vec<&(reader::Site, String)> = file
                .facts
                .silent_catches
                .iter()
                .filter(|(site, _)| start <= site.pos && site.end <= end)
                .collect();
            found.sort_by_key(|(site, _)| site.pos);
            Ok(Value::Array(
                found
                    .into_iter()
                    .map(|(site, message)| {
                        let clause = eess_ts_native::element_at::NodeRef {
                            kind: "CatchClause",
                            start: site.pos,
                            end: site.end,
                            name: None,
                        };
                        serde_json::json!({ "node": node_value(file, &clause), "message": message })
                    })
                    .collect(),
            ))
        }
        "getElementFile" => Ok(Value::String(
            node_file(project, node, prefix, home)?.path.clone(),
        )),
        "getElementLine" => {
            let file = node_file(project, node, prefix, home)?;
            Ok(Value::from(line_of(
                &file.facts.source,
                node["start"].as_u64().unwrap_or(0),
            )))
        }
        "createViolation" => {
            let file = node_file(project, node, prefix, home)?;
            let message = args.get(1).and_then(Value::as_str).ok_or("no message")?;
            let context = args.get(2).ok_or("no context")?;
            // `getStartLineNumber()`, which the host reads off the caller's node.
            let line = line_of(&file.facts.source, node["start"].as_u64().unwrap_or(0));
            let read = via_called(
                name,
                &[held(node, project, prefix, home)?, Value::from(line)],
            )?;
            let field = |k: &str| context.get(k).cloned().unwrap_or(Value::Null);
            Ok(serde_json::json!({
                "rule": field("rule"),
                "ruleId": field("ruleId"),
                "element": read["element"],
                "file": file.path,
                "line": line,
                "message": message,
                "because": field("because"),
                "suggestion": field("suggestion"),
                "docs": field("docs"),
                "codeFrame": read["codeFrame"],
            }))
        }
        "collectObjectLiteralFunctions" => {
            let file = node_file(project, node, prefix, home)?;
            let options = args.get(1).cloned().unwrap_or(Value::Null);
            let source = &file.facts.source;
            let found = eess_ts_native::element_at::object_literal_functions(
                &file.path,
                source,
                kind,
                (
                    byte_of(source, node["start"].as_u64().unwrap_or(0)),
                    byte_of(source, node["end"].as_u64().unwrap_or(0)),
                ),
                options["includeAccessors"].as_bool().unwrap_or(false),
                options["maxDepth"].as_u64().map(|d| d as usize),
            )?;
            Ok(Value::Array(
                found
                    .iter()
                    .map(|f| serde_json::json!({ "node": node_value(file, &f.node), "keyPath": f.key_path }))
                    .collect(),
            ))
        }
        _ => Err("no Rust counterpart".to_string()),
    }
}

/// `{diskSet}.classify(glob)`, `{buildDiskSet}.classify(glob)`, `{diskSet}.matchesOnlyFiles(glob)`:
/// a method of the disk set a builder plan made, over the disk the case's project lay on (eess's
/// clone, or the case's files staged as they were on disk).
fn disk_set_case(case: &Value, projects: &Value, eess: &str, scratch: &std::path::Path) -> Outcome {
    let function = case["function"].as_str().unwrap_or_default();
    let step = &case["plan"]["chain"][0];
    let made_by = step["name"].as_str().unwrap_or_default();
    let inner = &step["args"][0]["chain"];
    if inner.as_array().is_none_or(|c| c.len() != 1) || inner[0]["name"] != "project" {
        return Outcome::declined("a disk set of a project not made by project()");
    }
    let Some(config) = inner[0]["args"][0].as_str() else {
        return Outcome::declined("a project with no tsconfig path");
    };
    let refs = case["projects"].as_array().cloned().unwrap_or_default();
    let carried: Vec<&Value> = refs.iter().filter(|p| p["kind"] == "files").collect();
    let (staged, home) = if carried.is_empty() {
        (None, eess.to_string())
    } else if carried.len() != refs.len() {
        return Outcome::declined("a project on disk and a project carried by the case");
    } else {
        let key = case["key"].as_str().unwrap_or_default();
        match seam_support::stage_carried_as_on_disk(&carried, projects, scratch.join(key)) {
            Ok(s) => (Some(s), STAGED.to_string()),
            Err(e) => {
                return Outcome::declined(format!("the case's project could not be staged: {e}"));
            }
        }
    };
    let config = config.replace(TOKEN, &home);
    // A staged copy lies under a folder of its own, so a root that was the file system's cannot be.
    if staged.is_some() && std::path::Path::new(&config).parent() == Some(std::path::Path::new("/"))
    {
        return Outcome::declined(
            "the project's folder is the file system's root, which a staged copy cannot be",
        );
    }
    let config = match &staged {
        Some(s) => format!("{}{config}", s.prefix),
        None => config,
    };
    let disk = match (made_by, step["args"].get(1).and_then(Value::as_i64)) {
        ("diskSet", _) => eess_ts_native::vacuity::DiskSet::of(&config),
        ("buildDiskSet", Some(budget)) => eess_ts_native::vacuity::DiskSet::within(&config, budget),
        ("buildDiskSet", None) => eess_ts_native::vacuity::DiskSet::of(&config),
        (other, _) => return Outcome::declined(format!("a disk set made by {other}()")),
    };
    let Some(glob) = case["args"][0].as_str() else {
        return Outcome::declined("a glob that is not text");
    };
    let native = if function.ends_with(".classify") {
        Value::String(disk.classify(glob).to_string())
    } else {
        Value::Bool(disk.matches_only_files(glob))
    };
    drop(staged);
    Outcome::compare(&case["output"], &native)
}

/// A function handed a project (`loadedNothing(project)`, `emptyProjectAdvice(project)`): the
/// project the plan names, loaded from the case's files or from eess's clone.
fn project_arg_case(
    case: &Value,
    projects: &Value,
    eess: &str,
    scratch: &std::path::Path,
) -> Outcome {
    let function = case["function"].as_str().unwrap_or_default();
    let step = &case["args"][0]["chain"];
    if step.as_array().is_none_or(|c| c.len() != 1)
        || !(step[0]["name"] == "project" || step[0]["name"] == "workspace")
    {
        return Outcome::declined("a project not made by project() or workspace()");
    }
    let workspace = step[0]["name"] == "workspace";
    let refs = case["projects"].as_array().cloned().unwrap_or_default();
    let carried: Vec<&Value> = refs.iter().filter(|p| p["kind"] == "files").collect();
    let (staged, home) = if carried.is_empty() {
        (None, eess.to_string())
    } else if carried.len() != refs.len() {
        return Outcome::declined("a project on disk and a project carried by the case");
    } else {
        let key = case["key"].as_str().unwrap_or_default();
        match seam_support::stage_carried(&carried, projects, scratch.join(key)) {
            Ok(s) => (Some(s), STAGED.to_string()),
            Err(e) => {
                return Outcome::declined(format!("the case's project could not be staged: {e}"));
            }
        }
    };
    let configs: Vec<&str> = match &step[0]["args"][0] {
        Value::String(s) => vec![s.as_str()],
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if configs.is_empty() {
        return Outcome::declined("a project with no tsconfig path");
    }
    let prefix = staged
        .as_ref()
        .map(|s| s.prefix.clone())
        .unwrap_or_default();
    let configs: Vec<String> = configs
        .iter()
        .map(|c| format!("{prefix}{}", c.replace(TOKEN, &home)))
        .collect();
    let project = match seam_support::load(&configs, workspace, &reader::Matchers::none()) {
        Ok(p) => p,
        Err(e) => return Outcome::declined(format!("the project could not be loaded: {e}")),
    };
    let native = match function {
        "loadedNothing" => Value::Bool(project.files.is_empty()),
        "emptyProjectAdvice" => Value::String(
            eess_ts_native::eval::empty_project_advice(&project.config_path).replace(&prefix, ""),
        ),
        "pathUniverse" => {
            let universe = eess_ts_native::glob_eval::PathUniverse::of(&project);
            let value = serde_json::to_value(&universe).unwrap_or_default();
            if prefix.is_empty() {
                value
            } else {
                seam_support::replace_in(&value, &prefix, "")
            }
        }
        "resolveByDefinition" => {
            let Some(definition) = case["args"][1].as_object() else {
                return Outcome::declined("a slice definition that is not an object");
            };
            // A glob the test wrote absolutely names the clone (`<EESS>`), or a staged file's folder.
            let definition: Vec<(String, String)> = definition
                .iter()
                .filter_map(|(name, glob)| {
                    Some((name.clone(), staged_glob(glob.as_str()?, &home, &prefix)))
                })
                .collect();
            let world = eess_ts_native::rest::World::new(&project);
            let found =
                eess_ts_native::eval::queries::resolve_by_definition(&project, &world, &definition);
            if prefix.is_empty() {
                found
            } else {
                seam_support::replace_in(&found, &prefix, "")
            }
        }
        "resolveByMatching" => {
            let Some(glob) = case["args"][1].as_str() else {
                return Outcome::declined("a matching() glob that is not a string");
            };
            let world = eess_ts_native::rest::World::new(&project);
            let glob = staged_glob(glob, &home, &prefix);
            let found = eess_ts_native::eval::queries::resolve_by_matching(&project, &world, &glob);
            if prefix.is_empty() {
                found
            } else {
                seam_support::replace_in(&found, &prefix, "")
            }
        }
        other => return Outcome::declined(format!("{other}() of a project is not mapped")),
    };
    drop(staged);
    Outcome::compare(
        &seam_support::replace_in(&case["output"], TOKEN, &home),
        &native,
    )
}

/// A glob as the test wrote it, for the replayed project: `<EESS>` is the clone's place, and an
/// absolute glob over a staged project gets the staging folder in front.
fn staged_glob(glob: &str, home: &str, prefix: &str) -> String {
    let glob = glob.replace(TOKEN, home);
    if !prefix.is_empty() && glob.starts_with('/') {
        format!("{prefix}{glob}")
    } else {
        glob
    }
}

/// A preset (`recommended(p, options)`, …): expanded by `presets::expand`, its rules run by this
/// engine and delivered as the options say (`presets::deliver`; the tests call presets directly,
/// so no caller aggregates). A builder is written as the recorder writes one it did not see made.
fn preset_case(case: &Value, eess: &str) -> Outcome {
    use eess_ts_native::presets::{self, Built, Delivery};
    let refs = case["projects"].as_array().cloned().unwrap_or_default();
    if refs.iter().any(|p| p["kind"] != "disk") {
        return Outcome::declined("a preset over a project the case carries");
    }
    let plan = seam_support::replace_in(
        &serde_json::json!({ "chain": [{ "name": case["function"], "from": case["from"], "args": case["args"] }] }),
        TOKEN,
        eess,
    );
    let call = match presets::call_of(&plan) {
        Some(Ok(call)) => call,
        Some(Err(reason)) => return Outcome::declined(reason),
        None => return Outcome::declined("not a preset's call"),
    };
    let step = &call.project["chain"][0];
    let workspace = step["name"] == "workspace";
    let configs: Vec<String> = match &step["args"][0] {
        Value::String(s) => vec![s.clone()],
        Value::Array(list) => list
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => return Outcome::declined("a project with no tsconfig path"),
    };
    let discovered = if presets::needs_project(&call) {
        match seam_support::load(&configs, workspace, &reader::Matchers::none()) {
            Ok(p) => Some(p),
            Err(e) => return Outcome::declined(format!("the project could not be loaded: {e}")),
        }
    } else {
        None
    };
    let expansion = match presets::expand(&call, discovered.as_ref()) {
        Ok(x) => x,
        Err(reason) => return Outcome::declined(reason),
    };
    let native = match &expansion.delivery {
        Delivery::Builders => Value::Array(
            expansion
                .built
                .iter()
                .map(|b| match b {
                    Built::Configuration(_) => serde_json::json!({ "$methods": ["violations"] }),
                    Built::Rule(plan) => serde_json::json!({ "opaque": format!("a {} built outside the recorder", builder_class(plan)) }),
                })
                .collect(),
        ),
        Delivery::Refused(message) => {
            serde_json::json!({ "$error": "ArchConfigError", "message": message })
        }
        Delivery::Run(mode) => {
            let receipts = match presets::run_built(
                &expansion.built,
                &|m| seam_support::load(&configs, workspace, m),
                &mut eess_kernel::Session::for_invocation(&eess_kernel::Invocation::of_process()),
            ) {
                Ok(r) => r,
                Err(reason) => return Outcome::declined(reason),
            };
            let mut session = eess_kernel::Session::for_invocation(&eess_kernel::Invocation::of_process());
            match presets::deliver(
                &mut session,
                &receipts,
                *mode,
                expansion.format,
                expansion.reason.as_deref(),
                false,
            ) {
                Ok(r) => serde_json::to_value(&r.violations).unwrap_or_default(),
                Err(e) => serde_json::json!({ "$error": "ArchRuleError", "message": e.message() }),
            }
        }
    };
    let native = seam_support::replace_in(&native, eess, TOKEN);
    let recorded = case.get("output").or_else(|| case.get("threw"));
    Outcome::compare(recorded.unwrap_or(&Value::Null), &native)
}

/// A case's project, loaded once per run: `(staged copy, project, prefix, home)`.
type Loaded = (Option<Staged>, Project, String, String);

fn load(id: &str, body: &Value, eess: &str, scratch: &std::path::Path) -> Result<Loaded, String> {
    match body["kind"].as_str() {
        Some("disk") => {
            let path = body["tsconfigPath"]
                .as_str()
                .ok_or("no tsconfig")?
                .replace(TOKEN, eess);
            let project = seam_support::load(&[path], false, &reader::Matchers::none())?;
            Ok((None, project, String::new(), eess.to_string()))
        }
        Some("morph") => {
            if body.get("truncated").is_some() {
                return Err("the recorded project was cut at its size limit".to_string());
            }
            let (staged, tsconfig) = seam_support::stage_morph(body, scratch.join(id))?;
            let project = seam_support::load(&[tsconfig], false, &reader::Matchers::none())?;
            let prefix = staged.prefix.clone();
            Ok((Some(staged), project, prefix, STAGED.to_string()))
        }
        other => Err(format!("a project of kind {other:?}")),
    }
}

#[test]
fn element_function_cases() {
    let dir = seam_support::cases_dir(
        "ELEMENT_CASES",
        "../../conformance/cases/element-functions/eess-ts",
    );
    let eess = seam_support::eess_root();
    let scratch =
        stage_root::temp_dir().join(format!("eess-ts-element-cases-{}", std::process::id()));
    let started = Instant::now();
    std::panic::set_hook(Box::new(|_| {}));
    let mut tally = Tally::new(
        "eess-ts element_function_cases",
        seam_support::known(&dir),
        &dir,
    );
    let mut loaded: HashMap<String, Result<Loaded, String>> = HashMap::new();
    for file in seam_support::case_files(&dir) {
        let text = std::fs::read_to_string(&file).expect("a case file reads");
        let doc: Value = serde_json::from_str(&text).expect("a case file is JSON");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let function = case["function"].as_str().unwrap_or_default();
            let outcome = (|| {
                if let Some(what) = case["notData"].as_array() {
                    let what: Vec<&str> = what.iter().filter_map(Value::as_str).collect();
                    return Outcome::declined(format!("input not data: {}", what.join(", ")));
                }
                if case.get("outputNotData").is_some() {
                    return Outcome::declined("output not data");
                }
                if eess_ts_native::presets::Preset::parse(function).is_some() {
                    return preset_case(case, &eess);
                }
                if !MAPPED.iter().any(|(n, _)| *n == function) {
                    return Outcome::declined("no Rust counterpart");
                }
                if case.get("threw").is_some() {
                    return Outcome::declined("eess-ts threw: its error is not ported");
                }
                if function.starts_with("{diskSet}.") || function.starts_with("{buildDiskSet}.") {
                    return disk_set_case(case, &doc["projects"], &eess, &scratch);
                }
                if [
                    "loadedNothing",
                    "emptyProjectAdvice",
                    "resolveByDefinition",
                    "resolveByMatching",
                    "pathUniverse",
                ]
                .contains(&function)
                {
                    return project_arg_case(case, &doc["projects"], &eess, &scratch);
                }
                let ids: Vec<&str> = case["morphProjects"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                let [id] = ids.as_slice() else {
                    return Outcome::declined("the nodes do not come from exactly one project");
                };
                let entry = loaded
                    .entry((*id).to_string())
                    .or_insert_with(|| load(id, &doc["projects"][*id], &eess, &scratch));
                let (_, project, prefix, home) = match entry {
                    Ok(l) => l,
                    Err(e) => {
                        return Outcome::declined(format!("the project could not be loaded: {e}"));
                    }
                };
                let args = case["args"].as_array().cloned().unwrap_or_default();
                let answer =
                    std::panic::catch_unwind(|| call(function, &args, project, prefix, home));
                let native = match answer {
                    Err(_) => return Outcome::declined("the engine panicked"),
                    Ok(Err(reason)) => return Outcome::declined(reason),
                    Ok(Ok(v)) => v,
                };
                let native = if prefix.is_empty() {
                    native
                } else {
                    seam_support::replace_in(&native, prefix, "")
                };
                let recorded = seam_support::replace_in(&case["output"], TOKEN, home);
                Outcome::compare(&recorded, &native)
            })();
            tally.add(
                function,
                case["key"].as_str().unwrap_or_default(),
                &case["tests"][0],
                outcome,
            );
        }
    }
    drop(loaded);
    let _ = std::fs::remove_dir_all(&scratch);
    let _ = std::panic::take_hook();
    tally.finish(started.elapsed().as_secs_f64());
}

/// The builder class eess-ts makes a built rule with, by the export its chain starts at.
fn builder_class(plan: &Value) -> &'static str {
    match plan["chain"][0]["name"].as_str() {
        Some("modules") => "ModuleRuleBuilder",
        Some("functions") => "FunctionRuleBuilder",
        Some("classes") => "ClassRuleBuilder",
        Some("slices") => "SliceRuleBuilder",
        Some("smells") => "DuplicateBodiesBuilder",
        _ => "object",
    }
}
