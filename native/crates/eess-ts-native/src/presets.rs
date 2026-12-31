//! eess-ts's five presets (`packages/ts/src/presets/`), expanded natively (finding 3700).
//!
//! A preset is a function of its options: `recommended(p, { overrides })` builds a handful of rules
//! with eess-ts's own builders and hands them to `deliver`, which returns them (`report:
//! 'builders'`) or runs them and reports (`'throw'`, the default, `'return'`, `'warn'`). A plan (a
//! rule file as the recorder writes it) therefore names the call, not the rules:
//! `{ "chain": [{ "name": "recommended", "from": "@nielspeter/eess-ts/presets", "args": [project, options] }] }`.
//! [`expand`] reads the same options as the TypeScript does and builds the same list, in the same
//! order: each rule as the chain the rule recorder writes it with (`modules(p).that()…rule({…})
//! .asSeverity(…)`), which [`crate::eval::rule_of`] reads like any recorded rule, and each
//! configuration finding the preset makes itself (an unknown override key, an `expectEmpty` id that
//! binds to nothing, a discovery that found nothing, a preset that built nothing, a dead `ruleFiles`
//! entry) as the fixed receipt it is.
//!
//! What is not data, or not read as eess-ts would read it, is declined by a named reason: an option
//! holding a function, an option of a type the TypeScript does not take, an object whose keys
//! JavaScript would order differently from how they are written (integer-like keys).
use eess_kernel::collect_result::merge_collect_results;
use eess_kernel::config_error::{ModeValue, ReadMode, read_report_mode};
use eess_kernel::report::{
    OutputFormat, PresetReportOptions, ReportMode, RuleError, finish_preset, unknown_override_line,
};
use eess_kernel::violation::UNSUPPRESSABLE;
use eess_kernel::{CollectResult, Evidence, Session, Severity, Violation};
use serde_json::{Map, Value, json};

use crate::eval::{path_glob, under};
use crate::project::Project;

const ENTRY: &str = "@nielspeter/eess-ts";
const PRESETS_ENTRY: &str = "@nielspeter/eess-ts/presets";
/// The id of the rules that `layeredArchitecture()` makes of its `restrictedPackages`, one for each package.
pub(crate) const RESTRICTED_PACKAGES: &str = "preset/layered/restricted-packages";
/// The ids of the rules whose `onlyImportFrom()` has the folder of the rule first, and the caller's `shared` after it.
pub(crate) const OWN_FOLDER_FIRST: [&str; 2] = [
    "preset/layered/innermost-isolation",
    "preset/boundaries/no-cross-boundary",
];

/// The five presets, by the name eess-ts exports them under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    AgentGuardrails,
    Recommended,
    LayeredArchitecture,
    DataLayerIsolation,
    StrictBoundaries,
}

impl Preset {
    pub fn parse(name: &str) -> Option<Preset> {
        Some(match name {
            "agentGuardrails" => Preset::AgentGuardrails,
            "recommended" => Preset::Recommended,
            "layeredArchitecture" => Preset::LayeredArchitecture,
            "dataLayerIsolation" => Preset::DataLayerIsolation,
            "strictBoundaries" => Preset::StrictBoundaries,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Preset::AgentGuardrails => "agentGuardrails",
            Preset::Recommended => "recommended",
            Preset::LayeredArchitecture => "layeredArchitecture",
            Preset::DataLayerIsolation => "dataLayerIsolation",
            Preset::StrictBoundaries => "strictBoundaries",
        }
    }
}

/// A preset's call, as a plan names it: the preset, its project (a `project()`/`workspace()`
/// chain) and its options (`{}` when the call passed none).
pub struct Call<'a> {
    pub preset: Preset,
    pub project: &'a Value,
    pub options: Options<'a>,
}

/// A plan that is a preset's call: `None` for any other plan; `Err` for a preset's call this reader
/// cannot read.
pub fn call_of(plan: &Value) -> Option<Result<Call<'_>, String>> {
    let [step] = plan.get("chain")?.as_array()?.as_slice() else {
        return None;
    };
    let preset = Preset::parse(step.get("name")?.as_str()?)?;
    if !matches!(
        step.get("from").and_then(Value::as_str),
        Some(ENTRY | PRESETS_ENTRY)
    ) {
        return None;
    }
    let args = step.get("args").and_then(Value::as_array);
    Some((|| {
        let args = args.ok_or_else(|| format!("{}() named but not called", preset.name()))?;
        let project = args
            .first()
            .filter(|p| p.get("chain").is_some() || p.get("held").is_some())
            .ok_or_else(|| format!("{}() of a value that is not a project", preset.name()))?;
        let options = match args.get(1) {
            None | Some(Value::Null) => Options::none(),
            Some(Value::Object(o)) => Options::of(o)?,
            Some(_) => {
                return Err(format!(
                    "{}() with options that are not an object",
                    preset.name()
                ));
            }
        };
        Ok(Call {
            preset,
            project,
            options,
        })
    })())
}

static EMPTY: std::sync::LazyLock<Map<String, Value>> = std::sync::LazyLock::new(Map::new);

/// A preset's options as JavaScript reads them: `undefined` and `null` are both absent (the
/// recorder writes `undefined` as `null`), and a flag is read for truthiness.
pub struct Options<'a>(&'a Map<String, Value>);

impl<'a> Options<'a> {
    fn none() -> Options<'static> {
        Options(&EMPTY)
    }
    fn of(map: &'a Map<String, Value>) -> Result<Options<'a>, String> {
        if let Some(key) = map.iter().find(|(_, v)| not_data(v)).map(|(k, _)| k) {
            return Err(format!(
                "the preset's option {key} is not data (a function or an object with functions)"
            ));
        }
        Ok(Options(map))
    }
    fn get(&self, key: &str) -> Option<&'a Value> {
        self.0.get(key).filter(|v| !v.is_null())
    }
    /// `options.x` in an `if`.
    fn truthy(&self, key: &str) -> bool {
        match self.get(key) {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(Value::Number(n)) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
            Some(Value::String(s)) => !s.is_empty(),
            Some(_) => true,
        }
    }
    /// `options.x ?? []`, a list of texts.
    fn texts(&self, key: &str) -> Result<Vec<String>, String> {
        match self.get(key) {
            None => Ok(Vec::new()),
            Some(Value::Array(items)) => items
                .iter()
                .map(|v| {
                    v.as_str().map(str::to_string).ok_or_else(|| {
                        format!("the preset's option {key} holds a value that is not text")
                    })
                })
                .collect(),
            Some(_) => Err(format!("the preset's option {key} is not a list")),
        }
    }
    /// `options.x`, a text eess-ts hands to a glob or a name.
    fn text(&self, key: &str) -> Result<Option<&'a str>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s)),
            Some(_) => Err(format!("the preset's option {key} is not text")),
        }
    }
    fn required(&self, key: &str) -> Result<&'a str, String> {
        self.text(key)?
            .ok_or_else(|| format!("the preset's required option {key} is absent"))
    }
    /// An object whose key order the preset reads (`layers`, `restrictedPackages`, `overrides`).
    fn object(&self, key: &str) -> Result<Option<&'a Map<String, Value>>, String> {
        match self.get(key) {
            None => Ok(None),
            Some(Value::Object(o)) => {
                if o.keys().any(|k| integer_like(k)) {
                    return Err(format!(
                        "the preset's option {key} has a key JavaScript orders before the others (an integer), which the plan does not keep"
                    ));
                }
                Ok(Some(o))
            }
            Some(_) => Err(format!("the preset's option {key} is not an object")),
        }
    }
    /// `config?.overrides?.[id] ?? fallback`
    fn severity(&self, id: &str, fallback: Level) -> Result<Level, String> {
        let Some(overrides) = self.object("overrides")? else {
            return Ok(fallback);
        };
        match overrides.get(id) {
            None | Some(Value::Null) => Ok(fallback),
            Some(Value::String(s)) => Level::parse(s).ok_or_else(|| {
                format!("the override of {id} is '{s}', which is not 'error', 'warn' or 'off'")
            }),
            Some(_) => Err(format!("the override of {id} is not text")),
        }
    }
    /// `config.importOptions ?? {}`
    fn import_options(&self) -> Value {
        self.get("importOptions")
            .cloned()
            .unwrap_or_else(|| json!({}))
    }
}

fn not_data(value: &Value) -> bool {
    match value {
        Value::Object(o) => o.contains_key("opaque") || o.values().any(not_data),
        Value::Array(items) => items.iter().any(not_data),
        _ => false,
    }
}

/// A key JavaScript lists before the others in an object: an array index.
fn integer_like(key: &str) -> bool {
    key == "0"
        || (!key.is_empty()
            && !key.starts_with('0')
            && key.len() <= 10
            && key.bytes().all(|b| b.is_ascii_digit()))
}

/// `RuleSeverity`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Error,
    Warn,
    Off,
}

impl Level {
    fn parse(text: &str) -> Option<Level> {
        Some(match text {
            "error" => Level::Error,
            "warn" => Level::Warn,
            "off" => Level::Off,
            _ => return None,
        })
    }
    fn as_str(self) -> &'static str {
        match self {
            Level::Error => "error",
            Level::Warn => "warn",
            Level::Off => "off",
        }
    }
}

/// One element of a preset's expansion, in the order eess-ts hands them to `deliver`.
#[derive(Clone, Debug)]
pub enum Built {
    /// A rule, as the recorder writes one: `{ "chain": [...] }`.
    Rule(Value),
    /// A configuration finding the preset made itself (`{ violations: () => collectResult([…]) }`).
    Configuration(CollectResult),
}

impl Built {
    /// As the preset cases write it (`proto/conformance/record/presets-merge.mjs`).
    pub fn as_case(&self) -> Value {
        match self {
            Built::Rule(plan) => plan.clone(),
            Built::Configuration(receipt) => json!({ "configuration": {
                "violations": receipt.violations,
                "examined": receipt.evidence.as_ref().map(|e| e.examined),
            } }),
        }
    }
}

/// The id a built rule's `.rule({ id })` step names.
pub fn rule_id(plan: &Value) -> String {
    plan["chain"]
        .as_array()
        .into_iter()
        .flatten()
        .rfind(|s| s["name"] == "rule")
        .and_then(|s| s["args"][0]["id"].as_str())
        .unwrap_or(crate::eval::NO_ID)
        .to_string()
}

/// How the preset delivers what it built (`deliver`'s `report`, read by the kernel's one reader).
#[derive(Clone, Debug, PartialEq)]
pub enum Delivery {
    /// `report: 'builders'`: the builders, run by the caller.
    Builders,
    /// Run here and reported in this mode.
    Run(ReportMode),
    /// An unknown mode: `ArchConfigError`, thrown when the preset is called.
    Refused(String),
}

pub struct Expansion {
    pub preset: Preset,
    pub built: Vec<Built>,
    /// What `validateOverrides` wrote to stderr while the preset ran, one line each.
    pub warnings: Vec<String>,
    pub delivery: Delivery,
    /// `options.format` and `options.reason`, for the emitting modes.
    pub format: OutputFormat,
    pub reason: Option<String>,
}

/// Whether expanding this call reads its project's files: boundary discovery, and the `ruleFiles`
/// check of `agentGuardrails`.
pub fn needs_project(call: &Call) -> bool {
    match call.preset {
        Preset::StrictBoundaries => true,
        Preset::AgentGuardrails => {
            call.options.get("noVerdictOutsideRules") == Some(&Value::Bool(true))
                && call
                    .options
                    .get("ruleFiles")
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty())
        }
        _ => false,
    }
}

/// What a preset builds from these options, and how it delivers it. `project` is the call's project
/// loaded, which [`needs_project`] says when it is read.
pub fn expand(call: &Call, project: Option<&Project>) -> Result<Expansion, String> {
    let mut x = Expander {
        call,
        project,
        built: Vec::new(),
        constructed: Vec::new(),
        warnings: Vec::new(),
    };
    let built = match call.preset {
        Preset::Recommended => x.recommended()?,
        Preset::AgentGuardrails => x.agent_guardrails()?,
        Preset::LayeredArchitecture => x.layered()?,
        Preset::DataLayerIsolation => x.data_layer()?,
        Preset::StrictBoundaries => x.boundaries()?,
    };
    let options = &call.options;
    let report = match options.get("report") {
        None => ModeValue::Absent,
        Some(Value::String(s)) => ModeValue::Text(s),
        Some(Value::Bool(b)) => ModeValue::Bool(*b),
        Some(Value::Number(n)) => {
            ModeValue::Number(crate::eval::js_number(n.as_f64().unwrap_or(0.0)))
        }
        Some(_) => ModeValue::Other("object"),
    };
    let delivery = match read_report_mode(&report, &["builders"]) {
        Ok(ReadMode::Extra(_)) => Delivery::Builders,
        Ok(ReadMode::Mode(mode)) => Delivery::Run(mode),
        Err(e) => Delivery::Refused(e.message),
    };
    // As stock's report reads a preset's own option: `auto` is the terminal report, which only the
    // command lines resolve with `detectFormat()` (finding 5967).
    let format = match options.text("format")? {
        None => OutputFormat::Terminal,
        Some(f) => OutputFormat::of_option(f)
            .ok_or_else(|| format!("the preset's format {f:?} is not an output format"))?,
    };
    Ok(Expansion {
        preset: call.preset,
        built,
        warnings: x.warnings,
        delivery,
        format,
        reason: options.text("reason")?.map(str::to_string),
    })
}

/// A rule's metadata, as a preset writes it.
struct Meta<'m> {
    id: &'m str,
    because: &'m str,
    suggestion: &'m str,
    imperative: &'m str,
}

/// The `agentGuardrails` flags that each add a rule satisfying one condition over the modules or
/// functions of `src`: the flag, what the rule selects, the condition, and the rule's words.
const AGENT_CONDITIONS: [(&str, &str, &str, Meta<'static>); 3] = [
    (
        "noGenericErrors",
        "modules",
        "moduleNoGenericErrors",
        Meta {
            id: "preset/agent/no-generic-errors",
            because: "a generic Error loses the type/context callers need to handle it",
            suggestion: "throw a domain-specific error (NotFoundError, ValidationError, …)",
            imperative: "Do NOT throw new Error() — throw a domain-specific error class",
        },
    ),
    (
        "noStubs",
        "functions",
        "noStubComments",
        Meta {
            id: "preset/agent/no-stubs",
            because: "stub comments (TODO/FIXME/\"not implemented\") ship unfinished work",
            suggestion: "implement the body or remove the stub before committing",
            imperative: "Do NOT leave stub comments (TODO/FIXME/\"not implemented\") in a function body",
        },
    ),
    (
        "noEmptyBodies",
        "functions",
        "noEmptyBodies",
        Meta {
            id: "preset/agent/no-empty-bodies",
            because: "an empty function body is almost always an unfinished stub",
            suggestion: "implement the body — every function must have at least one statement",
            imperative: "Do NOT leave a function body empty",
        },
    ),
];

/// `noVerdictOutsideRules`' rule: the modules of `src` outside the rule files only import eess as
/// a type, and call no emitter.
fn no_verdict_outside_rules(p: &Value, src: &str, rule_files: &[String]) -> Vec<Value> {
    let exempt: Vec<Value> = rule_files
        .iter()
        .map(|g| made("resideInFile", vec![json!(g)]))
        .collect();
    vec![
        entry("modules", vec![p.clone()]),
        step("that", Vec::new()),
        step("resideInFile", vec![json!(src)]),
        step("and", Vec::new()),
        step("satisfy", vec![made("not", vec![made("or", exempt)])]),
        step("should", Vec::new()),
        step(
            "onlyHaveTypeImportsFrom",
            [
                "@nielspeter/eess",
                "@nielspeter/eess/**",
                "@nielspeter/eess-*",
                "@nielspeter/eess-*/**",
            ]
            .iter()
            .map(|s| json!(s))
            .collect(),
        ),
        step("andShould", Vec::new()),
        step(
            "notContain",
            vec![made(
                "call",
                vec![
                    json!({ "regex": "(^|\\.)(finishPreset|reportViolations|throwIfViolations)$", "flags": "" }),
                ],
            )],
        ),
    ]
}

/// A value built by one call of an eess-ts export: `{ chain: [{ name, from, args }] }`.
fn made(name: &str, args: Vec<Value>) -> Value {
    json!({ "chain": [entry(name, args)] })
}
fn entry(name: &str, args: Vec<Value>) -> Value {
    let mut entry = serde_json::Map::new();
    entry.insert("name".into(), name.into());
    entry.insert("from".into(), ENTRY.into());
    entry.insert("args".into(), Value::Array(args));
    Value::Object(entry)
}
fn step(name: &str, args: Vec<Value>) -> Value {
    let mut step = serde_json::Map::new();
    step.insert("name".into(), name.into());
    step.insert("args".into(), Value::Array(args));
    Value::Object(step)
}
fn texts(list: &[String]) -> Value {
    Value::Array(list.iter().map(|s| Value::String(s.clone())).collect())
}
/// `atPath(glob, option)` (presets/shared.ts)
fn at_path(glob: &str, option: &str) -> Value {
    json!({ "chain": [{ "name": "atPath", "from": PRESETS_ENTRY, "args": [glob, option] }] })
}

/// A configuration finding of a preset: `examined: 0`, and no filter removes it.
/// `agentGuardrails`' `ruleFilesFindings(p, options)`: each `ruleFiles` entry that matches no file
/// of the project's universe, asked on its own at positive polarity, as its finding (also asked by
/// the host's own run of the preset: `called`'s `ruleFilesFindings`, finding 5320).
pub fn rule_files_violations(
    declared: &[String],
    universe: &crate::glob_eval::PathUniverse,
) -> Result<Vec<Violation>, String> {
    let mut dead = Vec::new();
    for glob in declared {
        let base = if crate::glob_eval::is_project_relative(glob) {
            "normalized"
        } else {
            "absolute"
        };
        let site = crate::glob_eval::GlobSite::read(&json!({
            "glob": glob,
            "kind": "file-path",
            "base": base,
            "position": "discovery",
            "origin": format!("ruleFiles entry \"{glob}\""),
        }))?;
        if crate::glob_eval::is_dead_site(&site, universe)? {
            dead.push(glob);
        }
    }
    Ok(dead.iter()
        .map(|glob| finding(
            format!("preset ruleFiles '{glob}'"),
            "preset/agent/rule-files-matches-nothing".to_string(),
            (*glob).clone(),
            format!("ruleFiles entry '{glob}' matches no file in this project, so it exempts nothing."),
            "an exemption that exempts nothing is not a weaker exemption, it is a typo — and the rule it was meant to quiet will red the very files the entry names, sending the reader back to a list that already says what they meant",
            format!("Correct the glob or remove it. An unanchored glob like 'scripts/**' is matched against the path relative to your tsconfig root, so it is already correct for a top-level directory; '**/scripts/**' matches one at any depth. Check the spelling and the depth before widening. {UNSUPPRESSABLE}"),
        ))
        .collect())
}

fn configuration(violations: Vec<Violation>) -> Built {
    Built::Configuration(CollectResult::new(violations, Evidence::examined(0)))
}
fn finding(
    rule: String,
    rule_id: String,
    element: String,
    message: String,
    because: &str,
    suggestion: String,
) -> Violation {
    Violation {
        rule,
        rule_id: Some(rule_id),
        element,
        file: String::new(),
        line: 0,
        to_line: 0,
        related_files: None,
        message,
        identity: None,
        measured: None,
        measured_unit: None,
        because: Some(because.to_string()),
        code_frame: None,
        suggestion: Some(suggestion),
        docs: None,
        severity: None,
        bypass_filters: true,
        keys: None,
        written: None,
        fix: None,
    }
}

/// The first occurrence of each, in order (`[...new Set(list)]`).
fn unique(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in list {
        if !out.contains(item) {
            out.push(item.clone());
        }
    }
    out
}

struct Expander<'c, 'p> {
    call: &'c Call<'c>,
    project: Option<&'p Project>,
    built: Vec<Built>,
    /// The ids of the rules built, in order (`constructed`).
    constructed: Vec<String>,
    warnings: Vec<String>,
}

impl<'c> Expander<'c, '_> {
    fn options(&self) -> &'c Options<'c> {
        let call: &'c Call<'c> = self.call;
        &call.options
    }
    fn p(&self) -> Value {
        self.call.project.clone()
    }

    /// `builder.rule({ ...meta, declarationSpelling }).asSeverity(level)`, then `.expectEmpty()` when
    /// the options declare the id (`declareEmptyIfListed`).
    fn finish(&self, mut steps: Vec<Value>, meta: &Meta, level: Level) -> Result<Value, String> {
        steps.push(step(
            "rule",
            vec![json!({
                "id": meta.id,
                "because": meta.because,
                "suggestion": meta.suggestion,
                "imperative": meta.imperative,
                "declarationSpelling": format!("expectEmpty: ['{}'] in this preset's options", meta.id),
            })],
        ));
        steps.push(step("asSeverity", vec![json!(level.as_str())]));
        if self
            .options()
            .texts("expectEmpty")?
            .iter()
            .any(|d| d == meta.id)
        {
            steps.push(step("expectEmpty", Vec::new()));
        }
        Ok(json!({ "chain": steps }))
    }

    /// `collectRule(builder, meta, default, config, constructed)`, and the `push` helper of
    /// `agentGuardrails` and the loop of `recommended`, which do the same.
    fn collect(&mut self, steps: Vec<Value>, meta: &Meta, fallback: Level) -> Result<(), String> {
        let level = self.options().severity(meta.id, fallback)?;
        if level == Level::Off {
            return Ok(());
        }
        self.constructed.push(meta.id.to_string());
        let rule = self.finish(steps, meta, level)?;
        self.built.push(Built::Rule(rule));
        Ok(())
    }

    /// `validateOverrides(overrides, knownIds)` (its stderr lines) and `overrideFindings`.
    fn override_findings(&mut self, known: &[String]) -> Result<Vec<Built>, String> {
        let Some(overrides) = self.options().object("overrides")? else {
            return Ok(Vec::new());
        };
        let unknown: Vec<&String> = overrides.keys().filter(|k| !known.contains(k)).collect();
        for key in &unknown {
            self.warnings
                .push(unknown_override_line(key, &known.join(", ")));
        }
        if unknown.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![configuration(
            unknown
                .iter()
                .map(|key| finding(
                    format!("preset override '{key}'"),
                    format!("preset/override/{key}"),
                    (*key).clone(),
                    format!("Override key '{key}' matches no rule in this preset, so it does nothing — the severity you set was never applied."),
                    "an override that names no rule silently leaves that rule at its default, which is a configured escalation that did not happen",
                    format!("Correct the key, or remove it. This preset's rules are: {}. {UNSUPPRESSABLE}", known.join(", ")),
                ))
                .collect(),
        )])
    }

    /// `declaredEmptyFindings(config.expectEmpty, constructed)`
    fn declared_empty_findings(&self) -> Result<Vec<Built>, String> {
        let declared = self.options().texts("expectEmpty")?;
        if declared.is_empty() {
            return Ok(Vec::new());
        }
        let unbound: Vec<String> = unique(&declared)
            .into_iter()
            .filter(|id| !self.constructed.contains(id))
            .collect();
        if unbound.is_empty() {
            return Ok(Vec::new());
        }
        let constructed = unique(&self.constructed);
        let suggestion = if constructed.is_empty() {
            format!(
                "This preset constructed NO rules, so the cause is upstream of this id — check the discovery glob that finds this preset's subjects, and whether every rule was set to 'off'. Fix that first: the declaration is probably correct and will bind once rules exist. {UNSUPPRESSABLE}"
            )
        } else {
            format!(
                "Correct the id, or remove it. This preset constructed: {}. Note that a rule set to 'off' is not constructed, so a declaration naming it is dead. {UNSUPPRESSABLE}",
                constructed.join(", ")
            )
        };
        Ok(vec![configuration(
            unbound
                .iter()
                .map(|id| finding(
                    format!("preset expectEmpty '{id}'"),
                    format!("preset/expect-empty/{id}"),
                    id.clone(),
                    format!("expectEmpty names '{id}', which this preset did not construct, so the declaration applies to nothing."),
                    "a declaration that binds to no rule is not a weaker assertion, it is no assertion — and it reads in the config as though the empty state has been accounted for",
                    suggestion.clone(),
                ))
                .collect(),
        )])
    }

    /// `assertEnabled(attempted, otherFindings, finding)`
    fn assert_enabled(
        attempted: &[String],
        others: &[Built],
        id: &str,
        preset: &str,
        hint: &str,
    ) -> Vec<Built> {
        if !attempted.is_empty() || !others.is_empty() {
            return Vec::new();
        }
        vec![configuration(vec![finding(
            id.to_string(),
            id.to_string(),
            id.to_string(),
            format!(
                "{preset}(...) satisfied every required option and constructed 0 rules — every rule it can build sits behind an optional flag, and none was set, so this call enforces nothing while every gate reports it as healthy."
            ),
            "a preset that constructs no rules has nothing for the fail-closed floor to reach — a function returning [] never calls collectViolations(), so no per-rule guard sees it",
            format!("Set at least one of: {hint}. {UNSUPPRESSABLE}"),
        )])]
    }

    /// `assertDiscovered(discovered, { id, glob, remedy })`
    fn assert_discovered(found: bool, id: &str, glob: &str, remedy: &str) -> Vec<Built> {
        if found {
            return Vec::new();
        }
        let mut v = finding(
            id.to_string(),
            id.to_string(),
            id.to_string(),
            format!("Discovery matched 0 subjects for glob '{glob}'. {remedy}"),
            "a preset that discovers nothing generates no rules, so the whole preset silently certifies nothing",
            remedy.to_string(),
        );
        v.severity = Some(Severity::Error);
        vec![configuration(vec![v])]
    }

    // ------------------------------------------------------------------ recommended (recommended.ts)
    fn recommended(&mut self) -> Result<Vec<Built>, String> {
        const SPECS: [(&str, bool, Meta<'static>, Level); 4] = [
            (
                "moduleNoEval",
                true,
                Meta {
                    id: "preset/recommended/no-eval",
                    because: "eval() executes arbitrary code — a code-injection risk",
                    suggestion: "remove eval(); parse or dispatch explicitly",
                    imperative: "Do NOT call eval()",
                },
                Level::Error,
            ),
            (
                "moduleNoFunctionConstructor",
                true,
                Meta {
                    id: "preset/recommended/no-function-constructor",
                    because: "the Function constructor is eval() in disguise",
                    suggestion: "define the function directly instead of building it from a string",
                    imperative: "Do NOT use the Function constructor",
                },
                Level::Error,
            ),
            (
                "moduleNoSilentCatch",
                true,
                Meta {
                    id: "preset/recommended/no-silent-catch",
                    because: "a silent catch hides failures",
                    suggestion: "handle or rethrow the caught error (reference it in the catch)",
                    imperative: "Do NOT swallow errors in an empty catch",
                },
                Level::Warn,
            ),
            (
                "noEmptyBodies",
                false,
                Meta {
                    id: "preset/recommended/no-empty-bodies",
                    because: "an empty function body is usually an unfinished stub",
                    suggestion: "implement the body or remove the function",
                    imperative: "Do NOT leave a function body empty",
                },
                Level::Warn,
            ),
        ];
        let include = self.options().text("include")?.unwrap_or("**/src/**");
        let known: Vec<String> = SPECS.iter().map(|s| s.2.id.to_string()).collect();
        let overrides = self.override_findings(&known)?;
        for (condition, module, meta, fallback) in &SPECS {
            let head = if *module {
                entry("modules", vec![self.p()])
            } else {
                entry(
                    "functions",
                    vec![self.p(), json!({ "includeObjectLiteralFunctions": true })],
                )
            };
            let steps = vec![
                head,
                step("that", Vec::new()),
                step("resideInFile", vec![json!(include)]),
                step("should", Vec::new()),
                step("satisfy", vec![made(condition, Vec::new())]),
            ];
            self.collect(steps, meta, *fallback)?;
        }
        let mut out = overrides;
        out.extend(self.declared_empty_findings()?);
        out.append(&mut self.built);
        Ok(out)
    }

    // ------------------------------------------------------ agentGuardrails (agent-guardrails.ts)
    fn agent_guardrails(&mut self) -> Result<Vec<Built>, String> {
        let call = self.call;
        let options = &call.options;
        // `options.src` is read where a rule is built with it: a call that builds none (every rule
        // behind a flag that is not set) never reads it, and reports that it built nothing.
        let src = options.text("src")?;
        let src_of = || src.ok_or_else(|| "the preset's required option src is absent".to_string());
        let apis = options.texts("noInlineLogic")?;
        let inline = |api: &str| format!("preset/agent/no-inline-logic/{api}");
        // `collectRuleIds`: what the options ask for, before any override.
        let mut attempted: Vec<String> = apis.iter().map(|a| inline(a)).collect();
        for (flag, id) in [
            ("noGenericErrors", "preset/agent/no-generic-errors"),
            ("noStubs", "preset/agent/no-stubs"),
            ("noEmptyBodies", "preset/agent/no-empty-bodies"),
            ("noCopyPaste", "preset/agent/no-copy-paste"),
            (
                "noVerdictOutsideRules",
                "preset/agent/no-verdict-outside-rules",
            ),
        ] {
            if options.truthy(flag) {
                attempted.push(id.to_string());
            }
        }
        // `knownOverrideIds`: every static id, and the inline ones the options name.
        let mut known: Vec<String> = [
            "preset/agent/no-generic-errors",
            "preset/agent/no-stubs",
            "preset/agent/no-empty-bodies",
            "preset/agent/no-copy-paste",
            "preset/agent/no-verdict-outside-rules",
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        known.extend(apis.iter().map(|a| inline(a)));
        let overrides = self.override_findings(&known)?;
        let p = self.p();
        // The rule's selection: the modules, or the functions (object-literal ones included), of
        // the `src` file glob.
        let in_src = |head: &str, src: &str| {
            let args = if head == "functions" {
                vec![p.clone(), json!({ "includeObjectLiteralFunctions": true })]
            } else {
                vec![p.clone()]
            };
            vec![
                entry(head, args),
                step("that", Vec::new()),
                step("resideInFile", vec![json!(src)]),
                step("should", Vec::new()),
            ]
        };
        for api in &apis {
            let mut steps = in_src("modules", src_of()?);
            steps.push(step(
                "satisfy",
                vec![made(
                    "moduleNotContain",
                    vec![made("call", vec![json!(api)])],
                )],
            ));
            let id = inline(api);
            let because =
                format!("an inline {api} call is logic that belongs behind a named helper");
            let suggestion = format!("extract the {api} call into a named helper function");
            let imperative = format!("Do NOT call {api} inline — extract it behind a named helper");
            self.collect(
                steps,
                &Meta {
                    id: &id,
                    because: &because,
                    suggestion: &suggestion,
                    imperative: &imperative,
                },
                Level::Error,
            )?;
        }
        for (flag, head, condition, meta) in &AGENT_CONDITIONS {
            if options.truthy(flag) {
                let mut steps = in_src(head, src_of()?);
                steps.push(step("satisfy", vec![made(condition, Vec::new())]));
                self.collect(steps, meta, Level::Error)?;
            }
        }
        if options.truthy("noCopyPaste") {
            let steps = vec![
                json!({ "name": "smells", "from": ENTRY }),
                step("duplicateBodies", vec![p.clone()]),
                step("withMinSimilarity", vec![json!(0.9)]),
            ];
            self.collect(
                steps,
                &Meta {
                    id: "preset/agent/no-copy-paste",
                    because: "near-identical bodies are copy-paste instead of reuse",
                    suggestion: "extract the shared logic into one function",
                    imperative: "Do NOT duplicate a function body — extract the shared logic",
                },
                Level::Warn,
            )?;
        }
        if options.truthy("noVerdictOutsideRules") {
            let mut rule_files: Vec<String> = ["**/*.rules.ts", "**/*.test.ts", "**/*.spec.ts"]
                .iter()
                .map(ToString::to_string)
                .collect();
            rule_files.extend(options.texts("ruleFiles")?);
            let steps = no_verdict_outside_rules(&p, src_of()?, &rule_files);
            self.collect(
                steps,
                &Meta {
                    id: "preset/agent/no-verdict-outside-rules",
                    because: "outside a rule file nothing counts what was examined, so a pass there is a claim with no evidence — a loop that skips every item looks identical to one that checked them all",
                    suggestion: "express the check as a Condition and reach the verdict through a builder (.check(), or a preset), so the evidence floor sees it; moving the same loop into a *.rules.ts file hides it, it does not fix it. If this module is a gate script that finishes through an emitter, name it in ruleFiles",
                    imperative: "Do NOT import eess as a value (only `import type`), or call finishPreset/reportViolations, outside a rule file, a test, or a file listed in ruleFiles — and inside one, reach the verdict through a builder, never a hand-written loop: a green built by hand certifies nothing",
                },
                Level::Error,
            )?;
        }
        let mut others = overrides;
        others.extend(self.declared_empty_findings()?);
        others.extend(self.rule_files_findings()?);
        let enabled = Self::assert_enabled(
            &attempted,
            &others,
            "preset/agent/constructs-nothing",
            "agentGuardrails",
            "noInlineLogic, noGenericErrors, noStubs, noEmptyBodies, noCopyPaste, noVerdictOutsideRules",
        );
        others.extend(enabled);
        others.append(&mut self.built);
        Ok(others)
    }

    /// `ruleFilesFindings(p, options)`: a `ruleFiles` entry that matches no file of the project.
    fn rule_files_findings(&self) -> Result<Vec<Built>, String> {
        let options = self.options();
        if options.get("noVerdictOutsideRules") != Some(&Value::Bool(true)) {
            return Ok(Vec::new());
        }
        let declared = options.texts("ruleFiles")?;
        if declared.is_empty() {
            return Ok(Vec::new());
        }
        let project = self.project.ok_or(
            "agentGuardrails' ruleFiles are checked against the project, which was not loaded",
        )?;
        let universe = crate::glob_eval::PathUniverse::of(project);
        let found = rule_files_violations(&declared, &universe)?;
        if found.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![configuration(found)])
    }

    // -------------------------------------------------- layeredArchitecture (layered.ts)
    fn layered(&mut self) -> Result<Vec<Built>, String> {
        let call = self.call;
        let options = &call.options;
        let known: Vec<String> = [
            "preset/layered/layer-order",
            "preset/layered/no-cycles",
            "preset/layered/innermost-isolation",
            "preset/layered/type-imports-only",
            RESTRICTED_PACKAGES,
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        let overrides = self.override_findings(&known)?;
        let layers = options
            .object("layers")?
            .ok_or("the preset's required option layers is absent")?;
        let mut names = Vec::new();
        let mut globs = Vec::new();
        for (name, glob) in layers {
            names.push(name.clone());
            globs.push(
                glob.as_str()
                    .ok_or_else(|| format!("the layer {name}'s glob is not text"))?
                    .to_string(),
            );
        }
        let shared = options.texts("shared")?;
        let import_options = options.import_options();
        let p = self.p();
        let layer_def = Value::Object(layers.clone());
        self.collect(
            vec![
                entry("slices", vec![p.clone()]),
                step("assignedFrom", vec![layer_def.clone()]),
                step("should", Vec::new()),
                step(
                    "respectLayerOrder",
                    vec![texts(&names), import_options.clone()],
                ),
            ],
            &Meta {
                id: "preset/layered/layer-order",
                because: "an import against the declared layer order inverts the architecture — the outer layer becomes a dependency of the inner one",
                suggestion: "Depend inwards only. Move the shared piece into the inner layer, or invert the call with an interface the inner layer declares and the outer implements.",
                imperative: "Do NOT import outwards across layers — depend inwards only",
            },
            Level::Error,
        )?;
        self.collect(
            vec![
                entry("slices", vec![p.clone()]),
                step("assignedFrom", vec![layer_def]),
                step("should", Vec::new()),
                step(
                    "beFreeOfCycles",
                    vec![options.get("importOptions").cloned().unwrap_or(Value::Null)],
                ),
            ],
            &Meta {
                id: "preset/layered/no-cycles",
                because: "layers in a cycle have no order, so the layering they are declared with means nothing. Since v0.48.0 a cycle formed by `export … from` (a barrel) IS detected; dynamic `import()` still is not, deliberately, because it is lazy and is usually the fix rather than the fault.",
                suggestion: "Break the cycle at its weakest edge: move the shared type into the inner layer, or invert one direction with an interface.",
                imperative: "Do NOT create an import cycle between layers",
            },
            Level::Error,
        )?;
        if options.truthy("strict")
            && let Some(innermost) = globs.last().filter(|g| !g.is_empty())
            && names.last().is_some_and(|n| !n.is_empty())
        {
            let mut allowed = vec![innermost.clone()];
            allowed.extend(shared.iter().cloned());
            self.collect(
                vec![
                    entry("modules", vec![p.clone()]),
                    step("that", Vec::new()),
                    step("resideInFolder", vec![json!(innermost)]),
                    step("should", Vec::new()),
                    step(
                        "onlyImportFromWithOptions",
                        vec![texts(&allowed), import_options.clone()],
                    ),
                ],
                &Meta {
                    id: "preset/layered/innermost-isolation",
                    because: "the innermost layer is the one everything else depends on, so any dependency it takes is inherited by the entire system",
                    suggestion: "Keep it self-contained: move the dependency outwards, or express what it needs as an interface the innermost layer declares and an outer layer implements.",
                    imperative: "Do NOT add dependencies to the innermost layer",
                },
                Level::Error,
            )?;
        }
        self.layered_type_imports(&p, &globs)?;
        if options.truthy("restrictedPackages") {
            self.layered_restricted_packages(&p, &import_options)?;
        }
        let mut out = overrides;
        out.extend(self.declared_empty_findings()?);
        out.append(&mut self.built);
        Ok(out)
    }

    /// `typeImportsAllowed`: each layer named imports only types from the other layers.
    fn layered_type_imports(&mut self, p: &Value, globs: &[String]) -> Result<(), String> {
        let call = self.call;
        let options = &call.options;
        let type_imports = options.texts("typeImportsAllowed")?;
        for layer in &type_imports {
            let others: Vec<String> = globs.iter().filter(|g| *g != layer).cloned().collect();
            if others.is_empty() {
                continue;
            }
            self.collect(
                vec![
                    entry("modules", vec![p.clone()]),
                    step("that", Vec::new()),
                    step("resideInFolder", vec![json!(layer)]),
                    step("should", Vec::new()),
                    step(
                        "onlyHaveTypeImportsFrom",
                        others.iter().map(|g| json!(g)).collect(),
                    ),
                ],
                &Meta {
                    id: "preset/layered/type-imports-only",
                    because: "a runtime import from this layer creates a real dependency, where a type-only import creates none and disappears at compile time",
                    suggestion: "Use `import type { X }` so the dependency is erased, or move the value you need into a layer this one is allowed to depend on.",
                    imperative: "Use `import type` for cross-layer imports from this layer",
                },
                Level::Warn,
            )?;
        }
        Ok(())
    }

    /// `restrictedPackages`: each package imported only from the layers allowed it.
    fn layered_restricted_packages(
        &mut self,
        p: &Value,
        import_options: &Value,
    ) -> Result<(), String> {
        let call = self.call;
        let options = &call.options;
        let restricted = options
            .object("restrictedPackages")?
            .ok_or("the preset's option restrictedPackages is not an object")?;
        // Inverted: each package, and the layers allowed it, in the order first met.
        let mut allowed_for: Vec<(String, Vec<String>)> = Vec::new();
        for (layer, packages) in restricted {
            let packages = packages
                .as_array()
                .ok_or_else(|| format!("the packages restricted to {layer} are not a list"))?;
            for package in packages {
                let package = package
                    .as_str()
                    .ok_or_else(|| format!("a package restricted to {layer} is not text"))?;
                match allowed_for.iter_mut().find(|(p, _)| p == package) {
                    Some((_, layers)) => layers.push(layer.clone()),
                    None => allowed_for.push((package.to_string(), vec![layer.clone()])),
                }
            }
        }
        for (package, allowed) in &allowed_for {
            let mut steps = vec![entry("modules", vec![p.clone()]), step("that", Vec::new())];
            for glob in allowed {
                steps.push(step(
                    "satisfy",
                    vec![made("not", vec![made("resideInFolder", vec![json!(glob)])])],
                ));
            }
            steps.push(step("should", Vec::new()));
            steps.push(step(
                "notImportFromWithOptions",
                vec![json!([package]), import_options.clone()],
            ));
            self.collect(
                steps,
                &Meta {
                    id: RESTRICTED_PACKAGES,
                    because: "this layer is meant to be independent of that package, so importing it here spreads the dependency past the layer that owns it",
                    suggestion: "Move the call into the layer permitted to use the package and expose the result through a function or interface this layer may depend on.",
                    imperative: "Do NOT import a restricted package in this layer",
                },
                Level::Error,
            )?;
        }
        Ok(())
    }

    // -------------------------------------------------- dataLayerIsolation (data-layer.ts)
    fn data_layer(&mut self) -> Result<Vec<Built>, String> {
        let call = self.call;
        let options = &call.options;
        let known = vec![
            "preset/data/extend-base".to_string(),
            "preset/data/typed-errors".to_string(),
        ];
        let overrides = self.override_findings(&known)?;
        let mut attempted = Vec::new();
        if options.truthy("baseClass") {
            attempted.push(known[0].clone());
        }
        if options.truthy("requireTypedErrors") {
            attempted.push(known[1].clone());
        }
        let p = self.p();
        if options.truthy("baseClass") {
            let repositories = options.required("repositories")?;
            let base = options.required("baseClass")?;
            self.collect(
                vec![
                    entry("classes", vec![p.clone()]),
                    step("that", Vec::new()),
                    step("satisfy", vec![at_path(repositories, "repositories")]),
                    step("should", Vec::new()),
                    step("extend", vec![json!(base)]),
                ],
                &Meta {
                    id: "preset/data/extend-base",
                    because: "a repository that does not extend the base class silently opts out of whatever the base guarantees — connection handling, tenancy scoping, error translation",
                    suggestion: "Extend the base repository. If this one genuinely cannot, exclude it by name and record why, rather than leaving it looking conformant.",
                    imperative: "Do NOT define a repository that does not extend the base repository",
                },
                Level::Error,
            )?;
        }
        if options.truthy("requireTypedErrors") {
            let repositories = options.required("repositories")?;
            self.collect(
                vec![
                    entry("classes", vec![p.clone()]),
                    step("that", Vec::new()),
                    step("satisfy", vec![at_path(repositories, "repositories")]),
                    step("should", Vec::new()),
                    step("notContain", vec![made("newExpr", vec![json!("Error")])]),
                ],
                &Meta {
                    id: "preset/data/typed-errors",
                    because: "a generic Error crossing the data layer loses the information callers need to distinguish not-found from conflict from a real failure",
                    suggestion: "Throw a domain error type instead, so the caller can branch on it and the API layer can map it to a status code.",
                    imperative: "Do NOT throw new Error() in a repository — throw a domain error type",
                },
                Level::Error,
            )?;
        }
        let mut others = overrides;
        others.extend(self.declared_empty_findings()?);
        let enabled = Self::assert_enabled(
            &attempted,
            &others,
            "preset/data/constructs-nothing",
            "dataLayerIsolation",
            "baseClass, requireTypedErrors",
        );
        others.extend(enabled);
        others.append(&mut self.built);
        Ok(others)
    }

    // -------------------------------------------------- strictBoundaries (boundaries.ts)
    fn boundaries(&mut self) -> Result<Vec<Built>, String> {
        let call = self.call;
        let options = &call.options;
        let known: Vec<String> = [
            "preset/boundaries/shared-discovery",
            "preset/boundaries/no-cycles",
            "preset/boundaries/no-cross-boundary",
            "preset/boundaries/shared-isolation",
            "preset/boundaries/test-isolation",
            "preset/boundaries/no-duplicate-bodies",
        ]
        .iter()
        .map(ToString::to_string)
        .collect();
        let overrides = self.override_findings(&known)?;
        let shared = options.texts("shared")?;
        let folders = options.required("folders")?;
        let project = self.project.ok_or(
            "strictBoundaries discovers its boundaries in the project, which was not loaded",
        )?;
        let matcher = Discovery::new(project, crate::eval::folder_glob(folders)?);
        let at_fault = folders_at_fault(folders);
        let mut boundaries: Vec<String> = Vec::new();
        for file in project.files.iter().filter(|_| at_fault.is_empty()) {
            let dir = match file.path.rfind('/') {
                Some(i) if i + 1 < file.path.len() => &file.path[..i],
                _ => file.path.as_str(),
            };
            if matcher.matches(&file.path, dir) && !boundaries.iter().any(|b| b == dir) {
                boundaries.push(dir.to_string());
            }
        }
        // The slice definition: each boundary by its last segment (a later folder of the same name
        // takes the earlier one's place, keeping its position, as assigning a key does).
        let mut slices = Map::new();
        for dir in &boundaries {
            let name = dir.rsplit('/').next().unwrap_or(dir);
            let folder = crate::misread::as_glob(dir);
            slices.insert(name.to_string(), json!(format!("{folder}/**")));
        }
        // From here on each boundary is what its rules' globs are made of, and a folder may be called
        // `(staff)` (eess bug 1143).
        let boundaries: Vec<String> = boundaries
            .iter()
            .map(|dir| crate::misread::as_glob(dir))
            .collect();
        let sought = if at_fault.is_empty() {
            folders.to_string()
        } else {
            at_fault.join("', '")
        };
        let mut out = Self::assert_discovered(
            !boundaries.is_empty(),
            "preset/boundaries/discovery",
            &sought,
            &format!(
                "Boundary discovery tried '{sought}' against both the absolute file path and the path named from the project root, and it matched no folder. Common causes: a path segment does not match what is on disk, the folder holds no source files your tsconfig includes, or a '.'/'..' segment in the glob (neither occurs in either form — remove it)."
            ),
        );
        for glob in &shared {
            let matcher = Discovery::new(project, path_glob(glob)?);
            let found = project
                .files
                .iter()
                .any(|f| matcher.matches(&f.path, &f.path));
            let folder = glob.strip_suffix("/**").unwrap_or(glob);
            out.extend(Self::assert_discovered(
                found,
                "preset/boundaries/shared-discovery",
                glob,
                &format!("A shared glob is tried against the absolute file path and the path named from the project root, and '{glob}' matched no file in this project. A shared entry must match FILES to create an allowance, so a folder glob needs a trailing '/**' (e.g. '{folder}/**'); otherwise a path segment does not match what is on disk, or the folder holds no source files your tsconfig includes."),
            ));
        }
        self.built.append(&mut out);
        let p = self.p();
        let import_options = options.import_options();
        if !slices.is_empty() {
            self.collect(
                vec![
                    entry("slices", vec![p.clone()]),
                    step("assignedFrom", vec![Value::Object(slices)]),
                    step("should", Vec::new()),
                    step(
                        "beFreeOfCycles",
                        vec![options.get("importOptions").cloned().unwrap_or(Value::Null)],
                    ),
                ],
                &Meta {
                    id: "preset/boundaries/no-cycles",
                    because: "boundaries in a cycle cannot be built, tested, released or reasoned about separately, which is the whole point of having them. Since v0.48.0 a cycle formed by `export … from` (a barrel) IS detected; dynamic `import()` still is not, deliberately, because it is lazy and is usually the fix rather than the fault.",
                    suggestion: "Break the cycle at its weakest edge: move the shared type or helper into the shared module, or invert one direction with an interface owned by the depended-on side.",
                    imperative: "Do NOT create an import cycle between boundaries",
                },
                Level::Error,
            )?;
        }
        let cross_suggestion = if shared.is_empty() {
            "No shared folders are configured — add one to strictBoundaries({ shared }) and move the code both boundaries need there, or remove the dependency on the other boundary.".to_string()
        } else {
            format!(
                "Move the code both boundaries need into a shared folder ({}), or remove the dependency on the other boundary.",
                shared.join(", ")
            )
        };
        for dir in &boundaries {
            let pattern = format!("{dir}/**");
            let mut allowed = vec![pattern.clone()];
            allowed.extend(shared.iter().cloned());
            self.collect(
                vec![
                    entry("modules", vec![p.clone()]),
                    step("that", Vec::new()),
                    step("resideInFolder", vec![json!(pattern)]),
                    step("should", Vec::new()),
                    step(
                        "onlyImportFromWithOptions",
                        vec![texts(&allowed), import_options.clone()],
                    ),
                ],
                &Meta {
                    id: "preset/boundaries/no-cross-boundary",
                    because: "boundaries may only depend on themselves and the shared modules — an import from another boundary couples the two, whichever file it names",
                    suggestion: &cross_suggestion,
                    imperative: "Do NOT import a file outside this boundary or its shared modules",
                },
                Level::Error,
            )?;
        }
        for glob in &shared {
            for dir in &boundaries {
                self.collect(
                    vec![
                        entry("modules", vec![p.clone()]),
                        step("that", Vec::new()),
                        step("satisfy", vec![at_path(glob, "shared")]),
                        step("should", Vec::new()),
                        step(
                            "notImportFromWithOptions",
                            vec![json!([format!("{dir}/**")]), import_options.clone()],
                        ),
                    ],
                    &Meta {
                        id: "preset/boundaries/shared-isolation",
                        because: "shared code is imported by every boundary, so a dependency from shared back into one of them couples all of them to it",
                        suggestion: "Invert the dependency: move what shared needs into shared, or pass it in as a parameter or interface from the boundary that owns it.",
                        imperative: "Do NOT import a boundary from shared code — invert the dependency",
                    },
                    Level::Error,
                )?;
            }
        }
        if options.truthy("isolateTests") {
            for dir in &boundaries {
                let tests = format!("{dir}/**/*.test.*");
                for other in boundaries.iter().filter(|d| *d != dir) {
                    self.collect(
                        vec![
                            entry("modules", vec![p.clone()]),
                            step("that", Vec::new()),
                            step("resideInFile", vec![json!(tests)]),
                            step("should", Vec::new()),
                            step(
                                "notImportFromWithOptions",
                                vec![json!([format!("{other}/**/*.test.*")]), import_options.clone()],
                            ),
                        ],
                        &Meta {
                            id: "preset/boundaries/test-isolation",
                            because: "one boundary's tests reaching into another's makes the two impossible to move, delete or run independently",
                            suggestion: "Duplicate the small fixture it needs, or promote the shared helper into a test-support module both boundaries may import.",
                            imperative: "Do NOT import another boundary's tests — duplicate the fixture or share it explicitly",
                        },
                        Level::Error,
                    )?;
                }
            }
        }
        if options.truthy("noCopyPaste") {
            self.collect(
                vec![
                    json!({ "name": "smells", "from": ENTRY }),
                    step("duplicateBodies", vec![p.clone()]),
                ],
                &Meta {
                    id: "preset/boundaries/no-duplicate-bodies",
                    because: "the same body in two boundaries drifts independently, so a fix applied in one silently leaves the other wrong",
                    suggestion: "Extract the shared logic into the shared module and call it from both. If the similarity is coincidental, raise withMinSimilarity() or exclude the pair.",
                    imperative: "Do NOT copy a function body across boundaries — extract it into shared",
                },
                Level::Warn,
            )?;
        }
        let mut out = overrides;
        out.extend(self.declared_empty_findings()?);
        out.append(&mut self.built);
        Ok(out)
    }
}

/// The globs in the braces of `strictBoundaries`' `folders` that can match no folder. With one of them it finds none, as it does
/// of that one by itself, for a boundary would be left out and nothing would say so (eess bug 1225).
pub(crate) fn folders_at_fault(folders: &str) -> Vec<String> {
    let at_fault = crate::vacuity::halves_at_fault(folders, crate::vacuity::Kind::ParentDir);
    at_fault.into_iter().map(|(half, _)| half).collect()
}

/// `matchesPath(pathGlobMatcher(glob), sourceFile, path, p.tsConfigPath)` (core/project-relative.ts):
/// the path as it is, named from the file's project root, and named from the repository's root, a
/// `!` negating over all of them (finding 6138).
struct Discovery<'p> {
    glob: crate::eval::PathGlob,
    project: &'p Project,
    repo_root: Option<String>,
}

impl<'p> Discovery<'p> {
    fn new(project: &'p Project, glob: crate::eval::PathGlob) -> Discovery<'p> {
        let primary = project.roots.first().cloned().unwrap_or_default();
        Discovery {
            glob,
            project,
            repo_root: std::path::Path::new(&primary)
                .is_absolute()
                .then(|| crate::vacuity::identity_root(std::path::Path::new(&primary))),
        }
    }
    fn matches(&self, file: &str, path: &str) -> bool {
        let glob = &self.glob.path;
        let root = self
            .project
            .roots
            .iter()
            .filter(|r| under(r, file).is_some())
            .max_by_key(|r| r.len());
        let name_under = eess_kernel::path_universe::name_under;
        let from_root = root.and_then(|root| name_under(root, path));
        let from_repo = self
            .repo_root
            .as_deref()
            .and_then(|root| name_under(root, path));
        glob.holds(path, from_root, from_repo)
    }
}

/// `deliver(builders, options)` once every builder ran: the receipts merged, and finished as the
/// mode says. `aggregating` is `callerAggregates()`: under `eess-ts check`, the default mode
/// returns its findings by throwing them, and emits nothing itself (bug 0203).
pub fn deliver(
    session: &mut Session,
    receipts: &[CollectResult],
    mode: ReportMode,
    format: OutputFormat,
    reason: Option<&str>,
    aggregating: bool,
) -> Result<CollectResult, RuleError> {
    let merged = merge_collect_results(receipts);
    if mode == ReportMode::Throw && aggregating {
        let gated = finish_preset(
            session,
            merged,
            &PresetReportOptions {
                report: ReportMode::Return,
                ..PresetReportOptions::default()
            },
        )?;
        if !gated.is_empty() {
            return Err(RuleError {
                violations: gated.violations,
                reason: reason.map(str::to_string),
                evidence: gated.evidence.map(Box::new),
            });
        }
        return Ok(gated);
    }
    finish_preset(
        session,
        merged,
        &PresetReportOptions {
            report: mode,
            expect_empty: false,
            format,
            reason,
        },
    )
}

/// The call's project as `project()`/`workspace()` loads it (a relative tsconfig path from the
/// run's working directory, as `eess-ts-native check` reads one): enough to discover in, as no
/// matcher changes which files a project holds.
pub fn load_project(project: &Value, run: &eess_kernel::Invocation) -> Result<Project, String> {
    load_project_with(project, &crate::reader::Matchers::none(), run)
}

/// [`load_project`], with what its read depended on: `None` for a project the host holds.
fn load_project_held(
    project: &Value,
    run: &eess_kernel::Invocation,
) -> Result<crate::loading::Holding<Project>, String> {
    if project.get("held").is_some() {
        return load_project(project, run).map(crate::loading::Holding::unchanging);
    }
    let (paths, workspace) = preset_tsconfigs(project, run)?;
    let (read, fingerprint) =
        crate::loading::read(&paths, workspace, &crate::reader::Matchers::none())?;
    Ok(crate::loading::Holding::read(read, fingerprint))
}

/// [`load_project`], read for what `matchers` match: the project the built rules are judged over.
pub fn load_project_with(
    project: &Value,
    matchers: &crate::reader::Matchers,
    run: &eess_kernel::Invocation,
) -> Result<Project, String> {
    // A project the caller built by hand: the texts the host sent (`crate::held`).
    if let Some(held) = project.get("held") {
        return crate::held::load_with(held, matchers);
    }
    let (paths, workspace) = preset_tsconfigs(project, run)?;
    let configs: Vec<crate::tsconfig::Config> = paths
        .iter()
        .map(|p| crate::tsconfig::read(p))
        .collect::<Result<_, _>>()?;
    crate::project::load(&configs, workspace, matchers)
}

/// The tsconfig paths of a preset's project made by `project()` or `workspace()`, from the run's
/// working directory (a workspace's sorted), and whether it is a workspace.
fn preset_tsconfigs(
    project: &Value,
    run: &eess_kernel::Invocation,
) -> Result<(Vec<String>, bool), String> {
    let step = &project["chain"][0];
    let workspace = step["name"] == "workspace";
    let given: Vec<&str> = match &step["args"][0] {
        Value::String(s) => vec![s.as_str()],
        Value::Array(list) if workspace => list.iter().filter_map(Value::as_str).collect(),
        _ => return Err("a preset's project with no tsconfig path".to_string()),
    };
    if project["chain"].as_array().is_none_or(|c| c.len() != 1)
        || !matches!(step["name"].as_str(), Some("project" | "workspace"))
    {
        return Err("a preset's project not made by project() or workspace()".to_string());
    }
    let mut paths: Vec<String> = given
        .iter()
        .map(|p| run.path(p).to_string_lossy().into_owned())
        .collect();
    // eess-ts's `workspace()` throws on a list with no tsconfig path (finding 5021).
    if paths.is_empty() {
        return Err("a preset's project with no tsconfig path".to_string());
    }
    if workspace {
        paths.sort();
    }
    Ok((paths, workspace))
}

/// [`expand`], loading the project when the preset reads it, once per project and working
/// directory (a relative tsconfig path names another project from another directory).
pub fn expand_loading(
    call: &Call,
    loaded: &mut std::collections::HashMap<String, crate::loading::Holding<Project>>,
    run: &eess_kernel::Invocation,
) -> Result<Expansion, String> {
    if !needs_project(call) {
        return expand(call, None);
    }
    let key = format!("{}\u{0}{}", run.cwd, call.project);
    // A discovery read kept since an earlier expansion is used only while it holds (bug 0720).
    if loaded.get(&key).is_some_and(|kept| !kept.holds()) {
        loaded.remove(&key);
    }
    if !loaded.contains_key(&key) {
        let project = load_project_held(call.project, run)?;
        loaded.insert(key.clone(), project);
    }
    expand(call, loaded.get(&key).map(|kept| &kept.read))
}

/// What `deliver` merges when a preset runs its rules itself: each built rule judged over the
/// project `load` reads with the rules' matchers, each configuration finding as built, in order.
/// What judging records (comment suppressions, edge coverage) goes to `session`.
/// `Err`: a rule this engine does not read or cannot judge, by its reason.
pub fn run_built(
    built: &[Built],
    load: &dyn Fn(&crate::reader::Matchers) -> Result<Project, String>,
    session: &mut Session,
) -> Result<Vec<CollectResult>, String> {
    let sidecar: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut registry = crate::eval::Registry::new(0);
    let mut rules = Vec::new();
    for b in built {
        rules.push(match b {
            Built::Rule(plan) => Some(crate::eval::rule_of(
                &rule_id(plan),
                plan,
                &sidecar,
                &mut registry,
            )?),
            Built::Configuration(_) => None,
        });
    }
    let mut matchers = crate::reader::Matchers::builtins(registry.builtins);
    matchers.2 = registry.functions.list;
    let project = load(&matchers)?;
    let world = crate::rest::World::new(&project);
    let unused = if rules.iter().flatten().any(crate::eval::needs_exports) {
        crate::loading::unused_by_file(&project)
    } else {
        std::collections::HashMap::new()
    };
    let mut out = Vec::new();
    for (b, rule) in built.iter().zip(&rules) {
        match (b, rule) {
            (Built::Configuration(receipt), _) => out.push(receipt.clone()),
            (Built::Rule(_), Some(rule)) => {
                if let Some(reason) = crate::eval::cannot_judge(rule, &project, &world) {
                    return Err(reason);
                }
                let judged = crate::eval::evaluate(rule, &project, &world, &unused, session);
                out.push(world.followed_all(Ok(judged.receipt))?);
            }
            (Built::Rule(_), None) => return Err("a built rule that was not read".to_string()),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expanded(options: Value) -> Result<Expansion, String> {
        let plan = json!({ "chain": [{ "name": "agentGuardrails", "from": PRESETS_ENTRY, "args": [
            { "chain": [{ "name": "project", "from": ENTRY, "args": ["tsconfig.json"] }] },
            options,
        ] }] });
        let call = call_of(&plan).ok_or("not a preset's call")??;
        expand(&call, None)
    }

    /// What `strictBoundaries(p, options)` builds over a project of these files.
    fn boundaries_of(files: &[&str], options: Value) -> Vec<Built> {
        let files: Vec<Value> = files
            .iter()
            .map(|path| json!({ "path": path, "text": "export {}\n" }))
            .collect();
        let held = json!({ "held": { "tsConfigPath": "/p/tsconfig.json", "options": {}, "files": files } });
        let project = crate::loading::load(&held, &crate::reader::Matchers::none(), "/").unwrap();
        let plan = json!({ "chain": [{ "name": "strictBoundaries", "from": PRESETS_ENTRY, "args": [
            { "chain": [{ "name": "project", "from": ENTRY, "args": ["/p/tsconfig.json"] }] },
            options,
        ] }] });
        let call = call_of(&plan).unwrap().unwrap();
        expand(&call, Some(&project)).unwrap().built
    }

    /// eess bug 1143: every glob `strictBoundaries` makes of a folder it found names that folder,
    /// whatever characters its name holds, and a slice keeps the name as it is.
    #[test]
    fn strict_boundaries_writes_a_folder_s_name_as_a_glob_of_it() {
        let built = boundaries_of(
            &[
                "/p/src/app/(staff)/a.test.ts",
                "/p/src/app/(shop)/a.test.ts",
            ],
            json!({ "folders": "src/app/*", "shared": ["src/app/**"], "isolateTests": true, "report": "return" }),
        );
        let rules: Vec<String> = built
            .iter()
            .filter_map(|b| match b {
                Built::Rule(plan) => Some(plan.to_string()),
                Built::Configuration(_) => None,
            })
            .collect();
        // One of cycles, and for each of the two folders: its own imports, shared's, its tests'.
        assert_eq!(rules.len(), 7, "{rules:?}");
        for rule in &rules {
            assert!(rule.contains(r"/p/src/app/\\(s"), "{rule}");
            assert!(!rule.contains("/p/src/app/(s"), "{rule}");
        }
        assert!(rules[0].contains(r#""(staff)":"/p/src/app/\\(staff\\)/**""#));
    }

    /// eess bug 1126: `folders` is asked of folders, and `src/app/s*/**` names `src/app/shop` itself.
    #[test]
    fn strict_boundaries_finds_the_folder_its_glob_names() {
        let options = json!({ "folders": "src/app/s*/**", "report": "return" });
        let built = boundaries_of(&["/p/src/app/shop/a.ts"], options);
        assert!(built.iter().all(|b| matches!(b, Built::Rule(_))));
        assert!(!built.is_empty());
    }

    /// `agentGuardrails` reads `src` only where it builds a rule with it: a call that enables no
    /// rule and names no `src` reports that it built nothing, as eess-ts does (the stock run of the
    /// presets probe, finding 4642); one that enables a rule without `src` is declined by that.
    #[test]
    fn agent_guardrails_reads_src_only_for_a_rule_it_builds() {
        let none = expanded(json!({ "report": "return" })).unwrap();
        let ids: Vec<Option<String>> = none
            .built
            .iter()
            .map(|b| match b {
                Built::Configuration(r) => r.violations.first().and_then(|v| v.rule_id.clone()),
                Built::Rule(_) => None,
            })
            .collect();
        assert_eq!(
            ids,
            vec![Some("preset/agent/constructs-nothing".to_string())]
        );
        let unnamed = expanded(json!({ "noStubs": true, "report": "return" }));
        assert_eq!(
            unnamed.err().as_deref(),
            Some("the preset's required option src is absent")
        );
    }
}
