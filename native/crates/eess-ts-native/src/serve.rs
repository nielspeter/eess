//! `eess-ts-native serve`'s request handling (finding 4152): one request, one answer, with projects
//! kept loaded between requests. The command line reads a request per line on stdin and writes
//! each answer as a line on stdout; a binding hands requests over as text. Nothing here writes to a
//! stream or reads the process (finding 4153): the working directory is the link's, which a request
//! may move (`cwd`).
//!
//! An answer says whether this engine judged the rule, and if so how many findings it has: the
//! caller turns to the other engine for anything else.
//!
//!   {"cwd"?, "id", "plan", "where"?}       → {"judged": true, "findings", "where", "files", "ms"}
//!                                            or {"judged": false, "reason"}
//!   {"cwd"?, "id", "plan", "collect": true} → {"judged": true, "receipt", "stderr", "files", "ms"}:
//!                                            the receipt before the filters (finding 0301)
//!   {"cwd"?, "id", "plan", "collect": true, "terminal": "check" | "warn" | "violations",
//!    "format"?, "baseline"?, "diff"?, "aggregating"?, "run"?}
//!                                          → {"judged": true, "terminal": <what it did>, "files", "ms"}:
//!                                            the terminal whole, as eess-ts's `executeCheck` /
//!                                            `executeWarn` / `violations()` (finding 4285)
//!   {"cwd"?, "id", "plan", "select": true}
//!                                          → {"judged": true, "select": {"elements", "sourceEmpty"}, "files"}:
//!                                            a builder's `select()`, each element a node of a
//!                                            file view the host holds or is sent here (a
//!                                            functions() selection's only with a host)
//!   {"cwd"?, "id", "plan", "facts": [<method>…]}
//!                                          → {"judged": true, "facts": {<method>: {"value"} | {"refused"}}}:
//!                                            what an eess-ts builder says of itself, read off its
//!                                            plan (finding 5203): `describeRule`, `globs`,
//!                                            `assertsSomething`, `assertionAdvice`,
//!                                            `assertsCardinality`, `declaresEmpty`, and
//!                                            `forbiddenTargets`: `[{"glob", "origin", "declared"}]`,
//!                                            the globs it forbids an import by (plan 1248)
//!   any rule request with "populations": [<builder head>…]
//!                                          → its answer with "populations": [[[path, [[kind, pos, end]…]]…]…]:
//!                                            the nodes of the elements each head's population
//!                                            holds, in order, for a host that freezes them
//!                                            (findings 4862, 6016, 6017)
//!   {"cwd"?, "expand": <a preset's call>}  → {"expanded": true, "builders", "built", "warnings"}
//!                                            or {"expanded": false, "reason"}
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use eess_kernel::Invocation;
use eess_kernel::bounded::Arrivals;
use serde_json::Value;

use crate::loading::{Unused, key_value, shared, unused_by_file};
use crate::{eval, presets, project, reader, rest};

/// What a link keeps between requests.
pub struct Link {
    /// What the link runs in: its working directory (moved by a request's `cwd`) and environment.
    run: Invocation,
    /// The projects of rules with no matcher, by working directory and project key: shared with
    /// every other link of the process that reads the same project (finding 4375).
    projects: HashMap<String, Arc<project::Project>>,
    /// What each of them depended on: a project is handed to a later request only while it holds,
    /// checked once a request (bug 0720).
    holdings: HashMap<String, crate::loading::Holding<()>>,
    /// The projects checked in this request.
    checked: HashSet<String>,
    /// Their unused exports, once a rule asked.
    unused: HashMap<String, Unused>,
    /// The projects a preset discovered its rules in, each kept while its read holds.
    discovered: HashMap<String, crate::loading::Holding<project::Project>>,
    /// The versions of the projects the host holds (finding 4745): each read once from the texts a
    /// request's `heldProjects` sent, and named after by `{"held": {"id", "version"}}`.
    held: HashMap<String, crate::held::Kept>,
    /// The order in which each map's entries arrived, for [`Link::trim`].
    arrivals: [Arrivals; 4],
    /// The files whose views the host holds (decision record 4340): dropped with the link.
    sent: crate::host_view::Sent,
    /// The files `exportedDeclarations` read, kept while their text is the same (finding 5160).
    exported: crate::exported::Cache,
}

/// `{"diagnosed": true, "paths": [path…], "content"}`: the files of `project`, in the order this
/// engine reads them, and its read's content ([`project::Project::content`], `null` for none).
fn listing(project: &project::Project) -> Value {
    let paths: Vec<&str> = project.files.iter().map(|f| f.path.as_str()).collect();
    serde_json::json!({ "diagnosed": true, "paths": paths, "content": content_of(project) })
}

/// `project`'s read's content as an answer names it ([`project::Project::content`]): `null` for a
/// project read for no one, one a host holds, or none.
fn content_of(project: &project::Project) -> Value {
    if project.content.is_empty() {
        Value::Null
    } else {
        Value::from(project.content.as_str())
    }
}

/// The answer to a `select` or a `subjects` request answered by selected elements.
/// Whether a plan is a selection whose rule a stand-in condition can be added to: eess-ts's
/// `RuleBuilder` heads, and `within(…).functions()`.
fn rule_is_selection(plan: &Value) -> bool {
    matches!(
        plan["chain"][0]["name"].as_str(),
        Some(
            "modules"
                | "classes"
                | "functions"
                | "types"
                | "calls"
                | "jsxElements"
                | "within"
                | "resolvers"
        )
    )
}

/// `project`: the project the selection was read from, as a host call names it, which a node's
/// `getProject()` answers for (finding 4674).
fn selection_answer(
    selected: Result<(Value, crate::host_view::Written), String>,
    subjects: bool,
    named: Named<'_>,
    sent: &mut crate::host_view::Sent,
) -> Answer {
    match selected {
        Err(reason) => serde_json::json!({ "judged": false, "reason": reason }).into(),
        Ok((selected, files)) if subjects => {
            elements_answer("subjects", &selected["elements"], files, named, sent)
        }
        Ok((selected, files)) => elements_answer("select", &selected, files, named, sent),
    }
}

/// The project an answer that hands the host views names, and its read's content
/// ([`project::Project::content`], `Null` for none): the host holds those views as of that read
/// (spike 0726).
#[derive(Clone, Copy)]
struct Named<'a> {
    project: &'a Value,
    content: &'a Value,
}

/// `{"judged": true, <key>: elements, "files": [view…], "project", "content"}`, written around the
/// views' text: what `json!` of the views' values writes, byte for byte, without making them values.
/// A selection's views are tens of megabytes of numbers, which as values took some 30 times their
/// text (finding 4920). `"forget": true` first, where the host is to forget the views it holds
/// before these ([`crate::host_view::Sent::meet`]).
fn elements_answer(
    key: &str,
    elements: &Value,
    files: crate::host_view::Written,
    named: Named<'_>,
    sent: &mut crate::host_view::Sent,
) -> Answer {
    let Named { project, content } = named;
    let forget = if sent.take_forget() {
        "\"forget\":true,"
    } else {
        ""
    };
    Answer::Text(files.within(
        &format!("{{{forget}\"judged\":true,\"{key}\":{elements},\"files\":["),
        &format!("],\"project\":{project},\"content\":{content}}}"),
    ))
}

/// The key a terminal's answer is marked with while its texts carry half of a surrogate pair alone
/// as stand-ins (`eess_kernel::carried`, finding 5400): never sent; [`Answer::text`] writes each
/// such half as `JSON.stringify` writes it (`\udXXX`), which the host's `JSON.parse` reads back.
const CARRYING: &str = "\u{0}carrying";

/// Whether `answer` carries stand-ins ([`CARRYING`]); the mark taken off.
fn unmarked(answer: &mut Value) -> bool {
    answer
        .get_mut("terminal")
        .and_then(Value::as_object_mut)
        .and_then(|terminal| terminal.remove(CARRYING))
        .is_some()
}

/// An answer: a value, or the text of one ([`elements_answer`]), written as it is sent.
pub enum Answer {
    Value(Value),
    Text(String),
}

impl From<Value> for Answer {
    fn from(value: Value) -> Self {
        Answer::Value(value)
    }
}

impl Answer {
    /// The answer's text, as the host is sent it.
    pub fn text(self) -> String {
        match self {
            Answer::Value(mut value) => {
                let carrying = unmarked(&mut value);
                let text = value.to_string();
                if carrying {
                    eess_kernel::carried::json_escaped(&text).into_owned()
                } else {
                    text
                }
            }
            Answer::Text(text) => text,
        }
    }

    /// The answer as a value: a written one read back.
    pub fn value(self) -> Value {
        match self {
            Answer::Value(mut value) => {
                unmarked(&mut value);
                value
            }
            Answer::Text(text) => serde_json::from_str(&text).unwrap_or_else(
                |e| serde_json::json!({ "judged": false, "reason": format!("the answer is not JSON: {e}") }),
            ),
        }
    }

    /// The answer with `field` set to `value`, as `answer[field] = value` sets it on an object
    /// with no such field: written last.
    fn with(self, field: &str, value: Value) -> Answer {
        match self {
            Answer::Value(mut answer) => {
                answer[field] = value;
                Answer::Value(answer)
            }
            Answer::Text(mut text) => {
                if text.ends_with('}') {
                    text.pop();
                    let comma = if text.ends_with('{') { "" } else { "," };
                    text.push_str(&format!("{comma}{}:{value}}}", Value::from(field)));
                }
                Answer::Text(text)
            }
        }
    }
}

impl Link {
    /// A link that starts in `run`'s working directory.
    pub fn new(run: Invocation) -> Self {
        Self {
            run,
            projects: HashMap::new(),
            holdings: HashMap::new(),
            checked: HashSet::new(),
            unused: HashMap::new(),
            discovered: HashMap::new(),
            held: HashMap::new(),
            arrivals: Default::default(),
            sent: crate::host_view::Sent::default(),
            exported: crate::exported::Cache::new(),
        }
    }

    /// Keeps at most `cap` projects in each of the link's maps, the earliest-read going first, and
    /// never one the last request read (finding 4164). A host's handle calls it between requests.
    pub fn trim(&mut self, cap: usize) {
        let [projects, unused, discovered, held] = &mut self.arrivals;
        projects.trim(&mut self.projects, cap, |_| 1);
        unused.trim(&mut self.unused, cap, |_| 1);
        discovered.trim(&mut self.discovered, cap, |_| 1);
        // A version the host names again after it went is sent again (`heldMissing`).
        held.trim(&mut self.held, cap, |_| 1);
        let projects = &self.projects;
        self.holdings.retain(|key, _| projects.contains_key(key));
    }

    /// The working directory the link is in.
    pub fn cwd(&self) -> &str {
        &self.run.cwd
    }

    /// Run the next requests as `run` says: its environment, and its working directory, entered as
    /// [`Link::enter`] enters one. What the link keeps stays: it is kept by working directory.
    pub fn run_as(&mut self, run: Invocation) {
        let cwd = run.cwd.clone();
        self.run = Invocation {
            cwd: std::mem::take(&mut self.run.cwd),
            ..run
        };
        self.enter(&cwd);
    }

    /// Move to `dir`, as `chdir` would: a directory that exists, read from the one the link is in;
    /// the link is then in its real path, as `getcwd` answers it. Anything else leaves it where it is.
    pub fn enter(&mut self, dir: &str) {
        if let Ok(real) = std::fs::canonicalize(self.run.path(dir))
            && real.is_dir()
        {
            self.run.cwd = real.to_string_lossy().into_owned();
        }
    }

    /// The answer to one line of the link.
    pub fn answer_line(&mut self, line: &str) -> Value {
        match serde_json::from_str::<Value>(line) {
            Err(error) => {
                serde_json::json!({ "judged": false, "reason": format!("not a request: {error}") })
            }
            Ok(request) => self.answer(&request),
        }
    }

    /// [`Link::answer_line`] as the text `serve` writes: a terminal whose findings carry half of a
    /// surrogate pair alone writes each as `\udXXX` (finding 5400).
    pub fn answer_line_text(&mut self, line: &str) -> String {
        match serde_json::from_str::<Value>(line) {
            Err(_) => self.answer_line(line).to_string(),
            Ok(request) => self.answered(&request, None).text(),
        }
    }

    /// The answer to one request.
    pub fn answer(&mut self, request: &Value) -> Value {
        self.answer_with(request, None)
    }

    /// [`Link::answer`], with a host the engine calls back to evaluate a rule's hand-written
    /// conditions (decision record 4340, [`crate::host_view`]).
    pub fn answer_with(
        &mut self,
        request: &Value,
        host: Option<&mut crate::host_view::HostFn<'_>>,
    ) -> Value {
        self.answered(request, host).value()
    }

    /// [`Link::answer_with`], as the text the host is sent: a selection's answer is written around
    /// its views' text, never made a value (finding 4920).
    pub fn answer_text_with(
        &mut self,
        request: &Value,
        host: Option<&mut crate::host_view::HostFn<'_>>,
    ) -> String {
        self.answered(request, host).text()
    }

    fn answered(
        &mut self,
        request: &Value,
        host: Option<&mut crate::host_view::HostFn<'_>>,
    ) -> Answer {
        let started = Instant::now();
        // Each kept project is checked against the disk once in this request (bug 0720).
        self.checked.clear();
        if let Some(dir) = request["cwd"].as_str() {
            self.enter(dir);
        }
        // The versions of the projects the host holds that it sends with this request, each read
        // once; one the request names that the link does not hold is asked for again, before
        // anything is judged (finding 4745). A request whose every fact is read off the plan, and
        // that names no population, reads none of them: each is kept unread, and read when a
        // request first reads it (finding 6030).
        let reads_none = reads_no_types(request) && request.get("populations").is_none();
        if let Some(sent) = request.get("heldProjects").and_then(Value::as_array) {
            for given in sent {
                if crate::held::version_key(given).is_some_and(|n| self.held.contains_key(&n)) {
                    continue;
                }
                let kept = if reads_none {
                    crate::held::Kept::unread(given.clone())
                } else {
                    crate::held::Kept::read(given.clone())
                };
                match kept {
                    Ok((name, kept)) => {
                        self.held.insert(name, kept);
                    }
                    Err(reason) => {
                        return serde_json::json!({ "judged": false, "reason": reason }).into();
                    }
                }
            }
        }
        // A version another link keeps (the rule's, whose call back asks this) is judged on its
        // read (finding 5696).
        crate::held::keep_shared(request, &mut self.held);
        let missing = crate::held::missing(request, &self.held);
        if !missing.is_empty() {
            return serde_json::json!({ "judged": false, "reason": "a held project's version the link no longer keeps", "heldMissing": missing }).into();
        }
        // `{ expand: <a preset's call> }`: what the preset builds from its options, each rule as a
        // plan and each configuration finding as its violations (finding 3700), for a caller that
        // asks for each rule in turn.
        if let Some(call) = request.get("expand").and_then(presets::call_of) {
            // A preset over a held project discovers in the version the host named.
            if let Ok(c) = &call
                && let Err(reason) = self.discover_held(c.project)
            {
                return serde_json::json!({ "expanded": false, "reason": reason }).into();
            }
            return match call
                .and_then(|c| presets::expand_loading(&c, &mut self.discovered, &self.run))
            {
                Err(reason) => serde_json::json!({ "expanded": false, "reason": reason }),
                Ok(x) => serde_json::json!({
                    "expanded": true,
                    "builders": x.delivery == presets::Delivery::Builders,
                    "built": x.built.iter().map(presets::Built::as_case).collect::<Vec<_>>(),
                    "warnings": x.warnings,
                }),
            }
            .into();
        }
        // A builder class written outside eess-ts on its `RuleBuilder` or `TerminalBuilder`: judged
        // over the host's elements, its functions called back (`plan.outside`, [`crate::outside`]).
        if let Some(answer) = self.host_reads(request) {
            return answer;
        }
        if let Some(outside) = request["plan"].get("outside") {
            return crate::outside::answer(request, outside, host, &self.run, started).into();
        }
        // `orphanExclusions(rules, options?)` over the projects the host's rules name (finding 4675).
        if let Some(asked) = request.get("orphans") {
            return self
                .orphans(asked)
                .unwrap_or_else(
                    |reason| serde_json::json!({ "diagnosed": false, "reason": reason }),
                )
                .into();
        }
        // `pathUniverse(project)`'s file paths: the project's files as this engine reads them, for
        // the host's own derivation of a glob's universe (finding 4749).
        if let Some(plan) = request.get("paths") {
            return self
                .paths(plan)
                .unwrap_or_else(
                    |reason| serde_json::json!({ "diagnosed": false, "reason": reason }),
                )
                .into();
        }
        // `diagnose(rules, project?)` of rules the host holds (finding 4675).
        if let Some(asked) = request.get("diagnose") {
            return self
                .diagnosed(asked, host)
                .unwrap_or_else(
                    |reason| serde_json::json!({ "diagnosed": false, "reason": reason }),
                )
                .into();
        }
        // A rule this engine cannot read, or whose project it cannot load, is not judged, by that
        // reason.
        let answer = self.rule(request, started, host).unwrap_or_else(|reason| {
            serde_json::json!({ "judged": false, "reason": reason }).into()
        });
        // `"populations": [head…]`: the populations of a held project the host freezes now (finding
        // 4862), each named by the builder head that collects it, which the host decides (the plan's
        // own, the calls `within(calls(p)…)` draws from, a `crossProject` side's; findings 6012,
        // 6016, 6017): their elements' nodes are answered with it, in that order, for the host to
        // keep the caller's own nodes as eess-ts's element cache keeps its wrappers.
        if let Some(heads) = request["populations"].as_array() {
            let mut named = Vec::with_capacity(heads.len());
            for head in heads {
                match self.population(&request["plan"], head) {
                    Ok(nodes) => named.push(nodes),
                    Err(reason) => {
                        return serde_json::json!({ "judged": false, "reason": format!("the population of the rule's builder is not named natively: {reason}") }).into();
                    }
                }
            }
            return answer.with("populations", Value::Array(named));
        }
        answer
    }

    /// A `"populations"` entry's answer: the elements of the population `head` collects
    /// (`classes(p)`, `functions(p, options)`, …) in `plan`, its predicates not read, as eess-ts's
    /// element cache keeps them (`getElements()`), each named by its node
    /// ([`crate::host_view::population`]).
    fn population(&mut self, plan: &Value, head: &Value) -> Result<Value, String> {
        let name = head["name"].as_str().unwrap_or_default();
        if !matches!(
            name,
            "calls" | "classes" | "functions" | "jsxElements" | "modules" | "types"
        ) {
            return Err(format!(
                "a {name}() builder's population is not one eess-ts's element cache keeps"
            ));
        }
        let mut only = plan.clone();
        only["chain"] = Value::Array(vec![head.clone()]);
        // A functions() population is named by the stand-in condition's marker, as its `subjects()`
        // is; any other builder's as its `select()` names its elements.
        let functions = crate::host_view::subjects_by_stand_in(&only);
        let staged = if functions {
            crate::host_view::selection_plan(&only)?
        } else {
            only
        };
        let mut registry = eval::Registry::new(0);
        let mut rule = eval::rule_of("population", &staged, &HashMap::new(), &mut registry)?;
        eval::selection_only(&mut rule);
        let key = eval::project_key(&rule).to_string();
        let value = key_value(&key);
        let kept = self.keep(&key, &value)?;
        let held_options = self.held_sent(&value)["options"].as_object().cloned();
        let project = self
            .projects
            .get(&kept)
            .map(Arc::as_ref)
            .ok_or("the project was not kept")?;
        let mut world = rest::World::new(project);
        world.held_options = held_options;
        // Calls and JSX elements by their spans alone (finding 5767).
        if !functions && let Some(spans) = eval::queries::population_spans(&rule, project, &world) {
            return crate::host_view::population_of_spans(&rule.head, &spans);
        }
        let marked = if functions {
            let none = HashMap::new();
            crate::host_view::subjects_marked(&eval::host_calls(&rule, project, &world, &none))?
        } else {
            eval::queries::marked(&rule, project, &world)?
        };
        let texts = project.texts();
        let source = |path: &str| texts.get(path).map(ToString::to_string);
        crate::host_view::population(&marked, &source)
    }

    /// The project `value` names (a project key, `key` its text), read once per working directory
    /// and kept: its place in [`Link::projects`].
    fn keep(&mut self, key: &str, value: &Value) -> Result<String, String> {
        // A version of a project the host holds: the one the link read when the host sent it.
        if let Some(name) = value.get("held").and_then(crate::held::reference) {
            let kept = format!("\u{0}held\u{0}{name}");
            if !self.projects.contains_key(&kept) {
                let held = self
                    .held
                    .get_mut(&name)
                    .ok_or("a held project's version the link no longer keeps")?;
                self.projects.insert(kept.clone(), held.project()?);
            }
            return Ok(kept);
        }
        let kept = format!("{}\u{0}{key}", self.run.cwd);
        // A read kept since an earlier request is handed out again only while it holds, checked
        // once a request: a rule is judged on one read (bug 0720).
        if self.projects.contains_key(&kept)
            && self.checked.insert(kept.clone())
            && !self
                .holdings
                .get(&kept)
                .is_none_or(crate::loading::Holding::holds)
        {
            self.projects.remove(&kept);
            self.holdings.remove(&kept);
            self.unused.remove(&kept);
        }
        if !self.projects.contains_key(&kept) {
            let (project, holding) = crate::loading::shared_held(value, &self.run.cwd)?.split();
            self.projects.insert(kept.clone(), project);
            self.holdings.insert(kept.clone(), holding);
            self.checked.insert(kept.clone());
        }
        Ok(kept)
    }

    /// The view of the file at `path` (from the link's directory), read from the disk, as its text.
    fn disk_view(&self, path: &str) -> Result<String, String> {
        let path = self.run.path(path);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        crate::host_view::file_view_text(&path.to_string_lossy(), &text)
    }

    /// [`Self::disk_view`], or where the disk does not hold `path`, the view of the text the host
    /// sent for it (`texts`, finding 5610): a file the host's checker reads from memory, such as
    /// ts-morph's lib files at `/node_modules/typescript/lib`.
    fn view_of(&self, path: &str, texts: Option<&Value>) -> Result<String, String> {
        self.disk_view(path).or_else(|unread| {
            match texts.and_then(|t| t.get(path)).and_then(Value::as_str) {
                Some(text) => crate::host_view::file_view_text(path, text),
                None => Err(unread),
            }
        })
    }

    /// The view of the file at `path` (from the link's directory): from `held`, the texts of a read
    /// by their paths, where it holds the file, else as [`Self::view_of`] reads it.
    fn view_in(
        &self,
        path: &str,
        texts: Option<&Value>,
        held: &HashMap<&str, &str>,
    ) -> Result<String, String> {
        let at = self.run.path(path).to_string_lossy().into_owned();
        match held.get(at.as_str()) {
            Some(text) => crate::host_view::file_view_text(&at, text),
            None => self.view_of(path, texts),
        }
    }

    /// The read of the project a host's call names (`{"tsconfig"}` or `{"tsconfigs"}`), kept by
    /// the link as a rule's is, checked once a request (bug 0720).
    fn read_of(&mut self, project: &Value) -> Result<Arc<project::Project>, String> {
        let key = call_project_key(project)?;
        let kept = self.keep(&key.to_string(), &key)?;
        Ok(Arc::clone(
            self.projects.get(&kept).ok_or("the project was not kept")?,
        ))
    }

    /// What the host sent of the held project `value` names: the version the link keeps, or the
    /// texts sent with the plan itself; `Null` for a project that is not held.
    fn held_sent<'v>(&'v self, value: &'v Value) -> &'v Value {
        match value.get("held") {
            None => &Value::Null,
            Some(held) => crate::held::reference(held)
                .and_then(|name| self.held.get(&name))
                .map_or(held, |kept| kept.sent.as_ref()),
        }
    }

    /// A preset's call over a held version: its project, read for discovery from the texts the
    /// host sent, where [`presets::expand_loading`] looks for it (finding 4745).
    fn discover_held(&mut self, project: &Value) -> Result<(), String> {
        let Some(name) = project.get("held").and_then(crate::held::reference) else {
            return Ok(());
        };
        let key = format!("{}\u{0}{}", self.run.cwd, project);
        if !self.discovered.contains_key(&key) {
            let held = self
                .held
                .get(&name)
                .ok_or("a held project's version the link no longer keeps")?;
            let read = crate::held::load(&held.sent)?;
            self.discovered
                .insert(key, crate::loading::Holding::unchanging(read));
        }
        Ok(())
    }

    /// `{"orphans": {"ids": [id | null…], "projects": [{"plan", "tsConfigPath"}…], "checked"?,
    /// "total"?}}`: eess-ts's `orphanExclusions()` over the projects the rules name, each once, in the
    /// order first named ([`eval::diagnose::orphan_exclusions`]). Answers `{"diagnosed": true,
    /// "orphans": […], "scanned": [bool…]}`: whether each file it read (where a rule declares an id)
    /// may hold the directive, in the order read, for the host's `onFileScanned`.
    /// `{"paths": <a project's plan>}` → `{"diagnosed": true, "paths": [path…]}`: the files of the
    /// project the plan names, in the order this engine reads them.
    fn paths(&mut self, plan: &Value) -> Result<Value, String> {
        let key = self.keep(&plan.to_string(), plan)?;
        let project = self.projects.get(&key).ok_or("the project was not kept")?;
        Ok(listing(project))
    }

    /// `{"projectFiles": project}`'s files: [`Link::paths`] of a project this link keeps (or the
    /// host holds); any other is read, or another link's read shared, listed and not kept
    /// (finding 6026): a rule file that asks only for its project's files does not hold the whole
    /// read to the end of its run. Its list is kept, while the read it came from holds
    /// ([`crate::loading::listed`], bug 0705).
    fn listed(&mut self, plan: &Value) -> Result<Value, String> {
        let kept = format!("{}\u{0}{plan}", self.run.cwd);
        if plan.get("held").is_some() {
            return self.paths(plan);
        }
        // The number of the read the list came from (bug 0705): one number, one read, so a host
        // tells a list kept from one read again.
        if self.projects.contains_key(&kept) {
            let mut answer = self.paths(plan)?;
            let read = self.projects.get(&kept).map_or(0, |p| p.read);
            answer["read"] = Value::from(read);
            return Ok(answer);
        }
        let Some((tsconfigs, workspace)) = crate::loading::tsconfigs_of(plan, &self.run.cwd)?
        else {
            return Ok(listing(&*shared(plan, &self.run.cwd)?));
        };
        // The list kept while its read holds, judged as a rule's shared read is (bug 0705).
        let list = crate::loading::listed(tsconfigs, workspace)?;
        Ok(serde_json::json!({
            "diagnosed": true,
            "paths": *list.paths,
            "read": list.read,
            "content": if list.content.is_empty() { Value::Null } else { Value::from(list.content) },
        }))
    }

    /// What a host's view reads of the disk and of a call back's project, outside the rule: `None`
    /// for any other request.
    fn host_reads(&mut self, request: &Value) -> Option<Answer> {
        // `{"fileView": <path>}`: the native view of one file, read from the disk (a package's
        // declarations, a file no rule's project holds), for a host whose checker names a node in a
        // file it holds no view of (finding 4674), written as its text (finding 4520).
        // `"texts"`: the text of a file the host's checker reads from memory, by its path.
        let texts = request.get("texts");
        // `"project"`: the call's project (`{"tsconfig"}` or `{"tsconfigs"}`), whose read serves a
        // file it holds, so a view is of the text the rule and the list were judged on, and the
        // answer names the read's content (`"content"`, spike 0726); any other file is read from
        // the disk, as before. A project that cannot be read is refused by its reason.
        let asks_views = request.get("fileView").is_some() || request.get("fileViews").is_some();
        let read = match request.get("project").filter(|_| asks_views) {
            Some(project) => match self.read_of(project) {
                Ok(read) => Some(read),
                Err(reason) => {
                    return Some(
                        serde_json::json!({ "judged": true, "refused": reason, "files": [] })
                            .into(),
                    );
                }
            },
            None => None,
        };
        let content = read.as_deref().map_or(Value::Null, content_of);
        let held: HashMap<&str, &str> = read
            .as_deref()
            .map_or_else(HashMap::new, project::Project::texts);
        if let Some(path) = request.get("fileView").and_then(Value::as_str) {
            return Some(match self.view_in(path, texts, &held) {
                Ok(view) => Answer::Text(format!(
                    "{{\"judged\":true,\"files\":[{view}],\"content\":{content}}}"
                )),
                Err(reason) => serde_json::json!({ "judged": false, "reason": reason }).into(),
            });
        }
        // `{"fileViews": [<path>…]}`: the views of several such files, built side by side, those
        // that can be read and built in their order (finding 5152: a checker that reads a whole
        // project's files asks for hundreds at once).
        if let Some(paths) = request.get("fileViews").and_then(Value::as_array) {
            let views: Vec<String> =
                crate::pool::map(paths, |p| self.view_in(p.as_str()?, texts, &held).ok())
                    .into_iter()
                    .flatten()
                    .collect();
            return Some(Answer::Text(format!(
                "{{\"judged\":true,\"files\":[{}],\"content\":{content}}}",
                views.join(",")
            )));
        }
        // `{"exportedDeclarations": {"file", "project"}}` and `{"projectFiles": project}`: ts-morph's
        // `SourceFile.getExportedDeclarations()` and `Project.getSourceFiles()` of the project a call
        // back names (`{"tsconfig"}` or `{"tsconfigs"}`), answered with no TypeScript program
        // (finding 5160, [`crate::exported`]). A decline is the view's to refuse by its reason,
        // never the request's.
        let answer = if let Some(asked) = request.get("exportedDeclarations") {
            self.exported_declarations(asked)
        } else {
            let asked = request.get("projectFiles")?;
            call_project_key(asked)
                .and_then(|key| self.listed(&key))
                .map(|mut answer| {
                    answer["judged"] = Value::Bool(true);
                    answer
                })
        };
        Some(
            answer
                .unwrap_or_else(|reason| serde_json::json!({ "judged": true, "refused": reason }))
                .into(),
        )
    }

    /// `{"exportedDeclarations": {"file": path, "project": project}}` → `{"judged": true,
    /// "exports": [[name, [[path, kind, start, end]…]]…]}`: the file's exported declarations in the
    /// project's resolution, each declaration's span in UTF-16 code units.
    fn exported_declarations(&mut self, asked: &Value) -> Result<Value, String> {
        let file = asked["file"]
            .as_str()
            .ok_or("exportedDeclarations with no file")?;
        let project = self.read_of(&asked["project"])?;
        // Bounded: a host that asks of project after project does not keep every file it read.
        if self.exported.len() > 1 << 12 {
            self.exported.clear();
        }
        let path = self.run.path(file).to_string_lossy().into_owned();
        let exported = crate::exported::of_project(&project, &path, &mut self.exported)?;
        let exports: Vec<Value> = exported
            .iter()
            .map(|(name, declarations)| {
                let ds: Vec<Value> = declarations
                    .iter()
                    .map(|d| serde_json::json!([d.path, d.kind, d.start, d.end]))
                    .collect();
                serde_json::json!([name, ds])
            })
            .collect();
        Ok(
            serde_json::json!({ "judged": true, "exports": exports, "content": content_of(&project) }),
        )
    }

    fn orphans(&mut self, asked: &Value) -> Result<Value, String> {
        let ids: Vec<Option<&str>> = asked["ids"]
            .as_array()
            .ok_or("orphanExclusions() with no rule ids")?
            .iter()
            .map(Value::as_str)
            .collect();
        let mut kept: Vec<Arc<project::Project>> = Vec::new();
        for p in asked["projects"].as_array().map_or(&[][..], Vec::as_slice) {
            let plan = &p["plan"];
            let key = self.keep(&plan.to_string(), plan)?;
            kept.push(
                self.projects
                    .get(&key)
                    .cloned()
                    .ok_or("the project was not kept")?,
            );
        }
        let projects: Vec<&project::Project> = kept.iter().map(Arc::as_ref).collect();
        let found = eval::diagnose::orphan_exclusions(
            &ids,
            &projects,
            asked["checked"].as_u64(),
            asked["total"].as_u64(),
        );
        // `onFileScanned`: called for each file only where a rule declares an id.
        let declares = ids.iter().flatten().any(|id| !id.is_empty());
        let scanned: Vec<bool> = if declares {
            projects
                .iter()
                .flat_map(|p| &p.files)
                .map(|f| f.facts.source.contains("eess-exclude"))
                .collect()
        } else {
            Vec::new()
        };
        Ok(serde_json::json!({
            "diagnosed": true,
            "orphans": found.iter().map(eval::diagnose::Orphan::to_json).collect::<Vec<_>>(),
            "scanned": scanned,
        }))
    }

    /// `{"diagnose": {"rules": n, "projects": [{"plan", "tsConfigPath"}…], "targets": [k | null…]}}`:
    /// eess-ts's `diagnose()` of the `n` rules the host holds ([`eval::diagnose::diagnose_asked`]).
    /// What a rule says of itself is asked of the host (`{"call": "diagnose", "rule", "method"}` →
    /// `{"value"}`, or `{"threw"}` when its method threw); what its project says is this engine's.
    /// Answers `{"diagnosed": true, "findings": […]}`, or `{"diagnosed": false, "threw"}`.
    fn diagnosed(
        &mut self,
        asked: &Value,
        host: Option<&mut crate::host_view::HostFn<'_>>,
    ) -> Result<Value, String> {
        let host = host.ok_or("diagnose() asks the rules it is handed: judged only with a host")?;
        let rules = asked["rules"]
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or("diagnose() with no count of rules")?;
        let targets: Vec<Option<usize>> = asked["targets"]
            .as_array()
            .filter(|t| t.len() == rules)
            .ok_or("diagnose() with no project for each rule")?
            .iter()
            .map(|t| t.as_u64().and_then(|k| usize::try_from(k).ok()))
            .collect();
        let mut kept: Vec<(Arc<project::Project>, String)> = Vec::new();
        for p in asked["projects"].as_array().map_or(&[][..], Vec::as_slice) {
            let plan = &p["plan"];
            let key = self.keep(&plan.to_string(), plan)?;
            let project = self
                .projects
                .get(&key)
                .cloned()
                .ok_or("the project was not kept")?;
            let config = p["tsConfigPath"]
                .as_str()
                .ok_or("a project with no tsConfigPath")?
                .to_string();
            kept.push((project, config));
        }
        let worlds: Vec<rest::World> = kept
            .iter()
            .map(|(project, _)| rest::World::new(project))
            .collect();
        let read: Vec<eval::diagnose::Read> = kept
            .iter()
            .zip(&worlds)
            .map(|((project, config), world)| eval::diagnose::Read {
                project,
                world,
                config,
            })
            .collect();
        struct Asking<'h, 'a> {
            host: &'h mut crate::host_view::HostFn<'a>,
            threw: Option<String>,
        }
        impl eval::diagnose::Asked for Asking<'_, '_> {
            fn method(&mut self, rule: usize, name: &str) -> Result<Value, String> {
                let call = serde_json::json!({ "call": "diagnose", "rule": rule, "method": name });
                let text = (self.host)(call.to_string())?;
                let answer: Value = serde_json::from_str(&text)
                    .map_err(|e| format!("the host's answer is not JSON: {e}"))?;
                if let Some(threw) = answer["threw"].as_str() {
                    self.threw = Some(threw.to_string());
                    return Err(format!("{name}() threw"));
                }
                answer
                    .get("value")
                    .cloned()
                    .ok_or_else(|| format!("the host answered {name}() with no value: {answer}"))
            }
        }
        let mut asking = Asking { host, threw: None };
        match eval::diagnose::diagnose_asked(rules, &targets, &read, &mut asking) {
            Ok(said) => Ok(serde_json::json!({
                "diagnosed": true,
                "findings": said.findings.iter().map(eval::diagnose::Finding::to_json).collect::<Vec<_>>(),
                "targets": said.targets,
            })),
            Err(_) if asking.threw.is_some() => {
                Ok(serde_json::json!({ "diagnosed": false, "threw": asking.threw }))
            }
            Err(reason) => Err(reason),
        }
    }

    fn rule(
        &mut self,
        request: &Value,
        started: Instant,
        host: Option<&mut crate::host_view::HostFn<'_>>,
    ) -> Result<Answer, String> {
        let Asked {
            rule,
            registry,
            subjects,
            select,
            elements_of,
        } = asked(request, host.is_some() || reads_no_types(request))?;
        // What a builder says of itself that its plan alone answers is answered before, and
        // without, the project's read (finding 6021): eess-ts reads it off the builder, never the
        // files, and a run that only describes its rules (`explain`) reads no project for it.
        if let Some(names) = request["facts"].as_array()
            && let Some(said) = facts_off_the_plan(&rule, &request["plan"], names)
        {
            return Ok(said.into());
        }
        let key = eval::project_key(&rule).to_string();
        let value = key_value(&key);
        // Every rule shares the project read once (in its working directory: a relative tsconfig
        // path names another project from another directory); a rule with a matcher reads each of
        // its files again only for what that matcher matches (finding 4377).
        let kept = self.keep(&key, &value)?;
        let held_options = self.held_sent(&value)["options"].as_object().cloned();
        let held = self
            .projects
            .get(&kept)
            .map(Arc::as_ref)
            .ok_or("the project was not kept")?;
        let own = if registry.builtins.is_empty() && registry.functions.list.is_empty() {
            None
        } else {
            let mut matchers = reader::Matchers::builtins(registry.builtins);
            matchers.2 = registry.functions.list;
            Some(project::with_matchers(held, matchers))
        };
        let project = own.as_ref().unwrap_or(held);
        // Where the read holds another text of a file the host was sent, the host forgets its views
        // before this rule hands it any (spike 0726).
        self.sent.meet(project);
        let content = content_of(project);
        if eval::needs_exports(&rule) && !self.unused.contains_key(&kept) {
            self.unused.insert(kept.clone(), unused_by_file(project));
        }
        let mut world = rest::World::new(project);
        world.held_options = held_options;
        // A rule with a matcher reads each file again for it only where it looks: the files its
        // selection keeps by path, side by side, now; any other when it asks (finding 4542).
        if own.is_some() {
            eval::read_matched(&rule, project, &world);
        }
        // `{"facts": [<method>…]}` (finding 5203): what the builder says of itself, from its plan,
        // each answered or refused by name; the rule is not judged. A rule whose selection reads a
        // type, asked with a host, has its facts answered once the host's checker has answered
        // its type reads, below (finding 5252).
        let facts_asked = request["facts"].as_array();
        if let Some(names) = facts_asked
            && !(host.is_some() && eval::needs_host(&rule) && !reads_no_types(request))
        {
            let unused = self.unused.get(&kept).cloned().unwrap_or_default();
            return Ok(facts(&rule, &request["plan"], project, &world, &unused, names).into());
        }
        // `examinedUnits()` asks what it needs of the rule itself (`queries::examined_units`): a
        // count can be given where a verdict cannot (an inconsistent-siblings detector whose
        // `inFolder()` matches no file examines none, finding 4675).
        if request["examined"].as_bool() != Some(true)
            && let Some(reason) = eval::cannot_judge(&rule, project, &world)
        {
            return Ok(serde_json::json!({ "judged": false, "reason": reason }).into());
        }
        // `{"select": true}`: `builder.select({ label, identify })`, its elements handed as the
        // host's views name them (`eval::queries::select`); `{"subjects": true}` of a builder other
        // than functions(), the same elements. A selection with predicates written by hand has them
        // answered first, below.
        if elements_of && !eval::needs_host(&rule) {
            let selected = eval::queries::select(&rule, project, &world, &mut self.sent);
            if let Some(said) = said_instead(&world) {
                return Ok(said.into());
            }
            return Ok(selection_answer(
                selected,
                subjects,
                Named {
                    project: &crate::host_view::project_field(&value, &self.run.cwd),
                    content: &content,
                },
                &mut self.sent,
            ));
        }
        let none = HashMap::new();
        // `{"examined": true}`: `builder.examinedUnits()`, what the rule's receipt counts, its
        // functions that decide the selection answered first (below) and its conditions not run.
        // `{"inertAdvice": true}`: an inconsistent-siblings detector's `inertAdvice()`, the same
        // derivation its inert finding is made from (finding 4675).
        if request["inertAdvice"].as_bool() == Some(true) {
            let advice = eval::queries::inert_advice(&rule, project, &world);
            return Ok(match world.followed_all(advice) {
                Ok(advice) => serde_json::json!({ "judged": true, "inertAdvice": advice }),
                Err(reason) => serde_json::json!({ "judged": false, "reason": reason }),
            }
            .into());
        }
        // `{"zeroSubjectsAdvice": true}`: what `zeroSubjectsAdvice()` of an eess-ts builder says,
        // its count of loaded files this engine's (finding 4675), whether or not the rule examines
        // anything (finding 5502); answered where `examinedUnits()` is, after the functions that
        // decide the selection.
        let zero_of = request["zeroSubjectsAdvice"].as_bool() == Some(true);
        let examined_of = request["examined"].as_bool() == Some(true) || zero_of;
        let examined = |rule: &eval::Rule, unused: &HashMap<String, Vec<(String, u32)>>| {
            if zero_of {
                return match eval::diagnose::zero_subjects_advice_of(rule, project, &world, unused)
                {
                    Ok(advice) => {
                        serde_json::json!({ "judged": true, "zeroSubjectsAdvice": advice })
                    }
                    Err(reason) => serde_json::json!({ "judged": false, "reason": reason }),
                };
            }
            let examined = eval::queries::examined_units(rule, project, &world, unused);
            match world.followed_all(examined) {
                Ok(n) => serde_json::json!({ "judged": true, "examined": n }),
                Err(reason) => serde_json::json!({ "judged": false, "reason": reason }),
            }
        };
        if examined_of && !eval::needs_host(&rule) {
            return Ok(examined(&rule, self.unused.get(&kept).unwrap_or(&none)).into());
        }
        // A hand-written condition is answered by the host, called back before the rule is judged.
        if eval::needs_host(&rule) {
            let Some(host) = host else {
                return Ok(
                    serde_json::json!({ "judged": false, "reason": "a condition written as a function: judged only with a host to call back (judgeWith)" }).into(),
                );
            };
            let unused = self.unused.get(&kept).unwrap_or(&none);
            let texts = project.texts();
            let source = |path: &str| texts.get(path).map(ToString::to_string);
            // Each call names the rule's project: where the host builds TypeScript's checker when
            // a function reads a type (decision 4344).
            let mut ask = crate::host_view::Asking {
                host,
                source: &source,
                sent: &mut self.sent,
                project: crate::host_view::project_field(&value, &self.run.cwd),
                content: content.clone(),
                // A project the caller built by hand and holds: its modules are handed as the
                // caller's own source files, no view written (finding 5690).
                own_nodes: request["ownNodes"].as_bool() == Some(true)
                    && value.get("held").is_some(),
            };
            let mut calls = selection_answered(&rule, project, &world, unused, &mut ask)?;
            // ADR-021: a subject a predicate written by hand could not judge refuses the rule, or
            // `select()`, through eess-ts's door, as the host's `ArchConfigError`.
            if let Some(refused) = eval::refusal(&rule, &calls, select) {
                return Ok(refused.into());
            }
            // A door that refused nothing leaves the undecided subjects out: judged again without
            // them (finding 5711).
            if eval::dropped(&rule) {
                calls = selection_answered(&rule, project, &world, unused, &mut ask)?;
            }
            // What eess-ts's own run throws judging the rule is its answer (finding 5704), and
            // reading the selection, every query's: `subjects()`, `select()` and `examinedUnits()`
            // read it (finding 5900).
            if let Some(said) = said_instead(&world) {
                return Ok(said.into());
            }
            if elements_of {
                let selected = eval::queries::select(&rule, project, &world, ask.sent);
                let named = Named {
                    project: &ask.project,
                    content: &ask.content,
                };
                return Ok(selection_answer(selected, subjects, named, ask.sent));
            }
            if examined_of {
                return Ok(examined(&rule, self.unused.get(&kept).unwrap_or(&none)).into());
            }
            // A functions() selection's elements, named by the stand-in condition's marker: its
            // `subjects()`, or its `select()` with `sourceEmpty` as `queries::select` gives it.
            if subjects || select {
                let (elements, files) = crate::host_view::selected(&calls, &source, ask.sent)?;
                let elements = Value::Array(elements);
                let answer = if subjects {
                    ("subjects", elements)
                } else {
                    (
                        "select",
                        serde_json::json!({ "elements": elements, "sourceEmpty": project.files.is_empty() }),
                    )
                };
                let named = Named {
                    project: &ask.project,
                    content: &ask.content,
                };
                return Ok(elements_answer(answer.0, &answer.1, files, named, ask.sent));
            }
            let answers = crate::host_view::answer(&rule, &calls, &mut ask)?;
            // Set once, on the rule this request made.
            let _ = rule.hosted.set(answers);
            if let Some(names) = facts_asked {
                return Ok(facts(&rule, &request["plan"], project, &world, unused, names).into());
            }
        }
        let unused = self.unused.get(&kept).unwrap_or(&none);
        let judged = Judged {
            rule: &rule,
            project,
            world: &world,
            unused,
            started,
        };
        let answer = judged.answer(request, &self.run)?;
        // What eess-ts's own run throws judging the rule is the rule's answer, whatever it found
        // before the throw (finding 5513).
        if let Some(said) = said_instead(&world) {
            return Ok(said.into());
        }
        Ok(answer)
    }
}

/// A rule ready to be judged over its project, for the answers that judge it.
struct Judged<'a, 'w> {
    rule: &'a eval::Rule,
    project: &'a project::Project,
    world: &'a rest::World<'w>,
    unused: &'a HashMap<String, Vec<(String, u32)>>,
    started: Instant,
}

impl Judged<'_, '_> {
    /// `"collect": true` with a terminal: the terminal judged whole; `"collect": true`: the receipt
    /// eess-ts's terminals filter and report (finding 0301), and what the engine wrote on stderr
    /// while judging, for a host whose terminal is the API's; else how many findings, and (`where`)
    /// in which files.
    fn answer(&self, request: &Value, run: &Invocation) -> Result<Answer, String> {
        let (rule, project, world, unused) = (self.rule, self.project, self.world, self.unused);
        let ms = || self.started.elapsed().as_secs_f64() * 1e3;
        const NO_RECEIPT: &str = "the engine counts no subjects for this rule, so it has no receipt to give (ADR-025 clause 4)";
        if request["collect"].as_bool() == Some(true) && !request["terminal"].is_null() {
            let done = terminal_answer(request, rule, project, world, unused, run)?;
            return Ok(match done {
                None => serde_json::json!({ "judged": false, "reason": NO_RECEIPT }),
                Some(terminal) => {
                    serde_json::json!({ "judged": true, "terminal": terminal, "files": project.files.len(), "ms": ms() })
                }
            }
            .into());
        }
        if request["collect"].as_bool() == Some(true) {
            let mut session = eess_kernel::Session::new(String::new());
            return Ok(
                match eval::collected(rule, project, world, unused, &mut session) {
                    None => serde_json::json!({ "judged": false, "reason": NO_RECEIPT }),
                    Some(receipt) => {
                        serde_json::json!({ "judged": true, "receipt": receipt.flat_json(), "stderr": session.stderr, "files": project.files.len(), "ms": ms() })
                    }
                }
                .into(),
            );
        }
        // What the kernel says on stderr while a rule runs is not part of an answer.
        let mut session = eess_kernel::Session::new(String::new());
        let kept = eval::evaluate(rule, project, world, unused, &mut session)
            .receipt
            .violations;
        // A caller that asks where the findings are gets the files, in order, once each.
        let mut where_found: Vec<&str> = Vec::new();
        if request["where"].as_bool() == Some(true) {
            for finding in &kept {
                if where_found.last() != Some(&finding.file.as_str())
                    && !where_found.contains(&finding.file.as_str())
                {
                    where_found.push(finding.file.as_str());
                }
            }
        }
        Ok(
            serde_json::json!({ "judged": true, "findings": kept.len(), "where": where_found, "files": project.files.len(), "ms": ms() }).into(),
        )
    }
}

/// The selection's hand-written predicates (and what else the host answers before the rule is
/// judged: matchers, keys, types, pairs, property types) answered first: each judgement that names
/// candidates answers one or more of them, so this ends. The host calls the judgement then names.
pub(crate) fn selection_answered(
    rule: &eval::Rule,
    project: &project::Project,
    world: &rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
    ask: &mut crate::host_view::Asking,
) -> Result<Vec<String>, String> {
    loop {
        let calls = eval::host_calls(rule, project, world, unused);
        // What eess-ts's own run throws judging the rule is its answer: nothing more is asked
        // (finding 5704: a type read of a file outside TypeScript's program).
        if world.thrown.get().is_some() || world.ran_out().is_some() {
            return Ok(calls);
        }
        let tests: Vec<(&String, &str)> = calls
            .iter()
            .filter_map(|c| crate::host_view::marker_kind(c).map(|k| (c, k)))
            .collect();
        if tests.is_empty() {
            return Ok(calls);
        }
        for (marker, kind) in tests {
            match kind {
                "match" => {
                    let (id, kept) = crate::host_view::matched(marker, ask)?;
                    eval::set_matched(rule, id, kept)?;
                }
                "trivia" => {
                    let (id, kept) = crate::host_view::trivia(marker, ask)?;
                    eval::set_trivia(rule, id, kept)?;
                }
                "key" => {
                    let (id, kept) = crate::host_view::keyed(marker, ask)?;
                    eval::set_keyed(rule, id, kept)?;
                }
                "types" => {
                    let (id, answers) = crate::type_reads::asked(marker, ask)?;
                    eval::set_typed(rule, id, answers)?;
                }
                "reads" => {
                    let (id, answers) = crate::element_reads::asked(marker, ask)?;
                    eval::set_element_read(rule, id, answers)?;
                }
                "pairs" => {
                    let (id, kept) = crate::host_view::paired(marker, ask)?;
                    eval::set_paired(rule, id, kept)?;
                }
                "props" => {
                    let kept = crate::host_view::property_types(marker, ask)?;
                    // One type per declared property of each class, or no answer at all.
                    for ((path, class), texts) in &kept {
                        let declared = project
                            .files
                            .iter()
                            .find(|f| f.path == *path)
                            .and_then(|f| f.facts.classes.get(*class))
                            .map(|c| c.extra.declared.len());
                        if declared != Some(texts.len()) {
                            return Err(format!(
                                "the host's checker answered {} property types for a class of {path} that declares {declared:?}",
                                texts.len()
                            ));
                        }
                    }
                    eval::set_property_types(rule, kept)?;
                }
                _ => {
                    let (id, kept, causes) = crate::host_view::tested(marker, ask, Some(project))?;
                    eval::set_tested(rule, id, kept, causes)?;
                }
            }
        }
    }
}

/// What a rule request asks: the rule its plan makes (read for its selection alone where the
/// request asks for `subjects()` or `select()`, and with the stand-in condition where the host
/// answers the selection first), the registry that numbers its matchers, and the two flags.
struct Asked {
    rule: eval::Rule,
    registry: eval::Registry,
    /// `{"subjects": true}`: `builder.subjects()`.
    subjects: bool,
    /// `{"select": true}`: `builder.select({ label, identify })`.
    select: bool,
    /// The selection's elements are the answer (`select()`, or `subjects()` of a builder other
    /// than functions()).
    elements_of: bool,
}

/// [`Asked`] of a request; `checker`: whether a host's TypeScript checker is there to answer the
/// types a rule reads.
/// `{"facts": [<method>…]}`: each method's answer for the rule, read off its plan, or why not.
fn facts(
    rule: &eval::Rule,
    plan: &Value,
    project: &project::Project,
    world: &rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
    names: &[Value],
) -> Value {
    let mut out = serde_json::Map::new();
    for name in names.iter().filter_map(Value::as_str) {
        // A duplicate-bodies detector always asserts (`TerminalBuilder.assertsSomething()`, which it
        // does not override); every other rule's advice is the check gate's own.
        let advice = || {
            if rule.duplicates.is_some() {
                return Ok(None);
            }
            eval::queries::assertion_advice(rule, project, world, unused)
        };
        let answer: Result<Value, String> = match name {
            "describeRule" => eval::queries::describe_rule_over(
                rule,
                eval::diagnose::declared_id(plan),
                project,
                world,
            ),
            "globs" => eval::queries::globs(rule, plan),
            // The gate's own advice where the rule asserts nothing; else the class's text, which
            // eess-ts gives whether or not the rule asserts (finding 5330).
            "assertionAdvice" => advice().map(|a| {
                Value::String(a.unwrap_or_else(|| eval::queries::class_assertion_advice(rule)))
            }),
            "assertsSomething" => advice().map(|a| Value::Bool(a.is_none())),
            "assertsCardinality" => eval::queries::asserts_cardinality(rule).map(Value::Bool),
            "declaresEmpty" => Ok(Value::Bool(eval::queries::declares_empty(rule))),
            "forbiddenTargets" => Ok(forbidden_targets(rule)),
            other => Err(format!(
                "{other}() is not a fact this engine reads off a plan"
            )),
        };
        out.insert(name.to_string(), fact_answer(answer));
    }
    serde_json::json!({ "judged": true, "facts": out })
}

/// The globs that the rule forbids an import by, which `diagnose()` asks of the rule's project.
fn forbidden_targets(rule: &eval::Rule) -> Value {
    let forbidden = eval::targets::forbidden(rule).into_iter();
    forbidden.map(|one| one.to_json()).collect()
}

/// A fact's answer: `{"value"}`, or `{"refused"}` saying why.
fn fact_answer(answer: Result<Value, String>) -> Value {
    match answer {
        Ok(value) => serde_json::json!({ "value": value }),
        Err(refused) => serde_json::json!({ "refused": refused }),
    }
}

/// [`facts`]' answer where every fact asked is read off the plan alone, no project needed: `globs`,
/// `assertsCardinality`, `declaresEmpty`, and `describeRule` but for a slice rule with no declared
/// id, whose sentence names the slices found on the disk (`eval_rest::slices_read`). `None` where a
/// fact needs the project (finding 6021).
fn facts_off_the_plan(rule: &eval::Rule, plan: &Value, names: &[Value]) -> Option<Value> {
    let id = eval::diagnose::declared_id(plan);
    let mut out = serde_json::Map::new();
    for name in names {
        let name = name.as_str()?;
        let answer = match name {
            "describeRule" if id.is_some() || !crate::eval_rest::reads_slices(rule) => {
                eval::queries::describe_rule(rule, id)
            }
            "globs" => eval::queries::globs(rule, plan),
            "assertsCardinality" => eval::queries::asserts_cardinality(rule).map(Value::Bool),
            "declaresEmpty" => Ok(Value::Bool(eval::queries::declares_empty(rule))),
            "forbiddenTargets" => Ok(forbidden_targets(rule)),
            _ => return None,
        };
        out.insert(name.to_string(), fact_answer(answer));
    }
    Some(serde_json::json!({ "judged": true, "facts": out }))
}

/// A `{"facts": […]}` request whose every fact is read off the plan and never judges a subject
/// (`describeRule`, `globs`, `assertsCardinality`, `declaresEmpty`): a predicate or condition that
/// reads types is read as written, with no type asked (finding 5206).
fn reads_no_types(request: &Value) -> bool {
    request["facts"].as_array().is_some_and(|names| {
        !names.is_empty()
            && names.iter().all(|n| {
                matches!(
                    n.as_str(),
                    Some(
                        "describeRule"
                            | "globs"
                            | "assertsCardinality"
                            | "declaresEmpty"
                            | "forbiddenTargets"
                    )
                )
            })
    })
}

fn asked(request: &Value, checker: bool) -> Result<Asked, String> {
    let id = request["id"].as_str().unwrap_or("(no id)").to_string();
    let sidecar: HashMap<String, usize> = HashMap::new();
    // The matchers a rule asks for are numbered for that rule alone.
    let mut registry = eval::Registry::new(0);
    // A host's TypeScript checker answers the return types a rule reads (decision 4344).
    registry.functions.checker = checker;
    // `{"subjects": true}`: a functions() selection's elements, as `builder.subjects()` gives
    // them (finding 4378): the selection judged with a stand-in condition the host is never
    // asked, whose marker names the elements; each handed as the host's views name it.
    let subjects = request["subjects"].as_bool() == Some(true);
    // `{"select": true}` of a functions() selection: the same elements (finding 5503).
    let select = request["select"].as_bool() == Some(true);
    // Any other builder's `subjects()` is its selected elements, as its `select()` hands them.
    let by_stand_in =
        (subjects || select) && crate::host_view::subjects_by_stand_in(&request["plan"]);
    let elements_of = (subjects || select) && !by_stand_in;
    let plan = if by_stand_in {
        crate::host_view::selection_plan(&request["plan"])?
    } else {
        request["plan"].clone()
    };
    let mut rule = eval::rule_of(&id, &plan, &sidecar, &mut registry)?;
    // A selection is read for its predicates alone: its conditions are not run.
    if subjects || select {
        eval::selection_only(&mut rule);
    }
    // A selection whose predicates are written by hand is judged with the stand-in condition, so
    // they are called back before its elements are read.
    // `examinedUnits()` of a selection with no condition, whose predicates the host or its
    // checker answers: judged with the stand-in condition too, so they are asked (a rule that
    // asserts nothing is otherwise stopped before its selection is read).
    let examined_selection = request["examined"].as_bool() == Some(true)
        && eval::needs_host(&rule)
        && !eval::has_conditions(&rule)
        && rule_is_selection(&plan);
    if (elements_of || examined_selection) && eval::needs_host(&rule) {
        registry = eval::Registry::new(0);
        registry.functions.checker = checker;
        rule = eval::rule_of(
            &id,
            &crate::host_view::stand_in_plan(&plan)?,
            &sidecar,
            &mut registry,
        )?;
        eval::selection_only(&mut rule);
    }
    // `subjects()`, `select()` and `examinedUnits()` read the selection as eess-ts's
    // `filterElements()` does, with none of the rule run's gates before it (finding 5852).
    if subjects || select || request["examined"].as_bool() == Some(true) {
        eval::for_query(&mut rule);
    }
    Ok(Asked {
        rule,
        registry,
        subjects,
        select,
        elements_of,
    })
}

/// A rule's terminal, judged whole (finding 4285): the rule, its filters, the check options and what
/// the terminal writes, in a session that starts where the host's run stands (`run`: the comment
/// suppressions so far, whether the diff notice was said). `None` where the engine counts no
/// subjects for the rule. What it did:
///
///   {"writes": [[<stream>, <text>]…], "result": <receipt> | null,
///    "threw": {"violations", "reason"} | null, "written": <n>,
///    "run": {"suppressions": [<those this terminal recorded>…], "diffNoticed",
///            "coverage": [{"rule", "subjects", "edges", "reason"}…]}}
fn terminal_answer(
    request: &Value,
    rule: &eval::Rule,
    project: &project::Project,
    world: &rest::World,
    unused: &HashMap<String, Vec<(String, u32)>>,
    run: &Invocation,
) -> Result<Option<Value>, String> {
    terminal_answer_with(request, run, |session, terminal, options| {
        eval::terminal_with(rule, project, world, unused, session, terminal, options)
    })
}

/// [`terminal_answer`] for any rule: `judged` runs the terminal in the session it is handed, with
/// the request's terminal and options.
pub(crate) fn terminal_answer_with(
    request: &Value,
    run: &Invocation,
    judged: impl FnOnce(
        &mut eess_kernel::Session,
        eval::Terminal,
        &eval::TerminalOptions,
    ) -> eval::Terminated,
) -> Result<Option<Value>, String> {
    use eess_kernel::baseline::dialect::Baseline;
    use eess_kernel::diff_aware::DiffFilter;
    use eess_kernel::report::OutputFormat;
    let terminal = match request["terminal"].as_str() {
        Some("check") => eval::Terminal::Check,
        Some("warn") => eval::Terminal::Warn,
        Some("violations") => eval::Terminal::Violations,
        other => return Err(format!("not a terminal: {other:?}")),
    };
    // As stock's terminal reads its option: `auto` is the terminal report (finding 5967).
    let format = match request["format"].as_str() {
        None => OutputFormat::Terminal,
        Some(text) => {
            OutputFormat::of_option(text).ok_or_else(|| format!("not a format: {text:?}"))?
        }
    };
    let baseline = match &request["baseline"] {
        Value::Null => None,
        given => Some(Baseline::from_host("eess-ts", given)?),
    };
    let diff = match &request["diff"] {
        Value::Null => None,
        given => Some(DiffFilter::from_host(given)?),
    };
    let options = eval::TerminalOptions {
        format,
        baseline: baseline.as_ref(),
        diff: diff.as_ref(),
        aggregating: request["aggregating"].as_bool() == Some(true),
    };
    // Colour as `ansi.ts` decides it, from the host's environment and its stdout.
    let mut run = run.clone();
    run.stdout_is_terminal = request["stdoutIsTerminal"].as_bool() == Some(true);
    let mut session = eess_kernel::Session::for_invocation(&run);
    let before = seeded(&mut session, &request["run"]);
    let done = judged(&mut session, terminal, &options);
    if let Some(why) = done.declined {
        return Err(why);
    }
    if !done.counted {
        return Ok(None);
    }
    // Each violation as the host's object, its keys in eess-ts's order (finding 4496).
    let answered = |list: &[eess_kernel::Violation]| -> Vec<Value> {
        list.iter()
            .map(eess_kernel::violation::host_answer)
            .collect()
    };
    let (result, threw) = match done.ended {
        Ok(receipt) => {
            let mut result = receipt.flat_json();
            result["violations"] = Value::Array(answered(&receipt.violations));
            (result, Value::Null)
        }
        Err(error) => (
            Value::Null,
            serde_json::json!({ "violations": answered(&error.violations), "reason": error.reason }),
        ),
    };
    let recorded: Vec<Value> = session.comment_suppressions()[before..]
        .iter()
        .map(eess_kernel::session::Suppression::relayed_as_stock)
        // And the entries of `.excluding()` it used, for the run to fold another rule of its id by (ADR-028 clause 7).
        .chain(session.used_exclusions_relayed())
        .collect();
    let mut answer = serde_json::json!({
        "writes": session.writes_in_order(),
        "result": result,
        "threw": threw,
        "written": done.written,
        "run": {
            "suppressions": recorded,
            "diffNoticed": session.diff_noticed(),
            // What its dependency conditions tested of their edges (`recordEdgeCoverage`).
            "coverage": session.edge_coverage().iter().map(|c| serde_json::json!({
                "rule": c.rule,
                "subjects": c.subjects,
                "edges": c.edges,
                "reason": match c.reason {
                    eess_kernel::session::UntestedReason::NoEdges => "no-edges",
                    eess_kernel::session::UntestedReason::AllFiltered => "all-filtered",
                    eess_kernel::session::UntestedReason::NoneMatched => "none-matched",
                },
            })).collect::<Vec<_>>(),
        },
    });
    if done.carrying {
        answer[CARRYING] = Value::Bool(true);
    }
    Ok(Some(answer))
}

/// The host's run so far, in `session`: `{"suppressions": [{"ruleId", "file"}…], "diffNoticed"}`.
/// Answers how many suppressions it held before this terminal.
fn seeded(session: &mut eess_kernel::Session, run: &Value) -> usize {
    for s in run["suppressions"].as_array().into_iter().flatten() {
        session.record_comment_suppression(
            s["ruleId"].as_str().unwrap_or_default(),
            s["file"].as_str().unwrap_or_default(),
        );
    }
    session.set_diff_noticed(run["diffNoticed"].as_bool() == Some(true));
    session.comment_suppressions().len()
}

/// The project key of a call back's project (`{"tsconfig": path}`, `{"tsconfigs": [path…]}`), as
/// a rule's `project(…)` or `workspace([…])` keys it; a project built by hand has none here.
fn call_project_key(project: &Value) -> Result<Value, String> {
    if let Some(tsconfig) = project.get("tsconfig").and_then(Value::as_str) {
        return Ok(serde_json::json!({ "chain": [{ "name": "project", "args": [tsconfig] }] }));
    }
    if let Some(tsconfigs) = project.get("tsconfigs").filter(|t| t.is_array()) {
        return Ok(serde_json::json!({ "chain": [{ "name": "workspace", "args": [tsconfigs] }] }));
    }
    Err("a project the native exports do not read (one built by hand, or none)".to_string())
}

/// What answers a rule in place of its judgement: what eess-ts's own run throws, or why the engine gave up
/// on it ([`rest::World::ran_out`]).
fn said_instead(world: &rest::World) -> Option<Value> {
    if let Some(thrown) = world.thrown.get() {
        return Some(serde_json::json!({ "judged": true, "thrown": thrown_json(thrown) }));
    }
    let reason = world.ran_out()?;
    Some(serde_json::json!({ "judged": false, "reason": reason }))
}

/// What the host throws for what the judgement set ([`crate::rest::World::thrown`]): its class and
/// message, and an `ArchConfigError`'s subject.
fn thrown_json(thrown: &crate::rest::Thrown) -> Value {
    let mut json = serde_json::json!({ "name": thrown.name, "message": thrown.message });
    if let Some(subject) = thrown.subject {
        json["subject"] = Value::from(subject);
    }
    json
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Finding 4920: a selection's answer is written around its views' text. It is the text
    /// `json!` writes of the views' values, byte for byte; a field set after it is written last, as
    /// on a value; read back, it is that value.
    #[test]
    fn a_selection_answer_written_around_its_views_is_the_text_of_its_values() {
        let sources = [
            (
                "/p/a.ts",
                "app.get('/a', h)\n// \u{e9} \u{1F600}\nconst s = `x${1}y\\n`\n",
            ),
            ("/p/b.tsx", "export const C = () => <div a=\"b\">t</div>\n"),
            ("/p/c.ts", ""),
        ];
        let source = |path: &str| {
            sources
                .iter()
                .find(|(p, _)| *p == path)
                .map(|(_, t)| t.to_string())
        };
        let marker = serde_json::json!({ "fn": crate::host_view::SUBJECTS, "elements":
            [{ "file": "/p/a.ts" }, { "file": "/p/b.tsx" }, { "file": "/p/c.ts" }] })
        .to_string();
        let project = serde_json::json!({ "tsconfig": "/p/tsconfig.json" });
        let population = serde_json::json!([[["/p/a.ts", [["SourceFile", 0, 3]]]]]);
        let views: Vec<Value> = sources
            .iter()
            .map(|(p, t)| crate::host_view::file_view(p, t).unwrap())
            .collect();
        for key in ["select", "subjects"] {
            let written = || {
                let mut sent = crate::host_view::Sent::default();
                crate::host_view::selected(std::slice::from_ref(&marker), &source, &mut sent)
                    .unwrap()
            };
            let (elements, files) = written();
            assert_eq!(files.len(), 3);
            let elements = Value::Array(elements);
            let mut whole = serde_json::Map::new();
            whole.insert("judged".into(), true.into());
            whole.insert(key.into(), elements.clone());
            whole.insert("files".into(), Value::Array(views.clone()));
            whole.insert("project".into(), project.clone());
            let mut whole = Value::Object(whole);
            whole["content"] = Value::Null;
            let named = Named {
                project: &project,
                content: &Value::Null,
            };
            let mut sent = crate::host_view::Sent::default();
            let text = elements_answer(key, &elements, files, named, &mut sent).text();
            assert_eq!(text, whole.to_string(), "{key}");
            let answer = elements_answer(key, &elements, written().1, named, &mut sent);
            assert_eq!(answer.value(), whole, "{key}");
            whole["populations"] = population.clone();
            let answer = elements_answer(key, &elements, written().1, named, &mut sent);
            assert_eq!(
                answer.with("populations", population.clone()).text(),
                whole.to_string(),
                "{key}"
            );
        }
        // No views: an empty list.
        let none = Named {
            project: &Value::Null,
            content: &Value::Null,
        };
        let mut sent = crate::host_view::Sent::default();
        let empty = elements_answer(
            "select",
            &Value::Null,
            crate::host_view::Written::default(),
            none,
            &mut sent,
        );
        assert_eq!(
            empty.text(),
            r#"{"judged":true,"select":null,"files":[],"project":null,"content":null}"#
        );
        // A field set on an empty object, written or a value.
        assert_eq!(
            Answer::Text("{}".to_string()).with("a", 1.into()).text(),
            r#"{"a":1}"#
        );
        assert_eq!(
            Answer::from(serde_json::json!({}))
                .with("a", 1.into())
                .text(),
            r#"{"a":1}"#
        );
    }

    /// Sibling files under `dir/src/f`: five, one of which calls `this.normalize()` (no folder within
    /// an edit of a majority), for an inconsistent-siblings detector over `project('tsconfig.json')`.
    fn siblings_project(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-{name}-{}", std::process::id()));
        let src = dir.join("src/f");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        for (i, body) in ["this.normalize()", "1", "2", "3", "4"].iter().enumerate() {
            std::fs::write(
                src.join(format!("s{i}.ts")),
                format!("export class S{i} {{\n  m() {{\n    return {body}\n  }}\n}}\n"),
            )
            .unwrap();
        }
        std::fs::canonicalize(&dir).unwrap()
    }

    fn siblings_plan(extra: serde_json::Value, inert_emit: Option<bool>) -> serde_json::Value {
        let mut chain = vec![
            serde_json::json!({ "name": "smells", "from": "@nielspeter/eess-ts", "args": [] }),
            serde_json::json!({ "name": "inconsistentSiblings", "args": [{ "chain": [
                { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
            ] }] }),
            serde_json::json!({ "name": "minLines", "args": [1] }),
            serde_json::json!({ "name": "forPattern", "args": [{ "chain": [
                { "name": "call", "from": "@nielspeter/eess-ts", "args": ["this.normalize"] },
            ] }] }),
        ];
        chain.extend(extra.as_array().unwrap().iter().cloned());
        let mut plan = serde_json::json!({ "chain": chain });
        if let Some(emit) = inert_emit {
            plan["inertEmit"] = serde_json::json!(emit);
        }
        plan
    }

    /// `inertEmitEnabled()` answered `true` by a subclass (finding 4674): an inert detector's only
    /// finding is its inert finding, whose message is `inertAdvice()`'s, unsuppressable, with no file;
    /// without it, none. `.expectEmpty()` over sibling files that exist: the expired declaration first,
    /// and no inert finding (the advice is empty for a rule declared empty).
    #[test]
    fn an_inert_detector_emits_its_advice_where_asked_and_an_expired_declaration_comes_first() {
        let dir = siblings_project("inert");
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let collect = |plan: serde_json::Value| serde_json::json!({ "id": "(no id)", "collect": true, "plan": plan });
        let advice = link.answer(&serde_json::json!({ "id": "inertAdvice()", "inertAdvice": true, "plan": siblings_plan(serde_json::json!([]), Some(true)) }));
        assert_eq!(advice["judged"], true, "{advice}");
        let advice = advice["inertAdvice"].as_str().unwrap().to_string();
        assert!(
            advice.starts_with(
                "This detector examined 5 sibling files, but only 1 of them hold the pattern"
            ),
            "{advice}"
        );
        let emitted = link.answer(&collect(siblings_plan(serde_json::json!([]), Some(true))));
        let found = emitted["receipt"]["violations"].as_array().unwrap();
        assert_eq!(found.len(), 1, "{emitted}");
        assert_eq!(found[0]["message"], advice.as_str());
        assert_eq!(found[0]["suggestion"], advice.as_str());
        assert_eq!(found[0]["bypassFilters"], true);
        assert_eq!(found[0]["file"], "");
        assert_eq!(
            found[0]["element"],
            "inert:call to 'this.normalize':::false:1"
        );
        assert_eq!(emitted["receipt"]["examined"], 5);
        let silent = link.answer(&collect(siblings_plan(serde_json::json!([]), None)));
        assert_eq!(
            silent["receipt"]["violations"],
            serde_json::json!([]),
            "{silent}"
        );
        let declared = link.answer(&collect(siblings_plan(
            serde_json::json!([{ "name": "expectEmpty", "args": [] }]),
            Some(true),
        )));
        assert_eq!(declared["judged"], true, "{declared}");
        let found = declared["receipt"]["violations"].as_array().unwrap();
        assert_eq!(found.len(), 1, "{declared}");
        assert_eq!(
            found[0]["message"],
            ".expectEmpty() asserted this rule examines nothing, and it examined 5 sibling files."
        );
        assert_eq!(found[0]["bypassFilters"], true);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A crossLayer rule whose pair condition, written by hand, does not diagnose its own empty
    /// layers (plan 0081): a layer glob that can never match is the gate's finding, before any pair is
    /// asked; one that does (`ownsEmpty`) is judged, its condition called back.
    #[test]
    fn a_dead_layer_glob_gates_a_pair_condition_that_does_not_own_it() {
        let dir = siblings_project("layers");
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let rule = |owns: bool| {
            let mut condition = serde_json::json!({ "host": 0, "description": "be untagged" });
            if owns {
                condition["ownsEmpty"] = serde_json::json!(true);
            }
            serde_json::json!({ "id": "(no id)", "collect": true, "plan": { "chain": [
                { "name": "crossLayer", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "layer", "args": ["live", "**/src/f/**"] },
                { "name": "layer", "args": ["ghost", "**/src/nowhere-at-all/**"] },
                { "name": "mapping", "args": [{ "opaque": "function", "source": "() => true" }] },
                { "name": "forEachPair", "args": [] },
                { "name": "should", "args": [condition] },
            ] } })
        };
        let mut asked = 0;
        let gated = link.answer_with(
            &rule(false),
            Some(&mut |_: String| -> Result<String, String> {
                asked += 1;
                Ok(r#"{"violations":[]}"#.to_string())
            }),
        );
        assert_eq!(asked, 0, "{gated}");
        let found = gated["receipt"]["violations"].as_array().unwrap();
        assert_eq!(found.len(), 1, "{gated}");
        assert_eq!(found[0]["element"], "**/src/nowhere-at-all/**");
        // `PairFinalBuilder` keeps `TerminalBuilder.describeRule()`: an id-less rule is `unnamed`
        // (finding 5514).
        assert_eq!(found[0]["rule"], "unnamed", "{gated}");
        let message = found[0]["message"].as_str().unwrap();
        assert!(
            message.starts_with("This rule's discovery glob layer(\"ghost\", \"**/src/nowhere-at-all/**\") can never match anything")
                && message.contains("so it discovers nothing to check and cannot fail"),
            "{message}"
        );
        assert_eq!(gated["receipt"]["examined"], 0);
        let mut asked = 0;
        let owned = link.answer_with(
            &rule(true),
            Some(&mut |_: String| -> Result<String, String> {
                asked += 1;
                Ok(r#"{"violations":[]}"#.to_string())
            }),
        );
        assert_eq!(owned["judged"], true, "{owned}");
        assert_eq!(asked, 1, "{owned}");
        // It says that it diagnoses them, and did not: the rule compared nothing, and is told so (bug 1262).
        let found = owned["receipt"]["violations"].as_array().unwrap();
        let said: Vec<&Value> = found.iter().map(|v| &v["message"]).collect();
        assert_eq!(
            said,
            [
                "Layer \"ghost\" matched 0 files — a pairing over an empty layer enforces nothing. Fix the layer glob."
            ],
            "{owned}"
        );
        // Its `describeRule()` (`eess-ts explain`) names it as its gates do: `unnamed`, the
        // instruction falling back to its reason (finding 5562).
        let mut asked_facts = rule(false);
        asked_facts["facts"] = serde_json::json!(["describeRule"]);
        let said = link.answer(&asked_facts);
        assert_eq!(
            said["facts"]["describeRule"]["value"]["rule"], "unnamed",
            "{said}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What a builder says of itself off its plan (`describeRule()` with a declared id, `globs()`,
    /// `assertsCardinality()`, `declaresEmpty()`) is answered without the project's read (finding
    /// 6021): a project that cannot be read does not refuse it, as eess-ts never reads the files
    /// for it; a fact that needs the project still reads it, and is refused by its reason.
    #[test]
    fn facts_off_the_plan_are_answered_without_reading_the_project() {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-facts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let asked = |facts: Value| {
            serde_json::json!({ "id": "describeRule()", "facts": facts, "plan": { "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["no-such-tsconfig.json"] }
                ] }] },
                { "name": "that", "args": [] },
                { "name": "resideInFile", "args": ["**/src/**"] },
                { "name": "should", "args": [] },
                { "name": "notImportFrom", "args": ["**/db/**"] },
                { "name": "rule", "args": [{ "id": "layers/no-db", "because": "a reason" }] }
            ] } })
        };
        let said = link.answer(&asked(serde_json::json!([
            "describeRule",
            "globs",
            "assertsCardinality",
            "declaresEmpty"
        ])));
        assert_eq!(said["judged"], true, "{said}");
        assert_eq!(
            said["facts"]["describeRule"]["value"]["id"], "layers/no-db",
            "{said}"
        );
        for fact in ["globs", "assertsCardinality", "declaresEmpty"] {
            assert!(said["facts"][fact].get("value").is_some(), "{fact}: {said}");
        }
        let advice = link.answer(&asked(serde_json::json!(["assertsSomething"])));
        assert_ne!(
            advice["judged"], true,
            "the project is read for it: {advice}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `modules(p).should().notContain(m)` and `contain(m)` with a matcher written by hand and no
    /// `syntaxKinds` (finding 4790, eess's own `arch.rules.ts`): its `matches` is the host's, asked
    /// of every node below each file (`findMatchesBroad`), and of the nodes it holds for the
    /// innermost are the matches, each a finding named by the declaration around it, the file where
    /// none is; `contain` names the file that has none.
    #[test]
    fn a_module_body_condition_asks_a_broad_matcher_written_by_hand_of_every_node() {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-broad-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        let dirty = "export function legacy() {\n  return eval('1')\n}\nconst x = eval('2')\n";
        std::fs::write(dir.join("src/dirty.ts"), dirty).unwrap();
        std::fs::write(dir.join("src/clean.ts"), "export const y = 1\n").unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let rule = |condition: &str| {
            serde_json::json!({ "id": "(no id)", "collect": true, "plan": { "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "should", "args": [] },
                { "name": condition, "args": [{ "host": 0, "description": "an eval call", "kinds": [] }] },
            ] } })
        };
        // The host's `matches`: every node whose text holds `eval(`, read from the file's walk.
        let mut asked = 0;
        let mut host = |call: String| -> Result<String, String> {
            let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
            assert_eq!(call["call"], "matches", "{call}");
            let elements = call["elements"].as_array().unwrap();
            asked += elements.len();
            let results: Vec<bool> = elements
                .iter()
                .map(|e| {
                    let path = e["file"].as_str().unwrap();
                    let source = std::fs::read_to_string(path).unwrap();
                    let tree = crate::ts_kinds::file_tree(path, &source).unwrap();
                    let n = &tree.nodes[e["node"].as_u64().unwrap() as usize];
                    source[n.start as usize..n.end as usize].contains("eval(")
                })
                .collect();
            Ok(serde_json::json!({ "results": results }).to_string())
        };
        let judged = link.answer_with(&rule("notContain"), Some(&mut host));
        assert_eq!(judged["judged"], true, "{judged}");
        let found = judged["receipt"]["violations"].as_array().unwrap();
        let shown: Vec<(&str, &str, u64)> = found
            .iter()
            .map(|v| {
                (
                    v["element"].as_str().unwrap(),
                    v["message"].as_str().unwrap(),
                    v["line"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("legacy", "legacy contains an eval call at line 2", 2),
                ("dirty.ts", "dirty.ts contains an eval call at line 4", 4),
            ],
            "{judged}"
        );
        assert!(found[0]["identity"].is_string(), "{judged}");
        let contained = link.answer_with(&rule("contain"), Some(&mut host));
        assert_eq!(contained["judged"], true, "{contained}");
        let found = contained["receipt"]["violations"].as_array().unwrap();
        assert_eq!(found.len(), 1, "{contained}");
        assert_eq!(found[0]["element"], "clean.ts");
        assert_eq!(
            found[0]["message"],
            "clean.ts does not contain an eval call"
        );
        assert!(asked > 20, "every node below each file is asked: {asked}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A matcher written by hand over files holding the forms the walk declined until finding 4940
    /// (an import attribute, an import alias of a name, a dotted namespace name, a namespace inside
    /// a function): its candidates are named from the walk, which now rebuilds them, so a call
    /// condition's, a class body's and a module body's matcher are each asked and judged. HEAD
    /// declined each rule before any call back: `the native view of <path> is not built: <reason>`.
    /// The files and the findings are the prototype's `native-unbuilt-matcher.test.ts`, whose
    /// expectations are stock eess-ts's (`8595143`).
    #[test]
    fn a_matcher_over_files_of_the_forms_the_walk_now_rebuilds_is_judged() {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-forms-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        let class = |name: &str| {
            format!(
                "export class {name} {{\n  field =\n    // TODO: a real value\n    1\n  m() {{ return eval('x' + use('y', 'x1')) }}\n}}\n"
            )
        };
        let files = [
            (
                "attribute.ts",
                format!(
                    "// é\nimport data from 'some-package/data.json' with {{ type: 'json' }}\nexport * from 'some-package' with {{ type: 'json' }}\n{}",
                    class("Attributed")
                ),
            ),
            (
                "alias.ts",
                format!(
                    "// é\nnamespace Lib {{ export namespace Inner {{ export const v = 1 }} }}\nimport v = Lib.Inner.v\nexport const w = use('x', v)\n{}",
                    class("Aliased")
                ),
            ),
            (
                "dotted.ts",
                format!(
                    "// é\nnamespace A.B {{ export const c = eval('x2') }}\n{}export class Base {{ b = 1 }}\n",
                    class("Dotted")
                ),
            ),
            (
                "inner.ts",
                format!(
                    "// é\nexport function outer(): number {{\n  namespace N {{ export const x = use('x3') }}\n  return N.x\n}}\n{}",
                    class("Inner")
                ),
            ),
        ];
        for (name, text) in &files {
            assert!(
                crate::ts_kinds::file_tree(name, text).is_ok(),
                "{name} walks"
            );
            std::fs::write(dir.join("src").join(name), text).unwrap();
        }
        let dir = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let rule = |head: &str, condition: &str, kinds: Value| {
            serde_json::json!({ "id": "(no id)", "collect": true, "plan": { "chain": [
                { "name": head, "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "should", "args": [] },
                { "name": condition, "args": [{ "host": 0, "description": "the match", "kinds": kinds }] },
            ] } })
        };
        // The host's `matches`, by the text of each candidate, read from its file's walk.
        let judged = |link: &mut Link, plan: &Value, holds: &dyn Fn(&str) -> bool| {
            let mut host = |call: String| -> Result<String, String> {
                let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
                assert_eq!(call["call"], "matches", "{call}");
                let results: Vec<bool> = call["elements"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|e| {
                        let path = e["file"].as_str().unwrap();
                        let source = std::fs::read_to_string(path).unwrap();
                        let tree = crate::ts_kinds::file_tree(path, &source).unwrap();
                        let n = &tree.nodes[e["node"].as_u64().unwrap() as usize];
                        holds(&source[n.start as usize..n.end as usize])
                    })
                    .collect();
                Ok(serde_json::json!({ "results": results }).to_string())
            };
            let said = link.answer_with(plan, Some(&mut host));
            assert_eq!(said["judged"], true, "{said}");
            let mut shown: Vec<String> = said["receipt"]["violations"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| {
                    let file = v["file"].as_str().unwrap().rsplit('/').next().unwrap();
                    format!(
                        "{} {file}:{} {}",
                        v["element"].as_str().unwrap(),
                        v["line"],
                        v["message"].as_str().unwrap()
                    )
                })
                .collect();
            shown.sort();
            shown
        };
        let calls = judged(
            &mut link,
            &rule(
                "calls",
                "notHaveArgumentContaining",
                serde_json::json!(["StringLiteral"]),
            ),
            &|text| text.contains('x'),
        );
        assert_eq!(
            calls,
            [
                "eval alias.ts:9 eval argument contains the match at line 9",
                "eval alias.ts:9 eval argument contains the match at line 9",
                "eval attribute.ts:8 eval argument contains the match at line 8",
                "eval attribute.ts:8 eval argument contains the match at line 8",
                "eval dotted.ts:2 eval argument contains the match at line 2",
                "eval dotted.ts:7 eval argument contains the match at line 7",
                "eval dotted.ts:7 eval argument contains the match at line 7",
                "eval inner.ts:10 eval argument contains the match at line 10",
                "eval inner.ts:10 eval argument contains the match at line 10",
                "use alias.ts:4 use argument contains the match at line 4",
                "use alias.ts:9 use argument contains the match at line 9",
                "use attribute.ts:8 use argument contains the match at line 8",
                "use dotted.ts:7 use argument contains the match at line 7",
                "use inner.ts:10 use argument contains the match at line 10",
                "use inner.ts:3 use argument contains the match at line 3",
            ]
        );
        let classes = judged(
            &mut link,
            &rule(
                "classes",
                "notContain",
                serde_json::json!(["CallExpression"]),
            ),
            &|text| text.starts_with("eval("),
        );
        assert_eq!(
            classes,
            [
                // At the match's line (eess bug 0304; stock 8595143 anchors each at its class).
                "Aliased alias.ts:9 Aliased contains the match at line 9",
                "Attributed attribute.ts:8 Attributed contains the match at line 8",
                "Dotted dotted.ts:7 Dotted contains the match at line 7",
                "Inner inner.ts:10 Inner contains the match at line 10",
            ]
        );
        let modules = judged(
            &mut link,
            &rule("modules", "notContain", serde_json::json!([])),
            &|text| text.contains("eval("),
        );
        assert_eq!(
            modules,
            [
                "Aliased.m alias.ts:9 Aliased.m contains the match at line 9",
                "Attributed.m attribute.ts:8 Attributed.m contains the match at line 8",
                "Dotted.m dotted.ts:7 Dotted.m contains the match at line 7",
                "Inner.m inner.ts:10 Inner.m contains the match at line 10",
                "dotted.ts dotted.ts:2 dotted.ts contains the match at line 2",
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A predicate written by hand (`{ description, test }`, sent `predicate: true`) given to
    /// `satisfy()` after `.should()` filters, as eess-ts's `satisfy` takes it by its shape, so the
    /// rule asserts nothing and says so; it is never asked for an `evaluate` (finding 4833).
    #[test]
    fn a_predicate_written_by_hand_after_should_filters_and_the_rule_asserts_nothing() {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-sneaky-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(dir.join("src/a.ts"), "export const a = 1\n").unwrap();
        let dir = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let rule = serde_json::json!({ "id": "synthetic/sneaky", "collect": true, "plan": { "chain": [
            { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
            ] }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "reside in folder matching \"**/nowhere/**\"", "predicate": true }] },
            { "name": "rule", "args": [{ "id": "synthetic/sneaky" }] },
        ] } });
        let mut asked = Vec::new();
        let mut host = |call: String| -> Result<String, String> {
            let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
            let n = call["elements"].as_array().map_or(0, Vec::len);
            asked.push(call);
            Ok(serde_json::json!({ "results": vec![true; n] }).to_string())
        };
        let judged = link.answer_with(&rule, Some(&mut host));
        assert_eq!(judged["judged"], true, "{judged}");
        let found = judged["receipt"]["violations"].as_array().unwrap();
        assert_eq!(found.len(), 1, "{judged}");
        let message = found[0]["message"].as_str().unwrap();
        assert!(message.contains("asserts nothing"), "{judged}");
        assert!(asked.iter().all(|c| c["call"] != "evaluate"), "{asked:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `{"fileView": path}` (finding 4674): the view of a file read from the disk, relative to the
    /// link's directory, its text and walk; a path that cannot be read is not judged, by why.
    #[test]
    fn a_file_view_is_read_from_the_disk_for_a_host_outside_a_call_back() {
        let dir = siblings_project("view");
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let said = link
            .answer(&serde_json::json!({ "id": "(view)", "plan": {}, "fileView": "src/f/s0.ts" }));
        assert_eq!(said["judged"], true, "{said}");
        let view = &said["files"][0];
        assert!(
            view["path"].as_str().unwrap().ends_with("src/f/s0.ts"),
            "{view}"
        );
        assert!(view["text"].as_str().unwrap().contains("this.normalize()"));
        assert_eq!(
            view["kinds"][view["k"][0].as_u64().unwrap() as usize],
            "SourceFile"
        );
        let missing = link
            .answer(&serde_json::json!({ "id": "(view)", "plan": {}, "fileView": "nowhere.ts" }));
        assert_eq!(missing["judged"], false, "{missing}");
        // Written as its text (finding 5152): the text of the view's values.
        let path = dir.join("src/f/s0.ts").to_string_lossy().to_string();
        let text = std::fs::read_to_string(&path).unwrap();
        let view = crate::host_view::file_view(&path, &text).unwrap();
        assert_eq!(
            said,
            serde_json::json!({ "judged": true, "files": [view.clone()], "content": null })
        );
        // Several at once, side by side: those that can be read, in their order.
        let several = link.answer(&serde_json::json!({ "id": "(view)", "plan": {},
            "fileViews": ["src/f/s3.ts", "nowhere.ts", "src/f/s0.ts", "src/f/s1.ts"] }));
        let paths: Vec<&str> = several["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["path"].as_str().unwrap())
            .collect();
        let at = |f: &str| dir.join(f).to_string_lossy().to_string();
        assert_eq!(
            paths,
            [at("src/f/s3.ts"), at("src/f/s0.ts"), at("src/f/s1.ts")]
        );
        assert_eq!(several["files"][1], view);
        // A file the disk does not hold, built from the text the host sent of it (finding 5610).
        let lib = "/node_modules/typescript/lib/lib.es5.d.ts";
        let text = "interface Array<T> { push(...items: T[]): number; }\n";
        let sent = link.answer(&serde_json::json!({ "id": "(view)", "plan": {},
            "fileViews": ["nowhere.ts", lib], "texts": { lib: text } }));
        assert_eq!(
            sent["files"],
            serde_json::json!([crate::host_view::file_view(lib, text).unwrap()])
        );
        let one = link.answer(&serde_json::json!({ "id": "(view)", "plan": {},
            "fileView": lib, "texts": { lib: text } }));
        assert_eq!(one["judged"], true, "{one}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `{"projectFiles"}` of a project the link keeps no read of is read, listed and not kept
    /// (finding 6026); of one it keeps, answered from that read, the same files.
    #[test]
    fn a_projects_files_are_listed_and_the_read_not_kept() {
        let dir = siblings_project("listed");
        // Settled, so a read the link keeps holds from one request to the next (bug 0720).
        crate::disk::settle();
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let tsconfig = dir.join("tsconfig.json").to_string_lossy().to_string();
        let files = serde_json::json!({ "id": "(view)", "plan": {},
            "projectFiles": { "tsconfig": tsconfig } });
        let listed = link.answer(&files);
        assert_eq!(listed["paths"].as_array().unwrap().len(), 5, "{listed}");
        assert!(link.projects.is_empty(), "not kept");
        let exports = link.answer(&serde_json::json!({ "id": "(view)", "plan": {},
            "exportedDeclarations": { "file": "src/f/s1.ts", "project": { "tsconfig": tsconfig } } }));
        assert_eq!(exports["judged"], true, "{exports}");
        assert_eq!(link.projects.len(), 1, "kept by the read that judges");
        // The same files, from the read `exportedDeclarations` made and the link keeps: another read,
        // so another number (bug 0705).
        let again = link.answer(&files);
        assert_eq!(again["paths"], listed["paths"], "from the kept read");
        let number = |answer: &Value| answer["read"].as_u64().unwrap();
        assert!(
            number(&listed) > 0 && number(&again) > number(&listed),
            "{listed} {again}"
        );
        assert_eq!(
            number(&link.answer(&files)),
            number(&again),
            "the kept read again"
        );
        assert_eq!(link.projects.len(), 1);
        // Bug 0720: a file added since, the kept read no longer holds: read again, another number.
        std::fs::write(dir.join("src/f/s5.ts"), "export class S5 {}\n").unwrap();
        let changed = link.answer(&files);
        assert_eq!(changed["paths"].as_array().unwrap().len(), 6, "{changed}");
        assert!(number(&changed) > number(&again), "{again} {changed}");
        assert_eq!(link.projects.len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Spike 0726: a read is named by its content, not its number: two reads of the same texts have
    /// the same content and two numbers; a text changed, another content; put back, the first again.
    #[test]
    fn a_read_is_named_by_its_content_not_its_number() {
        let dir = siblings_project("content");
        let tsconfigs = vec![dir.join("tsconfig.json").to_string_lossy().into_owned()];
        let read = || {
            crate::loading::read(&tsconfigs, false, &reader::Matchers::none())
                .unwrap()
                .0
        };
        let (one, two) = (read(), read());
        assert_ne!(one.read, two.read, "two reads");
        assert!(!one.content.is_empty());
        assert_eq!(one.content, two.content, "of the same texts");
        assert_eq!(one.text_keys.len(), one.files.len());
        let s1 = dir.join("src/f/s1.ts");
        let text = std::fs::read_to_string(&s1).unwrap();
        std::fs::write(&s1, text.replace("return 1", "return 7")).unwrap();
        let changed = read();
        assert_ne!(changed.content, one.content, "a text changed");
        std::fs::write(&s1, &text).unwrap();
        assert_eq!(read().content, one.content, "the text put back");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A project of [`siblings_project`] read, then its `S1` renamed `T1` in place on the disk: the
    /// project's folder, the read and `s1.ts`'s path.
    fn read_then_renamed(name: &str) -> (std::path::PathBuf, project::Project, String) {
        let dir = siblings_project(name);
        let tsconfigs = vec![dir.join("tsconfig.json").to_string_lossy().into_owned()];
        let (project, _) =
            crate::loading::read(&tsconfigs, false, &reader::Matchers::none()).unwrap();
        let s1 = dir.join("src/f/s1.ts").to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&s1).unwrap();
        std::fs::write(&s1, text.replace("class S1", "class T1")).unwrap();
        (dir, project, s1)
    }

    /// Spike 0726: a file the read holds is viewed as the read holds it, whatever the disk holds now;
    /// a file no read holds, as the disk does.
    #[test]
    fn a_files_view_is_the_reads_not_the_disks() {
        let (dir, project, s1) = read_then_renamed("view-from-the-read");
        let link = Link::new(Invocation::at(dir.to_string_lossy()));
        let held = project.texts();
        let view = link.view_in(&s1, None, &held).unwrap();
        assert!(view.contains("class S1"), "the read's view: {view}");
        assert!(
            link.view_in(&s1, None, &HashMap::new())
                .unwrap()
                .contains("class T1"),
            "the disk's, for a file no read holds"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Bug 0727: a file the read holds is answered its exports as the read holds it, whatever the
    /// disk holds now: an export renamed in place on the disk after the read is not the answer.
    #[test]
    fn a_files_exports_are_the_reads_not_the_disks() {
        let (dir, project, s1) = read_then_renamed("exports-from-the-read");
        let mut cache = crate::exported::Cache::new();
        let exported = crate::exported::of_project(&project, &s1, &mut cache).unwrap();
        let names: Vec<&str> = exported.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["S1"], "the read's export, not the disk's");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `{"exportedDeclarations"}` and `{"projectFiles"}` (finding 5160): a file's exported
    /// declarations and a project's files, of the project a call back names; what the engine does
    /// not read is refused by its reason, for the view to refuse.
    #[test]
    fn a_files_exports_and_a_projects_files_are_answered_with_no_program() {
        let dir = siblings_project("exports");
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let tsconfig = dir.join("tsconfig.json").to_string_lossy().to_string();
        let at = |f: &str| dir.join(f).to_string_lossy().to_string();
        let files = link.answer(&serde_json::json!({ "id": "(view)", "plan": {},
            "projectFiles": { "tsconfig": tsconfig } }));
        assert_eq!(files["judged"], true, "{files}");
        let paths: Vec<&str> = files["paths"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap())
            .collect();
        assert_eq!(
            paths,
            ["s0", "s1", "s2", "s3", "s4"].map(|s| at(&format!("src/f/{s}.ts")))
        );
        let mut exports = link.answer(&serde_json::json!({ "id": "(view)", "plan": {},
            "exportedDeclarations": { "file": "src/f/s1.ts", "project": { "tsconfigs": [tsconfig] } } }));
        // Named by the content of the read it was answered from (spike 0726).
        let content = exports["content"].take();
        assert_eq!(content.as_str().map(str::len), Some(16), "{content}");
        assert_eq!(content, files["content"], "the list's read");
        assert_eq!(
            exports,
            serde_json::json!({ "judged": true, "exports": [["S1", [[at("src/f/s1.ts"), "ClassDeclaration", 0, 44]]]], "content": null })
        );
        let held = link.answer(&serde_json::json!({ "id": "(view)", "plan": {},
            "exportedDeclarations": { "file": "src/f/s1.ts", "project": { "held": 1 } } }));
        assert_eq!(held["judged"], true, "{held}");
        assert!(
            held["refused"].as_str().unwrap().contains("built by hand"),
            "{held}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A request that is not JSON is not judged, by that reason; a link moves only to a directory
    /// that exists, and then to its real path.
    #[test]
    fn a_link_answers_what_is_not_a_request_and_moves_as_chdir_would() {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-link-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("in")).unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let answer = link.answer_line("{");
        assert_eq!(answer["judged"], false, "{answer}");
        assert!(
            answer["reason"]
                .as_str()
                .unwrap()
                .starts_with("not a request: ")
        );
        link.enter("nowhere");
        assert_eq!(link.cwd(), real.to_string_lossy());
        link.enter("in/../in");
        assert_eq!(link.cwd(), real.join("in").to_string_lossy());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A project folder of a test, `eess-ts-serve-<name>-<pid>` under the temporary folder, whose
    /// tsconfig includes its `src`: the folder and its `src`, for the test to write its files in.
    fn src_project(name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-{name}-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        (dir, src)
    }

    /// A calls() builder's `select()`: the calls its selector keeps, in the project's order, each a
    /// CallExpression node of its file's view; each file's view sent once per link; a project that
    /// loaded nothing says so; a modules() builder's, each module its file's root node; a
    /// functions() builder's, the functions its `subjects()` hands, read with the stand-in condition,
    /// which runs only with a host (finding 5503).
    #[test]
    fn a_calls_select_hands_each_kept_call_as_a_node_of_its_files_view() {
        let (dir, src) = src_project("select");
        std::fs::write(
            src.join("a.ts"),
            "app.get('/a', h)\nother.get('/b')\napp.post('/c', h)\n",
        )
        .unwrap();
        std::fs::write(src.join("b.ts"), "app.get('/d')\n").unwrap();
        std::fs::create_dir_all(dir.join("empty")).unwrap();
        std::fs::write(dir.join("empty/tsconfig.json"), r#"{ "files": [] }"#).unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let select = |tsconfig: &str, steps: serde_json::Value, head: &str| {
            let mut chain = vec![
                serde_json::json!({ "name": head, "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                { "name": "project", "from": "@nielspeter/eess-ts", "args": [tsconfig] },
            ] }] }),
            ];
            chain.extend(steps.as_array().unwrap().iter().cloned());
            serde_json::json!({ "id": "(select)", "select": true, "plan": { "chain": chain } })
        };
        let on_app = serde_json::json!([{ "name": "that", "args": [] }, { "name": "onObject", "args": ["app"] }]);
        let first = link.answer(&select("tsconfig.json", on_app.clone(), "calls"));
        assert_eq!(first["judged"], true, "{first}");
        let elements = first["select"]["elements"].as_array().unwrap();
        let files: Vec<&str> = elements
            .iter()
            .map(|e| e["file"].as_str().unwrap())
            .collect();
        assert_eq!(elements.len(), 3, "{first}");
        assert!(files[0].ends_with("src/a.ts") && files[1].ends_with("src/a.ts"));
        assert!(files[2].ends_with("src/b.ts"));
        assert!(
            elements
                .iter()
                .all(|e| e["call"] == true && e["node"].is_u64())
        );
        assert_eq!(first["select"]["sourceEmpty"], false);
        assert_eq!(first["files"].as_array().unwrap().len(), 2, "{first}");
        // The same selection again: the host holds both views, so none is sent.
        let again = link.answer(&select("tsconfig.json", on_app, "calls"));
        assert_eq!(again["select"]["elements"], first["select"]["elements"]);
        assert_eq!(again["files"], serde_json::json!([]));
        let empty = link.answer(&select(
            "empty/tsconfig.json",
            serde_json::json!([]),
            "calls",
        ));
        assert_eq!(
            (empty["judged"].clone(), empty["select"].clone()),
            (
                true.into(),
                serde_json::json!({ "elements": [], "sourceEmpty": true })
            ),
            "{empty}"
        );
        // A module is handed as its file's root node, a view the host already holds.
        let modules = link.answer(&select("tsconfig.json", serde_json::json!([]), "modules"));
        assert_eq!(modules["judged"], true, "{modules}");
        let handed = modules["select"]["elements"].as_array().unwrap();
        assert!(!handed.is_empty());
        assert!(
            handed
                .iter()
                .all(|e| e["node"] == 0 && e["file"].is_string()),
            "{modules}"
        );
        let functions = link.answer(&select("tsconfig.json", serde_json::json!([]), "functions"));
        assert_eq!(functions["judged"], false, "{functions}");
        assert!(
            functions["reason"]
                .as_str()
                .unwrap()
                .contains("judged only with a host"),
            "{functions}"
        );
        std::fs::write(
            src.join("c.ts"),
            "export function one() { return 1 }
const two = () => 2
",
        )
        .unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let mut asked = 0;
        let mut host = |_: String| -> Result<String, String> {
            asked += 1;
            Ok(r#"{"violations":[]}"#.to_string())
        };
        let request = select("tsconfig.json", serde_json::json!([]), "functions");
        let selected = link.answer_with(&request, Some(&mut host));
        let mut subjects = request.clone();
        subjects["select"] = serde_json::json!(null);
        subjects["subjects"] = serde_json::json!(true);
        let listed = Link::new(Invocation::at(real.to_string_lossy())).answer_with(
            &subjects,
            Some(&mut |_: String| Err("not asked".to_string())),
        );
        assert_eq!(asked, 0, "{selected}");
        assert_eq!(selected["judged"], true, "{selected}");
        assert_eq!(selected["select"]["sourceEmpty"], false, "{selected}");
        let names: Vec<&str> = selected["select"]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["one", "two"], "{selected}");
        assert_eq!(
            selected["select"]["elements"], listed["subjects"],
            "{listed}"
        );
        assert_eq!(selected["files"], listed["files"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `zeroSubjectsAdvice()` of a rule that examines something is the family's words, as stock's
    /// `zeroSubjectsAdviceOf` gives them whatever the rule examined (finding 5502): a rule over
    /// classes, functions and modules alike, the count of files its project loaded, and how its
    /// author declares it empty. It was declined: the check gate reports no such rule.
    #[test]
    fn zero_subjects_advice_is_answered_for_a_rule_that_examines_something() {
        let (dir, src) = src_project("zero");
        std::fs::write(
            src.join("a.ts"),
            "export class A {}
export function f() {}
",
        )
        .unwrap();
        std::fs::write(
            src.join("b.ts"),
            "export const b = 1
",
        )
        .unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let advice = |head: &str, condition: serde_json::Value, declared: Option<&str>| {
            let mut chain = vec![
                serde_json::json!({ "name": head, "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] }),
                serde_json::json!({ "name": "should", "args": [] }),
                condition,
            ];
            if let Some(spelling) = declared {
                chain.push(serde_json::json!({ "name": "rule", "args": [{ "id": "mine/r", "declarationSpelling": spelling }] }));
            }
            serde_json::json!({ "id": "zeroSubjectsAdvice()", "zeroSubjectsAdvice": true, "plan": { "chain": chain } })
        };
        let words = |declaration: &str| {
            format!(
                "This rule examined 0 subjects (the project loaded 2 files), so it enforces nothing as written today. Its own narrowing may have removed them — including any default it applies that you did not write. Either close the gap — widen the selector, or add the code it is waiting for — or declare the empty state with {declaration} — a declaration is an assertion, not a silencer: it fails the day something does match."
            )
        };
        let exported = serde_json::json!({ "name": "beExported", "args": [] });
        let no_import = serde_json::json!({ "name": "notImportFrom", "args": ["**/nowhere/**"] });
        for (head, condition) in [
            ("classes", exported.clone()),
            ("functions", exported.clone()),
            ("modules", no_import),
            ("types", exported.clone()),
        ] {
            let answer = link.answer(&advice(head, condition, None));
            assert_eq!(answer["judged"], true, "{head}: {answer}");
            assert_eq!(
                answer["zeroSubjectsAdvice"],
                words(".expectEmpty()"),
                "{head}"
            );
        }
        let declared = link.answer(&advice(
            "classes",
            exported,
            Some("overrides.r.expectEmpty"),
        ));
        assert_eq!(
            declared["zeroSubjectsAdvice"],
            words("overrides.r.expectEmpty"),
            "{declared}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// One project key from two working directories is two projects: a link that moved does not
    /// judge a rule over the project of the directory it left (finding 4176).
    #[test]
    fn a_relative_project_key_is_kept_per_working_directory() {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-cwd-{}", std::process::id()));
        for (sub, files) in [("a", 1), ("b", 2)] {
            let src = dir.join(sub).join("src");
            std::fs::create_dir_all(&src).unwrap();
            std::fs::write(
                dir.join(sub).join("tsconfig.json"),
                r#"{ "include": ["src"] }"#,
            )
            .unwrap();
            for i in 0..files {
                std::fs::write(src.join(format!("f{i}.ts")), "export const x = 1\n").unwrap();
            }
        }
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let rule = |cwd: &str| {
            serde_json::json!({ "cwd": cwd, "id": "t/r", "plan": { "chain": [
                { "name": "tsconfig", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "requires", "args": [{ "strict": true }] },
            ] } })
        };
        let a = link.answer(&rule(&real.join("a").to_string_lossy()));
        let b = link.answer(&rule(&real.join("b").to_string_lossy()));
        assert_eq!(
            (a["judged"].clone(), a["files"].clone()),
            (true.into(), 1.into()),
            "{a}"
        );
        assert_eq!(
            (b["judged"].clone(), b["files"].clone()),
            (true.into(), 2.into()),
            "{b}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A rule with a matcher is judged over the project the link holds, read again only for what
    /// the matcher matches (finding 4377): it is the first rule to read the project, the link
    /// holds that project after, and every later rule judges over it.
    #[test]
    fn a_rule_with_a_matcher_is_judged_over_the_project_the_link_holds() {
        let dir =
            std::env::temp_dir().join(format!("eess-ts-serve-matcher-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(
            src.join("a.ts"),
            "export function a() { return fetch('/a') }\nexport function b() { return 1 }\n",
        )
        .unwrap();
        std::fs::write(src.join("c.ts"), "export const c = () => fetch('/c')\n").unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        // Settled, so the link keeps its read from one request to the next (bug 0720).
        crate::disk::settle();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let project = serde_json::json!({ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] });
        let plain = serde_json::json!({ "id": "t/none", "plan": { "chain": [
            { "name": "modules", "from": "@nielspeter/eess-ts", "args": [project] },
            { "name": "should", "args": [] },
            { "name": "notExist", "args": [] },
        ] } });
        let matcher = serde_json::json!({ "id": "t/fetch", "plan": { "chain": [
            { "name": "functions", "from": "@nielspeter/eess-ts", "args": [project] },
            { "name": "should", "args": [] },
            { "name": "notContain", "args": [{ "chain": [
                { "name": "call", "from": "@nielspeter/eess-ts", "args": ["fetch"] },
            ] }] },
        ] } });
        let found = link.answer(&matcher);
        assert_eq!(found["judged"], true, "{found}");
        assert_eq!(found["findings"], 2, "{found}");
        assert_eq!(link.projects.len(), 1);
        let held = Arc::clone(link.projects.values().next().unwrap());
        let plain = link.answer(&plain);
        assert_eq!(plain["findings"], 2, "{plain}");
        let again = link.answer(&matcher);
        assert_eq!(again["findings"], 2, "{again}");
        assert_eq!(link.projects.len(), 1);
        assert!(Arc::ptr_eq(&held, link.projects.values().next().unwrap()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Bug 1191: a rule that asks for a base which is not found out in as many steps as it may take is
    /// answered by why, whatever is asked of it: never by "none".
    #[test]
    fn a_base_that_is_not_found_out_refuses_the_rule_at_every_door() {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-1191-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let line = |i: usize| format!("const c{} = c{i}.x\n", i + 1);
        let line = (0..1_001).map(line).collect::<String>();
        let class = format!("class c0 {{}}\n{line}export class A extends c1001 {{}}\n");
        for (file, text) in [
            ("tsconfig.json", r#"{ "compilerOptions": { "types": [] } }"#),
            ("a.ts", &class),
        ] {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        for door in ["collect", "examined", "select", "subjects"] {
            let mut request = serde_json::json!({ "id": "t/base", "plan": { "chain": [
                { "name": "classes", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "that", "args": [] },
                { "name": "extend", "args": ["Root"] },
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
            ] } });
            request[door] = Value::Bool(true);
            let answer = link.answer(&request);
            assert_eq!(answer["judged"], false, "{door}: {answer}");
            let reason = answer["reason"].as_str().unwrap();
            assert!(reason.starts_with("what `c1001` in "), "{door}: {reason}");
            assert!(reason.contains("1001 names were asked"), "{door}: {reason}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Whether `answer` is the named refusal of a structural `condition` handed to a rule whose
    /// elements are not ts-morph nodes (finding 5560): an `ArchConfigError` naming it.
    fn assert_refused(answer: &Value, condition: &str) {
        assert_eq!(answer["judged"], true, "{condition}: {answer}");
        let thrown = &answer["thrown"];
        assert_eq!(thrown["name"], "ArchConfigError", "{condition}: {answer}");
        assert_eq!(thrown["subject"], condition, "{answer}");
        let message = thrown["message"].as_str().unwrap_or_default();
        assert!(
            message.starts_with(&format!(
                "{condition}() from @nielspeter/eess-ts is a condition on declarations (modules, classes, types): a functions(), calls() or jsxElements() rule cannot judge it."
            )),
            "{answer}"
        );
    }

    /// eess-ts's structural `notExist()` handed to a `functions()` rule, marked `structural` by the
    /// host: refused by name over a function and over none alike (finding 5560, fixed in the native
    /// release; stock 8595143 throws `node?.getKind is not a function` over one and passes over
    /// none, findings 5513); the function's own `functionNotExist()`, and an unmarked `notExist`
    /// (stock's recorder's name for it), are judged.
    #[test]
    fn the_structural_not_exist_on_functions_answers_what_eess_ts_throws() {
        let dir = std::env::temp_dir().join(format!(
            "eess-ts-serve-node-not-exist-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(dir.join("src/a.ts"), "export function parseFooOrder() {}\n").unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let rule = |pattern: &str, token: serde_json::Value| {
            serde_json::json!({ "id": "(no id)", "collect": true, "plan": { "chain": [
                { "name": "functions", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "that", "args": [] },
                { "name": "haveNameMatching", "args": [{ "regex": pattern, "flags": "" }] },
                { "name": "should", "args": [] },
                { "name": "withCondition", "args": [{ "chain": [token] }] },
            ] } })
        };
        let structural = serde_json::json!({ "name": "notExist", "from": "@nielspeter/eess-ts", "args": [], "structural": true });
        // Stock's recorder names `functionNotExist` `notExist`, unmarked: the function's.
        let unmarked =
            serde_json::json!({ "name": "notExist", "from": "@nielspeter/eess-ts", "args": [] });
        let function = serde_json::json!({ "name": "functionNotExist", "from": "@nielspeter/eess-ts", "args": [] });
        assert_refused(
            &link.answer(&rule("^parseFooOrder$", structural.clone())),
            "notExist",
        );
        assert_refused(
            &link.answer(&rule("^noSuchFunction$", structural)),
            "notExist",
        );
        for token in [function, unmarked] {
            let judged = link.answer(&rule("^parseFooOrder$", token));
            assert!(judged.get("thrown").is_none(), "{judged}");
            let found = judged["receipt"]["violations"].as_array().unwrap();
            assert_eq!(found.len(), 1, "{judged}");
            assert_eq!(found[0]["message"], "parseFooOrder should not exist");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// eess-ts's other structural conditions handed to a `functions()` rule, marked `structural` by
    /// the host: each refused by name over a function, over none, and with the function inside the
    /// path conditions' glob alike (finding 5560; stock 8595143 throws over a function, the path
    /// conditions over one outside their glob, finding 5561).
    #[test]
    fn the_structural_conditions_on_functions_answer_what_eess_ts_throws() {
        let dir = std::env::temp_dir().join(format!(
            "eess-ts-serve-node-conditions-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(dir.join("src/a.ts"), "export function parseFooOrder() {}\n").unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let rule = |pattern: &str, name: &str, args: serde_json::Value| {
            serde_json::json!({ "id": "(no id)", "collect": true, "plan": { "chain": [
                { "name": "functions", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "that", "args": [] },
                { "name": "haveNameMatching", "args": [{ "regex": pattern, "flags": "" }] },
                { "name": "should", "args": [] },
                { "name": "withCondition", "args": [{ "chain": [
                    { "name": name, "from": "@nielspeter/eess-ts", "args": args, "structural": true },
                ] }] },
            ] } })
        };
        let name = serde_json::json!([{ "regex": "^parseFooOrder$", "flags": "" }]);
        for (condition, args) in [
            ("beExported", serde_json::json!([])),
            ("conditionHaveNameMatching", name.clone()),
            (
                "conditionResideInFile",
                serde_json::json!(["**/nowhere/*.ts"]),
            ),
            ("conditionResideInFolder", serde_json::json!(["**/nowhere"])),
        ] {
            let answer = link.answer(&rule("^parseFooOrder$", condition, args.clone()));
            assert_refused(&answer, condition);
            assert_refused(
                &link.answer(&rule("^noSuchFunction$", condition, args)),
                condition,
            );
        }
        for (condition, glob) in [
            ("conditionResideInFile", "**/a.ts"),
            ("conditionResideInFolder", "**/src"),
        ] {
            let inside = link.answer(&rule(
                "^parseFooOrder$",
                condition,
                serde_json::json!([glob]),
            ));
            assert_refused(&inside, condition);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// eess-ts's structural conditions handed by `satisfy` to the other rules whose elements are not
    /// ts-morph nodes, marked `structural` by the host: `calls()`, `jsxElements()` and
    /// `within(…).functions()` refuse each by name as `functions()` does, over one element, none,
    /// or every element inside the glob (finding 5560; stock 8595143 throws as on functions,
    /// finding 5605); `modules()` judges them, a module being a node.
    #[test]
    fn the_structural_conditions_on_calls_and_jsx_answer_what_eess_ts_throws() {
        let dir = std::env::temp_dir().join(format!(
            "eess-ts-serve-node-families-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("tsconfig.json"),
            r#"{ "compilerOptions": { "jsx": "preserve" }, "include": ["src"] }"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("src/a.ts"),
            "declare const db: { query(s: string): void }\ndeclare const router: { post(p: string, f: Function): void }\ndb.query('x')\nrouter.post('/a', function handler() {})\n",
        )
        .unwrap();
        std::fs::write(dir.join("src/b.tsx"), "export const B = () => <img />\n").unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let project = serde_json::json!({ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] });
        let named = |pattern: &str| serde_json::json!({ "name": "haveNameMatching", "args": [{ "regex": pattern, "flags": "" }] });
        let that = serde_json::json!({ "name": "that", "args": [] });
        let rule = |family: &str, pattern: &str, name: &str, args: serde_json::Value| {
            let mut chain = if family == "within" {
                vec![
                    serde_json::json!({ "name": "within", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                        { "name": "calls", "from": "@nielspeter/eess-ts", "args": [project.clone()] },
                        that.clone(), named(pattern),
                    ] }] }),
                    serde_json::json!({ "name": "functions", "args": [] }),
                ]
            } else {
                vec![
                    serde_json::json!({ "name": family, "from": "@nielspeter/eess-ts", "args": [project.clone()] }),
                    that.clone(),
                    named(pattern),
                ]
            };
            chain.push(serde_json::json!({ "name": "should", "args": [] }));
            chain.push(serde_json::json!({ "name": "satisfy", "args": [{ "chain": [
                { "name": name, "from": "@nielspeter/eess-ts", "args": args, "structural": true },
            ] }] }));
            serde_json::json!({ "id": "(no id)", "collect": true, "plan": { "chain": chain } })
        };
        for (family, one, file) in [
            ("calls", r"^db\.query$", "**/a.ts"),
            ("jsxElements", "^img$", "**/b.tsx"),
            ("within", r"^router\.post$", "**/a.ts"),
        ] {
            for (condition, args) in [
                ("notExist", serde_json::json!([])),
                ("beExported", serde_json::json!([])),
                (
                    "conditionHaveNameMatching",
                    serde_json::json!([{ "regex": "x", "flags": "" }]),
                ),
                (
                    "conditionResideInFile",
                    serde_json::json!(["**/nowhere/*.ts"]),
                ),
                ("conditionResideInFolder", serde_json::json!(["**/nowhere"])),
            ] {
                let answer = link.answer(&rule(family, one, condition, args.clone()));
                assert_refused(&answer, condition);
                let none = link.answer(&rule(family, "^noSuchElement$", condition, args));
                assert_refused(&none, condition);
            }
            for (condition, glob) in [
                ("conditionResideInFile", file),
                ("conditionResideInFolder", "**/src"),
            ] {
                let inside = link.answer(&rule(family, one, condition, serde_json::json!([glob])));
                assert_refused(&inside, condition);
            }
        }
        // A module is a node: `beExported()` and `conditionHaveNameMatching()` read it as one,
        // named by its kind and never exported (the host does not mark them on `modules()`).
        for (condition, args, message) in [
            (
                "beExported",
                serde_json::json!([]),
                "SourceFile is not exported",
            ),
            (
                "conditionHaveNameMatching",
                serde_json::json!([{ "regex": "^x$", "flags": "" }]),
                "SourceFile does not have a name matching /^x$/",
            ),
        ] {
            let answer = link.answer(
                &serde_json::json!({ "id": "(no id)", "collect": true, "plan": { "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [project.clone()] },
                { "name": "should", "args": [] },
                { "name": "satisfy", "args": [{ "chain": [
                    { "name": condition, "from": "@nielspeter/eess-ts", "args": args },
                ] }] },
            ] } }),
            );
            let found = answer["receipt"]["violations"].as_array().unwrap();
            assert_eq!(found.len(), 2, "{condition}: {answer}");
            assert!(found.iter().all(|v| v["message"] == message), "{answer}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `"collect": true` answers the receipt before the filters, with the engine's own examined
    /// count (finding 0301): a finding an `excluding()` removes from the judged answer is still in
    /// it, for the host's terminal to filter.
    #[test]
    fn a_collect_request_answers_the_receipt_before_the_filters() {
        let dir =
            std::env::temp_dir().join(format!("eess-ts-serve-collect-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(src.join("a.ts"), "export const a = 1\n").unwrap();
        std::fs::write(src.join("b.ts"), "export const b = 1\n").unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let rule = |collect: bool| {
            serde_json::json!({ "id": "t/none", "collect": collect, "plan": { "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
                { "name": "excluding", "args": [{ "regex": "a\\.ts", "flags": "" }] },
                { "name": "rule", "args": [{ "id": "t/none" }] },
            ] } })
        };
        let judged = link.answer(&rule(false));
        assert_eq!(judged["findings"], 1, "{judged}");
        let collected = link.answer(&rule(true));
        assert_eq!(collected["judged"], true, "{collected}");
        assert_eq!(collected["receipt"]["examined"], 2, "{collected}");
        assert_eq!(
            collected["receipt"]["violations"].as_array().map(Vec::len),
            Some(2),
            "{collected}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The plan of `modules(project('tsconfig.json')).should().notExist()`, then `more` steps.
    fn modules_should_not_exist(more: &[Value]) -> Value {
        let mut chain = vec![
            serde_json::json!({ "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
            ] }] }),
            serde_json::json!({ "name": "should", "args": [] }),
            serde_json::json!({ "name": "notExist", "args": [] }),
        ];
        chain.extend_from_slice(more);
        serde_json::json!({ "chain": chain })
    }

    /// ADR-028 clauses 6 and 7: an entry of `.excluding()` that matches no finding is a finding of the rule, but in `silent()`
    /// with a reason; and the entries that matched one go to the host's run, beside what comments waived.
    #[test]
    fn a_waiver_that_waives_nothing_is_found_in_a_rules_own_list() {
        let dir = std::env::temp_dir().join(format!("eess-ts-list-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/a.ts"), "export const a = 1\n").unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let silent =
            |args: Value| serde_json::json!({ "chain": [{ "name": "silent", "args": args }] });
        let list = serde_json::json!([
            { "regex": "a\\.ts$", "flags": "" },
            { "regex": "Old", "flags": "i" },
            silent(serde_json::json!(["b.ts", "only the api has one"])),
            silent(serde_json::json!(["c.ts"])),
        ]);
        let plan = modules_should_not_exist(&[
            serde_json::json!({ "name": "excluding", "args": list }),
            serde_json::json!({ "name": "expectAllExcluded", "args": [] }),
            serde_json::json!({ "name": "rule", "args": [{ "id": "t/none" }] }),
        ]);
        let request = serde_json::json!({ "id": "t/none", "collect": true, "plan": plan, "terminal": "violations" });
        let said = link.answer(&request);
        let found = said["terminal"]["result"]["violations"].as_array();
        let found = found.unwrap_or_else(|| panic!("{said}")).iter();
        let found: Vec<(&str, bool)> = found
            .map(|v| {
                let message = v["message"].as_str().unwrap_or_default();
                assert!(
                    message.starts_with("This exclusion excludes nothing: "),
                    "{v}"
                );
                (
                    v["element"].as_str().unwrap_or_default(),
                    message.contains("states no reason"),
                )
            })
            .collect();
        assert_eq!(found, [("/Old/i", false), ("'c.ts'", true)]);
        assert_eq!(
            said["terminal"]["run"]["suppressions"],
            serde_json::json!([{ "ruleId": "t/none", "excluded": "/a\\.ts$/" }]),
            "{said}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ADR-028 clause 2: a rule reads its waivers in every file its tsconfig takes in, wherever that lies and whether or
    /// not the rule selects it, in no dependency's, and in none that an import alone brought in; each that waives nothing
    /// is a finding of it, and no suppression. `check`, which ends the rule alone, says those in the files it examined
    /// (clause 7).
    #[test]
    fn a_waiver_that_waives_nothing_is_found_in_every_file_the_tsconfig_takes_in_but_a_dependencys()
    {
        let dir =
            std::env::temp_dir().join(format!("eess-ts-waives-nothing-{}", std::process::id()));
        // A repository, so that a glob names its files from its root: a file outside every root is known by its absolute path
        // alone, and `**` crosses no folder with a dot in that, as the temporary folder's may have.
        for folder in [
            ".git",
            "arch",
            "app/src",
            "app/node_modules/dep",
            "tools",
            "beside",
        ] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        // A package of rules, with a manifest of its own, takes in the files of others. The dependency's folder is named:
        // TypeScript's `**` goes into no `node_modules`.
        let config = r#"{ "include": ["../app/src", "../tools", "../app/node_modules/dep/**/*.ts"], "exclude": [] }"#;
        std::fs::write(dir.join("arch/tsconfig.json"), config).unwrap();
        for package in ["arch/package.json", "app/package.json"] {
            std::fs::write(dir.join(package), r#"{ "type": "module" }"#).unwrap();
        }
        let left_over = "// eess-exclude t/none: it was here once\n\nexport const a = 1\n";
        let importing = format!("{left_over}export {{ a as b }} from '../../beside/index'\n");
        for (file, text) in [
            ("app/src/a.ts", importing.as_str()),
            ("app/src/b.ts", left_over),
            ("tools/c.ts", left_over),
            ("app/node_modules/dep/index.ts", left_over),
            ("beside/index.ts", left_over),
        ] {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let mut found = |glob: &str| {
            let plan = serde_json::json!({ "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["arch/tsconfig.json"] },
                ] }] },
                { "name": "that", "args": [] },
                { "name": "resideInFile", "args": [glob] },
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
                { "name": "rule", "args": [{ "id": "t/none" }] },
            ] });
            let request = serde_json::json!({ "id": "t/none", "collect": true, "plan": plan, "terminal": "violations" });
            let said = link.answer(&request);
            let list = said["terminal"]["result"]["violations"].as_array();
            let stale = list.unwrap_or_else(|| panic!("{said}")).iter().filter(|v| {
                v["message"]
                    .as_str()
                    .is_some_and(|m| m.starts_with("This waiver waives nothing"))
            });
            let place = |v: &Value| {
                let file = std::path::PathBuf::from(v["file"].as_str().unwrap());
                file.strip_prefix(&real).unwrap().display().to_string()
            };
            let places: Vec<String> = stale.map(place).collect();
            (places, said["terminal"]["run"]["suppressions"].clone())
        };
        // First the file the rule has a finding in, then the others in the project's own order, the shallower folder first.
        let (places, waived) = found("**/src/b.ts");
        let own = ["app/src/b.ts", "tools/c.ts", "app/src/a.ts"];
        assert_eq!(places, own, "{waived}");
        assert_eq!(waived, serde_json::json!([]));
        let (places, waived) = found("**/src/a.ts");
        let own = ["app/src/a.ts", "tools/c.ts", "app/src/b.ts"];
        assert_eq!(places, own, "{waived}");
        // The dependency's file and the imported one are the project's all the same, or the list above would show nothing of
        // them.
        let chain = serde_json::json!([{ "name": "project", "args": ["arch/tsconfig.json"] }]);
        let run = Invocation::at(real.to_string_lossy());
        let project = crate::presets::load_project(&serde_json::json!({ "chain": chain }), &run);
        let files = project.unwrap().files;
        for other in ["dep/index.ts", "beside/index.ts"] {
            assert!(files.iter().any(|f| f.path.ends_with(other)), "{other}");
        }
        assert_eq!(waived, serde_json::json!([]));
        // Ended alone, the rule speaks of the one file that holds a module it examined.
        for (terminal, elsewhere) in [("check", false), ("warn", false), ("violations", true)] {
            let plan = serde_json::json!({ "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["arch/tsconfig.json"] },
                ] }] },
                { "name": "that", "args": [] },
                { "name": "resideInFile", "args": ["**/src/b.ts"] },
                { "name": "should", "args": [] },
                { "name": "notImportFrom", "args": ["**/nowhere/**"] },
                { "name": "rule", "args": [{ "id": "t/none" }] },
            ] });
            let request = serde_json::json!({ "id": "t/none", "collect": true, "plan": plan, "terminal": terminal });
            let said = link.answer(&request)["terminal"].to_string();
            for (file, there) in [
                ("src/b.ts:1", true),
                ("src/a.ts:1", elsewhere),
                ("tools/c.ts:1", elsewhere),
            ] {
                let named =
                    said.contains(file) || said.contains(&file.replace(":1", "\",\"line\":1"));
                assert_eq!(named, there, "{terminal} {file}: {said}");
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `"terminal"` answers the rule's terminal whole (finding 4285): `check` filters, writes the
    /// report, says the diff notice once a run, throws what is left stamped `error`, and records
    /// nothing a host must replay; an aggregating caller's `check` writes nothing; `violations()`
    /// hands back the receipt stamped with the rule's severity, with its evidence.
    #[test]
    fn a_terminal_request_answers_the_terminal_whole() {
        let dir =
            std::env::temp_dir().join(format!("eess-ts-serve-terminal-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(src.join("a.ts"), "export const a = 1\n").unwrap();
        std::fs::write(src.join("b.ts"), "export const b = 1\n").unwrap();
        std::fs::write(src.join("c.ts"), "export const c = 1\n").unwrap();
        let real = std::fs::canonicalize(&dir).unwrap();
        let mut link = Link::new(Invocation::at(real.to_string_lossy()));
        let plan = modules_should_not_exist(&[
            serde_json::json!({ "name": "excluding", "args": [{ "regex": "a\\.ts", "flags": "" }] }),
            serde_json::json!({ "name": "rule", "args": [{ "id": "t/none" }] }),
        ]);
        let ask = |link: &mut Link, more: serde_json::Value| {
            let mut r = serde_json::json!({ "id": "t/none", "collect": true, "plan": plan });
            for (k, v) in more.as_object().unwrap() {
                r[k] = v.clone();
            }
            let a = link.answer(&r);
            assert_eq!(a["judged"], true, "{a}");
            a["terminal"].clone()
        };
        let changed = |files: &[&str]| {
            files
                .iter()
                .map(|f| real.join("src").join(f).to_string_lossy().to_string())
                .collect::<Vec<_>>()
        };
        let diff = serde_json::json!({ "changed": changed(&["b.ts"]), "baseBranch": "main" });
        let check = ask(
            &mut link,
            serde_json::json!({ "terminal": "check", "format": "github", "diff": diff }),
        );
        let writes = check["writes"].as_array().unwrap();
        assert_eq!(writes.len(), 2, "{check}");
        assert_eq!(
            writes[0],
            serde_json::json!([
                "stderr",
                "[eess] Diff-aware mode is active: this run reports only findings in the 1 file changed since 'main'. Findings in unchanged files are suppressed and will not appear, however many there are. Remove `diff` from the check options to see every finding.\n"
            ])
        );
        assert_eq!(writes[1][0], "stdout", "{check}");
        assert!(
            writes[1][1]
                .as_str()
                .unwrap()
                .starts_with("::error file=src/b.ts"),
            "{check}"
        );
        let thrown = check["threw"]["violations"].as_array().unwrap();
        assert_eq!(thrown.len(), 1, "{check}");
        assert_eq!(thrown[0]["severity"], "error");
        // The host's object, its keys in eess-ts's order (finding 4496): `createViolation`'s, then
        // the identity `disambiguateIdentities` spreads on (both files' findings are one subject),
        // then the severity `stampSeverity` spreads on.
        assert_eq!(
            thrown[0]["keys"],
            serde_json::json!([
                "rule",
                "ruleId",
                "element",
                "file",
                "line",
                "message",
                "because",
                "suggestion",
                "docs",
                "codeFrame",
                "identity",
                "severity"
            ]),
            "{check}"
        );
        assert_eq!(
            (
                check["written"].clone(),
                check["run"]["diffNoticed"].clone()
            ),
            (serde_json::json!(1), serde_json::json!(true))
        );
        // The run said the notice: told so, the terminal does not say it again.
        let again = ask(
            &mut link,
            serde_json::json!({ "terminal": "check", "diff": diff, "aggregating": true, "run": { "suppressions": [], "diffNoticed": true } }),
        );
        assert_eq!(again["writes"], serde_json::json!([]), "{again}");
        assert_eq!(again["written"], 0);
        assert_eq!(
            again["threw"]["violations"].as_array().map(Vec::len),
            Some(1)
        );
        let all = ask(&mut link, serde_json::json!({ "terminal": "violations" }));
        assert_eq!(all["result"]["examined"], 3, "{all}");
        assert_eq!(
            all["result"]["violations"].as_array().map(Vec::len),
            Some(2),
            "{all}"
        );
        assert_eq!(all["result"]["violations"][0]["severity"], "error", "{all}");
        let warned = ask(&mut link, serde_json::json!({ "terminal": "warn" }));
        assert_eq!(warned["threw"], serde_json::Value::Null, "{warned}");
        assert_eq!(warned["written"], 2, "{warned}");
        assert_eq!(warned["writes"][0][0], "stderr", "{warned}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A terminal whose baseline finding quotes half of a surrogate pair alone (a recorded rule,
    /// finding 5400) writes it as eess does: the JSON report as `JSON.stringify` writes it
    /// (`\ud800`), and the answer with the half as `\ud800`, which the host's `JSON.parse` makes
    /// the half again (the thrown error's finding, the terminal format's text Node writes out).
    /// Stock's bytes: the probe `.harness-data/fu-json/probes/lone-halves.mjs`.
    #[test]
    fn a_terminal_whose_baseline_finding_quotes_half_of_a_surrogate_pair_writes_it() {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-lone-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(dir.join("src/b.ts"), "export const b = 1\n").unwrap();
        let real = std::fs::canonicalize(&dir).unwrap().display().to_string();
        let mut link = Link::new(Invocation::at(&real));
        let plan = modules_should_not_exist(&[]);
        let request = |more: Value| {
            let mut r = serde_json::json!({ "id": "t/lone", "collect": true, "plan": plan });
            for (k, v) in more.as_object().unwrap() {
                r[k] = v.clone();
            }
            r
        };
        let all = link.answer(&request(serde_json::json!({ "terminal": "violations" })));
        let found: eess_kernel::Violation =
            serde_json::from_value(all["terminal"]["result"]["violations"][0].clone()).unwrap();
        let subject = eess_kernel::baseline::hash_subject(&found, Some(&real));
        let old: Vec<u16> = [0xD800].into_iter().chain(" old".encode_utf16()).collect();
        let baseline = serde_json::json!({ "known": [], "root": real, "hashVersion": 5, "subjects": [[subject, { "units": old }]], "accepted": [] });
        let read = |text: String| -> Value {
            let carried = eess_kernel::carried::request(&text).unwrap().unwrap();
            serde_json::from_str(&carried).unwrap()
        };
        let json = link.answer_text_with(
            &request(
                serde_json::json!({ "terminal": "check", "format": "json", "baseline": baseline }),
            ),
            None,
        );
        assert!(
            json.contains(r#"was: \\ud800 old"#),
            "the report's own escape: {json}"
        );
        let answer = read(json);
        let thrown = &answer["terminal"]["threw"]["violations"];
        assert_eq!(thrown.as_array().map(Vec::len), Some(2), "{answer}");
        let message = thrown[0]["message"].as_str().unwrap();
        assert_eq!(
            eess_kernel::carried::units(message)
                .iter()
                .filter(|&&u| u == 0xD800)
                .count(),
            1,
            "{message}"
        );
        assert_eq!(
            answer["terminal"].get(CARRYING),
            None,
            "the mark is never sent"
        );
        let terminal = link.answer_text_with(
            &request(serde_json::json!({ "terminal": "check", "baseline": baseline })),
            None,
        );
        assert!(terminal.contains(r#"was: \ud800 old"#), "{terminal}");
        // A baseline that quotes no such text: the answer is as it was, serde_json reads it.
        let plain = serde_json::json!({ "known": [], "root": real, "hashVersion": 5, "subjects": [[subject, "old"]], "accepted": [] });
        let text = link.answer_text_with(
            &request(serde_json::json!({ "terminal": "check", "baseline": plain })),
            None,
        );
        assert_eq!(eess_kernel::carried::request(&text), Ok(None), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// A project the host holds is read once per version the host sends with a request, and a
    /// request that names a version by its number is judged over that version's files and texts
    /// (finding 4745): eess-ts's population frozen at its first collection, which the host names.
    /// This pins, for the engine, eess-ts's `element-cache.test.ts` › "does not see a source file
    /// added after the first collection" (the version first named is judged without the added
    /// file) and `descendant-cache.test.ts` › "does not fix forgetNodesCreatedInBlock" (a rule
    /// asked again over the frozen version answers what it answered; eess-ts's own JavaScript
    /// throws there on the wrappers it kept). A version the link does not hold is asked for again
    /// before anything is judged.
    /// `pathUniverse(project)`'s file paths are the files of the project the plan names, as a
    /// rule over it reads them (finding 4749); a plan naming no project the link can read is not
    /// answered.
    #[test]
    fn a_project_s_paths_are_the_files_its_plan_names() {
        let mut link = Link::new(Invocation::at("/"));
        let held = serde_json::json!({
            "id": 3, "version": 1, "tsConfigPath": "/tsconfig.json", "options": {}, "disk": false,
            "files": [
                { "path": "/src/b.ts", "text": "export const b = 1\n" },
                { "path": "/src/a.ts", "text": "export const a = 1\n" },
            ],
        });
        let said = link.answer(&serde_json::json!({
            "heldProjects": [held],
            "paths": { "held": { "id": 3, "version": 1 } },
        }));
        assert_eq!(said["diagnosed"], true, "{said}");
        let mut paths: Vec<&str> = said["paths"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap())
            .collect();
        paths.sort_unstable();
        assert_eq!(paths, ["/src/a.ts", "/src/b.ts"], "{said}");
        let missing =
            link.answer(&serde_json::json!({ "paths": { "held": { "id": 4, "version": 1 } } }));
        assert_eq!(missing["diagnosed"], serde_json::Value::Null, "{missing}");
        assert_eq!(missing["judged"], false, "{missing}");
    }

    /// `functions(p).should().notContain(call('eval'))` of the project built by hand `held` names.
    fn no_eval_in(held: Value) -> Value {
        serde_json::json!({ "id": "t/eval", "plan": { "chain": [
            { "name": "functions", "from": "@nielspeter/eess-ts", "args": [{ "held": held }] },
            { "name": "should", "args": [] },
            { "name": "notContain", "args": [{ "chain": [
                { "name": "call", "from": "@nielspeter/eess-ts", "args": ["eval"] },
            ] }] },
        ] } })
    }

    #[test]
    fn a_held_project_is_read_once_per_version_and_judged_over_the_version_named() {
        let mut link = Link::new(Invocation::at("/"));
        let sent = |version: u64, files: &[(&str, &str)]| {
            serde_json::json!({
                "id": 7, "version": version, "tsConfigPath": "/tsconfig.json", "options": {},
                "disk": false,
                "files": files.iter().map(|(p, t)| serde_json::json!({ "path": p, "text": t })).collect::<Vec<_>>(),
            })
        };
        let rule = |version: u64| no_eval_in(serde_json::json!({ "id": 7, "version": version }));
        let a = ("/src/a.ts", "export function f() { eval(\"x\") }\n");
        let b = ("/src/b.ts", "export function g() { eval(\"y\") }\n");
        let answer = |link: &mut Link, request: serde_json::Value| {
            let said = link.answer(&request);
            (said["findings"].clone(), said["files"].clone(), said)
        };
        // Sent once and judged; then named by its version alone, and read no more.
        let mut first = rule(1);
        first["heldProjects"] = serde_json::json!([sent(1, &[a])]);
        let (found, files, said) = answer(&mut link, first);
        assert_eq!((found, files), (1.into(), 1.into()), "{said}");
        let kept = Arc::clone(link.held.values().next().unwrap().project.as_ref().unwrap());
        let (found, files, said) = answer(&mut link, rule(1));
        assert_eq!((found, files), (1.into(), 1.into()), "{said}");
        assert!(Arc::ptr_eq(
            &kept,
            link.held.values().next().unwrap().project.as_ref().unwrap()
        ));
        // A version the host has not sent this link: asked for, nothing judged.
        let unsent = link.answer(&rule(2));
        assert_eq!(unsent["judged"], false, "{unsent}");
        assert_eq!(
            unsent["heldMissing"],
            serde_json::json!([{ "id": 7, "version": 2 }])
        );
        // The host's next version, with the file the caller added: judged over it; the first
        // version, named again, is judged as it was.
        let mut second = rule(2);
        second["heldProjects"] = serde_json::json!([sent(2, &[a, b])]);
        let (found, files, said) = answer(&mut link, second);
        assert_eq!((found, files), (2.into(), 2.into()), "{said}");
        let (found, files, said) = answer(&mut link, rule(1));
        assert_eq!((found, files), (1.into(), 1.into()), "{said}");
        // A link that let a version go asks for it again.
        link.held.clear();
        link.projects.clear();
        let gone = link.answer(&rule(1));
        assert_eq!(
            gone["heldMissing"],
            serde_json::json!([{ "id": 7, "version": 1 }]),
            "{gone}"
        );
    }

    /// Finding 6030: a `describeRule()` over a project built by hand carries its texts the first
    /// time, and the link read them all before answering off the plan. Sent with a request whose
    /// every fact is read off the plan, a version is kept unread: a text that cannot be read does
    /// not refuse the fact, and the version is read when a request first reads it, which refuses
    /// by that reason; a version that can be read is then judged as one read when sent.
    #[test]
    fn a_held_version_sent_with_facts_off_the_plan_is_read_when_a_request_reads_it() {
        let mut link = Link::new(Invocation::at("/"));
        let facts = |version: u64, files: Value| {
            let mut asked = no_eval_in(serde_json::json!({ "id": 8, "version": version }));
            asked["id"] = "describeRule()".into();
            asked["facts"] = serde_json::json!(["describeRule", "globs"]);
            asked["heldProjects"] = serde_json::json!([{
                "id": 8, "version": version, "tsConfigPath": "/tsconfig.json", "options": {},
                "disk": false, "files": files,
            }]);
            asked
        };
        let said = link.answer(&facts(1, serde_json::json!([{ "path": "/src/a.ts" }])));
        assert_eq!(said["judged"], true, "{said}");
        assert_eq!(
            said["facts"]["describeRule"]["value"]["rule"], "should not contain call to 'eval'",
            "{said}"
        );
        let unread = link.answer(&no_eval_in(serde_json::json!({ "id": 8, "version": 1 })));
        assert_eq!(unread["judged"], false, "{unread}");
        assert_eq!(unread["reason"], "a held file with no text", "{unread}");
        let text = "export function f() { eval(\"x\") }\n";
        let said = link.answer(&facts(
            2,
            serde_json::json!([{ "path": "/src/a.ts", "text": text }]),
        ));
        assert_eq!(said["judged"], true, "{said}");
        let judged = link.answer(&no_eval_in(serde_json::json!({ "id": 8, "version": 2 })));
        assert_eq!(
            (&judged["findings"], &judged["files"]),
            (&1.into(), &1.into()),
            "{judged}"
        );
    }

    #[test]
    fn a_rule_over_a_version_another_link_keeps_is_judged_on_its_read_unsent() {
        // Finding 5696: a rule a hand-written function asks inside a call back of a rule over the
        // same project built by hand is asked on the next handle, which was sent its texts again
        // and read them again. Named with its realm, a version another link keeps is judged on
        // that link's read; another realm's, or one no link keeps, is asked for as before.
        let sent = serde_json::json!({
            "id": 9, "version": 3, "realm": "r5696", "tsConfigPath": "/tsconfig.json",
            "options": {}, "disk": false,
            "files": [{ "path": "/src/a.ts", "text": "export function f() { eval(\"x\") }\n" }],
        });
        let rule = |realm: Option<&str>| {
            let mut held = serde_json::json!({ "id": 9, "version": 3 });
            if let Some(realm) = realm {
                held["realm"] = realm.into();
            }
            no_eval_in(held)
        };
        let mut outer = Link::new(Invocation::at("/"));
        let mut first = rule(Some("r5696"));
        first["heldProjects"] = serde_json::json!([sent]);
        assert_eq!(outer.answer(&first)["findings"], 1);
        let mut inner = Link::new(Invocation::at("/"));
        let said = inner.answer(&rule(Some("r5696")));
        assert_eq!(said["findings"], 1, "{said}");
        assert!(Arc::ptr_eq(
            inner
                .held
                .values()
                .next()
                .unwrap()
                .project
                .as_ref()
                .unwrap(),
            outer
                .held
                .values()
                .next()
                .unwrap()
                .project
                .as_ref()
                .unwrap()
        ));
        for other in [Some("another realm"), None] {
            let asked = Link::new(Invocation::at("/")).answer(&rule(other));
            assert_eq!(
                asked["heldMissing"],
                serde_json::json!([{ "id": 9, "version": 3 }]),
                "{asked}"
            );
        }
        // Once no link keeps it, it is asked for again.
        drop((outer, inner));
        let gone = Link::new(Invocation::at("/")).answer(&rule(Some("r5696")));
        assert_eq!(gone["judged"], false, "{gone}");
    }

    /// The kinds a population names a function's, a type's and a JSX element's node by.
    fn population_kinds() -> (Value, Value, Value) {
        (
            serde_json::json!([
                "FunctionDeclaration",
                "MethodDeclaration",
                "Constructor",
                "GetAccessor",
                "SetAccessor",
                "PropertyDeclaration",
                "VariableDeclaration",
                "ArrowFunction",
                "FunctionExpression",
                "PropertyAssignment"
            ]),
            serde_json::json!(["InterfaceDeclaration", "TypeAliasDeclaration"]),
            serde_json::json!(["JsxElement", "JsxSelfClosingElement"]),
        )
    }

    /// `"populations": [head]` answers, with the request's own answer, the nodes of every element
    /// the head's population holds, its predicates not read (finding 4862): by file, each node's span
    /// as ts-morph's `getStart()` and `getEnd()` give them (UTF-16) and the kinds it can be, as a
    /// call back hands it (finding 5695), a module its file; a call's or a JSX element's by file, the
    /// kinds once and the spans in one list (finding 5796). A builder whose population eess-ts's
    /// element cache does not keep is not named.
    #[test]
    fn a_frozen_population_is_named_by_its_nodes() {
        let (fns, types, jsx) = population_kinds();
        let mut link = Link::new(Invocation::at("/"));
        let a = "export function f() { g() }\n// \u{e9}\u{1F600}\nexport class C { m() { return 1 } }\n";
        let b = "export type T = { x: number }\nexport const v = () => <div/>\n";
        let held = serde_json::json!({ "held": { "id": 3, "version": 1 } });
        let ask = |link: &mut Link, head: &str, sent: bool| {
            let mut request = serde_json::json!({ "id": "t/p", "plan": { "chain": [
                { "name": head, "from": "@nielspeter/eess-ts", "args": [held] },
                { "name": "that", "args": [] },
                { "name": "haveNameMatching", "args": [{ "regex": "^nothing$", "flags": "" }] },
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
            ] } });
            if sent {
                request["heldProjects"] = serde_json::json!([{
                    "id": 3, "version": 1, "tsConfigPath": "/tsconfig.json",
                    "options": { "jsx": 4 }, "disk": false,
                    "files": [{ "path": "/src/a.ts", "text": a }, { "path": "/src/b.tsx", "text": b }],
                }]);
            }
            request["populations"] = serde_json::json!([request["plan"]["chain"][0]]);
            let said = link.answer(&request);
            (said["populations"][0].clone(), said)
        };
        let (population, said) = ask(&mut link, "classes", true);
        // Its span counts the comment's two characters as three UTF-16 units, not six bytes.
        assert_eq!(
            population,
            serde_json::json!([["/src/a.ts", [[null, 35, 70, ["ClassDeclaration"]]]]]),
            "{said}"
        );
        assert_eq!(said["judged"], true, "{said}");
        let (population, said) = ask(&mut link, "functions", false);
        assert_eq!(
            population,
            serde_json::json!([
                ["/src/a.ts", [[null, 0, 27, fns], [null, 52, 68, fns]]],
                ["/src/b.tsx", [[null, 43, 59, fns]]],
            ]),
            "{said}"
        );
        let (population, said) = ask(&mut link, "calls", false);
        assert_eq!(
            population,
            serde_json::json!([["/src/a.ts", { "kinds": ["CallExpression"], "spans": [22, 25] }]]),
            "{said}"
        );
        let (population, said) = ask(&mut link, "modules", false);
        assert_eq!(
            population,
            serde_json::json!([
                ["/src/a.ts", [["SourceFile", 0, 71]]],
                ["/src/b.tsx", [["SourceFile", 0, 60]]],
            ]),
            "{said}"
        );
        let (population, said) = ask(&mut link, "types", false);
        assert_eq!(
            population,
            serde_json::json!([["/src/b.tsx", [[null, 0, 29, types]]]]),
            "{said}"
        );
        let (population, said) = ask(&mut link, "jsxElements", false);
        assert_eq!(
            population,
            serde_json::json!([["/src/b.tsx", { "kinds": jsx, "spans": [53, 59] }]]),
            "{said}"
        );
        // Not asked: not answered.
        let unasked = link.answer(&serde_json::json!({ "id": "t/p", "plan": { "chain": [
            { "name": "classes", "from": "@nielspeter/eess-ts", "args": [held] },
            { "name": "should", "args": [] },
            { "name": "notExist", "args": [] },
        ] } }));
        assert!(unasked.get("populations").is_none(), "{unasked}");
        assert_eq!(unasked["judged"], true, "{unasked}");
        // A builder eess-ts's element cache does not keep: refused by that reason.
        let scoped = serde_json::json!({ "name": "within", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
            { "name": "calls", "from": "@nielspeter/eess-ts", "args": [held] },
        ] }] });
        let plan = serde_json::json!({ "chain": [
            scoped,
            { "name": "functions", "args": [] },
            { "name": "should", "args": [] },
            { "name": "notExist", "args": [] },
        ] });
        let heads = |link: &mut Link, heads: Value| {
            link.answer(&serde_json::json!({ "id": "t/p", "populations": heads, "plan": plan }))
        };
        let within = heads(&mut link, serde_json::json!([scoped]));
        assert_eq!(within["judged"], false, "{within}");
        assert!(
            within["reason"]
                .as_str()
                .is_some_and(|r| r.contains("not one eess-ts's element cache keeps")),
            "{within}"
        );
        // The calls it draws from, named by their head (finding 6016), beside another population:
        // each head's nodes, in the order asked.
        let both = heads(
            &mut link,
            serde_json::json!([
                { "name": "calls", "from": "@nielspeter/eess-ts", "args": [held] },
                { "name": "classes", "from": "@nielspeter/eess-ts", "args": [held] },
            ]),
        );
        assert_eq!(
            both["populations"],
            serde_json::json!([
                [["/src/a.ts", { "kinds": ["CallExpression"], "spans": [22, 25] }]],
                [["/src/a.ts", [[null, 35, 70, ["ClassDeclaration"]]]]],
            ]),
            "{both}"
        );
    }

    /// In a file this engine's walk does not rebuild (a directive in a namespace, finding 4940), a
    /// function, a call, a class and a type are named by their span (`getStart()`, `getEnd()`),
    /// which the reader's facts carry (findings 4862 and 4910), and the kinds they can be, as in
    /// any other file (finding 5695; the calls by file, finding 5796): no population needs the
    /// walk.
    #[test]
    fn a_population_in_a_file_the_walk_does_not_rebuild_is_named_by_spans() {
        let (fns, types, _) = population_kinds();
        let mut link = Link::new(Invocation::at("/"));
        let text = "export function outer() { namespace N { 'use strict'; y; z } h() }\nexport class K {}\nexport type T = { a: 1 };\ninterface I {}\n";
        let held = serde_json::json!({ "held": { "id": 4, "version": 1 } });
        let ask = |link: &mut Link, head: &str, sent: bool| {
            let mut request = serde_json::json!({ "id": "t/p", "plan": { "chain": [
                { "name": head, "from": "@nielspeter/eess-ts", "args": [held] },
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
            ] } });
            if sent {
                request["heldProjects"] = serde_json::json!([{
                    "id": 4, "version": 1, "tsConfigPath": "/tsconfig.json", "options": {},
                    "disk": false, "files": [{ "path": "/src/n.ts", "text": text }],
                }]);
            }
            request["populations"] = serde_json::json!([request["plan"]["chain"][0]]);
            link.answer(&request)
        };
        let said = ask(&mut link, "functions", true);
        assert_eq!(
            said["populations"][0],
            serde_json::json!([["/src/n.ts", [[null, 0, 66, fns]]]]),
            "{said}"
        );
        let said = ask(&mut link, "calls", false);
        assert_eq!(
            said["populations"][0],
            serde_json::json!([["/src/n.ts", { "kinds": ["CallExpression"], "spans": [61, 64] }]]),
            "{said}"
        );
        // A class and a type by the spans the reader's facts carry (finding 4910).
        let said = ask(&mut link, "classes", false);
        assert_eq!(
            said["populations"][0],
            serde_json::json!([["/src/n.ts", [[null, 67, 84, ["ClassDeclaration"]]]]]),
            "{said}"
        );
        let said = ask(&mut link, "types", false);
        assert_eq!(
            said["populations"][0],
            serde_json::json!([[
                "/src/n.ts",
                [[null, 111, 125, types], [null, 85, 110, types]]
            ]]),
            "{said}"
        );
    }

    /// What a recorder of `proto/conformance/record/` wrote (`text`), and its project: its `files`
    /// (each a text, or its bytes) under a fresh folder named for `name`, and that folder's real
    /// path.
    fn recorded_project(text: &str, name: &str) -> (Value, std::path::PathBuf, String) {
        let recorded: Value = serde_json::from_str(text).unwrap();
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-{name}-{}", std::process::id()));
        for (path, content) in recorded["files"].as_object().unwrap() {
            let at = dir.join(path);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            let bytes: Vec<u8> = match content {
                Value::String(text) => text.clone().into_bytes(),
                bytes => bytes
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|b| u8::try_from(b.as_u64().unwrap()).unwrap())
                    .collect(),
            };
            std::fs::write(at, bytes).unwrap();
        }
        let dir = std::fs::canonicalize(&dir).unwrap();
        let root = dir.to_string_lossy().into_owned();
        (recorded, dir, root)
    }

    /// A project of one file, `src/a.ts` holding `source`, under a fresh folder named for `name`:
    /// the folder and its real path.
    fn one_file_project(name: &str, source: &str) -> (std::path::PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("eess-ts-serve-{name}-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(dir.join("src/a.ts"), source).unwrap();
        let root = std::fs::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        (dir, root)
    }

    /// `project('tsconfig.json')`, as a plan names it.
    fn tsconfig_project() -> Value {
        serde_json::json!({ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] })
    }

    /// A host's `{"results"}` for a call whose elements are every class or function of their
    /// files, handed as nodes: `answer(file, n)` for the n-th of its file, by node.
    fn results_by_nth(call: &str, answer: &dyn Fn(&str, usize) -> Value) -> String {
        let call: Value = serde_json::from_str(call).unwrap();
        let elements = call["elements"].as_array().unwrap();
        let results: Vec<Value> = elements
            .iter()
            .map(|e| {
                let nth = elements
                    .iter()
                    .filter(|o| o["file"] == e["file"] && o["node"].as_u64() < e["node"].as_u64())
                    .count();
                answer(e["file"].as_str().unwrap(), nth)
            })
            .collect();
        serde_json::json!({ "results": results }).to_string()
    }

    /// A receipt (`examined`, `violations`) as stock eess-ts's recorded one: as many findings,
    /// each member the recorder wrote equal (its `<root>` the project's folder), `severity` too
    /// unless `severity` is false.
    fn assert_as_stock(receipt: &Value, stock: &Value, root: &str, severity: bool, said: &Value) {
        assert_eq!(receipt["examined"], stock["examined"], "{said}");
        let found = receipt["violations"].as_array().unwrap();
        let stock = stock["violations"].as_array().unwrap();
        assert_eq!(found.len(), stock.len(), "{said}");
        for (n, s) in found.iter().zip(stock) {
            for (key, value) in s.as_object().unwrap() {
                if key == "severity" && !severity {
                    continue;
                }
                let value = value
                    .as_str()
                    .map_or(value.clone(), |t| Value::from(t.replace("<root>", root)));
                assert_eq!(n[key], value, "{key}: {said}");
            }
        }
    }

    /// `crossLayer()` with a `mapping(fn)` and `haveConsistentExports(fn, fn)` the caller wrote,
    /// each called back on the host (`pairs`, then `key` for each side), and with a mapping
    /// and `haveMatchingCounterpart()`: the findings stock eess-ts gives over the same files
    /// (`proto/conformance/record/ts-cross-layer-host.mjs`), the host answering as its functions
    /// do (pairs by base name, a file's keys its exported names).
    #[test]
    fn a_cross_layer_rule_calls_back_its_mapping_and_extractors() {
        let (recorded, dir, root) = recorded_project(
            include_str!("../../../conformance/cases/ts-outside/cross-layer-host.json"),
            "cross",
        );
        let mut link = Link::new(Invocation::at(&root));
        let rule = |condition: Value, id: Option<&str>| {
            let mut chain = vec![
                serde_json::json!({ "name": "crossLayer", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] }),
                serde_json::json!({ "name": "layer", "args": ["api", "src/api/**"] }),
                serde_json::json!({ "name": "layer", "args": ["impl", "src/impl/**"] }),
                serde_json::json!({ "name": "mapping", "args": [{ "host": 0 }] }),
                serde_json::json!({ "name": "forEachPair", "args": [] }),
                serde_json::json!({ "name": "should", "args": [condition] }),
            ];
            if let Some(id) = id {
                chain.push(serde_json::json!({ "name": "rule", "args": [{ "id": id }] }));
            }
            serde_json::json!({ "id": id.unwrap_or("(no id)"), "collect": true, "plan": { "chain": chain } })
        };
        let file_of = |e: &Value| {
            let path = e["file"].as_str().unwrap().to_string();
            if path.starts_with('/') {
                path
            } else {
                format!("{root}/{path}")
            }
        };
        let base = |path: &str| path.rsplit('/').next().unwrap().to_string();
        let mut asked: Vec<String> = Vec::new();
        let mut host = |call: String| -> Result<String, String> {
            let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
            let elements = call["elements"].as_array().cloned().unwrap_or_default();
            asked.push(call["call"].as_str().unwrap_or_default().to_string());
            Ok(match call["call"].as_str() {
                Some("pairs") => {
                    let results: Vec<bool> = elements
                        .chunks(2)
                        .map(|p| base(&file_of(&p[0])) == base(&file_of(&p[1])))
                        .collect();
                    serde_json::json!({ "results": results })
                }
                Some("key") => {
                    let results: Vec<Vec<String>> = elements
                        .iter()
                        .map(|e| {
                            std::fs::read_to_string(file_of(e))
                                .unwrap()
                                .lines()
                                .filter_map(|l| l.strip_prefix("export const "))
                                .map(|l| l.split(' ').next().unwrap().to_string())
                                .collect()
                        })
                        .collect();
                    serde_json::json!({ "results": results })
                }
                other => serde_json::json!({ "threw": format!("not asked: {other:?}") }),
            }
            .to_string())
        };
        let consistent = serde_json::json!({ "chain": [
            { "name": "haveConsistentExports", "from": "@nielspeter/eess-ts", "args": [{ "host": 1 }, { "host": 2 }] },
        ] });
        let counterpart = serde_json::json!({ "chain": [
            { "name": "haveMatchingCounterpart", "from": "@nielspeter/eess-ts", "args": [] },
        ] });
        for case in recorded["cases"].as_array().unwrap() {
            let request = match case["case"].as_str() {
                Some("consistent") => rule(consistent.clone(), Some("layers/consistent")),
                _ => rule(counterpart.clone(), None),
            };
            let said = link.answer_with(&request, Some(&mut host));
            assert_eq!(said["judged"], true, "{said}");
            assert_as_stock(&said["receipt"], case, &root, false, &said);
        }
        assert_eq!(asked, ["pairs", "key", "key", "pairs"], "{asked:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `satisfyPairCondition(description, fn)` (`emptyByEngine`): an empty layer is the engine's
    /// finding, named by the layer as eess-ts's own `evaluate` named it, and the caller's function
    /// is not asked; a condition the caller wrote whole that owns its empty layers is asked
    /// (finding 5210).
    #[test]
    fn satisfy_pair_conditions_empty_layers_are_the_engines() {
        let (_, dir, root) = recorded_project(
            include_str!("../../../conformance/cases/ts-outside/cross-layer-host.json"),
            "satisfy",
        );
        let mut link = Link::new(Invocation::at(&root));
        let rule = |by_engine: bool| {
            serde_json::json!({ "id": "(no id)", "collect": true, "plan": { "chain": [
                { "name": "crossLayer", "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "layer", "args": ["api", "src/api/**"] },
                { "name": "layer", "args": ["none", "src/none/**"] },
                { "name": "mapping", "args": [{ "source": "() => true" }] },
                { "name": "forEachPair", "args": [] },
                { "name": "should", "args": [{ "host": 0, "description": "pairs", "ownsEmpty": true, "emptyByEngine": by_engine }] },
            ] } })
        };
        let mut asked = 0;
        let mut host = |_: String| -> Result<String, String> {
            asked += 1;
            Ok(serde_json::json!({ "threw": "the caller's condition" }).to_string())
        };
        let by_engine = link.answer_with(&rule(true), Some(&mut host)).to_string();
        assert!(
            by_engine.contains(r#"Layer \"none\" matched 0 files"#),
            "{by_engine}"
        );
        let by_the_caller = link.answer_with(&rule(false), Some(&mut host)).to_string();
        assert!(
            !by_the_caller.contains("matched 0 files"),
            "{by_the_caller}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What a link cannot read is answered by its reason, never judged by a guess: an
    /// `orphans`, `paths` or `diagnose` request it cannot read, a terminal or a format it does not
    /// know, a baseline that is not one, a held project's texts it cannot read, and a version it
    /// no longer keeps (asked for again, `heldMissing`).
    #[test]
    fn a_request_the_link_cannot_read_is_answered_by_its_reason() {
        let dir = siblings_project("declines");
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let project = serde_json::json!({ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
        ] });
        let missing = serde_json::json!({ "chain": [
            { "name": "project", "from": "@nielspeter/eess-ts", "args": ["nowhere/tsconfig.json"] },
        ] });
        let diagnosed = |said: &Value, says: &str| {
            assert_eq!(said["diagnosed"], false, "{said}");
            assert!(
                said["reason"].as_str().is_some_and(|r| r.contains(says)),
                "{says}: {said}"
            );
        };
        diagnosed(
            &link.answer(&serde_json::json!({ "orphans": {} })),
            "orphanExclusions() with no rule ids",
        );
        diagnosed(
            &link.answer(
                &serde_json::json!({ "orphans": { "ids": [], "projects": [{ "plan": missing }] } }),
            ),
            "nowhere",
        );
        diagnosed(
            &link.answer(&serde_json::json!({ "paths": missing })),
            "nowhere",
        );
        diagnosed(
            &link.answer(&serde_json::json!({ "diagnose": { "rules": 1 } })),
            "judged only with a host",
        );
        let asked = serde_json::json!({ "diagnose": { "rules": 1, "targets": [0],
            "projects": [{ "plan": project, "tsConfigPath": "tsconfig.json" }] } });
        for (answer, says) in [
            ("not json", "the host's answer is not JSON"),
            ("{}", "the host answered"),
        ] {
            let said = link.answer_with(
                &asked,
                Some(&mut |_: String| -> Result<String, String> { Ok(answer.to_string()) }),
            );
            diagnosed(&said, says);
        }
        let rule = |extra: Value| {
            let mut request = serde_json::json!({ "id": "t/imports", "collect": true, "plan": { "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [project] },
                { "name": "should", "args": [] },
                { "name": "notImportFrom", "args": ["**/nowhere/**"] },
            ] } });
            for (k, v) in extra.as_object().unwrap() {
                request[k] = v.clone();
            }
            request
        };
        let judged = |said: &Value, says: &str| {
            assert_eq!(said["judged"], false, "{said}");
            assert!(
                said["reason"].as_str().is_some_and(|r| r.contains(says)),
                "{says}: {said}"
            );
        };
        judged(
            &link.answer(&rule(serde_json::json!({ "terminal": "assert" }))),
            "not a terminal: Some(\"assert\")",
        );
        judged(
            &link.answer(&rule(
                serde_json::json!({ "terminal": "check", "format": "yaml" }),
            )),
            "not a format: \"yaml\"",
        );
        judged(
            &link.answer(&rule(
                serde_json::json!({ "terminal": "check", "baseline": { "subjects": [1] } }),
            )),
            "a baseline whose subjects are not pairs of text",
        );
        // The host's run so far: its suppressions are seeded, and only this terminal's answered.
        let seeded = link.answer(&rule(serde_json::json!({ "terminal": "violations",
            "run": { "suppressions": [{ "ruleId": "other", "file": "a.ts" }], "diffNoticed": true } })));
        assert_eq!(seeded["judged"], true, "{seeded}");
        assert_eq!(
            seeded["terminal"]["run"],
            serde_json::json!({ "suppressions": [], "diffNoticed": true, "coverage": [] })
        );
        // Held projects: texts it cannot read, a version it does not keep.
        judged(
            &link.answer(&serde_json::json!({ "heldProjects": [{ "id": 1, "version": 1, "files": [{ "path": "/a.ts" }] }] })),
            "a held file with no text",
        );
        judged(
            &link.answer(&serde_json::json!({ "heldProjects": [{ "files": [] }] })),
            "a held project sent with no id or version",
        );
        let gone = link.answer(&rule(serde_json::json!({ "plan": { "chain": [
            { "name": "modules", "from": "@nielspeter/eess-ts", "args": [{ "held": { "id": 9, "version": 2 } }] },
        ] } })));
        assert_eq!(
            gone["heldMissing"],
            serde_json::json!([{ "id": 9, "version": 2 }]),
            "{gone}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `classes(p).should().satisfy(noAnyProperties())` over properties typed by an alias and by a
    /// name nothing declares: the declared form does not tell whether TypeScript types them `any`,
    /// so the host's checker is asked (`typeReads` of `properties`) for those classes only, and its
    /// answer judges them. The files, the checker's texts and the findings are stock eess-ts's
    /// (`proto/conformance/record/ts-no-any-properties.mjs`, 8595143). Without a host the rule is
    /// not judged.
    #[test]
    fn no_any_properties_asks_the_checker_what_the_declared_form_does_not_tell() {
        let (recorded, dir, root) = recorded_project(
            include_str!("../../../conformance/cases/ts-outside/no-any-properties.json"),
            "any",
        );
        let mut link = Link::new(Invocation::at(&root));
        let request = serde_json::json!({ "id": "ts/no-any", "collect": true, "terminal": "violations", "plan": { "chain": [
            { "name": "classes", "from": "@nielspeter/eess-ts", "args": [tsconfig_project()] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "chain": [
                { "name": "noAnyProperties", "from": "@nielspeter/eess-ts/rules/typescript", "args": [] },
            ] }] },
            { "name": "rule", "args": [{ "id": "ts/no-any" }] },
        ] } });
        let alone = link.answer(&request);
        assert_eq!(alone["judged"], false, "{alone}");
        let types = &recorded["types"];
        let mut asked: Vec<Value> = Vec::new();
        // Each class is handed as its node: every class of these files is asked, so the n-th
        // node of a file is its n-th class.
        let mut host = |call: String| -> Result<String, String> {
            asked.push(serde_json::from_str(&call).map_err(|e| e.to_string())?);
            Ok(results_by_nth(&call, &|file, nth| {
                types[&file.replace(&root, "<root>")][nth].clone()
            }))
        };
        let said = link.answer_with(&request, Some(&mut host));
        assert_eq!(said["judged"], true, "{said}");
        assert_as_stock(
            &said["terminal"]["result"],
            &recorded["receipt"],
            &root,
            true,
            &said,
        );
        // Only the classes the declared form does not tell: Store and Clean (aliases), Lost (a
        // name nothing declares).
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0]["call"], "typeReads");
        let files: Vec<String> = asked[0]["elements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["file"].as_str().unwrap().replace(&root, ""))
            .collect();
        assert_eq!(files, ["/src/a.ts", "/src/a.ts", "/src/b.ts"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `assertsSomething()` and `globs()` of `functions(p).that().haveReturnType(/Promise/)
    /// .should().notExist()`, whose selection reads a type (finding 5252): with the host's checker
    /// the type reads are asked first and the facts answered after; with none, the facts that
    /// judge the rule are not judged, by that reason, and those read off the plan answered.
    /// eess-ts answers
    /// `true` (stock 8595143's `facts-of-a-rule-that-reads-a-type` host case is the same fact of a
    /// `resolvers()` rule, `native/conformance/cases/host/eess-ts.json`).
    #[test]
    fn the_facts_of_a_rule_whose_selection_reads_a_type_wait_for_the_checker() {
        let (dir, root) = one_file_project(
            "facts-types",
            "export async function load() { return 1 }\nexport function now() { return 2 }\n",
        );
        let mut link = Link::new(Invocation::at(&root));
        let facts = |names: Value| {
            serde_json::json!({ "id": "assertsSomething()", "facts": names, "plan": { "chain": [
                { "name": "functions", "from": "@nielspeter/eess-ts", "args": [tsconfig_project()] },
                { "name": "that", "args": [] },
                { "name": "haveReturnType", "from": "@nielspeter/eess-ts", "args": [{ "regex": "Promise", "flags": "" }] },
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
            ] } })
        };
        let alone = link.answer(&facts(serde_json::json!(["assertsSomething"])));
        assert_eq!(alone["judged"], false, "{alone}");
        assert!(
            alone["reason"]
                .as_str()
                .is_some_and(|r| r.contains("needs the type checker")),
            "{alone}"
        );
        let read_off = link.answer(&facts(serde_json::json!(["globs"])));
        assert_eq!(read_off["judged"], true, "{read_off}");
        let type_of = |text: &str| {
            serde_json::json!({ "text": text, "nonNullable": {
                "text": text, "string": false, "number": false, "boolean": false, "array": false,
                "union": null, "stringLiteral": null, "element": null,
            } })
        };
        let mut asked: Vec<Value> = Vec::new();
        let mut host = |call: String| -> Result<String, String> {
            let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
            asked.push(call["call"].clone());
            let results: Vec<Value> = call["elements"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| {
                    type_of(if e["name"] == "load" {
                        "Promise<number>"
                    } else {
                        "number"
                    })
                })
                .collect();
            Ok(serde_json::json!({ "results": results }).to_string())
        };
        let said = link.answer_with(
            &facts(serde_json::json!(["assertsSomething"])),
            Some(&mut host),
        );
        assert_eq!(
            said["facts"]["assertsSomething"],
            serde_json::json!({ "value": true }),
            "{said}"
        );
        assert_eq!(asked, [serde_json::json!("typeReads")], "{said}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A class or function body finding is anchored at the offending read, the line its message
    /// names (eess bug 0304, fixed in the native release; stock 8595143 anchors it at the class's
    /// or the function's own line): `notContain`, `useInsteadOf`'s finding of the bad pattern and
    /// the `process.env` condition; `useInsteadOf`'s missing good pattern stays the subject's.
    #[test]
    fn a_body_finding_is_anchored_at_the_read_its_message_names() {
        let (dir, root) = one_file_project(
            "body-anchor",
            "export class Service {\n  a = 1\n  method() {\n    return process.env.METHOD\n  }\n}\nexport function fn() {\n  const x = 1\n  return process.env.FN\n}\n",
        );
        let mut link = Link::new(Invocation::at(&root));
        let mut found = |head: &str, condition: Value| -> Vec<(u64, String)> {
            let said = link.answer(
                &serde_json::json!({ "id": "body", "collect": true, "plan": { "chain": [
                { "name": head, "from": "@nielspeter/eess-ts", "args": [tsconfig_project()] },
                { "name": "should", "args": [] },
                condition,
            ] } }),
            );
            said["receipt"]["violations"]
                .as_array()
                .unwrap_or_else(|| panic!("{said}"))
                .iter()
                .map(|v| {
                    (
                        v["line"].as_u64().unwrap(),
                        v["message"].as_str().unwrap().to_string(),
                    )
                })
                .collect()
        };
        let env = |m: &str| serde_json::json!({ "chain": [{ "name": m, "from": "@nielspeter/eess-ts", "args": ["process.env"] }] });
        assert_eq!(
            found(
                "classes",
                serde_json::json!({ "name": "notContain", "args": [env("expression")] })
            ),
            [(
                4,
                "Service contains expression containing 'process.env' at line 4".to_string()
            )]
        );
        assert_eq!(
            found(
                "functions",
                serde_json::json!({ "name": "notContain", "args": [env("expression")] })
            ),
            [
                (
                    9,
                    "fn contains expression containing 'process.env' at line 9".to_string()
                ),
                (
                    4,
                    "Service.method contains expression containing 'process.env' at line 4"
                        .to_string()
                ),
            ]
        );
        assert_eq!(
            found(
                "functions",
                serde_json::json!({ "name": "functionNoProcessEnv", "from": "@nielspeter/eess-ts", "args": [] })
            ),
            [
                (
                    9,
                    "fn contains access to 'process.env' at line 9".to_string()
                ),
                (
                    4,
                    "Service.method contains access to 'process.env' at line 4".to_string()
                ),
            ]
        );
        let good = serde_json::json!({ "chain": [{ "name": "call", "from": "@nielspeter/eess-ts", "args": ["config"] }] });
        assert_eq!(
            found("classes", serde_json::json!({ "name": "useInsteadOf", "args": [env("expression"), good] })),
            [
                (4, "Service contains expression containing 'process.env' at line 4 — use call to 'config' instead".to_string()),
                (1, "Service does not contain call to 'config'".to_string()),
            ]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A CommonJS module's exports are judged whatever comes first (finding 5854, fixed in the
    /// native release): the first module a rule asks has its unused exports reported, the first
    /// rule over the project and the second alike; stock 8595143 sees none of the first module's
    /// where its type checker does not exist yet.
    #[test]
    fn the_first_commonjs_module_a_rule_asks_has_its_exports_judged() {
        let dir =
            std::env::temp_dir().join(format!("eess-ts-serve-cjs-first-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("tsconfig.json"),
            r#"{ "compilerOptions": { "allowJs": true, "module": "esnext", "moduleResolution": "bundler" }, "include": ["src"] }"#,
        )
        .unwrap();
        std::fs::write(dir.join("src/a.js"), "exports.a = 1\n").unwrap();
        std::fs::write(dir.join("src/z.ts"), "export const z = 1\n").unwrap();
        let root = std::fs::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let mut link = Link::new(Invocation::at(&root));
        let mut ask = || -> Vec<String> {
            let said = link.answer(&serde_json::json!({ "id": "unused", "collect": true, "plan": { "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [tsconfig_project()] },
                { "name": "should", "args": [] },
                { "name": "satisfy", "args": [{ "chain": [
                    { "name": "noUnusedExports", "from": "@nielspeter/eess-ts/rules/hygiene", "args": [] },
                ] }] },
            ] } }));
            said["receipt"]["violations"]
                .as_array()
                .unwrap_or_else(|| panic!("{said}"))
                .iter()
                .map(|v| v["message"].as_str().unwrap().to_string())
                .collect()
        };
        let want = [
            "a.js exports \"a\" which is not referenced by any other file".to_string(),
            "z.ts exports \"z\" which is not referenced by any other file".to_string(),
        ];
        assert_eq!(ask(), want);
        assert_eq!(ask(), want);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A `.json` module of several values is searched as TypeScript reads it, one array of its
    /// values (finding 5859, fixed in the native release; stock 8595143's walk of that array throws
    /// `Debug Failure. False expression.` and fails the rule file): `expression()` and `comment()`
    /// find their matches in each value, as in a module of one.
    #[test]
    fn a_json_module_of_several_values_is_searched_value_by_value() {
        let dir =
            std::env::temp_dir().join(format!("eess-ts-serve-several-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(
            dir.join("tsconfig.json"),
            r#"{ "compilerOptions": { "resolveJsonModule": true, "module": "esnext", "moduleResolution": "bundler" }, "include": ["src"] }"#,
        )
        .unwrap();
        std::fs::write(dir.join("src/one.json"), "{ \"name\": 1 }\n").unwrap();
        std::fs::write(
            dir.join("src/two.json"),
            "{ \"a\": 1 }\n// TODO\n{ \"name\": 2 }\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/main.ts"),
            "import one from './one.json'\nimport two from './two.json'\nexport const all = [one, two]\n",
        )
        .unwrap();
        let root = std::fs::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let mut link = Link::new(Invocation::at(&root));
        let mut found = |matcher: Value| -> Vec<(String, u64)> {
            let said = link.answer(
                &serde_json::json!({ "id": "json", "collect": true, "plan": { "chain": [
                { "name": "modules", "from": "@nielspeter/eess-ts", "args": [tsconfig_project()] },
                { "name": "should", "args": [] },
                { "name": "notContain", "args": [matcher] },
            ] } }),
            );
            assert!(said.get("thrown").is_none(), "{said}");
            said["receipt"]["violations"]
                .as_array()
                .unwrap_or_else(|| panic!("{said}"))
                .iter()
                .map(|v| {
                    let file = v["file"]
                        .as_str()
                        .unwrap()
                        .rsplit('/')
                        .next()
                        .unwrap()
                        .to_string();
                    (file, v["line"].as_u64().unwrap())
                })
                .collect()
        };
        let expression = serde_json::json!({ "chain": [{ "name": "expression", "from": "@nielspeter/eess-ts", "args": [{ "regex": "name", "flags": "" }] }] });
        assert_eq!(
            found(expression),
            [("one.json".to_string(), 1), ("two.json".to_string(), 3)]
        );
        let comment = serde_json::json!({ "chain": [{ "name": "comment", "from": "@nielspeter/eess-ts", "args": ["TODO"] }] });
        assert_eq!(found(comment), [("two.json".to_string(), 2)]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `assertionAdvice()` of a rule that asserts is its builder class's text, which eess-ts gives
    /// whether or not the rule asserts (finding 5330; stock 8595143's
    /// `assertionAdvice-of-rules-that-assert` host case, `native/conformance/cases/host/eess-ts.json`);
    /// `assertsSomething()` stays the gate's.
    #[test]
    fn the_assertion_advice_of_a_rule_that_asserts_is_its_class_s_text() {
        let (dir, root) = one_file_project("advice", "export function a() { return 1 }\n");
        let mut link = Link::new(Invocation::at(&root));
        let mut facts = |head: &str, condition: &str| {
            link.answer(&serde_json::json!({ "id": "assertionAdvice()",
                "facts": ["assertionAdvice", "assertsSomething"], "plan": { "chain": [
                { "name": head, "from": "@nielspeter/eess-ts", "args": [tsconfig_project()] },
                { "name": "should", "args": [] },
                { "name": condition, "args": [] },
            ] } }))
        };
        let reached = "this rule reached .should() but no condition follows, so it asserts nothing and can never fail. Add a condition after .should() — or, if this rule is generated from configuration, skip generating it when there is nothing to assert; if it comes from a preset (ruleId \"preset/...\"), report it to the preset's author.";
        for (head, condition) in [("functions", "notExist"), ("classes", "beExported")] {
            let said = facts(head, condition);
            assert_eq!(
                said["facts"]["assertionAdvice"],
                serde_json::json!({ "value": reached }),
                "{said}"
            );
            assert_eq!(
                said["facts"]["assertsSomething"],
                serde_json::json!({ "value": true }),
                "{said}"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `crossProject(p)` whose sides are `classes(p)` and `functions(p)`, each keyed by a function
    /// the caller wrote: each side's subjects are handed to the host's key function (`key`) as
    /// their nodes, and the sides' keys judged as stock eess-ts judges them
    /// (`proto/conformance/record/ts-cross-project-host.mjs`, 8595143), the host answering the
    /// keys recorded there.
    #[test]
    fn a_cross_project_side_keyed_by_hand_calls_back_its_key_function() {
        let (recorded, dir, root) = recorded_project(
            include_str!("../../../conformance/cases/ts-outside/cross-project-host.json"),
            "sides",
        );
        let mut link = Link::new(Invocation::at(&root));
        let project = tsconfig_project();
        let selection = |head: &str| serde_json::json!({ "chain": [{ "name": head, "from": "@nielspeter/eess-ts", "args": [project] }] });
        let plan = |sides: Vec<Value>, condition: &str| {
            let mut chain = vec![
                serde_json::json!({ "name": "crossProject", "from": "@nielspeter/eess-ts", "args": [project] }),
            ];
            chain.extend(sides);
            chain.push(serde_json::json!({ "name": "should", "args": [] }));
            chain.push(serde_json::json!({ "name": condition, "args": [] }));
            chain
        };
        let services = serde_json::json!({ "name": "side", "args": ["services", selection("classes"), { "host": 0 }] });
        let handlers = serde_json::json!({ "name": "side", "args": ["handlers", selection("functions"), { "host": 1 }] });
        let known = serde_json::json!({ "name": "side", "args": ["known", ["User", "Order", "Ghost", "Refund"]] });
        let mut bijective = plan(vec![services, handlers.clone()], "beBijective");
        bijective
            .push(serde_json::json!({ "name": "rule", "args": [{ "id": "cross/bijective" }] }));
        let complete = plan(vec![handlers, known], "beComplete");
        // Every class and function of a file is selected: the n-th node of a file handed is its
        // n-th declaration of that kind, named in the file's text.
        let keys = &recorded["keys"];
        let mut asked = Vec::new();
        let mut host = |call: String| -> Result<String, String> {
            let asked_for: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
            asked.push(asked_for["fn"].clone());
            Ok(results_by_nth(&call, &|file, nth| {
                let text = std::fs::read_to_string(file).unwrap();
                let name = text
                    .lines()
                    .nth(nth)
                    .and_then(|l| l.split_whitespace().nth(2))
                    .unwrap()
                    .trim_end_matches("()")
                    .trim_end_matches("{}");
                keys[name].clone()
            }))
        };
        for (case, (id, chain)) in recorded["cases"]
            .as_array()
            .unwrap()
            .iter()
            .zip([("cross/bijective", bijective), ("(no id)", complete)])
        {
            let request = serde_json::json!({ "id": id, "collect": true, "terminal": "violations", "plan": { "chain": chain } });
            let said = link.answer_with(&request, Some(&mut host));
            assert_eq!(said["judged"], true, "{said}");
            assert_as_stock(&said["terminal"]["result"], case, &root, true, &said);
        }
        assert_eq!(asked, [0, 1, 1], "{asked:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// ADR-021 over each builder whose subjects a host's predicate is asked of (modules, classes,
    /// functions, calls): a subject the predicate written by hand cannot judge (its `undecided`
    /// gives a cause) refuses the rule through eess-ts's door, as stock eess-ts throws its
    /// `ArchConfigError` (`proto/conformance/record/ts-undecided-host.mjs`, 8595143).
    #[test]
    fn a_subject_a_predicate_by_hand_cannot_judge_refuses_the_rule() {
        let (recorded, dir, _) = recorded_project(
            include_str!("../../../conformance/cases/ts-outside/undecided-host.json"),
            "door",
        );
        let mut link = Link::new(Invocation::at(dir.to_string_lossy()));
        let cause = recorded["cause"].clone();
        let mut host = |call: String| -> Result<String, String> {
            let call: Value = serde_json::from_str(&call).map_err(|e| e.to_string())?;
            let results: Vec<Value> = call["elements"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| {
                    if e["file"].as_str().unwrap().ends_with("/src/x.ts") {
                        serde_json::json!([cause])
                    } else {
                        Value::Bool(true)
                    }
                })
                .collect();
            Ok(serde_json::json!({ "results": results }).to_string())
        };
        for case in recorded["cases"].as_array().unwrap() {
            let head = case["head"].as_str().unwrap();
            let request = serde_json::json!({ "id": "(no id)", "collect": true, "plan": { "chain": [
                { "name": head, "from": "@nielspeter/eess-ts", "args": [{ "chain": [
                    { "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] },
                ] }] },
                { "name": "that", "args": [] },
                { "name": "satisfy", "args": [{ "host": 0, "description": "by hand" }] },
                { "name": "should", "args": [] },
                { "name": "notExist", "args": [] },
            ] } });
            let said = link.answer_with(&request, Some(&mut host));
            let threw = &case["threw"];
            assert_eq!(threw["name"], "ArchConfigError");
            assert_eq!(
                said["configError"],
                serde_json::json!({ "subject": threw["subject"], "message": threw["message"] }),
                "{head}: {said}"
            );
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A source file that is not valid UTF-8 (finding 5032: a Windows-1252 comment above an
    /// import) is read as Node decodes it for ts-morph, each byte that is not UTF-8 a U+FFFD: its
    /// import and its call are judged as stock eess-ts judges them
    /// (`proto/conformance/record/ts-not-utf8.mjs`, 8595143). Before the fix it was read as an
    /// empty file: neither finding, and the rule passed.
    #[test]
    fn a_source_file_that_is_not_utf8_is_read_as_node_decodes_it() {
        let (recorded, dir, root) = recorded_project(
            include_str!("../../../conformance/cases/ts-outside/not-utf8.json"),
            "utf8",
        );
        let mut link = Link::new(Invocation::at(&root));
        let project = tsconfig_project();
        let imports = serde_json::json!([
            { "name": "modules", "from": "@nielspeter/eess-ts", "args": [project] },
            { "name": "should", "args": [] },
            { "name": "notImportFrom", "args": ["**/b.ts"] },
            { "name": "rule", "args": [{ "id": "utf8/imports" }] },
        ]);
        let calls = serde_json::json!([
            { "name": "functions", "from": "@nielspeter/eess-ts", "args": [project] },
            { "name": "should", "args": [] },
            { "name": "notContain", "args": [{ "chain": [
                { "name": "call", "from": "@nielspeter/eess-ts", "args": ["eval"] },
            ] }] },
            { "name": "rule", "args": [{ "id": "utf8/eval" }] },
        ]);
        for (case, (id, chain)) in recorded["cases"]
            .as_array()
            .unwrap()
            .iter()
            .zip([("utf8/imports", imports), ("utf8/eval", calls)])
        {
            let request = serde_json::json!({ "id": id, "collect": true, "terminal": "violations", "plan": { "chain": chain } });
            let said = link.answer(&request);
            assert_eq!(said["judged"], true, "{said}");
            assert_as_stock(&said["terminal"]["result"], case, &root, true, &said);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
