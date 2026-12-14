//! What eess-ts's host read of a file or a value beside the checker, answered here (finding 5956's
//! step 9):
//!
//! - `forEachChildVisits(sourceFile)` (E15): for each node of the file's view, in walk order,
//!   whether TypeScript's `forEachChild` visits it from its parent: `1` or `0` in one text, one
//!   character a node. A syntax list stands for a `NodeArray` `forEachChild` hands as a list, its
//!   elements the nodes of it marked `1`. The host's native view walks `forEachDescendant()` by it,
//!   where it parsed the file again with TypeScript to learn it.
//! - `typeOnlyImports(sourceFile)` (E22): each import declaration of the file, `{start, end,
//!   typeOnly}` (`getStart()`, `getEnd()`, UTF-16), `typeOnly` as eess-ts's `isTypeOnlyImport`
//!   reads it.
//! - `resolveFlag(opts, flag)` (E22): eess-ts's `resolveFlag`, the effective value of a
//!   strict-family flag: its explicit value's truthiness where it is set, else `strict`'s. Each
//!   value is the caller's as the host describes it ([`truthy`]).

use oxc_ast::ast::{ImportDeclarationSpecifier, ImportOrExportKind, Statement};
use serde_json::{Value, json};

use super::{Called, models::source_file};

/// `forEachChildVisits(sourceFile)`: one `1` or `0` a node of the file's walk.
pub(super) fn for_each_child_visits(args: &[Value]) -> Result<Called, String> {
    let held = source_file("forEachChildVisits", args, 0)?;
    let tree = crate::ts_kinds::file_tree(&held.file.path, &held.file.text)?;
    Ok(Called::Value(json!(visits(&tree)), String::new()))
}

/// Whether `forEachChild` visits each node of `tree` from its parent (a syntax list: from the node
/// that holds it), as TypeScript's `forEachChild` and `createChildren` (services) make them: a
/// node's children are what `forEachChild` visits, each `NodeArray` a syntax list, and the tokens
/// between them scanned. What is scanned is punctuation or a keyword no property of the node holds;
/// a JSDoc comment (`jsDoc`) and ts-morph's comment nodes are no child `forEachChild` visits.
pub fn visits(tree: &crate::ts_kinds::Tree) -> String {
    let nodes = &tree.nodes;
    let mut out = String::with_capacity(nodes.len());
    // Inside a JSDoc comment, nothing is visited: `forEachChild` never enters one.
    let mut in_doc = vec![false; nodes.len()];
    // Each node's child walked last so far: a child's sibling before it.
    let mut last: Vec<Option<usize>> = vec![None; nodes.len()];
    for (i, node) in nodes.iter().enumerate() {
        let parent = tree.walk_parent(i);
        let doc = parent.is_some_and(|p| in_doc[p] || nodes[p].kind == "JSDoc");
        in_doc[i] = doc;
        let before = parent
            .and_then(|p| last[p].replace(i))
            .map(|b| nodes[b].kind);
        let visited = match (node.kind, parent) {
            (_, None) => true,
            ("SyntaxList", _) => true,
            ("JSDoc" | "SingleLineCommentTrivia" | "MultiLineCommentTrivia", _) => false,
            _ if doc => false,
            (kind, Some(p)) if nodes[p].kind == "SyntaxList" => !kind.ends_with("Token"),
            // A mapped type's `+` or `-` is its `readonlyToken` or `questionToken`, and the
            // `readonly` or `?` after it is scanned.
            ("ReadonlyKeyword" | "QuestionToken", Some(p))
                if nodes[p].kind == "MappedType"
                    && matches!(before, Some("PlusToken" | "MinusToken")) =>
            {
                false
            }
            (kind, Some(p)) => held_by(nodes[p].kind, kind),
        };
        out.push(if visited { '1' } else { '0' });
    }
    out
}

/// Whether a child of kind `kind`, not in a list, is one a property of its parent of kind `parent`
/// holds (`forEachChildTable`): every node, identifier and literal; a keyword that is a type or an
/// expression; and the tokens the table names.
fn held_by(parent: &str, kind: &str) -> bool {
    if parent == "BinaryExpression" {
        // `left`, `operatorToken`, `right`: nothing is scanned.
        return true;
    }
    if !kind.ends_with("Token") && !kind.ends_with("Keyword") {
        return true;
    }
    match kind {
        "VoidKeyword" => parent != "VoidExpression",
        "ImportKeyword" => parent == "CallExpression",
        // A `this` type holds no property: its keyword is scanned.
        "ThisKeyword" => parent != "ThisType",
        "AnyKeyword" | "BigIntKeyword" | "BooleanKeyword" | "IntrinsicKeyword" | "NeverKeyword"
        | "NumberKeyword" | "ObjectKeyword" | "StringKeyword" | "SymbolKeyword"
        | "UndefinedKeyword" | "UnknownKeyword" | "SuperKeyword" | "NullKeyword"
        | "TrueKeyword" | "FalseKeyword" => true,
        _ => TOKENS_HELD
            .iter()
            .any(|(p, kinds)| *p == parent && kinds.contains(&kind)),
    }
}

/// The tokens a property of a node holds (`questionToken`, `exclamationToken`, `dotDotDotToken`,
/// `asteriskToken`, `equalsGreaterThanToken`, `questionDotToken`, `colonToken`, `equalsToken`,
/// `readonlyToken`, `assertsModifier`, `awaitModifier`, `endOfFileToken`), by the node's kind.
const TOKENS_HELD: &[(&str, &[&str])] = &[
    ("ConditionalExpression", &["QuestionToken", "ColonToken"]),
    ("ArrowFunction", &["EqualsGreaterThanToken"]),
    ("Parameter", &["DotDotDotToken", "QuestionToken"]),
    ("BindingElement", &["DotDotDotToken"]),
    ("NamedTupleMember", &["DotDotDotToken", "QuestionToken"]),
    ("JsxExpression", &["DotDotDotToken"]),
    (
        "PropertyDeclaration",
        &["QuestionToken", "ExclamationToken"],
    ),
    ("PropertySignature", &["QuestionToken"]),
    ("PropertyAssignment", &["QuestionToken", "ExclamationToken"]),
    (
        "ShorthandPropertyAssignment",
        &["QuestionToken", "ExclamationToken", "EqualsToken"],
    ),
    ("VariableDeclaration", &["ExclamationToken"]),
    (
        "MethodDeclaration",
        &["AsteriskToken", "QuestionToken", "ExclamationToken"],
    ),
    ("MethodSignature", &["QuestionToken"]),
    ("FunctionDeclaration", &["AsteriskToken"]),
    ("FunctionExpression", &["AsteriskToken"]),
    ("YieldExpression", &["AsteriskToken"]),
    (
        "MappedType",
        &[
            "ReadonlyKeyword",
            "PlusToken",
            "MinusToken",
            "QuestionToken",
        ],
    ),
    ("PropertyAccessExpression", &["QuestionDotToken"]),
    ("ElementAccessExpression", &["QuestionDotToken"]),
    ("CallExpression", &["QuestionDotToken"]),
    ("TaggedTemplateExpression", &["QuestionDotToken"]),
    ("TypePredicate", &["AssertsKeyword"]),
    ("ForOfStatement", &["AwaitKeyword"]),
    ("SourceFile", &["EndOfFileToken"]),
];

/// `typeOnlyImports(sourceFile)`: each import declaration, top-level or in a module block, with
/// its span and whether it is type-only as `isTypeOnlyImport` reads it: `import type …`, else no
/// default and no namespace import and at least one named import, each `type`.
pub(super) fn type_only_imports(args: &[Value]) -> Result<Called, String> {
    use oxc_ast_visit::{Visit, walk};
    struct Imports(Vec<(u32, u32, bool)>);
    impl<'a> Visit<'a> for Imports {
        fn visit_statement(&mut self, it: &Statement<'a>) {
            if let Statement::ImportDeclaration(d) = it {
                let type_only = d.import_kind == ImportOrExportKind::Type
                    || d.specifiers.as_ref().is_some_and(|all| {
                        !all.is_empty()
                            && all.iter().all(|s| match s {
                                ImportDeclarationSpecifier::ImportSpecifier(s) => {
                                    s.import_kind == ImportOrExportKind::Type
                                }
                                _ => false,
                            })
                    });
                self.0.push((d.span.start, d.span.end, type_only));
            }
            walk::walk_statement(self, it);
        }
    }
    let held = source_file("typeOnlyImports", args, 0)?;
    let found = super::models::parsed(&held, |program, _| {
        let mut imports = Imports(Vec::new());
        imports.visit_program(program);
        Ok(imports.0)
    })?;
    let at = crate::host_view::Utf16At::of(&held.file.text);
    let utf16 = |b: u32| {
        at.at(b)
            .ok_or_else(|| format!("{}: an offset past its text", held.file.path))
    };
    let mut out = Vec::with_capacity(found.len());
    for (start, end, type_only) in found {
        out.push(json!({ "start": utf16(start)?, "end": utf16(end)?, "typeOnly": type_only }));
    }
    Ok(Called::Value(Value::Array(out), String::new()))
}

/// `resolveFlag(opts, flag)`: `opts[flag]`'s truthiness where it is not `undefined`, else
/// `opts.strict`'s. `opts` holds what the host read of the caller's options, each value as JSON
/// holds it or described ([`is_undefined`]); a member it lacks is `undefined`.
pub(super) fn resolve_flag(args: &[Value]) -> Result<Called, String> {
    let opts = args
        .first()
        .and_then(Value::as_object)
        .ok_or("resolveFlag(): options that are not an object")?;
    let flag = args
        .get(1)
        .and_then(Value::as_str)
        .ok_or("resolveFlag(): a flag that is not a text")?;
    let undefined = json!({ "$undefined": true });
    let explicit = opts.get(flag).unwrap_or(&undefined);
    let resolved = if is_undefined(explicit) {
        truthy(opts.get("strict").unwrap_or(&undefined))
    } else {
        truthy(explicit)
    };
    Ok(Called::Value(json!(resolved), String::new()))
}

/// A value the host hands as it is where JSON holds it, else described: `{"$undefined": true}`,
/// `{"$number": "NaN" | "Infinity" | "-Infinity"}`, `{"$bigint": "<digits>"}`, `{"$typeof":
/// "object" | "function" | "symbol"}`. Whether it is `undefined`.
fn is_undefined(v: &Value) -> bool {
    v.get("$undefined").is_some()
}

/// JavaScript's truthiness of a value the host describes ([`is_undefined`]'s forms).
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) => true,
        Value::Object(o) => {
            if o.contains_key("$undefined") {
                false
            } else if let Some(n) = o.get("$number").and_then(Value::as_str) {
                n != "NaN"
            } else if let Some(b) = o.get("$bigint").and_then(Value::as_str) {
                !b.trim_start_matches('-').trim_start_matches('0').is_empty()
            } else {
                // `{"$typeof"}` (an object, a function, a symbol), or an object JSON holds.
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(text: &str, file: &str) -> Value {
        json!({ "$node": { "file": file, "text": text, "kind": "SourceFile", "start": 0, "end": text.encode_utf16().count() } })
    }

    fn value(c: Called) -> Value {
        match c {
            Called::Value(v, _) => v,
            _ => panic!("not a value"),
        }
    }

    #[test]
    fn type_only_imports_read_as_is_type_only_import() {
        let text = "import type { A } from './a'\nimport { type A as B } from './a'\nimport { type A, b } from './a'\nimport D, { type E } from './a'\nimport * as N from './a'\nimport './a'\nimport {} from './a'\ndeclare module 'm' { import type { Q } from 'q' }\n// é\nimport type Z from './z'\n";
        let got = value(type_only_imports(&[node(text, "/p/a.ts")]).unwrap());
        let flags: Vec<bool> = got
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["typeOnly"].as_bool().unwrap())
            .collect();
        assert_eq!(
            flags,
            [true, true, false, false, false, false, false, true, true]
        );
        // The last starts after a character of two UTF-8 bytes and one UTF-16 unit.
        let last = got.as_array().unwrap().last().unwrap().clone();
        let start = text.find("import type Z").unwrap() as u64 - 1;
        assert_eq!(last["start"], json!(start));
    }

    #[test]
    fn resolve_flag_reads_the_explicit_value_then_strict() {
        let flag = "noImplicitAny";
        let r = |explicit: Option<Value>, strict: Option<Value>| {
            let mut opts = serde_json::Map::new();
            if let Some(v) = explicit {
                opts.insert(flag.to_string(), v);
            }
            if let Some(v) = strict {
                opts.insert("strict".to_string(), v);
            }
            value(resolve_flag(&[Value::Object(opts), json!(flag)]).unwrap())
        };
        let undefined = json!({ "$undefined": true });
        assert_eq!(r(None, Some(json!(true))), json!(true));
        assert_eq!(r(Some(undefined.clone()), Some(json!(true))), json!(true));
        assert_eq!(r(None, None), json!(false));
        assert_eq!(r(Some(json!(false)), Some(json!(true))), json!(false));
        assert_eq!(r(Some(json!(null)), Some(json!(true))), json!(false));
        assert_eq!(r(Some(json!(0)), Some(json!(true))), json!(false));
        assert_eq!(r(Some(json!("x")), Some(json!(false))), json!(true));
        assert_eq!(r(Some(json!({ "$typeof": "function" })), None), json!(true));
        assert_eq!(
            r(Some(json!({ "$number": "NaN" })), Some(json!(true))),
            json!(false)
        );
        assert_eq!(
            r(Some(json!({ "$bigint": "0" })), Some(json!(true))),
            json!(false)
        );
        assert_eq!(
            r(Some(json!({ "$bigint": "-10" })), Some(json!(false))),
            json!(true)
        );
        assert_eq!(r(Some(json!({ "a": 1 })), None), json!(true));
        assert!(resolve_flag(&[json!([]), json!(flag)]).is_err());
    }

    #[test]
    fn a_visit_is_a_node_a_property_holds() {
        let text = "export const f = async (a?: number, ...b: string[]): Promise<void> => a ? b : void 0\nlet x = y?.z!, w = -1 + 2\nclass C { m(): this { return this } }\ntype M = { -readonly [K in keyof C]+?: C[K] }\n";
        let tree = crate::ts_kinds::file_tree("/p/a.ts", text).unwrap();
        let v = visits(&tree);
        let kinds: Vec<(&str, char)> = tree
            .nodes
            .iter()
            .zip(v.chars())
            .filter(|(n, _)| n.kind.ends_with("Token") || n.kind.ends_with("Keyword"))
            .map(|(n, c)| (n.kind, c))
            .collect();
        let visited: Vec<&str> = kinds
            .iter()
            .filter(|(_, c)| *c == '1')
            .map(|(k, _)| *k)
            .collect();
        assert_eq!(
            visited,
            [
                "ExportKeyword",
                "AsyncKeyword",
                "QuestionToken",
                "NumberKeyword",
                "DotDotDotToken",
                "StringKeyword",
                "VoidKeyword",
                "EqualsGreaterThanToken",
                "QuestionToken",
                "ColonToken",
                "QuestionDotToken",
                "PlusToken",
                "ThisKeyword",
                "MinusToken",
                "PlusToken",
                "EndOfFileToken",
            ],
            "{kinds:?}"
        );
    }
}
