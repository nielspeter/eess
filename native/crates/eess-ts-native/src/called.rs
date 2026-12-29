//! eess-ts's exported functions that read or judge, called by a caller outside a rule (finding
//! 5209): the baseline (`withBaseline`, a `Baseline`'s `isKnown`/`hasEntry`/`filterNew`,
//! `generateBaseline`, `formatBaselineDelta`, `hashViolation`, `hashSubject`), the smells'
//! fingerprints (`buildFingerprint`, `computeSimilarity`, `variationBetween`), the exclusion
//! comments behind this dialect's mask (`parseExclusionComments`), a node's measures and name
//! (`cyclomaticComplexity`, `linesOfCode`, `getElementName`, `createViolation`), and the glob and
//! path readings (`syntacticFault`, `isProjectRelative`, `isAnchored`, `readsRepoRelativePath`,
//! `readsRootRelativePath`, `rootFromTsConfigPath`, `repoRootOf`, `rootOf`, `relativeToRoot`,
//! `relativeToRepoRoot`, `matchesPath`), and the model collectors and preset discoveries of
//! finding 5320 ([`models`]). The host sends each call's arguments as data; a ts-morph
//! node the caller holds arrives as its file's text, its kind and its span (`{"$node": …}`), so the
//! engine reads the node where the caller's own project has it, on the disk or in memory.
//!
//! An answer is the function's value, what it writes on stderr, or what it throws as eess-ts
//! threw it; what this engine cannot answer is refused by its reason, never guessed.

use eess_kernel::Violation;
use eess_kernel::baseline::{dialect, say_refused};
use eess_kernel::json_parse::JsString;
use eess_kernel::session::Session;
use serde_json::{Map, Value, json};

use crate::glob_eval as g;
pub use files::{HeldFile, HeldFiles, WEIGHT_PER_FILE, WEIGHT_PER_TEXT_BYTE, weight_of};

/// The answer to one call.
#[derive(Debug, PartialEq)]
pub enum Called {
    /// What the function returned, and what it wrote on stderr meanwhile.
    Value(Value, String),
    /// What the function returned written as JSON text, and what it wrote on stderr: a file's
    /// facts, tens of thousands of entries, written without a tree of values built, copied and
    /// dropped (finding 5686). [`answer`] reads it back as a [`Called::Value`].
    Written(String, String),
    /// What it threw, as eess-ts threw it: `{"name", "message", …}`, the error's class name, its
    /// message and its own fields (a Node `fs` error's `errno`, `code`, `syscall` and `path`; a
    /// message's UTF-16 code units, `units`, where it holds half of a surrogate pair).
    Threw(Value),
}

/// The functions this module answers, by eess-ts's name.
pub const FUNCTIONS: &[&str] = &[
    "withBaseline",
    "Baseline.isKnown",
    "Baseline.hasEntry",
    "Baseline.filterNew",
    "generateBaseline",
    "formatBaselineDelta",
    "hashViolation",
    "hashSubject",
    "buildFingerprint",
    "computeSimilarity",
    "variationBetween",
    "parseExclusionComments",
    "cyclomaticComplexity",
    "linesOfCode",
    "getElementName",
    "createViolation",
    "syntacticFault",
    "isProjectRelative",
    "isAnchored",
    "readsRepoRelativePath",
    "readsRootRelativePath",
    "rootFromTsConfigPath",
    "repoRootOf",
    "rootOf",
    "relativeToRoot",
    "relativeToRepoRoot",
    "matchesPath",
    "matchingPaths",
    "pathGlobMatches",
    "isDeadSite",
    "pathUniverse",
    "diskSet",
    "emptyProjectAdvice",
    "extractCallbacks",
    "collectObjectLiteralFunctions",
    "collectFunctions",
    "collectJsxElements",
    "collectCalls",
    "collectCallsOfFiles",
    "functionValuesOf",
    "functionFactsOf",
    "strictBoundariesDiscovery",
    "ruleFilesFindings",
    "loadSchemaFromGlob",
    "resolverFiles",
    "readsSchema",
    "deferredWarningAdvice",
    "attributeToRuleFile",
    "ruleFileFailure",
    "failureOrViolations",
];

/// `diskSet(project)` of the project's tsconfig (argument 0), walked as `disk`: `classify` and
/// `matchesOnlyFiles` of each glob given (arguments 1 and 2), and the walk's `exhaustion` (`null`
/// where it did not give up).
fn disk_set(args: &[Value], disk: &crate::vacuity::DiskSet) -> Result<Called, String> {
    let globs = |i: usize| -> Result<Vec<&str>, String> {
        arg(args, i).as_array().map_or(Ok(Vec::new()), |a| {
            a.iter()
                .map(|g| {
                    g.as_str()
                        .ok_or_else(|| "diskSet: a glob that is not a text".to_string())
                })
                .collect()
        })
    };
    let classified: Vec<&str> = globs(1)?.into_iter().map(|g| disk.classify(g)).collect();
    let only_files: Vec<bool> = globs(2)?
        .into_iter()
        .map(|g| disk.matches_only_files(g))
        .collect();
    Ok(Called::Value(
        json!({
            "classify": classified,
            "matchesOnlyFiles": only_files,
            "exhaustion": disk.exhaustion(),
        }),
        String::new(),
    ))
}

/// `diskSet(project)` of a project the caller holds, by its number for it (argument 3): one walk
/// per project, held on `held` and answering every glob asked of it after, as eess-ts's
/// `diskSet` did (finding 5323). Without a number, a walk of its own, as [`answer`] makes.
pub fn disk_set_held(
    args: &[Value],
    held: &mut crate::vacuity::DiskSets,
) -> Result<Called, String> {
    let config = text("diskSet", args, 0)?;
    match arg(args, 3).as_u64() {
        Some(id) => disk_set(args, held.of(id, config)),
        None => disk_set(args, &crate::vacuity::DiskSet::of(config)),
    }
}

/// An absent argument: missing, `null`, or a recording's `undefined`.
fn absent(v: &Value) -> bool {
    v.is_null() || v.get("$undefined").is_some()
}

/// Argument `i`, `Null` when absent.
fn arg(args: &[Value], i: usize) -> &Value {
    match args.get(i) {
        Some(v) if !absent(v) => v,
        _ => &Value::Null,
    }
}

fn text<'a>(function: &str, args: &'a [Value], i: usize) -> Result<&'a str, String> {
    arg(args, i)
        .as_str()
        .ok_or_else(|| format!("{function}: argument {i} is not a text"))
}

fn optional_text<'a>(
    function: &str,
    args: &'a [Value],
    i: usize,
) -> Result<Option<&'a str>, String> {
    match arg(args, i) {
        Value::Null => Ok(None),
        Value::String(s) => Ok(Some(s)),
        other => Err(format!("{function}: argument {i} is not a text: {other}")),
    }
}

/// Argument `i`, a text as JavaScript holds it, in the form `JsString::to_host` gives (finding
/// 5360), or `null`.
fn optional_js_text(function: &str, args: &[Value], i: usize) -> Result<Option<JsString>, String> {
    match arg(args, i) {
        Value::Null => Ok(None),
        other => JsString::from_host(other)
            .map(Some)
            .ok_or_else(|| format!("{function}: argument {i} is not a text: {other}")),
    }
}

fn violation(function: &str, v: &Value) -> Result<Violation, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("{function}: not a violation: {e}"))
}

fn violations(function: &str, v: &Value) -> Result<Vec<Violation>, String> {
    v.as_array()
        .ok_or_else(|| format!("{function}: violations that are not a list"))?
        .iter()
        .map(|v| violation(function, v))
        .collect()
}

/// A text, or `undefined` (`Null`).
fn some_text(t: Option<String>) -> Value {
    t.map_or(Value::Null, Value::String)
}

/// The functions that answer a call whose texts carry half of a surrogate pair alone (a caller's
/// finding, which the host writes with `JSON.stringify` as `\udXXX` and the seam reads as
/// `eess_kernel::carried` stand-ins; finding 5401). Any other is refused by name (finding 5410).
pub const CARRYING: &[&str] = &[
    "hashViolation",
    "hashSubject",
    "Baseline.isKnown",
    "Baseline.hasEntry",
    "Baseline.filterNew",
];

/// [`answer`] of a call whose texts carry half of a surrogate pair alone as stand-ins
/// (`eess_kernel::carried`): each such text hashed, compared and quoted as JavaScript holds it, for
/// the functions in [`CARRYING`].
pub fn answer_carrying(function: &str, args: &[Value]) -> Result<Called, String> {
    match function {
        "hashViolation" | "hashSubject" => hashed(function, args, true),
        "Baseline.isKnown" | "Baseline.hasEntry" => known(function, args, true),
        "Baseline.filterNew" => filter_new(args, true),
        _ => Err(format!(
            "{function}: eess-native carries half of a surrogate pair alone in a call's texts only for {} (finding 5410)",
            CARRYING.join(", ")
        )),
    }
}

/// `hashViolation(violation, root?)` and `hashSubject`, a root in the form `JsString::to_host`
/// gives (finding 5360); `carrying`: the finding's texts carry lone halves (finding 5401).
fn hashed(function: &str, args: &[Value], carrying: bool) -> Result<Called, String> {
    use eess_kernel::baseline::{
        hash_subject, hash_subject_carried, hash_subject_js, hash_violation,
        hash_violation_carried, hash_violation_js,
    };
    let v = violation(function, arg(args, 0))?;
    let root = optional_js_text(function, args, 1)?;
    let hash = match (function == "hashSubject", root) {
        (true, root) if carrying => hash_subject_carried(&v, root.as_ref()),
        (false, root) if carrying => hash_violation_carried(&v, root.as_ref()),
        (true, None) => hash_subject(&v, None),
        (false, None) => hash_violation(&v, None),
        (true, Some(root)) => hash_subject_js(&v, &root),
        (false, Some(root)) => hash_violation_js(&v, &root),
    };
    Ok(Called::Value(json!(hash), String::new()))
}

/// A `Baseline` the host hands over (argument 0), asked of findings that carry lone halves where
/// `carrying`.
fn baseline_of(args: &[Value], carrying: bool) -> Result<dialect::Baseline, String> {
    let baseline = dialect::Baseline::from_host("eess-ts", arg(args, 0))?;
    Ok(if carrying {
        baseline.carrying()
    } else {
        baseline
    })
}

/// A `Baseline`'s `isKnown(violation)` and `hasEntry(violation)`.
fn known(function: &str, args: &[Value], carrying: bool) -> Result<Called, String> {
    let baseline = baseline_of(args, carrying)?;
    let v = violation(function, arg(args, 1))?;
    let known = if function == "Baseline.isKnown" {
        baseline.is_known(&v)
    } else {
        baseline.has_entry(&v)
    };
    Ok(Called::Value(json!(known), String::new()))
}

impl Called {
    /// A [`Called::Written`] read back as the value it writes; any other as it is.
    pub fn read(self) -> Result<Called, String> {
        match self {
            Called::Written(text, stderr) => serde_json::from_str(&text)
                .map(|v| Called::Value(v, stderr))
                .map_err(|e| format!("a written answer that is not JSON: {e}")),
            other => Ok(other),
        }
    }
}

/// One call of `function` with `args`, in the run `run` (its working directory): its
/// value read as a [`Value`] ([`Called::read`]). A node argument sends its file's text with it.
pub fn answer(
    function: &str,
    args: &[Value],
    run: &eess_kernel::Invocation,
) -> Result<Called, String> {
    answer_written(function, args, run).and_then(Called::read)
}

/// [`answer`], a value the function writes as text kept as text ([`Called::Written`]): what the
/// seam sends on in its answer line ([`line`]).
pub fn answer_written(
    function: &str,
    args: &[Value],
    run: &eess_kernel::Invocation,
) -> Result<Called, String> {
    answer_held(function, args, run, None)
}

/// [`answer_written`], a node argument that names its file by the version a handle keeps
/// (`{"$node": {"held"}}`, bug 0703) read from `files`, the files that handle keeps
/// ([`HeldFiles::receive`] took in what the call sent first).
pub fn answer_held(
    function: &str,
    args: &[Value],
    run: &eess_kernel::Invocation,
    files: Option<&HeldFiles>,
) -> Result<Called, String> {
    let value = |v: Value| Ok(Called::Value(v, String::new()));
    let held = |i: usize| Held::of_in(arg(args, i), files);
    match function {
        "withBaseline" => with_baseline(args, &run.cwd),
        "Baseline.isKnown" | "Baseline.hasEntry" => known(function, args, false),
        "Baseline.filterNew" => filter_new(args, false),
        "generateBaseline" => generate_baseline(args, &run.cwd),
        "formatBaselineDelta" => value(json!(dialect::format_baseline_delta(&delta_of(arg(
            args, 0
        ))?))),
        "hashViolation" | "hashSubject" => hashed(function, args, false),
        "attributeToRuleFile" | "ruleFileFailure" | "failureOrViolations" => {
            rule_file(function, args)
        }
        "buildFingerprint" => value(build_fingerprint(&held(0)?)?),
        "computeSimilarity" => {
            let ((a, _), (b, _)) = (fingerprint(arg(args, 0))?, fingerprint(arg(args, 1))?);
            value(json!(crate::smells::compute_similarity(&a, &b)))
        }
        "variationBetween" => value(variation_between(arg(args, 0), arg(args, 1))?),
        "parseExclusionComments" => {
            let parsed =
                crate::reader::waivers_read(text(function, args, 0)?, text(function, args, 1)?)?;
            value(serde_json::to_value(&parsed).map_err(|e| e.to_string())?)
        }
        "cyclomaticComplexity" => {
            if absent(arg(args, 0)) {
                return value(json!(1));
            }
            value(json!(cyclomatic_complexity(&held(0)?)?))
        }
        "linesOfCode" => value(json!(lines_of_code(&held(0)?))),
        "getElementName" => value(json!(held(0)?.element_name()?)),
        // `createViolation(node, message, context)`'s reading: the node's name and the code frame
        // at its line (`getStartLineNumber()`, which the host reads off the caller's node).
        "createViolation" => {
            let held = held(0)?;
            let line = arg(args, 1)
                .as_u64()
                .and_then(|l| u32::try_from(l).ok())
                .ok_or_else(|| format!("{function}: a line that is not a number"))?;
            value(json!({
                "element": held.element_name()?,
                "codeFrame": held.file.code_frame(line, 3),
            }))
        }
        "diskSet" => disk_set(args, &crate::vacuity::DiskSet::of(text(function, args, 0)?)),
        "emptyProjectAdvice" => value(json!(crate::eval::empty_project_advice(text(
            function, args, 0
        )?))),
        "extractCallbacks" => value(extract_callbacks(&held(0)?)?),
        "collectObjectLiteralFunctions" => object_literal_functions(args),
        "collectFunctions" => models::collect_functions(args),
        "collectJsxElements" => models::collect_jsx_elements(args),
        "collectCalls" => models::collect_calls(args),
        "collectCallsOfFiles" => models::collect_calls_of_files(args),
        "functionValuesOf" => models::function_values(args),
        "functionFactsOf" => {
            adapters::function_facts(&models::source_file("functionFactsOf", args, 0)?)
        }
        "strictBoundariesDiscovery" => models::boundary_discovery(args),
        "ruleFilesFindings" => models::rule_files_findings(args),
        "loadSchemaFromGlob" => models::graphql_files(args, &run.cwd),
        "resolverFiles" => models::resolver_files(args, &run.cwd),
        // Whether this engine reads the SDL a schema rule is judged from (`graphql::sdl::read`).
        "forEachChildVisits" => reads::for_each_child_visits(args),
        "typeOnlyImports" => reads::type_only_imports(args),
        "resolveFlag" => reads::resolve_flag(args),
        "readsSchema" => value(json!(
            crate::graphql::sdl::read(text(function, args, 0)?).is_ok()
        )),
        // A deferred warning's advice, from what the host read of its builder (finding 5961).
        "deferredWarningAdvice" => value(json!(crate::deferred::advice_of_call(args, &run.cwd)?)),
        other => path_answer(other, args),
    }
}

/// `collectObjectLiteralFunctions(node, { includeAccessors, maxDepth })`: each function's node (its
/// kind and span) and the keys that lead to it.
fn object_literal_functions(args: &[Value]) -> Result<Called, String> {
    let value = |v: Value| Ok(Called::Value(v, String::new()));
    let held = Held::of(arg(args, 0))?;
    let options = arg(args, 1);
    let found = crate::element_at::object_literal_functions(
        &held.file.path,
        &held.file.text,
        &held.kind,
        (held.byte(held.start)?, held.byte(held.end)?),
        options["includeAccessors"].as_bool().unwrap_or(false),
        options["maxDepth"]
            .as_u64()
            .and_then(|d| usize::try_from(d).ok()),
    )?;
    value(Value::Array(
        found
            .iter()
            .map(|f| held.node_value(f.node.kind, f.node.start, f.node.end, Some(&f.key_path)))
            .collect(),
    ))
}

/// [`answer`] of the glob and path readings (`syntacticFault` to `pathUniverse`).
fn path_answer(function: &str, args: &[Value]) -> Result<Called, String> {
    let value = |v: Value| Ok(Called::Value(v, String::new()));
    match function {
        "syntacticFault" => {
            let kind = text(function, args, 1)?;
            let kind = g::GlobKind::parse(kind)
                .ok_or_else(|| format!("{function}: not a glob kind: {kind}"))?;
            let base = match optional_text(function, args, 2)? {
                None => eess_kernel::glob_syntax::TextBase::Absolute,
                Some(b) => eess_kernel::glob_syntax::TextBase::parse(b)
                    .ok_or_else(|| format!("{function}: not a glob base: {b}"))?,
            };
            value(some_text(
                g::syntactic_fault(text(function, args, 0)?, kind, base)
                    .map(|f| f.as_str().to_string()),
            ))
        }
        "isProjectRelative" => value(json!(g::is_project_relative(text(function, args, 0)?))),
        "isAnchored" => value(json!(eess_kernel::glob_syntax::is_anchored(text(
            function, args, 0
        )?))),
        "readsRepoRelativePath" => {
            value(json!(g::reads_repo_relative_path(text(function, args, 0)?)))
        }
        "readsRootRelativePath" => value(json!(reads_root_relative_path(text(function, args, 0)?))),
        "rootFromTsConfigPath" => value(some_text(g::root_from_tsconfig_path(text(
            function, args, 0,
        )?))),
        "repoRootOf" => value(some_text(g::repo_root_of(text(function, args, 0)?))),
        "rootOf" => value(some_text(root_of(
            arg(args, 0),
            optional_text(function, args, 1)?,
        )?)),
        "relativeToRoot" | "relativeToRepoRoot" => {
            let (file, path) = (arg(args, 0), text(function, args, 1)?);
            let fallback = optional_text(function, args, 2)?;
            let root = if function == "relativeToRoot" {
                root_of(file, fallback)?
            } else {
                repo_root_of_file(file, fallback)?
            };
            value(some_text(root.and_then(|r| under(&r, path))))
        }
        "matchesPath" => value(json!(matches_path(
            text(function, args, 0)?,
            arg(args, 1),
            text(function, args, 2)?,
            optional_text(function, args, 3)?
        )?)),
        // `pathGlobMatcher(glob).isMatch(path)`: picomatch's answer, a leading `!` negating.
        "pathGlobMatches" => value(json!(
            path_glob(text(function, args, 0)?)?.is_match(text(function, args, 1)?)
        )),
        // `matchesPath` of each `{file, path}` given, the glob read once.
        "matchingPaths" => {
            let matcher = names_glob(text(function, args, 0)?)?;
            let fallback = optional_text(function, args, 2)?;
            let given = arg(args, 1)
                .as_array()
                .ok_or_else(|| format!("{function}: paths that are not a list"))?;
            let found = given
                .iter()
                .map(|g| {
                    let path = g["path"].as_str().ok_or("a path that is not a text")?;
                    matches_path_with(&matcher, &g["file"], path, fallback)
                })
                .collect::<Result<Vec<bool>, String>>()?;
            value(json!(found))
        }
        // `isDeadSite(site, universe)`: a positive glob no view of the project's paths matches.
        "isDeadSite" => {
            let site = g::GlobSite::read(arg(args, 0))?;
            let universe: g::PathUniverse = serde_json::from_value(arg(args, 1).clone())
                .map_err(|e| format!("{function}: not a path universe: {e}"))?;
            value(json!(g::is_dead_site(&site, &universe)?))
        }
        // `pathUniverse(project)` of the file paths the engine loaded for its tsconfig.
        "pathUniverse" => {
            let paths = arg(args, 0)
                .as_array()
                .ok_or_else(|| format!("{function}: paths that are not a list"))?
                .iter()
                .map(|p| p.as_str().map(str::to_string))
                .collect::<Option<Vec<String>>>()
                .ok_or_else(|| format!("{function}: a path that is not a text"))?;
            let universe = g::PathUniverse::of_paths(paths, text(function, args, 1)?);
            value(serde_json::to_value(&universe).map_err(|e| e.to_string())?)
        }
        other => Err(format!("not a function of eess-ts's: {other}")),
    }
}

// ---------------------------------------------------------------------------------- the baseline

/// `withBaseline(baselinePath, { root }?)`: the file read as `helpers/baseline.ts` reads it, as the
/// data a `Baseline` holds (`{"known", "root", "hashVersion", "sourcePath", "subjects", "accepted"}`,
/// the form `dialect::Baseline::from_host` reads), and the warning a file that is no baseline gets.
fn with_baseline(args: &[Value], cwd: &str) -> Result<Called, String> {
    use eess_kernel::baseline::{ReadError, host_number};
    let function = "withBaseline";
    let path = text(function, args, 0)?;
    let option_root = match arg(args, 1).get("root") {
        None | Some(Value::Null) => None,
        Some(Value::String(r)) => Some(r.as_str()),
        Some(other) => return Err(format!("{function}: a root that is not a text: {other}")),
    };
    let mut session = Session::new(cwd);
    let read = match dialect::read(&mut session, path, option_root) {
        Ok(read) => read,
        // What the read threw, as eess-ts lets it through: Node's `fs` error (finding 5340),
        // `JSON.parse`'s `SyntaxError` (finding 5322).
        Err(ReadError::Fs(fs)) => return Ok(Called::Threw(fs.thrown())),
        Err(ReadError::Syntax(message)) => {
            let mut threw = json!({ "name": "SyntaxError", "message": message.to_string_lossy() });
            if let Some(units) = message.ill_formed() {
                threw["units"] = json!(units);
            }
            return Ok(Called::Threw(threw));
        }
        Err(ReadError::Unanswerable(why)) => return Err(format!("{function}: {why}")),
    };
    // A file `eess baseline` wrote for rules written in Python knows a finding by its file too, and
    // counted (plan 1063): the `Baseline` this answers holds no such thing, so it is refused here,
    // by name, before a rule runs. Read as eess-ts's own it would match nothing or by accident.
    if let Some(identity) = &read.identity {
        let place = read.source_path.as_deref().unwrap_or(path);
        return Ok(Called::Threw(json!({ "name": "Error", "message": format!(
            "Baseline at {place} was not written by eess-ts: it says `\"identity\": \"{identity}\"` (`eess baseline` writes that for rules written in Python: a finding is known by its file too, as many times as the file holds it), which eess-ts does not read. Write eess-ts's own: `npx eess-ts baseline <your-rule-files> --output {place}`."
        ) })));
    }
    // The root, a recorded rule and an accepted unit as JavaScript holds them (finding 5360).
    let accepted = |(hash, value, unit): &(String, f64, Option<JsString>)| json!({ "hash": hash, "value": host_number(*value), "unit": unit.as_ref().map(JsString::to_host) });
    Ok(Called::Value(
        json!({
            "known": read.known,
            "root": read.root.to_host(),
            "hashVersion": host_number(read.hash_version),
            "sourcePath": read.source_path,
            "subjects": read.subjects.iter().map(|(s, r)| json!([s, r.to_host()])).collect::<Vec<_>>(),
            "accepted": read.accepted.iter().map(accepted).collect::<Vec<_>>(),
        }),
        session.take_streams().1,
    ))
}

/// A `Baseline`'s `filterNew(violations)`: `{"meta": [the baseline's own findings…], "kept": [the
/// index of each violation kept…]}`, so the caller keeps its own objects. A finding's message is
/// in the form `JsString::to_host` gives: it may quote half of a surrogate pair (finding 5360).
fn filter_new(args: &[Value], carrying: bool) -> Result<Called, String> {
    let baseline = baseline_of(args, carrying)?;
    let given = violations("filterNew", arg(args, 1))?;
    let kept: Vec<usize> = (0..given.len())
        .filter(|&i| given[i].bypass_filters || !baseline.is_known(&given[i]))
        .collect();
    let (said, _) = baseline.filter_new_said(given);
    let meta = said
        .iter()
        .map(|s| {
            let mut finding = serde_json::to_value(&s.finding).map_err(|e| e.to_string())?;
            finding["message"] = s.message.to_host();
            Ok(finding)
        })
        .collect::<Result<Vec<Value>, String>>()?;
    Ok(Called::Value(
        json!({ "meta": meta, "kept": kept }),
        String::new(),
    ))
}

/// `generateBaseline(violations, outputPath, { root }?)`: the file written by the kernel's dialect
/// writer, and its delta. Each configuration finding it left out is printed, and `refused` in the
/// delta holds their places in what was given (bug 0638).
fn generate_baseline(args: &[Value], cwd: &str) -> Result<Called, String> {
    let function = "generateBaseline";
    let given = violations(function, arg(args, 0))?;
    let output = text(function, args, 1)?;
    let root = arg(args, 2).get("root").and_then(Value::as_str);
    let mut session = Session::new(cwd);
    match dialect::generate_baseline(&session, &given, output, root) {
        Ok(d) => {
            // A `BaselineDelta`, its `undefined` fields left out as JSON leaves them.
            let mut delta = Map::new();
            if let Some(before) = d.before {
                delta.insert("before".into(), json!(before));
            }
            delta.insert("after".into(), json!(d.after));
            delta.insert("added".into(), json!(d.added));
            delta.insert("removed".into(), json!(d.removed));
            if let Some(version) = d.prior_hash_version {
                delta.insert(
                    "priorHashVersion".into(),
                    eess_kernel::baseline::host_number(version),
                );
            }
            delta.insert("priorUnreadable".into(), json!(d.prior_unreadable));
            if !say_refused(&mut session, &given).is_empty() {
                let refused = (0..given.len()).filter(|&i| given[i].bypass_filters);
                delta.insert("refused".into(), json!(refused.collect::<Vec<_>>()));
            }
            Ok(Called::Value(Value::Object(delta), session.stderr))
        }
        Err(dialect::GenerateError::Fs(fs)) => Ok(Called::Threw(fs.thrown())),
        // Only a baseline that knows a finding by its file refuses one (bug 1087): eess-ts's does not.
        Err(refused) => Err(refused.to_string()),
    }
}

/// `cli/rule-file-findings.ts`' exports, which eess's own tests call (finding 5988): the findings
/// eess-ts's commands make of a rule file, made by the engine. `attributeToRuleFile(violations,
/// file)`; `ruleFileFailure(file, thrown, ruleFiles)` and `failureOrViolations(file, thrown,
/// ruleFiles)`, `thrown` as `Thrown::from_host` reads it.
fn rule_file(function: &str, args: &[Value]) -> Result<Called, String> {
    use crate::rule_file_findings::{
        Thrown, attribute_to_rule_file, failure_or_violations, rule_file_failure,
    };
    let found = if function == "attributeToRuleFile" {
        attribute_to_rule_file(
            violations(function, arg(args, 0))?,
            text(function, args, 1)?,
        )
    } else {
        let file = text(function, args, 0)?;
        let thrown = Thrown::from_host(arg(args, 1), |v| violations(function, v))?;
        let total = arg(args, 2)
            .as_f64()
            .ok_or_else(|| format!("{function}: a count of rule files that is not a number"))?;
        if function == "ruleFileFailure" {
            vec![rule_file_failure(file, &thrown, total)]
        } else {
            failure_or_violations(file, &thrown, total)
        }
    };
    Ok(Called::Value(
        serde_json::to_value(&found).map_err(|e| e.to_string())?,
        String::new(),
    ))
}

/// A `BaselineDelta` the caller holds.
fn delta_of(v: &Value) -> Result<dialect::Delta, String> {
    let count = |k: &str| -> Result<Option<usize>, String> {
        match v.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(n) => n
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .map(Some)
                .ok_or_else(|| format!("formatBaselineDelta: a {k} that is not a count: {n}")),
        }
    };
    let needed =
        |k: &str| count(k)?.ok_or_else(|| format!("formatBaselineDelta: a delta with no {k}"));
    Ok(dialect::Delta {
        before: count("before")?,
        after: needed("after")?,
        added: needed("added")?,
        removed: needed("removed")?,
        prior_hash_version: v
            .get("priorHashVersion")
            .and_then(eess_kernel::baseline::number_from_host),
        prior_unreadable: v.get("priorUnreadable") == Some(&Value::Bool(true)),
    })
}

// --------------------------------------------------------------------------------- fingerprints

/// A `Fingerprint`'s kinds and texts (`undefined` texts arrive as `null`).
pub fn fingerprint(v: &Value) -> Result<(Vec<u16>, Vec<Option<String>>), String> {
    let kinds = v["kinds"]
        .as_array()
        .ok_or("a fingerprint with no kinds")?
        .iter()
        .map(|k| {
            k.as_u64()
                .and_then(|k| u16::try_from(k).ok())
                .ok_or("a kind that is not a syntax kind")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let texts = v["texts"]
        .as_array()
        .ok_or("a fingerprint with no texts")?
        .iter()
        .map(|t| t.as_str().map(str::to_string))
        .collect();
    Ok((kinds, texts))
}

/// `variationBetween(a, b)`.
fn variation_between(a: &Value, b: &Value) -> Result<Value, String> {
    let ((ak, at), (bk, bt)) = (fingerprint(a)?, fingerprint(b)?);
    let (at, bt): (Vec<Option<&str>>, Vec<Option<&str>>) = (
        at.iter().map(Option::as_deref).collect(),
        bt.iter().map(Option::as_deref).collect(),
    );
    let variation = crate::smells::variation_between((&ak, &at), (&bk, &bt));
    Ok(json!({
        "axes": variation.axes.iter().map(|(from, to, n)| json!({ "from": from, "to": to, "occurrences": n })).collect::<Vec<_>>(),
        "sharedTexts": variation.shared_texts,
        "comparedTexts": variation.compared_texts,
        "skipped": variation.skipped,
    }))
}

/// The kinds whose text a fingerprint keeps (`TEXT_KINDS`).
const TEXT_KINDS: &[&str] = &[
    "Identifier",
    "PrivateIdentifier",
    "StringLiteral",
    "NoSubstitutionTemplateLiteral",
    "NumericLiteral",
];

/// The nodes `node.getDescendants()` walks, by index in the tree.
fn descendants(tree: &crate::ts_kinds::Tree, root: usize) -> impl Iterator<Item = usize> + '_ {
    (root + 1..tree.nodes.len()).take_while(move |&j| tree.is_under(root, j))
}

/// `buildFingerprint(body)` of the node the caller holds.
fn build_fingerprint(held: &Held) -> Result<Value, String> {
    let (tree, root) = match held.located() {
        Ok(found) => found,
        // A function's body in a file the walk does not rebuild: the body's own rebuild.
        Err(why) if held.kind == "Block" => {
            let span = (held.byte(held.start)?, held.byte(held.end)?);
            let built = crate::smells::build_fingerprint(&held.file.path, &held.file.text, span)
                .map_err(|e| format!("{why}; {e}"))?;
            return Ok(json!({
                "kinds": built.kinds,
                "texts": built.texts,
                "calls": built.calls,
                "nodeCount": built.kinds.len(),
                "distinctVocabulary": built.distinct_vocabulary,
            }));
        }
        Err(why) => return Err(why),
    };
    let (mut kinds, mut texts, mut calls) = (Vec::new(), Vec::new(), Vec::new());
    let mut distinct: std::collections::HashSet<&str> = Default::default();
    for j in descendants(tree, root) {
        let kind = tree.nodes[j].kind;
        kinds.push(
            crate::syntax_kinds::number(kind)
                .ok_or_else(|| format!("the kind {kind} has no TypeScript number here"))?,
        );
        if kind == "CallExpression" {
            // `getExpression()`: the call's first child, the node right after it in the walk.
            let callee = (j + 1 < tree.nodes.len()
                && tree.nodes[j + 1].start == tree.nodes[j].start)
                .then_some(j + 1)
                .ok_or("a call whose callee is not the next node")?;
            calls.push(tree.node_text(callee).replace("?.", "."));
        }
        if TEXT_KINDS.contains(&kind) {
            let t = tree.node_text(j);
            distinct.insert(t);
            texts.push(Value::String(t.to_string()));
        } else {
            texts.push(Value::Null);
        }
    }
    Ok(json!({
        "kinds": kinds,
        "texts": texts,
        "calls": calls,
        "nodeCount": kinds.len(),
        "distinctVocabulary": distinct.len(),
    }))
}

// ------------------------------------------------------------------------------- a node it holds

/// A ts-morph node the caller holds, as the host sends it: `{"$node": {"file", "text", "kind",
/// "start", "end"}}`, `text` its source file's full text, `kind` the node's `getKindName()`,
/// `start` and `end` its `getStart()` and `getEnd()` (UTF-16 offsets, as JavaScript counts); or,
/// in place of `text`, `"held"`: the file as the handle keeps it, read once for every call about
/// its nodes (bug 0703, [`files`]).
struct Held {
    file: std::sync::Arc<HeldFile>,
    kind: String,
    start: u64,
    end: u64,
}

impl Held {
    fn of(v: &Value) -> Result<Held, String> {
        Held::of_in(v, None)
    }

    /// The node `v`, its file the one `files` keeps where the node names one ([`files::file_of`]).
    fn of_in(v: &Value, files: Option<&HeldFiles>) -> Result<Held, String> {
        let n = v
            .get("$node")
            .ok_or("an argument that is not a ts-morph node")?;
        let num = |k: &str| n[k].as_u64().ok_or_else(|| format!("a node with no {k}"));
        Ok(Held {
            file: files::file_of(n, files)?,
            kind: n["kind"].as_str().ok_or("a node with no kind")?.to_string(),
            start: num("start")?,
            end: num("end")?,
        })
    }

    /// The UTF-16 offset `at` as a byte offset in the text.
    fn byte(&self, at: u64) -> Result<u32, String> {
        self.file
            .byte(at)
            .ok_or_else(|| format!("the offset {at} is not a place in {}", self.file.path))
    }

    /// A byte offset of the text in UTF-16 units, as JavaScript counts.
    fn utf16(&self, byte: u32) -> u64 {
        self.file.units(byte)
    }

    /// A node of this file as the host finds it in the caller's tree: its kind, its span (UTF-16)
    /// and, for a function an object literal holds, the keys that lead to it.
    fn node_value(&self, kind: &str, start: u32, end: u32, key_path: Option<&[String]>) -> Value {
        let mut v = json!({ "kind": kind, "start": self.utf16(start), "end": self.utf16(end) });
        if let Some(keys) = key_path {
            v["keyPath"] = json!(keys);
        }
        v
    }

    /// The line a UTF-16 offset is on, as `lineAt` counts: one more than the line breaks before it.
    fn line_at(&self, at: u64) -> u32 {
        self.file.line_at(at)
    }

    /// `getElementName(node)`: its own name, else the declarations around it, else its kind (the
    /// kind's name as the caller's ts-morph gave it).
    ///
    /// Read off the file's syntax tree (`element_at`), the names of the file's nodes of the kind
    /// read once for the file; a node of a kind it does not find, off the file's walk
    /// (`ts_kinds`), which declines a file it does not rebuild.
    fn element_name(&self) -> Result<String, String> {
        // A source file has no name of its own and nothing around it: its kind.
        if self.kind == "SourceFile" {
            return Ok(self.kind.clone());
        }
        let (start, end) = (self.byte(self.start)?, self.byte(self.end)?);
        let names = self.file.names(&self.kind);
        if let Ok(name) = crate::element_at::name_in(&names, &self.kind, start, end) {
            return Ok(name);
        }
        let (tree, i) = self.located()?;
        Ok(tree
            .own_or_enclosing_name(i)
            .unwrap_or_else(|| self.kind.clone()))
    }

    /// The file's walk, and the node in it: the first of the node's kind with its span.
    fn located(&self) -> Result<(&crate::ts_kinds::Tree, usize), String> {
        let tree = self.file.tree()?;
        let (start, end) = (self.byte(self.start)?, self.byte(self.end)?);
        let at = self
            .file
            .place(tree, (start, end), &self.kind)
            .ok_or_else(|| {
                format!(
                    "no node of kind {} at {start}..{end} of {} in this engine's walk",
                    self.kind, self.file.path
                )
            })?;
        Ok((tree, at))
    }
}

/// `extractCallbacks(callExpr)`: each function written as an argument of the call, or held by an
/// object literal written as one (its keys), with the argument's index; those reached through a
/// value wrapper (`(…)`, `as`, `<T>`, `satisfies`, `!`) after the others. `[{"argIndex", "kind",
/// "start", "end", "keyPath"?}…]`, the node as the host finds it in the caller's call.
fn extract_callbacks(held: &Held) -> Result<Value, String> {
    use oxc_allocator::Allocator;
    use oxc_ast::ast::CallExpression;
    use oxc_ast_visit::{Visit, walk};

    /// The call at the node's span, its callbacks read where it is found.
    struct Read<'h> {
        span: (u32, u32),
        held: &'h Held,
        out: Option<Result<Vec<Value>, String>>,
    }
    impl<'a> Visit<'a> for Read<'_> {
        fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
            if self.out.is_none() && (it.span.start, it.span.end) == self.span {
                let arguments = it.arguments.iter().map(|a| a.as_expression());
                self.out = Some(callbacks_of(arguments, self.held));
                return;
            }
            walk::walk_call_expression(self, it);
        }
        // `import(…)`, which TypeScript reads as a call (finding 5685): its specifier and options.
        fn visit_import_expression(&mut self, it: &oxc_ast::ast::ImportExpression<'a>) {
            if self.out.is_none() && (it.span.start, it.span.end) == self.span {
                let arguments =
                    std::iter::once(Some(&it.source)).chain(it.options.iter().map(Some));
                self.out = Some(callbacks_of(arguments, self.held));
                return;
            }
            walk::walk_import_expression(self, it);
        }
    }
    let allocator = Allocator::default();
    let parsed = crate::reader::json::parse(&allocator, &held.file.text, &held.file.path)
        .map_err(|gave_up| gave_up.of(&held.file.path, &held.file.text))?;
    let mut read = Read {
        span: (held.byte(held.start)?, held.byte(held.end)?),
        held,
        out: None,
    };
    read.visit_program(&parsed.program);
    read.out
        .ok_or_else(|| format!("no call at the node's span in {}", held.file.path))?
        .map(Value::Array)
}

/// The value wrappers `throughWrappers` reads through, by TypeScript's kind.
const WRAPPERS: &[&str] = &[
    "ParenthesizedExpression",
    "AsExpression",
    "TypeAssertionExpression",
    "SatisfiesExpression",
    "NonNullExpression",
];

/// [`extract_callbacks`] of the call found.
fn callbacks_of<'e, 'a: 'e>(
    arguments: impl Iterator<Item = Option<&'e oxc_ast::ast::Expression<'a>>>,
    held: &Held,
) -> Result<Vec<Value>, String> {
    use oxc_ast::ast::Expression;
    use oxc_span::GetSpan;
    let (mut plain, mut behind) = (Vec::new(), Vec::new());
    for (index, argument) in (0u32..).zip(arguments) {
        let Some(raw) = argument else {
            continue;
        };
        let value = crate::functions::unwrapped(raw);
        let through = !std::ptr::eq(value, raw);
        let mut own: Option<String> = None;
        // Each function, and its name as the host's `ArchFunction` names it (finding 5630): an
        // object literal's by its key path, a function expression by its own name, an arrow by
        // none.
        let found: Vec<(&str, u32, u32, Option<Vec<String>>)> = match value {
            Expression::ArrowFunctionExpression(f) => {
                vec![("ArrowFunction", f.span.start, f.span.end, None)]
            }
            Expression::FunctionExpression(f) => {
                own = f.id.as_ref().map(|id| id.name.as_str().to_string());
                vec![("FunctionExpression", f.span.start, f.span.end, None)]
            }
            Expression::ObjectExpression(object) => crate::element_at::object_literal_functions(
                &held.file.path,
                &held.file.text,
                "ObjectLiteralExpression",
                (object.span.start, object.span.end),
                false,
                None,
            )?
            .into_iter()
            .map(|f| (f.node.kind, f.node.start, f.node.end, Some(f.key_path)))
            .collect(),
            _ => Vec::new(),
        };
        let raw_span = raw.span();
        for (kind, start, end, keys) in found {
            // `reachedThroughAWrapper`: a wrapper on the way from the function up to the argument,
            // which for a literal's function may sit around a property's value inside it.
            // The file's walk, read once and only for a literal's functions (whose wrappers sit
            // inside it).
            let wrapped = through
                || (keys.is_some()
                    && wrapper_between(
                        held.file.tree()?,
                        kind,
                        (start, end),
                        (raw_span.start, raw_span.end),
                    ));
            let name = match &keys {
                Some(path) => Some(crate::functions::key_path_name(path)),
                None => own.clone(),
            };
            let mut v = held.node_value(kind, start, end, keys.as_deref());
            v["argIndex"] = json!(index);
            v["name"] = json!(name);
            if wrapped {
                behind.push(v);
            } else {
                plain.push(v);
            }
        }
    }
    Ok(plain.into_iter().chain(behind).collect())
}

/// Whether a value wrapper lies between the node of `kind` at `span` and the argument at `arg`.
fn wrapper_between(
    tree: &crate::ts_kinds::Tree,
    kind: &str,
    span: (u32, u32),
    arg: (u32, u32),
) -> bool {
    let Some(mut at) = tree
        .nodes
        .iter()
        .position(|n| n.kind == kind && (n.start, n.end) == span)
    else {
        return false;
    };
    loop {
        let n = &tree.nodes[at];
        if WRAPPERS.contains(&n.kind) {
            return true;
        }
        if (n.start, n.end) == arg {
            return false;
        }
        match n.parent {
            Some(p) => at = p,
            None => return false,
        }
    }
}

/// The kinds `cyclomaticComplexity` counts as a decision (`DECISION_KINDS`).
const DECISIONS: &[&str] = &[
    "IfStatement",
    "ConditionalExpression",
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoStatement",
    "CatchClause",
    "CaseClause",
];

/// The operators of a binary expression it counts (`LOGICAL_OPERATORS`).
const LOGICAL: &[&str] = &[
    "AmpersandAmpersandToken",
    "BarBarToken",
    "QuestionQuestionToken",
];

/// `cyclomaticComplexity(body)`: 1, and one for each decision and logical operator below it.
fn cyclomatic_complexity(held: &Held) -> Result<u32, String> {
    let (tree, root) = match held.located() {
        Ok(found) => found,
        Err(why) => return decisions_below(held).ok_or(why),
    };
    let mut complexity = 1u32;
    for j in descendants(tree, root) {
        let node = &tree.nodes[j];
        // An operator counts for the binary expression it is the token of, which is a descendant
        // too: not for the node asked about itself.
        if DECISIONS.contains(&node.kind)
            || (LOGICAL.contains(&node.kind)
                && node
                    .parent
                    .is_some_and(|p| p != root && tree.nodes[p].kind == "BinaryExpression"))
        {
            complexity += 1;
        }
    }
    Ok(complexity)
}

/// `cyclomaticComplexity` of a node in a file the walk does not rebuild, off the reader's decision
/// points (as a rule's metric counts a body's) inside the node's span. A decision with the node's
/// own span is the node itself where the node is a decision (not its descendant), else one below it.
fn decisions_below(held: &Held) -> Option<u32> {
    let (start, end) = (held.byte(held.start).ok()?, held.byte(held.end).ok()?);
    let facts = held.file.facts();
    let itself = DECISIONS.contains(&held.kind.as_str()) || held.kind == "BinaryExpression";
    let below = facts
        .decisions
        .iter()
        .filter(|d| start <= d.0 && d.1 <= end && !(itself && **d == (start, end)))
        .count();
    u32::try_from(below).ok().map(|b| 1 + b)
}

/// `linesOfCode(node)`: the lines between its first and last that hold code of its file.
fn lines_of_code(held: &Held) -> u32 {
    let facts = held.file.facts();
    let first = held.line_at(held.start);
    let last = held.line_at(held.start.max(held.end.saturating_sub(1)));
    crate::eval::code_lines_between(&facts.code_lines, first, last)
}

// -------------------------------------------------------------------------------- paths and roots

/// `readsRootRelativePath`: a glob read from the project's root, or from the repository's.
fn reads_root_relative_path(glob: &str) -> bool {
    g::is_project_relative(glob) || g::reads_repo_relative_path(glob)
}

/// The text after `root/` in `path`, where `path` lies under `root`.
fn under(root: &str, path: &str) -> Option<String> {
    let prefix = if root == "/" {
        "/".to_string()
    } else {
        format!("{root}/")
    };
    path.strip_prefix(&prefix).map(str::to_string)
}

/// A source file's path, the tsconfigs its project was built from, and the project's own.
type FileFields<'a> = (String, Option<Vec<&'a str>>, Option<&'a str>);

/// A source file as the host describes it: `{"path", "roots": [tsconfig…] | null, "configFilePath"}`,
/// the tsconfigs its project was built from (`registerProjectRoots`) and the project's own.
fn file_fields(file: &Value) -> Result<FileFields<'_>, String> {
    let path = file["path"]
        .as_str()
        .ok_or("a source file with no path")?
        .replace('\\', "/");
    let roots = file["roots"]
        .as_array()
        .map(|r| r.iter().filter_map(Value::as_str).collect());
    Ok((path, roots, file["configFilePath"].as_str()))
}

/// `rootOf(sourceFile, fallbackTsConfigPath?)`: of the roots its project was built from, the
/// longest holding the file; else the fallback tsconfig's, else the project's own tsconfig's.
fn root_of(file: &Value, fallback: Option<&str>) -> Result<Option<String>, String> {
    let (path, roots, config) = file_fields(file)?;
    if let Some(roots) = roots.filter(|r| !r.is_empty()) {
        let mut containing: Vec<String> = roots
            .iter()
            .filter_map(|t| g::root_from_tsconfig_path(t))
            .filter(|root| under(root, &path).is_some())
            .collect();
        // `sort((a, b) => b.length - a.length)`: stable, so roots of one length keep their order.
        containing.sort_by_key(|r| std::cmp::Reverse(r.encode_utf16().count()));
        return Ok(containing.into_iter().next());
    }
    Ok(match fallback {
        Some(f) => g::root_from_tsconfig_path(f),
        None => config.and_then(g::root_from_tsconfig_path),
    })
}

/// The identity root above the file's tsconfig (`relativeToRepoRoot`'s): the fallback's, else
/// the project's own.
fn repo_root_of_file(file: &Value, fallback: Option<&str>) -> Result<Option<String>, String> {
    let (_, _, config) = file_fields(file)?;
    Ok(match fallback {
        Some(f) => g::repo_root_of(f),
        None => config.and_then(g::repo_root_of),
    })
}

/// `matchesPath(pathGlobMatcher(glob), sourceFile, absolutePath, fallbackTsConfigPath?)`: the path
/// as it is, from the project's root, then from the repository's, a `!` negating over them all
/// (finding 6138).
fn matches_path(
    glob: &str,
    file: &Value,
    path: &str,
    fallback: Option<&str>,
) -> Result<bool, String> {
    matches_path_with(&names_glob(glob)?, file, path, fallback)
}

/// `picomatch(glob)`.
fn path_glob(glob: &str) -> Result<eess_kernel::glob::Glob, String> {
    eess_kernel::glob::Glob::negatable(glob, false)
        .map_err(|e| format!("the glob {glob:?} is not read: {e}"))
}

/// `pathGlobMatcher(glob)`: the glob and the names of a path it reads (finding 6138).
fn names_glob(glob: &str) -> Result<eess_kernel::path_universe::PathGlob, String> {
    eess_kernel::path_universe::PathGlob::file(glob)
        .map_err(|e| format!("the glob {glob:?} is not read: {e}"))
}

/// [`matches_path`] with the glob already read.
fn matches_path_with(
    matcher: &eess_kernel::path_universe::PathGlob,
    file: &Value,
    path: &str,
    fallback: Option<&str>,
) -> Result<bool, String> {
    let root = root_of(file, fallback)?;
    let repo = repo_root_of_file(file, fallback)?;
    let name_under = eess_kernel::path_universe::name_under;
    let from_root = root.as_deref().and_then(|r| name_under(r, path));
    let from_repo = repo.as_deref().and_then(|r| name_under(r, path));
    Ok(matcher.holds(path, from_root, from_repo))
}

/// The answer line of a call, as the seam writes it: `{"value"}` or `{"threw": {"name", "message",
/// …}}`, its text; the stderr apart. A [`Called::Written`] value is written as it was written.
pub fn line(called: Called) -> (String, String) {
    match called {
        Called::Value(v, stderr) => {
            let mut m = Map::new();
            m.insert("value".into(), v);
            (Value::Object(m).to_string(), stderr)
        }
        Called::Written(text, stderr) => (format!("{{\"value\":{text}}}"), stderr),
        Called::Threw(threw) => (json!({ "threw": threw }).to_string(), String::new()),
    }
}

mod adapters;
mod files;
mod models;
mod reads;

#[cfg(test)]
mod tests;
