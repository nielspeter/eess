//! The three bindings that read a diagram: `mermaid-ts.ts`, `md-mermaid.ts`, `md-mermaid-er.ts`.
//! The diagram model is eess-mermaid-native's, copied into `mermaid-native/`.
use eess_kernel::collect_result::{CollectResult, with_source_empty};
use eess_kernel::glob::Glob;
use eess_kernel::js;
use eess_kernel::notes::Looked;
use eess_kernel::{Session, Violation};

use crate::preset::{
    PresetOptions, VIOLATIONS_FOR, WITH_SUGGESTION, finish_preset, receipt, shaped,
};
use eess_mermaid_native::{kind, model};
use serde_json::{Value, json};

use crate::corr::{self, Direction, Item, Side};
use crate::md::{Corpus, Doc};
use crate::model::Code;
use crate::re::{Re, units};
use crate::ts::Project;

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}
/// `/^\s*<header>\b/`
fn headed(text: &str, header: &str) -> bool {
    text.trim_start_matches(js::is_space)
        .strip_prefix(header)
        .is_some_and(|rest| !rest.chars().next().is_some_and(word))
}

/// `new MermaidParseError(errors).message`
fn parse_failed(errors: &[String]) -> String {
    format!("eess-mermaid parse failed:\n{}", errors.join("\n"))
}

/// eess-mermaid's `diagram(input)` and `classes(d)`: the class names, or the thrown error's message.
/// The input is a path when it does not start as a class diagram and names a file that exists, read
/// from the working directory `cwd`.
pub fn diagram_classes(input: &str, cwd: &str) -> Result<Vec<String>, String> {
    let path = std::path::Path::new(cwd).join(input);
    let source = if !headed(input, "classDiagram") && path.exists() {
        js::read_utf8(&path.to_string_lossy()).map_err(|e| e.to_string())?
    } else {
        input.to_string()
    };
    let parsed = model::parse_class(&source).map_err(|errors| parse_failed(&errors))?;
    Ok(model::collect_classes(&parsed)
        .into_iter()
        .map(|c| c.name)
        .collect())
}

fn ts_side(project: &Project, scope: &str, carry_source_empty: bool) -> Result<Side, String> {
    Ok(Side {
        label: "TS class".to_string(),
        items: project
            .classes_in_folder(scope)?
            .into_iter()
            .map(|c| Item {
                key: c.name.clone(),
                name: c.name,
                file: Some(c.file),
                line: Some(c.line),
            })
            .collect(),
        source_empty: carry_source_empty && project.loaded_nothing(),
    })
}

const BECAUSE: &str = "the diagram and the code must agree on which classes exist";

/// `diagramMatchesCode(diagram, project, { scope, completeness })`
pub fn diagram_matches_code(
    classes: &[String],
    project: &Project,
    scope: Option<&str>,
    completeness: Option<&str>,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    let left = Side {
        label: "diagram class".to_string(),
        items: classes
            .iter()
            .map(|n| Item {
                key: n.clone(),
                name: n.clone(),
                file: None,
                line: None,
            })
            .collect(),
        source_empty: false,
    };
    let right = ts_side(project, scope.unwrap_or("**/src/**"), true)?;
    let found = corr::violations(
        &left,
        &right,
        Direction::of(completeness, Direction::Both),
        "crossval/diagram-completeness",
        Some(BECAUSE),
        None,
        None,
        io,
    );
    let mut preset = options.clone();
    if preset.reason.is_none() {
        preset.reason = Some(BECAUSE.to_string());
    }
    finish_preset(found, &preset, io)
}

/// `isMermaidTag` (`mermaid-tag.ts`): eess-md's one comparison of a fence's tag, asked for Mermaid
/// (ADR-019 C3).
fn is_mermaid_tag(lang: Option<&str>) -> bool {
    eess_md_native::code_blocks_rule::tag_is_language(lang, "mermaid")
}

fn foreign_header() -> &'static Re {
    static RE: std::sync::OnceLock<Re> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        Re::fixed(r"^(?:sequenceDiagram|flowchart|graph|stateDiagram(?:-v2)?|erDiagram|gantt|journey|pie|gitGraph|mindmap|timeline|quadrantChart|requirementDiagram|sankey(?:-beta)?|xychart(?:-beta)?|block(?:-beta)?|packet(?:-beta)?|kanban|architecture(?:-beta)?|radar(?:-beta)?|treemap(?:-beta)?|zenuml|info|C4(?:Context|Container|Component|Dynamic|Deployment))\b", "")
    })
}

/// `classDiagramBlocks`
fn class_diagram_blocks(doc: &Doc) -> Vec<&Code> {
    doc.m()
        .code_blocks
        .iter()
        .filter(|b| {
            is_mermaid_tag(b.lang.as_deref())
                && !foreign_header().test(&units(&kind::diagram_kind(&b.value)))
        })
        .collect()
}

const GRAMMAR_GAP: &str = "This is either a syntax error in the document or valid Mermaid that eess-mermaid does not model yet; eess cannot tell which without Mermaid's own parser.";
fn grammar_gap_remedy(exclude: &str) -> String {
    format!(
        "Check this fence in the Mermaid Live Editor (https://mermaid.live); in Node, mermaid.parse needs a DOM such as jsdom and fails without one. If Mermaid reports a parse error, fix the syntax. If Mermaid accepts it, keep the fence and report the construct at https://github.com/nielspeter/eess/issues; this finding stays until eess-mermaid models it, and no eess-exclude comment silences it yet. To be green meanwhile, move only this fence into a document of its own and leave that document out ({exclude}), so the document's other diagrams are still checked; put it back once the construct is modelled."
    )
}
/// `asClause`
fn as_clause(detail: &str) -> &str {
    detail.trim_end_matches(|c: char| js::is_space(c) || c == '.' || c == ':')
}
/// The second line of the thrown error's message: the first line of its first error.
fn detail_of(errors: &[String]) -> String {
    let message = parse_failed(errors);
    let mut lines = message.split('\n');
    let first = lines.next().unwrap_or_default();
    lines.next().unwrap_or(first).to_string()
}

/// The rule of the embedded diagrams in words, and its id.
const EMBEDDED: (&str, Option<&str>) = (
    "embedded diagrams should parse as Mermaid",
    Some("crossval/embedded-diagram"),
);

/// `embeddedDiagramsMatchCode(corpus, project, { scope, completeness })`
pub fn embedded_diagrams_match_code(
    corpus: &Corpus,
    project: &Project,
    scope: Option<&str>,
    completeness: Option<&str>,
    options: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    let direction = Direction::of(completeness, Direction::LeftToRight);
    let right = ts_side(project, scope.unwrap_or("**/src/**"), false)?;
    let mut violations: Vec<Violation> = Vec::new();
    let mut examined = 0;
    for doc in &corpus.docs {
        for block in class_diagram_blocks(doc) {
            examined += 1;
            let parsed = match model::parse_class(&block.value) {
                Ok(parsed) => parsed,
                Err(errors) => {
                    let declared = kind::diagram_kind(&block.value);
                    let named = if declared.is_empty() {
                        "diagram"
                    } else {
                        declared.as_str()
                    };
                    let unmodelled = named
                        .strip_prefix("classDiagram-v2")
                        .is_some_and(|rest| !rest.chars().next().is_some_and(word));
                    violations.push(shaped(Violation {
                        rule: "embedded diagrams should parse as Mermaid".to_string(),
                        rule_id: Some("crossval/embedded-diagram".to_string()),
                        element: doc.rel.clone(),
                        file: doc.file.clone(),
                        line: crate::numbers::line(block.line),
                        message: format!(
                            "embedded {named} does not parse with eess-mermaid's class-diagram grammar: {}. {}",
                            as_clause(&detail_of(&errors)),
                            if unmodelled { "This is legal Mermaid that eess-mermaid does not model yet, not a syntax error in your document." } else { GRAMMAR_GAP }
                        ),
                        because: Some("A diagram that cannot be parsed cannot be compared against code, so it silently stops constraining it.".to_string()),
                        suggestion: Some(if unmodelled {
                            "Change the header to `classDiagram`: it is the same language, and eess-mermaid reads it.".to_string()
                        } else {
                            grammar_gap_remedy("ignore it in the corpus you pass to embeddedDiagramsMatchCode")
                        }),
                        ..Violation::default()
                    }, &WITH_SUGGESTION));
                    continue;
                }
            };
            let left = Side {
                label: format!("diagram class (in {})", doc.rel),
                items: model::collect_classes(&parsed)
                    .into_iter()
                    .map(|c| Item {
                        key: c.name.clone(),
                        name: c.name,
                        file: Some(doc.file.clone()),
                        line: Some(block.line),
                    })
                    .collect(),
                source_empty: false,
            };
            violations.extend(
                corr::violations(
                    &left,
                    &right,
                    direction,
                    "crossval/embedded-diagram",
                    None,
                    None,
                    None,
                    io,
                )
                .violations,
            );
        }
    }
    // The blocks passed over are diagrams of another kind.
    let (_, diagrams, skipped) = embedded_diagram_stats(corpus);
    let looked = Looked::at_part(
        EMBEDDED,
        examined,
        Some(diagrams + skipped),
        "mermaid blocks",
    );
    finish_preset(
        with_source_empty(
            project.loaded_nothing() || corpus.docs.is_empty(),
            receipt(violations, looked),
        ),
        options,
        io,
    )
}

/// `embeddedDiagramStats`: (documents, diagrams, skipped)
pub fn embedded_diagram_stats(corpus: &Corpus) -> (usize, usize, usize) {
    let (mut documents, mut diagrams, mut skipped) = (0, 0, 0);
    for doc in &corpus.docs {
        let mermaid = doc
            .m()
            .code_blocks
            .iter()
            .filter(|b| is_mermaid_tag(b.lang.as_deref()))
            .count();
        let blocks = class_diagram_blocks(doc).len();
        skipped += mermaid - blocks;
        if blocks == 0 {
            continue;
        }
        documents += 1;
        diagrams += blocks;
    }
    (documents, diagrams, skipped)
}

// ---------- md-mermaid-er.ts ----------

pub struct ErOptions {
    pub docs: String,
    pub section: Re,
    pub name: Re,
    pub ty: Option<Re>,
    /// The entity a document is about: a fixed name, or (absent) the harness's reading of the
    /// document's `# Entity: <name>` line with its whitespace removed.
    pub entity: Option<String>,
    /// The entity of each document by its path, as the caller's own `entity` function read it
    /// (answered by the host that wrote it, ADR-025 clause 6); a document it names no entity for
    /// is absent or `None`. When given, it is what is read.
    pub by_document: Option<std::collections::HashMap<String, Option<String>>>,
}

struct ErBlock {
    entities: Value,
    line: u64,
    parse_error: Option<String>,
}

fn er_blocks(doc: &Doc) -> Vec<ErBlock> {
    doc.m()
        .code_blocks
        .iter()
        .filter(|b| {
            (is_mermaid_tag(b.lang.as_deref()) || b.lang.is_none())
                && headed(&kind::diagram_kind(&b.value), "erDiagram")
        })
        .map(|b| match model::parse_er(&b.value) {
            Ok(parsed) => ErBlock {
                entities: model::collect_entities(&parsed),
                line: b.line,
                parse_error: None,
            },
            Err(errors) => ErBlock {
                entities: json!([]),
                line: b.line,
                parse_error: Some(detail_of(&errors)),
            },
        })
        .collect()
}

fn entity_of(doc: &Doc, options: &ErOptions) -> Option<String> {
    static RE: std::sync::OnceLock<Re> = std::sync::OnceLock::new();
    if let Some(fixed) = &options.entity {
        return Some(fixed.clone());
    }
    if let Some(read) = &options.by_document {
        return read.get(&doc.rel).cloned().flatten();
    }
    let text = units(&doc.text);
    let found = RE
        .get_or_init(|| Re::fixed("^# Entity: (.+)$", "m"))
        .exec(&text, 0)?;
    let (s, e) = found.groups.first().copied().flatten()?;
    Some(
        String::from_utf16_lossy(&text[s..e])
            .chars()
            .filter(|c| !js::is_space(*c))
            .collect(),
    )
}

const ER_RULE: &str = "entity property tables and their erDiagram should agree";

/// `tableErAgree(corpus, options)`
pub fn table_er_agree(
    corpus: &Corpus,
    options: &ErOptions,
    preset: &PresetOptions,
    io: &mut Session,
) -> Result<CollectResult, String> {
    let in_docs = Glob::negatable(&options.docs, false)?;
    let mut violations: Vec<Violation> = Vec::new();
    let mut examined = 0;
    let v = |doc: &Doc, line: u64, message: String, because: &str| {
        shaped(
            Violation {
                rule: ER_RULE.to_string(),
                rule_id: Some("crossval/table-er-agree".to_string()),
                element: doc.rel.clone(),
                file: doc.file.clone(),
                line: crate::numbers::line(line),
                message,
                because: Some(because.to_string()),
                ..Violation::default()
            },
            &VIOLATIONS_FOR,
        )
    };
    for doc in &corpus.docs {
        if !in_docs.is_match(&doc.rel) {
            continue;
        }
        let Some(entity_name) = entity_of(doc, options) else {
            continue;
        };
        let blocks = er_blocks(doc);
        if blocks.is_empty() {
            continue;
        }
        for b in &blocks {
            examined += 1;
            if let Some(error) = &b.parse_error {
                let mut finding = v(
                    doc,
                    b.line,
                    format!(
                        "erDiagram does not parse with eess-mermaid's ER grammar: {}. {GRAMMAR_GAP}",
                        as_clause(error)
                    ),
                    "A diagram eess-mermaid cannot read cannot be compared with its property table.",
                );
                finding.suggestion = Some(grammar_gap_remedy("with tableErAgree's `docs` glob"));
                // `{ ...v(…), suggestion }`: after the keys `violationsFor` writes.
                eess_kernel::violation::add_key(&mut finding, "suggestion");
                violations.push(finding);
            }
        }
        if blocks.iter().all(|b| b.parse_error.is_some()) {
            continue;
        }
        let entity = blocks
            .iter()
            .flat_map(|b| b.entities.as_array().into_iter().flatten())
            .find(|e| e["name"].as_str() == Some(entity_name.as_str()));
        let diagram_line = blocks[0].line;
        let Some(entity) = entity else {
            violations.push(v(
                doc,
                diagram_line,
                format!("erDiagram does not declare entity '{entity_name}'"),
                "the diagram and the document must describe the same entity",
            ));
            continue;
        };
        let table = doc.m().tables.iter().find(|t| {
            t.section_path.iter().any(|h| options.section.test_str(h))
                && t.header.iter().any(|h| options.name.test_str(h))
        });
        let Some(table) = table else {
            violations.push(v(
                doc,
                diagram_line,
                format!(
                    "no property table matching section /{}/{} to compare the erDiagram against",
                    options.section.source, options.section.flags
                ),
                "attributes ⊆ properties is only checkable when the table exists",
            ));
            continue;
        };
        let name_index = table.header.iter().position(|h| options.name.test_str(h));
        let type_index = options
            .ty
            .as_ref()
            .and_then(|re| table.header.iter().position(|h| re.test_str(h)));
        let mut type_by_name: Vec<(String, String)> = Vec::new();
        for row in &table.rows {
            let Some(name) = name_index.and_then(|i| row.get(i)) else {
                continue;
            };
            let key = js::trim(name).to_string();
            let value = type_index.map_or(String::new(), |i| {
                js::trim(row.get(i).map_or("", |c| c.as_str())).to_string()
            });
            match type_by_name.iter_mut().find(|(k, _)| *k == key) {
                Some(entry) => entry.1 = value,
                None => type_by_name.push((key, value)),
            }
        }
        for attribute in entity["attributes"].as_array().into_iter().flatten() {
            let (name, ty) = (
                attribute["name"].as_str().unwrap_or_default(),
                attribute["type"].as_str().unwrap_or_default(),
            );
            let Some((_, table_type)) = type_by_name.iter().find(|(k, _)| k == name) else {
                violations.push(v(doc, diagram_line, format!("erDiagram attribute '{name}' of '{entity_name}' is not a row of the property table"), "a diagram attribute the table does not carry is drift between two views of one entity"));
                continue;
            };
            if type_index.is_some() && table_type.to_lowercase() != ty.to_lowercase() {
                violations.push(v(doc, diagram_line, format!("type of '{name}' disagrees: table says '{table_type}', erDiagram says '{ty}'"), "the two representations must state the same type"));
            }
        }
    }
    let rule = (ER_RULE, Some("crossval/table-er-agree"));
    let looked = Looked::at_part(rule, examined, None, "erDiagram blocks");
    finish_preset(
        with_source_empty(corpus.docs.is_empty(), receipt(violations, looked)),
        preset,
        io,
    )
}

/// `tableErStats`: (docs, entities, attributes)
pub fn table_er_stats(
    corpus: &Corpus,
    options: &ErOptions,
) -> Result<(usize, usize, usize), String> {
    let in_docs = Glob::negatable(&options.docs, false)?;
    let (mut docs, mut entities, mut attributes) = (0, 0, 0);
    for doc in &corpus.docs {
        if !in_docs.is_match(&doc.rel) || entity_of(doc, options).is_none() {
            continue;
        }
        let blocks = er_blocks(doc);
        if blocks.is_empty() {
            continue;
        }
        docs += 1;
        for b in &blocks {
            for e in b.entities.as_array().into_iter().flatten() {
                entities += 1;
                attributes += e["attributes"].as_array().map_or(0, Vec::len);
            }
        }
    }
    Ok((docs, entities, attributes))
}

// ---------- the harness's cases ----------

pub fn run(
    kind: &str,
    case: &Value,
    preset: &PresetOptions,
    io: &mut Session,
    corpora: &mut crate::md::Corpora,
    projects: &mut crate::ts::Projects,
) -> Result<(Option<CollectResult>, Value), String> {
    let options = &case["options"];
    let text = |k: &str| options.get(k).and_then(Value::as_str);
    let strings = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let roots = strings(&case["corpus"]["roots"]);
    let cwd = case["corpus"].get("cwd").and_then(Value::as_str);
    let ignore = strings(&case["corpus"]["ignore"]);
    let here = io.cwd.clone();
    let mut project = || {
        projects.load(
            case["tsconfig"].as_str().ok_or("a case with no tsconfig")?,
            &here,
        )
    };
    match kind {
        "mermaid-ts" => {
            let classes = diagram_classes(
                case["diagram"].as_str().ok_or("a case with no diagram")?,
                &here,
            )?;
            let project = project()?;
            Ok((
                Some(diagram_matches_code(
                    &classes,
                    &project,
                    text("scope"),
                    text("completeness"),
                    preset,
                    io,
                )?),
                Value::Null,
            ))
        }
        "md-mermaid" => {
            let corpus = corpora.corpus(&roots, cwd, &ignore, &here)?;
            let project = project()?;
            let receipt = embedded_diagrams_match_code(
                corpus,
                &project,
                text("scope"),
                text("completeness"),
                preset,
                io,
            )?;
            let (documents, diagrams, skipped) = embedded_diagram_stats(corpus);
            Ok((
                Some(receipt),
                json!({ "documents": documents, "diagrams": diagrams, "skipped": skipped }),
            ))
        }
        "md-mermaid-er" => {
            let corpus = corpora.corpus(&roots, cwd, &ignore, &here)?;
            let re = |v: &Value| {
                Re::new(
                    v["source"].as_str().ok_or("a pattern with no source")?,
                    v["flags"].as_str().unwrap_or(""),
                )
            };
            let o = ErOptions {
                docs: text("docs").unwrap_or("**").to_string(),
                section: re(&options["table"]["section"])?,
                name: re(&options["table"]["name"])?,
                ty: options["table"].get("type").map(re).transpose()?,
                entity: text("entity").map(str::to_string),
                by_document: None,
            };
            let receipt = table_er_agree(corpus, &o, preset, io)?;
            let (docs, entities, attributes) = table_er_stats(corpus, &o)?;
            Ok((
                Some(receipt),
                json!({ "docs": docs, "entities": entities, "attributes": attributes }),
            ))
        }
        other => Err(format!("not ported: {other}")),
    }
}
