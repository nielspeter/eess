//! `corpus()` for a JavaScript caller, in one call: the walk, the read, the parse and the document
//! model of every document of a corpus, in the shape the caller's version of eess-md gives.
//!
//!   eess-md-native documents          a request as JSON on stdin
//!
//! The request:
//!   cwd         the corpus root (absolute)
//!   ignoreDirs  directory names the walk passes over (eess-md's built-in set)
//!   roots       globs selecting the documents; ignore: globs taking documents out again
//!   paths       instead of the walk: every file under `cwd`, as the caller walked it (not sent back)
//!   files       instead of the walk and the globs: the documents, as paths relative to `cwd` (for comparisons)
//!   frontMatter whether that eess-md reads YAML front matter (`parseMarkdown`), or plain GFM
//!   nestedCode  whether its `codeBlocks` holds code at every depth, or the top level's only
//!   known       text hashes the caller already holds: such a document is named, not sent again
//!   out         the file the payload is written to
//!
//! On stdout, one JSON object: `files` (every path of the walk, in the walk's order) and `docs`, one
//! entry per document: `[relPath, hash]` for a known text, or
//! `[relPath, hash, text, model, tree, plain]` with the byte length of each part in the payload
//! (0 for a part that is not sent: the caller's eess-md then does that part itself).
//! The payload holds, end to end, first the text and the model of every new document, in order, and
//! after them the trees: per document the reading eess-md picks, then (only when the text opens with
//! a front-matter block and eess-md may ask for either) the other one's source reading: `tree` is
//! then the front-matter reading and `plain` the whole document read as Markdown.
use std::io::{self, Read, Write};

use eess_kernel::fail::{Context, Fail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::handoff::adapt;
use crate::handoff::tree::MdNode;
use crate::model;
use crate::parse::Tree;

pub(crate) fn raw(text: &str, front_matter: bool) -> Value {
    let options = crate::front_matter::options(text, front_matter);
    let mut value = match markdown::to_mdast(text, &options) {
        Ok(node) => crate::node_json(&node),
        Err(_) => return Value::Null,
    };
    adapt::adapt(&mut value, text);
    value
}

/// [`raw`]'s tree as [`Tree`]: typed where the adapter's typed steps can (finding 4620), `None`
/// where the parser refuses the text (`raw`'s `null`).
fn reading(text: &str, front_matter: bool) -> Option<Tree> {
    let options = crate::front_matter::options(text, front_matter);
    let mut node = markdown::to_mdast(text, &options).ok()?;
    Some(if crate::handoff::tree::adapted(&mut node, text) {
        Tree::Typed(node)
    } else {
        Tree::Value(raw(text, front_matter))
    })
}

/// A reading's tree as sent: nothing for a reading not sent or not parsed (`null`), and the
/// value's text otherwise (written from the typed tree, `handoff::tree`).
fn tree_bytes(tree: Option<&Tree>, text: &str, front_matter: bool) -> Vec<u8> {
    match tree {
        None => Vec::new(),
        Some(Tree::Value(value)) if value.is_null() => Vec::new(),
        Some(Tree::Value(value)) => eess_kernel::fail::value_bytes(value),
        Some(Tree::Typed(node)) => crate::handoff::tree::node_bytes(node)
            .unwrap_or_else(|| tree_value_text(text, front_matter).into_bytes()),
    }
}

/// Whether a tree's first child is a YAML block (`/children/0/type`).
fn opens_with_yaml(tree: &Tree) -> bool {
    match tree {
        Tree::Typed(node) => node.kids().first().map(MdNode::kind) == Some("yaml"),
        Tree::Value(value) => value.kids().first().map(MdNode::kind) == Some("yaml"),
    }
}

/// `model_json` of a reading's tree.
fn tree_model_json(tree: &Tree, text: &str, nested_code: bool) -> Value {
    match tree {
        Tree::Typed(node) => model_json(node, text, nested_code),
        Tree::Value(value) => model_json(value, text, nested_code),
    }
}

/// [`raw`]'s tree as JSON text, made the value's way (`handoff::tree::tree_text` writes the same
/// text from the parser's own tree; finding 4543).
pub fn tree_value_text(text: &str, front_matter: bool) -> String {
    raw(text, front_matter).to_string()
}

struct Sent {
    text: Vec<u8>,
    model: Vec<u8>,
    tree: Vec<u8>,
    plain: Vec<u8>,
}

/// The hash `documents` names a text by: the first 16 bytes of its SHA-256, in hex.
pub fn text_hash(text: &str) -> String {
    hex(&Sha256::digest(text.as_bytes())[..16])
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn model_json<N: MdNode>(root: &N, text: &str, nested_code: bool) -> Value {
    model_json_of(&model::build_of(root, text), root, nested_code)
}

/// `model_json` of a model already built from `root`.
fn model_json_of<N: MdNode>(doc: &model::Document, root: &N, nested_code: bool) -> Value {
    let mut value = doc.document_json();
    if !nested_code {
        // The older shape: a code block is listed only when it is a child of the root.
        let top: Vec<Value> = root
            .kids()
            .iter()
            .filter(|n| n.kind() == "code")
            .map(|n| json!({ "lang": n.lang(), "value": n.value().unwrap_or_default(), "line": n.line() }))
            .collect();
        value["codeBlocks"] = Value::Array(top);
    }
    value
}

pub fn main(_args: Vec<String>) -> Result<(), Fail> {
    let mut input = String::new();
    io::stdin().read_to_string(&mut input).context("stdin")?;
    let request: Value = serde_json::from_str(&input).context("request json")?;
    let read = answer(&request, false, &eess_kernel::Invocation::of_process())?;
    for line in &read.timings {
        eprintln!("{line}");
    }
    let head = read.head;
    let stdout = io::stdout();
    let mut stdout = io::BufWriter::new(stdout.lock());
    serde_json::to_writer(&mut stdout, &head).context("stdout")?;
    stdout.flush().context("flush")?;
    Ok(())
}

/// How many documents are read before their part of the payload is written.
const CHUNK: usize = 256;

/// One document read: its hash, what is sent of it, and (for `serve`) its text and parse.
type Part = (String, Option<Sent>, Option<crate::link_rule::Parsed>);

/// One document as written: its hash, the byte length of each part sent of it, and its parse when
/// kept.
type Written = (String, Option<[usize; 4]>, Option<crate::link_rule::Parsed>);

/// A document's parse, kept by `serve` for the rules it judges later: its text's hash, and the
/// parse (which holds the text).
pub type Kept = (String, crate::link_rule::Parsed);

/// What a request read: the line for stdout (`head`), each document's parse when kept, and the
/// timings asked for (`EESS_MD_NATIVE_TIMINGS` set), each a line for stderr.
pub struct Documents {
    pub head: Value,
    pub kept: Vec<Kept>,
    pub timings: Vec<String>,
}

/// The request's string list `key` (none when it is not a list).
fn strings(request: &Value, key: &str) -> Vec<String> {
    request
        .get(key)
        .and_then(Value::as_array)
        .map_or(Vec::new(), |a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
}

/// The files walked (sent back, unless the caller sent its own walk, `paths`) and the documents:
/// the request's `files`, or the walked files in the roots and not ignored that end `.md`.
fn listed(
    request: &Value,
    run: &eess_kernel::Invocation,
    cwd: &str,
) -> Result<(Vec<String>, Vec<String>), Fail> {
    if request.get("files").is_some_and(Value::is_array) {
        return Ok((Vec::new(), strings(request, "files")));
    }
    // The walk is the caller's when it sends one (`paths`), and is then not sent back.
    let walked = request.get("paths").is_some_and(Value::is_array);
    let files = if walked {
        strings(request, "paths")
    } else {
        let ignore_dirs = strings(request, "ignoreDirs");
        let ignored = |name: &str| ignore_dirs.iter().any(|d| d == name);
        eess_kernel::file_walk::walk_files(&run.cwd, cwd, cwd, &ignored)
    };
    let roots = strings(request, "roots");
    let ignore = strings(request, "ignore");
    let in_roots = crate::glob::Glob::any(&roots.iter().map(String::as_str).collect::<Vec<_>>())?;
    let in_ignore = crate::glob::Glob::any(&ignore.iter().map(String::as_str).collect::<Vec<_>>())?;
    let docs = files
        .iter()
        .filter(|p| p.ends_with(".md") && in_roots.is_match(p) && !in_ignore.is_match(p))
        .cloned()
        .collect();
    Ok((if walked { Vec::new() } else { files }, docs))
}

/// How a request reads its documents: under `root`, skipping the texts the caller `known`s (by
/// hash), reading front matter or not, with nested code or not, keeping each parse or not.
struct Reader<'a> {
    root: std::path::PathBuf,
    known: &'a std::collections::HashSet<String>,
    keep: bool,
    front_matter: bool,
    nested_code: bool,
}

/// One document's readings: the tree eess-md reads (its front-matter reading where it reads
/// front matter, else the plain one), the plain reading when both are sent, the model, and the
/// parse when kept.
type Readings = (
    Option<Tree>,
    Option<Tree>,
    Value,
    Option<crate::link_rule::Parsed>,
);

impl Reader<'_> {
    /// One document: its hash, and what is sent of it (none when the caller knows it).
    fn one(&self, rel: &String) -> Part {
        // As Node reads a file as UTF-8: bytes that are not UTF-8 become U+FFFD.
        let Ok(bytes) = std::fs::read(self.root.join(rel)) else {
            return (String::new(), None, None);
        };
        let text = match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
        };
        let hash = text_hash(&text);
        if self.known.contains(&hash) {
            return (hash, None, None);
        }
        let opens = text.starts_with("---") || text.starts_with("\u{feff}---");
        let both = if self.keep && (self.front_matter || !opens) {
            crate::cmd::corpus::parse_both(&text)
        } else {
            None
        };
        let (tree, plain, model, kept) = match both {
            Some(both) => self.kept(both, &text),
            None => self.sent_only(&text),
        };
        // `tree` is the front-matter reading where eess-md reads front matter, else the plain one.
        let sent = Sent {
            model: if model.is_null() {
                Vec::new()
            } else {
                eess_kernel::fail::value_bytes(&model)
            },
            tree: tree_bytes(tree.as_ref(), &text, self.front_matter),
            plain: tree_bytes(plain.as_ref(), &text, false),
            text: text.into_bytes(),
        };
        (hash, Some(sent), kept)
    }

    /// The same trees as [`Reader::sent_only`], from the parse the rules read too, which is kept.
    /// Without front matter (an older eess-md) a text that does not open with `---` reads the
    /// same both ways.
    fn kept(&self, both: crate::cmd::corpus::Both, text: &str) -> Readings {
        let shared: std::sync::Arc<str> = std::sync::Arc::from(text);
        let built = match both.picked() {
            Tree::Typed(node) => model::build(node, &shared),
            Tree::Value(value) => model::build(value, &shared),
        };
        let opens_with_yaml = both.plain.is_some();
        let model = if !self.front_matter || !opens_with_yaml {
            match &both.fm {
                Tree::Typed(node) => model_json_of(&built, node, self.nested_code),
                Tree::Value(value) => model_json_of(&built, value, self.nested_code),
            }
        } else {
            Value::Null
        };
        let crate::cmd::corpus::Both {
            readings,
            not_read,
            picked_fm,
            fm,
            plain,
        } = both;
        let picked = match (&plain, picked_fm) {
            (Some(plain), false) => plain,
            _ => &fm,
        };
        let kept = match picked {
            Tree::Typed(node) => {
                crate::link_rule::Parsed::read(shared, node, readings, not_read, built)
            }
            Tree::Value(value) => {
                crate::link_rule::Parsed::read(shared, value, readings, not_read, built)
            }
        };
        let plain = plain.filter(|_| self.front_matter);
        (Some(fm), plain, model, Some(kept))
    }

    /// The readings sent, none kept.
    fn sent_only(&self, text: &str) -> Readings {
        if self.front_matter {
            // eess-md asks its parser for the front-matter reading first, and for the plain one
            // when that opens with a YAML block; both are sent, and it picks as it always does.
            // Which one it picks is decided by its YAML library, so for such a document no
            // model is sent: eess-md builds it from the reading it picked.
            let as_front_matter = reading(text, true);
            let opens_with_yaml = as_front_matter.as_ref().is_some_and(opens_with_yaml);
            let plain = if opens_with_yaml {
                reading(text, false)
            } else {
                None
            };
            let model = match &as_front_matter {
                Some(tree) if !opens_with_yaml => tree_model_json(tree, text, self.nested_code),
                _ => Value::Null,
            };
            (as_front_matter, plain, model, None)
        } else {
            let plain = reading(text, false);
            let model = match &plain {
                Some(tree) => tree_model_json(tree, text, self.nested_code),
                None => Value::Null,
            };
            (plain, None, model, None)
        }
    }
}

/// The payload, written a chunk of documents at a time, so what is held at once is a chunk's
/// JSON, not the whole corpus's (finding 4278): the texts and models go to `out` as they are
/// made, the trees to a file beside it (`trees_path`), appended to `out` at the end. The time
/// the documents took, before that, is marked in `marks` (seconds since `started`).
fn write_payload(
    out: &mut io::BufWriter<std::fs::File>,
    trees_path: &std::path::Path,
    doc_paths: &[String],
    reader: &Reader,
    (marks, started): (&mut Vec<(&str, f64)>, std::time::Instant),
) -> Result<Vec<Written>, Fail> {
    let mut trees = io::BufWriter::with_capacity(
        1 << 20,
        std::fs::File::create(trees_path).context("out file")?,
    );
    let mut read = Vec::with_capacity(doc_paths.len());
    for chunk in doc_paths.chunks(CHUNK) {
        let parts: Vec<Part> = eess_kernel::pool::map(chunk, |rel| reader.one(rel));
        for (hash, sent, kept) in parts {
            let lengths = match sent {
                Some(sent) => {
                    out.write_all(&sent.text).context("payload")?;
                    out.write_all(&sent.model).context("payload")?;
                    trees.write_all(&sent.tree).context("payload")?;
                    trees.write_all(&sent.plain).context("payload")?;
                    Some([
                        sent.text.len(),
                        sent.model.len(),
                        sent.tree.len(),
                        sent.plain.len(),
                    ])
                }
                None => None,
            };
            read.push((hash, lengths, kept));
        }
    }
    marks.push((
        "read, parse, model, to JSON text",
        started.elapsed().as_secs_f64(),
    ));
    let mut trees = trees
        .into_inner()
        .map_err(std::io::IntoInnerError::into_error)
        .context("payload")?;
    trees.flush().context("payload")?;
    drop(trees);
    let mut trees = std::fs::File::open(trees_path).context("payload")?;
    io::copy(&mut trees, out).context("payload")?;
    out.flush().context("payload")?;
    Ok(read)
}

/// One request, run as `run` says (a relative `cwd` or `out` is read from its working directory):
/// the payload written to `out`, and the [`Documents`] it read. With `keep`, each document read now is also
/// parsed as the rules read it (`parse_once`), from the same parse of each reading, and handed back.
pub fn answer(
    request: &Value,
    keep: bool,
    run: &eess_kernel::Invocation,
) -> Result<Documents, Fail> {
    let started = std::time::Instant::now();
    let mut marks: Vec<(&str, f64)> = Vec::new();
    let cwd = request["cwd"].as_str().context("cwd")?.to_string();
    let known: std::collections::HashSet<String> = strings(request, "known").into_iter().collect();
    let reader = Reader {
        root: run.path(&cwd),
        known: &known,
        keep,
        front_matter: request["frontMatter"].as_bool().unwrap_or(true),
        nested_code: request["nestedCode"].as_bool().unwrap_or(true),
    };
    let (files, doc_paths) = listed(request, run, &cwd)?;
    marks.push(("walk", started.elapsed().as_secs_f64()));

    let out_path = run.path(request["out"].as_str().context("out")?);
    let trees_path = {
        let mut p = out_path.clone().into_os_string();
        p.push(".trees");
        std::path::PathBuf::from(p)
    };
    let mut out = io::BufWriter::with_capacity(
        1 << 20,
        std::fs::File::create(&out_path).context("out file")?,
    );
    let written = write_payload(
        &mut out,
        &trees_path,
        &doc_paths,
        &reader,
        (&mut marks, started),
    );
    let _ = std::fs::remove_file(&trees_path);
    let parts = written?;
    marks.push(("write payload", started.elapsed().as_secs_f64()));
    let docs: Vec<Value> = doc_paths
        .iter()
        .zip(parts.iter())
        .map(|(rel, (hash, lengths, _))| match lengths {
            Some([text, model, tree, plain]) => json!([rel, hash, text, model, tree, plain]),
            None => json!([rel, hash]),
        })
        .collect();
    let head = json!({ "files": files, "docs": docs });
    let mut timings = Vec::new();
    if run.var("EESS_MD_NATIVE_TIMINGS").is_some() {
        let mut before = 0.0;
        for (name, at) in marks {
            timings.push(format!(
                "[eess-md-native documents] {:>7.0} ms  {name}",
                (at - before) * 1e3
            ));
            before = at;
        }
        timings.push(format!(
            "[eess-md-native documents] {:>7.0} ms  total; {} files walked, {} documents, {} sent",
            started.elapsed().as_secs_f64() * 1e3,
            files.len(),
            doc_paths.len(),
            parts.iter().filter(|p| p.1.is_some()).count()
        ));
    }
    let kept = parts
        .into_iter()
        .filter_map(|(hash, _, kept)| kept.map(|parsed| (hash, parsed)))
        .collect();
    Ok(Documents {
        head,
        kept,
        timings,
    })
}
