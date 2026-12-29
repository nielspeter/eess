//! The view of a file a hand-written eess-ts function reads across the callback (finding 4282,
//! decision record 4340): ts-morph's `getDescendants()` walk, rebuilt natively
//! ([`crate::ts_kinds::file_tree`], findings 3925 and 3975), with each node's place in its parent
//! (its role: the property of TypeScript's node that holds it, `expression`, `arguments`, `name`,
//! …) and the cooked text of each literal. The host makes a ts-morph-shaped object of a node from
//! it: kind, text, spans, parent, children and descendants come from the walk; an accessor
//! (`getExpression()`, `getArguments()`, `getName()`, …) is the child the role names.
//!
//! A node of a kind whose roles are not read here answers no accessor: [`COVERED`] says which
//! kinds do, and the host refuses any other by name (`EessViewError`), never a guess.
//!
//! The call the engine makes (`eess-plan/1`, `eess-ts-host-call`), one per hand-written condition
//! of a rule, after the engine selected its elements:
//!
//!   {"call": "evaluate", "fn": id, "elements": [{"file", "node"}…], "files": [view…], "context"}
//!       → {"violations": [finding…]}       what the condition returned
//!       → {"declined": "<why>"}            the view refused a method (`EessViewError`)
//!       → {"threw": "<message>"}           the adopter's function threw
//!
//! and one per hand-written predicate of a `functions()` rule's selection, before the rule is
//! judged, with the functions the rest of the selection keeps:
//!
//!   {"call": "test", "fn": id, "elements": [{"file", "node", "fn", "name"}…], "files": [view…]}
//!       → {"results": [bool…]}             the predicate's `test`, element by element
//!
//! and one per hand-written matcher of a `calls()` condition, with every candidate node under the
//! selected calls' arguments ([`matched`]):
//!
//!   {"call": "matches", "fn": id, "elements": [{"file", "node"}…], "files": [view…]}
//!       → {"results": [bool…]}             the matcher's `matches`, node by node
//!
//! and one per type read of a `functions()` condition or predicate (`haveReturnTypeMatching`,
//! `followPattern`, `haveReturnType`, …), with the functions it reads, for their types as
//! TypeScript's own checker gives them (decision 4344, [`crate::type_reads`]):
//!
//!   {"call": "typeReads", "read": {…}, "elements": [{"file", "node", "fn", "name"}…], "files"}
//!       → {"results": [answer…]}
//!
//! Every call carries the rule's project (`"project": {"tsconfig": <absolute path>}`, or
//! `{"tsconfigs": […]}` for a `workspace()`, `null` for none): a function that reads a type
//! (`getType()`, `getSymbol()`, `getBaseClass()`, `getReturnType()`) is answered by the
//! TypeScript checker the host builds for that tsconfig on the first such read of a handle, and
//! keeps with the handle's views (finding 4415). A node the checker names in a file the host was
//! not sent is mapped back by asking for that file's view (`{"wants": [path…]}`): the engine sends
//! it and asks the same call again ([`Asking::ask`]).
//!
//! A function is handed as the node eess-ts's `ArchFunction.getNode()` names (`node`), the
//! function-like node its body and parameters are read from (`fn`, `null` for none), and the name
//! eess-ts gives it (`name`), which the engine computes as it does for its findings.
//!
//! `files` holds the view of each file an element lies in that this host has not been sent (or
//! was sent with another text): once per handle ([`Sent`]). A refusal or a throw declines the
//! rule by that reason; nothing is judged in its place.
//!
//! Every call names the read the rule is judged on by its content (`"content"`,
//! [`crate::project::Project::content`]): the host hands out no view of another read, and refuses
//! an answer about the project of another content inside the call (the project changed while the
//! rule ran). Where the read holds another text of a file the host was sent, the first call or
//! answer that hands it views says first to forget every view it holds (`"forget": true`,
//! [`Sent::meet`], spike 0726).
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use oxc_allocator::Allocator;
use oxc_ast::ast::{StringLiteral, TSTemplateLiteralType, TemplateLiteral};
use oxc_ast_visit::Visit;
use serde_json::{Value, json};

use crate::ts_kinds::{DOES_NOT_PARSE, Tree, file_tree};

mod class_search;
mod matched;
pub use class_search::{HostSearch, Positions};
pub use matched::{HostKey, HostMatcher, Keys, candidates};

/// The roles, by number: 0 is none.
pub const ROLES: [&str; 51] = [
    "",
    "expression",
    "arguments",
    "name",
    "initializer",
    "type",
    "properties",
    "parameters",
    "body",
    "left",
    "operatorToken",
    "right",
    "head",
    "templateSpans",
    "literal",
    "moduleSpecifier",
    "statements",
    "members",
    "heritageClauses",
    "types",
    "typeArguments",
    "argumentExpression",
    "elements",
    "importClause",
    "token",
    "tryBlock",
    "catchClause",
    "finallyBlock",
    "variableDeclaration",
    "block",
    "thenStatement",
    "elseStatement",
    "modifiers",
    "caseBlock",
    "clauses",
    "condition",
    "whenTrue",
    "whenFalse",
    "operand",
    "declarationList",
    "declarations",
    "statement",
    "incrementor",
    "tag",
    "template",
    "label",
    "openingElement",
    "closingElement",
    "jsxChildren",
    "tagName",
    "attributes",
];

/// The kinds whose roles this module reads, and the roles each can have.
pub const COVERED: [(&str, &[&str]); 79] = [
    ("SourceFile", &["statements"]),
    ("Block", &["statements"]),
    (
        "CallExpression",
        &["expression", "typeArguments", "arguments"],
    ),
    (
        "NewExpression",
        &["expression", "typeArguments", "arguments"],
    ),
    ("PropertyAccessExpression", &["expression", "name"]),
    (
        "ElementAccessExpression",
        &["expression", "argumentExpression"],
    ),
    ("VariableDeclaration", &["name", "type", "initializer"]),
    ("PropertyAssignment", &["name", "initializer"]),
    ("ShorthandPropertyAssignment", &["name"]),
    (
        "PropertyDeclaration",
        &["modifiers", "name", "type", "initializer"],
    ),
    ("PropertySignature", &["modifiers", "name", "type"]),
    ("Parameter", &["modifiers", "name", "type", "initializer"]),
    ("ObjectLiteralExpression", &["properties"]),
    ("ArrayLiteralExpression", &["elements"]),
    ("BinaryExpression", &["left", "operatorToken", "right"]),
    ("TemplateExpression", &["head", "templateSpans"]),
    ("TemplateSpan", &["expression", "literal"]),
    ("ImportDeclaration", &["importClause", "moduleSpecifier"]),
    ("ExportDeclaration", &["moduleSpecifier"]),
    (
        "ClassDeclaration",
        &["modifiers", "name", "heritageClauses", "members"],
    ),
    (
        "ClassExpression",
        &["modifiers", "name", "heritageClauses", "members"],
    ),
    ("HeritageClause", &["token", "types"]),
    (
        "ExpressionWithTypeArguments",
        &["expression", "typeArguments"],
    ),
    (
        "MethodDeclaration",
        &["modifiers", "name", "parameters", "type", "body"],
    ),
    (
        "GetAccessor",
        &["modifiers", "name", "parameters", "type", "body"],
    ),
    (
        "SetAccessor",
        &["modifiers", "name", "parameters", "type", "body"],
    ),
    ("Constructor", &["modifiers", "parameters", "body"]),
    (
        "FunctionDeclaration",
        &["modifiers", "name", "parameters", "type", "body"],
    ),
    (
        "ArrowFunction",
        &["modifiers", "parameters", "type", "body"],
    ),
    (
        "FunctionExpression",
        &["modifiers", "name", "parameters", "type", "body"],
    ),
    ("VariableStatement", &["modifiers", "declarationList"]),
    ("InterfaceDeclaration", &["modifiers", "name"]),
    ("TypeAliasDeclaration", &["modifiers", "name"]),
    ("EnumDeclaration", &["modifiers", "name"]),
    ("AsExpression", &["expression", "type"]),
    ("SatisfiesExpression", &["expression", "type"]),
    ("ParenthesizedExpression", &["expression"]),
    ("AwaitExpression", &["expression"]),
    ("NonNullExpression", &["expression"]),
    ("SpreadElement", &["expression"]),
    ("Decorator", &["expression"]),
    ("ExpressionStatement", &["expression"]),
    ("ReturnStatement", &["expression"]),
    ("ThrowStatement", &["expression"]),
    (
        "IfStatement",
        &["expression", "thenStatement", "elseStatement"],
    ),
    ("TryStatement", &["tryBlock", "catchClause", "finallyBlock"]),
    ("CatchClause", &["variableDeclaration", "block"]),
    ("TypeOfExpression", &["expression"]),
    ("SwitchStatement", &["expression", "caseBlock"]),
    ("CaseBlock", &["clauses"]),
    ("CaseClause", &["expression", "statements"]),
    ("DefaultClause", &["statements"]),
    (
        "ConditionalExpression",
        &["condition", "whenTrue", "whenFalse"],
    ),
    ("PrefixUnaryExpression", &["operand"]),
    ("PostfixUnaryExpression", &["operand"]),
    ("VoidExpression", &["expression"]),
    ("DeleteExpression", &["expression"]),
    ("YieldExpression", &["expression"]),
    ("SpreadAssignment", &["expression"]),
    ("ComputedPropertyName", &["expression"]),
    ("ExportAssignment", &["expression"]),
    ("TypeAssertionExpression", &["type", "expression"]),
    ("VariableDeclarationList", &["declarations"]),
    ("WhileStatement", &["expression", "statement"]),
    ("DoStatement", &["statement", "expression"]),
    (
        "ForOfStatement",
        &["initializer", "expression", "statement"],
    ),
    (
        "ForInStatement",
        &["initializer", "expression", "statement"],
    ),
    (
        "ForStatement",
        &["initializer", "condition", "incrementor", "statement"],
    ),
    ("LabeledStatement", &["label", "statement"]),
    (
        "TaggedTemplateExpression",
        &["tag", "typeArguments", "template"],
    ),
    (
        "JsxElement",
        &["openingElement", "jsxChildren", "closingElement"],
    ),
    ("JsxFragment", &["jsxChildren"]),
    ("JsxOpeningElement", &["tagName", "attributes"]),
    ("JsxSelfClosingElement", &["tagName", "attributes"]),
    ("JsxClosingElement", &["tagName"]),
    ("JsxAttributes", &["properties"]),
    ("JsxAttribute", &["name", "initializer"]),
    ("JsxSpreadAttribute", &["expression"]),
    ("JsxExpression", &["expression"]),
];

/// The kinds a declaration's name can be, as ts-morph's `getNameNode()` finds it.
const NAME_KINDS: [&str; 8] = [
    "Identifier",
    "PrivateIdentifier",
    "StringLiteral",
    "NumericLiteral",
    "ComputedPropertyName",
    "NoSubstitutionTemplateLiteral",
    "ObjectBindingPattern",
    "ArrayBindingPattern",
];

/// What TypeScript's `modifiers` holds besides decorators (`isModifierKind`).
const MODIFIER_KEYWORDS: [&str; 15] = [
    "AbstractKeyword",
    "AccessorKeyword",
    "AsyncKeyword",
    "ConstKeyword",
    "DeclareKeyword",
    "DefaultKeyword",
    "ExportKeyword",
    "InKeyword",
    "PublicKeyword",
    "PrivateKeyword",
    "ProtectedKeyword",
    "ReadonlyKeyword",
    "OutKeyword",
    "OverrideKeyword",
    "StaticKeyword",
];

fn role_of(name: &str) -> u8 {
    ROLES
        .iter()
        .position(|r| *r == name)
        .and_then(|p| u8::try_from(p).ok())
        .unwrap_or(0)
}

/// The walk's children of each node, in order, JSDoc left out: what the roles are read from.
fn children(tree: &Tree) -> Vec<Vec<usize>> {
    let mut kids: Vec<Vec<usize>> = vec![Vec::new(); tree.nodes.len()];
    for (i, node) in tree.nodes.iter().enumerate() {
        if let Some(p) = tree.walk_parent(i)
            && node.kind != "JSDoc"
        {
            kids[p].push(i);
        }
    }
    kids
}

/// Each node's role in its parent, read off the walk: which child fills which of TypeScript's
/// properties follows from the tokens around it (`after("ColonToken")` is a declaration's type).
fn roles(tree: &Tree, kids: &[Vec<usize>]) -> Vec<u8> {
    let mut role = vec![0u8; tree.nodes.len()];
    let kind = |i: usize| tree.nodes[i].kind;
    // A list's elements: ts-morph's comment nodes are no element (`getStatements()`, not
    // `…WithComments()`).
    let elements = |list: usize| -> Vec<usize> {
        if kind(list) != "SyntaxList" {
            return Vec::new();
        }
        kids[list]
            .iter()
            .copied()
            .filter(|&c| {
                !matches!(
                    kind(c),
                    "CommaToken" | "SingleLineCommentTrivia" | "MultiLineCommentTrivia"
                )
            })
            .collect()
    };
    // A node's modifiers (`getModifiers()`, decorators included, finding 4414): its first child,
    // a list of decorators and modifier keywords only.
    let modifiers = |k: &[usize]| -> Option<usize> {
        let list = *k.first()?;
        let all = elements(list);
        (!all.is_empty()
            && all
                .iter()
                .all(|&c| kind(c) == "Decorator" || MODIFIER_KEYWORDS.contains(&kind(c))))
        .then_some(list)
    };
    for (i, k) in kids.iter().enumerate() {
        let modified = modifiers(k);
        if let Some(list) = modified {
            for e in elements(list) {
                role[e] = role_of("modifiers");
            }
        }
        let mut set = |j: usize, name: &str| role[j] = role_of(name);
        // The child right after the first child of a kind.
        let after = |token: &str| -> Option<usize> {
            let at = k.iter().position(|&c| kind(c) == token)?;
            k.get(at + 1).copied()
        };
        let first_of = |wanted: &str| k.iter().copied().find(|&c| kind(c) == wanted);
        let list_after =
            |token: &str| -> Vec<usize> { after(token).map(elements).unwrap_or_default() };
        let first_name = || k.iter().copied().find(|&c| NAME_KINDS.contains(&kind(c)));
        match kind(i) {
            "SourceFile" => {
                if let Some(&list) = k.first() {
                    for e in elements(list) {
                        set(e, "statements");
                    }
                }
            }
            "Block" => {
                for e in list_after("OpenBraceToken") {
                    set(e, "statements");
                }
            }
            "CallExpression" | "NewExpression" => {
                let callee = if kind(i) == "NewExpression" {
                    after("NewKeyword")
                } else {
                    k.first().copied()
                };
                if let Some(c) = callee {
                    set(c, "expression");
                }
                for e in list_after("LessThanToken") {
                    set(e, "typeArguments");
                }
                for e in list_after("OpenParenToken") {
                    set(e, "arguments");
                }
            }
            "PropertyAccessExpression" => {
                if let (Some(&first), Some(&last)) = (k.first(), k.last()) {
                    set(first, "expression");
                    set(last, "name");
                }
            }
            "ElementAccessExpression" => {
                if let Some(&first) = k.first() {
                    set(first, "expression");
                }
                if let Some(a) = after("OpenBracketToken") {
                    set(a, "argumentExpression");
                }
            }
            "VariableDeclaration" | "PropertyDeclaration" | "PropertySignature" | "Parameter" => {
                // A parameter of a JSDoc `function(string, number)` type is its type alone.
                let in_jsdoc_type = kind(i) == "Parameter"
                    && tree
                        .walk_parent(i)
                        .and_then(|list| tree.walk_parent(list))
                        .is_some_and(|f| kind(f) == "JSDocFunctionType");
                if in_jsdoc_type && !k.iter().any(|&c| kind(c) == "ColonToken") {
                    if let Some(&t) = k.last() {
                        set(t, "type");
                    }
                    continue;
                }
                if let Some(n) = first_name() {
                    set(n, "name");
                }
                if let Some(t) = after("ColonToken") {
                    set(t, "type");
                }
                if let Some(v) = after("EqualsToken") {
                    set(v, "initializer");
                }
            }
            "PropertyAssignment" => {
                if let Some(n) = first_name() {
                    set(n, "name");
                }
                if let Some(v) = after("ColonToken") {
                    set(v, "initializer");
                }
            }
            "ShorthandPropertyAssignment" => {
                if let Some(n) = first_name() {
                    set(n, "name");
                }
            }
            "ObjectLiteralExpression" => {
                for e in list_after("OpenBraceToken") {
                    set(e, "properties");
                }
            }
            "ArrayLiteralExpression" => {
                for e in list_after("OpenBracketToken") {
                    set(e, "elements");
                }
            }
            "BinaryExpression" => {
                if let [l, o, r] = k.as_slice() {
                    set(*l, "left");
                    set(*o, "operatorToken");
                    set(*r, "right");
                }
            }
            "TemplateExpression" => {
                if let Some(&h) = k.first() {
                    set(h, "head");
                }
                if let Some(&list) = k.get(1) {
                    for e in elements(list) {
                        set(e, "templateSpans");
                    }
                }
            }
            "TemplateSpan" => {
                if let [e, l] = k.as_slice() {
                    set(*e, "expression");
                    set(*l, "literal");
                }
            }
            "ImportDeclaration" => {
                if let Some(c) = first_of("ImportClause") {
                    set(c, "importClause");
                }
                if let Some(s) = first_of("StringLiteral") {
                    set(s, "moduleSpecifier");
                }
            }
            // `export … from "x"`: the specifier, a child of the declaration (finding 4791).
            "ExportDeclaration" => {
                if let Some(s) = first_of("StringLiteral") {
                    set(s, "moduleSpecifier");
                }
            }
            // An interface's, a type alias's and an enum's name: the identifier after its keyword
            // (finding 4791: a module's exported declarations are named by `getName()`).
            "InterfaceDeclaration" | "TypeAliasDeclaration" | "EnumDeclaration" => {
                let keyword = match kind(i) {
                    "InterfaceDeclaration" => "InterfaceKeyword",
                    "TypeAliasDeclaration" => "TypeKeyword",
                    _ => "EnumKeyword",
                };
                if let Some(n) = after(keyword).filter(|&n| kind(n) == "Identifier") {
                    set(n, "name");
                }
            }
            "ClassDeclaration" | "ClassExpression" => {
                if let Some(n) = after("ClassKeyword").filter(|&n| kind(n) == "Identifier") {
                    set(n, "name");
                }
                // The heritage clauses are the list before the `{`, the members the list after.
                if let Some(open) = k.iter().position(|&c| kind(c) == "OpenBraceToken") {
                    if let Some(&list) = open.checked_sub(1).and_then(|b| k.get(b))
                        && elements(list).iter().all(|&e| kind(e) == "HeritageClause")
                    {
                        for e in elements(list) {
                            set(e, "heritageClauses");
                        }
                    }
                    if let Some(&list) = k.get(open + 1) {
                        for e in elements(list) {
                            set(e, "members");
                        }
                    }
                }
            }
            "HeritageClause" => {
                if let Some(&t) = k.first() {
                    set(t, "token");
                }
                if let Some(&list) = k.get(1) {
                    for e in elements(list) {
                        set(e, "types");
                    }
                }
            }
            "ExpressionWithTypeArguments" => {
                if let Some(&e) = k.first() {
                    set(e, "expression");
                }
                for e in list_after("LessThanToken") {
                    set(e, "typeArguments");
                }
            }
            "MethodDeclaration"
            | "GetAccessor"
            | "SetAccessor"
            | "Constructor"
            | "FunctionDeclaration"
            | "ArrowFunction"
            | "FunctionExpression" => {
                let open = k.iter().position(|&c| kind(c) == "OpenParenToken");
                if kind(i) != "ArrowFunction" && kind(i) != "Constructor" {
                    let before = open.unwrap_or(k.len());
                    if let Some(n) = k[..before]
                        .iter()
                        .copied()
                        .find(|&c| NAME_KINDS.contains(&kind(c)))
                    {
                        set(n, "name");
                    }
                }
                match open {
                    Some(open) => {
                        if let Some(&list) = k.get(open + 1) {
                            for e in elements(list) {
                                set(e, "parameters");
                            }
                        }
                        // `(…): T`: the type after the `)`.
                        let close = k.iter().position(|&c| kind(c) == "CloseParenToken");
                        if let Some(close) = close
                            && k.get(close + 1).is_some_and(|&c| kind(c) == "ColonToken")
                            && let Some(&t) = k.get(close + 2)
                        {
                            set(t, "type");
                        }
                    }
                    // `x => …`: one parameter, in a list of its own (after `async`'s).
                    None => {
                        let at = usize::from(modified.is_some());
                        if let Some(&list) = k.get(at) {
                            for e in elements(list) {
                                set(e, "parameters");
                            }
                        }
                    }
                }
                let body = if kind(i) == "ArrowFunction" {
                    after("EqualsGreaterThanToken")
                } else {
                    k.last().copied().filter(|&b| kind(b) == "Block")
                };
                if let Some(b) = body {
                    set(b, "body");
                }
            }
            "AsExpression" | "SatisfiesExpression" => {
                if let [e, _, t] = k.as_slice() {
                    set(*e, "expression");
                    set(*t, "type");
                }
            }
            "ParenthesizedExpression" => {
                if let Some(e) = after("OpenParenToken") {
                    set(e, "expression");
                }
            }
            "AwaitExpression" => {
                if let Some(e) = after("AwaitKeyword") {
                    set(e, "expression");
                }
            }
            "TypeOfExpression" => {
                if let Some(e) = after("TypeOfKeyword") {
                    set(e, "expression");
                }
            }
            "SpreadElement" => {
                if let Some(e) = after("DotDotDotToken") {
                    set(e, "expression");
                }
            }
            "Decorator" => {
                if let Some(e) = after("AtToken") {
                    set(e, "expression");
                }
            }
            "NonNullExpression" | "ExpressionStatement" => {
                if let Some(&e) = k.first() {
                    set(e, "expression");
                }
            }
            "ReturnStatement" | "ThrowStatement" => {
                if let Some(e) = k.get(1).copied().filter(|&e| kind(e) != "SemicolonToken") {
                    set(e, "expression");
                }
            }
            "IfStatement" => {
                if let Some(e) = after("OpenParenToken") {
                    set(e, "expression");
                }
                if let Some(t) = after("CloseParenToken") {
                    set(t, "thenStatement");
                }
                if let Some(e) = after("ElseKeyword") {
                    set(e, "elseStatement");
                }
            }
            "TryStatement" => {
                if let Some(b) = after("TryKeyword") {
                    set(b, "tryBlock");
                }
                if let Some(c) = first_of("CatchClause") {
                    set(c, "catchClause");
                }
                if let Some(b) = after("FinallyKeyword") {
                    set(b, "finallyBlock");
                }
            }
            "SwitchStatement" => {
                if let Some(e) = after("OpenParenToken") {
                    set(e, "expression");
                }
                if let Some(b) = first_of("CaseBlock") {
                    set(b, "caseBlock");
                }
            }
            "CaseBlock" => {
                for e in list_after("OpenBraceToken") {
                    set(e, "clauses");
                }
            }
            "CaseClause" | "DefaultClause" => {
                if let Some(e) = after("CaseKeyword") {
                    set(e, "expression");
                }
                for e in list_after("ColonToken") {
                    set(e, "statements");
                }
            }
            "ConditionalExpression" => {
                if let Some(&c) = k.first() {
                    set(c, "condition");
                }
                if let Some(t) = after("QuestionToken") {
                    set(t, "whenTrue");
                }
                if let Some(f) = after("ColonToken") {
                    set(f, "whenFalse");
                }
            }
            "PrefixUnaryExpression" => {
                if let Some(&o) = k.last() {
                    set(o, "operand");
                }
            }
            "PostfixUnaryExpression" => {
                if let Some(&o) = k.first() {
                    set(o, "operand");
                }
            }
            "VoidExpression" | "DeleteExpression" => {
                if let Some(&e) = k.last() {
                    set(e, "expression");
                }
            }
            "YieldExpression" => {
                if let Some(&e) = k
                    .last()
                    .filter(|&&e| !matches!(kind(e), "YieldKeyword" | "AsteriskToken"))
                {
                    set(e, "expression");
                }
            }
            "SpreadAssignment" => {
                if let Some(e) = after("DotDotDotToken") {
                    set(e, "expression");
                }
            }
            "ComputedPropertyName" => {
                if let Some(e) = after("OpenBracketToken") {
                    set(e, "expression");
                }
            }
            "ExportAssignment" => {
                if let Some(e) = after("DefaultKeyword").or_else(|| after("EqualsToken")) {
                    set(e, "expression");
                }
            }
            "TypeAssertionExpression" => {
                if let Some(t) = after("LessThanToken") {
                    set(t, "type");
                }
                if let Some(e) = after("GreaterThanToken") {
                    set(e, "expression");
                }
            }
            "VariableStatement" => {
                if let Some(l) = first_of("VariableDeclarationList") {
                    set(l, "declarationList");
                }
            }
            "VariableDeclarationList" => {
                if let Some(&list) = k.last() {
                    for e in elements(list) {
                        set(e, "declarations");
                    }
                }
            }
            "WhileStatement" | "DoStatement" => {
                if let Some(e) = after("OpenParenToken") {
                    set(e, "expression");
                }
                let body = if kind(i) == "DoStatement" {
                    after("DoKeyword")
                } else {
                    after("CloseParenToken")
                };
                if let Some(b) = body {
                    set(b, "statement");
                }
            }
            "ForOfStatement" | "ForInStatement" => {
                if let Some(v) = after("OpenParenToken") {
                    set(v, "initializer");
                }
                if let Some(e) = after("OfKeyword").or_else(|| after("InKeyword")) {
                    set(e, "expression");
                }
                if let Some(b) = after("CloseParenToken") {
                    set(b, "statement");
                }
            }
            "ForStatement" => {
                // `for (initializer; condition; incrementor) statement`, each part optional.
                let semis: Vec<usize> = k
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| kind(**c) == "SemicolonToken")
                    .map(|(at, _)| at)
                    .collect();
                let part = |at: usize| {
                    k.get(at + 1)
                        .copied()
                        .filter(|&c| !matches!(kind(c), "SemicolonToken" | "CloseParenToken"))
                };
                if let Some(open) = k.iter().position(|&c| kind(c) == "OpenParenToken")
                    && let Some(v) = part(open)
                {
                    set(v, "initializer");
                }
                if let Some(&first) = semis.first()
                    && let Some(c) = part(first)
                {
                    set(c, "condition");
                }
                if let Some(&second) = semis.get(1)
                    && let Some(c) = part(second)
                {
                    set(c, "incrementor");
                }
                if let Some(b) = after("CloseParenToken") {
                    set(b, "statement");
                }
            }
            "LabeledStatement" => {
                if let Some(&l) = k.first() {
                    set(l, "label");
                }
                if let Some(b) = after("ColonToken") {
                    set(b, "statement");
                }
            }
            "TaggedTemplateExpression" => {
                if let Some(&t) = k.first() {
                    set(t, "tag");
                }
                for e in list_after("LessThanToken") {
                    set(e, "typeArguments");
                }
                if let Some(&t) = k.last() {
                    set(t, "template");
                }
            }
            "JsxElement" | "JsxFragment" => {
                if let Some(o) = first_of("JsxOpeningElement") {
                    set(o, "openingElement");
                }
                if let Some(c) = first_of("JsxClosingElement") {
                    set(c, "closingElement");
                }
                if let Some(&list) = k.get(1) {
                    for e in elements(list) {
                        set(e, "jsxChildren");
                    }
                }
            }
            "JsxOpeningElement" | "JsxSelfClosingElement" => {
                if let Some(t) = after("LessThanToken") {
                    set(t, "tagName");
                }
                if let Some(a) = first_of("JsxAttributes") {
                    set(a, "attributes");
                }
            }
            "JsxClosingElement" => {
                if let Some(t) = after("LessThanSlashToken") {
                    set(t, "tagName");
                }
            }
            "JsxAttributes" => {
                if let Some(&list) = k.first() {
                    for e in elements(list) {
                        set(e, "properties");
                    }
                }
            }
            "JsxAttribute" => {
                if let Some(&n) = k.first() {
                    set(n, "name");
                }
                if let Some(v) = after("EqualsToken") {
                    set(v, "initializer");
                }
            }
            "JsxSpreadAttribute" => {
                if let Some(e) = after("DotDotDotToken") {
                    set(e, "expression");
                }
            }
            "JsxExpression" => {
                if let Some(e) = k.iter().copied().find(|&c| {
                    !matches!(
                        kind(c),
                        "OpenBraceToken" | "CloseBraceToken" | "DotDotDotToken"
                    )
                }) {
                    set(e, "expression");
                }
            }
            "CatchClause" => {
                if let Some(d) = first_of("VariableDeclaration") {
                    set(d, "variableDeclaration");
                }
                if let Some(b) = k.last().copied().filter(|&b| kind(b) == "Block") {
                    set(b, "block");
                }
            }
            _ => {}
        }
    }
    role
}

/// The cooked text of each string literal and template piece, by where it starts.
#[derive(Default)]
struct Literals {
    strings: HashMap<u32, Option<String>>,
    pieces: Vec<(u32, Option<String>)>,
}

impl<'a> Visit<'a> for Literals {
    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        // `None`: a lone surrogate, which has no UTF-8 text; the host refuses to read it.
        self.strings
            .insert(it.span.start, it.value.as_str().map(str::to_string));
    }
    fn visit_template_literal(&mut self, it: &TemplateLiteral<'a>) {
        for q in &it.quasis {
            self.pieces.push((
                q.span.start,
                q.value.cooked.and_then(|c| c.as_str()).map(str::to_string),
            ));
        }
        oxc_ast_visit::walk::walk_template_literal(self, it);
    }
    fn visit_ts_template_literal_type(&mut self, it: &TSTemplateLiteralType<'a>) {
        for q in &it.quasis {
            self.pieces.push((
                q.span.start,
                q.value.cooked.and_then(|c| c.as_str()).map(str::to_string),
            ));
        }
        oxc_ast_visit::walk::walk_ts_template_literal_type(self, it);
    }
}

/// UTF-16 code units before each byte of `source`, as JavaScript indexes a string.
pub(crate) fn utf16_offsets(source: &str) -> Vec<u32> {
    let mut utf16: Vec<u32> = vec![0; source.len() + 1];
    let mut units = 0u32;
    for (at, c) in source.char_indices() {
        for slot in &mut utf16[at..at + c.len_utf8()] {
            *slot = units;
        }
        units += c.len_utf16() as u32;
    }
    utf16[source.len()] = units;
    utf16
}

/// [`utf16_offsets`] read from the characters of a text outside ASCII alone (finding 5796): where
/// each starts and ends, and how many bytes more than UTF-16 units the text has before it and up to
/// its end. A span of a text is turned into UTF-16 without a table of every byte, which costs four
/// bytes and a write for each (eess-ts's 573 files outside ASCII hold 4.6 MB, turned twice in a
/// rule over calls: its call back and its population).
pub(crate) struct Utf16At {
    wide: Vec<Wide>,
    len: usize,
}

/// A character outside ASCII: its bytes, and the bytes more than UTF-16 units before and after it.
struct Wide {
    start: usize,
    end: usize,
    before: usize,
    after: usize,
}

impl Utf16At {
    pub(crate) fn of(source: &str) -> Utf16At {
        let mut wide = Vec::new();
        if !source.is_ascii() {
            let mut more = 0;
            for (start, c) in source.char_indices().filter(|(_, c)| !c.is_ascii()) {
                let before = more;
                more += c.len_utf8() - c.len_utf16();
                wide.push(Wide {
                    start,
                    end: start + c.len_utf8(),
                    before,
                    after: more,
                });
            }
        }
        Utf16At {
            wide,
            len: source.len(),
        }
    }

    /// The UTF-16 units before byte `byte` (a byte inside a character: before the character), as
    /// [`utf16_offsets`] gives them; `None` past the text's end, or where they are more than a
    /// `u32` holds.
    pub(crate) fn at(&self, byte: u32) -> Option<u32> {
        let byte = usize::try_from(byte).ok().filter(|b| *b <= self.len)?;
        let k = self.wide.partition_point(|w| w.start < byte);
        let units = match k.checked_sub(1).and_then(|k| self.wide.get(k)) {
            None => byte,
            Some(w) if byte < w.end => w.start - w.before,
            Some(w) => byte - w.after,
        };
        u32::try_from(units).ok()
    }

    /// The UTF-16 units of the whole text.
    pub(crate) fn units(&self) -> Option<u32> {
        u32::try_from(self.len - self.wide.last().map_or(0, |w| w.after)).ok()
    }
}

/// A file's walk with its roles: what [`file_view`] writes, and what the host's view answers from.
pub struct Viewed {
    pub tree: Tree,
    /// Each node's role, as an index into [`ROLES`].
    pub role: Vec<u8>,
    /// The cooked text of each literal node, by its index in the walk (`None`: none in UTF-8).
    pub literals: Vec<(usize, Option<String>)>,
}

/// The walk of `source` with each node's role and each literal's text, or why this engine does
/// not rebuild the file.
pub fn viewed(path: &str, source: &str) -> Result<Viewed, String> {
    let tree = file_tree(path, source)?;
    let kids = children(&tree);
    let role = roles(&tree, &kids);
    let allocator = Allocator::default();
    let parsed = crate::reader::json::parse(&allocator, source, path);
    let mut found = Literals::default();
    found.visit_program(&parsed.program);
    found.pieces.sort_by_key(|p| p.0);
    let mut pieces = found.pieces.into_iter();
    let mut literals = Vec::new();
    for (i, node) in tree.nodes.iter().enumerate() {
        match node.kind {
            "StringLiteral" => {
                if let Some(v) = found.strings.get(&node.start) {
                    literals.push((i, v.clone()));
                }
            }
            "NoSubstitutionTemplateLiteral"
            | "TemplateHead"
            | "TemplateMiddle"
            | "TemplateTail" => {
                // oxc's piece starts after the backtick or the `}`; TypeScript's at it.
                let piece = pieces
                    .next()
                    .ok_or("a template piece the parse does not have")?;
                if piece.0 != node.start + 1 {
                    return Err("the template pieces do not line up with the walk".to_string());
                }
                literals.push((i, piece.1));
            }
            _ => {}
        }
    }
    Ok(Viewed {
        tree,
        role,
        literals,
    })
}

/// The refusal of a rule for the file at `path`, one it selects, whose native view is not built, and
/// why. It brings a remedy of its own, on a line that starts `Fix: `, which the command reports in
/// place of "Fix the call to …" (bug 1133): what eess cannot read is no fault of the rule, and no
/// edit of the rule file mends it.
pub(crate) fn not_viewed(path: &str, reason: &str) -> String {
    refused_for(path, reason, LEAVE_OUT)
}

/// What has a rule judged that selects a file eess cannot read.
pub(crate) const LEAVE_OUT: &str = "leave the file out of what the rule selects";

/// [`not_viewed`] of a file the rule's own function reached from another.
fn not_reached(path: &str, reason: &str) -> String {
    refused_for(
        path,
        reason,
        "keep the rule's own function from the file: one that walks imports can resolve only the project's own specifiers (`./`, `../` and the tsconfig's path aliases), so that it follows only the project and no installed package",
    )
}

/// The words of both, `meanwhile` what has the rule judged without the file.
fn refused_for(path: &str, reason: &str, meanwhile: &str) -> String {
    let fix = remedy(reason, meanwhile);
    format!("the native view of {path} is not built: {reason}\nFix: {fix}")
}

/// What to do about a file named in a refusal, unread for `reason`: one with a syntax error is its
/// author's to mend; any other is eess's own limit.
pub(crate) fn remedy(reason: &str, meanwhile: &str) -> String {
    if reason == DOES_NOT_PARSE {
        format!(
            "mend the syntax error in the file named above; TypeScript's compiler says where it is. The rule is not at fault. To have it judged meanwhile, {meanwhile}. If TypeScript's compiler finds no error there, report it with this message."
        )
    } else {
        format!(
            "this is a limit of eess, not a fault of the rule, which may be right as it is: eess could not read the file named above. Meanwhile, {meanwhile}. Where the file is yours, the form named above can be written another way. Please report it with this message."
        )
    }
}

/// [`not_viewed`] of a file of the project whose walk was asked for and not given.
pub(crate) fn unwalked(path: &str, source: &str) -> String {
    let reason = file_tree(path, source).err().unwrap_or_default();
    not_viewed(path, &reason)
}

/// The view of one file as the host receives it (`eess-plan/1`, `eess-ts-file-view`): the walk's
/// kinds (each node's an index into `kinds`), its spans in UTF-16 code units, each node's parent
/// (`-1` for none) and walk parent, its role, the kinds whose roles are read, and the literals.
pub fn file_view(path: &str, source: &str) -> Result<Value, String> {
    let parts = view_parts(path, source)?;
    let covered: serde_json::Map<String, Value> = COVERED
        .iter()
        .map(|(kind, roles)| (kind.to_string(), json!(roles)))
        .collect();
    let lit: serde_json::Map<String, Value> = parts
        .literals
        .into_iter()
        .map(|(i, v)| (i.to_string(), v.map_or(Value::Null, Value::String)))
        .collect();
    Ok(json!({
        "path": path,
        "text": source,
        "kinds": parts.kinds,
        "k": parts.k,
        "pos": parts.pos,
        "start": parts.start,
        "end": parts.end,
        "parent": parts.parent,
        "walk": parts.walk,
        "roles": ROLES.as_slice(),
        "role": parts.role,
        "covered": covered,
        "lit": lit,
    }))
}

/// [`file_view`] as the text the host is sent, written field by field: a file's view is about
/// seven numbers a node, and as a [`Value`] each is 32 bytes and an allocation (the first
/// adopter's api project: 360 files, 4.9 million numbers, a 28 MB text built from some 200 MB of
/// values the process then kept; finding 4520). The same text, byte for byte.
pub fn file_view_text(path: &str, source: &str) -> Result<String, String> {
    #[derive(serde::Serialize)]
    struct Text<'a> {
        path: &'a str,
        text: &'a str,
        kinds: &'a [&'static str],
        k: &'a [usize],
        pos: &'a [u32],
        start: &'a [u32],
        end: &'a [u32],
        parent: &'a [i64],
        walk: &'a [i64],
        roles: &'a [&'static str],
        role: &'a [u8],
        covered: Covered,
        lit: Literals<'a>,
    }
    /// [`COVERED`] as a map, in its order.
    struct Covered;
    impl serde::Serialize for Covered {
        fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            s.collect_map(COVERED.iter().map(|(kind, roles)| (kind, roles)))
        }
    }
    /// Each literal's text by its node's index, `null` for none in UTF-8.
    struct Literals<'a>(&'a [(usize, Option<String>)]);
    impl serde::Serialize for Literals<'_> {
        fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
            s.collect_map(self.0.iter().map(|(i, v)| (i.to_string(), v)))
        }
    }
    let parts = view_parts(path, source)?;
    serde_json::to_string(&Text {
        path,
        text: source,
        kinds: &parts.kinds,
        k: &parts.k,
        pos: &parts.pos,
        start: &parts.start,
        end: &parts.end,
        parent: &parts.parent,
        walk: &parts.walk,
        roles: ROLES.as_slice(),
        role: &parts.role,
        covered: Covered,
        lit: Literals(&parts.literals),
    })
    .map_err(|e| format!("the view of {path} is not written: {e}"))
}

/// What a file's view holds, before it is written: [`file_view`]'s fields.
struct ViewParts {
    kinds: Vec<&'static str>,
    k: Vec<usize>,
    pos: Vec<u32>,
    start: Vec<u32>,
    end: Vec<u32>,
    parent: Vec<i64>,
    walk: Vec<i64>,
    role: Vec<u8>,
    literals: Vec<(usize, Option<String>)>,
}

fn view_parts(path: &str, source: &str) -> Result<ViewParts, String> {
    let viewed = viewed(path, source)?;
    let nodes = &viewed.tree.nodes;
    let utf16 = utf16_offsets(source);
    let at = |byte: u32| {
        utf16
            .get(byte as usize)
            .copied()
            .unwrap_or_else(|| utf16.last().copied().unwrap_or(0))
    };
    let mut kinds: Vec<&'static str> = Vec::new();
    let mut by_kind: HashMap<&str, usize> = HashMap::new();
    let n = nodes.len();
    let (mut k, mut pos, mut start, mut end, mut parent, mut walk) = (
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
        Vec::with_capacity(n),
    );
    for (i, node) in nodes.iter().enumerate() {
        let next = by_kind.len();
        let id = *by_kind.entry(node.kind).or_insert(next);
        if id == kinds.len() {
            kinds.push(node.kind);
        }
        k.push(id);
        pos.push(at(node.pos));
        start.push(at(node.start));
        end.push(at(node.end));
        parent.push(node.parent.map_or(-1, |p| p as i64));
        walk.push(viewed.tree.walk_parent(i).map_or(-1, |p| p as i64));
    }
    Ok(ViewParts {
        kinds,
        k,
        pos,
        start,
        end,
        parent,
        walk,
        role: viewed.role,
        literals: viewed.literals,
    })
}

/// The host's side of the callback: one request text in, one answer text out (as eess-md's). The
/// text is the host's: a call carrying views is tens of megabytes, and one handed on is not copied
/// (finding 4523).
pub type HostFn<'a> = dyn FnMut(String) -> Result<String, String> + 'a;

/// What a call back needs: the host, the text the project read each file from, the views this
/// host holds, the project the rule reads (the call's `project`) and its read's content (the call's
/// `content`, [`crate::project::Project::content`], `Null` for none), and whether the host hands the
/// caller its own nodes of that project (`own_nodes`, a project the caller built by hand and holds:
/// [`Asking::handed_own`]).
pub struct Asking<'a, 'h> {
    pub host: &'a mut HostFn<'h>,
    pub source: &'a dyn Fn(&str) -> Option<String>,
    pub sent: &'a mut Sent,
    pub project: Value,
    pub content: Value,
    pub own_nodes: bool,
}

/// `text`, a call or an answer the host is handed (a JSON object), told first to forget every view
/// it holds where `forget` ([`Sent::take_forget`]).
pub(crate) fn forgetting(text: String, forget: bool) -> String {
    match text.strip_prefix('{') {
        Some(rest) if forget => format!("{{\"forget\":true,{rest}"),
        _ => text,
    }
}

/// The file extensions a declaration the checker names can be read from.
const DECLARED: [&str; 6] = [".ts", ".tsx", ".mts", ".cts", ".d.ts", ".d.mts"];

impl Asking<'_, '_> {
    /// The elements of a marker as the host receives them, and the views it has not been sent.
    pub(crate) fn handed(&mut self, marked: &[Value]) -> Result<(Vec<Value>, Written), String> {
        handed(marked, self.source, self.sent)
    }

    /// [`Asking::handed`], for a hand-written condition's `evaluate` or predicate's `test`: where
    /// the host hands the caller its own nodes (`own_nodes`), no view is written. A module is
    /// handed as the caller's own source file of its path (`{"file", "node": 0, "own": true}`,
    /// finding 5690); the host holds a view of a file it was sent with this text, else the element
    /// says so (`"viewless": true`): where the caller's project does not hold the file, the host
    /// asks for its view (`wants`, [`Asking::ask`]), as it would have been handed. A class, a
    /// function, a call, a JSX element or a type is handed by its span, as an element of a file
    /// whose view is not built is ([`spanned_element`], `"own": true`; finding 5695): the host finds
    /// the caller's own node there, and where the caller's project holds none it asks for the
    /// file, whose elements are then handed by their nodes in its view ([`Asking::ask_own`]). A
    /// marker that names a node of the walk (a matcher's candidate), or an element with no span,
    /// is handed as before.
    fn handed_own(&mut self, marked: &[Value]) -> Result<(Vec<Value>, Written), String> {
        if !self.own_nodes || marked.iter().any(|e| e.get("node").is_some()) {
            return self.handed(marked);
        }
        let mut elements = Vec::with_capacity(marked.len());
        // Marker elements come file by file: each file's text is read once, hashed for a module
        // and its UTF-16 offsets made for any other element.
        let mut current: Option<OwnFile<'_>> = None;
        for e in marked {
            let path = e["file"].as_str().unwrap_or_default();
            if current.as_ref().is_none_or(|f| f.path != path) {
                let text = (self.source)(path)
                    .ok_or_else(|| format!("{path}: a file the project does not hold"))?;
                current = Some(OwnFile {
                    path,
                    text,
                    viewless: None,
                    utf16: None,
                });
            }
            let file = current.as_mut().ok_or("a file just read")?;
            if is_module(e) {
                let viewless = *file
                    .viewless
                    .get_or_insert_with(|| self.sent.wants(path, &file.text).is_some());
                elements.push(if viewless {
                    json!({ "file": path, "node": 0, "own": true, "viewless": true })
                } else {
                    json!({ "file": path, "node": 0, "own": true })
                });
                continue;
            }
            let utf16 = file.utf16.get_or_insert_with(|| utf16_offsets(&file.text));
            match spanned_element(path, e, utf16, "handed as the caller's own node") {
                Ok(mut own) => {
                    if let Some(o) = own.as_object_mut() {
                        o.insert("own".to_string(), Value::Bool(true));
                    }
                    elements.push(own);
                }
                Err(_) => return self.handed(marked),
            }
        }
        Ok((elements, Written::default()))
    }

    /// [`Asking::handed_own`]'s elements of `marked`, asked of the host in the request `make`
    /// makes of them: its answer's text. A file the host wants that holds an element handed by
    /// its span as the caller's own node (the caller's project holds no node there: a population
    /// frozen at an older version) has those elements handed again by their nodes in its view,
    /// written where the host holds none, and the call asked again: the host finds them as it
    /// would have been handed them (finding 5695).
    fn ask_own(
        &mut self,
        marked: &[Value],
        make: impl FnOnce(Vec<Value>) -> Value,
    ) -> Result<String, String> {
        let (elements, files) = self.handed_own(marked)?;
        self.asked(make(elements), files, marked)
    }

    /// The host's answer to `request` with `own`, the elements handed by file as the caller's own
    /// nodes ([`own_spans`], finding 5767), sent with the rule's project and no views; `None` where the
    /// host wants a file (its caller's project holds no node there): the caller hands them as
    /// [`Asking::handed_own`] hands them, and the host finds them as it would have been handed.
    fn ask_spans(&mut self, mut request: Value, own: &str) -> Result<Option<String>, String> {
        request["project"] = self.project.clone();
        request["content"] = self.content.clone();
        let written = request.to_string();
        let body = written.strip_suffix('}').unwrap_or(&written);
        let forget = self.sent.take_forget();
        let text = (self.host)(forgetting(format!("{body},\"own\":{own}}}"), forget))?;
        Ok((!text.starts_with("{\"wants\"")).then_some(text))
    }

    /// The elements of a marker handed by their spans alone (finding 4682): no view is built or
    /// sent, as for a type read of a class or a type, which the host's checker finds by its kind
    /// and span in its own program.
    pub(crate) fn spanned(&self, marked: &[Value]) -> Result<Vec<Value>, String> {
        let mut out = Vec::with_capacity(marked.len());
        let mut current: Option<(String, Vec<u32>)> = None;
        for e in marked {
            let path = e["file"].as_str().unwrap_or_default();
            if current.as_ref().is_none_or(|(of, _)| of != path) {
                let text = (self.source)(path)
                    .ok_or_else(|| format!("{path}: a file the project does not hold"))?;
                current = Some((path.to_string(), utf16_offsets(&text)));
            }
            let (_, utf16) = current.as_ref().ok_or("a file just read")?;
            out.push(spanned_element(path, e, utf16, "handed by its span")?);
        }
        Ok(out)
    }

    /// The host's answer to `request`, sent with `files` and the rule's project. A host whose
    /// checker named a node in a file it holds no view of answers `{"wants": [path…], "texts"?:
    /// {path: text}}`: those views are sent (read from the project, or from the disk for a file
    /// outside it, such as a package's declarations, or else from the text the host sent of a file
    /// its checker reads from memory, such as ts-morph's lib files, finding 5610) and the same call
    /// is asked again, until it answers. Each round sends at least one file the host did not hold,
    /// so this ends.
    ///
    /// A module handed as the caller's own source file whose view the host was not sent
    /// (`"viewless": true`, [`Asking::handed_own`]) and whose view is not built is named back in
    /// `"unbuilt"`, and the same call asked again: the host finds that file as it finds an element
    /// handed by its span, in the caller's project, as it would have been handed.
    pub fn ask(&mut self, request: Value, files: Written) -> Result<String, String> {
        self.asked(request, files, &[])
    }

    /// [`Asking::ask`]; `marked`, where the request's elements were handed by
    /// [`Asking::handed_own`], are the marker's elements they were handed from, one for each
    /// ([`Asking::ask_own`]).
    fn asked(
        &mut self,
        mut request: Value,
        files: Written,
        marked: &[Value],
    ) -> Result<String, String> {
        request["project"] = self.project.clone();
        request["content"] = self.content.clone();
        if let Some(unviewed) = &self.sent.4 {
            request["unviewed"] = unviewed.clone();
        }
        // Told once, in the first round: a later round's views add to those the first handed.
        let mut forget = self.sent.take_forget();
        let viewless: Vec<String> = request["elements"]
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter(|e| e["viewless"].as_bool() == Some(true))
            .filter_map(|e| e["file"].as_str().map(str::to_string))
            .collect();
        let mut unbuilt: Vec<String> = Vec::new();
        let mut asked = request.to_string();
        let mut files = files;
        loop {
            let text = (self.host)(forgetting(
                with_files(&asked, files),
                std::mem::take(&mut forget),
            ))?;
            if !text.starts_with("{\"wants\"") {
                return Ok(text);
            }
            let answer: Value = serde_json::from_str(&text)
                .map_err(|e| format!("the host's answer is not JSON: {e}"))?;
            let wanted = answer["wants"]
                .as_array()
                .ok_or("the host wants views but names no files")?;
            files = Written::default();
            let named = unbuilt.len();
            let mut handed_again = false;
            for path in wanted {
                let path = path
                    .as_str()
                    .ok_or("the host wants a file it does not name")?;
                // Elements handed as the caller's own nodes that its project does not hold: handed
                // again by their nodes in the file's view, as before (finding 5695).
                let own = own_spanned(&request, path);
                if !own.is_empty() {
                    let part: Vec<Value> =
                        own.iter().filter_map(|&i| marked.get(i).cloned()).collect();
                    if part.len() != own.len() {
                        return Err(format!(
                            "{path}: an element handed as the caller's own node that no marker element names"
                        ));
                    }
                    let again =
                        handed_as(&part, self.source, self.sent, &mut |p, t| files.add(p, t))?;
                    for (i, e) in own.into_iter().zip(again) {
                        request["elements"][i] = e;
                    }
                    handed_again = true;
                    continue;
                }
                let text = (self.source)(path)
                    .or_else(|| declared(path))
                    .or_else(|| answer["texts"][path].as_str().map(str::to_string))
                    .ok_or_else(|| {
                        format!("TypeScript's checker named a node in {path}, which neither the project, the disk nor the host's answer holds")
                    })?;
                let key = self.sent.wants(path, &text).ok_or_else(|| {
                    format!("the host asked again for the view of {path}, which it was sent")
                })?;
                match files.add(path, &text) {
                    Ok(()) => {
                        self.sent.0.insert(path.to_string(), key);
                    }
                    Err(_)
                        if viewless.iter().any(|v| v == path)
                            && !unbuilt.iter().any(|u| u == path) =>
                    {
                        unbuilt.push(path.to_string());
                    }
                    Err(reason) => {
                        return Err(not_reached(path, &reason));
                    }
                }
            }
            if unbuilt.len() > named {
                request["unbuilt"] = json!(unbuilt);
            }
            if unbuilt.len() > named || handed_again {
                asked = request.to_string();
            } else if files.is_empty() {
                return Err("the host wants views but names no files".to_string());
            }
        }
    }
}

/// The places in `request`'s elements of those of `path` handed by their span as the caller's own
/// nodes ([`Asking::handed_own`]).
fn own_spanned(request: &Value, path: &str) -> Vec<usize> {
    request["elements"]
        .as_array()
        .map_or(&[][..], Vec::as_slice)
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            e["own"].as_bool() == Some(true)
                && e.get("at").is_some()
                && e["file"].as_str() == Some(path)
        })
        .map(|(i, _)| i)
        .collect()
}

/// A file whose elements [`Asking::handed_own`] hands now: its path and text, whether this host
/// holds no view of it with that text (for a module), and its UTF-16 offsets (for any other).
struct OwnFile<'m> {
    path: &'m str,
    text: String,
    viewless: Option<bool>,
    utf16: Option<Vec<u32>>,
}

/// The views a call sends, each written as its text ([`file_view_text`]) into one text, comma
/// after comma, as the call's `files` holds them: the call is that text with the request written
/// before it, never a second copy of the views (finding 4523).
#[derive(Default, Debug)]
pub struct Written {
    text: String,
    views: usize,
}

impl Written {
    /// The view of `path`, whose text is `source`, written after the others.
    fn add(&mut self, path: &str, source: &str) -> Result<(), String> {
        let view = file_view_text(path, source)?;
        if self.views > 0 {
            self.text.push(',');
        }
        self.text.push_str(&view);
        self.views += 1;
        Ok(())
    }

    /// How many views are written.
    pub fn len(&self) -> usize {
        self.views
    }

    pub fn is_empty(&self) -> bool {
        self.views == 0
    }

    /// The views' text, comma after comma, with `before` written before it and `after` after it:
    /// the one text the views were written into, not a copy of it.
    pub fn within(self, before: &str, after: &str) -> String {
        let mut text = self.text;
        text.reserve(before.len() + after.len());
        text.insert_str(0, before);
        text.push_str(after);
        text
    }
}

/// `request`'s text (an object) with `"files"`, the views' texts, as its last field: what
/// `request["files"] = [view…]` writes, without making the views values (finding 4520), in the
/// views' own text (finding 4523).
fn with_files(request: &str, files: Written) -> String {
    let body = request.strip_suffix('}').unwrap_or(request);
    let comma = if body == "{" { "" } else { "," };
    files.within(&format!("{body}{comma}\"files\":["), "]}")
}

/// A file outside the project that the checker read (a package's declarations), from the disk as
/// TypeScript reads it (a byte order mark left out).
fn declared(path: &str) -> Option<String> {
    if !path.starts_with('/') || !DECLARED.iter().any(|e| path.ends_with(e)) {
        return None;
    }
    let text = crate::reader::source_text(path).ok()?;
    Some(
        text.strip_prefix('\u{feff}')
            .map_or(text.clone(), str::to_string),
    )
}

/// The project a host call names: `{"tsconfig": <absolute path>}` for `project(…)`,
/// `{"tsconfigs": […]}` for `workspace([…])`, `{"held": <the host's number>}` for a project the
/// host holds, `null` for a rule that reads none. The paths are
/// read from `cwd`, as the engine reads them, `.` and `..` left out.
pub fn project_field(key: &Value, cwd: &str) -> Value {
    // A project the host holds (`crate::held`): named by the host's own number for it.
    if let Some(id) = key.get("held").map(|h| &h["id"]) {
        return json!({ "held": id });
    }
    let step = &key["chain"][0];
    let path = |v: &Value| {
        v.as_str()
            .map(|p| normalized(&crate::loading::absolute(cwd, p)))
    };
    match step["name"].as_str() {
        Some("project") => path(&step["args"][0]).map_or(Value::Null, |p| json!({ "tsconfig": p })),
        Some("workspace") => json!({ "tsconfigs": step["args"][0]
            .as_array()
            .map(|list| list.iter().filter_map(path).collect::<Vec<_>>())
            .unwrap_or_default() }),
        _ => Value::Null,
    }
}

/// A path with its `.` and `..` parts resolved, as TypeScript names a file.
fn normalized(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    let joined = parts.join("/");
    if path.starts_with('/') {
        format!("/{joined}")
    } else {
        joined
    }
}

/// What stands in a rule's findings where a host's condition is judged: its call, as the message.
pub const HOST_MARK: &str = "\u{0}host";

/// The files whose views this handle's host holds, each by the hash of the text it was sent with:
/// a file read again with another text is sent again. Dropped with the link, as the host drops its
/// views when the handle is cleared.
///
/// Beside them, the node each element a marker named stands at in its file's walk, by the file's
/// text: the walk is built the first time an element of a file is handed and dropped after (one is
/// held at a time, finding 4523), and what it answered is kept, a few numbers per element, so a
/// rule asked again (`examinedUnits()`, `subjects()`, `diagnose()`, finding 4675) builds no walk.
///
/// A host with no views ([`Sent::spans`], the command line's checker) is handed every element by
/// its span, as an element of a file whose view is not built: no view is sent.
///
/// Last, whether the host is to forget every view it holds ([`Sent::meet`], spike 0726): set when
/// a project is judged whose read holds another text of a file the host was sent, and told the
/// host once, with the next call or answer that hands it views (`"forget": true`), before them.
#[derive(Default)]
pub struct Sent(HashMap<String, u64>, NodeCache, bool, bool, Option<Value>);

/// By file: the hash of the text its nodes were found in, and each element's node and
/// function-like node, by what the marker asked.
type NodeCache = HashMap<String, (u64, HashMap<String, (usize, Option<usize>)>)>;

pub(crate) fn text_key(text: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

impl Sent {
    /// What a host that holds no views is handed: each element by its span.
    pub fn spans() -> Sent {
        Sent(HashMap::new(), NodeCache::new(), true, false, None)
    }

    /// A project about to be judged for this host: where the read holds another text of a file
    /// the host holds a view of, the host forgets every view and is sent again what it is handed
    /// (spike 0726). A view the host holds of a file of the project is then always of this read: its
    /// own, or one of another project's read that holds the same text. The host is told with the
    /// next call or answer that hands it views ([`Sent::take_forget`]); until then nothing is sent
    /// on the views it held, and a later project met first changes nothing of that.
    pub fn meet(&mut self, project: &crate::project::Project) {
        if self.0.is_empty() || project.text_keys.len() != project.files.len() {
            return;
        }
        let other = project
            .files
            .iter()
            .zip(&project.text_keys)
            .any(|(f, key)| self.0.get(&f.path).is_some_and(|held| held != key));
        if other {
            self.0.clear();
            self.3 = true;
        }
    }

    /// Whether the host is to forget its views before those this call or answer hands it: told
    /// once ([`Sent::meet`]).
    pub fn take_forget(&mut self) -> bool {
        std::mem::take(&mut self.3)
    }

    /// The project about to be judged for this host holds a file no view is built of
    /// ([`crate::project::Project::unviewed`]), or none: with one, every element of it is handed by its
    /// span, the host's own ts-morph project's node (bug 1144), and each call says which file it is.
    pub fn from_own_tree(&mut self, unviewed: Option<&crate::project::Unviewed>) {
        self.4 = unviewed.map(unviewed_json);
    }

    fn wants(&self, path: &str, text: &str) -> Option<u64> {
        let key = text_key(text);
        (self.0.get(path) != Some(&key)).then_some(key)
    }

    /// The node an element of `path` (with the text whose hash is `key`) was found at before.
    fn node(&self, path: &str, key: u64, asked: &str) -> Option<(usize, Option<usize>)> {
        self.1
            .get(path)
            .filter(|(k, _)| *k == key)
            .and_then(|(_, nodes)| nodes.get(asked).copied())
    }

    fn keep_node(&mut self, path: &str, key: u64, asked: String, node: (usize, Option<usize>)) {
        let kept = self
            .1
            .entry(path.to_string())
            .or_insert_with(|| (key, HashMap::new()));
        if kept.0 != key {
            *kept = (key, HashMap::new());
        }
        kept.1.insert(asked, node);
    }

    /// How many files the host holds views of.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A file no view is built of, as a call or a file list names it to the host.
pub(crate) fn unviewed_json(unviewed: &crate::project::Unviewed) -> Value {
    json!({ "file": unviewed.path, "reason": unviewed.reason })
}

/// An element a host's condition is handed, as the engine names it in its marker: a module, or the
/// `class`-th class `classes()` selects in the file (`reader::ClassFact`'s order) with its span
/// (`getStart()`, `getEnd()` in bytes), by which it is handed in a file whose view is not built
/// (finding 4931).
pub fn element(file: &crate::project::File, class: Option<usize>) -> Value {
    match class {
        None => json!({ "file": file.path }),
        Some(k) => match file.facts.classes.get(k) {
            Some(c) => json!({ "file": file.path, "class": k, "span": [c.span.0, c.span.1] }),
            None => json!({ "file": file.path, "class": k }),
        },
    }
}

/// The key a host's predicate keeps a module by in [`tested`]'s answer: no span is this one.
pub const MODULE_KEY: (u32, u32) = (u32::MAX, u32::MAX);

/// The key a host's predicate keeps the `k`-th class (or type, finding 5866) of a file by (its
/// number, not a span).
pub fn class_key(k: u32) -> (u32, u32) {
    (k, u32::MAX)
}

/// A call `calls()` selects, as the engine names it in a marker: its span, and what eess-ts's
/// `ArchCall` answers of it (`CallFact::handed`), which the host wraps the caller's node in
/// (finding 5630).
pub fn call_element(file: &crate::project::File, call: &crate::calls::CallFact) -> Value {
    json!({ "file": file.path, "call": [call.start, call.end], "facts": call.handed(&file.facts.source) })
}

/// A JSX element `jsxElements()` selects, as the engine names it in a marker: its span, and what
/// eess-ts's `ArchJsxElement` answers of it (`JsxFact::handed`, finding 5630).
pub fn jsx_element(file: &crate::project::File, jsx: &crate::rest::JsxFact) -> Value {
    json!({ "file": file.path, "jsx": [jsx.start, jsx.end], "facts": jsx.handed() })
}

/// A handed call or JSX element with the facts its marker carries (finding 5630), where it carries
/// them.
fn with_facts(mut element: Value, marker: &Value) -> Value {
    if let (Some(facts), Some(e)) = (marker.get("facts"), element.as_object_mut()) {
        e.insert("facts".to_string(), facts.clone());
    }
    element
}

/// A function `functions()` selects, as the engine names it in a marker: the span of the node
/// `ArchFunction.getNode()` names, the span of its body, and its name.
pub fn function_element(file: &str, f: &crate::functions::FunctionFact) -> Value {
    json!({
        "file": file,
        "function": [f.start, f.end],
        "body": f.body.map(|(s, e)| json!([s, e])),
        "name": f.name,
        "exported": f.exported,
        "async": f.is_async,
        "scope": (["public", "protected", "private"].get(usize::from(f.scope)).copied().unwrap_or("public")),
    })
}

/// The number of the stand-in condition a `subjects` request's selection is judged with, and of the
/// marker a native `select()` names its calls by (`eval::queries::select`): never a host's (those
/// are numbered from 0 by the rule's own conditions).
pub const SUBJECTS: u64 = (1 << 53) - 1;

/// Whether a plan's subjects are answered by [`selection_plan`]'s stand-in condition: a
/// `functions()` or `within(…).functions()` selection's. Any other builder's are its selected
/// elements, handed as views (`eval::queries::select`).
pub fn subjects_by_stand_in(plan: &Value) -> bool {
    matches!(
        plan["chain"][0]["name"].as_str(),
        Some("functions" | "within")
    )
}

/// A `functions()` (or `within(…).functions()`) selection's plan with the stand-in condition after it.
pub fn selection_plan(plan: &Value) -> Result<Value, String> {
    let chain = plan["chain"]
        .as_array()
        .cloned()
        .ok_or("a plan without its chain")?;
    if !matches!(
        chain.first().and_then(|s| s["name"].as_str()),
        Some("functions" | "within")
    ) {
        return Err(
            "subjects() of a builder other than functions() is not answered natively".to_string(),
        );
    }
    // Its own conditions stay in the plan (a predicate written after `.should()` still filters);
    // the request runs only the stand-in (`eval::selection_only`).
    Ok(with_stand_in(plan, chain))
}

/// A selection's plan judged only for its predicates: the stand-in condition after it, which no
/// host is asked, so a predicate written by hand is called back before anything is judged
/// (`eval::queries::select`'s elements of a selection holding one).
pub fn stand_in_plan(plan: &Value) -> Result<Value, String> {
    let chain = plan["chain"]
        .as_array()
        .cloned()
        .ok_or("a plan without its chain")?;
    // Its own conditions stay in the plan (a predicate written after `.should()` still filters);
    // the request runs only the stand-in (`eval::selection_only`).
    Ok(with_stand_in(plan, chain))
}

fn with_stand_in(plan: &Value, mut chain: Vec<Value>) -> Value {
    chain.push(json!({ "name": "should", "args": [] }));
    chain.push(json!({ "name": "satisfy", "args": [{ "host": SUBJECTS, "description": "" }] }));
    let mut out = plan.clone();
    out["chain"] = Value::Array(chain);
    out
}

/// The elements the stand-in condition's marker names (none when nothing is selected), as the host
/// receives them, and the views of their files it has not been sent, each written as its text: an
/// answer that carries them is written around that text ([`Written::within`]), never made a value
/// (finding 4920). An element of a file whose view is not built is handed by its span
/// ([`Handing::Spanned`], finding 4923): a selection hands the caller its elements, which the
/// host's project holds as they are.
pub fn selected(
    calls: &[String],
    source: &dyn Fn(&str) -> Option<String>,
    sent: &mut Sent,
) -> Result<(Vec<Value>, Written), String> {
    for marker in calls {
        let call: Value = serde_json::from_str(marker).map_err(|e| e.to_string())?;
        if call["fn"].as_u64() == Some(SUBJECTS) {
            let marked = call["elements"].as_array().map_or(&[][..], Vec::as_slice);
            let mut written = Written::default();
            let elements = handed_as(marked, source, sent, &mut |path, text| {
                written.add(path, text)
            })?;
            return Ok((elements, written));
        }
    }
    Ok((Vec::new(), Written::default()))
}

/// The elements the stand-in condition's marker names, as the marker names them (none when nothing
/// is selected).
pub fn subjects_marked(calls: &[String]) -> Result<Vec<Value>, String> {
    for marker in calls {
        let call: Value = serde_json::from_str(marker).map_err(|e| e.to_string())?;
        if call["fn"].as_u64() == Some(SUBJECTS) {
            return Ok(call["elements"].as_array().cloned().unwrap_or_default());
        }
    }
    Ok(Vec::new())
}

/// A file [`population`] names elements of: its path, text and UTF-16 offsets, and its walk (or
/// why it is not built) once an element that carries no span asks for it.
type PopulationFile = (String, String, Vec<u32>, Option<Result<Tree, String>>);

/// A frozen population's elements (finding 4862), as the host finds each in the caller's own
/// ts-morph project: by file, in the marker's order, each element's node (the one eess-ts's element
/// is, or its `getNode()` names) as `[kind, pos, end]`, its kind ts-morph's `getKindName()` and its
/// span `getPos()` and `getEnd()`, as a file view gives them; a module is its file's
/// `["SourceFile", 0, end]`. An element whose marker carries its span (a function's, a call's, a JSX
/// element's, a class's and a type's) is named by it and the kinds its node can be, `[null, start,
/// end, kinds]` (`getStart()` and `getEnd()`, as [`spanned_element`] hands it), and no walk of its
/// file is built (finding 5695); one that carries none, by its node in the walk. In a file this
/// engine's walk does not rebuild, such an element is named by its span alone, `[null, start,
/// end]`, which the reader's facts carry (finding 4910). The host asks ts-morph for each node and
/// keeps it, where eess-ts's element cache keeps its wrappers: no element is collected in
/// JavaScript.
pub fn population(
    marked: &[Value],
    source: &dyn Fn(&str) -> Option<String>,
) -> Result<Value, String> {
    let mut out: Vec<(String, Vec<Value>)> = Vec::new();
    // The file whose elements are named now, its text, its UTF-16 offsets and its walk (or why it
    // is not built), built the first time an element that carries no span asks for it (a module
    // is named by its file's length alone, finding 5690, any other element by its span, finding
    // 5695): a marker names its elements file by file, so each is built once and one is held at a
    // time.
    let mut file: Option<PopulationFile> = None;
    for e in marked {
        let path = e["file"].as_str().unwrap_or_default();
        if file.as_ref().is_none_or(|(of, _, _, _)| of != path) {
            let text =
                source(path).ok_or_else(|| format!("{path}: a file the project does not hold"))?;
            let utf16 = utf16_offsets(&text);
            file = Some((path.to_string(), text, utf16, None));
        }
        let (_, text, utf16, tree) = file.as_mut().ok_or("a file just read")?;
        let at = |byte: u64| {
            usize::try_from(byte)
                .ok()
                .and_then(|b| utf16.get(b))
                .copied()
                .unwrap_or_else(|| utf16.last().copied().unwrap_or(0))
        };
        let node = if ["class", "function", "jsx", "call", "type"]
            .iter()
            .all(|k| e.get(*k).is_none())
        {
            json!(["SourceFile", 0, utf16.last().copied().unwrap_or(0)])
        } else if let Some(at) = spanned_element(path, e, utf16, "named by its span")
            .ok()
            .and_then(|mut s| s.get_mut("at").map(Value::take))
            .filter(Value::is_object)
        {
            // By its span and kinds, as a call back hands it (finding 5695): no walk is built.
            json!([Value::Null, at["start"], at["end"], at["kinds"]])
        } else {
            match tree.get_or_insert_with(|| file_tree(path, text)) {
                Ok(tree) => {
                    let (i, _) = node_in(tree, path, e)?;
                    let n = &tree.nodes[i];
                    json!([n.kind, at(u64::from(n.pos)), at(u64::from(n.end))])
                }
                Err(reason) => {
                    let span = ["function", "call", "jsx", "span"]
                        .iter()
                        .find_map(|k| e.get(*k))
                        .and_then(|s| Some((s.get(0)?.as_u64()?, s.get(1)?.as_u64()?)))
                        .ok_or_else(|| {
                            format!("the native walk of {path} is not built ({reason}), and the element names no span")
                        })?;
                    json!([Value::Null, at(span.0), at(span.1)])
                }
            }
        };
        match out.last_mut() {
            Some((of, nodes)) if of == path => nodes.push(node),
            _ => out.push((path.to_string(), vec![node])),
        }
    }
    Ok(Value::Array(
        out.into_iter()
            .map(|(path, nodes)| json!([path, nodes]))
            .collect(),
    ))
}

/// The kinds `ArchJsxElement.getNode()` can be.
const JSX_NODES: [&str; 2] = ["JsxElement", "JsxSelfClosingElement"];

/// [`population`] of a `calls()` (`head`) or a `jsxElements()` population, its elements by file
/// and byte span ([`crate::eval::queries::population_spans`]): each file's `{"kinds", "spans":
/// [start, end, …]}`, the kinds its nodes can be once and each element's span by UTF-16 offsets, as
/// [`spanned_element`] hands it (findings 5767, 5796). No element is made first, and a file with
/// none is left out. `Err` for a text whose UTF-16 offsets a `u32` does not hold.
pub fn population_of_spans(
    head: &str,
    files: &[(&crate::project::File, Vec<(u32, u32)>)],
) -> Result<Value, String> {
    let kinds = if head == "calls" {
        json!(["CallExpression"])
    } else {
        json!(JSX_NODES)
    };
    let mut named = Vec::with_capacity(files.len());
    for (file, spans) in files.iter().filter(|(_, spans)| !spans.is_empty()) {
        let utf16 = Utf16At::of(&file.facts.source);
        // Past the text's end: its end, as the table of every byte gave it.
        let at = |byte: u32| {
            utf16
                .at(byte)
                .or_else(|| utf16.units())
                .map(Value::from)
                .ok_or_else(|| format!("{}: a text past 4 GiB of UTF-16 units", file.path))
        };
        let mut flat = Vec::with_capacity(spans.len() * 2);
        for &(start, end) in spans {
            flat.push(at(start)?);
            flat.push(at(end)?);
        }
        named.push(json!([file.path, { "kinds": kinds, "spans": flat }]));
    }
    Ok(Value::Array(named))
}

/// The kinds `ArchFunction.getNode()` can be.
const FUNCTION_NODES: [&str; 10] = [
    "FunctionDeclaration",
    "MethodDeclaration",
    "Constructor",
    "GetAccessor",
    "SetAccessor",
    "PropertyDeclaration",
    "VariableDeclaration",
    "ArrowFunction",
    "FunctionExpression",
    "PropertyAssignment",
];

/// The kinds a function's body and parameters belong to.
const FUNCTION_LIKE: [&str; 7] = [
    "FunctionDeclaration",
    "MethodDeclaration",
    "Constructor",
    "GetAccessor",
    "SetAccessor",
    "ArrowFunction",
    "FunctionExpression",
];

/// The innermost node of the walk with exactly this span and one of `kinds` (any kind but a
/// syntax list when `kinds` is empty).
fn spanned(tree: &Tree, start: u32, end: u32, kinds: &[&str]) -> Option<usize> {
    tree.nodes.iter().enumerate().rev().find_map(|(i, n)| {
        let kind_ok = if kinds.is_empty() {
            n.kind != "SyntaxList"
        } else {
            kinds.contains(&n.kind)
        };
        (n.start == start && n.end == end && kind_ok).then_some(i)
    })
}

/// A function element's nodes: the one `getNode()` names, and the function-like one its body
/// lies in (the node itself where it has no body).
fn function_nodes(tree: &Tree, e: &Value) -> Option<(usize, Option<usize>)> {
    let span = |v: &Value| -> Option<(u32, u32)> {
        Some((
            u32::try_from(v.get(0)?.as_u64()?).ok()?,
            u32::try_from(v.get(1)?.as_u64()?).ok()?,
        ))
    };
    let (start, end) = span(&e["function"])?;
    let node = spanned(tree, start, end, &FUNCTION_NODES)?;
    let function = match span(&e["body"]) {
        Some((s, b)) => {
            let body = spanned(tree, s, b, &[])?;
            let mut up = tree.nodes[body].parent;
            while let Some(p) = up {
                if FUNCTION_LIKE.contains(&tree.nodes[p].kind) {
                    break;
                }
                up = tree.nodes[p].parent;
            }
            Some(up?)
        }
        None => FUNCTION_LIKE
            .contains(&tree.nodes[node].kind)
            .then_some(node),
    };
    Some((node, function))
}

/// The elements of a marker as the host receives them, and the views of their files this host
/// has not been sent.
fn handed(
    marked: &[Value],
    source: &dyn Fn(&str) -> Option<String>,
    sent: &mut Sent,
) -> Result<(Vec<Value>, Written), String> {
    let mut written = Written::default();
    let elements = handed_as(marked, source, sent, &mut |path, text| {
        written.add(path, text)
    })?;
    Ok((elements, written))
}

/// Whether a marker's element is a module (`{"file"}`, [`element`]): no class, function, JSX
/// element, call or type of its file, and no node of its walk.
fn is_module(e: &Value) -> bool {
    ["class", "function", "jsx", "call", "type", "node"]
        .iter()
        .all(|k| e.get(*k).is_none())
}

/// [`handed`], each view handed to `view`. An element of a file whose view this engine does not
/// build is handed by its span ([`spanned_element`]): the node the host's own ts-morph project
/// holds there, what a selection hands the caller (finding 4923) and what a hand-written function
/// is called back with (finding 4931).
fn handed_as(
    marked: &[Value],
    source: &dyn Fn(&str) -> Option<String>,
    sent: &mut Sent,
    view: &mut dyn FnMut(&str, &str) -> Result<(), String>,
) -> Result<Vec<Value>, String> {
    let mut elements: Vec<Value> = Vec::new();
    // The tree of the file whose classes and functions are named now: a marker names its elements
    // file by file, so each tree is built once and one is held at a time (finding 4523).
    let mut tree_of: Option<(String, Tree)> = None;
    // The file whose view is not built whose elements are handed by span now, and its UTF-16
    // offsets: built once for its elements, as the tree above.
    let mut unbuilt: Option<(String, Vec<u32>, String)> = None;
    // The file whose elements are handed now, its text and the text's hash: read and hashed once
    // for them, not once per element (finding 5152: 478,555 elements of 356 files took 2.4 s).
    let mut current: Option<(String, String, u64)> = None;
    let mut candidates = Candidates(None);
    for e in marked {
        let path = e["file"].as_str().unwrap_or_default();
        if let Some(node) = e["node"].as_u64().filter(|_| sent.4.is_some()) {
            elements.push(candidates.handed(path, node, source)?);
            continue;
        }
        if let Some((_, utf16, reason)) = unbuilt.as_ref().filter(|(of, _, _)| of == path) {
            elements.push(spanned_element(path, e, utf16, reason)?);
            continue;
        }
        if sent.2 || sent.4.is_some() {
            // A host with no views (`Sent::spans`), or a project handed from the host's own tree
            // (`Sent::from_own_tree`): every element by its span.
            let text =
                source(path).ok_or_else(|| format!("{path}: a file the project does not hold"))?;
            let reason = "every element is handed by its span".to_string();
            let utf16 = utf16_offsets(&text);
            elements.push(spanned_element(path, e, &utf16, &reason)?);
            unbuilt = Some((path.to_string(), utf16, reason));
            continue;
        }
        if current.as_ref().is_none_or(|(of, _, _)| of != path) {
            let text =
                source(path).ok_or_else(|| format!("{path}: a file the project does not hold"))?;
            if let Some(key) = sent.wants(path, &text) {
                match view(path, &text) {
                    Ok(()) => {
                        sent.0.insert(path.to_string(), key);
                    }
                    Err(reason) => {
                        let utf16 = utf16_offsets(&text);
                        elements.push(spanned_element(path, e, &utf16, &reason)?);
                        unbuilt = Some((path.to_string(), utf16, reason));
                        continue;
                    }
                }
            }
            let key = text_key(&text);
            current = Some((path.to_string(), text, key));
        }
        let (_, text, key) = current.as_ref().ok_or("a text just read")?;
        if ["class", "function", "jsx", "call", "type"]
            .iter()
            .all(|k| e.get(*k).is_none())
        {
            let node = e["node"].as_u64().unwrap_or(0);
            elements.push(json!({ "file": path, "node": node }));
            continue;
        }
        // What the marker asks of the walk, and the node it answered before for this text.
        let asked = if let Some(span) = e.get("call") {
            format!("c{span}")
        } else if let Some(span) = e.get("jsx") {
            format!("j{span}")
        } else if let Some(k) = e["class"].as_u64() {
            format!("k{k}")
        } else if let Some(k) = e["type"].as_u64() {
            format!("t{k}")
        } else {
            format!("f{}{}", e["function"], e["body"])
        };
        let key = *key;
        let (node, function) = match sent.node(path, key, &asked) {
            Some(found) => found,
            None => {
                if tree_of.as_ref().is_none_or(|(of, _)| of != path) {
                    let tree = file_tree(path, text).map_err(|reason| not_viewed(path, &reason))?;
                    tree_of = Some((path.to_string(), tree));
                }
                let tree = &tree_of.as_ref().ok_or("a tree just built")?.1;
                let found = node_in(tree, path, e)?;
                sent.keep_node(path, key, asked, found);
                found
            }
        };
        elements.push(if e.get("call").is_some() {
            with_facts(json!({ "file": path, "node": node, "call": true }), e)
        } else if e.get("jsx").is_some() {
            with_facts(json!({ "file": path, "node": node, "jsx": true }), e)
        } else if e.get("class").is_some() || e.get("type").is_some() {
            json!({ "file": path, "node": node })
        } else {
            // With the engine's facts of it, as `isExported()`, `isAsync()` and `getScope()`
            // read them.
            json!({
                "file": path,
                "node": node,
                "fn": function,
                "name": e["name"],
                "exported": e["exported"],
                "async": e["async"],
                "scope": e["scope"],
            })
        });
    }
    Ok(elements)
}

/// A matcher's candidates in a project handed from the host's own tree (bug 1144): the nodes of the
/// file they are named in now, a file at a time.
struct Candidates(Option<(String, NodeSpans)>);

impl Candidates {
    /// The candidate `node` of the walk of `path`, as the host receives it.
    fn handed(
        &mut self,
        path: &str,
        node: u64,
        source: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Value, String> {
        if self.0.as_ref().is_none_or(|(of, _)| of != path) {
            let text =
                source(path).ok_or_else(|| format!("{path}: a file the project does not hold"))?;
            self.0 = Some((path.to_string(), NodeSpans::of(path, &text)?));
        }
        let (_, spans) = self.0.as_ref().ok_or("a tree just built")?;
        Ok(json!({ "file": path, "at": spans.at(path, node)? }))
    }
}

/// The nodes of a file's walk by what the host finds one by among its own source file's
/// `getDescendants()`: its number in the walk, whose order is `getDescendants()`'s, the kind,
/// `getPos()` and `getEnd()`, and which of those that share all three it is (a syntax list alone in
/// another's place).
struct NodeSpans {
    tree: Tree,
    utf16: Vec<u32>,
    /// Which of the nodes of its place each node is, from 0.
    nth: Vec<u32>,
}

impl NodeSpans {
    fn of(path: &str, text: &str) -> Result<NodeSpans, String> {
        let tree = file_tree(path, text).map_err(|reason| not_viewed(path, &reason))?;
        let mut seen: HashMap<(&'static str, u32, u32), u32> = HashMap::new();
        let nth = tree
            .nodes
            .iter()
            .map(|n| {
                let before = seen.entry((n.kind, NodeSpans::pos(n), n.end)).or_insert(0);
                let nth = *before;
                *before += 1;
                nth
            })
            .collect();
        Ok(NodeSpans {
            tree,
            utf16: utf16_offsets(text),
            nth,
        })
    }

    /// A node's `getPos()`: a comment's is where it starts, though the walk keeps its full start.
    fn pos(n: &crate::ts_kinds::TreeNode) -> u32 {
        match n.kind {
            "SingleLineCommentTrivia" | "MultiLineCommentTrivia" => n.start,
            _ => n.pos,
        }
    }

    /// Where the host finds the walk's `node`.
    fn at(&self, path: &str, node: u64) -> Result<Value, String> {
        let (found, nth) = usize::try_from(node)
            .ok()
            .and_then(|i| self.tree.nodes.get(i).zip(self.nth.get(i)))
            .ok_or_else(|| format!("{path}: node {node} is none of the walk's"))?;
        let offset = |b: u32| {
            usize::try_from(b)
                .ok()
                .and_then(|b| self.utf16.get(b).copied())
                .ok_or_else(|| format!("{path}: a node past the end of the file"))
        };
        let mut at = json!({
            "walk": node,
            "pos": offset(NodeSpans::pos(found))?,
            "start": offset(found.start)?,
            "end": offset(found.end)?,
            "kinds": [found.kind],
        });
        if *nth > 0 {
            at["nth"] = json!(nth);
        }
        Ok(at)
    }
}

/// An element of a file whose view is not built (finding 4923), as the host receives it: `"at"`,
/// `null` for the file itself, else the node's `getStart()` and `getEnd()` in UTF-16 code units and
/// the kinds it can be: the innermost node of the host's own source file with that span and one of
/// those kinds, which the reader's facts span as the walk's node (finding 4910). A function's
/// function-like node is `"fn"`: the nearest ancestor of one of its `kinds` of the innermost node
/// spanning its `body` (any kind but a syntax list), or the node itself where it has no body and is
/// of one of them, as [`function_nodes`] finds it in the walk. The marker's other fields as
/// [`handed_as`] hands them. A marker element that names a node of the walk (a matcher's
/// candidate) has no span to be handed by: it declines by why the view is not built (`reason`).
pub(crate) fn spanned_element(
    path: &str,
    e: &Value,
    utf16: &[u32],
    reason: &str,
) -> Result<Value, String> {
    if e.get("node").is_some() {
        return Err(not_viewed(path, reason));
    }
    let at = |v: &Value, kinds: &[&str]| -> Result<Value, String> {
        let (start, end) = v
            .get(0)
            .and_then(Value::as_u64)
            .zip(v.get(1).and_then(Value::as_u64))
            .and_then(|(s, b)| Some((usize::try_from(s).ok()?, usize::try_from(b).ok()?)))
            .and_then(|(s, b)| Some((*utf16.get(s)?, *utf16.get(b)?)))
            .ok_or_else(|| {
                format!("the native view of {path} is not built, and an element of it names no span ({v})")
            })?;
        Ok(json!({ "start": start, "end": end, "kinds": kinds }))
    };
    if let Some(span) = e.get("call") {
        let at = at(span, &["CallExpression"])?;
        return Ok(with_facts(
            json!({ "file": path, "at": at, "call": true }),
            e,
        ));
    }
    if let Some(span) = e.get("jsx") {
        let at = at(span, &JSX_NODES)?;
        return Ok(with_facts(
            json!({ "file": path, "at": at, "jsx": true }),
            e,
        ));
    }
    if e.get("class").is_some() {
        return Ok(json!({ "file": path, "at": at(&e["span"], &["ClassDeclaration"])? }));
    }
    if e.get("type").is_some() {
        let kinds = ["InterfaceDeclaration", "TypeAliasDeclaration"];
        return Ok(json!({ "file": path, "at": at(&e["span"], &kinds)? }));
    }
    if e.get("function").is_none() {
        return Ok(json!({ "file": path, "at": Value::Null }));
    }
    let body = match e.get("body") {
        Some(b) if !b.is_null() => at(b, &[])?,
        _ => Value::Null,
    };
    Ok(json!({
        "file": path,
        "at": at(&e["function"], &FUNCTION_NODES)?,
        "fn": { "body": body, "kinds": FUNCTION_LIKE },
        "name": e["name"],
        "exported": e["exported"],
        "async": e["async"],
        "scope": e["scope"],
    }))
}

/// The node in `tree` (the walk of `path`) that a marker's element names, and for a function its
/// function-like node.
fn node_in(tree: &Tree, path: &str, e: &Value) -> Result<(usize, Option<usize>), String> {
    if let Some(span) = e.get("call") {
        let (s, b) = (span[0].as_u64(), span[1].as_u64());
        let node = s
            .zip(b)
            .and_then(|(s, b)| spanned(tree, s as u32, b as u32, &["CallExpression"]))
            .ok_or_else(|| format!("{path}: the call at {span} has no node in the walk"))?;
        return Ok((node, None));
    }
    if let Some(span) = e.get("jsx") {
        let (s, b) = (span[0].as_u64(), span[1].as_u64());
        let node = s
            .zip(b)
            .and_then(|(s, b)| {
                spanned(
                    tree,
                    s as u32,
                    b as u32,
                    &["JsxElement", "JsxSelfClosingElement"],
                )
            })
            .ok_or_else(|| format!("{path}: the JSX element at {span} has no node in the walk"))?;
        return Ok((node, None));
    }
    if let Some(k) = e["class"].as_u64() {
        let node = class_node(tree, k as usize)
            .ok_or_else(|| format!("{path}: class {k} has no node in the walk"))?;
        return Ok((node, None));
    }
    if let Some(k) = e["type"].as_u64() {
        let node = type_node(tree, k as usize)
            .ok_or_else(|| format!("{path}: type {k} has no node in the walk"))?;
        return Ok((node, None));
    }
    function_nodes(tree, e).ok_or_else(|| {
        format!(
            "{path}: the function at {} has no node in the walk",
            e["function"]
        )
    })
}

/// The node of the `k`-th class `classes()` selects: the `k`-th `ClassDeclaration` of the walk
/// that lies in no other class (the reader's `class_depth == 0`).
fn class_node(tree: &Tree, k: usize) -> Option<usize> {
    let mut inside: Vec<bool> = vec![false; tree.nodes.len()];
    let mut seen = 0;
    for (i, node) in tree.nodes.iter().enumerate() {
        let outer = node.parent.is_some_and(|p| {
            inside[p] || matches!(tree.nodes[p].kind, "ClassDeclaration" | "ClassExpression")
        });
        inside[i] = outer;
        if node.kind == "ClassDeclaration" && !outer {
            if seen == k {
                return Some(i);
            }
            seen += 1;
        }
    }
    None
}

/// The node of the `k`-th type `types()` selects in a file: its statements' interfaces, then its
/// type aliases (`getInterfaces()`, then `getTypeAliases()`), as the reader orders its type facts.
fn type_node(tree: &Tree, k: usize) -> Option<usize> {
    // A statement of the file: its parent (`getParent()`) is the file itself.
    let statement = |i: usize| tree.nodes[i].parent == Some(0);
    let of = |kind: &str| -> Vec<usize> {
        (0..tree.nodes.len())
            .filter(|&i| tree.nodes[i].kind == kind && statement(i))
            .collect()
    };
    of("InterfaceDeclaration")
        .into_iter()
        .chain(of("TypeAliasDeclaration"))
        .nth(k)
}

/// The kernel's `ConditionContext` as a hand-written condition receives it.
fn context_json(rule: &crate::eval::Rule) -> Value {
    let mut m = serde_json::Map::new();
    m.insert("rule".into(), Value::String(rule.sentence.clone()));
    let id = (rule.id != crate::eval::NO_ID).then(|| rule.id.clone());
    for (k, v) in [
        ("because", &rule.because),
        ("ruleId", &id),
        ("suggestion", &rule.suggestion),
        ("docs", &rule.docs),
    ] {
        if let Some(v) = v {
            m.insert(k.into(), Value::String(v.clone()));
        }
    }
    Value::Object(m)
}

/// Each host condition of the rule, called back: `calls` are the markers' messages
/// (`{"fn", "elements"}`), `source` the text the project read each file from. The answers, by the
/// marker they stand for; `Err` is the rule's decline: the view refused, the function threw, or the
/// host could not answer.
pub fn answer(
    rule: &crate::eval::Rule,
    calls: &[String],
    ask: &mut Asking<'_, '_>,
) -> Result<HashMap<String, Vec<eess_kernel::violation::Violation>>, String> {
    let context = context_json(rule);
    let mut answers = HashMap::new();
    for marker in calls {
        if answers.contains_key(marker) {
            continue;
        }
        let call: Value = serde_json::from_str(marker).map_err(|e| e.to_string())?;
        let marked = call["elements"].as_array().map_or(&[][..], Vec::as_slice);
        let text = ask.ask_own(marked, |elements| {
            let mut request = json!({
                "call": "evaluate",
                "fn": call["fn"],
                "elements": elements,
                "context": context,
            });
            // A cross-layer pair condition: its pairs and layers, by the numbers of the files
            // handed.
            for field in ["pairs", "layers"] {
                if let Some(v) = call.get(field) {
                    request[field] = v.clone();
                }
            }
            request
        })?;
        answers.insert(marker.clone(), violations(&text)?);
    }
    Ok(answers)
}

/// The functions a hand-written predicate holds for: by file, their spans.
pub type Kept = HashMap<String, std::collections::HashSet<(u32, u32)>>;

/// The subjects a hand-written predicate's `undecided` gave causes for (ADR-021): by file and key,
/// the causes, in the order it gave them.
pub type Causes = HashMap<String, HashMap<(u32, u32), Vec<eess_kernel::undecided::Undecided>>>;

/// What a marker answered before the rule is judged asks the host for: a predicate's `test`
/// (`{"test": id, …}`), a matcher's `matches` (`{"match": id, …}`), a key function (`{"key": id,
/// …}`), the types a condition or predicate reads (`{"types": id, …}`); `None` for a
/// condition's marker, answered after.
pub fn marker_kind(marker: &str) -> Option<&'static str> {
    /// A marker's fields that can name its kind, read without its elements (finding 5152).
    #[derive(serde::Deserialize)]
    struct Kinds {
        test: Option<Value>,
        #[serde(rename = "match")]
        matched: Option<Value>,
        key: Option<Value>,
        types: Option<Value>,
        pairs: Option<Value>,
        props: Option<Value>,
        trivia: Option<Value>,
        reads: Option<Value>,
    }
    let v: Kinds = serde_json::from_str(marker).ok()?;
    // By its number: a pair condition's marker holds its `pairs` as a list.
    [
        ("test", v.test),
        ("match", v.matched),
        ("key", v.key),
        ("types", v.types),
        ("pairs", v.pairs),
        ("props", v.props),
        ("trivia", v.trivia),
        ("reads", v.reads),
    ]
    .into_iter()
    .find(|(_, n)| n.as_ref().is_some_and(Value::is_number))
    .map(|(k, _)| k)
}

/// A hand-written matcher's marker (`{"match": id, "elements": [{"file", "node"}…]}`), called back:
/// by file, the nodes its `matches` holds for; `Err` is the rule's decline, as [`answer`]'s.
pub fn matched(
    marker: &str,
    ask: &mut Asking<'_, '_>,
) -> Result<(u64, HashMap<String, std::collections::HashSet<usize>>), String> {
    let call: NodesMarked<'_> = serde_json::from_str(marker).map_err(|e| e.to_string())?;
    let id = call.matched.ok_or("a match marker without its number")?;
    if let Some(why) = call.declined {
        return Err(why);
    }
    let mut kept: HashMap<String, std::collections::HashSet<usize>> = HashMap::new();
    if call.elements.is_empty() {
        return Ok((id, kept));
    }
    let results = asked_by_files("matches", id, &call.elements, ask)?;
    for (e, result) in call.elements.iter().zip(&results) {
        if result
            .as_bool()
            .ok_or("a matcher's result that is not a boolean")?
        {
            let node = e.node.ok_or("a match marker element without its node")?;
            kept.entry(e.file.to_string())
                .or_default()
                .insert(node as usize);
        }
    }
    Ok((id, kept))
}

/// A marker that names nodes of the walk (`matches`, `trivia`), as it is read: its elements
/// borrowed from its text, never a value each (finding 5152: eess's own `check:arch` names
/// 478,555, which as values took some 640 MB).
#[derive(serde::Deserialize)]
struct NodesMarked<'a> {
    #[serde(rename = "match")]
    matched: Option<u64>,
    trivia: Option<u64>,
    declined: Option<String>,
    #[serde(borrow, default)]
    elements: Vec<MarkedNode<'a>>,
}

/// An element of a [`NodesMarked`]: a node of a file's walk.
#[derive(serde::Deserialize)]
struct MarkedNode<'a> {
    #[serde(borrow, default)]
    file: std::borrow::Cow<'a, str>,
    node: Option<u64>,
}

/// A marker that names nodes of the walk (`{"match"|"trivia": id, "elements": [{"file", "node"}…]}`),
/// written as its text: the text `json!` of the same values writes, without a value per element
/// (finding 5152).
pub struct NodeMarker {
    text: String,
    empty: bool,
}

impl NodeMarker {
    /// The marker of the matcher numbered `id`, asked by `key` (`match` or `trivia`).
    pub fn new(key: &str, id: u64) -> Self {
        Self {
            text: format!("{{{}:{id},\"elements\":[", Value::from(key)),
            empty: true,
        }
    }

    /// `nodes` of the file at `path`, after the elements written before.
    pub fn file(&mut self, path: &str, nodes: impl IntoIterator<Item = usize>) {
        let path = Value::from(path).to_string();
        for node in nodes {
            if !self.empty {
                self.text.push(',');
            }
            self.empty = false;
            self.text.push_str("{\"file\":");
            self.text.push_str(&path);
            self.text.push_str(",\"node\":");
            self.text.push_str(&node.to_string());
            self.text.push('}');
        }
    }

    /// The marker's text.
    pub fn written(mut self) -> String {
        self.text.push_str("]}");
        self.text
    }
}

/// The most elements one call back hands the host (finding 5152): a marker that names more is
/// asked in several calls, so neither side holds every element of a large project, its request
/// and its node objects, at once.
const CALL_ELEMENTS: usize = 16_384;

/// The host's results of `call` for each element of `marked`, in its order: asked in calls of
/// whole files of at most [`CALL_ELEMENTS`] elements (a file with more is asked alone), so a node's
/// object stands for one file's nodes in one call, as before; each call with the views of its files
/// the host has not been sent. A call the host refuses refuses them all.
fn asked_by_files(
    call: &str,
    id: u64,
    marked: &[MarkedNode<'_>],
    ask: &mut Asking<'_, '_>,
) -> Result<Vec<Value>, String> {
    let mut results: Vec<Value> = Vec::with_capacity(marked.len());
    let mut from = 0;
    while from < marked.len() {
        let to = whole_files_end(marked, from);
        let part: Vec<Value> = marked[from..to]
            .iter()
            .map(|e| match e.node {
                Some(node) => json!({ "file": e.file, "node": node }),
                None => json!({ "file": e.file }),
            })
            .collect();
        let mut answer = ask_of(
            ask,
            &part,
            false,
            |elements| json!({ "call": call, "fn": id, "elements": elements }),
        )?;
        match answer["results"].take() {
            Value::Array(got) if got.len() == part.len() => results.extend(got),
            _ => return Err("the host's answer has no result for each element".to_string()),
        }
        from = to;
    }
    Ok(results)
}

/// Where the call that hands `marked[from..]` ends: after whole files, at most [`CALL_ELEMENTS`]
/// elements, but always the first file whole.
fn whole_files_end(marked: &[MarkedNode<'_>], from: usize) -> usize {
    let mut to = from;
    while to < marked.len() {
        let file = &marked[to].file;
        let end = to + marked[to..].iter().take_while(|e| e.file == *file).count();
        if to > from && end - from > CALL_ELEMENTS {
            break;
        }
        to = end;
    }
    to
}

/// Hands `marked` over and asks the host the request made of the elements as handed: its answer,
/// read as JSON; a refusal is the rule's decline. `own`: a predicate's test, whose elements are
/// handed as [`Asking::handed_own`] hands them (findings 5690, 5695).
fn ask_of(
    ask: &mut Asking<'_, '_>,
    marked: &[Value],
    own: bool,
    request: impl FnOnce(Vec<Value>) -> Value,
) -> Result<Value, String> {
    let text = if own {
        ask.ask_own(marked, request)?
    } else {
        let (elements, files) = ask.handed(marked)?;
        ask.ask(request(elements), files)?
    };
    let answer: Value =
        serde_json::from_str(&text).map_err(|e| format!("the host's answer is not JSON: {e}"))?;
    refused(&answer)?;
    Ok(answer)
}

/// A hand-written predicate's marker (`{"test": id, "elements"}`, or `{"test": id, "spans"}` for
/// calls or JSX elements: [`SpanMarker`]), called back: the functions its `test` holds for, by
/// file and span, and those its `undecided` gave causes for (the host asks it first, as the
/// kernel's `membership` does: a result that is a list of causes, ADR-021); `Err` is the rule's
/// decline, as [`answer`]'s. `project`: the project the marker's calls and JSX elements were
/// selected from, their facts read from it where they are handed ([`test_answer`], finding 5767).
pub fn tested(
    marker: &str,
    ask: &mut Asking<'_, '_>,
    project: Option<&crate::project::Project>,
) -> Result<(u64, Kept, Causes), String> {
    let call: Value = serde_json::from_str(marker).map_err(|e| e.to_string())?;
    let id = call["test"]
        .as_u64()
        .ok_or("a test marker without its number")?;
    let named = match call.get("spans") {
        Some(spans) => Named::Spans(SpanMarker::read(spans)?),
        None => Named::Elements(call["elements"].as_array().map_or(&[][..], Vec::as_slice)),
    };
    let mut kept: Kept = HashMap::new();
    let mut causes: Causes = HashMap::new();
    if named.len() == 0 {
        return Ok((id, kept, causes));
    }
    // As the context that reads it asks it (findings 5712, 5713): the host judges and spreads.
    // A marker no context said its reading for is not asked (finding 5738).
    let read = match call["read"].as_str() {
        Some(read @ ("two" | "three" | "not")) => read,
        _ => {
            return Err(
                "a hand-written predicate whose reader did not say how it reads the answer (finding 5738)"
                    .into(),
            );
        }
    };
    // A spread that made no cause admits in a `membership` that is `all`, not in one that is `any`.
    let all = call["all"].as_bool().unwrap_or(true);
    let answer = test_answer(ask, &named, project, id, read)?;
    let results = answer["results"]
        .as_array()
        .filter(|r| r.len() == named.len())
        .ok_or("the host's answer has no result for each element")?;
    for (i, result) in results.iter().enumerate() {
        let undecided = match result.as_array() {
            Some(list) if !list.is_empty() => Some(
                list.iter()
                    .map(undecided_cause)
                    .collect::<Result<Vec<_>, String>>()?,
            ),
            _ => None,
        };
        let holds = undecided.is_none()
            && match result {
                Value::Array(_) => all,
                other => other.as_bool().ok_or(
                    "a predicate's result that is not a boolean, nor the causes `membership` made",
                )?,
            };
        if holds || undecided.is_some() {
            let (file, key) = named.key(i)?;
            let file = file.to_string();
            match undecided {
                Some(found) => {
                    causes.entry(file).or_default().insert(key, found);
                }
                None => {
                    kept.entry(file).or_default().insert(key);
                }
            }
        }
    }
    Ok((id, kept, causes))
}

/// What a test marker names ([`tested`]): its elements, or its calls or JSX elements by file.
enum Named<'m> {
    Elements(&'m [Value]),
    Spans(SpanMarker),
}

impl Named<'_> {
    fn len(&self) -> usize {
        match self {
            Named::Elements(marked) => marked.len(),
            Named::Spans(spans) => spans.items.len(),
        }
    }

    /// The file of element `i` and the key [`tested`] keeps it by: a class's or a type's number, a
    /// module's [`MODULE_KEY`], any other element's span.
    fn key(&self, i: usize) -> Result<(&str, (u32, u32)), String> {
        let e = match self {
            Named::Spans(spans) => {
                let &(file, start, end) = spans.items.get(i).ok_or("no such element")?;
                let path = spans.paths.get(file).ok_or("no such file")?;
                return Ok((path, (start, end)));
            }
            Named::Elements(marked) => marked.get(i).ok_or("no such element")?,
        };
        let key = if let Some(k) = e["class"].as_u64().or_else(|| e["type"].as_u64()) {
            class_key(u32::try_from(k).map_err(|_| "a class number out of range")?)
        } else if ["function", "jsx", "call"]
            .iter()
            .all(|k| e.get(*k).is_none())
        {
            MODULE_KEY
        } else {
            let span = e.get("function").or(e.get("call")).unwrap_or(&e["jsx"]);
            let (Some(start), Some(end)) = (span[0].as_u64(), span[1].as_u64()) else {
                return Err("a test marker element without its span".to_string());
            };
            (start as u32, end as u32)
        };
        Ok((e["file"].as_str().unwrap_or_default(), key))
    }

    /// The elements, each as a marker names it: a call or a JSX element by its file and span.
    fn elements(&self) -> std::borrow::Cow<'_, [Value]> {
        match self {
            Named::Elements(marked) => std::borrow::Cow::Borrowed(marked),
            Named::Spans(spans) => std::borrow::Cow::Owned(
                spans
                    .items
                    .iter()
                    .map(|&(file, start, end)| {
                        let path = spans.paths.get(file).map_or("", String::as_str);
                        let mut e = json!({ "file": path });
                        e[spans.of] = json!([start, end]);
                        e
                    })
                    .collect(),
            ),
        }
    }
}

/// A test marker's calls or JSX elements, by file (`{"of": "call" | "jsx", "files": [[path,
/// [start, end, …]]…]}`, byte spans; finding 5767): each path written once and no element made, as
/// [`span_marker`] writes it.
struct SpanMarker {
    of: &'static str,
    paths: Vec<String>,
    /// Each element: its file's place in `paths`, and its span.
    items: Vec<(usize, u32, u32)>,
}

impl SpanMarker {
    fn read(v: &Value) -> Result<SpanMarker, String> {
        let of = match v["of"].as_str() {
            Some("call") => "call",
            Some("jsx") => "jsx",
            _ => {
                return Err(format!(
                    "a test marker's spans of no kind it names ({})",
                    v["of"]
                ));
            }
        };
        let mut paths = Vec::new();
        let mut items = Vec::new();
        for entry in v["files"].as_array().map_or(&[][..], Vec::as_slice) {
            let path = entry[0]
                .as_str()
                .ok_or("a test marker's spans of no file")?;
            let spans = entry[1].as_array().map_or(&[][..], Vec::as_slice);
            for pair in spans.chunks(2) {
                let at = |k: usize| {
                    pair.get(k)
                        .and_then(Value::as_u64)
                        .and_then(|n| u32::try_from(n).ok())
                };
                let (Some(start), Some(end)) = (at(0), at(1)) else {
                    return Err(format!("a test marker's span of {path} that is not one"));
                };
                items.push((paths.len(), start, end));
            }
            paths.push(path.to_string());
        }
        Ok(SpanMarker { of, paths, items })
    }
}

/// A test marker's calls (`of` is `"call"`) or JSX elements, by file and byte span, written as
/// [`SpanMarker`] reads it: a file with none is left out.
pub fn span_marker<'f>(
    of: &str,
    files: impl IntoIterator<Item = (&'f str, Vec<(u32, u32)>)>,
) -> String {
    let mut out = format!(r#"{{"of":"{of}","files":["#);
    let mut first = true;
    for (path, spans) in files {
        if spans.is_empty() {
            continue;
        }
        if !first {
            out.push(',');
        }
        first = false;
        out.push('[');
        out.push_str(&Value::from(path).to_string());
        out.push_str(",[");
        for (k, (start, end)) in spans.into_iter().enumerate() {
            if k > 0 {
                out.push(',');
            }
            out.push_str(&start.to_string());
            out.push(',');
            out.push_str(&end.to_string());
        }
        out.push_str("]]");
    }
    out.push_str("]}");
    out
}

/// The host's answer to a predicate's `test` (`id`, asked as `read` asks it) of what `named`
/// names, read as JSON. Calls or JSX elements of a project the caller holds are handed by file,
/// each by its span and facts ([`own_spans`], finding 5767): the host finds the caller's own nodes
/// there. Where the host wants a file (the caller's project holds no node there), or the elements
/// are of another kind, they are handed as [`Asking::handed_own`] or [`Asking::handed`] hands them,
/// each call and JSX element with its facts read from `project`.
fn test_answer(
    ask: &mut Asking<'_, '_>,
    named: &Named<'_>,
    project: Option<&crate::project::Project>,
    id: u64,
    read: &str,
) -> Result<Value, String> {
    if let (Named::Spans(spans), Some(project), true) = (named, project, ask.own_nodes)
        && let Some(own) = own_spans(spans, project)
        && let Some(text) =
            ask.ask_spans(json!({ "call": "test", "fn": id, "read": read }), &own)?
    {
        let answer: Value = serde_json::from_str(&text)
            .map_err(|e| format!("the host's answer is not JSON: {e}"))?;
        refused(&answer)?;
        return Ok(answer);
    }
    let marked = named.elements();
    // Only a marker that names a call or a JSX element by its span alone is copied with facts.
    let factual = project
        .filter(|_| {
            marked.iter().any(|e| {
                (e.get("call").is_some() || e.get("jsx").is_some()) && e.get("facts").is_none()
            })
        })
        .map(|p| with_facts_of(&marked, p));
    ask_of(
        ask,
        factual.as_deref().unwrap_or(&marked),
        true,
        |elements| json!({ "call": "test", "fn": id, "elements": elements, "read": read }),
    )
}

/// The facts of a call or a JSX element of `file` ([`CallFact::handed`], [`JsxFact::handed`]),
/// found by its marker's byte span; `of` names which. Each file's spans are indexed once.
///
/// [`CallFact::handed`]: crate::calls::CallFact::handed
/// [`JsxFact::handed`]: crate::rest::JsxFact::handed
struct Facts<'p> {
    files: HashMap<&'p str, &'p crate::project::File>,
    file: Option<(&'p crate::project::File, Spans)>,
}

/// A file's calls or JSX elements, each's place by its byte span.
type Spans = HashMap<(u64, u64), usize>;

impl<'p> Facts<'p> {
    fn of(project: &'p crate::project::Project) -> Self {
        Facts {
            files: project.files.iter().map(|f| (f.path.as_str(), f)).collect(),
            file: None,
        }
    }

    /// The file of `path` and the place among its calls (`of` is `"call"`) or JSX elements of the
    /// one `span` names.
    fn find(
        &mut self,
        path: &str,
        of: &str,
        span: &Value,
    ) -> Option<(&'p crate::project::File, usize)> {
        if self.file.as_ref().is_none_or(|(f, _)| f.path != path) {
            let file = *self.files.get(path)?;
            let spans: Spans = if of == "call" {
                let calls = file.facts.call_list.iter();
                calls
                    .enumerate()
                    .map(|(k, c)| ((u64::from(c.start), u64::from(c.end)), k))
                    .collect()
            } else {
                let jsx = file.facts.rest.jsx.iter();
                jsx.enumerate()
                    .map(|(k, j)| ((u64::from(j.start), u64::from(j.end)), k))
                    .collect()
            };
            self.file = Some((file, spans));
        }
        let (file, spans) = self.file.as_ref()?;
        let key = (span.get(0)?.as_u64()?, span.get(1)?.as_u64()?);
        Some((*file, *spans.get(&key)?))
    }
}

/// `marked` with each call and JSX element's facts, read from `project` where the marker names it
/// by its span alone ([`SpanMarker`]).
fn with_facts_of(marked: &[Value], project: &crate::project::Project) -> Vec<Value> {
    let mut facts = Facts::of(project);
    marked
        .iter()
        .map(|e| {
            let mut e = e.clone();
            let of = if e.get("call").is_some() {
                "call"
            } else {
                "jsx"
            };
            let found = e
                .get(of)
                .filter(|_| e.get("facts").is_none())
                .and_then(|span| facts.find(e["file"].as_str()?, of, span));
            if let (Some((file, k)), Some(o)) = (found, e.as_object_mut()) {
                let handed = if of == "call" {
                    file.facts
                        .call_list
                        .get(k)
                        .map(|c| c.handed(&file.facts.source))
                } else {
                    file.facts.rest.jsx.get(k).map(crate::rest::JsxFact::handed)
                };
                if let Some(handed) = handed {
                    o.insert("facts".to_string(), handed);
                }
            }
            e
        })
        .collect()
}

/// A test's calls or JSX elements of `project` ([`SpanMarker`]), as a call back hands them by file
/// (finding 5767): `{"of": "call" | "jsx", "files": [[path, flat]…]}`, each file's `flat` one
/// list of its elements in the marker's order, by UTF-16 offsets: a call's `start, end, object,
/// method, n` and its `n` arguments as `collectCallsOfFiles` answers them (finding 5725,
/// [`CallFact::write_flat`]), a JSX element's `start, end, facts` ([`JsxFact::handed`]). Each path is
/// sent once, and nothing the host does not read. `None` where the marker names an element
/// `project` does not hold.
///
/// [`CallFact::write_flat`]: crate::calls::CallFact::write_flat
/// [`JsxFact::handed`]: crate::rest::JsxFact::handed
fn own_spans(spans: &SpanMarker, project: &crate::project::Project) -> Option<String> {
    use std::io::Write;
    let files: HashMap<&str, &crate::project::File> =
        project.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let mut out: Vec<u8> = Vec::with_capacity(spans.items.len() * 48);
    write!(out, r#"{{"of":"{}","files":["#, spans.of).ok()?;
    let mut items = spans.items.iter().peekable();
    for (n, path) in spans.paths.iter().enumerate() {
        let file = *files.get(path.as_str())?;
        let source = &file.facts.source;
        let utf16 = Utf16At::of(source);
        let at = |byte: u32| utf16.at(byte);
        out.extend_from_slice(if n == 0 { b"[" } else { b",[" });
        serde_json::to_writer(&mut out, path).ok()?;
        out.extend_from_slice(b",[");
        // The marker names a file's elements in the order the project holds them: each is found
        // from the last one on.
        let mut from = 0;
        let mut first = true;
        while let Some(&(_, start, end)) = items.next_if(|(f, _, _)| *f == n) {
            if !first {
                out.push(b',');
            }
            first = false;
            write!(out, "{},{},", at(start)?, at(end)?).ok()?;
            if spans.of == "jsx" {
                let jsx = &file.facts.rest.jsx;
                let k = place_from(jsx, from, |j| (j.start, j.end) == (start, end))?;
                from = k + 1;
                serde_json::to_writer(&mut out, &jsx.get(k)?.handed()).ok()?;
            } else {
                let calls = &file.facts.call_list;
                let k = place_from(calls, from, |c| (c.start, c.end) == (start, end))?;
                from = k + 1;
                calls.get(k)?.write_flat(&mut out, source).ok()?;
            }
        }
        out.extend_from_slice(b"]]");
    }
    out.extend_from_slice(b"]}");
    String::from_utf8(out).ok()
}

/// The place of the first of `list` that `is` holds for, looked for from `from` on, then from the
/// start.
fn place_from<T>(list: &[T], from: usize, is: impl Fn(&T) -> bool) -> Option<usize> {
    let after = list.get(from..).and_then(|rest| rest.iter().position(&is));
    after.map(|k| k + from).or_else(|| list.iter().position(is))
}

/// `noAnyProperties()`'s marker (`{"props": 0, "elements": [{"file", "class"}…]}`), called back as
/// a type read of the host's checker (`{"call": "typeReads", "read": {"of": "properties"}, …}`): by
/// file and class number, `getType().getText()` of each of the class's `getProperties()`; `Err`
/// is the rule's decline, as [`answer`]'s.
pub fn property_types(
    marker: &str,
    ask: &mut Asking<'_, '_>,
) -> Result<HashMap<(String, usize), Vec<String>>, String> {
    let call: Value = serde_json::from_str(marker).map_err(|e| e.to_string())?;
    let marked = call["elements"].as_array().map_or(&[][..], Vec::as_slice);
    let mut kept = HashMap::new();
    if marked.is_empty() {
        return Ok(kept);
    }
    // Each class with the spans of its property declarations the engine sent, by which the host's
    // checker types them (finding 5983).
    let answer = ask_of(ask, marked, false, |mut elements| {
        for (h, e) in elements.iter_mut().zip(marked) {
            if let (Some(props), Some(h)) = (e.get("props"), h.as_object_mut()) {
                h.insert("props".to_string(), props.clone());
            }
        }
        json!({ "call": "typeReads", "read": { "of": "properties", "depth": 0 }, "elements": elements })
    })?;
    let results = answer["results"]
        .as_array()
        .filter(|r| r.len() == marked.len())
        .ok_or("the host's answer has no result for each element")?;
    for (e, result) in marked.iter().zip(results) {
        let class = e["class"]
            .as_u64()
            .and_then(|k| usize::try_from(k).ok())
            .ok_or("a property read of an element that is not a class")?;
        let texts = result
            .as_array()
            .and_then(|list| {
                list.iter()
                    .map(|t| t.as_str().map(str::to_string))
                    .collect::<Option<Vec<_>>>()
            })
            .ok_or("a class's property types that are not texts")?;
        kept.insert(
            (e["file"].as_str().unwrap_or_default().to_string(), class),
            texts,
        );
    }
    Ok(kept)
}

/// The `file` of a cause that is `null` or `undefined` ([`absent_cause`]): no path is this text.
const ABSENT_CAUSE: &str = "\u{0}a cause that is ";

/// Whether a cause is `null` or `undefined` (finding 5711): which, as JavaScript writes it.
pub fn absent_cause(u: &eess_kernel::undecided::Undecided) -> Option<&str> {
    (u.file == ABSENT_CAUSE).then_some(u.element.as_str())
}

/// The text a member stands as whose template literal throws (a symbol, finding 5737), before the
/// error's name and message: no text a caller writes begins so.
const THROWS: &str = "\u{0}throws ";

/// What `refuseUndecided` throws writing the cause `u` (`${first.element}: ${first.message}`,
/// finding 5737): the first of its two members whose template literal throws, as `(name, message)`.
pub fn thrown_writing(u: &eess_kernel::undecided::Undecided) -> Option<(String, String)> {
    [&u.element, &u.message].into_iter().find_map(|t| {
        let (name, message) = t.strip_prefix(THROWS)?.split_once('\u{0}')?;
        Some((name.to_string(), message.to_string()))
    })
}

/// One cause a predicate's `undecided` gave, or `membership` spread its `test()`'s value into, as
/// the host wrote it (findings 5711, 5712): `{"$cause": "null" | "undefined"}` for a cause that is
/// `null` or `undefined` ([`absent_cause`]), else its four members each tagged where JSON cannot
/// hold them. Its `element` and `message` are kept as a template literal writes them (the door's
/// refusal names them so), its `file` as text where it is, its `line` where it is a line.
pub(crate) fn undecided_cause(value: &Value) -> Result<eess_kernel::undecided::Undecided, String> {
    if let Some(kind) = value.get("$cause").and_then(Value::as_str) {
        return Ok(eess_kernel::undecided::Undecided {
            file: ABSENT_CAUSE.to_string(),
            line: 0,
            element: kind.to_string(),
            message: String::new(),
            advice: None,
        });
    }
    let text = |k: &str| {
        written_text(value.get(k)).ok_or_else(|| {
            format!(
                "a hand-written predicate gave a cause whose `{k}` is not text, a number, a boolean, null, undefined or a member the host wrote (finding 5737): {value}"
            )
        })
    };
    Ok(eess_kernel::undecided::Undecided {
        file: value
            .get("file")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        line: value
            .get("line")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .unwrap_or(0),
        element: text("element")?,
        message: text("message")?,
        advice: None,
    })
}

/// A member of a cause as a template literal writes it (`${first.element}`), as the host tagged it:
/// a missing one, or `{"$undefined"}`, is `undefined`; one that is not a primitive as the host's
/// template wrote it (`{"$member": {"text" | "threw"}}`, finding 5737), or [`THROWS`] what writing
/// it throws; `None` for one the host did not write.
fn written_text(v: Option<&Value>) -> Option<String> {
    if let Some(member) = v.and_then(|v| v.get("$member")) {
        return match (
            member.get("text").and_then(Value::as_str),
            member.get("threw"),
        ) {
            (Some(text), _) => Some(text.to_string()),
            (None, Some(threw)) => Some(format!(
                "{THROWS}{}\u{0}{}",
                threw["name"].as_str().unwrap_or("Error"),
                threw["message"].as_str().unwrap_or("")
            )),
            (None, None) => None,
        };
    }
    Some(match v {
        None => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n
            .as_f64()
            .map_or_else(|| n.to_string(), eess_kernel::js::number),
        Some(Value::Object(o)) if o.contains_key("$undefined") => "undefined".into(),
        Some(Value::Object(o)) => o
            .get("$number")
            .or_else(|| o.get("$bigint"))
            .and_then(Value::as_str)?
            .to_string(),
        Some(Value::Array(_)) => return None,
    })
}

/// A trivia matcher's marker (`{"trivia": id, "elements": [{"file", "node"}…]}`), called back:
/// by file and node, the byte positions of the comments its `matchedTriviaPositions` gave (the
/// host's are UTF-16, as TypeScript counts); `Err` is the rule's decline, as [`answer`]'s.
pub fn trivia(marker: &str, ask: &mut Asking<'_, '_>) -> Result<(u64, Positions), String> {
    let call: NodesMarked<'_> = serde_json::from_str(marker).map_err(|e| e.to_string())?;
    let id = call.trivia.ok_or("a trivia marker without its number")?;
    if let Some(why) = call.declined {
        return Err(why);
    }
    let mut kept: Positions = HashMap::new();
    if call.elements.is_empty() {
        return Ok((id, kept));
    }
    let results = asked_by_files("trivia", id, &call.elements, ask)?;
    // The text of the file whose elements are read now: read once for them.
    let mut source: Option<(&str, String)> = None;
    for (e, result) in call.elements.iter().zip(&results) {
        let path: &str = &e.file;
        let node = e.node.ok_or("a trivia marker element without its node")? as usize;
        if source.as_ref().is_none_or(|(of, _)| *of != path) {
            let text = (ask.source)(path)
                .ok_or("a trivia marker element in a file the rule does not hold")?;
            source = Some((path, text));
        }
        let text = &source.as_ref().ok_or("a text just read")?.1;
        let positions = result
            .as_array()
            .ok_or("a trivia matcher's result that is not a list of positions")?
            .iter()
            .map(|p| {
                p.as_u64()
                    .and_then(|p| class_search::byte_of(text, p))
                    .ok_or_else(|| {
                        format!("a trivia matcher's position that is not one of {path}: {p}")
                    })
            })
            .collect::<Result<Vec<u32>, String>>()?;
        if !positions.is_empty() {
            kept.entry(path.to_string())
                .or_default()
                .insert(node, positions);
        }
    }
    Ok((id, kept))
}

/// A key function's marker (`{"key": id, "elements": [{"file", "call": [start, end]}…]}`), called
/// back: by file and call span, the keys it gave (`results`: a key or a list of keys per call);
/// `Err` is the rule's decline, as [`answer`]'s.
pub fn keyed(marker: &str, ask: &mut Asking<'_, '_>) -> Result<(u64, Keys), String> {
    let call: Value = serde_json::from_str(marker).map_err(|e| e.to_string())?;
    let id = call["key"]
        .as_u64()
        .ok_or("a key marker without its number")?;
    let marked = call["elements"].as_array().map_or(&[][..], Vec::as_slice);
    let mut kept: Keys = HashMap::new();
    if marked.is_empty() {
        return Ok((id, kept));
    }
    let answer = ask_of(
        ask,
        marked,
        false,
        |elements| json!({ "call": "key", "fn": id, "elements": elements }),
    )?;
    let results = answer["results"]
        .as_array()
        .filter(|r| r.len() == marked.len())
        .ok_or("the host's answer has no result for each element")?;
    for (e, result) in marked.iter().zip(results) {
        let keys: Vec<String> = match result {
            Value::String(k) => vec![k.clone()],
            Value::Array(list) => list
                .iter()
                .map(|k| k.as_str().map(str::to_string))
                .collect::<Option<_>>()
                .ok_or("a key function returned a list with a key that is not text")?,
            _ => return Err("a key function returned something that is not a key".to_string()),
        };
        // A call or a function by its span, a class by its number, a module (a cross-layer
        // extractor's file) as the file itself.
        let at = match e.get("call").or(e.get("function")) {
            None if e["class"].is_u64() => class_key(
                u32::try_from(e["class"].as_u64().unwrap_or(0))
                    .map_err(|_| "a class number out of range")?,
            ),
            None => MODULE_KEY,
            Some(span) => {
                let (Some(start), Some(end)) = (span[0].as_u64(), span[1].as_u64()) else {
                    return Err("a key marker element without its span".to_string());
                };
                (start as u32, end as u32)
            }
        };
        kept.entry(e["file"].as_str().unwrap_or_default().to_string())
            .or_default()
            .insert(at, keys);
    }
    Ok((id, kept))
}

/// A cross-layer mapping's marker (`{"pairs": id, "elements": [left, right, left, right…]}`), each
/// pair of files asked of the caller's `mapping(fn)`: the pairs (left path, right path) it kept;
/// `Err` is the rule's decline, as [`answer`]'s.
pub fn paired(
    marker: &str,
    ask: &mut Asking<'_, '_>,
) -> Result<(u64, std::collections::HashSet<(String, String)>), String> {
    let call: Value = serde_json::from_str(marker).map_err(|e| e.to_string())?;
    let id = call["pairs"]
        .as_u64()
        .ok_or("a pairs marker without its number")?;
    let marked = call["elements"].as_array().map_or(&[][..], Vec::as_slice);
    let mut kept = std::collections::HashSet::new();
    if marked.is_empty() {
        return Ok((id, kept));
    }
    let answer = ask_of(
        ask,
        marked,
        false,
        |elements| json!({ "call": "pairs", "fn": id, "elements": elements }),
    )?;
    let results = answer["results"]
        .as_array()
        .filter(|r| r.len() * 2 == marked.len())
        .ok_or("the host's answer has no result for each pair")?;
    for (pair, result) in marked.chunks(2).zip(results) {
        if result
            .as_bool()
            .ok_or("a mapping's result that is not a boolean")?
        {
            let path = |e: &Value| e["file"].as_str().unwrap_or_default().to_string();
            kept.insert((path(&pair[0]), path(&pair[1])));
        }
    }
    Ok((id, kept))
}

/// The rule's decline by what a host's answer says, if it declined or threw.
fn refused(answer: &Value) -> Result<(), String> {
    if let Some(why) = answer.get("declined") {
        return Err(format!(
            "a hand-written function asked the native view what it does not answer: {}",
            why.as_str().unwrap_or_default()
        ));
    }
    if let Some(threw) = answer.get("threw") {
        return Err(format!(
            "the hand-written function threw: {}",
            threw.as_str().unwrap_or_default()
        ));
    }
    Ok(())
}

/// The findings a host's answer holds, or the rule's decline by what it says.
fn violations(text: &str) -> Result<Vec<eess_kernel::violation::Violation>, String> {
    let answer: Value =
        serde_json::from_str(text).map_err(|e| format!("the host's answer is not JSON: {e}"))?;
    if let Some(why) = answer.get("declined") {
        return Err(format!(
            "a hand-written condition asked the native view what it does not answer: {}",
            why.as_str().unwrap_or_default()
        ));
    }
    if let Some(threw) = answer.get("threw") {
        return Err(format!(
            "the hand-written condition threw: {}",
            threw.as_str().unwrap_or_default()
        ));
    }
    let found = answer
        .get("violations")
        .cloned()
        .ok_or("the host's answer has no violations")?;
    serde_json::from_value(found)
        .map_err(|e| format!("the condition returned something that is not a violation: {e}"))
}

#[cfg(test)]
mod tests;
