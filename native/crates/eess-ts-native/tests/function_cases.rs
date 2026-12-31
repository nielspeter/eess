//! The eess-ts pure-function cases (`native/conformance/cases/functions/eess-ts/`, schema
//! `eess-function-cases/1`): every call a test of the package's `pure function (dialect)` seam made
//! to one of its exported functions, as `{ function, input, output | threw }`, replayed against the
//! Rust function of the same contract. A case is judged, or declined with a reason (no Rust
//! counterpart, an input that is not data, module state, the disk). A judged case that differs fails
//! the test unless `known-differences.json` names it with its cause. Recorded answers are never edited.
//!
//!   cargo test -p eess-ts-native --test function_cases -- --nocapture
//!   FUNCTION_CASES=<dir>, EESS_ROOT=<clone>, CONFORMANCE_REPORT=<file> (every case's verdict as JSON).

const PACKAGE: &str = "eess-ts";

/// The functions with a Rust counterpart, by eess-ts's JavaScript name. eess-ts keeps its own copies
/// of two kernel functions; natively both are the kernel crate's.
const MAPPED: &[(&str, &str)] = &[
    (
        "checkAll",
        "eess_kernel::emitter::check_all_empty_violation (checkAll([]): a rule's receipt is the caller's)",
    ),
    (
        "project",
        "eess_kernel::config_error::tsconfig_not_found (a tsconfig that does not exist)",
    ),
    (
        "workspace",
        "eess_kernel::config_error::tsconfig_not_found (a tsconfig that does not exist)",
    ),
    ("hashViolation", "eess_kernel::baseline::hash_violation"),
    (
        "parseExclusionComments",
        "reader::read (Facts::waivers: the kernel's parser behind this dialect's mask)",
    ),
    (
        "applyFilters",
        "eess_kernel::filters::apply_filters (Flavor::TS), each file's directives as reader::waivers_of reads them",
    ),
    ("anyCase", "matchers::any_case"),
    ("tarjanSCC", "eval_rest::tarjan"),
    ("isDeadGlobTree", "glob_eval::is_dead_glob_tree"),
    ("isDeadSite", "glob_eval::is_dead_site"),
    ("globSitesOf", "glob_eval::glob_sites_of"),
    ("syntacticFault", "glob_eval::syntactic_fault"),
    ("diagnoseGlob", "glob_eval::diagnose_glob (no disk set)"),
    ("contradictsAbsence", "glob_eval::contradicts_absence"),
    ("isProjectRelative", "glob_eval::is_project_relative"),
    ("rootFromTsConfigPath", "glob_eval::root_from_tsconfig_path"),
    ("repoRootOf", "glob_eval::repo_root_of"),
    ("anchorIndex", "smells::anchor_index"),
    ("candidatesFor", "eval::candidates_for"),
    (
        "identifyMatches",
        "element_at::identify_matches (of nodes handed in as data: none)",
    ),
    (
        "generateBaseline",
        "eess_kernel::baseline::dialect::generate_baseline (its writes compared, the time masked)",
    ),
    ("parseCliArgs", "cli_args::parse_cli_args"),
    (
        "resetProjectCache",
        "nothing to reset: project::load reads every project anew and this engine keeps no project cache",
    ),
    ("defineConfig", "cli_args::define_config"),
    (
        "ruleFileFailure",
        "rule_file_findings::rule_file_failure, as the host's call asks it (called::answer)",
    ),
    (
        "failureOrViolations",
        "rule_file_findings::failure_or_violations, as the host's call asks it (called::answer)",
    ),
    (
        "attributeToRuleFile",
        "rule_file_findings::attribute_to_rule_file, as the host's call asks it (called::answer)",
    ),
    ("computeSimilarity", "smells::compute_similarity"),
    ("variationBetween", "smells::variation_between"),
    (
        "varianceSummary",
        "smells::render_variation of smells::variation_between",
    ),
];

/// Functions of eess-ts's module state whose native counterpart has none: `resetProjectCache()`
/// clears eess-ts's project and element caches and answers nothing; this engine keeps no cache to
/// clear (finding 3400).
const NO_STATE_HERE: &[&str] = &["resetProjectCache"];

/// The functions whose recorded reads are replayed: the answer is computed from what the disk gave
/// eess-ts, not from the disk the runner sees. `generateBaseline` reads only what did not exist.
/// `project` and `workspace` read only whether each tsconfig exists, judged where the disk answers
/// as it answered eess-ts.
const REPLAYS_READS: &[&str] = &["applyFilters", "generateBaseline", "project", "workspace"];

/// The functions whose writes are part of the answer: run under a staging folder, each written
/// file's text compared with the recorded one.
const REPLAYS_WRITES: &[&str] = &["generateBaseline"];

/// The `generatedAt` value in a baseline file's text, masked: the time it was written.
fn mask_generated_at(text: &str) -> String {
    const KEY: &str = "\"generatedAt\": \"";
    match text.find(KEY) {
        Some(at) => {
            let from = at + KEY.len();
            let to = text[from..].find('"').map_or(text.len(), |end| from + end);
            format!("{}<time>{}", &text[..from], &text[to..])
        }
        None => text.to_string(),
    }
}

/// [`generate_baseline_once`], asked while no `.git` lies in the temporary folder or above it, as
/// the recording found none. Another program may put one there for a moment (bug 1261), longer
/// than one call takes, so a look before and after sees it.
fn generate_baseline(input: &[Value], case: &Value) -> Result<Value, String> {
    let unmarked = || {
        let folder = stage_root::temp_dir();
        folder.ancestors().all(|at| !at.join(".git").exists())
    };
    let answer = (0..100).find_map(|_| {
        let answer = unmarked().then(|| generate_baseline_once(input, case));
        if answer.is_none() || !unmarked() {
            std::thread::sleep(std::time::Duration::from_millis(50));
            return None;
        }
        answer
    });
    assert!(
        answer.is_some(),
        "a `.git` lies in or above the temporary folder: set TMPDIR to another"
    );
    answer.unwrap_or_else(|| Err("no answer".to_string()))
}

/// `generateBaseline(violations, outputPath)`, staged: every path under the folders the call wrote
/// to is moved under a staging folder, the written files read back with the folder taken out.
fn generate_baseline_once(input: &[Value], case: &Value) -> Result<Value, String> {
    if case["reads"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|r| r["exists"] != false)
    {
        return Err("a recorded read found something: the prior file is not staged".into());
    }
    if !arg(input, 2).is_null() {
        return Err("generateBaseline() options (`root`) are not mapped".into());
    }
    let writes = case["writes"].as_array().ok_or("no recorded writes")?;
    let tops: Vec<String> = writes
        .iter()
        .filter(|w| w["op"] == "mkdirSync")
        .filter_map(|w| w["path"].as_str().map(str::to_string))
        .collect();
    let stage = stage_root::temp_dir().join(format!(
        "eess-ts-function-cases-baseline-{}-{}",
        std::process::id(),
        case["key"].as_str().unwrap_or_default()
    ));
    let prefix = stage.display().to_string();
    let staged = |v: &Value| -> Value {
        fn walk(v: &Value, tops: &[String], prefix: &str) -> Value {
            match v {
                Value::String(s) if tops.iter().any(|t| s.starts_with(t.as_str())) => {
                    Value::String(format!("{prefix}{s}"))
                }
                Value::Array(a) => Value::Array(a.iter().map(|x| walk(x, tops, prefix)).collect()),
                Value::Object(o) => Value::Object(
                    o.iter()
                        .map(|(k, x)| (k.clone(), walk(x, tops, prefix)))
                        .collect(),
                ),
                other => other.clone(),
            }
        }
        walk(v, &tops, &prefix)
    };
    let output = staged(&arg(input, 1));
    let run = eess_kernel::Invocation::at(case["cwd"].as_str().unwrap_or("/"));
    let delta = match eess_ts_native::called::answer(
        "generateBaseline",
        &[staged(&arg(input, 0)), output],
        &run,
    )? {
        eess_ts_native::called::Called::Value(v, _) => v,
        eess_ts_native::called::Called::Written(text, _) => serde_json::from_str(&text)
            .map_err(|e| format!("a written answer that is not JSON: {e}"))?,
        eess_ts_native::called::Called::Threw(t) => {
            return Err(format!("the baseline was not written: {}", t["message"]));
        }
    };
    let mut written = Vec::new();
    for w in writes.iter().filter(|w| w["op"] == "writeFileSync") {
        let path = w["path"].as_str().unwrap_or_default();
        let text = fs::read_to_string(format!("{prefix}{path}")).unwrap_or_default();
        written
            .push(json!({ "path": path, "text": mask_generated_at(&text.replace(&prefix, "")) }));
    }
    let _ = fs::remove_dir_all(&stage);
    Ok(json!({
        "value": delta,
        "written": written,
    }))
}

fn value(v: Value) -> Result<Value, String> {
    Ok(json!({ "value": v }))
}
/// A place of the shape stock's clone had when its answers were recorded (seven folders deep, none
/// whose name starts with a dot), naming no machine (finding 6132).
const RECORDED_PLACE: &str = "/recorded/at/seven/folders/deep/stock/eess";

/// `v` with the clone `root` written as [`RECORDED_PLACE`] at the start of every string.
fn at_the_recorded_place(v: &Value, root: &str) -> Value {
    match v {
        Value::String(s) => match s.strip_prefix(root) {
            Some(rest) if !root.is_empty() && (rest.is_empty() || rest.starts_with('/')) => {
                Value::String(format!("{RECORDED_PLACE}{rest}"))
            }
            _ => v.clone(),
        },
        Value::Array(a) => Value::Array(a.iter().map(|x| at_the_recorded_place(x, root)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), at_the_recorded_place(x, root)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn universe(v: &Value) -> Result<eess_ts_native::glob_eval::PathUniverse, String> {
    serde_json::from_value(v.clone()).map_err(|e| format!("not a path universe: {e}"))
}

/// The disk as eess-ts saw it in this call: `existsSync` and `readFileSync` as recorded. A file
/// that was read is parsed as eess-ts's `parseExclusionComments` parses it (the dialect's mask).
struct RecordedWaivers<'c> {
    reads: &'c [Value],
}

impl WaiverSource for RecordedWaivers<'_> {
    fn waivers(&mut self, file: &str) -> Waivers {
        let read = |op: &str| {
            self.reads
                .iter()
                .find(|r| r["op"] == op && r["path"].as_str() == Some(file))
        };
        if file.is_empty() || !read("existsSync").is_some_and(|r| r["exists"] == true) {
            return Waivers::Absent;
        }
        match read("readFileSync") {
            Some(r) => match (r["text"].as_str(), r["error"].as_str()) {
                (Some(text), _) => reader::waivers_of(text, file),
                // Node's message for the code: the read of a directory fails at `read`.
                (_, Some("EISDIR")) => {
                    Waivers::Unreadable("EISDIR: illegal operation on a directory, read".into())
                }
                (_, code) => Waivers::Unreadable(format!("an error not mapped: {code:?}")),
            },
            None => Waivers::Unreadable("the read was not recorded".into()),
        }
    }

    fn read_files(&mut self) -> eess_kernel::filters::ReadFiles {
        eess_kernel::filters::ReadFiles::NamesNone(eess_kernel::filters::NamesNone::HandedNoProject)
    }
}

/// What a rule file threw, from the recorded value (before `plain`, which drops an error's fields):
/// eess's two errors by their name and fields, another error by its message, anything else as
/// `String(value)` writes it.
fn thrown(v: Option<&Value>) -> Result<Thrown, String> {
    let Some(v) = v else {
        return Ok(Thrown::Value("undefined".into()));
    };
    match v {
        Value::Object(o) if o.contains_key("$undefined") => Ok(Thrown::Value("undefined".into())),
        Value::Object(o) if o.contains_key("$error") => {
            let message = o["message"].as_str().unwrap_or_default().to_string();
            let props = &o.get("props").cloned().unwrap_or(Value::Null);
            match (o["$error"].as_str(), props["subject"].as_str()) {
                (Some("ArchConfigError"), Some(subject)) => Ok(Thrown::ConfigError {
                    subject: subject.to_string(),
                    message,
                    cause: props["cause"].get("$error").map(|_| {
                        props["cause"]["message"]
                            .as_str()
                            .unwrap_or_default()
                            .to_string()
                    }),
                }),
                (Some("ArchRuleError"), _) => {
                    let violations =
                        serde_json::from_value(plain(&props["violations"])).map_err(|e| {
                            format!("an ArchRuleError whose violations were not recorded: {e}")
                        })?;
                    Ok(Thrown::RuleError {
                        message,
                        violations,
                    })
                }
                _ => Ok(Thrown::Error { message }),
            }
        }
        Value::String(s) => Ok(Thrown::Value(s.clone())),
        Value::Bool(b) => Ok(Thrown::Value(b.to_string())),
        Value::Null => Ok(Thrown::Value("null".into())),
        Value::Number(n) if n.is_i64() => Ok(Thrown::Value(n.to_string())),
        Value::Object(o) if !o.keys().any(|k| k.starts_with('$')) => {
            Ok(Thrown::Value("[object Object]".into()))
        }
        other => Err(format!(
            "a thrown value String() is not mapped for: {other}"
        )),
    }
}

/// What was thrown as the host hands it (`thrownData`, finding 5988): `{"rule": {"message",
/// "violations"}}`, `{"config": {"subject", "message", "cause"}}`, `{"error": <message>}` or
/// `{"value": <String(error)>}`.
fn thrown_data(t: &Thrown) -> Result<Value, String> {
    Ok(match t {
        Thrown::RuleError {
            message,
            violations,
        } => json!({ "rule": { "message": message, "violations": violations_value(violations)? } }),
        Thrown::ConfigError {
            subject,
            message,
            cause,
        } => json!({ "config": { "subject": subject, "message": message, "cause": cause } }),
        Thrown::Fault { subject, message } => {
            json!({ "fault": { "subject": subject, "message": message } })
        }
        Thrown::Error { message } => json!({ "error": message }),
        Thrown::Value(text) => json!({ "value": text }),
    })
}

fn count_arg(input: &[Value], i: usize) -> Result<f64, String> {
    arg(input, i)
        .as_f64()
        .ok_or_else(|| format!("argument {i} is not a number"))
}

fn violations_value(v: &[eess_kernel::Violation]) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// `applyFilters(violations, ctx)` with the directives of each file the findings name from `source`.
fn apply_filters_with(
    input: &[Value],
    case: &Value,
    source: &mut dyn WaiverSource,
) -> Result<Value, String> {
    let violations: Vec<eess_kernel::Violation> =
        serde_json::from_value(arg(input, 0)).map_err(|e| format!("not violations: {e}"))?;
    let ctx = arg(input, 1);
    if ctx.get("describe").is_some() {
        return Err("a rule sentence handed in as a function".into());
    }
    let exclusions = ctx["exclusions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| match x {
            Value::String(t) => Ok(Exclusion::Text(t.clone())),
            _ => Exclusion::pattern(
                x["$regex"]
                    .as_str()
                    .ok_or("an exclusion that is neither text nor a pattern")?,
                x["flags"].as_str().unwrap_or_default(),
            ),
        })
        .collect::<Result<Vec<_>, String>>()?;
    let text = |v: &Value| v.as_str().map(str::to_string);
    let meta = &ctx["metadata"];
    let context = RuleContext {
        words: eess_kernel::words::TYPESCRIPT,
        reason: text(&ctx["reason"]),
        describe: None,
        id: text(&meta["id"]),
        because: text(&meta["because"]),
        suggestion: text(&meta["suggestion"]),
        docs: text(&meta["docs"]),
        exclusions,
        expect_all_excluded: false,
        expect_empty: false,
        silent: ctx["silentIndices"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n.as_u64().map(|n| n as usize))
            .collect(),
        unstated: Default::default(),
    };
    let mut session = Session::new(case["cwd"].as_str().unwrap_or("/"));
    let filtered = apply_filters(&mut session, violations, &context, source, Flavor::TS);
    Ok(json!({ "value": filtered.kept, "stderr": session.stderr }))
}

/// `eess_ts_native::called`'s answer, the function the host's `{"op": "call"}` asks (finding 5209).
fn via_called(name: &str, input: &[Value]) -> Result<Value, String> {
    let run = eess_kernel::Invocation::of_process();
    Ok(match eess_ts_native::called::answer(name, input, &run)? {
        eess_ts_native::called::Called::Value(v, _) => json!({ "value": v }),
        eess_ts_native::called::Called::Written(text, _) => json!({
            "value": serde_json::from_str::<Value>(&text)
                .map_err(|e| format!("a written answer that is not JSON: {e}"))?
        }),
        eess_ts_native::called::Called::Threw(t) => {
            json!({ "threw": { "name": t["name"], "message": t["message"] } })
        }
    })
}

fn call(name: &str, input: &[Value], case: &Value) -> Result<Value, String> {
    use eess_ts_native::glob_eval as g;
    match name {
        "parseCliArgs" => {
            let args: Vec<String> = arg(input, 0)
                .as_array()
                .ok_or("arguments that are not an array")?
                .iter()
                .map(|a| {
                    a.as_str()
                        .map(str::to_string)
                        .ok_or("an argument that is not text")
                })
                .collect::<Result<_, _>>()?;
            value(eess_ts_native::cli_args::parse_cli_args(&args)?)
        }
        "defineConfig" => value(eess_ts_native::cli_args::define_config(arg(input, 0))),
        // The rule file's findings, as the host's `{"op": "call"}` asks them (finding 5988): what
        // was thrown handed as the host's `thrownData` hands it. `ruleFileFailure` returns the one
        // finding of the list the engine answers, as the host's `const [finding] = …` reads it.
        "ruleFileFailure" | "failureOrViolations" => {
            let mut said = via_called(
                name,
                &[
                    json!(text_arg(input, 0)?),
                    thrown_data(&thrown(input.get(1))?)?,
                    json!(count_arg(input, 2)?),
                ],
            )?;
            if name == "ruleFileFailure" && said.get("value").is_some() {
                said["value"] = said["value"][0].take();
            }
            Ok(said)
        }
        "attributeToRuleFile" => via_called(name, &[arg(input, 0), json!(text_arg(input, 1)?)]),
        // eess-ts's own functions that read or judge, as the host's call asks them (finding 5209).
        "hashViolation" | "parseExclusionComments" => {
            if name == "parseExclusionComments" && !arg(input, 2).is_null() {
                return Err("parse options are not mapped".into());
            }
            via_called(name, input)
        }
        "applyFilters" => {
            let reads = case["reads"].as_array().map_or(&[][..], Vec::as_slice);
            apply_filters_with(input, case, &mut RecordedWaivers { reads })
        }
        "anyCase" => value(json!(eess_ts_native::matchers::any_case(&text_arg(
            input, 0
        )?))),
        "tarjanSCC" => {
            let count = arg(input, 0)
                .as_u64()
                .ok_or("a node count that is not a number")?;
            let mut adjacency: std::collections::HashMap<usize, Vec<usize>> = Default::default();
            for entry in input
                .get(1)
                .and_then(|m| m["$map"].as_array())
                .ok_or("edges that are not a Map")?
            {
                let from = entry[0].as_u64().ok_or("a node that is not a number")?;
                let to = entry[1]
                    .as_array()
                    .ok_or("neighbours that are not a list")?
                    .iter()
                    .map(|n| {
                        n.as_u64()
                            .map(|n| n as usize)
                            .ok_or("a neighbour that is not a number")
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                adjacency.insert(from as usize, to);
            }
            value(json!(eess_ts_native::eval_rest::tarjan(
                count as usize,
                &adjacency
            )))
        }
        "isDeadGlobTree" => {
            let tree = g::GlobTree::read(&arg(input, 0))?;
            value(json!(g::is_dead_glob_tree(
                &tree,
                &universe(&arg(input, 1))?
            )?))
        }
        "isDeadSite" => {
            let site = g::GlobSite::read(&arg(input, 0))?;
            value(json!(g::is_dead_site(&site, &universe(&arg(input, 1))?)?))
        }
        "globSitesOf" => {
            let tree = g::GlobTree::read(&arg(input, 0))?;
            value(Value::Array(
                g::glob_sites_of(&tree)
                    .into_iter()
                    .map(|site| site.written.clone())
                    .collect(),
            ))
        }
        "syntacticFault" => via_called(name, input),
        "diagnoseGlob" => {
            if !arg(input, 2).is_null() {
                return Err("a disk set handed in".into());
            }
            let site = g::GlobSite::read(&arg(input, 0))?;
            // It reads no disk, only the paths it is given, and a glob's `**` crosses no folder
            // whose name starts with a dot: the clone is written at a place of the shape it was
            // recorded at, wherever it is here (finding 6132).
            let paths = at_the_recorded_place(&arg(input, 1), &eess_root());
            let d = g::diagnose_glob(&site, &universe(&paths)?)?;
            value(json!({ "fault": d.fault.as_str(), "onDisk": d.on_disk.map(g::OnDisk::as_str) }))
        }
        "contradictsAbsence" => {
            let name = text_arg(input, 0)?;
            let on_disk = g::OnDisk::parse(&name).ok_or_else(|| format!("on disk {name:?}"))?;
            value(json!(g::contradicts_absence(on_disk)))
        }
        "isProjectRelative" | "rootFromTsConfigPath" | "resolveFlag" => via_called(name, input),
        "repoRootOf" => {
            let path = text_arg(input, 0)?;
            // An absolute tsconfig's root is found by walking up its folders on the disk eess-ts saw,
            // which the recording does not hold (its module cache answered).
            if g::root_from_tsconfig_path(&path).is_some_and(|dir| dir.starts_with('/')) {
                return Err(
                    "reads the disk: the identity root is walked up to, and no read was recorded"
                        .into(),
                );
            }
            via_called(name, input)
        }
        "generateBaseline" => generate_baseline(input, case),
        "resetProjectCache" => value(Value::Null),
        "identifyMatches" => {
            // A node is not data: a call with nodes is an element function's case.
            let nodes = arg(input, 2);
            if nodes.as_array().is_none_or(|n| !n.is_empty()) {
                return Err("nodes handed in".into());
            }
            value(json!(eess_ts_native::element_at::identify_matches(
                &text_arg(input, 0)?,
                &text_arg(input, 1)?,
                &[],
                &text_arg(input, 3)?
            )))
        }
        "candidatesFor" => {
            let (resolved, root) = (arg(input, 1), arg(input, 2));
            value(json!(eess_ts_native::eval::candidates_for(
                &text_arg(input, 0)?,
                resolved.as_str(),
                root.as_str()
            )))
        }
        "anchorIndex" => {
            let members = arg(input, 0);
            let members = members.as_array().ok_or("members that are not a list")?;
            let positions = members
                .iter()
                .map(|m| {
                    Ok(eess_ts_native::smells::BodyPosition {
                        file: m["file"].as_str().ok_or("a position with no file")?,
                        line: m["line"].as_u64().ok_or("a position with no line")?,
                        name: m["name"].as_str(),
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            value(json!(eess_ts_native::smells::anchor_index(&positions)))
        }
        "computeSimilarity" | "variationBetween" => via_called(name, input),
        "varianceSummary" => {
            let pair = arg(input, 0);
            let (a, b) = (pair["fingerprintA"].clone(), pair["fingerprintB"].clone());
            if a.is_null() || b.is_null() {
                return value(json!(""));
            }
            let ((ak, at), (bk, bt)) = (
                eess_ts_native::called::fingerprint(&a)?,
                eess_ts_native::called::fingerprint(&b)?,
            );
            let (at, bt): (Vec<Option<&str>>, Vec<Option<&str>>) = (
                at.iter().map(Option::as_deref).collect(),
                bt.iter().map(Option::as_deref).collect(),
            );
            let variation = eess_ts_native::smells::variation_between((&ak, &at), (&bk, &bt));
            value(json!(eess_ts_native::smells::render_variation(&variation)?))
        }
        "checkAll" => {
            if arg(input, 0)
                .as_array()
                .is_none_or(|rules| !rules.is_empty())
            {
                return Err("rules the caller made: their receipts are the caller's".into());
            }
            let v = eess_kernel::violation::host_object(
                &eess_kernel::emitter::check_all_empty_violation(),
            );
            Ok(json!({ "threw": {
                "name": "ArchRuleError",
                "message": eess_kernel::report::rule_error_message(1, None),
                "violations": [v],
            } }))
        }
        "project" | "workspace" => tsconfig_refused(name, input, case),
        _ => Err("no Rust counterpart".into()),
    }
}

/// `project(path)` or `workspace(paths)` of a tsconfig that does not exist: the refusal, each path
/// resolved from the call's folder and the workspace's sorted as eess-ts sorts them, judged where
/// the disk answers each existence the call read as it answered then.
fn tsconfig_refused(name: &str, input: &[Value], case: &Value) -> Result<Value, String> {
    use eess_kernel::config_error::{TsconfigDoor, tsconfig_not_found};
    if case.get("threw").is_none() {
        return Err(
            "returns a project: the engine's view of it is pinned by the project cases".into(),
        );
    }
    for r in case["reads"].as_array().into_iter().flatten() {
        let path = r["path"]
            .as_str()
            .unwrap_or_default()
            .replace(TOKEN, &eess_root());
        if r["op"] != "existsSync" || Path::new(&path).exists() != (r["exists"] == true) {
            return Err(format!(
                "reads the disk, which answers otherwise now: {path}"
            ));
        }
    }
    let cwd = case["cwd"]
        .as_str()
        .unwrap_or("/")
        .replace(TOKEN, &eess_root());
    let resolve = |p: &Value| -> Result<String, String> {
        let p = p
            .as_str()
            .ok_or("a path that is not a text")?
            .replace(TOKEN, &eess_root());
        Ok(Path::new(&cwd).join(p).display().to_string())
    };
    let (door, mut resolved) = match name {
        "project" => (TsconfigDoor::Project, vec![resolve(&arg(input, 0))?]),
        _ => (
            TsconfigDoor::Workspace,
            arg(input, 0)
                .as_array()
                .ok_or("paths that are not a list")?
                .iter()
                .map(resolve)
                .collect::<Result<Vec<_>, _>>()?,
        ),
    };
    if resolved.is_empty() {
        return Err("no tsconfig: refused by eess-ts before any is read".into());
    }
    resolved.sort();
    match tsconfig_not_found(door, &resolved) {
        Some(e) => Ok(
            json!({ "threw": { "name": "ArchConfigError", "message": e.message.replace(&eess_root(), TOKEN) } }),
        ),
        // Stock threw, and the disk answers every existence it read as it answered then: an
        // answer that every tsconfig exists is a difference, not a decline.
        None => Ok(json!({ "returned": "a project: every tsconfig exists" })),
    }
}

use eess_kernel::filters::{Exclusion, Flavor, RuleContext, WaiverSource, Waivers, apply_filters};
use eess_kernel::session::Session;
use eess_ts_native::reader;
use eess_ts_native::rule_file_findings::Thrown;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde_json::{Map, Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;

const TOKEN: &str = "<EESS>";

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
fn cases_dir() -> PathBuf {
    std::env::var("FUNCTION_CASES")
        .map(PathBuf::from)
        .unwrap_or_else(|_| here().join(format!("../../conformance/cases/functions/{PACKAGE}")))
}
fn eess_root() -> String {
    std::env::var("EESS_ROOT").unwrap_or_else(|_| {
        fs::canonicalize(here().join("../../../native/eess-stock"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    })
}

/// The recorder's tagged JSON as plain JSON (as the kernel runner reads it): `$undefined` dropped
/// from objects (null elsewhere), a Set as its array, an error as `{ name, message, ...its fields }`.
fn plain(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(plain).collect()),
        Value::Object(m) => {
            if m.contains_key("$undefined") || m.contains_key("$hole") {
                return Value::Null;
            }
            if let Some(items) = m.get("$array") {
                return plain(items);
            }
            if let Some(items) = m.get("$set") {
                return plain(items);
            }
            if let Some(name) = m.get("$error") {
                let mut out = Map::new();
                out.insert("name".into(), name.clone());
                out.insert(
                    "message".into(),
                    m.get("message").cloned().unwrap_or(Value::Null),
                );
                return Value::Object(out);
            }
            Value::Object(
                m.iter()
                    .filter(|(_, x)| !x.as_object().is_some_and(|o| o.contains_key("$undefined")))
                    .map(|(k, x)| (k.clone(), plain(x)))
                    .collect(),
            )
        }
        other => other.clone(),
    }
}

/// Key order, absent-or-null-or-false and `3` against `3.0` are not differences.
fn canon(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(canon).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(_, x)| !x.is_null() && **x != Value::Bool(false))
                .map(|(k, x)| (k.clone(), canon(x)))
                .collect::<BTreeMap<_, _>>()
                .into_iter()
                .collect(),
        ),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9.0e15 => json!(f as i64),
            _ => v.clone(),
        },
        other => other.clone(),
    }
}

fn arg(input: &[Value], i: usize) -> Value {
    input.get(i).map(plain).unwrap_or(Value::Null)
}
fn text_arg(input: &[Value], i: usize) -> Result<String, String> {
    arg(input, i)
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| format!("argument {i} is not a string"))
}

enum Verdict {
    Judged { native: Value, recorded: Value },
    Declined(String),
}

/// A recorded value said as a plan's (what `made::made` and the rule reader take): a regular
/// expression `{ regex, flags }`, a value another recorded call made `{ chain: [that call] }`.
fn as_plan(v: &Value) -> Value {
    match v {
        Value::Array(items) => Value::Array(items.iter().map(as_plan).collect()),
        Value::Object(o) => {
            if let Some(source) = o.get("$regex") {
                return json!({ "regex": source, "flags": o.get("flags").cloned().unwrap_or(json!("")) });
            }
            if let Some(m) = o.get("$made") {
                let input: Vec<Value> = m["input"]
                    .as_array()
                    .map(|a| a.iter().map(as_plan).collect())
                    .unwrap_or_default();
                return json!({ "chain": [{ "name": m["function"], "from": "@nielspeter/eess-ts", "args": input }] });
            }
            if o.contains_key("$undefined") {
                return Value::Null;
            }
            Value::Object(o.iter().map(|(k, x)| (k.clone(), as_plan(x))).collect())
        }
        other => other.clone(),
    }
}

/// Whether the value holds one made by another recorded call (`$made`).
fn holds_made(v: &Value) -> bool {
    match v {
        Value::Array(items) => items.iter().any(holds_made),
        Value::Object(o) => o.contains_key("$made") || o.values().any(holds_made),
        _ => false,
    }
}

/// What a stream got, as the case says it (absent: nothing).
fn stream(v: &Value, which: &str) -> Value {
    v.get(which).cloned().unwrap_or(json!(""))
}

/// An eess-ts function that hands back an object of functions (a matcher, a condition, a
/// predicate) or a function (finding 3400): its data and the names of its functions
/// (`made::made`), and every call the test then made of those functions, each as its own answer.
/// A call left to another recorder (`leftTo`: the elements or the element-function cases hold it)
/// is judged there. Returns (native, recorded).
fn made_case(name: &str, case: &Value) -> Result<(Value, Value), String> {
    if ["stateful", "reads", "writes"]
        .iter()
        .any(|k| case.get(*k).is_some())
    {
        return Err("module state or the disk: not mapped for a value with functions".into());
    }
    let output = &case["output"];
    let calls: Vec<&Value> = case["returnedCalls"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c.get("leftTo").is_none())
        .collect();
    for c in &calls {
        let member = match c["member"].as_str() {
            Some("") | None => "the function it returns".to_string(),
            Some(m) => format!("its `{m}`"),
        };
        for side in ["input", "output"] {
            if let Some(kinds) = c[format!("{side}NotData")].as_array() {
                let kinds: Vec<&str> = kinds.iter().filter_map(Value::as_str).collect();
                return Err(format!(
                    "a call of {member}: {side} not data: {}",
                    kinds.join(", ")
                ));
            }
        }
    }
    if output.get("$fn").is_some() {
        return Err("a function handed back: no Rust counterpart".into());
    }
    let module = case["module"].as_str().unwrap_or_default();
    let args: Vec<Value> = case["input"]
        .as_array()
        .map(|a| a.iter().map(as_plan).collect())
        .unwrap_or_default();
    let native_made = eess_ts_native::made::made(name, module, &args)?;
    let recipe =
        json!({ "chain": [{ "name": name, "from": "@nielspeter/eess-ts", "args": args }] });
    let (mut native_calls, mut recorded_calls) = (Vec::new(), Vec::new());
    for c in calls {
        let member = c["member"].as_str().unwrap_or_default();
        if c.get("output").is_none() {
            return Err(format!(
                "a call of its `{member}` threw or was not recorded whole"
            ));
        }
        let native = match member {
            "evaluate" => {
                let input = c["input"].as_array().map_or(&[][..], Vec::as_slice);
                let elements = arg(input, 0);
                if elements.as_array().is_none_or(|e| !e.is_empty()) {
                    return Err("evaluate() of elements handed in as data".into());
                }
                let context = arg(input, 1);
                let answer =
                    eess_ts_native::elements_only::judge(&eess_ts_native::elements_only::Call {
                        method: "evaluate",
                        plan: &recipe,
                        elements: &[],
                        context: &context,
                        tsconfig: &[],
                        workspace: false,
                        held: None,
                        viewed: false,
                    })?;
                match answer {
                    eess_ts_native::elements_only::Answer::Violations(v) => Value::Array(v),
                    eess_ts_native::elements_only::Answer::Value(b) => json!(b),
                    eess_ts_native::elements_only::Answer::Positions(p) => json!(p),
                }
            }
            other => return Err(format!("a call of its `{other}` is not mapped")),
        };
        native_calls.push(json!({ "member": member, "value": native, "stdout": "", "stderr": "" }));
        recorded_calls.push(json!({
            "member": member,
            "value": plain(&c["output"]),
            "stdout": stream(c, "stdout"),
            "stderr": stream(c, "stderr"),
        }));
    }
    Ok((
        json!({ "value": native_made, "stdout": "", "stderr": "", "calls": native_calls }),
        json!({
            "value": plain(output),
            "stdout": stream(case, "stdout"),
            "stderr": stream(case, "stderr"),
            "calls": recorded_calls,
        }),
    ))
}

fn run(case: &Value) -> Verdict {
    let name = case["function"].as_str().unwrap_or_default();
    if case.get("tooLarge").is_some() || case.get("recorderError").is_some() {
        return Verdict::Declined(
            "the recording is incomplete (too large, or the recorder failed)".into(),
        );
    }
    if case.get("madeInAnotherTest").is_some() {
        return Verdict::Declined(
            "a call of a function eess-ts handed back in another test (made at the top of the file)"
                .into(),
        );
    }
    if let Some(kinds) = case.get("inputNotData").or(case.get("outputNotData")) {
        let side = if case.get("inputNotData").is_some() {
            "input"
        } else {
            "output"
        };
        return Verdict::Declined(format!(
            "{side} not data: {}",
            kinds
                .as_array()
                .map(|k| k
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", "))
                .unwrap_or_default()
        ));
    }
    let output = &case["output"];
    if output.get("$members").is_some() || output.get("$fn").is_some() {
        return match made_case(name, case) {
            Ok((native, recorded)) => Verdict::Judged { native, recorded },
            Err(why) => Verdict::Declined(why),
        };
    }
    if holds_made(&case["input"]) {
        return Verdict::Declined("an input another eess-ts call made: not mapped".into());
    }
    if !MAPPED.iter().any(|(n, _)| *n == name) {
        return Verdict::Declined("no Rust counterpart".into());
    }
    if case.get("stateful").is_some() && !NO_STATE_HERE.contains(&name) {
        return Verdict::Declined("module state: the answer depends on earlier calls".into());
    }
    if case.get("writes").is_some() && !REPLAYS_WRITES.contains(&name) {
        return Verdict::Declined("writes files".into());
    }
    if case.get("reads").is_some() && !REPLAYS_READS.contains(&name) {
        return Verdict::Declined("reads the disk".into());
    }
    let input: Vec<Value> = case["input"].as_array().cloned().unwrap_or_default();
    let recorded = match case.get("threw") {
        Some(t) => json!({ "threw": { "name": plain(t)["name"], "message": plain(t)["message"] } }),
        None => json!({ "value": case.get("output").map(plain).unwrap_or(Value::Null) }),
    };
    // What a function writes to stderr, or to files, is part of its answer where the runner hears it.
    let recorded = match (name, recorded) {
        ("applyFilters", Value::Object(mut o)) => {
            o.insert(
                "stderr".into(),
                case.get("stderr").cloned().unwrap_or(json!("")),
            );
            Value::Object(o)
        }
        // The finding `checkAll([])` throws, whole.
        ("checkAll", Value::Object(mut o)) if o.contains_key("threw") => {
            o["threw"]["violations"] = case["threw"]["props"]["violations"].clone();
            Value::Object(o)
        }
        ("generateBaseline", Value::Object(mut o)) => {
            let written: Vec<Value> = case["writes"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|w| w["op"] == "writeFileSync")
                .map(|w| json!({ "path": w["path"], "text": mask_generated_at(w["text"].as_str().unwrap_or_default()) }))
                .collect();
            o.insert("written".into(), Value::Array(written));
            Value::Object(o)
        }
        (_, other) => other,
    };
    match call(name, &input, case) {
        Ok(native) => Verdict::Judged { native, recorded },
        Err(why) => Verdict::Declined(why),
    }
}

/// Whether the disk the runner sees answers every read a case recorded as it answered eess-ts.
fn disk_as_recorded(case: &Value) -> bool {
    case["reads"].as_array().into_iter().flatten().all(|r| {
        let path = std::path::Path::new(r["path"].as_str().unwrap_or_default());
        match (r["op"].as_str(), r["text"].as_str(), r["error"].as_str()) {
            (Some("existsSync"), _, _) => path.exists() == (r["exists"] == true),
            (Some("readFileSync"), Some(text), _) => {
                fs::read(path).is_ok_and(|b| String::from_utf8_lossy(&b) == text)
            }
            (Some("readFileSync"), None, Some("EISDIR")) => path.is_dir(),
            _ => false,
        }
    })
}

/// eess-ts's `applyFilters` cases replayed through the engine's own reading of the disk (the files
/// a run's findings name that its project did not load), where the disk is still as eess-ts read
/// it: each file behind the TypeScript mask, and a file that exists and cannot be read said on
/// stderr with Node's message (finding 2403).
#[test]
fn apply_filters_through_the_engines_disk() {
    let dir = cases_dir();
    let root = eess_root();
    let text = fs::read_to_string(dir.join("applyFilters.json")).expect("applyFilters cases");
    let doc: Value = serde_json::from_str(&text.replace(TOKEN, &root)).expect("case json");
    let project = eess_ts_native::project::Project {
        config_path: String::new(),
        custom_conditions: Vec::new(),
        maps_paths: false,
        takes_js: eess_ts_native::project::TakesJs::NONE,
        roots: Vec::new(),
        brought_in: std::sync::Arc::default(),
        files: Vec::new(),
        held: None,
        exports: std::sync::OnceLock::new(),
        type_packages: Some(Vec::new()),
        read: 0,
        content: String::new(),
        text_keys: Vec::new(),
    };
    let index = std::collections::HashMap::new();
    // The cases answered otherwise on purpose: `known-differences.json`'s `cases`, as `function_cases`
    // reads it; a listed case that answers as recorded here fails too.
    let known: Map<String, Value> = fs::read_to_string(dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["cases"].as_object().cloned())
        .unwrap_or_default();
    let mut used = known::KnownUse::new(
        "known-differences.json `cases` (applyFilters through the engine's disk)",
        known.keys().cloned(),
        &dir,
        &["cases"],
    );
    let (mut judged, mut differing) = (0, Vec::new());
    for case in doc["cases"].as_array().into_iter().flatten() {
        if case.get("inputNotData").is_some()
            || case.get("outputNotData").is_some()
            || case.get("threw").is_some()
            || !disk_as_recorded(case)
        {
            continue;
        }
        let input: Vec<Value> = case["input"].as_array().cloned().unwrap_or_default();
        let mut source = eess_ts_native::eval::ProjectWaivers {
            project: &project,
            index: &index,
            others: Default::default(),
        };
        let Ok(native) = apply_filters_with(&input, case, &mut source) else {
            continue;
        };
        judged += 1;
        let recorded = json!({
            "value": case.get("output").map(plain).unwrap_or(Value::Null),
            "stderr": case.get("stderr").cloned().unwrap_or(json!("")),
        });
        let key = case["key"].as_str().unwrap_or_default();
        let differs = canon(&native) != canon(&recorded);
        used.saw(key, Ok(differs), &|| canon(&native));
        if differs && !known.contains_key(key) && !used.is_decided(key) {
            differing.push(format!(
                "{}: native {} recorded {}",
                case["key"].as_str().unwrap_or_default(),
                canon(&native),
                canon(&recorded)
            ));
        }
    }
    println!(
        "applyFilters through the engine's disk: judged {judged}, differing {}",
        differing.len()
    );
    assert!(
        judged > 0,
        "no applyFilters case found the disk as recorded"
    );
    assert!(differing.is_empty(), "{differing:#?}");
    // A listed case that answers as recorded here fails, and so does a decided one whose answer is
    // not the pinned one; this test judges only the cases that find the disk as recorded.
    used.check(false);
}

#[test]
fn function_cases() {
    let started = Instant::now();
    let dir = cases_dir();
    let root = eess_root();
    let known: Map<String, Value> = fs::read_to_string(dir.join("known-differences.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v["cases"].as_object().cloned())
        .unwrap_or_default();
    let mut known_used = known::KnownUse::new(
        "known-differences.json `cases`",
        known.keys().cloned(),
        &dir,
        &["cases"],
    );
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    files.retain(|p| {
        p.extension().is_some_and(|e| e == "json")
            && p.file_name()
                .is_some_and(|n| n != "known-differences.json" && n != "decided.json")
    });
    files.sort();
    assert!(!files.is_empty(), "no cases under {}", dir.display());
    let mut rows = Vec::new();
    let mut per: BTreeMap<String, [usize; 4]> = BTreeMap::new(); // judged, identical, differing, declined
    let mut unexplained = Vec::new();
    for file in &files {
        let doc: Value = serde_json::from_str(
            &fs::read_to_string(file)
                .expect("case file")
                .replace(TOKEN, &root),
        )
        .expect("case json");
        for case in doc["cases"].as_array().into_iter().flatten() {
            let name = case["function"].as_str().unwrap_or_default().to_string();
            let key = case["key"].as_str().unwrap_or_default().to_string();
            let tally = per.entry(name.clone()).or_default();
            let (status, detail) = match run(case) {
                Verdict::Declined(why) => {
                    known_used.saw(&key, Err(&why[..]), &|| Value::Null);
                    tally[3] += 1;
                    ("declined", json!(why))
                }
                Verdict::Judged { native, recorded } => {
                    tally[0] += 1;
                    let (a, b) = (canon(&native), canon(&recorded));
                    if a == b {
                        tally[1] += 1;
                        known_used.saw(&key, Ok(false), &|| Value::Null);
                        ("identical", Value::Null)
                    } else {
                        tally[2] += 1;
                        known_used.saw(&key, Ok(true), &|| a.clone());
                        if !known.contains_key(&key) && !known_used.is_decided(&key) {
                            unexplained.push(format!("{name} {key}"));
                        }
                        (
                            "different",
                            json!({ "native": a, "recorded": b, "known": known.get(&key) }),
                        )
                    }
                }
            };
            rows.push(json!({ "function": name, "key": key, "status": status, "detail": detail, "test": case["tests"][0] }));
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    println!("{} pure-function cases", PACKAGE);
    println!(
        "{:<32} {:>6} {:>6} {:>9} {:>9} {:>9}  rust",
        "function", "cases", "judged", "identical", "differing", "declined"
    );
    for (name, [j, i, d, x]) in &per {
        let rust = MAPPED
            .iter()
            .find(|(n, _)| n == name)
            .map_or("none", |(_, r)| r);
        println!(
            "{name:<32} {:>6} {j:>6} {i:>9} {d:>9} {x:>9}  {rust}",
            j + x
        );
    }
    let total = |k: usize| per.values().map(|t| t[k]).sum::<usize>();
    println!(
        "cases {}; judged {}; identical {}; differing {} (unexplained {}); declined {}; {seconds:.2} s",
        rows.len(),
        total(0),
        total(1),
        total(2),
        unexplained.len(),
        total(3)
    );
    let mut reasons: BTreeMap<String, usize> = BTreeMap::new();
    for r in rows.iter().filter(|r| r["status"] == "declined") {
        *reasons
            .entry(
                r["detail"]
                    .as_str()
                    .unwrap_or_default()
                    .split(':')
                    .next()
                    .unwrap_or_default()
                    .to_string(),
            )
            .or_default() += 1;
    }
    println!("declined by reason: {reasons:?}");
    if let Ok(out) = std::env::var("CONFORMANCE_REPORT") {
        fs::write(
            out,
            serde_json::to_string_pretty(&json!({ "seconds": seconds, "rows": rows })).unwrap(),
        )
        .expect("report");
    }
    assert!(
        unexplained.is_empty(),
        "{} judged cases differ and are not in known-differences.json: {:?}",
        unexplained.len(),
        &unexplained[..unexplained.len().min(20)]
    );
    known_used.check(true);
}
