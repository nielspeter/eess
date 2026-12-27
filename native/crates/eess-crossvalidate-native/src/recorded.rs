//! `eess-ts check|baseline <rule file>…` over a rule file of cross-dialect rules, recorded as data
//! (`spec.rules.ts`, the `check:spec` gate, and its non-vacuity fixture `bad-spec.rules.ts`):
//!
//!   eess-crossvalidate-native rules check [--format f] [--baseline file] [--changed] [--base b] <plan>…
//!   eess-crossvalidate-native rules baseline [--output file] <plan>…
//!
//! A plan is what the eess-ts stand-in records of one rule file: `{ file, rules: [{ id, plan }] }`.
//! The rules judged here are the kernel's `correspondence(…).should().beComplete()` over eess-md
//! `rows(…).select()`, a plain `{ elements, label, identify }` and crossvalidate's `files()`;
//! eess-md's `rows(…).should().satisfy(<condition>)`; and `links(…).that().areInternal()
//! .satisfy(<predicate>).should().resolve()`. The functions such a rule file writes inline
//! (`identify`, `keyBy`, `suggest`, a condition, a predicate) are recognised by their exact text, as
//! the recorder wrote it; a function that names something of the rule file's own (`bare`,
//! `adrNumber`, `versionByName`) is recognised only when that name's one declaration in the rule
//! file is a text this engine knows and nothing else assigns it. Any other text, shape or step is
//! declined (exit 2, nothing on stdout): never judged by a stale copy.
use std::collections::HashMap;

use regex::Regex;
use serde_json::Value;

use eess_kernel::collect_result::{CollectResult, Evidence, with_source_empty};
use eess_kernel::jsre::why_refused;
use eess_kernel::report::OutputFormat;
use eess_kernel::terminal::{self, TerminalRule};
use eess_kernel::words::TYPESCRIPT;
use eess_kernel::{Session, Violation};

use crate::corr::{Direction, Item, Side};
use crate::md;
use crate::re::{Name, Re};

type R<T> = Result<T, String>;

// ---------- the functions this engine knows by their text ----------

/// A function the rule file wrote, as this engine reads it.
enum Known {
    /// `(r) => ({ name: bare(r.get('<role>')), file: r.doc.relPath, line: r.line })`
    RowIdentify(String),
    /// `(r) => bare(r.get('<role>'))`
    RowKey(String),
    /// `(p) => ({ name: p.name })`
    PlainName,
    /// `(p) => ({ name: p.name, file: `${p.dir}/package.json`, line: 1 })`
    PlainNameAtManifest,
    /// `(p) => p.<prop>`
    Prop(String),
    /// `(f) => ({ name: adrNumber(f.path), file: f.path, line: 1 })`
    AdrFileIdentify,
    /// `(f) => adrNumber(f.path)`
    AdrFileKey,
    /// `(info) => `…${info.name}…``: the template, split at each `${info.name}`.
    Suggest(Vec<String>),
    /// `spec.rules.ts`'s `statusMatchesVersion.evaluate`
    StatusMatchesVersion,
    /// `(l) => /<pattern>/<flags>.test(l.url)`
    UrlTest(Re),
}

/// The text of `statusMatchesVersion.evaluate` (spec.rules.ts), as Node's type stripping gives it.
const STATUS_MATCHES_VERSION: &str = "(rowsIn, ctx) =>\n    rowsIn.flatMap((row)                  => {\n      const name = bare(row.get('pkg'))\n      const version = versionByName.get(name)\n      if (version === undefined) return [] // unknown name \u{2192} the correspondence above reports it\n      const [major, minor] = version.split('.')\n      const wanted = `${major}.${minor}`\n      const status = row.get('status')\n      if (status.includes(wanted)) return []\n      return [\n        {\n          rule: ctx.rule,\n          ruleId: ctx.ruleId,\n          element: name,\n          file: row.doc.file,\n          line: row.line,\n          message: `README Status \"${status}\" does not match ${name}@${version} (expected to contain \"${wanted}\")`,\n          suggestion: `update the Status cell for ${name} to reflect ${wanted}.x`,\n        },\n      ]\n    })";

/// What each name of the rule file's own a known function uses may be declared as, verbatim.
const DECLARATIONS: [(&str, &[&str]); 7] = [
    (
        "bare",
        &[
            "function bare(cell: string): string {\n  return cell.replace(/`/g, '').trim()\n}",
            "const bare = (s: string): string => s.replace(/`/g, '').trim()",
        ],
    ),
    (
        "adrNumber",
        &["function adrNumber(p: string): string {\n  return /(\\d+)-/.exec(p)?.[1] ?? ''\n}"],
    ),
    (
        "versionByName",
        &["const versionByName = new Map(workspace.map((p) => [p.name, p.version]))"],
    ),
    ("workspace", &["const workspace = readWorkspacePackages()"]),
    (
        "readWorkspacePackages",
        &[
            "function readWorkspacePackages(): WorkspacePackage[] {\n  const out: WorkspacePackage[] = []\n  for (const entry of fs.readdirSync('packages', { withFileTypes: true })) {\n    if (!entry.isDirectory()) continue\n    const dir = path.posix.join('packages', entry.name)\n    const parsed: unknown = JSON.parse(fs.readFileSync(path.join(dir, 'package.json'), 'utf8'))\n    if (\n      parsed !== null &&\n      typeof parsed === 'object' &&\n      'name' in parsed &&\n      'version' in parsed &&\n      typeof parsed.name === 'string' &&\n      typeof parsed.version === 'string'\n    ) {\n      out.push({ name: parsed.name, version: parsed.version, dir })\n    }\n  }\n  return out\n}",
        ],
    ),
    ("fs", &["import fs from 'node:fs'"]),
    ("path", &["import path from 'node:path'"]),
];

/// The function `text` is, and the names of the rule file's own it reads.
fn known(text: &str) -> Option<(Known, &'static [&'static str])> {
    let caps = |pattern: &str| {
        #[expect(
            clippy::expect_used,
            reason = "called only with the constant patterns below, which compile"
        )]
        Regex::new(pattern)
            .expect("pattern")
            .captures(text)
            .map(|c| c.get(1).map_or(String::new(), |m| m.as_str().to_string()))
    };
    if let Some(role) = caps(
        r"^\(r\) => \(\{ name: bare\(r\.get\('([A-Za-z_$][\w$]*)'\)\), file: r\.doc\.relPath, line: r\.line \}\)$",
    ) {
        return Some((Known::RowIdentify(role), &["bare"]));
    }
    if let Some(role) = caps(r"^\(r\) => bare\(r\.get\('([A-Za-z_$][\w$]*)'\)\)$") {
        return Some((Known::RowKey(role), &["bare"]));
    }
    if let Some(prop) = caps(r"^\(p\) => p\.([A-Za-z_$][\w$]*)$") {
        return Some((Known::Prop(prop), &[]));
    }
    if let Some(body) = caps(r"^\(info\) => `([^`\\]*)`$") {
        let parts: Vec<String> = body.split("${info.name}").map(str::to_string).collect();
        if parts.iter().any(|p| p.contains("${")) {
            return None;
        }
        return Some((Known::Suggest(parts), &[]));
    }
    #[expect(clippy::expect_used, reason = "a constant pattern that compiles")]
    let url_test = Regex::new(r"^\(l\) => /(.+)/([dimsuv]*)\.test\(l\.url\)$").expect("pattern");
    if let Some(c) = url_test.captures(text) {
        return Some((Known::UrlTest(Re::new(&c[1], &c[2]).ok()?), &[]));
    }
    match text {
        "(p) => ({ name: p.name })" => Some((Known::PlainName, &[])),
        "(p) => ({ name: p.name, file: `${p.dir}/package.json`, line: 1 })" => {
            Some((Known::PlainNameAtManifest, &[]))
        }
        "(f) => ({ name: adrNumber(f.path), file: f.path, line: 1 })" => {
            Some((Known::AdrFileIdentify, &["adrNumber"]))
        }
        "(f) => adrNumber(f.path)" => Some((Known::AdrFileKey, &["adrNumber"])),
        STATUS_MATCHES_VERSION => Some((
            Known::StatusMatchesVersion,
            &[
                "bare",
                "versionByName",
                "workspace",
                "readWorkspacePackages",
                "fs",
                "path",
            ],
        )),
        _ => None,
    }
}

/// Every name in `names` has one declaration in the rule file, a text this engine knows, and is
/// assigned or mutated nowhere else in it.
fn verify_names(rule_file: &str, names: &[&str]) -> R<()> {
    for name in names {
        #[expect(
            clippy::expect_used,
            reason = "the names come from known(), whose lists name only DECLARATIONS entries"
        )]
        let accepted = DECLARATIONS
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| *d)
            .expect("a declared name");
        let found: Vec<&&str> = accepted
            .iter()
            .filter(|d| {
                rule_file
                    .match_indices(**d)
                    .any(|(i, _)| i == 0 || rule_file.as_bytes()[i - 1] == b'\n')
            })
            .collect();
        let [decl] = found.as_slice() else {
            return Err(format!(
                "`{name}` is not declared in the rule file as a text this engine knows"
            ));
        };
        if rule_file.matches(**decl).count() != 1 {
            return Err(format!("`{name}`'s declaration is written more than once"));
        }
        let n = regex::escape(name);
        let declarations = Regex::new(&format!(r"(?m)^[ \t]*(?:export[ \t]+)?(?:async[ \t]+)?(?:function\*?|const|let|var|class)[ \t]+{n}\b")).map_err(|e| e.to_string())?.find_iter(rule_file).count()
            + Regex::new(&format!(r"(?m)^[ \t]*import\b[^\n]*\b{n}\b")).map_err(|e| e.to_string())?.find_iter(rule_file).count()
            + Regex::new(&format!(r"(?m)^[ \t]*(?:const|let|var)[ \t]*[\[{{][^\n]*\b{n}\b")).map_err(|e| e.to_string())?.find_iter(rule_file).count();
        if declarations != 1 {
            return Err(format!(
                "`{name}` is bound {declarations} times in the rule file"
            ));
        }
        let rest = rule_file.replacen(**decl, "", 1);
        let assigned = Regex::new(&format!(
            r"\b{n}[ \t]*(?:\[[^\]\n]*\][ \t]*)?(?:[-+*/%&|^]|\*\*|\?\?|&&|\|\|)?=[^=>]"
        ))
        .map_err(|e| e.to_string())?
        .is_match(&rest);
        let mutated = Regex::new(&format!(r"\b{n}\s*\.\s*(?:push|pop|shift|unshift|splice|sort|reverse|fill|copyWithin|set|delete|clear)\s*\(")).map_err(|e| e.to_string())?.is_match(&rest);
        if assigned || mutated {
            return Err(format!(
                "`{name}` is {} elsewhere in the rule file",
                if assigned { "assigned" } else { "changed" }
            ));
        }
    }
    Ok(())
}

/// The function recorded at `value` (`{ opaque: 'function', source }`, or a member of an object
/// with functions), recognised, its names checked against the rule file.
fn function(value: Option<&Value>, what: &str, rule_file: &str) -> R<Known> {
    let text = value
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{what}: no function text was recorded"))?;
    let (k, names) = known(text)
        .ok_or_else(|| format!("{what} is a function whose text this engine does not know"))?;
    verify_names(rule_file, names).map_err(|e| format!("{what}: {e}"))?;
    Ok(k)
}

// ---------- reading a recording ----------

fn steps(value: &Value) -> Option<&Vec<Value>> {
    value.get("chain").and_then(Value::as_array)
}
fn name(step: &Value) -> &str {
    step["name"].as_str().unwrap_or_default()
}
fn args(step: &Value) -> &[Value] {
    step["args"].as_array().map_or(&[], Vec::as_slice)
}
/// An object with functions: (its function texts, its data members).
fn with_functions(value: &Value) -> Option<(&Value, &Value)> {
    (value["opaque"] == "object with functions").then(|| (&value["sources"], &value["data"]))
}
fn regex_of(value: &Value) -> R<Re> {
    match (value["regex"].as_str(), value["flags"].as_str()) {
        (Some(source), Some(flags)) if !flags.contains(['g', 'y']) => Ok(Re::new(source, flags)?),
        _ => Err("a pattern that is not a recorded regular expression without g or y".into()),
    }
}

/// `corpus({ roots })`, as recorded.
fn corpus_roots(value: &Value) -> R<Vec<String>> {
    let s = steps(value)
        .filter(|s| {
            s.len() == 1 && name(&s[0]) == "corpus" && s[0]["from"] == "@nielspeter/eess-md"
        })
        .ok_or("a corpus that is not `corpus({ roots })`")?;
    let options = args(&s[0])
        .first()
        .and_then(Value::as_object)
        .ok_or("corpus() with no options")?;
    if options.keys().any(|k| k != "roots") || args(&s[0]).len() != 1 {
        return Err("corpus() options other than `roots`".into());
    }
    options
        .get("roots")
        .and_then(Value::as_array)
        .and_then(|r| {
            r.iter()
                .map(|x| x.as_str().map(str::to_string))
                .collect::<Option<Vec<_>>>()
        })
        .ok_or_else(|| "corpus roots that are not strings".to_string())
}

/// `rows(corpus, { section?, columns })`
struct RowsSpec {
    roots: Vec<String>,
    section: Option<Name>,
    columns: Vec<(String, Re)>,
}

fn rows_spec(step: &Value) -> R<RowsSpec> {
    let a = args(step);
    if a.len() != 2 {
        return Err("rows() with other than two arguments".into());
    }
    let roots = corpus_roots(&a[0])?;
    let o = a[1]
        .as_object()
        .ok_or("rows() options that are not an object")?;
    if o.keys().any(|k| k != "section" && k != "columns") {
        return Err("rows() options other than section and columns".into());
    }
    let section = match o.get("section") {
        None => None,
        Some(Value::String(s)) => Some(Name::Exact(s.clone())),
        Some(v) => Some(Name::Pattern(regex_of(v)?)),
    };
    let columns = o
        .get("columns")
        .and_then(Value::as_object)
        .ok_or("rows() with no columns")?
        .iter()
        .map(|(role, v)| Ok((role.clone(), regex_of(v)?)))
        .collect::<R<Vec<_>>>()?;
    Ok(RowsSpec {
        roots,
        section,
        columns,
    })
}

struct Row {
    doc: usize,
    cells: Vec<String>,
    line: u64,
    index: HashMap<String, Option<usize>>,
}

impl Row {
    /// `row.get(role)`: the cell of the role's column, `''` when it has none.
    fn get(&self, role: &str) -> &str {
        match self.index.get(role) {
            Some(Some(i)) => self.cells.get(*i).map_or("", String::as_str),
            _ => "",
        }
    }
}

/// `matchTableRows` over every document of the corpus.
fn rows_of(c: &md::Corpus, spec: &RowsSpec) -> Vec<Row> {
    let mut out = Vec::new();
    for (d, doc) in c.docs.iter().enumerate() {
        for table in &doc.m().tables {
            let in_section = spec
                .section
                .as_ref()
                .is_none_or(|s| table.section_path.iter().any(|h| s.matches(h)));
            let has = spec
                .columns
                .iter()
                .all(|(_, re)| table.header.iter().any(|h| re.test_str(h)));
            if !in_section || !has {
                continue;
            }
            let index: HashMap<String, Option<usize>> = spec
                .columns
                .iter()
                .map(|(role, re)| {
                    (
                        role.clone(),
                        table.header.iter().position(|h| re.test_str(h)),
                    )
                })
                .collect();
            for (i, cells) in table.rows.iter().enumerate() {
                out.push(Row {
                    doc: d,
                    cells: cells.iter().map(ToString::to_string).collect(),
                    line: table.row_lines.get(i).copied().unwrap_or(table.line),
                    index: index.clone(),
                });
            }
        }
    }
    out
}

/// `bare(cell)`: `cell.replace(/`/g, '').trim()`
fn bare(cell: &str) -> String {
    cell.replace('`', "")
        .trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .to_string()
}

/// `adrNumber(p)`: `/(\d+)-/.exec(p)?.[1] ?? ''`
fn adr_number(p: &str) -> String {
    #[expect(clippy::expect_used, reason = "a constant pattern that compiles")]
    Regex::new(r"([0-9]+)-")
        .expect("pattern")
        .captures(p)
        .map_or(String::new(), |c| c[1].to_string())
}

/// `readWorkspacePackages()`: each `packages/<dir>/package.json` with a string name and version, in
/// the order Node's `readdirSync` gives (sorted by bytes). `Err`: what it would throw.
fn workspace_packages() -> R<Vec<(String, String, String)>> {
    let mut names: Vec<(String, bool)> = std::fs::read_dir("packages")
        .map_err(|e| format!("readWorkspacePackages() would throw: {e}"))?
        .flatten()
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                e.file_type().is_ok_and(|t| t.is_dir()),
            )
        })
        .collect();
    names.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    let mut out = Vec::new();
    for (entry, is_dir) in names {
        if !is_dir {
            continue;
        }
        let dir = format!("packages/{entry}");
        let text = std::fs::read_to_string(format!("{dir}/package.json"))
            .map_err(|e| format!("readWorkspacePackages() would throw: {e}"))?;
        let parsed: Value = serde_json::from_str(&text)
            .map_err(|e| format!("readWorkspacePackages() would throw: {e}"))?;
        if let (Some(n), Some(v)) = (
            parsed.get("name").and_then(Value::as_str),
            parsed.get("version").and_then(Value::as_str),
        ) {
            out.push((n.to_string(), v.to_string(), dir));
        }
    }
    Ok(out)
}

// ---------- the rules ----------

enum SideSpec {
    /// `rows(…).select({ label, identify })`
    Rows {
        spec: RowsSpec,
        label: String,
        identify: Known,
    },
    /// `{ elements, label, identify }`
    Plain {
        elements: Vec<Value>,
        label: String,
        identify: Known,
        source_empty: bool,
    },
    /// `files({ glob, label, identify })`
    Files {
        globs: Vec<String>,
        label: String,
        identify: Known,
    },
}

enum Rule {
    Correspondence {
        left: Box<SideSpec>,
        right: Box<SideSpec>,
        keys: Option<(Known, Known)>,
        suggest: Box<(Option<Known>, Option<Known>)>,
        direction: Direction,
        id: String,
        because: Option<String>,
    },
    RowsSatisfy {
        spec: RowsSpec,
        description: String,
        condition: Known,
        id: String,
        because: Option<String>,
    },
    LinksResolve {
        roots: Vec<String>,
        predicate: (String, Known),
        id: String,
        because: Option<String>,
    },
}

/// `.because(x)` and `.rule({ id })`: the id and the reason.
fn tail(steps: &[Value]) -> R<(String, Option<String>)> {
    let mut because = None;
    let mut id = None;
    for step in steps {
        match name(step) {
            "because" => {
                because = Some(
                    args(step)
                        .first()
                        .and_then(Value::as_str)
                        .ok_or("because() without a string")?
                        .to_string(),
                )
            }
            "rule" => {
                let o = args(step)
                    .first()
                    .and_then(Value::as_object)
                    .ok_or("rule() without an object")?;
                if o.keys().any(|k| k != "id") {
                    return Err("rule() metadata other than an id".into());
                }
                id = Some(
                    o.get("id")
                        .and_then(Value::as_str)
                        .ok_or("rule() with an id that is not a string")?
                        .to_string(),
                );
            }
            other => return Err(format!("the step .{other}() is not judged here")),
        }
    }
    Ok((id.ok_or("a rule with no id")?, because))
}

fn side(value: &Value, rule_file: &str, which: &str) -> R<SideSpec> {
    if let Some(s) = steps(value) {
        return match s.as_slice() {
            [rows, select]
                if name(rows) == "rows"
                    && rows["from"] == "@nielspeter/eess-md"
                    && name(select) == "select" =>
            {
                let spec = rows_spec(rows)?;
                let (sources, data) = args(select)
                    .first()
                    .and_then(with_functions)
                    .ok_or("select() without { label, identify }")?;
                let label = data["label"]
                    .as_str()
                    .ok_or("select() with no label")?
                    .to_string();
                if data.as_object().is_some_and(|o| o.len() != 1)
                    || sources.as_object().is_some_and(|o| o.len() != 1)
                {
                    return Err("select() options other than label and identify".into());
                }
                let identify = function(
                    sources.get("identify"),
                    &format!("the {which} side's identify"),
                    rule_file,
                )?;
                matches!(identify, Known::RowIdentify(_))
                    .then_some(())
                    .ok_or("a row identify of another shape")?;
                Ok(SideSpec::Rows {
                    spec,
                    label,
                    identify,
                })
            }
            [files]
                if name(files) == "files"
                    && files["from"] == "@nielspeter/eess-crossvalidate/files" =>
            {
                let (sources, data) = args(files)
                    .first()
                    .and_then(with_functions)
                    .ok_or("files() without { glob, label, identify }")?;
                if data
                    .as_object()
                    .is_some_and(|o| o.keys().any(|k| k != "glob" && k != "label"))
                {
                    return Err("files() options other than glob, label and identify".into());
                }
                let globs = match &data["glob"] {
                    Value::String(g) => vec![g.clone()],
                    Value::Array(gs) => gs
                        .iter()
                        .map(|g| g.as_str().map(str::to_string))
                        .collect::<Option<Vec<_>>>()
                        .ok_or("a files() glob that is not a string")?,
                    _ => return Err("files() with no glob".into()),
                };
                let label = data["label"]
                    .as_str()
                    .ok_or("files() with no label")?
                    .to_string();
                let identify = function(
                    sources.get("identify"),
                    &format!("the {which} side's identify"),
                    rule_file,
                )?;
                matches!(identify, Known::AdrFileIdentify)
                    .then_some(())
                    .ok_or("a files() identify of another shape")?;
                Ok(SideSpec::Files {
                    globs,
                    label,
                    identify,
                })
            }
            _ => Err(format!(
                "the {which} side is a selection this engine does not read"
            )),
        };
    }
    let (sources, data) =
        with_functions(value).ok_or_else(|| format!("the {which} side is not a selection"))?;
    if data.as_object().is_some_and(|o| {
        o.keys()
            .any(|k| k != "elements" && k != "label" && k != "sourceEmpty")
    }) || sources.as_object().is_some_and(|o| o.len() != 1)
    {
        return Err(format!(
            "the {which} side carries members other than elements, label and identify"
        ));
    }
    let elements = data["elements"]
        .as_array()
        .ok_or_else(|| format!("the {which} side's elements are not recorded data"))?
        .clone();
    let label = data["label"]
        .as_str()
        .ok_or_else(|| format!("the {which} side has no label"))?
        .to_string();
    let identify = function(
        sources.get("identify"),
        &format!("the {which} side's identify"),
        rule_file,
    )?;
    matches!(identify, Known::PlainName | Known::PlainNameAtManifest)
        .then_some(())
        .ok_or("an identify of another shape")?;
    Ok(SideSpec::Plain {
        elements,
        label,
        identify,
        source_empty: data["sourceEmpty"] == true,
    })
}

fn rule_of(plan: &Value, rule_file: &str) -> R<Rule> {
    let s = steps(plan).ok_or("not a recorded rule")?;
    let head = s.first().ok_or("a recorded rule with no calls")?;
    match (name(head), head["from"].as_str()) {
        ("correspondence", Some("@nielspeter/eess")) => {
            let o = args(head)
                .first()
                .and_then(Value::as_object)
                .filter(|_| args(head).len() == 1)
                .ok_or("correspondence() without one options object")?;
            if o.keys()
                .any(|k| !["left", "right", "keyBy", "suggest"].contains(&k.as_str()))
            {
                return Err(
                    "correspondence() options other than left, right, keyBy and suggest".into(),
                );
            }
            let none = Value::Null;
            let left = side(o.get("left").unwrap_or(&none), rule_file, "left")?;
            let right = side(o.get("right").unwrap_or(&none), rule_file, "right")?;
            let keys = match o.get("keyBy") {
                None => None,
                Some(k) => {
                    let (sources, _) =
                        with_functions(k).ok_or("a keyBy that is not { left, right }")?;
                    if sources
                        .as_object()
                        .is_some_and(|o| o.keys().any(|k| k != "left" && k != "right"))
                    {
                        return Err("a keyBy that is not { left, right }".into());
                    }
                    Some((
                        function(sources.get("left"), "keyBy.left", rule_file)?,
                        function(sources.get("right"), "keyBy.right", rule_file)?,
                    ))
                }
            };
            let suggest = match o.get("suggest") {
                None => (None, None),
                Some(k) => {
                    let (sources, _) =
                        with_functions(k).ok_or("a suggest that is not { left?, right? }")?;
                    if sources
                        .as_object()
                        .is_some_and(|o| o.keys().any(|k| k != "left" && k != "right"))
                    {
                        return Err("a suggest that is not { left?, right? }".into());
                    }
                    let one = |k: &str| {
                        sources
                            .get(k)
                            .map(|v| function(Some(v), &format!("suggest.{k}"), rule_file))
                            .transpose()
                    };
                    (one("left")?, one("right")?)
                }
            };
            let mut rest = &s[1..];
            let mut direction = None;
            while let Some(step) = rest.first() {
                match name(step) {
                    "should" | "andShould" if args(step).is_empty() => {}
                    "beComplete" if direction.is_none() => {
                        let d = args(step).first().map(|o| &o["direction"]);
                        direction = Some(match d.and_then(Value::as_str) {
                            None if d.is_none_or(Value::is_null) => Direction::Both,
                            Some("both") => Direction::Both,
                            Some("left-to-right") => Direction::LeftToRight,
                            Some("right-to-left") => Direction::RightToLeft,
                            _ => {
                                return Err(
                                    "beComplete() with a direction this engine does not read"
                                        .into(),
                                );
                            }
                        });
                    }
                    _ => break,
                }
                rest = &rest[1..];
            }
            let direction = direction
                .ok_or("a correspondence with no beComplete() (or more than one check)")?;
            let (id, because) = tail(rest)?;
            Ok(Rule::Correspondence {
                left: Box::new(left),
                right: Box::new(right),
                keys,
                suggest: Box::new(suggest),
                direction,
                id,
                because,
            })
        }
        ("rows", Some("@nielspeter/eess-md")) => {
            let spec = rows_spec(head)?;
            let [should, satisfy, rest @ ..] = &s[1..] else {
                return Err("rows() with a chain this engine does not read".into());
            };
            if name(should) != "should" || name(satisfy) != "satisfy" {
                return Err("rows() with a chain other than .should().satisfy(…)".into());
            }
            let (sources, data) = args(satisfy)
                .first()
                .and_then(with_functions)
                .ok_or("satisfy() without a condition object")?;
            if sources.as_object().is_some_and(|o| o.len() != 1)
                || data.as_object().is_some_and(|o| o.len() != 1)
            {
                return Err("a condition with members other than description and evaluate".into());
            }
            let description = data["description"]
                .as_str()
                .ok_or("a condition with no description")?
                .to_string();
            let condition = function(
                sources.get("evaluate"),
                "the condition's evaluate",
                rule_file,
            )?;
            matches!(condition, Known::StatusMatchesVersion)
                .then_some(())
                .ok_or("a condition of another shape")?;
            let (id, because) = tail(rest)?;
            Ok(Rule::RowsSatisfy {
                spec,
                description,
                condition,
                id,
                because,
            })
        }
        ("links", Some("@nielspeter/eess-md")) => {
            let roots = corpus_roots(
                args(head)
                    .first()
                    .filter(|_| args(head).len() == 1)
                    .ok_or("links() with other than one corpus")?,
            )?;
            let [that, internal, satisfy, should, resolve, rest @ ..] = &s[1..] else {
                return Err("links() with a chain this engine does not read".into());
            };
            if name(that) != "that"
                || name(internal) != "areInternal"
                || name(satisfy) != "satisfy"
                || name(should) != "should"
                || name(resolve) != "resolve"
                || !args(resolve).is_empty()
            {
                return Err("links() with a chain other than .that().areInternal().satisfy(…).should().resolve()".into());
            }
            let (sources, data) = args(satisfy)
                .first()
                .and_then(with_functions)
                .ok_or("satisfy() without a predicate object")?;
            if sources.as_object().is_some_and(|o| o.len() != 1)
                || data.as_object().is_some_and(|o| o.len() != 1)
            {
                return Err("a predicate with members other than description and test".into());
            }
            let description = data["description"]
                .as_str()
                .ok_or("a predicate with no description")?
                .to_string();
            let test = function(sources.get("test"), "the predicate's test", rule_file)?;
            matches!(test, Known::UrlTest(_))
                .then_some(())
                .ok_or("a predicate of another shape")?;
            let (id, because) = tail(rest)?;
            Ok(Rule::LinksResolve {
                roots,
                predicate: (description, test),
                id,
                because,
            })
        }
        (other, from) => Err(format!(
            "{other}() from {} is not judged here",
            from.unwrap_or("(nowhere)")
        )),
    }
}

// ---------- judging ----------

#[derive(Default)]
struct Loaded {
    /// The run's working directory, which a corpus and a file selection are read from.
    cwd: String,
    corpora: HashMap<Vec<String>, md::Corpus>,
}

impl Loaded {
    fn corpus(&mut self, roots: &[String]) -> R<&md::Corpus> {
        if !self.corpora.contains_key(roots) {
            let c = md::corpus(roots, None, &[], &self.cwd)
                .map_err(|e| format!("corpus() would throw: {e}"))?;
            self.corpora.insert(roots.to_vec(), c);
        }
        Ok(&self.corpora[roots])
    }
}

fn plain_str(element: &Value, key: &str) -> R<String> {
    element
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("an element whose `{key}` is not a string"))
}

/// One side's items: each element's identity and key.
fn items(s: &SideSpec, key: Option<&Known>, loaded: &mut Loaded) -> R<Side> {
    let side = match s {
        SideSpec::Rows {
            spec,
            label,
            identify,
        } => {
            let c = loaded.corpus(&spec.roots)?;
            let Known::RowIdentify(role) = identify else {
                unreachable!()
            };
            let items = rows_of(c, spec)
                .iter()
                .map(|r| {
                    let name = bare(r.get(role));
                    let key = match key {
                        None => name.clone(),
                        Some(Known::RowKey(k)) => bare(r.get(k)),
                        Some(_) => return Err("a left key of another shape".to_string()),
                    };
                    Ok(Item {
                        key,
                        name,
                        file: Some(c.docs[r.doc].rel.clone()),
                        line: Some(r.line),
                    })
                })
                .collect::<R<Vec<_>>>()?;
            Side {
                label: label.clone(),
                items,
                source_empty: c.docs.is_empty(),
            }
        }
        SideSpec::Plain {
            elements,
            label,
            identify,
            source_empty,
        } => {
            let items = elements
                .iter()
                .map(|e| {
                    let name = plain_str(e, "name")?;
                    let (file, line) = match identify {
                        Known::PlainNameAtManifest => (
                            Some(format!("{}/package.json", plain_str(e, "dir")?)),
                            Some(1),
                        ),
                        _ => (None, None),
                    };
                    let key = match key {
                        None => name.clone(),
                        Some(Known::Prop(p)) => plain_str(e, p)?,
                        Some(_) => return Err("a right key of another shape".to_string()),
                    };
                    Ok(Item {
                        key,
                        name,
                        file,
                        line,
                    })
                })
                .collect::<R<Vec<_>>>()?;
            Side {
                label: label.clone(),
                items,
                source_empty: *source_empty,
            }
        }
        SideSpec::Files { globs, label, .. } => {
            let selected = crate::files::files(globs, None, &[], &loaded.cwd)?;
            let items = selected
                .elements
                .iter()
                .map(|(path, _)| {
                    let name = adr_number(path);
                    let key = match key {
                        None => name.clone(),
                        Some(Known::AdrFileKey) => adr_number(path),
                        Some(_) => return Err("a right key of another shape".to_string()),
                    };
                    Ok(Item {
                        key,
                        name,
                        file: Some(path.clone()),
                        line: Some(1),
                    })
                })
                .collect::<R<Vec<_>>>()?;
            Side {
                label: label.clone(),
                items,
                source_empty: selected.source_empty,
            }
        }
    };
    Ok(side)
}

fn suggestion(known: Option<&Known>, name: &str) -> Option<String> {
    match known {
        Some(Known::Suggest(parts)) => Some(parts.join(name)),
        _ => None,
    }
}

fn violation(item: &Item, message: String, id: &str) -> Violation {
    Violation {
        rule: "correspondence".to_string(),
        rule_id: Some(id.to_string()),
        element: item.name.clone(),
        file: item
            .file
            .clone()
            .unwrap_or_else(|| "<selection>".to_string()),
        line: crate::numbers::line(item.line.unwrap_or(0)),
        message,
        ..Violation::default()
    }
}

/// One builder's receipt, as `builder.violations()` returns it.
fn judge(rule: &Rule, loaded: &mut Loaded, session: &mut Session) -> R<CollectResult> {
    match rule {
        Rule::Correspondence {
            left,
            right,
            keys,
            suggest,
            direction,
            id,
            because,
        } => {
            let l = items(left, keys.as_ref().map(|k| &k.0), loaded)?;
            let r = items(right, keys.as_ref().map(|k| &k.1), loaded)?;
            let keys_of = |s: &Side| s.items.iter().map(|i| i.key.clone()).collect::<Vec<_>>();
            let matched = eess_kernel::matching::match_selections(&keys_of(&l), &keys_of(&r));
            let mut out = Vec::new();
            if *direction != Direction::RightToLeft {
                for &i in &matched.left_unmatched {
                    let item = &l.items[i];
                    let extra = suggestion(suggest.0.as_ref(), &item.name)
                        .map_or(String::new(), |s| format!("\n  {s}"));
                    out.push(violation(
                        item,
                        format!(
                            "{} \"{}\" has no matching {}{extra}",
                            l.label, item.name, r.label
                        ),
                        id,
                    ));
                }
                for &i in &matched.left_ambiguous {
                    let item = &l.items[i];
                    out.push(violation(
                        item,
                        format!(
                            "{} \"{}\" matches multiple {}s — the correspondence is ambiguous",
                            l.label, item.name, r.label
                        ),
                        id,
                    ));
                }
            }
            if *direction != Direction::LeftToRight {
                for &i in &matched.right_unmatched {
                    let item = &r.items[i];
                    let extra = suggestion(suggest.1.as_ref(), &item.name)
                        .map_or(String::new(), |s| format!("\n  {s}"));
                    out.push(violation(
                        item,
                        format!(
                            "{} \"{}\" has no matching {}{extra}",
                            r.label, item.name, l.label
                        ),
                        id,
                    ));
                }
            }
            let examined = (if *direction == Direction::RightToLeft {
                0
            } else {
                l.items.len()
            }) + (if *direction == Direction::LeftToRight {
                0
            } else {
                r.items.len()
            });
            let collected = with_source_empty(
                l.source_empty || r.source_empty,
                CollectResult::new(out, Evidence::examined(crate::numbers::count(examined))),
            );
            let terminal_rule = TerminalRule {
                description: id.clone(),
                id: Some(id.clone()),
                reason: because.clone(),
                asserts_cardinality: true,
                ..TerminalRule::default()
            };
            Ok(terminal::violations(session, &terminal_rule, collected))
        }
        Rule::RowsSatisfy {
            spec,
            description,
            condition,
            id,
            because,
        } => {
            let Known::StatusMatchesVersion = condition else {
                unreachable!()
            };
            let rule_text = format!("should {description}");
            let c = loaded.corpus(&spec.roots)?;
            // With no predicate, nothing can be undecided, and neither a selector fault nor a dead
            // glob is diagnosed (both read the predicates' globs): a rule over no row is the
            // terminal's zero-examined finding, or the source-empty one.
            let rows = rows_of(c, spec);
            let mut version_by_name: HashMap<String, String> = HashMap::new();
            for (n, v, _) in workspace_packages()? {
                version_by_name.insert(n, v);
            }
            let mut out = Vec::new();
            for row in &rows {
                let name = bare(row.get("pkg"));
                let Some(version) = version_by_name.get(&name) else {
                    continue;
                };
                let mut parts = version.split('.');
                let (major, minor) = (
                    parts.next().unwrap_or_default(),
                    parts.next().unwrap_or("undefined"),
                );
                let wanted = format!("{major}.{minor}");
                let status = row.get("status");
                if status.contains(&wanted) {
                    continue;
                }
                out.push(Violation {
                    rule: rule_text.clone(),
                    rule_id: Some(id.clone()),
                    element: name.clone(),
                    file: c.docs[row.doc].file.clone(),
                    line: crate::numbers::line(row.line),
                    message: format!("README Status \"{status}\" does not match {name}@{version} (expected to contain \"{wanted}\")"),
                    suggestion: Some(format!("update the Status cell for {name} to reflect {wanted}.x")),
                    ..Violation::default()
                });
            }
            let collected = CollectResult::new(
                out,
                Evidence {
                    examined: crate::numbers::count(rows.len()),
                    source_empty: rows.is_empty() && c.docs.is_empty(),
                    ..Evidence::default()
                },
            );
            let terminal_rule = TerminalRule {
                description: rule_text,
                id: Some(id.clone()),
                reason: because.clone(),
                asserts_cardinality: false,
                ..TerminalRule::default()
            };
            Ok(terminal::violations(session, &terminal_rule, collected))
        }
        Rule::LinksResolve {
            roots,
            predicate,
            id,
            because,
        } => links_resolve(roots, predicate, id, because.as_deref(), loaded, session),
    }
}

/// `links(c).that().areInternal().satisfy(p).should().resolve()`, the eess-md link walk and
/// resolution of `eess-md-native` with `resolve()`'s defaults.
fn links_resolve(
    roots: &[String],
    predicate: &(String, Known),
    id: &str,
    because: Option<&str>,
    loaded: &mut Loaded,
    session: &mut Session,
) -> R<CollectResult> {
    use eess_md_native::{links, resolve};
    let (description, Known::UrlTest(test)) = predicate else {
        unreachable!()
    };
    let rule_text =
        format!("that are internal and {description} should resolve to an existing file");
    let c = loaded.corpus(roots)?;
    let docs: Vec<links::Doc> = c
        .docs
        .iter()
        .map(|d| {
            links::Doc::new(
                d.rel.clone(),
                d.text.clone(),
                eess_md_native::cmd::corpus::parse_once(&d.text).1,
            )
        })
        .collect();
    let extracted: Vec<links::DocLinks> = docs.iter().map(links::links_of).collect();
    for (doc, x) in docs.iter().zip(&extracted) {
        if x.error.is_some() || !x.unread.is_empty() || !x.one_reading.is_empty() {
            return Err(format!(
                "{} holds a link eess-md reads in more than one way, or not at all; those findings are not ported here",
                doc.rel
            ));
        }
    }
    let items: Vec<resolve::Item> = extracted
        .iter()
        .enumerate()
        .flat_map(|(doc, x)| {
            x.links
                .iter()
                .filter(|l| !l.external && test.test_str(&l.url))
                .map(move |link| resolve::Item { doc, link })
        })
        .collect();
    if items.is_empty() {
        return Err(
            "a links() rule that examines nothing (its selector diagnosis is not ported)".into(),
        );
    }
    let counts: Vec<usize> = extracted.iter().map(|x| x.links.len()).collect();
    let root = std::path::Path::new(&c.root);
    let corpus = resolve::Corpus::new(root, roots, &c.paths, &docs);
    let options = resolve::Options {
        try_extensions: &[],
        try_index: None,
        root_dir: None,
        resolve_directories: false,
        rule: resolve::Rule::GitHub,
    };
    let (_, found) = corpus.evaluate(&docs, &counts, &items, &options, &TYPESCRIPT);
    let root_text = c.root.trim_end_matches('/');
    let mut out = Vec::new();
    for f in &found {
        let v = resolve::finding_json(root_text, &docs, f);
        let text = |k: &str| v[k].as_str().map(str::to_string);
        let rule_id = text("ruleId").unwrap_or_default();
        if rule_id != "corpus/broken-links" {
            return Err(format!(
                "{rule_id} findings of resolve() are not ported here"
            ));
        }
        let line = crate::numbers::line(v["line"].as_u64().unwrap_or(0));
        out.push(Violation {
            rule: rule_text.clone(),
            rule_id: Some(id.to_string()),
            element: text("element").unwrap_or_default(),
            file: text("file").unwrap_or_default(),
            line,
            message: text("message").unwrap_or_default(),
            because: because.map(str::to_string),
            suggestion: text("suggestion"),
            code_frame: docs
                .get(f.doc_index())
                .and_then(|d| eess_kernel::code_frame::code_frame(&d.text, line)),
            bypass_filters: v["bypassFilters"] == true,
            ..Violation::default()
        });
    }
    let collected = CollectResult::new(out, Evidence::examined(crate::numbers::count(items.len())));
    let terminal_rule = TerminalRule {
        description: rule_text,
        id: Some(id.to_string()),
        reason: because.map(str::to_string),
        asserts_cardinality: false,
        ..TerminalRule::default()
    };
    Ok(terminal::violations(session, &terminal_rule, collected))
}

// ---------- the command ----------

enum Entry {
    Rule(Box<Rule>),
    Fixed(CollectResult),
}

fn decline(reasons: &[String]) -> ! {
    eprintln!(
        "eess-crossvalidate-native: {} rule(s) this engine does not judge, so no report is printed:",
        reasons.len()
    );
    for r in reasons {
        eprintln!("  - {r}");
    }
    std::process::exit(2);
}

pub fn run(args: &[String], run: &eess_kernel::Invocation) -> i32 {
    let started = std::time::Instant::now();
    let command = args.first().map(String::as_str).unwrap_or_default();
    if command != "check" && command != "baseline" {
        eprintln!(
            "usage: eess-crossvalidate-native rules check|baseline [--format f] [--baseline file] [--changed] [--base b] [--output file] <plan>…"
        );
        return 2;
    }
    let (mut format, mut baseline, mut changed, mut base, mut output) = (
        None::<String>,
        None::<String>,
        false,
        "main".to_string(),
        "arch-baseline.json".to_string(),
    );
    let mut plans: Vec<&String> = Vec::new();
    let mut rest = args[1..].iter();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--format" => format = rest.next().cloned(),
            "--baseline" => baseline = rest.next().cloned(),
            "--changed" => changed = true,
            "--base" => base = rest.next().cloned().unwrap_or(base),
            "--output" => output = rest.next().cloned().unwrap_or(output),
            "--matchers" => {
                rest.next();
            }
            other if other.starts_with('-') => decline(&[format!("the option {other}")]),
            _ => plans.push(a),
        }
    }
    let format = match format.as_deref().map(|f| OutputFormat::parse(f, run)) {
        Some(None) => {
            eprintln!(
                "Error: --format '{}' is not valid for 'check'. Valid values: terminal, json, github, auto.",
                format.unwrap_or_default()
            );
            return 1;
        }
        Some(Some(f)) => f,
        None => OutputFormat::detect(run),
    };
    if plans.is_empty() {
        eprintln!("{}", eess_kernel::cli::no_rule_files("eess-ts.config.ts"));
        return 1;
    }
    let mut files: Vec<(String, Vec<Entry>)> = Vec::new();
    let mut declined: Vec<String> = Vec::new();
    for plan_file in plans {
        let plan: Value = match std::fs::read_to_string(plan_file)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
        {
            Some(p) => p,
            None => decline(&[format!("{plan_file}: not a plan")]),
        };
        let (given, recorded) = match plan {
            Value::Array(entries) => (None, entries),
            Value::Object(mut o) => (
                o.get("file").and_then(Value::as_str).map(str::to_string),
                o.remove("rules")
                    .and_then(|r| r.as_array().cloned())
                    .unwrap_or_default(),
            ),
            _ => decline(&[format!("{plan_file}: not a plan")]),
        };
        let file = given.unwrap_or_else(|| {
            std::path::Path::new(plan_file.trim_end_matches(".plan.json"))
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        });
        let rule_file = std::fs::read_to_string(&file).unwrap_or_default();
        let mut entries = Vec::new();
        for entry in recorded {
            let id = entry["id"].as_str().unwrap_or("(no id)").to_string();
            let plan = &entry["plan"];
            if plan["chain"].is_null() && plan["opaque"] == "object with functions" {
                match plan["sources"]["violations"]
                    .as_str()
                    .map(|t| eess_kernel::hand_written::receipt(t, Some(&rule_file)))
                {
                    Some(Ok(receipt)) => entries.push(Entry::Fixed(receipt)),
                    Some(Err(why)) => declined.push(format!("{id}: a hand-written builder: {why}")),
                    None => declined.push(format!("{id}: an entry that is not a rule builder")),
                }
                continue;
            }
            match rule_of(plan, &rule_file).map_err(|why| why_refused(plan, &TYPESCRIPT, why)) {
                Ok(rule) => entries.push(Entry::Rule(Box::new(rule))),
                Err(why) => declined.push(format!("{id}: {why}")),
            }
        }
        files.push((file, entries));
    }
    if !declined.is_empty() {
        decline(&declined);
    }
    // Judge every rule before anything is written: a rule found not judgeable now still prints nothing.
    let mut session = Session::for_invocation(run);
    let mut loaded = Loaded {
        cwd: run.cwd.clone(),
        ..Loaded::default()
    };
    let mut receipts: Vec<(String, Vec<CollectResult>)> = Vec::new();
    for (file, entries) in &files {
        let mut out = Vec::new();
        for e in entries {
            match e {
                Entry::Fixed(r) => out.push(r.clone()),
                Entry::Rule(rule) => match judge(rule, &mut loaded, &mut session) {
                    Ok(r) => out.push(r),
                    Err(why) => declined.push(why),
                },
            }
        }
        receipts.push((file.clone(), out));
    }
    if !declined.is_empty() {
        decline(&declined);
    }
    let code = if command == "baseline" {
        eess_kernel::cli::run_baseline(&mut session, "eess-ts", receipts, &output)
    } else {
        match eess_kernel::cli::Check::begin(
            &mut session,
            "eess-ts",
            format,
            baseline.as_deref(),
            changed.then_some(base.as_str()),
        ) {
            Err(error) => {
                session.flush();
                eprintln!("{error}");
                return 1;
            }
            Ok(mut check) => {
                for (file, builders) in receipts {
                    check.rule_file(&mut session, &file, builders);
                }
                check.finish(&mut session, started.elapsed().as_millis())
            }
        }
    };
    session.flush();
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A recording with a call left out is declined by its reason; these used to index a missing
    /// call or option and abort (finding 5002).
    #[test]
    fn a_recording_missing_a_call_or_an_option_is_declined() {
        let corpus = |o: Value| json!({ "chain": [{ "name": "corpus", "from": "@nielspeter/eess-md", "args": [o] }] });
        assert!(corpus_roots(&corpus(json!({}))).is_err(), "corpus({{}})");
        assert!(
            rule_of(&json!({ "chain": [] }), "x.rules.ts").is_err(),
            "no calls"
        );
        let correspondence = |o: Value| json!({ "chain": [{ "name": "correspondence", "from": "@nielspeter/eess", "args": [o] }] });
        assert!(
            rule_of(&correspondence(json!({})), "x.rules.ts").is_err(),
            "no sides"
        );
        assert!(
            tail(&[json!({ "name": "rule", "args": [{}] })]).is_err(),
            "rule({{}}) names no id"
        );
    }
}
