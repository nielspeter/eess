//! The native view a hand-written eess-ts function reads (decision record 4340,
//! `eess_ts_native::host_view`) against ts-morph's own answers, as recorded in
//! `native/conformance/cases/ts-view/views.json` (by the lab's recorder, which stayed there) and
//! `names-ending-in-a-dot.json`, `comment-forms.json`, `type-tags.json`, `directive-comments.json`, `line-comments.json` and `parenthesis-comments.json` (`node native/conformance/record/ts-view.mjs`,
//! which answers every file of the first as it was recorded): each node's kind, `getPos()`, `getStart()` and `getEnd()`
//! in UTF-16 code units, the node whose `getChildren()` holds it, every accessor the view answers
//! from a role (the children that fill the role, through syntax lists, comments left out, as the
//! host's `native-view.ts` reads them), and each literal's text. A kind the view reads no roles of is refused by the host by name: not
//! compared, counted. `EESS_VIEW_CASES=<file>` replays another recording made by the same recorder
//! (`--out`), kept outside this repository.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use eess_ts_native::host_view::{COVERED, ROLES, file_view};
use serde_json::Value;

/// The accessors that answer exactly the children filling one role, by the role; `getProperties`
/// is the role only on an object literal (a class's properties are its members of a kind).
const ROLE_OF: [(&str, &str); 48] = [
    ("getExpression", "expression"),
    ("getArguments", "arguments"),
    ("getTypeArguments", "typeArguments"),
    ("getArgumentExpression", "argumentExpression"),
    ("getNameNode", "name"),
    ("getInitializer", "initializer"),
    ("getTypeNode", "type"),
    ("getProperties", "properties"),
    ("getElements", "elements"),
    ("getParameters", "parameters"),
    ("getBody", "body"),
    ("getLeft", "left"),
    ("getRight", "right"),
    ("getOperatorToken", "operatorToken"),
    ("getHead", "head"),
    ("getTemplateSpans", "templateSpans"),
    ("getLiteral", "literal"),
    ("getStatements", "statements"),
    ("getMembers", "members"),
    ("getModuleSpecifier", "moduleSpecifier"),
    ("getTryBlock", "tryBlock"),
    ("getCatchClause", "catchClause"),
    ("getFinallyBlock", "finallyBlock"),
    ("getVariableDeclaration", "variableDeclaration"),
    ("getBlock", "block"),
    ("getThenStatement", "thenStatement"),
    ("getElseStatement", "elseStatement"),
    ("getImportClause", "importClause"),
    ("getModifiers", "modifiers"),
    // The modifiers that are decorators (finding 4414).
    ("getDecorators", "modifiers"),
    ("getCaseBlock", "caseBlock"),
    ("getClauses", "clauses"),
    ("getCondition", "condition"),
    ("getWhenTrue", "whenTrue"),
    ("getWhenFalse", "whenFalse"),
    ("getOperand", "operand"),
    ("getDeclarationList", "declarationList"),
    // A variable statement's are its list's (the host reads them through it).
    ("getDeclarations", "declarations"),
    ("getStatement", "statement"),
    ("getIncrementor", "incrementor"),
    ("getTag", "tag"),
    ("getTemplate", "template"),
    ("getLabel", "label"),
    ("getOpeningElement", "openingElement"),
    ("getClosingElement", "closingElement"),
    ("getJsxChildren", "jsxChildren"),
    ("getTagNameNode", "tagName"),
    // An opening tag's are its attributes node's properties (the host reads them through it).
    ("getAttributes", "attributes"),
];

/// Files whose walk differs from ts-morph's by a known cause, with the finding that holds it: their
/// spans are not compared; their roles are, where the walks have as many nodes. None since finding
/// 3976 ended a JSDoc tag where TypeScript ends it (`sample-jsdoc-forms.ts`, listed before; finding
/// 5774 found the entry left after the fix).
const KNOWN_WALK: [(&str, &str); 0] = [];

/// Files the walk declines, by the reason it gives (a decline, never an answer).
const DECLINED: [(&str, &str); 1] = [("forms/dotted-namespace.ts", "a dotted namespace name")];

/// Accessor answers that differ from ts-morph's by a known cause, by kind and accessor.
const KNOWN_ROLE: [(&str, &str, &str); 0] = [];

#[derive(Default)]
struct Counts {
    files: usize,
    declined: usize,
    nodes: usize,
    spans: usize,
    roles_compared: usize,
    roles_identical: usize,
    roles_known: usize,
    /// Accessors ts-morph's node has whose kind or role the view does not read: refused by name.
    refused: usize,
    /// Accessors whose ts-morph answer is a throw: not an answer to compare.
    throws: usize,
    literals_compared: usize,
    literals_without_text: usize,
}

/// The recordings read: the lab's, the JSDoc names that end in a dot (bug 1132), and the forms of
/// comments and of accessors that were refused or placed otherwise (bug 1134), and the tags a
/// JavaScript file writes its types in (bug 1140), the comment before a directive (bug 1150),
/// a line comment that ends in a space (bug 1151), the comment before a parenthesis (bug 1152), and
/// which nodes have a comment at all (bug 1153); and comments made from JSDoc's grammar, every tag with
/// every kind of type (`replay/ts-comment-grammar.mjs`, 900 by seed 1, those that are judged).
fn cases_paths() -> Vec<PathBuf> {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/ts-view");
    match std::env::var_os("EESS_VIEW_CASES") {
        Some(p) => vec![PathBuf::from(p)],
        None => vec![
            cases.join("views.json"),
            cases.join("names-ending-in-a-dot.json"),
            cases.join("comment-forms.json"),
            cases.join("type-tags.json"),
            cases.join("directive-comments.json"),
            cases.join("line-comments.json"),
            cases.join("parenthesis-comments.json"),
            cases.join("comments-before-nodes.json"),
            cases.join("made-comments.json"),
        ],
    }
}

#[test]
fn the_view_answers_as_ts_morph_answers() {
    let external = std::env::var_os("EESS_VIEW_CASES").is_some();
    let u64s = |v: &Value| -> Vec<i64> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_i64().unwrap())
            .collect()
    };
    let recorded: Vec<Value> = cases_paths()
        .iter()
        .map(|path| {
            let text = std::fs::read_to_string(path).expect("the recorded views");
            serde_json::from_str(&text).expect("JSON")
        })
        .collect();
    assert!(
        recorded
            .iter()
            .all(|r| r["methods"] == recorded[0]["methods"]),
        "each recording asks the same accessors, by the same index"
    );
    let methods: Vec<&str> = recorded[0]["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap())
        .collect();
    let covered: HashMap<&str, &[&str]> = COVERED.iter().copied().collect();
    let mut c = Counts::default();
    let mut differing: Vec<String> = Vec::new();
    let mut declined: Vec<String> = Vec::new();
    let mut known: Vec<String> = Vec::new();
    // The entries of KNOWN_WALK and KNOWN_ROLE a difference was known by: one that none was hides
    // nothing now, and fails the run (finding 0014).
    let mut walks_used: std::collections::BTreeSet<&str> = Default::default();
    let mut roles_used: std::collections::BTreeSet<(&str, &str)> = Default::default();
    let mut untexted: std::collections::BTreeMap<String, usize> = Default::default();
    for file in recorded.iter().flat_map(|r| r["files"].as_array().unwrap()) {
        c.files += 1;
        let name = file["name"].as_str().unwrap();
        let source = file["text"].as_str().unwrap();
        let path = [("f.d.ts", ".d.ts"), ("f.tsx", "x")]
            .iter()
            .find(|(_, ending)| name.ends_with(ending))
            .map_or("f.ts", |(path, _)| path);
        let view = match file_view(path, source) {
            Ok(v) => v,
            Err(reason) => {
                c.declined += 1;
                if !DECLINED.contains(&(name, reason.as_str())) {
                    declined.push(format!("{name}: {reason}"));
                }
                continue;
            }
        };
        let kind_of = |v: &Value, i: usize| -> String {
            let k = v["k"][i].as_u64().unwrap() as usize;
            // `exactKinds` beside `kinds` where one there is named for an older host (bug 1170).
            let kinds = v.get("exactKinds").unwrap_or(&v["kinds"]);
            kinds[k].as_str().unwrap().to_string()
        };
        let n = file["k"].as_array().unwrap().len();
        let got = view["k"].as_array().unwrap().len();
        let known_walk = KNOWN_WALK.iter().any(|(k, _)| name.ends_with(k));
        // In a file whose walk differs by a known cause, the nodes whose children differ.
        let mut touched: std::collections::HashSet<usize> = std::collections::HashSet::new();
        {
            let mut first: Option<String> = None;
            for i in 0..n.max(got) {
                // The view sends each node's full start; ts-morph's `getPos()` of a comment node
                // is its start (the host answers so).
                let comment = i < got && kind_of(&view, i).ends_with("CommentTrivia");
                let pos = if comment { "start" } else { "pos" };
                let same = i < n
                    && i < got
                    && kind_of(file, i) == kind_of(&view, i)
                    && file["pos"][i] == view[pos][i]
                    && file["full"][i] == view["pos"][i]
                    && ["start", "end", "walk"]
                        .iter()
                        .all(|key| file[key][i] == view[key][i]);
                if !same {
                    first = Some(format!(
                        "{name}: node {i} of {n} (view {got}): ts-morph {} {:?}, view {} {:?}",
                        if i < n { kind_of(file, i) } else { "-".into() },
                        ["pos", "full", "start", "end", "walk"].map(|k| file[k][i].clone()),
                        if i < got {
                            kind_of(&view, i)
                        } else {
                            "-".into()
                        },
                        ["pos", "start", "end", "walk"].map(|k| view[k][i].clone()),
                    ));
                    break;
                }
            }
            match first {
                Some(d) if known_walk => {
                    walks_used.extend(
                        KNOWN_WALK
                            .iter()
                            .filter(|(k, _)| name.ends_with(k))
                            .map(|(k, _)| *k),
                    );
                    let walks: Vec<usize> = (0..n.min(got))
                        .filter(|&i| file["walk"][i] != view["walk"][i])
                        .collect();
                    known.push(format!("{d}; walk parents differ at {walks:?}"));
                    for &j in &walks {
                        for key in [&file["walk"][j], &view["walk"][j]] {
                            if let Some(p) = key.as_i64().filter(|&p| p >= 0) {
                                touched.insert(p as usize);
                            }
                        }
                    }
                    if n != got {
                        continue;
                    }
                }
                Some(d) => {
                    differing.push(d);
                    continue;
                }
                None => c.spans += n,
            }
        }
        c.nodes += n;
        // The view's children and roles, as the host reads them.
        let walk = u64s(&view["walk"]);
        let role = u64s(&view["role"]);
        let mut kids: Vec<Vec<usize>> = vec![Vec::new(); got];
        for (j, &p) in walk.iter().enumerate() {
            if p >= 0 {
                kids[p as usize].push(j);
            }
        }
        let filling = |i: usize, wanted: &str| -> Vec<usize> {
            let mut out = Vec::new();
            for &ch in &kids[i] {
                if kind_of(&view, ch) == "SyntaxList" {
                    out.extend(
                        kids[ch]
                            .iter()
                            .copied()
                            .filter(|&e| ROLES[role[e] as usize] == wanted),
                    );
                } else if ROLES[role[ch] as usize] == wanted {
                    out.push(ch);
                }
            }
            out
        };
        // ts-morph's `getMembers()` of a class (`getAllMembers`, `isSupportedClassMember`): a
        // method, property, accessor, constructor or static block; outside an ambient context a
        // method or constructor with no body is left out unless abstract. The host's rule.
        let modifier = |i: usize, wanted: &str| {
            kids[i].iter().any(|&l| {
                kind_of(&view, l) == "SyntaxList"
                    && kids[l].iter().any(|&m| kind_of(&view, m) == wanted)
            })
        };
        let ambient = |mut i: usize| loop {
            if modifier(i, "DeclareKeyword") {
                break true;
            }
            match view["parent"][i].as_i64() {
                Some(p) if p >= 0 => i = p as usize,
                _ => break name.ends_with(".d.ts"),
            }
        };
        let class_member = |m: usize| {
            let kind = kind_of(&view, m);
            match kind.as_str() {
                "PropertyDeclaration"
                | "GetAccessor"
                | "SetAccessor"
                | "ClassStaticBlockDeclaration" => true,
                "MethodDeclaration" | "Constructor" => {
                    !filling(m, "body").is_empty()
                        || (kind == "MethodDeclaration" && modifier(m, "AbstractKeyword"))
                        || ambient(m)
                }
                _ => false,
            }
        };
        let answers = file["a"].as_array().unwrap();
        for (i, answer) in answers.iter().enumerate() {
            let Some(answer) = answer.as_object() else {
                continue;
            };
            let kind = kind_of(file, i);
            for (m, value) in answer {
                let method = methods[m.parse::<usize>().unwrap()];
                let Some(&(_, wanted)) = ROLE_OF.iter().find(|(name, _)| *name == method) else {
                    continue;
                };
                if (method == "getProperties" && kind != "ObjectLiteralExpression")
                    || (method == "getDeclarations" && kind == "VariableStatement")
                    || method == "getAttributes"
                {
                    continue;
                }
                if !covered
                    .get(kind.as_str())
                    .is_some_and(|roles| roles.contains(&wanted))
                {
                    c.refused += 1;
                    continue;
                }
                if value.get("throws").is_some() {
                    c.throws += 1;
                    continue;
                }
                c.roles_compared += 1;
                let mut filled = filling(i, wanted);
                if method == "getMembers" {
                    filled.retain(|&m| class_member(m));
                }
                if method == "getDecorators" {
                    filled.retain(|&m| kind_of(&view, m) == "Decorator");
                }
                let same = match value {
                    Value::Array(list) => {
                        list.iter()
                            .map(|x| x.as_u64().map(|x| x as usize))
                            .collect::<Vec<_>>()
                            == filled.iter().map(|&x| Some(x)).collect::<Vec<_>>()
                    }
                    Value::Null => filled.is_empty(),
                    other => other.as_u64().map(|x| vec![x as usize]) == Some(filled.clone()),
                };
                let role_known = KNOWN_ROLE
                    .iter()
                    .find(|(k, mm, _)| *k == kind && *mm == method);
                if same {
                    c.roles_identical += 1;
                } else if touched.contains(&i) || role_known.is_some() {
                    roles_used.extend(role_known.map(|(k, mm, _)| (*k, *mm)));
                    c.roles_known += 1;
                } else {
                    differing.push(format!(
                        "{name}: node {i} {kind}.{method}(): ts-morph {value}, view {filled:?}"
                    ));
                }
            }
            // The literal's text: what `getLiteralText()` answers.
            let text_at = methods.iter().position(|m| *m == "getLiteralText");
            if let Some(Value::String(wanted)) = text_at.and_then(|at| answer.get(&at.to_string()))
            {
                match view["lit"].get(i.to_string()) {
                    Some(Value::String(got)) => {
                        c.literals_compared += 1;
                        if got != wanted {
                            differing.push(format!(
                                "{name}: node {i} {kind}.getLiteralText(): ts-morph {wanted:?}, view {got:?}"
                            ));
                        }
                    }
                    _ => {
                        c.literals_without_text += 1;
                        *untexted.entry(kind.clone()).or_default() += 1;
                    }
                }
            }
        }
    }
    println!(
        "ts-view: {} files ({} declined), {} nodes ({} with spans and walk compared), accessors: {} compared, {} identical, {} known, {} refused by design, {} throw in ts-morph; literals: {} compared, {} without text (refused)",
        c.files,
        c.declined,
        c.nodes,
        c.spans,
        c.roles_compared,
        c.roles_identical,
        c.roles_known,
        c.refused,
        c.throws,
        c.literals_compared,
        c.literals_without_text,
    );
    println!("  literals without text, by kind: {untexted:?}");
    for d in &declined {
        println!("  declined: {d}");
    }
    for d in &known {
        println!("  known walk difference, first at: {d}");
    }
    for d in differing.iter().take(40) {
        println!("  {d}");
    }
    assert!(c.roles_compared > 0, "no accessor was compared");
    assert!(
        external || declined.is_empty(),
        "{} recorded file(s) declined",
        declined.len()
    );
    assert!(
        differing.is_empty(),
        "{} difference(s) from ts-morph",
        differing.len()
    );
    // Judged against the recorded files, not another set (`external`), where every file is read.
    let stale: Vec<String> = KNOWN_WALK
        .iter()
        .filter(|(k, _)| !walks_used.contains(k))
        .map(|(k, why)| format!("KNOWN_WALK {k} ({why}): no file's walk differs by it now"))
        .chain(
            KNOWN_ROLE
                .iter()
                .filter(|(k, mm, _)| !roles_used.contains(&(*k, *mm)))
                .map(|(k, mm, why)| {
                    format!("KNOWN_ROLE {k}.{mm}() ({why}): no answer differs by it now")
                }),
        )
        .collect();
    assert!(
        external || stale.is_empty(),
        "entries that hide no difference (finding 0014): {stale:?}"
    );
}
