//! What eess-md's model layer derives from a document's tree, computed here: the document's
//! sections, tables and code blocks, section paths, heading notes, the title and its fault, table
//! rows, fields and task items. Paths come on stdin; the queries come from a JSON file.
//!
//!   md-model run spec.json    one JSON array on stdout, an entry per document
//!   md-model time spec.json   how long each stage took, nothing on stdout
//!   md-model tree             the tree each document was read from, as JSON
use crate::num::u64_of;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use eess_kernel::fail::{Context, Fail};
use rayon::prelude::*;
use serde_json::{Value, json};

use crate::parse::{Parsed, parse_full as parse};
use crate::re::{self, Name, Re, Text};
use crate::{fields, model, prose, tasks};

/// Time spent in each stage, summed over threads, in nanoseconds.
const STAGES: [&str; 11] = [
    "parse, tree to JSON, front-matter pick, adapt",
    "(in the first)",
    "(in the first)",
    "(in the first)",
    "document+sections",
    "section readers",
    "rows",
    "prose+fieldLines",
    "scans (distinct)",
    "readFields cuts",
    "task items",
];
static SPENT: [AtomicU64; 11] = [const { AtomicU64::new(0) }; 11];
fn timed<T>(stage: usize, work: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let out = work();
    SPENT[stage].fetch_add(u64_of(started.elapsed().as_nanos()), Ordering::Relaxed);
    out
}

/// The queries of one run, compiled once per thread.
struct Spec {
    grammar: fields::Grammar,
    heading_notes: Vec<model::NotesQuery>,
    title_fault: Vec<Option<Name>>,
    rows: Vec<model::RowsQuery>,
    /// The distinct readings of a document's lines (a region under one way of setting code aside),
    /// and the distinct scans over them: each is made once per document, however many queries ask.
    line_sets: Vec<(fields::Region, bool)>,
    scans: Vec<(fields::Scan, usize)>,
    field_lines: Vec<usize>,
    scan_fields: Vec<usize>,
    read_fields: Vec<(usize, fields::Cut)>,
    task_items: Vec<tasks::Marks>,
}

/// `headingNotes` queries.
fn heading_notes_of(queries: &[Value]) -> Result<Vec<model::NotesQuery>, String> {
    queries
        .iter()
        .map(|q| {
            Ok(model::NotesQuery {
                name: Name::of(&q["name"])?,
                depth: q.get("depth").and_then(Value::as_u64),
                from: q.get("from").and_then(Value::as_u64),
                to: q.get("to").and_then(Value::as_u64),
            })
        })
        .collect::<Result<_, String>>()
}

/// `rows` queries: a section (text or pattern) and each column's pattern by its role.
fn rows_of(queries: &[Value]) -> Result<Vec<model::RowsQuery>, String> {
    queries
        .iter()
        .map(|q| {
            Ok(model::RowsQuery {
                section: q
                    .get("section")
                    .filter(|s| !s.is_null())
                    .map(Name::of)
                    .transpose()?,
                columns: q["columns"].as_object().map_or(Ok(Vec::new()), |m| {
                    m.iter()
                        .map(|(role, p)| {
                            Ok((
                                role.clone(),
                                Re::new(
                                    p["source"]
                                        .as_str()
                                        .ok_or("rows: a column with no source")?,
                                    p["flags"].as_str().unwrap_or(""),
                                )?,
                            ))
                        })
                        .collect::<Result<_, String>>()
                })?,
                first: q.get("mode").and_then(Value::as_str) == Some("first"),
            })
        })
        .collect::<Result<_, String>>()
}

/// `taskItems` queries: each one's declared marks.
fn task_items_of(queries: &[Value]) -> Vec<tasks::Marks> {
    queries
        .iter()
        .map(|q| {
            let declared: Vec<(String, String)> =
                q.get("marks")
                    .and_then(Value::as_object)
                    .map_or(Vec::new(), |m| {
                        m.iter()
                            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_string()))
                            .collect()
                    });
            tasks::Marks::of(&declared)
        })
        .collect()
}

impl Spec {
    /// A query this reader cannot compile is an error naming it.
    fn new(spec: &Value) -> Result<Self, String> {
        let list = |key: &str| {
            spec.get(key)
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice)
        };
        let strings = |v: &Value| {
            v.as_array().map_or(Vec::new(), |a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect::<Vec<_>>()
            })
        };
        let forms = |v: &Value| {
            strings(v)
                .iter()
                .map(|f| fields::Form::of(f))
                .collect::<Result<Vec<_>, _>>()
        };
        let mut line_keys: Vec<String> = Vec::new();
        let mut line_sets = Vec::new();
        let mut line_set = |q: &Value| {
            let region = q.get("region").unwrap_or(&Value::Null);
            let code_blocks = q.get("setAside").and_then(Value::as_str) == Some("code-blocks");
            let key = format!("{region} {code_blocks}");
            if let Some(at) = line_keys.iter().position(|k| *k == key) {
                return Ok::<usize, String>(at);
            }
            line_keys.push(key);
            line_sets.push((fields::Region::of(region)?, code_blocks));
            Ok(line_sets.len() - 1)
        };
        let field_lines: Vec<usize> = list("fieldLines")
            .iter()
            .map(&mut line_set)
            .collect::<Result<_, _>>()?;
        let mut scan_keys: Vec<String> = Vec::new();
        let mut scans = Vec::new();
        let mut scan = |labels: Vec<String>, q: &Value| {
            let set = line_set(q)?;
            let key = format!("{labels:?} {} {set}", q["forms"]);
            if let Some(at) = scan_keys.iter().position(|k| *k == key) {
                return Ok::<usize, String>(at);
            }
            scan_keys.push(key);
            scans.push((fields::Scan::new(&labels, &forms(&q["forms"])?), set));
            Ok(scans.len() - 1)
        };
        let scan_fields: Vec<usize> = list("scanFields")
            .iter()
            .map(|q| scan(strings(&q["labels"]), q))
            .collect::<Result<_, _>>()?;
        let read_fields: Vec<(usize, fields::Cut)> = list("readFields")
            .iter()
            .map(|q| {
                let mut labels = vec![
                    q["label"]
                        .as_str()
                        .ok_or("readFields: a query with no label")?
                        .to_string(),
                ];
                labels.extend(strings(q.get("aliases").unwrap_or(&Value::Null)));
                Ok((
                    scan(labels, q)?,
                    fields::Cut::of(q.get("value").unwrap_or(&Value::Null)),
                ))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            grammar: fields::Grammar::new(),
            heading_notes: heading_notes_of(list("headingNotes"))?,
            title_fault: list("titleFault")
                .iter()
                .map(|q| (!q.is_null()).then(|| Name::of(q)).transpose())
                .collect::<Result<_, _>>()?,
            rows: rows_of(list("rows"))?,
            line_sets,
            scans,
            field_lines,
            scan_fields,
            read_fields,
            task_items: task_items_of(list("taskItems")),
        })
    }
}

/// Everything the readers give for one document.
fn read(text: &str, parsed: &Parsed, spec: &Spec) -> Value {
    let root = &parsed.root;
    let doc = timed(4, || model::build_of(root, text));
    let lines: Vec<Text> = text
        .split('\n')
        .map(|l| l.encode_utf16().collect())
        .collect();
    let mut out = serde_json::Map::new();
    timed(5, || {
        out.insert("document".into(), doc.document_json());
        out.insert("sectionsOf".into(), doc.sections_json());
        out.insert(
            "sectionPathAt".into(),
            doc.section_paths(lines.len() as u64),
        );
        out.insert("titleOf".into(), json!(doc.title()));
        out.insert(
            "headingNotes".into(),
            spec.heading_notes
                .iter()
                .map(|q| model::heading_notes(&doc, q))
                .collect(),
        );
        out.insert(
            "titleFault".into(),
            spec.title_fault
                .iter()
                .map(|q| {
                    json!(model::title_fault(
                        &doc,
                        q.as_ref(),
                        parsed.not_read.as_ref()
                    ))
                })
                .collect(),
        );
    });
    timed(6, || {
        out.insert(
            "rows".into(),
            spec.rows
                .iter()
                .map(|q| model::table_rows(&doc, q))
                .collect(),
        )
    });
    fields_json(&mut out, (text, root, &lines), &doc, spec);
    task_items_json(&mut out, (text, root), spec);
    Value::Object(out)
}

/// The field readers: each line set, the labels scanned in it, and the fields read from them.
fn fields_json(
    out: &mut serde_json::Map<String, Value>,
    (text, root, lines): (&str, &Value, &[Text]),
    doc: &model::Document,
    spec: &Spec,
) {
    let strings = |lines: &[Text]| lines.iter().map(|l| re::string(l)).collect::<Vec<_>>();
    let sets: Vec<Vec<Text>> = timed(7, || {
        if spec.line_sets.is_empty() {
            return Vec::new();
        }
        let facts = prose::facts(root, lines);
        let prose = fields::Prose::new(lines.len(), &facts);
        spec.line_sets
            .iter()
            .map(|(region, code)| {
                fields::field_lines(&spec.grammar, doc, text, &prose, region, *code)
            })
            .collect()
    });
    timed(7, || {
        out.insert(
            "fieldLines".into(),
            spec.field_lines
                .iter()
                .map(|set| json!(strings(&sets[*set])))
                .collect(),
        )
    });
    let scans: Vec<Vec<fields::Hit>> = timed(8, || {
        spec.scans
            .iter()
            .map(|(scan, set)| fields::scan(&spec.grammar, &sets[*set], scan))
            .collect()
    });
    timed(8, || {
        out.insert(
            "scanFields".into(),
            spec.scan_fields
                .iter()
                .map(|scan| fields::hits_json(&scans[*scan]))
                .collect(),
        )
    });
    timed(9, || {
        out.insert(
            "readFields".into(),
            spec.read_fields
                .iter()
                .map(|(scan, cut)| fields::read(&spec.grammar, &scans[*scan], cut))
                .collect(),
        )
    });
}

/// The task boxes of each `taskItems` query.
fn task_items_json(
    out: &mut serde_json::Map<String, Value>,
    (text, root): (&str, &Value),
    spec: &Spec,
) {
    timed(10, || {
        let source: Text = if spec.task_items.is_empty() {
            Text::new()
        } else {
            text.encode_utf16().collect()
        };
        let boxes = |marks: &tasks::Marks| -> Value {
            tasks::collect(root, &source, marks).iter().map(|b| json!({ "mark": b.mark, "state": b.state, "text": b.text, "checked": b.state == "done", "line": b.line })).collect()
        };
        out.insert(
            "taskItems".into(),
            spec.task_items.iter().map(boxes).collect(),
        );
    });
}

/// `icase`: does this engine's `/i` agree with JavaScript's? The pairs come from icase-pairs.mjs.
fn icase(args: &[String]) -> Result<(), Fail> {
    // Does this engine's /i agree with JavaScript's? The pairs come from icase-pairs.mjs.
    let pairs: Vec<(u16, u16, bool, bool)> = serde_json::from_str(
        &std::fs::read_to_string(args.get(1).context("pairs file")?).context("pairs")?,
    )
    .context("pairs json")?;
    let (mut plain, mut unicode) = (Vec::new(), Vec::new());
    for (c, d, js_plain, js_unicode) in &pairs {
        let source = format!("^\\u{c:04x}$");
        if Re::built(&source, "i").test(&[*d]) != *js_plain {
            plain.push(format!("{c:04x}~{d:04x} js={js_plain}"));
        }
        if Re::built(&source, "iu").test(&[*d]) != *js_unicode {
            unicode.push(format!("{c:04x}~{d:04x} js={js_unicode}"));
        }
    }
    println!(
        "{} pairs; /i differs on {}: {:?}; /iu differs on {}: {:?}",
        pairs.len(),
        plain.len(),
        plain,
        unicode.len(),
        unicode
    );
    Ok(())
}

/// `tree`: each document's tree, adapted.
fn trees(texts: &[String]) -> Result<(), Fail> {
    let trees: Vec<Value> = texts
        .par_iter()
        .map(|t| {
            let mut root = parse(t).root;
            root.sort_all_objects();
            root
        })
        .collect();
    let out = io::stdout();
    let mut out = io::BufWriter::new(out.lock());
    serde_json::to_writer(&mut out, &trees).context("stdout")?;
    out.flush().context("flush")?;
    Ok(())
}

/// The results as one JSON array on stdout, one document a line.
fn write_array(results: &[Vec<u8>]) -> Result<(), Fail> {
    let out = io::stdout();
    let mut out = io::BufWriter::with_capacity(1 << 20, out.lock());
    out.write_all(b"[").context("stdout")?;
    for (i, r) in results.iter().enumerate() {
        if i > 0 {
            out.write_all(b",\n").context("stdout")?;
        }
        out.write_all(r).context("stdout")?;
    }
    out.write_all(b"]").context("stdout")?;
    out.flush().context("flush")
}

pub fn main(args: &[String]) -> Result<(), Fail> {
    let mode = args.first().cloned().unwrap_or_else(|| "run".to_string());
    // The queries are read with each object's keys in order, as this program always read them.
    let mut spec_value: Value = args.get(1).map_or(Ok(json!({})), |file| {
        serde_json::from_str(&std::fs::read_to_string(file).context("spec file")?)
            .context("spec json")
    })?;
    spec_value.sort_all_objects();
    let started = Instant::now();
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).context("stdin")?;
    let paths: Vec<&str> = input.lines().filter(|l| !l.is_empty()).collect();
    // As Node reads a file: bytes that are not UTF-8 become U+FFFD.
    let texts: Vec<String> = paths
        .par_iter()
        .map(|p| {
            std::fs::read(p)
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default()
        })
        .collect();
    let read_files = started.elapsed();

    if mode == "icase" {
        return icase(args);
    }
    if mode == "tree" {
        return trees(&texts);
    }
    // The queries compile here once, so every thread's copy below compiles too.
    Spec::new(&spec_value)?;
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1e3;
    let stage = Instant::now();
    let parsed: Vec<Parsed> = texts.par_iter().map(|t| timed(0, || parse(t))).collect();
    let parse_time = stage.elapsed();
    let stage = Instant::now();
    let values: Vec<Value> = texts
        .par_iter()
        .zip(parsed.par_iter())
        .map_init(
            || Spec::new(&spec_value),
            |spec, (t, p)| {
                #[expect(
                    clippy::expect_used,
                    reason = "the same queries compiled above, and Spec::new is deterministic"
                )]
                let spec = spec.as_ref().expect("the queries compiled above");
                // Written with each object's keys in order, as this program always wrote them.
                let mut value = read(t, p, spec);
                value.sort_all_objects();
                value
            },
        )
        .collect();
    let read_time = stage.elapsed();
    let stage = Instant::now();
    let results: Vec<Vec<u8>> = values
        .par_iter()
        .map(eess_kernel::fail::value_bytes)
        .collect();
    let json_time = stage.elapsed();
    let stage = Instant::now();
    let bytes: usize = results.iter().map(Vec::len).sum();
    if mode == "run" {
        write_array(&results)?;
    }
    eprintln!(
        "md-model: {} documents, {} threads: read files {:.0} ms, parse+adapt {:.0} ms, readers {:.0} ms, to JSON text {:.0} ms ({:.1} MB), write {:.0} ms, total {:.0} ms",
        texts.len(),
        rayon::current_num_threads(),
        ms(read_files),
        ms(parse_time),
        ms(read_time),
        ms(json_time),
        bytes as f64 / 1e6,
        ms(stage.elapsed()),
        ms(started.elapsed())
    );
    if mode == "time" {
        // Summed over threads: with one thread these add up to the wall time of their stage.
        for (name, spent) in STAGES.iter().zip(SPENT.iter()) {
            eprintln!(
                "  {:<22} {:>8.1} ms",
                name,
                spent.load(Ordering::Relaxed) as f64 / 1e6
            );
        }
    }
    Ok(())
}
