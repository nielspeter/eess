//! The readings behind eess-ts's model collectors and the preset loops that read a project in the
//! preset's own body (finding 5320): `collectFunctions(sf, options)`, `collectJsxElements(sf)`,
//! `collectCalls(sf)`, a
//! variable's function value through its wrappers (`fromFunctionInitializerDeclaration`), the
//! folders `strictBoundaries` discovers, the `ruleFiles` entries of `agentGuardrails` that match
//! nothing, the `.graphql` files `loadSchemaFromGlob` reads and the files `resolvers(p, glob)` keeps.
//! Each answers what eess-ts's JavaScript decided; the host hands the caller's own nodes and files
//! back by what is answered here.

use serde_json::{Value, json};

use super::{Called, Held, arg, matches_path_with, names_glob, path_glob, text};

/// A file the caller holds, parsed: its program is read by `read`.
pub(super) fn parsed<T>(
    held: &Held,
    read: impl FnOnce(&oxc_ast::ast::Program, &[u32]) -> Result<T, String>,
) -> Result<T, String> {
    parsed_with(held, false, read)
}

/// [`parsed`], a JavaScript file read with JSX where `jsx` (TypeScript reads JSX in every
/// JavaScript file, `getLanguageVariant`).
fn parsed_with<T>(
    held: &Held,
    jsx: bool,
    read: impl FnOnce(&oxc_ast::ast::Program, &[u32]) -> Result<T, String>,
) -> Result<T, String> {
    let allocator = oxc_allocator::Allocator::default();
    let source_type = crate::reader::json::source_type(&held.file.path);
    let parsed = if jsx && source_type.is_javascript() {
        oxc_parser::Parser::new(&allocator, &held.file.text, source_type.with_jsx(true)).parse()
    } else {
        crate::reader::json::parse(&allocator, &held.file.text, &held.file.path)
    };
    let mut line_starts = vec![0u32];
    line_starts.extend(
        held.file
            .text
            .match_indices('\n')
            .filter_map(|(i, _)| u32::try_from(i + 1).ok()),
    );
    read(&parsed.program, &line_starts)
}

/// A file's offsets in UTF-16 code units by byte (`host_view::utf16_offsets`), the spans the host
/// finds its nodes by (`getStart()`, `getEnd()`): none kept for a text all ASCII, whose offsets
/// are its bytes' (finding 5686).
struct Utf16(Option<Vec<u32>>);

impl Utf16 {
    fn of(text: &str) -> Utf16 {
        Utf16((!text.is_ascii()).then(|| crate::host_view::utf16_offsets(text)))
    }
    fn at(&self, byte: u32) -> u32 {
        match &self.0 {
            None => byte,
            Some(utf16) => utf16.get(byte as usize).copied().unwrap_or_default(),
        }
    }
}

/// A file's entries written as the JSON array the host reads (finding 5686).
fn written<T: serde::Serialize>(entries: &[T]) -> Result<Called, String> {
    serde_json::to_string(entries)
        .map(|text| Called::Written(text, String::new()))
        .map_err(|e| e.to_string())
}

/// The source file argument `i` of `function`: a ts-morph `SourceFile` the caller holds.
pub(super) fn source_file(function: &str, args: &[Value], i: usize) -> Result<Held, String> {
    let held = Held::of(arg(args, i))?;
    if held.kind != "SourceFile" {
        return Err(format!(
            "{function}() of a {} rather than a source file",
            held.kind
        ));
    }
    Ok(held)
}

/// `collectFunctions(sourceFile, options?)`: each function eess-ts collects, in its order, as an
/// element of a file whose view is not built (`host_view`'s spanned element): the node
/// `getNode()` names, its function-like node, its name, `isExported()`, `isAsync()` and
/// `getScope()`; the options read as a `functions()` rule reads them.
pub(super) fn collect_functions(args: &[Value]) -> Result<Called, String> {
    let held = source_file("collectFunctions", args, 0)?;
    let options = arg(args, 1);
    let option = |key: &str, default: bool| options[key].as_bool().unwrap_or(default);
    let (methods, literals) = (
        option("includeMethods", true),
        option("includeObjectLiteralFunctions", false),
    );
    let facts = parsed(&held, |program, line_starts| {
        Ok(crate::functions::collect(
            program,
            &held.file.text,
            line_starts,
            crate::project::is_declaration_file(&held.file.path),
            &[],
        ))
    })?;
    let utf16 = crate::host_view::utf16_offsets(&held.file.text);
    let found = facts
        .iter()
        .filter(|f| (methods || !f.member) && (literals || !f.objlit))
        .map(|f| {
            let marker = crate::host_view::function_element(&held.file.path, f);
            crate::host_view::spanned_element(&held.file.path, &marker, &utf16, "")
        })
        .collect::<Result<Vec<Value>, String>>()?;
    Ok(Called::Value(Value::Array(found), String::new()))
}

/// `collectCalls(sourceFile)`: each call of the file (TypeScript's `CallExpression`, which an
/// `import()` is too) in the order ts-morph's walk meets it, an enclosing call before what it
/// encloses, by its span, with what eess-ts's `ArchCall` answers of it (`CallFact::handed`): what
/// `collectCalls()` and `fromCallExpression(node)` wrap the caller's node in (finding 5630).
pub(super) fn collect_calls(args: &[Value]) -> Result<Called, String> {
    let held = source_file("collectCalls", args, 0)?;
    let facts = calls_of(&held)?;
    /// A call as the host reads it: its kind and span, then `CallFact::handed`'s facts.
    #[derive(serde::Serialize)]
    struct Entry<'s> {
        kind: &'static str,
        start: u32,
        end: u32,
        object: Option<&'s str>,
        method: &'s str,
        args: Vec<Option<(String, String)>>,
    }
    let utf16 = Utf16::of(&held.file.text);
    let found: Vec<Entry<'_>> = facts
        .iter()
        .map(|call| Entry {
            kind: "CallExpression",
            start: utf16.at(call.start),
            end: utf16.at(call.end),
            object: call.object(&held.file.text),
            method: call.method(&held.file.text),
            args: call.folded_args(&held.file.text),
        })
        .collect();
    written(&found)
}

/// Each call of a file the caller holds, in a pre-order walk.
fn calls_of(held: &Held) -> Result<Vec<crate::calls::CallFact>, String> {
    use oxc_ast_visit::{Visit, walk};
    /// Each call, in a pre-order walk.
    struct Calls<'s> {
        source: &'s str,
        out: Vec<crate::calls::CallFact>,
    }
    impl<'a> Visit<'a> for Calls<'_> {
        fn visit_call_expression(&mut self, it: &oxc_ast::ast::CallExpression<'a>) {
            // The host reads the line off its own node: none is needed here.
            self.out.push(crate::calls::of_call(it, self.source, 0));
            walk::walk_call_expression(self, it);
        }
        fn visit_import_expression(&mut self, it: &oxc_ast::ast::ImportExpression<'a>) {
            self.out.push(crate::calls::of_import(it, self.source, 0));
            walk::walk_import_expression(self, it);
        }
    }
    parsed(held, |program, _| {
        let mut calls = Calls {
            source: &held.file.text,
            out: Vec::new(),
        };
        calls.visit_program(program);
        Ok(calls.out)
    })
}

/// `collectCallsOfFiles([sourceFile…])`: [`collect_calls`] of many files the caller holds in one
/// request (finding 5705), the files read side by side ([`crate::pool::map`]). Each file's calls as
/// one flat list (finding 5725: half the objects for the host to make, half the time to read):
/// each call `start, end, object, method, n`, then its `n` arguments, each `null` where
/// `collectCalls` has none, the text where it is the same written and elided, else `[written,
/// elided]`; `null` for a file this engine does not read here: the host asks that one alone, as
/// before.
pub(super) fn collect_calls_of_files(args: &[Value]) -> Result<Called, String> {
    let files = arg(args, 0)
        .as_array()
        .ok_or("collectCallsOfFiles() of no list of files")?;
    let written: Vec<String> = crate::pool::map(files, |file| {
        let Ok(held) = source_file("collectCallsOfFiles", std::slice::from_ref(file), 0) else {
            return Ok("null".to_string());
        };
        let Ok(facts) = calls_of(&held) else {
            return Ok("null".to_string());
        };
        flat_calls(&held, &facts)
    })
    .into_iter()
    .collect::<Result<_, String>>()?;
    let mut text = String::with_capacity(written.iter().map(|w| w.len() + 1).sum::<usize>() + 2);
    text.push('[');
    for (i, one) in written.iter().enumerate() {
        if i > 0 {
            text.push(',');
        }
        text.push_str(one);
    }
    text.push(']');
    Ok(Called::Written(text, String::new()))
}

/// A file's calls as [`collect_calls_of_files`] writes them: one flat JSON list.
fn flat_calls(held: &Held, facts: &[crate::calls::CallFact]) -> Result<String, String> {
    use std::io::Write;
    let utf16 = Utf16::of(&held.file.text);
    let mut out: Vec<u8> = Vec::with_capacity(facts.len() * 40 + 2);
    let failed = |e: &dyn std::fmt::Display| e.to_string();
    out.push(b'[');
    for (i, call) in facts.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        write!(out, "{},{},", utf16.at(call.start), utf16.at(call.end)).map_err(|e| failed(&e))?;
        call.write_flat(&mut out, &held.file.text)?;
    }
    out.push(b']');
    String::from_utf8(out).map_err(|e| e.to_string())
}

/// `collectJsxElements(sourceFile)`: each JSX element of a `.tsx` or `.jsx` file in the order
/// ts-morph's walk meets it, by its span and kind, with what eess-ts's `ArchJsxElement` answers of
/// it (`JsxFact::handed`). With `{"anyFile": true}` (argument 1), of a file of any name, which
/// `fromJsxElement(node)` and `fromJsxSelfClosingElement(node)` read a node the caller holds off
/// (finding 5630): TypeScript reads JSX in a `.js` file too.
pub(super) fn collect_jsx_elements(args: &[Value]) -> Result<Called, String> {
    let held = source_file("collectJsxElements", args, 0)?;
    let any_file = arg(args, 1)["anyFile"].as_bool() == Some(true);
    if !any_file && !held.file.path.ends_with(".tsx") && !held.file.path.ends_with(".jsx") {
        return Ok(Called::Value(json!([]), String::new()));
    }
    /// Each JSX element, in the order a pre-order walk meets it.
    struct Jsx<'s> {
        source: &'s str,
        out: Vec<crate::rest::JsxFact>,
    }
    impl<'a> oxc_ast_visit::Visit<'a> for Jsx<'_> {
        fn visit_jsx_element(&mut self, it: &oxc_ast::ast::JSXElement<'a>) {
            // The host reads the line off its own node: none is needed here.
            self.out.push(crate::rest::jsx_fact(self.source, it, 0));
            oxc_ast_visit::walk::walk_jsx_element(self, it);
        }
    }
    let facts = parsed_with(&held, any_file, |program, _| {
        let mut jsx = Jsx {
            source: &held.file.text,
            out: Vec::new(),
        };
        oxc_ast_visit::Visit::visit_program(&mut jsx, program);
        Ok(jsx.out)
    })?;
    /// An element as the host reads it: its kind and span, then `JsxFact::handed`'s facts.
    #[derive(serde::Serialize)]
    struct Entry<'f> {
        kind: &'static str,
        start: u32,
        end: u32,
        name: &'f str,
        html: bool,
        attributes: &'f [(String, Option<String>)],
        children: bool,
    }
    let utf16 = Utf16::of(&held.file.text);
    let found: Vec<Entry<'_>> = facts
        .iter()
        .map(|e| Entry {
            kind: if e.self_closing {
                "JsxSelfClosingElement"
            } else {
                "JsxElement"
            },
            start: utf16.at(e.start),
            end: utf16.at(e.end),
            name: &e.name,
            html: crate::rest::html_tag(&e.name),
            attributes: &e.attributes,
            children: !e.self_closing,
        })
        .collect();
    written(&found)
}

/// `functionValueOf(node)` of every expression of a source file at once: each expression that
/// holds an arrow or a function expression, directly or behind parentheses, `as`, `<T>`,
/// `satisfies` and `!` (`throughWrappers`), by its span, with the function's kind and span; of
/// expressions with one span, the outermost. The host asks once per file and reads each node's
/// answer off it.
pub(super) fn function_values(args: &[Value]) -> Result<Called, String> {
    use oxc_ast::ast::Expression;
    use oxc_ast_visit::{Visit, walk};
    use oxc_span::GetSpan;

    /// An expression's span, its function value's kind and that function's span.
    type Value3 = ((u32, u32), &'static str, (u32, u32));
    /// Each expression's function value, in a pre-order walk.
    struct Values {
        seen: std::collections::HashSet<(u32, u32)>,
        out: Vec<Value3>,
    }
    impl<'a> Visit<'a> for Values {
        fn visit_expression(&mut self, it: &Expression<'a>) {
            let span = it.span();
            if self.seen.insert((span.start, span.end)) {
                let value = match crate::functions::unwrapped(it) {
                    Expression::ArrowFunctionExpression(f) => Some(("ArrowFunction", f.span)),
                    Expression::FunctionExpression(f) => Some(("FunctionExpression", f.span)),
                    _ => None,
                };
                if let Some((kind, f)) = value {
                    self.out
                        .push(((span.start, span.end), kind, (f.span().start, f.span().end)));
                }
            }
            walk::walk_expression(self, it);
        }
    }
    let held = source_file("functionValueOf", args, 0)?;
    let found = parsed(&held, |program, _| {
        let mut values = Values {
            seen: std::collections::HashSet::new(),
            out: Vec::new(),
        };
        values.visit_program(program);
        Ok(values.out)
    })?;
    let utf16 = crate::host_view::utf16_offsets(&held.file.text);
    let at = |byte: u32| utf16.get(byte as usize).copied().unwrap_or_default();
    let list: Vec<Value> = found
        .iter()
        .map(|&((s, e), kind, (fs, fe))| {
            json!({ "start": at(s), "end": at(e), "kind": kind, "fnStart": at(fs), "fnEnd": at(fe) })
        })
        .collect();
    Ok(Called::Value(Value::Array(list), String::new()))
}

/// The paths the host sends for a project's files: `[{"file", "path"}…]`.
fn given_paths<'a>(function: &str, v: &'a Value) -> Result<Vec<(&'a Value, &'a str)>, String> {
    v.as_array()
        .ok_or_else(|| format!("{function}: paths that are not a list"))?
        .iter()
        .map(|g| {
            g["path"]
                .as_str()
                .map(|p| (&g["file"], p))
                .ok_or_else(|| format!("{function}: a path that is not a text"))
        })
        .collect()
}

/// `strictBoundaries(p, { folders, shared })`' discovery, read off the project's files (argument 0,
/// `[{"file", "path"}…]`): each folder holding a file whose folder the `folders` glob matches, in
/// the files' order, once each, as a glob that names it alone (eess bug 1143: a folder may be called
/// `(staff)`, and the preset makes a glob of it); the slice definition naming each by its last
/// segment; and for each `shared` glob whether it matches a file. The tsconfig (argument 3) is the
/// fallback root, as `matchingPaths` reads it.
pub(super) fn boundary_discovery(args: &[Value]) -> Result<Called, String> {
    let function = "strictBoundaries";
    let files = given_paths(function, arg(args, 0))?;
    let folders = text(function, args, 1)?;
    let fallback = super::optional_text(function, args, 3)?;
    let matcher = eess_kernel::path_universe::PathGlob::folder(folders)
        .map_err(|e| format!("the glob {folders:?} is not read: {e}"))?;
    let mut found: Vec<String> = Vec::new();
    for (file, path) in &files {
        // `path.replace(/\/[^/]+$/, '')`: the last name and the separator before it.
        let dir = match path.rfind('/') {
            Some(at) if at + 1 < path.len() => &path[..at],
            _ => path,
        };
        if matches_path_with(&matcher, file, dir, fallback)? && !found.iter().any(|f| f == dir) {
            found.push(dir.to_string());
        }
    }
    let mut slices = serde_json::Map::new();
    for dir in &found {
        // `dir.split('/').pop() ?? dir`: a later folder of the same name takes the earlier's place.
        let name = dir.rsplit('/').next().unwrap_or(dir);
        let folder = crate::misread::as_glob(dir);
        slices.insert(name.to_string(), json!(format!("{folder}/**")));
    }
    let folders: Vec<String> = found
        .iter()
        .map(|dir| crate::misread::as_glob(dir))
        .collect();
    let shared = arg(args, 2)
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .map(|glob| {
            let glob = glob
                .as_str()
                .ok_or_else(|| format!("{function}: a shared glob that is not a text"))?;
            let matcher = names_glob(glob)?;
            for (file, path) in &files {
                if matches_path_with(&matcher, file, path, fallback)? {
                    return Ok(true);
                }
            }
            Ok(false)
        })
        .collect::<Result<Vec<bool>, String>>()?;
    Ok(Called::Value(
        json!({ "folders": folders, "slices": slices, "shared": shared }),
        String::new(),
    ))
}

/// `agentGuardrails`' `ruleFilesFindings`: each `ruleFiles` entry (argument 0) that matches no path
/// of the project's universe (argument 1), as its configuration finding.
pub(super) fn rule_files_findings(args: &[Value]) -> Result<Called, String> {
    let function = "ruleFilesFindings";
    let declared = arg(args, 0)
        .as_array()
        .ok_or_else(|| format!("{function}: entries that are not a list"))?
        .iter()
        .map(|g| g.as_str().map(str::to_string))
        .collect::<Option<Vec<String>>>()
        .ok_or_else(|| format!("{function}: an entry that is not a text"))?;
    let universe: crate::glob_eval::PathUniverse = serde_json::from_value(arg(args, 1).clone())
        .map_err(|e| format!("{function}: not a path universe: {e}"))?;
    let found = crate::presets::rule_files_violations(&declared, &universe)?;
    Ok(Called::Value(
        serde_json::to_value(&found).map_err(|e| e.to_string())?,
        String::new(),
    ))
}

/// `loadSchemaFromGlob(rootDir, glob)`'s files: every `.graphql` file under the root (read from
/// the run's working directory) whose path from the root `picomatch(glob)` matches, sorted by
/// UTF-16 code unit, with its text: `{"documents": [{"filePath", "sdl"}…]}`; none is the
/// `ArchConfigError` eess-ts throws (`{"configError": {"subject", "message"}}`). A directory the walk
/// cannot read is passed over, as eess-ts's walk passes it; a link is followed only to a file.
pub(super) fn graphql_files(args: &[Value], cwd: &str) -> Result<Called, String> {
    let function = "loadSchemaFromGlob";
    let root = eess_kernel::paths::resolve(cwd, text(function, args, 0)?);
    let glob = text(function, args, 1)?;
    let matcher = path_glob(glob)?;
    let mut files: Vec<String> = Vec::new();
    walk_graphql(&root, &root, &matcher, &mut files);
    files.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    if files.is_empty() {
        return Ok(Called::Value(
            json!({ "configError": {
                "subject": "loadSchemaFromGlob",
                "message": format!("[eess-ts/graphql] No .graphql files found matching \"{glob}\" in {root}"),
            } }),
            String::new(),
        ));
    }
    let documents = files
        .into_iter()
        .map(|path| match std::fs::read(&path) {
            Ok(bytes) => Ok(json!({ "filePath": path, "sdl": String::from_utf8_lossy(&bytes) })),
            Err(e) => Err(format!("{function}: {path} is not read: {e}")),
        })
        .collect::<Result<Vec<Value>, String>>()?;
    Ok(Called::Value(
        json!({ "documents": documents }),
        String::new(),
    ))
}

/// `findGraphqlFiles(dir, matcher, root)`: a directory's entries, a directory walked into (a link is
/// none, as `Dirent.isDirectory()` says), a `.graphql` entry kept where the glob matches its path
/// from the root.
fn walk_graphql(dir: &str, root: &str, matcher: &eess_kernel::glob::Glob, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let full = if dir == "/" {
            format!("/{name}")
        } else {
            format!("{dir}/{name}")
        };
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            walk_graphql(&full, root, matcher, out);
        } else if name.ends_with(".graphql")
            && matcher.is_match(&eess_kernel::paths::relative("/", root, &full))
        {
            out.push(full);
        }
    }
}

/// `resolvers(p, glob)`' files: of the project's file paths (argument 0), which the glob (argument
/// 1) matches by their path from the tsconfig's folder (argument 2), as `picomatchFilter` read them.
pub(super) fn resolver_files(args: &[Value], cwd: &str) -> Result<Called, String> {
    let function = "resolvers";
    let glob = text(function, args, 1)?;
    let root = text(function, args, 2)?;
    let matcher = path_glob(glob)?;
    let kept = arg(args, 0)
        .as_array()
        .ok_or_else(|| format!("{function}: paths that are not a list"))?
        .iter()
        .map(|p| {
            p.as_str()
                .map(|p| matcher.is_match(&eess_kernel::paths::relative(cwd, root, p)))
                .ok_or_else(|| format!("{function}: a path that is not a text"))
        })
        .collect::<Result<Vec<bool>, String>>()?;
    Ok(Called::Value(json!(kept), String::new()))
}

#[cfg(test)]
mod tests {
    use crate::rest::html_tag;
    use serde_json::json;

    /// What `strictBoundaries` is told of `folders` over a file in each of these folders of `src/app`.
    fn discovered(folders: &str, holding: &[&str]) -> serde_json::Value {
        let files: Vec<serde_json::Value> = holding
            .iter()
            .map(|dir| format!("/p/src/app/{dir}/page.ts"))
            .map(|path| json!({ "path": path, "file": { "path": path } }))
            .collect();
        let args = [
            json!(files),
            json!(folders),
            json!([]),
            json!("/p/tsconfig.json"),
        ];
        match super::boundary_discovery(&args) {
            Ok(super::Called::Value(found, _)) => found,
            _ => panic!("a value was expected"),
        }
    }

    /// eess bug 1126: `folders` is asked of folders, and `**/app/p*/**` names `plain` itself.
    #[test]
    fn a_boundary_is_found_by_the_folder_its_glob_names() {
        let found = discovered("**/app/p*/**", &["plain", "other"]);
        assert_eq!(found["folders"], json!(["/p/src/app/plain"]));
    }

    /// eess bug 1143: a folder found is handed over as a glob that names it, under its own name.
    #[test]
    fn a_boundary_is_named_by_its_folder_and_written_as_a_glob_of_it() {
        let found = discovered("**/app/*", &["(staff)", "plain"]);
        assert_eq!(
            found,
            json!({
                "folders": ["/p/src/app/\\(staff\\)", "/p/src/app/plain"],
                "slices": {
                    "(staff)": "/p/src/app/\\(staff\\)/**",
                    "plain": "/p/src/app/plain/**",
                },
                "shared": [],
            })
        );
    }

    #[test]
    fn an_html_tag_is_lowercase_and_has_no_dot() {
        assert!(html_tag("div"));
        assert!(html_tag("_x"));
        assert!(!html_tag("Card"));
        assert!(!html_tag("motion.div"));
        assert!(!html_tag(""));
    }
}
