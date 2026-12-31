//! Native facts reader: parse each file once, walk it once, print plain facts as JSON.
//! Paths arrive on stdin, one per line. Files are read in parallel.
use std::collections::BTreeSet;

use oxc_allocator::Allocator;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_span::SourceType;
use serde::Serialize;

/// What a module exports and imports, from one walk of it.
mod exports;
use exports::{module_tables, symbol_number};
/// What a CommonJS module exports, as TypeScript's binder reads it.
mod commonjs;
/// Whether a module's first name, or a member of it, is declared (finding 5858).
mod declared;
/// What a file exports with no `export` before it.
mod exported_names;
/// The modules a JavaScript file's JSDoc comments name.
mod jsdoc;
/// A `.json` file read as TypeScript reads it.
pub mod json;
/// What the names of a file lead to.
pub mod leads;
/// Whether TypeScript reads a file as a module.
mod module_kind;
/// The literals of TypeScript's TSX parse of a file, its JSX recovery followed (finding 5870).
mod tsx_mask;
pub(crate) use exported_names::exported_names;
pub(crate) use module_kind::{exports_what_it_declares, is_external_module};
pub(crate) use tsx_mask::{
    JsDocType, OrdinaryToken, TypeEvent, jsdoc_default, jsdoc_type, jsdoc_type_arguments,
    jsdoc_type_unbraced, modifier, ordinary_token, reserved_word,
};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    pub kind: &'static str,
    pub specifier: String,
    /// Offset of the specifier literal: source order within the file.
    pub pos: u32,
    pub line: u32,
    pub bound: Option<Vec<String>>,
    /// The names crossing the edge as eess-ts's `ModuleEdge.names` defines them.
    pub names: Vec<String>,
    /// Erased at compile time, by eess-ts's `isErased`.
    pub type_only: bool,
    /// The `type` modifier sits on the statement itself (`import type`, `export type`).
    pub decl_type_only: bool,
    /// The mode its `resolution-mode` attribute names, on an import type or an exclusively
    /// type-only import or export (`getResolutionModeOverride`, finding 5749).
    #[serde(skip)]
    pub written_mode: Option<crate::project::Mode>,
}

#[derive(Default)]
struct EdgeExtra {
    names: Vec<String>,
    type_only: bool,
    decl_type_only: bool,
    written_mode: Option<crate::project::Mode>,
}

/// The mode a `resolution-mode` attribute names (`getResolutionModeOverride`): the only entry of
/// the attributes, its key the string `'resolution-mode'`, its value `'import'` or `'require'`.
fn resolution_mode<'k>(
    mut entries: impl ExactSizeIterator<Item = (Option<&'k str>, Option<&'k str>)>,
) -> Option<crate::project::Mode> {
    if entries.len() != 1 {
        return None;
    }
    match entries.next()? {
        (Some("resolution-mode"), Some("import")) => Some(crate::project::Mode::Import),
        (Some("resolution-mode"), Some("require")) => Some(crate::project::Mode::Require),
        _ => None,
    }
}

/// The mode the `with` clause of a declaration names, where it is exclusively type-only.
fn type_only_mode(type_only: bool, clause: Option<&WithClause>) -> Option<crate::project::Mode> {
    type_only.then(|| clause_mode(clause)).flatten()
}

/// The mode the `with` clause of an exclusively type-only import or export names.
fn clause_mode(clause: Option<&WithClause>) -> Option<crate::project::Mode> {
    resolution_mode(clause?.with_entries.iter().map(|entry| {
        let key = match &entry.key {
            ImportAttributeKey::StringLiteral(s) => s.value.as_str(),
            ImportAttributeKey::Identifier(_) => None,
        };
        (key, entry.value.value.as_str())
    }))
}

/// The mode the options of a JSDoc comment's import type name, as written after its specifier
/// ([`import_type_mode`], finding 5793).
#[expect(
    clippy::disallowed_types,
    reason = "an expression in a comment, whose parse is a `Result` already"
)]
fn jsdoc_mode(options: Option<&str>) -> Option<crate::project::Mode> {
    let allocator = Allocator::default();
    let parsed = oxc_parser::Parser::new(&allocator, options?, SourceType::ts()).parse_expression();
    match parsed.ok()? {
        Expression::ObjectExpression(object) => import_type_mode(Some(&object)),
        _ => None,
    }
}

/// The mode the options of an import type name: `{ with: { 'resolution-mode': … } }` (or
/// `assert`), its value a string.
fn import_type_mode(options: Option<&ObjectExpression>) -> Option<crate::project::Mode> {
    let ObjectPropertyKind::ObjectProperty(outer) = options?.properties.first()? else {
        return None;
    };
    let keyword = match &outer.key {
        PropertyKey::StaticIdentifier(name) => name.name.as_str(),
        _ => return None,
    };
    if !matches!(keyword, "with" | "assert") {
        return None;
    }
    let Expression::ObjectExpression(attributes) = &outer.value else {
        return None;
    };
    resolution_mode(attributes.properties.iter().map(|property| match property {
        ObjectPropertyKind::ObjectProperty(p) => {
            let key = match &p.key {
                PropertyKey::StaticStringLiteral(s) => s.value.as_str(),
                _ => None,
            };
            let value = match &p.value {
                Expression::StringLiteral(s) => s.value.as_str(),
                Expression::TemplateLiteral(t) if t.is_no_substitution_template() => {
                    t.quasis.first().and_then(|q| q.value.cooked?.as_str())
                }
                _ => None,
            };
            (key, value)
        }
        ObjectPropertyKind::SpreadProperty(_) => (None, None),
    }))
}

/// One place a body rule looks at: where it is, and the declaration it sits in.
#[derive(Serialize, Clone, Default)]
pub struct Site {
    pub line: u32,
    /// The enclosing declaration's dotted name, as eess-ts's `enclosingScopeName` gives it.
    pub scope: Option<String>,
    /// The dotted GLOBAL name a call calls or a read reads: bindings followed, leading global
    /// objects dropped. A site whose name provably is not a global is not recorded at all.
    pub name: String,
    /// The node's span, and which kind of node it is: 0 a property access, 1 an element access,
    /// 2 a bare name. `functions()` rules read these to place a site in a function.
    pub pos: u32,
    pub end: u32,
    pub kind: u8,
}

/// A match of one data matcher: which matcher, where, and its span for the innermost rule.
#[derive(Serialize, Clone)]
pub struct Match {
    pub matcher: usize,
    /// Where this node's kind comes among the kinds its matcher names.
    pub rank: u8,
    pub line: u32,
    pub scope: Option<String>,
    pub start: u32,
    pub end: u32,
    /// The match is a comment, not a node.
    pub trivia: bool,
    /// Whether the match's span is the node `getElementName` names it by (finding 3975).
    #[serde(skip)]
    pub node: MatchedNode,
    /// A comment node that leads a list: the list's span, which eess-ts walks right before it.
    #[serde(skip)]
    pub after_list: Option<(u32, u32)>,
}

impl Match {
    /// Where eess-ts's pre-order walk meets the match: by its start, an enclosing node before what
    /// it encloses, and a comment node that leads a list right after that list, which starts at its
    /// first element, after the comment (finding 5836).
    pub fn walk_order(&self) -> (u32, std::cmp::Reverse<u32>, bool) {
        match self.after_list {
            Some((start, end)) => (start, std::cmp::Reverse(end), true),
            None => (self.start, std::cmp::Reverse(self.end), false),
        }
    }
}

/// Whether a broad match's span is a node of ts-morph's walk (finding 3975).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub enum MatchedNode {
    /// The node of the match's own span.
    #[default]
    Own,
    /// A span in a doc comment under which ts-morph has no node whose text holds: this engine
    /// cannot tell which node eess-ts reports.
    Unknown,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Facts {
    pub file: String,
    /// Why the parser gave up on the file, where it did: every other fact is empty then, and says
    /// nothing of it (bug 1163).
    #[serde(skip)]
    pub gave_up: Option<json::GaveUp>,
    pub errors: usize,
    pub edges: Vec<Edge>,
    pub declared: Vec<String>,
    pub as_assertions: Vec<Site>,
    pub non_null: Vec<Site>,
    pub calls: Vec<Site>,
    pub reads: Vec<Site>,
    pub news: Vec<Site>,
    /// `new X()` where `X` is a plain name chain: the global name it constructs.
    pub new_globals: Vec<Site>,
    /// What the `functions()` body matchers match, and the file's decision points.
    pub fn_hits: Vec<crate::functions::Hit>,
    pub decisions: Vec<(u32, u32)>,
    /// A silent catch: its line and eess-ts's message for it.
    pub silent_catches: Vec<(Site, String)>,
    pub matches: Vec<Match>,
    /// The file's `eess-exclude` waivers, as the kernel reads them behind this dialect's mask.
    #[serde(skip)]
    pub waivers: std::sync::Arc<eess_kernel::exclusion_comments::ParseResult>,
    /// Why the file's waivers are not read as eess-ts reads them, where they are not ([`waivers`],
    /// finding 5862): a rule over its project is declined.
    #[serde(skip)]
    pub waivers_unread: Option<String>,
    pub classes: Vec<ClassFact>,
    pub functions: Vec<crate::functions::FunctionFact>,
    /// The functions handed to calls, for `within()`.
    #[serde(skip)]
    pub callbacks: Vec<crate::functions::Callback>,
    /// The lines that hold code: any token that is not a comment.
    pub code_lines: Vec<u32>,
    pub exports: Vec<Export>,
    /// Whether TypeScript reads the file as a module ([`is_external_module`], finding 5790): an
    /// import of a script names no file.
    #[serde(skip)]
    pub module: bool,
    /// The types a JavaScript module's JSDoc `@typedef` and `@callback` tags declare at its top,
    /// which it exports: each name and its tag's line, in the order the binder binds them (finding
    /// 5793).
    #[serde(skip)]
    pub typedefs: Vec<(String, u32)>,
    /// The names a JavaScript module with no import or export syntax exports by CommonJS
    /// assignments, in the order the binder binds them ([`CommonJsExport`], finding 5826).
    #[serde(skip)]
    pub commonjs: Vec<CommonJsExport>,
    /// `module.exports = require('s')` (or a name so bound), the one value the module assigns
    /// `module.exports`: a member read through the module reads `s`'s (finding 5857).
    #[serde(skip)]
    pub commonjs_required: Option<String>,
    /// The symbols the file exports by an `export = a` or a CommonJS assignment that names them
    /// (`module.exports = { a }`, bug 1180).
    #[serde(skip)]
    pub assigned_exports: Vec<u32>,
    /// Names a JavaScript file binds to a `require()` by an assignment (`m = require('s')`), no
    /// alias of the module's value (finding 5857).
    #[serde(skip)]
    pub assigned_requires: Vec<u32>,
    /// What the names of the file lead to, by which an ancestor is followed (bug 1191).
    #[serde(skip)]
    pub leads: leads::Leads,
    /// Classes whose declaration a decorator leads (`@d export class C`): eess-ts asks the
    /// references at the `@`, which has none, so their exports are unused (finding 5827).
    #[serde(skip)]
    pub decorator_led: Vec<u32>,
    /// `export as namespace N`: a UMD module (finding 5855).
    #[serde(skip)]
    pub umd: bool,
    /// What the references of the file's first token are ([`FirstToken`], finding 5792).
    #[serde(skip)]
    pub first_token: FirstToken,
    /// What the file declares globally ([`Globals`], finding 5858).
    #[serde(skip)]
    pub globals: Globals,
    /// Where the file is `export = m` of a namespace `m`: the members it exports, each name, symbol
    /// and line, functions first (finding 5792).
    #[serde(skip)]
    pub assigned_members: Vec<(String, u32, u32)>,
    pub import_bindings: Vec<ImportBinding>,
    /// Symbols something in this file refers to, other than at their declaration.
    pub referenced: Vec<u32>,
    /// `binding.a.b`, where `binding` is imported: the import's symbol and the members after it.
    pub namespace_uses: Vec<(u32, Vec<String>)>,
    /// The declared name of each exported local symbol.
    pub local_names: Vec<(u32, String)>,
    /// Each `declare module "x" { … }` of a module (an augmentation of x, which TypeScript merges
    /// into x's exports): the specifier as written, and the names its block exports.
    #[serde(skip)]
    pub augments: Vec<(String, Vec<String>)>,
    /// `import('s').Member` and `(await import('s')).member`: the specifier and the first name
    /// after it.
    pub type_expression_uses: Vec<TypeUse>,
    /// A name bound to the module namespace a dynamic `import('s')` gives (`const m = await
    /// import('s')`): its symbol and the specifier.
    pub dynamic_namespaces: Vec<(u32, String)>,
    /// Each module whose value this file hands where only the type checker follows it (stored,
    /// returned, passed on, a name bound to it read as a value), with the line (finding 3851).
    #[serde(skip)]
    pub escaped_modules: Vec<(String, u32)>,
    /// Each exported alias of a whole module (`export type M = typeof import('s')`) this file uses
    /// only as an annotation: the alias, `s` and the line; what a file that imports it does with
    /// it decides whether the module is handed on (finding 5778).
    #[serde(skip)]
    pub exported_module_aliases: Vec<(u32, String, u32)>,
    /// A name annotated with an imported type (`m: M`, `M` imported), which is a module's
    /// namespace where `M` is an exported alias of one: the name and the import's symbol.
    #[serde(skip)]
    pub typed_by_import: Vec<(u32, u32)>,
    /// The names a pattern annotated with an imported type takes (`{ a }: M`): the import's
    /// symbol and each name, a member of the module where `M` is an alias of one.
    #[serde(skip)]
    pub typed_members: Vec<(u32, String)>,
    /// `import M = r.N` (and `import M = r`), where `r` may be a module's namespace: the alias, the
    /// root's symbol and the members after it (finding 5791).
    #[serde(skip)]
    pub entity_aliases: Vec<(u32, u32, Vec<String>)>,
    /// A name a destructuring of a module's namespace binds (`const { c: d } = r`): the name, the
    /// namespace's symbol and the members its key reads. The checker's references of the name are
    /// those of the member it reads (finding 5791).
    #[serde(skip)]
    pub destructured: Vec<(u32, u32, Vec<String>)>,
    /// Such a name read other than as the object of a member read: the import's symbol and the
    /// line, a module handed on where `M` is an alias of one (finding 5778).
    #[serde(skip)]
    pub escaped_aliases: Vec<(u32, u32)>,
    /// The imported names read other than as a name's annotation (an alias of a module so read
    /// hands it on).
    #[serde(skip)]
    pub unmodeled_type_imports: Vec<u32>,
    /// The paths of the file's `/// <reference path>` directives, as written.
    pub references: Vec<String>,
    /// The packages of the file's `/// <reference types>` directives, as written, each with its
    /// `resolution-mode` (finding 3850).
    #[serde(skip)]
    pub type_references: Vec<(String, Option<String>)>,
    /// In a JavaScript file, each module an `@import … from 's'` tag of a JSDoc comment names,
    /// with the offset of its name: the compiler adds it to the program, as it does a JSDoc
    /// comment's `import('s')` type, which is an edge (finding 5777).
    #[serde(skip)]
    pub jsdoc_imports: Vec<(String, u32)>,
    /// Every call expression, in source order: what `calls()` selects.
    #[serde(skip)]
    pub call_list: Vec<crate::calls::CallFact>,
    /// The file's text, kept for what a call rule reads of an argument.
    #[serde(skip)]
    pub source: String,
    /// Where each comment is (a shebang first, as one) and where a shebang ends, for the comments
    /// a body search's root holds itself; read only for a comment matcher.
    #[serde(skip)]
    pub comments: (Vec<(u32, u32)>, u32),
    /// What the rule kinds beyond the first 22 read.
    pub rest: crate::rest::RestFacts,
}

/// A class declaration that is not inside another class: what `classes()` selects.
#[derive(Serialize, Clone, Default)]
pub struct ClassFact {
    pub name: Option<String>,
    pub line: u32,
    pub end_line: u32,
    /// Methods, as `getMethods()` counts them: constructors and accessors are not methods.
    pub methods: u32,
    pub members: Vec<MemberFact>,
    pub method_list: Vec<MethodFact>,
    pub fields: Vec<FieldFact>,
    pub magic: Vec<MagicFact>,
    pub extra: crate::rest::ClassExtra,
    /// Its span in bytes as the compiler's node has it (`getStart()`, `getEnd()`): from its first
    /// decorator or modifier, an `export` included, to its closing brace. A frozen population
    /// names the class by it where the walk is not built (finding 4910).
    #[serde(skip)]
    pub span: (u32, u32),
}

#[derive(Serialize, Clone, Default)]
pub struct MethodFact {
    pub name: String,
    pub line: u32,
    pub public: bool,
    pub documented: bool,
    pub has_body: bool,
}

/// A property that is public and can be reassigned.
#[derive(Serialize, Clone, Default)]
pub struct FieldFact {
    pub name: String,
    pub line: u32,
}

/// A number in a member's code that is not the direct value of a field or a parameter.
#[derive(Serialize, Clone, Default)]
pub struct MagicFact {
    pub label: String,
    pub scope: Option<String>,
    pub line: u32,
    pub value: f64,
    /// Where `searchClassBody` meets it: the pass (bodies, parameter defaults, property values,
    /// static blocks, parameter patterns), the member's kind and place, then its own place.
    #[serde(skip)]
    pub order: (u8, u8, u32, u32),
}

/// A callable member: a method, a constructor, an accessor, or a property holding a function.
#[derive(Serialize, Clone, Default)]
pub struct MemberFact {
    pub name: String,
    pub line: u32,
    pub end_line: u32,
    pub parameters: u32,
    pub complexity: u32,
    /// The span of the member's body (`getBody()`): its complexity is counted below it. None for a signature.
    #[serde(skip)]
    pub body: Option<(u32, u32)>,
    /// Where the member comes when a class's members are listed: methods, constructors,
    /// getters, setters, then properties that hold a function.
    pub rank: u8,
}

/// One name a file exports, and where it comes from.
#[derive(Serialize, Clone)]
pub struct Export {
    /// The exported name, or `*` for `export * from`.
    pub name: String,
    /// The local symbol, for a declaration or `export { a as b }`.
    pub local: Option<u32>,
    /// The specifier, for a re-export.
    pub from: Option<String>,
    /// The name in the other module, or `*` for a whole-module re-export.
    pub imported: Option<String>,
    /// The line a finding about this export is anchored at.
    pub line: u32,
    /// The export of a declaration by its own `export` keyword, not of a name: it exports that
    /// declaration alone, not another of the same name it merges with (an interface beside an
    /// exported const is not exported, as ts-morph's `isExported()` reads it).
    #[serde(skip)]
    pub declaration: bool,
    /// The mode a type-only re-export's `resolution-mode` attribute names (finding 5749).
    #[serde(skip)]
    pub written_mode: Option<crate::project::Mode>,
}

/// What the references of a file's first token are (finding 5792): eess-ts asks
/// `findReferencesAsNodes` of an export whose declaration is a whole module (`export { ns }` of
/// `import * as ns`, `export * as N`) at the module's first token, which TypeScript adjusts to a
/// declaration's name (`getAdjustedReferenceLocation`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FirstToken {
    /// A token with no symbol: the `export` or `declare` of a variable statement, one of several
    /// declarations, an import or export of several names, an expression `export default`, a
    /// keyword or punctuation. No references.
    #[default]
    NoSymbol,
    /// One whose references include itself or what it names, in the module: a single import or
    /// export, a module specifier, an expression led by a name, a directive, an empty file.
    Referenced,
    /// The name of the declaration it leads: the references of that local symbol.
    Declared(u32),
    /// An `export default` function or class with no name: the references of the default export.
    Default,
    /// `exports['a'] = …` in a CommonJS module: `exports` is the module's own symbol, whose
    /// references are each file that names the module (finding 5826).
    ModuleNamed,
    /// A name the module does not declare as a value (finding 5858): the global it names, referred
    /// to where a file of the program or its library declares it, with no symbol where nothing
    /// does.
    Global { name: String },
    /// A member read (`typeof Math.PI`, `typeof n.toFixed`) whose object's type turns on what the
    /// program declares globally (finding 5880): `of` is the object's type, `path` the members
    /// read of it in turn (a step `()` calls, `new()` constructs: finding 5910); the last one's
    /// declaration is referred to, with no symbol where its object does not declare it.
    Member { of: Typed, path: Vec<String> },
    /// A member of a namespace import (`typeof ns.a`, finding 5858): the export of the module it
    /// names, with no symbol where the module has none.
    ImportMember { symbol: u32, member: String },
    /// A form not measured: the analysis declines the rule where it is asked.
    Unknown(&'static str),
}

/// A member read's object, where its members turn on what the program declares globally (finding
/// 5880).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    /// A global value: its declared type.
    Value(String),
    /// A type, as a type code: a keyword (`any`, `number`, …), `{}`, `()` (a function), an
    /// interface's name, or `?` (not read); the rest in `unused/global_types.rs`.
    Type(String),
    /// An object whose own members were read, the member not among them: what the checker looks
    /// it up in next, `Function`'s members where the object can be called, then `Object`'s.
    Fallback { callable: bool },
}

/// An interface a file declares in the global scope (finding 5880): what it extends, whether it has
/// a call or construct signature, and its members by name with their type codes ([`Typed::Type`]).
#[derive(Clone, Debug, Default)]
pub struct GlobalInterface {
    pub name: String,
    pub heritage: Vec<String>,
    pub callable: bool,
    /// Its call and construct signatures' returns, `->code` and `new->code` (finding 5910).
    pub returns: Vec<String>,
    pub members: Vec<(String, String)>,
}

/// What a file declares in the global scope as a value, and the library files it names (finding
/// 5858): a script's top-level declarations, a module's `declare global` blocks, a JavaScript
/// file's top-level member assignment to a name it does not declare (`jsGlobalAugmentations`).
#[derive(Clone, Debug, Default)]
pub struct Globals {
    pub values: Vec<String>,
    /// Each value's type code ([`Typed::Type`]), where it has one (finding 5880).
    pub types: Vec<(String, String)>,
    /// The values it declares block-scoped (`let`, `const`, a class, an enum): no member of
    /// `globalThis` (finding 5910).
    pub block_scoped: Vec<String>,
    /// The interfaces it declares globally (finding 5880).
    pub interfaces: Vec<GlobalInterface>,
    /// The other types it declares globally: an alias, a class, an enum (finding 5880).
    pub other_types: Vec<String>,
    /// The `lib` names of its `/// <reference lib>` directives.
    pub libraries: Vec<String>,
    /// `/// <reference no-default-lib="true" />`.
    pub no_default_lib: bool,
}

/// A name a CommonJS module exports (finding 5826): TypeScript's binder reads an assignment to a
/// member of `exports` or `module.exports`, anywhere in a JavaScript file with no import or export
/// syntax, as a declaration of that export.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommonJsExport {
    pub name: String,
    /// The line of its first declaration, which stock anchors a finding at.
    pub line: u32,
    /// How its first declaration is written: what eess-ts asks the references of.
    pub form: CommonJsForm,
}

/// How a CommonJS export's first declaration is written, which decides what the references eess-ts
/// asks of it (`findReferencesAsNodes` at the declaration's first token) are, as stock eess
/// 8595143 answers them (`.harness-data/l9/fx5826*.mjs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommonJsForm {
    /// `exports.a = v`: the export's own references, its declaration's file among them; an
    /// import of it, a member read of the module's namespace, and a member read of a `require()`
    /// of it in a JavaScript file.
    Property,
    /// `exports.a = v` where `v` is a name, a member chain of names or a class expression (the
    /// binder's alias): as [`CommonJsForm::Property`], but a `require()`'s member read is not one.
    Alias,
    /// `exports['a'] = v`: the references of `exports`, the module's own symbol: each other file
    /// that names the module.
    Element,
    /// `module.exports.a = v`, `module.exports['a'] = v`, and `module.exports = { a, b }` with every
    /// property shorthand: the references of `module`, or of the local `a`, in its own file alone.
    OwnFile,
    /// `Object.defineProperty(exports, 'a', …)`: the references of `Object`, which the default
    /// library declares (none under `noLib`).
    DefineProperty,
    /// `f.a = v` where the module is `module.exports = f` (an expando the binder binds on `f`):
    /// the references of `f`, which a whole-value binding of the module in another file reaches
    /// (finding 5857).
    Expando,
    /// A static member of the class the module is (`module.exports = K`, `module.exports = class
    /// {…}`): its own references, a member read through the module, never an import of its name;
    /// `read`: the module reads it itself (finding 5857).
    Static { read: bool },
}

/// How a [`TypeUse`] names its module.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Through {
    /// An import type: `import('s').Member`.
    Type,
    /// An `import()` call's value: `(await import('s')).member`.
    Call,
    /// A pattern bound to a module's namespace: `const { member } = await import('s')`.
    Bound,
    /// What a `require('s')` in a JavaScript file gives: `require('s').member`, `const { member }
    /// = require('s')` (finding 5826).
    Require,
}

/// A member read through a module named in place: `import('s').Member` in a type,
/// `(await import('s')).member`, or a pattern bound to a module's namespace.
#[derive(Serialize, Clone)]
pub struct TypeUse {
    pub specifier: String,
    pub member: String,
    /// How the module is named.
    #[serde(skip)]
    pub through: Through,
    /// The mode the import type's `resolution-mode` attribute names (finding 5749).
    #[serde(skip)]
    pub written_mode: Option<crate::project::Mode>,
}

#[derive(Serialize, Clone)]
pub struct ImportBinding {
    pub symbol: u32,
    pub specifier: String,
    /// `Some(name)` for a named import, `None` for a default import.
    pub imported: Option<String>,
    pub namespace: bool,
    /// The mode a type-only import's `resolution-mode` attribute names (finding 5749).
    #[serde(skip)]
    pub written_mode: Option<crate::project::Mode>,
    /// An `import x = require()`: the module's namespace, resolved as a `require` is (finding
    /// 5766).
    #[serde(skip)]
    pub require: bool,
}

#[derive(serde::Deserialize, Clone)]
pub struct Test {
    pub part: String,
    pub matches: Option<String>,
    pub flags: Option<String>,
    #[serde(rename = "in")]
    pub one_of: Option<Vec<String>>,
    #[serde(rename = "notIn")]
    pub none_of: Option<Vec<String>>,
    pub and: Option<Box<Test>>,
}

#[derive(serde::Deserialize, Clone)]
pub struct Clause {
    pub kind: String,
    pub operators: Option<Vec<String>>,
    pub any: Option<Vec<Test>>,
}

/// Matchers supplied as data by description (`--matchers`), numbered in the order of their sorted
/// descriptions: each description's number, and each matcher's clauses by number.
pub fn numbered(
    supplied: std::collections::HashMap<String, Vec<Clause>>,
) -> (std::collections::HashMap<String, usize>, Vec<Vec<Clause>>) {
    let mut named: Vec<(String, Vec<Clause>)> = supplied.into_iter().collect();
    named.sort_by(|a, b| a.0.cmp(&b.0));
    let numbers = named
        .iter()
        .enumerate()
        .map(|(i, (name, _))| (name.clone(), i))
        .collect();
    let clauses = named.into_iter().map(|(_, clauses)| clauses).collect();
    (numbers, clauses)
}

struct CompiledTest {
    part: String,
    regex: Option<crate::jsre::JsRegex>,
    one_of: Option<Vec<String>>,
    none_of: Option<Vec<String>>,
    and: Option<Box<CompiledTest>>,
}

struct CompiledClause {
    kind: String,
    operators: Option<Vec<String>>,
    any: Option<Vec<CompiledTest>>,
}

/// The matchers written as data, then eess-ts's own matcher functions: one index space.
/// Then the body matchers of `functions()` rules, numbered on their own.
pub struct Matchers(
    Vec<Vec<CompiledClause>>,
    pub Vec<crate::rest::Builtin>,
    pub Vec<crate::functions::FnMatcher>,
);

/// A matcher regex this reader does not compile is an error naming it.
fn compile_test(test: &Test) -> Result<CompiledTest, String> {
    Ok(CompiledTest {
        part: test.part.clone(),
        regex: test
            .matches
            .as_ref()
            .map(|pattern| {
                crate::jsre::JsRegex::new(pattern, test.flags.as_deref().unwrap_or(""))
                    .map_err(|e| format!("a matcher's {e}"))
            })
            .transpose()?,
        one_of: test.one_of.clone(),
        none_of: test.none_of.clone(),
        and: test
            .and
            .as_ref()
            .map(|t| compile_test(t).map(Box::new))
            .transpose()?,
    })
}

impl Matchers {
    /// No matchers at all.
    pub fn none() -> Matchers {
        Matchers::builtins(Vec::new())
    }
    /// Whether these are no matchers at all: a project read with them is read as with [`Matchers::none`].
    pub fn reads_nothing(&self) -> bool {
        self.0.is_empty() && self.1.is_empty() && self.2.is_empty()
    }
    /// eess-ts's own matcher functions only, none written as data.
    pub fn builtins(builtins: Vec<crate::rest::Builtin>) -> Matchers {
        Matchers(Vec::new(), builtins, Vec::new())
    }
    /// The matchers written as data, and eess-ts's own; a matcher regex that does not compile is
    /// an error naming it.
    pub fn with(
        matchers: &[Vec<Clause>],
        builtins: Vec<crate::rest::Builtin>,
    ) -> Result<Matchers, String> {
        Ok(Matchers(
            matchers
                .iter()
                .map(|clauses| {
                    clauses
                        .iter()
                        .map(|c| {
                            Ok(CompiledClause {
                                kind: c.kind.clone(),
                                operators: c.operators.clone(),
                                any: c
                                    .any
                                    .as_ref()
                                    .map(|tests| tests.iter().map(compile_test).collect())
                                    .transpose()?,
                            })
                        })
                        .collect()
                })
                .collect::<Result<_, String>>()?,
            builtins,
            Vec::new(),
        ))
    }
    /// Whether a matcher keeps only its innermost matches: one with no node kind of its own.
    fn broad(&self, index: usize) -> bool {
        index < self.0.len()
    }
}

/// The named parts of one node a test can read.
#[derive(Default)]
struct Parts<'t> {
    this: &'t str,
    left: &'t str,
    right: &'t str,
    callee: &'t str,
    discriminant: &'t str,
    name: &'t str,
    operator: &'t str,
}

fn strip_quotes(text: &str) -> &str {
    let quote = |c: char| c == '\'' || c == '"' || c == '`';
    let text = text.strip_prefix(quote).unwrap_or(text);
    text.strip_suffix(quote).unwrap_or(text)
}

fn test_holds(test: &CompiledTest, parts: &Parts) -> bool {
    let value: &str = match test.part.as_str() {
        "self" => parts.this,
        "inner" => {
            let mut chars = parts.this.chars();
            chars.next();
            chars.next_back();
            chars.as_str()
        }
        "left" => parts.left,
        "right" => parts.right,
        "callee" => parts.callee,
        "discriminant" => parts.discriminant,
        "name" => strip_quotes(parts.name),
        _ => "",
    };
    if let Some(regex) = &test.regex
        && !regex.is_match(value)
    {
        return false;
    }
    if let Some(list) = &test.one_of
        && !list.iter().any(|x| x == value)
    {
        return false;
    }
    if let Some(list) = &test.none_of
        && list.iter().any(|x| x == value)
    {
        return false;
    }
    test.and.as_ref().is_none_or(|next| test_holds(next, parts))
}

const GLOBAL_OBJECTS: [&str; 4] = ["globalThis", "window", "self", "global"];

fn strip_globals(chain: &str) -> &str {
    let mut rest = chain;
    while let Some(dot) = rest.find('.') {
        if dot > 0 && GLOBAL_OBJECTS.contains(&&rest[..dot]) {
            rest = &rest[dot + 1..];
        } else {
            break;
        }
    }
    rest
}

fn static_chain(member: &StaticMemberExpression) -> Option<String> {
    let base = chain_of(&member.object)?;
    Some(format!("{base}.{}", member.property.name.as_str()))
}

fn computed_chain(member: &ComputedMemberExpression) -> Option<String> {
    let base = chain_of(&member.object)?;
    match &member.expression {
        Expression::StringLiteral(key) => Some(format!("{base}.{}", key.value.as_str()?)),
        // A template with nothing substituted is the same key.
        Expression::TemplateLiteral(key) if key.expressions.is_empty() => Some(format!(
            "{base}.{}",
            key.quasis.first()?.value.cooked.as_ref()?.as_str()?
        )),
        _ => None,
    }
}

/// The dotted name an expression reads, or `None` when it is not a plain name chain.
fn chain_of(expression: &Expression) -> Option<String> {
    match expression {
        Expression::Identifier(id) => Some(id.name.as_str().to_string()),
        Expression::TSAsExpression(e) => chain_of(&e.expression),
        Expression::TSSatisfiesExpression(e) => chain_of(&e.expression),
        Expression::TSNonNullExpression(e) => chain_of(&e.expression),
        Expression::TSTypeAssertion(e) => chain_of(&e.expression),
        Expression::ParenthesizedExpression(p) => match &p.expression {
            Expression::SequenceExpression(s) => s.expressions.last().and_then(chain_of),
            inner => chain_of(inner),
        },
        Expression::ChainExpression(c) => match &c.expression {
            ChainElement::StaticMemberExpression(m) => static_chain(m),
            ChainElement::ComputedMemberExpression(m) => computed_chain(m),
            ChainElement::TSNonNullExpression(n) => chain_of(&n.expression),
            _ => None,
        },
        Expression::StaticMemberExpression(m) => static_chain(m),
        Expression::ComputedMemberExpression(m) => computed_chain(m),
        _ => None,
    }
}

/// The identifier at the root of a name chain, read the way `chain_of` reads the chain.
fn root_reference<'e, 'a>(expression: &'e Expression<'a>) -> Option<&'e IdentifierReference<'a>> {
    match expression {
        Expression::Identifier(id) => Some(id),
        Expression::TSAsExpression(e) => root_reference(&e.expression),
        Expression::TSSatisfiesExpression(e) => root_reference(&e.expression),
        Expression::TSNonNullExpression(e) => root_reference(&e.expression),
        Expression::TSTypeAssertion(e) => root_reference(&e.expression),
        Expression::ParenthesizedExpression(p) => match &p.expression {
            Expression::SequenceExpression(s) => s.expressions.last().and_then(root_reference),
            inner => root_reference(inner),
        },
        Expression::ChainExpression(c) => match &c.expression {
            ChainElement::StaticMemberExpression(m) => root_reference(&m.object),
            ChainElement::ComputedMemberExpression(m) => root_reference(&m.object),
            ChainElement::TSNonNullExpression(n) => root_reference(&n.expression),
            _ => None,
        },
        Expression::StaticMemberExpression(m) => root_reference(&m.object),
        Expression::ComputedMemberExpression(m) => root_reference(&m.object),
        _ => None,
    }
}

/// What a local name stands for, where that can be read off its declaration.
enum Binding {
    /// `const c = console`, `const { env } = process`, `import { env } from 'node:process'`:
    /// the name is another chain, whose own root may be bound in turn.
    Alias(String, Option<oxc_syntax::reference::ReferenceId>),
    /// A declaration this reader cannot follow, such as `const p = require('node:process')`.
    /// eess-ts reports such a name as written, so a binding it cannot follow never turns a
    /// rule off.
    Unknown,
}

type Bindings = std::collections::HashMap<oxc_syntax::symbol::SymbolId, Binding>;

/// A first pass over the file for the declarations that give a local name a meaning.
struct BindingCollector {
    bindings: Bindings,
}

impl<'a> Visit<'a> for BindingCollector {
    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        if let Some(init) = &it.init {
            let chain = chain_of(init);
            let root = root_reference(init).map(IdentifierReference::reference_id);
            // A literal, an object, a function or a `new` cannot be a global; anything else
            // that is not a plain name chain is not followed.
            let opaque = !matches!(
                init,
                Expression::StringLiteral(_)
                    | Expression::NumericLiteral(_)
                    | Expression::BooleanLiteral(_)
                    | Expression::NullLiteral(_)
                    | Expression::TemplateLiteral(_)
                    | Expression::ObjectExpression(_)
                    | Expression::ArrayExpression(_)
                    | Expression::ArrowFunctionExpression(_)
                    | Expression::FunctionExpression(_)
                    | Expression::ClassExpression(_)
                    | Expression::NewExpression(_)
            );
            match &it.id {
                BindingPattern::BindingIdentifier(id) => {
                    if let Some(chain) = chain {
                        self.bindings
                            .insert(id.symbol_id(), Binding::Alias(chain, root));
                    } else if opaque {
                        self.bindings.insert(id.symbol_id(), Binding::Unknown);
                    }
                }
                BindingPattern::ObjectPattern(object) => {
                    for property in &object.properties {
                        let BindingPattern::BindingIdentifier(id) = &property.value else {
                            continue;
                        };
                        let PropertyKey::StaticIdentifier(key) = &property.key else {
                            continue;
                        };
                        if let Some(chain) = &chain {
                            let member = format!("{chain}.{}", key.name.as_str());
                            self.bindings
                                .insert(id.symbol_id(), Binding::Alias(member, root));
                        } else if opaque {
                            self.bindings.insert(id.symbol_id(), Binding::Unknown);
                        }
                    }
                }
                _ => {}
            }
        }
        if it.init.is_none() {
            // A variable with no initializer says nothing of what it holds: eess-ts cannot follow
            // it, and reports the name as written.
            if let BindingPattern::BindingIdentifier(id) = &it.id {
                self.bindings.insert(id.symbol_id(), Binding::Unknown);
            }
        }
        walk::walk_variable_declarator(self, it);
    }
    fn visit_ts_import_equals_declaration(&mut self, it: &TSImportEqualsDeclaration<'a>) {
        // `import process = require('node:process')`: not followed either.
        self.bindings.insert(it.id.symbol_id(), Binding::Unknown);
    }
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        let from_process = matches!(
            it.source.value.as_str(),
            Some("process") | Some("node:process")
        );
        for specifier in it.specifiers.iter().flatten() {
            let (symbol, alias) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(s) => (
                    s.local.symbol_id(),
                    format!("process.{}", export_name(&s.imported)),
                ),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(s) => {
                    (s.local.symbol_id(), "process".to_string())
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                    (s.local.symbol_id(), "process".to_string())
                }
            };
            let binding = if from_process {
                Binding::Alias(alias, None)
            } else {
                Binding::Unknown
            };
            self.bindings.insert(symbol, binding);
        }
    }
}

fn export_name(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::IdentifierName(n) => n.name.as_str().to_string(),
        ModuleExportName::IdentifierReference(n) => n.name.as_str().to_string(),
        ModuleExportName::StringLiteral(s) => s.value.as_str().unwrap_or_default().to_string(),
    }
}

/// One enclosing declaration. `top` ends the walk outward, as a top-level declaration does.
struct Frame {
    name: Option<String>,
    top: bool,
}

struct CatchFrame {
    names: Vec<String>,
    referenced: bool,
}

struct Reader<'s> {
    facts: Facts,
    declared: BTreeSet<String>,
    line_starts: &'s [u32],
    source: &'s str,
    matchers: &'s Matchers,
    frames: Vec<Frame>,
    catches: Vec<CatchFrame>,
    scoping: &'s oxc_semantic::Scoping,
    namespaces: &'s leads::Namespaces<'s>,
    bindings: &'s Bindings,
    /// How deep inside class bodies the walk is, and the class being filled at depth one.
    class_depth: u32,
    open_class: Option<usize>,
    property_member: bool,
    /// What the member about to be recorded is: 1 a constructor, 2 a getter, 3 a setter, 0 a method.
    member_kind: u8,
    /// The body of the member about to be recorded.
    member_body: Option<(u32, u32)>,
    /// The open class is declared, not defined: every method signature is a method.
    ambient_class: bool,
    /// The class an `export` or `export default` declares, and where that statement starts:
    /// the compiler's class node starts there.
    exported_class: Option<(u32, u32)>,
    /// Offsets a `/** … */` comment is attached to.
    documented_at: std::collections::HashSet<u32>,
    /// The spans of the open class's member code, and the numbers in it that are named values.
    code_regions: Vec<oxc_span::Span>,
    named_numbers: Vec<oxc_span::Span>,
    /// For each code region, the pass that reads it and the member it belongs to.
    region_order: Vec<(u8, u8, u32)>,
    /// What the next `in_member` regions are: set by the caller, one per region.
    next_region_order: Vec<(u8, u8, u32)>,
    member_label: Option<String>,
    /// Lines covered by a token that spans lines: a template literal's text.
    long_tokens: Vec<oxc_span::Span>,
    /// One counter per callable member being walked: the decisions under it.
    decisions: Vec<u32>,
    /// Whether the file is a module (has a top-level import or export).
    is_module: bool,
    /// Depth inside `declare module 'name' { … }` bodies.
    ambient: u32,
    /// A JavaScript file: the compiler lists its `require('x')` calls among its imports.
    is_javascript: bool,
    /// Whether a comment matcher asks where each declaration begins and ends.
    comment_matchers: bool,
    /// Whether a matcher with no node kind of its own looks at every node.
    broad_builtins: bool,
    /// Whether the walk collects every fact, or only offers nodes to the matchers and keeps the
    /// frames that name them (finding 4471: a read for the matchers alone).
    whole: bool,
    /// Whether the walk collects the module edges: a whole read's, or a read of them alone
    /// ([`edges_only`], finding 5794).
    edges: bool,
}

impl<'s> Reader<'s> {
    fn line(&self, offset: u32) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }
    /// The dotted name of the declaration a node sits in, walking outward to the first
    /// top-level declaration: eess-ts's `enclosingScopeName`.
    fn scope(&self) -> Option<String> {
        let mut parts: Vec<&str> = Vec::new();
        for frame in self.frames.iter().rev() {
            if let Some(name) = &frame.name {
                parts.insert(0, name);
            }
            if frame.top {
                break;
            }
        }
        (!parts.is_empty()).then(|| parts.join("."))
    }
    fn site(&self, offset: u32) -> Site {
        Site {
            line: self.line(offset),
            scope: self.scope(),
            pos: offset,
            end: offset,
            ..Site::default()
        }
    }
    /// The global name a chain denotes, following the bindings of its root, or `None` when
    /// the root provably is something local. eess-ts's `globalChainOf`, from scopes alone.
    fn global_name(
        &self,
        chain: String,
        root: Option<oxc_syntax::reference::ReferenceId>,
    ) -> Option<String> {
        let mut chain = chain;
        let mut root = root;
        for _ in 0..8 {
            let Some(reference) = root else {
                return Some(chain);
            };
            let Some(symbol) = self.scoping.get_reference(reference).symbol_id() else {
                return Some(chain);
            };
            match self.bindings.get(&symbol) {
                Some(Binding::Alias(alias, next)) => {
                    let rest = chain.find('.').map_or("", |dot| &chain[dot..]);
                    chain = format!("{alias}{rest}");
                    root = *next;
                }
                Some(Binding::Unknown) => return Some(chain),
                None => {
                    // An ambient declaration is the global itself; anything else is local.
                    return self
                        .scoping
                        .symbol_flags(symbol)
                        .is_ambient()
                        .then_some(chain);
                }
            }
        }
        Some(chain)
    }
    fn name(
        &mut self,
        into_calls: bool,
        chain: String,
        root: Option<&IdentifierReference>,
        span: oxc_span::Span,
        kind: u8,
    ) {
        let offset = span.start;
        let Some(global) = self.global_name(chain, root.map(IdentifierReference::reference_id))
        else {
            return;
        };
        let site = Site {
            name: strip_globals(&global).to_string(),
            end: span.end,
            kind,
            ..self.site(offset)
        };
        if into_calls {
            self.facts.calls.push(site);
        } else {
            self.facts.reads.push(site);
        }
    }
    fn text(&self, span: oxc_span::Span) -> &'s str {
        &self.source[span.start as usize..span.end as usize]
    }
    /// Offer one node, as one of the kinds a clause can name, to every data matcher.
    fn offer(&mut self, kinds: &[&str], span: oxc_span::Span, start: u32, parts: &Parts) {
        for (index, clauses) in self.matchers.0.iter().enumerate() {
            let hit = clauses.iter().any(|clause| {
                kinds.contains(&clause.kind.as_str())
                    && clause
                        .operators
                        .as_ref()
                        .is_none_or(|ops| ops.iter().any(|o| o == parts.operator))
                    && clause
                        .any
                        .as_ref()
                        .is_none_or(|tests| tests.iter().any(|t| test_holds(t, parts)))
            });
            if hit {
                let scope = self.scope();
                let line = self.line(start);
                self.facts.matches.push(Match {
                    matcher: index,
                    rank: 0,
                    line,
                    scope,
                    start,
                    end: span.end,
                    trivia: false,
                    node: MatchedNode::Own,
                    after_list: None,
                });
            }
        }
    }
    /// Offer one node to eess-ts's own matcher functions.
    fn seen(&mut self, seen: &crate::rest::Seen, span: oxc_span::Span) {
        let base = self.matchers.0.len();
        for (index, builtin) in self.matchers.1.iter().enumerate() {
            if let Some(rank) = builtin.takes(seen) {
                let scope = self.scope();
                let line = self.line(span.start);
                self.facts.matches.push(Match {
                    matcher: base + index,
                    rank,
                    line,
                    scope,
                    start: span.start,
                    end: span.end,
                    trivia: false,
                    node: MatchedNode::Own,
                    after_list: None,
                });
            }
        }
    }
    /// A dotted name in an `implements` or interface `extends` clause is a property access.
    fn qualified(&mut self, name: &TSTypeName) {
        if let TSTypeName::QualifiedName(q) = name {
            let text = self.text(q.span);
            self.seen(&crate::rest::Seen::Access(text), q.span);
            self.qualified(&q.left);
        }
    }
    fn offer_identifier(&mut self, name: &str, span: oxc_span::Span) {
        for frame in &mut self.catches {
            if frame.names.iter().any(|n| n == name) {
                frame.referenced = true;
            }
        }
        if !self.matchers.0.is_empty() {
            let parts = Parts {
                this: self.text(span),
                ..Parts::default()
            };
            self.offer(&["identifier"], span, span.start, &parts);
        }
    }
    /// Whether the walk is at a direct member of a class `classes()` selects.
    fn at_own_member(&self) -> bool {
        self.class_depth == 1 && self.open_class.is_some()
    }
    /// A member's code and the label findings in it carry, for the walk under it.
    fn in_member<F: FnOnce(&mut Self)>(
        &mut self,
        label: String,
        regions: Vec<oxc_span::Span>,
        named: Vec<oxc_span::Span>,
        walk: F,
    ) {
        if !self.at_own_member() {
            walk(self);
            return;
        }
        let (kept_regions, kept_named) = (self.code_regions.len(), self.named_numbers.len());
        let mut orders = std::mem::take(&mut self.next_region_order);
        orders.resize(regions.len(), (0, 0, 0));
        self.region_order.extend(orders);
        self.code_regions.extend(regions);
        self.named_numbers.extend(named);
        let outer = self.member_label.replace(label);
        walk(self);
        self.member_label = outer;
        self.code_regions.truncate(kept_regions);
        self.region_order.truncate(kept_regions);
        self.named_numbers.truncate(kept_named);
    }
    /// One more decision point, for every callable member the walk is inside.
    fn decide(&mut self) {
        for counter in &mut self.decisions {
            *counter += 1;
        }
    }
    /// Record a callable member of the open class, counting the decisions under it.
    fn member<F: FnOnce(&mut Self)>(
        &mut self,
        name: String,
        start: u32,
        end: u32,
        parameters: u32,
        walk: F,
    ) {
        if self.class_depth != 1 || self.open_class.is_none() {
            walk(self);
            return;
        }
        let line = self.line(start);
        let end_line = self.line(end.saturating_sub(1).max(start));
        let property = std::mem::take(&mut self.property_member);
        let kind = std::mem::take(&mut self.member_kind);
        let body = self.member_body.take();
        self.decisions.push(0);
        walk(self);
        let complexity = 1 + self.decisions.pop().unwrap_or(0);
        if let Some(class) = self.open_class {
            // `getMethods()`, `getConstructors()`, `getGetAccessors()`, `getSetAccessors()`, then properties.
            let rank = if property { 4 } else { kind };
            self.facts.classes[class].members.push(MemberFact {
                name,
                line,
                end_line,
                parameters,
                complexity,
                body,
                rank,
            });
        }
    }
    fn framed<F: FnOnce(&mut Self)>(
        &mut self,
        span: oxc_span::Span,
        name: Option<String>,
        top: bool,
        walk: F,
    ) {
        self.facts.rest.frames.push(crate::rest::FrameSpan {
            start: span.start,
            end: span.end,
            name: name.clone(),
            top,
        });
        self.frames.push(Frame { name, top });
        walk(self);
        self.frames.pop();
    }
    fn key_text(&self, key: &PropertyKey) -> String {
        crate::computed_key::name_as_written(self.source, key)
    }
    /// Whether the compiler lists a static import or re-export at this position among the
    /// file's imports. Inside `declare module 'name' { … }` it does not when the file is a module
    /// (the block is an augmentation), nor for a relative specifier in a script file.
    fn listed(&self, specifier: &str) -> bool {
        if self.ambient == 0 {
            return true;
        }
        let relative = specifier == "."
            || specifier == ".."
            || specifier.starts_with("./")
            || specifier.starts_with("../");
        !self.is_module && !relative
    }
    fn edge(
        &mut self,
        kind: &'static str,
        specifier: &str,
        literal: u32,
        offset: u32,
        bound: Option<Vec<String>>,
        extra: EdgeExtra,
    ) {
        let is_static = kind == "import" || kind == "reexport" || kind == "require";
        if is_static && !self.listed(specifier) {
            return;
        }
        let line = self.line(offset);
        self.facts.edges.push(Edge {
            kind,
            specifier: specifier.to_string(),
            pos: literal,
            line,
            bound,
            names: extra.names,
            type_only: extra.type_only,
            decl_type_only: extra.decl_type_only,
            written_mode: extra.written_mode,
        });
    }
}

impl<'a> Visit<'a> for Reader<'_> {
    fn visit_ts_as_expression(&mut self, it: &TSAsExpression<'a>) {
        let is_const = match &it.type_annotation {
            TSType::TSTypeReference(reference) => match &reference.type_name {
                TSTypeName::IdentifierReference(id) => id.name.as_str() == "const",
                _ => false,
            },
            _ => false,
        };
        if self.whole && !is_const {
            let site = self.site(it.span.start);
            self.facts.as_assertions.push(site);
        }
        if !self.matchers.1.is_empty() {
            self.seen(&crate::rest::Seen::As { is_const }, it.span);
        }
        walk::walk_ts_as_expression(self, it);
    }
    fn visit_ts_type_assertion(&mut self, it: &TSTypeAssertion<'a>) {
        if self.whole {
            let site = self.site(it.span.start);
            self.facts.as_assertions.push(site);
        }
        if !self.matchers.1.is_empty() {
            self.seen(&crate::rest::Seen::AngleAssertion, it.span);
        }
        walk::walk_ts_type_assertion(self, it);
    }
    fn visit_ts_non_null_expression(&mut self, it: &TSNonNullExpression<'a>) {
        if self.whole {
            let site = self.site(it.span.start);
            self.facts.non_null.push(site);
        }
        if !self.matchers.1.is_empty() {
            self.seen(&crate::rest::Seen::NonNull, it.span);
        }
        walk::walk_ts_non_null_expression(self, it);
    }
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if self.whole {
            let line = self.line(it.span.start);
            self.facts
                .call_list
                .push(crate::calls::of_call(it, self.source, line));
            if let Some(chain) = chain_of(&it.callee) {
                self.name(true, chain, root_reference(&it.callee), it.span, 0);
            }
        }
        if !self.matchers.0.is_empty() {
            let parts = Parts {
                this: self.text(it.span),
                callee: self.text(oxc_span::GetSpan::span(&it.callee)),
                ..Parts::default()
            };
            self.offer(&["call"], it.span, it.span.start, &parts);
        }
        if !self.matchers.1.is_empty() {
            let callee = self.text(oxc_span::GetSpan::span(&it.callee));
            self.seen(&crate::rest::Seen::Call(callee), it.span);
        }
        if self.edges
            && self.is_javascript
            && it.arguments.len() == 1
            && let Expression::Identifier(callee) = &it.callee
            && callee.name.as_str() == "require"
        {
            let argument = match &it.arguments[0] {
                Argument::StringLiteral(s) => {
                    s.value.as_str().map(|v| (v.to_string(), s.span.start))
                }
                Argument::TemplateLiteral(t) if t.expressions.is_empty() => t
                    .quasis
                    .first()
                    .and_then(|q| q.value.cooked.as_ref())
                    .and_then(|c| c.as_str())
                    .map(|v| (v.to_string(), t.span.start)),
                _ => None,
            };
            if let Some((specifier, literal)) = argument {
                let start = it.span.start;
                self.edge(
                    "require",
                    &specifier,
                    literal,
                    start,
                    None,
                    EdgeExtra::default(),
                );
            }
        }
        walk::walk_call_expression(self, it);
    }
    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        if self.whole
            && let Some(chain) = static_chain(it)
        {
            self.name(false, chain, root_reference(&it.object), it.span, 0);
        }
        if !self.matchers.1.is_empty() {
            let text = self.text(it.span);
            self.seen(&crate::rest::Seen::Access(text), it.span);
        }
        walk::walk_static_member_expression(self, it);
    }
    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        if self.whole
            && let Some(chain) = computed_chain(it)
        {
            self.name(false, chain, root_reference(&it.object), it.span, 1);
        }
        walk::walk_computed_member_expression(self, it);
    }
    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        if self.whole {
            let line = self.line(it.span.start);
            self.facts
                .call_list
                .push(crate::calls::of_import(it, self.source, line));
        }
        let specifier = match &it.source {
            Expression::StringLiteral(s) => s.value.as_str().map(|v| (v.to_string(), s.span.start)),
            Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
                .quasis
                .first()
                .and_then(|q| q.value.cooked.as_ref())
                .and_then(|c| c.as_str())
                .map(|v| (v.to_string(), t.span.start)),
            _ => None,
        };
        if self.edges
            && let Some((specifier, literal)) = specifier
        {
            self.edge(
                "dynamic",
                &specifier,
                literal,
                it.span.start,
                None,
                EdgeExtra::default(),
            );
        }
        if !self.matchers.0.is_empty() {
            let parts = Parts {
                this: self.text(it.span),
                callee: "import",
                ..Parts::default()
            };
            self.offer(&["dynamic-import", "call"], it.span, it.span.start, &parts);
        }
        if !self.matchers.1.is_empty() {
            self.seen(&crate::rest::Seen::Call("import"), it.span);
        }
        walk::walk_import_expression(self, it);
    }
    fn visit_import_declaration(&mut self, it: &ImportDeclaration<'a>) {
        if !self.edges {
            walk::walk_import_declaration(self, it);
            return;
        }
        let mut names = Vec::new();
        let mut every = false;
        let mut default = false;
        let mut all_type = true;
        for specifier in it.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(s) => {
                    names.push(export_name(&s.imported));
                    all_type &= s.import_kind.is_type();
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => default = true,
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => every = true,
            }
        }
        let decl_type_only = it.import_kind.is_type();
        let type_only = decl_type_only || (!default && !every && !names.is_empty() && all_type);
        if let Some(specifier) = it.source.value.as_str() {
            let extra = EdgeExtra {
                names: names.clone(),
                type_only,
                decl_type_only,
                written_mode: type_only_mode(decl_type_only, it.with_clause.as_deref()),
            };
            let bound = if every { None } else { Some(names) };
            self.edge(
                "import",
                specifier,
                it.source.span.start,
                it.span.start,
                bound,
                extra,
            );
        }
        walk::walk_import_declaration(self, it);
    }
    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        if !self.edges {
            walk::walk_export_from_declaration(self, it);
            return;
        }
        let bound = it
            .specifiers
            .iter()
            .map(|s| export_name(&s.local))
            .collect();
        let decl_type_only = it.export_kind.is_type();
        let type_only = decl_type_only
            || (!it.specifiers.is_empty() && it.specifiers.iter().all(|s| s.export_kind.is_type()));
        if let Some(specifier) = it.source.value.as_str() {
            let names = it
                .specifiers
                .iter()
                .map(|s| export_name(&s.exported))
                .collect();
            let extra = EdgeExtra {
                names,
                type_only,
                decl_type_only,
                written_mode: type_only_mode(decl_type_only, it.with_clause.as_deref()),
            };
            self.edge(
                "reexport",
                specifier,
                it.source.span.start,
                it.span.start,
                Some(bound),
                extra,
            );
        }
        walk::walk_export_from_declaration(self, it);
    }
    fn visit_export_all_declaration(&mut self, it: &ExportAllDeclaration<'a>) {
        if self.edges
            && let Some(specifier) = it.source.value.as_str()
        {
            let decl_type_only = it.export_kind.is_type();
            let names = it.exported.iter().map(export_name).collect();
            let extra = EdgeExtra {
                names,
                type_only: decl_type_only,
                decl_type_only,
                written_mode: type_only_mode(decl_type_only, it.with_clause.as_deref()),
            };
            self.edge(
                "reexport",
                specifier,
                it.source.span.start,
                it.span.start,
                None,
                extra,
            );
        }
        walk::walk_export_all_declaration(self, it);
    }
    fn visit_ts_import_type(&mut self, it: &TSImportType<'a>) {
        if self.edges
            && let Some(specifier) = it.source.value.as_str()
        {
            let extra = EdgeExtra {
                type_only: true,
                written_mode: import_type_mode(it.options.as_deref()),
                ..EdgeExtra::default()
            };
            self.edge(
                "type-expression",
                specifier,
                it.source.span.start,
                it.span.start,
                None,
                extra,
            );
        }
        walk::walk_ts_import_type(self, it);
    }
    fn visit_ts_import_equals_declaration(&mut self, it: &TSImportEqualsDeclaration<'a>) {
        if self.edges
            && let TSModuleReference::ExternalModuleReference(reference) = &it.module_reference
            && let Some(specifier) = reference.expression.value.as_str()
        {
            let literal = reference.expression.span.start;
            self.edge(
                "require",
                specifier,
                literal,
                it.span.start,
                None,
                EdgeExtra::default(),
            );
        }
        walk::walk_ts_import_equals_declaration(self, it);
    }
    fn visit_ts_external_module_declaration(&mut self, it: &TSExternalModuleDeclaration<'a>) {
        self.ambient += 1;
        walk::walk_ts_external_module_declaration(self, it);
        self.ambient -= 1;
    }
    fn visit_binding_identifier(&mut self, it: &BindingIdentifier<'a>) {
        if self.whole {
            self.declared.insert(it.name.as_str().to_string());
        }
        self.offer_identifier(it.name.as_str(), it.span);
    }
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        self.offer_identifier(it.name.as_str(), it.span);
        if !self.whole {
            return;
        }
        // A bare name that a binding turns into a longer chain is itself a read of that chain:
        // `const { env } = process; env.B` reads `process.env` at `env`.
        let aliased = self
            .scoping
            .get_reference(it.reference_id())
            .symbol_id()
            .is_some_and(|symbol| matches!(self.bindings.get(&symbol), Some(Binding::Alias(..))));
        if aliased {
            self.name(false, it.name.as_str().to_string(), Some(it), it.span, 2);
        }
    }
    fn visit_identifier_name(&mut self, it: &IdentifierName<'a>) {
        self.offer_identifier(it.name.as_str(), it.span);
    }
    fn visit_label_identifier(&mut self, it: &LabelIdentifier<'a>) {
        self.offer_identifier(it.name.as_str(), it.span);
    }
    fn visit_new_expression(&mut self, it: &NewExpression<'a>) {
        if self.whole {
            let site = Site {
                name: self.text(oxc_span::GetSpan::span(&it.callee)).to_string(),
                ..self.site(it.span.start)
            };
            self.facts.news.push(site);
        }
        if self.whole
            && let Some(chain) = chain_of(&it.callee)
            && let Some(global) = self.global_name(
                chain,
                root_reference(&it.callee).map(IdentifierReference::reference_id),
            )
        {
            let site = Site {
                name: strip_globals(&global).to_string(),
                end: it.span.end,
                ..self.site(it.span.start)
            };
            self.facts.new_globals.push(site);
        }
        if !self.matchers.1.is_empty() {
            let callee = self.text(oxc_span::GetSpan::span(&it.callee));
            self.seen(&crate::rest::Seen::New(callee), it.span);
        }
        walk::walk_new_expression(self, it);
    }
    fn visit_binary_expression(&mut self, it: &BinaryExpression<'a>) {
        let operator = it.operator.as_str();
        if !self.matchers.0.is_empty() && ["===", "!==", "==", "!="].contains(&operator) {
            let parts = Parts {
                this: self.text(it.span),
                left: self.text(oxc_span::GetSpan::span(&it.left)),
                right: self.text(oxc_span::GetSpan::span(&it.right)),
                operator,
                ..Parts::default()
            };
            self.offer(&["equality"], it.span, it.span.start, &parts);
        }
        walk::walk_binary_expression(self, it);
    }
    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        if !self.matchers.0.is_empty() {
            let parts = Parts {
                this: self.text(it.span),
                left: self.text(oxc_span::GetSpan::span(&it.left)),
                operator: it.operator.as_str(),
                ..Parts::default()
            };
            self.offer(&["assignment"], it.span, it.span.start, &parts);
        }
        walk::walk_assignment_expression(self, it);
    }
    fn visit_switch_statement(&mut self, it: &SwitchStatement<'a>) {
        if !self.matchers.0.is_empty() {
            let parts = Parts {
                this: self.text(it.span),
                discriminant: self.text(oxc_span::GetSpan::span(&it.discriminant)),
                ..Parts::default()
            };
            self.offer(&["switch"], it.span, it.span.start, &parts);
        }
        walk::walk_switch_statement(self, it);
    }
    fn visit_reg_exp_literal(&mut self, it: &RegExpLiteral<'a>) {
        if !self.matchers.0.is_empty() {
            let parts = Parts {
                this: self.text(it.span),
                ..Parts::default()
            };
            self.offer(&["regex-literal"], it.span, it.span.start, &parts);
        }
    }
    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        if !self.matchers.0.is_empty() {
            let parts = Parts {
                this: self.text(it.span),
                ..Parts::default()
            };
            self.offer(&["string"], it.span, it.span.start, &parts);
        }
    }
    fn visit_template_literal(&mut self, it: &TemplateLiteral<'a>) {
        if !self.matchers.0.is_empty() && it.expressions.is_empty() {
            let parts = Parts {
                this: self.text(it.span),
                ..Parts::default()
            };
            self.offer(&["string"], it.span, it.span.start, &parts);
        }
        walk::walk_template_literal(self, it);
    }
    fn visit_export_declaration(&mut self, it: &ExportDeclaration<'a>) {
        if let Declaration::ClassDeclaration(class) = &it.declaration {
            self.exported_class = Some((class.span.start, it.span.start));
        }
        walk::walk_export_declaration(self, it);
    }
    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        if let ExportDefaultDeclarationKind::ClassDeclaration(class) = &it.declaration {
            self.exported_class = Some((class.span.start, it.span.start));
        }
        walk::walk_export_default_declaration(self, it);
    }
    fn visit_class(&mut self, it: &Class<'a>) {
        // A class starts at its first decorator, as the compiler's node does.
        let start = it
            .decorators
            .iter()
            .map(|d| d.span.start)
            .min()
            .map_or(it.span.start, |d| d.min(it.span.start));
        if !self.matchers.0.is_empty() {
            let parts = Parts {
                this: self.text(it.span),
                ..Parts::default()
            };
            self.offer(&["class"], it.span, start, &parts);
        }
        let declaration = it.r#type == ClassType::ClassDeclaration;
        let name = if declaration {
            it.id.as_ref().map(|id| id.name.as_str().to_string())
        } else {
            None
        };
        // A class declaration that is not inside a class is one of `classes()`'s elements.
        let tracked = self.whole && declaration && self.class_depth == 0;
        let outer = self.open_class;
        let outer_ambient = self.ambient_class;
        if tracked {
            let line = self.line(start);
            let end_line = self.line(it.span.end.saturating_sub(1));
            self.ambient_class =
                it.declare || crate::project::is_declaration_file(&self.facts.file);
            let extra = crate::rest::class_extra(
                it,
                self.source,
                self.namespaces,
                self.ambient_class,
                self.scope(),
            );
            let export = self
                .exported_class
                .filter(|(class, _)| *class == it.span.start)
                .map_or(start, |(_, export)| export);
            self.facts.classes.push(ClassFact {
                name: name.clone(),
                line,
                end_line,
                extra,
                span: (start.min(export), it.span.end),
                ..ClassFact::default()
            });
            self.open_class = Some(self.facts.classes.len() - 1);
        }
        self.class_depth += 1;
        if declaration {
            self.framed(it.span, name, true, |me| walk::walk_class(me, it));
        } else {
            walk::walk_class(self, it);
        }
        self.class_depth -= 1;
        if tracked {
            // A signature with no body is a method of its own only where nothing implements it.
            #[expect(
                clippy::expect_used,
                reason = "set above when the class is tracked; a nested class visit restores it"
            )]
            let opened = self.open_class.expect("the class this visit opened");
            let class = &mut self.facts.classes[opened];
            let implemented: std::collections::HashSet<String> = class
                .method_list
                .iter()
                .filter(|m| m.has_body)
                .map(|m| m.name.clone())
                .collect();
            let ambient = self.ambient_class;
            class
                .method_list
                .retain(|m| m.has_body || ambient || !implemented.contains(&m.name));
            class.methods = class.method_list.len() as u32;
        }
        self.ambient_class = outer_ambient;
        self.open_class = outer;
    }
    fn visit_function(&mut self, it: &Function<'a>, flags: oxc_syntax::scope::ScopeFlags) {
        if it.r#type == FunctionType::FunctionDeclaration
            || it.r#type == FunctionType::TSDeclareFunction
        {
            let name = it.id.as_ref().map(|id| id.name.as_str().to_string());
            self.framed(it.span, name, true, |me| walk::walk_function(me, it, flags));
        } else {
            walk::walk_function(self, it, flags);
        }
    }
    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        // A function that is the whole initialiser of a variable takes the variable's name.
        let named = matches!(
            it.init,
            Some(Expression::ArrowFunctionExpression(_)) | Some(Expression::FunctionExpression(_))
        );
        if named {
            let name = self.text(oxc_span::GetSpan::span(&it.id)).to_string();
            self.framed(
                it.init.as_ref().map_or(it.span, oxc_span::GetSpan::span),
                Some(name),
                false,
                |me| walk::walk_variable_declarator(me, it),
            );
        } else {
            walk::walk_variable_declarator(self, it);
        }
    }
    fn visit_method_definition(&mut self, it: &MethodDefinition<'a>) {
        let constructor = it.kind == MethodDefinitionKind::Constructor;
        let kind_rank: u8 = match it.kind {
            MethodDefinitionKind::Constructor => 1,
            MethodDefinitionKind::Get => 2,
            MethodDefinitionKind::Set => 3,
            MethodDefinitionKind::Method => 0,
        };
        let name = if constructor {
            "constructor".to_string()
        } else {
            self.key_text(&it.key)
        };
        if !constructor && !self.matchers.0.is_empty() {
            let key = self.text(oxc_span::GetSpan::span(&it.key));
            let parts = Parts {
                this: self.text(it.span),
                name: key,
                ..Parts::default()
            };
            self.offer(&["member"], it.span, it.span.start, &parts);
        }
        let start = it
            .decorators
            .iter()
            .map(|d| d.span.start)
            .min()
            .map_or(it.span.start, |d| d.min(it.span.start));
        let parameters =
            it.value.params.items.len() as u32 + u32::from(it.value.params.rest.is_some());
        if it.kind == MethodDefinitionKind::Method
            && self.at_own_member()
            && let Some(class) = self.open_class
        {
            let line = self.line(start);
            let public = !matches!(
                it.accessibility,
                Some(TSAccessibility::Private | TSAccessibility::Protected)
            );
            let documented = self.documented_at.contains(&start);
            self.facts.classes[class].method_list.push(MethodFact {
                name: name.clone(),
                line,
                public,
                documented,
                has_body: it.value.body.is_some(),
            });
        }
        // A signature with no body is a member of its own only where the class is declared.
        let Some(body) = &it.value.body else {
            if self.ambient_class && self.at_own_member() {
                let member_name = name.clone();
                let end = it.span.end;
                self.member_kind = kind_rank;
                self.member(member_name, start, end, parameters, |me| {
                    me.framed(it.span, Some(name), false, |inner| {
                        walk::walk_method_definition(inner, it)
                    });
                });
            } else {
                self.framed(it.span, Some(name), false, |me| {
                    walk::walk_method_definition(me, it)
                });
            }
            return;
        };
        // Member code: the body, and what each parameter's default runs.
        let mut regions = vec![body.span];
        let mut orders = vec![(0u8, kind_rank, it.span.start)];
        let mut named = Vec::new();
        for parameter in &it.value.params.items {
            if let Some(initializer) = &parameter.initializer {
                regions.push(oxc_span::GetSpan::span(&**initializer));
                orders.push((1, kind_rank, it.span.start));
                named.extend(bare_number(initializer));
            }
            pattern_defaults(&parameter.pattern, &mut regions, &mut named);
            orders.resize(regions.len(), (4, kind_rank, it.span.start));
        }
        self.next_region_order = orders;
        let owner = self
            .open_class
            .and_then(|c| self.facts.classes[c].name.clone())
            .unwrap_or_else(|| "<anonymous>".into());
        let label = format!("{owner}.{name}");
        let member_name = name.clone();
        let end = it.span.end;
        let body_span = (body.span.start, body.span.end);
        self.in_member(label, regions, named, |me| {
            me.member_kind = kind_rank;
            me.member_body = Some(body_span);
            me.member(member_name, start, end, parameters, |inner| {
                inner.framed(it.span, Some(name), false, |deep| {
                    walk::walk_method_definition(deep, it)
                });
            });
        });
    }
    fn visit_static_block(&mut self, it: &StaticBlock<'a>) {
        let owner = self
            .open_class
            .and_then(|c| self.facts.classes[c].name.clone())
            .unwrap_or_else(|| "<anonymous>".into());
        self.next_region_order = vec![(3, 0, 0)];
        self.in_member(format!("{owner}.static"), vec![it.span], Vec::new(), |me| {
            walk::walk_static_block(me, it)
        });
    }
    fn visit_numeric_literal(&mut self, it: &NumericLiteral<'a>) {
        let inside = |spans: &[oxc_span::Span]| {
            spans
                .iter()
                .any(|s| s.start <= it.span.start && it.span.end <= s.end)
        };
        if self.open_class.is_some()
            && inside(&self.code_regions)
            && !self.named_numbers.contains(&it.span)
        {
            // The smallest region that holds it says which pass meets it.
            let region = self
                .code_regions
                .iter()
                .enumerate()
                .filter(|(_, s)| s.start <= it.span.start && it.span.end <= s.end)
                .min_by_key(|(_, s)| s.end - s.start)
                .map(|(i, _)| i);
            let (pass, kind, member) = region
                .and_then(|i| self.region_order.get(i).copied())
                .unwrap_or((0, 0, 0));
            let fact = MagicFact {
                order: (pass, kind, member, it.span.start),
                label: self.member_label.clone().unwrap_or_default(),
                scope: self.scope(),
                line: self.line(it.span.start),
                value: it.value,
            };
            if let Some(class) = self.open_class {
                self.facts.classes[class].magic.push(fact);
            }
        }
    }
    fn visit_template_element(&mut self, it: &TemplateElement<'a>) {
        if self.whole {
            self.long_tokens.push(it.span);
        }
    }
    fn visit_if_statement(&mut self, it: &IfStatement<'a>) {
        self.decide();
        walk::walk_if_statement(self, it);
    }
    fn visit_conditional_expression(&mut self, it: &ConditionalExpression<'a>) {
        self.decide();
        walk::walk_conditional_expression(self, it);
    }
    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        self.decide();
        walk::walk_for_statement(self, it);
    }
    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.decide();
        walk::walk_for_in_statement(self, it);
    }
    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        self.decide();
        walk::walk_for_of_statement(self, it);
    }
    fn visit_while_statement(&mut self, it: &WhileStatement<'a>) {
        self.decide();
        walk::walk_while_statement(self, it);
    }
    fn visit_do_while_statement(&mut self, it: &DoWhileStatement<'a>) {
        self.decide();
        walk::walk_do_while_statement(self, it);
    }
    fn visit_switch_case(&mut self, it: &SwitchCase<'a>) {
        if it.test.is_some() {
            self.decide();
        }
        walk::walk_switch_case(self, it);
    }
    fn visit_logical_expression(&mut self, it: &LogicalExpression<'a>) {
        self.decide();
        walk::walk_logical_expression(self, it);
    }
    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        let name = self.key_text(&it.key);
        // A property that holds a function is a callable member, as a method is.
        let mut value = it.value.as_ref();
        // `throughWrappers`: parentheses, `as`, `satisfies`, `<T>` and `!` leave the value what it is.
        loop {
            value = match value {
                Some(Expression::ParenthesizedExpression(inner)) => Some(&inner.expression),
                Some(Expression::TSAsExpression(inner)) => Some(&inner.expression),
                Some(Expression::TSSatisfiesExpression(inner)) => Some(&inner.expression),
                Some(Expression::TSTypeAssertion(inner)) => Some(&inner.expression),
                Some(Expression::TSNonNullExpression(inner)) => Some(&inner.expression),
                _ => break,
            };
        }
        let value_body = match value {
            Some(Expression::ArrowFunctionExpression(f)) => Some(match &f.body {
                ArrowFunctionBody::FunctionBody(body) => (body.span.start, body.span.end),
                concise => {
                    let span = oxc_span::GetSpan::span(concise);
                    (span.start, span.end)
                }
            }),
            Some(Expression::FunctionExpression(f)) => {
                f.body.as_ref().map(|b| (b.span.start, b.span.end))
            }
            _ => None,
        };
        let parameters = match value {
            Some(Expression::ArrowFunctionExpression(f)) => {
                Some(f.params.items.len() as u32 + u32::from(f.params.rest.is_some()))
            }
            Some(Expression::FunctionExpression(f)) => {
                Some(f.params.items.len() as u32 + u32::from(f.params.rest.is_some()))
            }
            _ => None,
        };
        let start = it
            .decorators
            .iter()
            .map(|d| d.span.start)
            .min()
            .map_or(it.span.start, |d| d.min(it.span.start));
        if self.at_own_member() {
            let private_name = matches!(it.key, PropertyKey::PrivateIdentifier(_));
            let hidden = matches!(
                it.accessibility,
                Some(TSAccessibility::Private | TSAccessibility::Protected)
            );
            if !private_name
                && !hidden
                && !it.readonly
                && let Some(class) = self.open_class
            {
                let line = self.line(start);
                self.facts.classes[class].fields.push(FieldFact {
                    name: name.clone(),
                    line,
                });
            }
        }
        // Member code: what the property is initialised to.
        let regions: Vec<oxc_span::Span> = it.value.iter().map(oxc_span::GetSpan::span).collect();
        let named: Vec<oxc_span::Span> = it.value.iter().filter_map(bare_number).collect();
        let owner = self
            .open_class
            .and_then(|c| self.facts.classes[c].name.clone())
            .unwrap_or_else(|| "<anonymous>".into());
        let label = format!("{owner}.{name}");
        let end = it.span.end;
        self.next_region_order = vec![(2, 0, 0); regions.len()];
        self.in_member(label, regions, named, |me| match parameters {
            Some(parameters) => {
                let member_name = name.clone();
                me.property_member = true;
                me.member_body = value_body;
                me.member(member_name, start, end, parameters, |inner| {
                    inner.framed(it.span, Some(name), false, |deep| {
                        walk::walk_property_definition(deep, it)
                    });
                });
            }
            None => me.framed(it.span, Some(name), false, |inner| {
                walk::walk_property_definition(inner, it)
            }),
        });
    }
    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        if !self.matchers.0.is_empty() {
            let key = self.text(oxc_span::GetSpan::span(&it.key));
            let parts = Parts {
                this: self.text(it.span),
                name: key,
                ..Parts::default()
            };
            self.offer(&["member"], it.span, it.span.start, &parts);
        }
        if !self.matchers.1.is_empty()
            && it.kind == PropertyKind::Init
            && !it.method
            && !it.shorthand
        {
            let name = match &it.key {
                PropertyKey::StaticIdentifier(id) => Some(id.name.as_str().to_string()),
                PropertyKey::StaticStringLiteral(s) => s.value.as_str().map(str::to_string),
                PropertyKey::StaticNumericLiteral(_)
                | PropertyKey::StaticBigIntLiteral(_)
                | PropertyKey::PrivateIdentifier(_) => {
                    Some(self.text(oxc_span::GetSpan::span(&it.key)).to_string())
                }
                _ => None,
            };
            if let Some(name) = name {
                let value = match &it.value {
                    Expression::BooleanLiteral(b) => {
                        if b.value {
                            crate::rest::PropertyValue::True
                        } else {
                            crate::rest::PropertyValue::False
                        }
                    }
                    Expression::NumericLiteral(n) => crate::rest::PropertyValue::Number(n.value),
                    Expression::StringLiteral(s) => crate::rest::PropertyValue::Text(
                        s.value.as_str().unwrap_or_default().to_string(),
                    ),
                    _ => crate::rest::PropertyValue::Other,
                };
                let value_text = self.text(oxc_span::GetSpan::span(&it.value));
                self.seen(
                    &crate::rest::Seen::Property {
                        name: &name,
                        value: &value,
                        value_text,
                    },
                    it.span,
                );
            }
        }
        // A method or accessor written in an object literal is named; a plain property is not.
        if it.method || it.kind != PropertyKind::Init {
            let name = self.key_text(&it.key);
            self.framed(it.span, Some(name), false, |me| {
                walk::walk_object_property(me, it)
            });
        } else {
            walk::walk_object_property(self, it);
        }
    }
    fn visit_ts_interface_declaration(&mut self, it: &TSInterfaceDeclaration<'a>) {
        let name = it.id.name.as_str().to_string();
        self.framed(it.span, Some(name), true, |me| {
            walk::walk_ts_interface_declaration(me, it)
        });
    }
    fn visit_ts_type_alias_declaration(&mut self, it: &TSTypeAliasDeclaration<'a>) {
        let name = it.id.name.as_str().to_string();
        self.framed(it.span, Some(name), true, |me| {
            walk::walk_ts_type_alias_declaration(me, it)
        });
    }
    fn visit_ts_enum_declaration(&mut self, it: &TSEnumDeclaration<'a>) {
        let name = it.id.name.as_str().to_string();
        self.framed(it.span, Some(name), true, |me| {
            walk::walk_ts_enum_declaration(me, it)
        });
    }
    fn visit_private_field_expression(&mut self, it: &PrivateFieldExpression<'a>) {
        if !self.matchers.1.is_empty() {
            let text = self.text(it.span);
            self.seen(&crate::rest::Seen::Access(text), it.span);
        }
        walk::walk_private_field_expression(self, it);
    }
    fn visit_ts_class_implements(&mut self, it: &TSClassImplements<'a>) {
        if !self.matchers.1.is_empty() {
            self.qualified(&it.expression);
        }
        walk::walk_ts_class_implements(self, it);
    }
    fn visit_ts_interface_heritage(&mut self, it: &TSInterfaceHeritage<'a>) {
        if !self.matchers.1.is_empty() {
            self.qualified(&it.type_name);
        }
        walk::walk_ts_interface_heritage(self, it);
    }
    fn visit_jsx_member_expression(&mut self, it: &JSXMemberExpression<'a>) {
        if !self.matchers.1.is_empty() {
            let text = self.text(it.span);
            self.seen(&crate::rest::Seen::Access(text), it.span);
        }
        walk::walk_jsx_member_expression(self, it);
    }
    fn visit_jsx_element(&mut self, it: &JSXElement<'a>) {
        if !self.matchers.1.is_empty() {
            let tag = self.text(oxc_span::GetSpan::span(&it.opening_element.name));
            self.seen(
                &crate::rest::Seen::JsxElement {
                    tag,
                    self_closing: it.closing_element.is_none(),
                },
                it.span,
            );
        }
        walk::walk_jsx_element(self, it);
    }
    fn visit_jsx_text(&mut self, it: &JSXText<'a>) {
        if !self.matchers.1.is_empty() {
            let text = self.text(it.span);
            if !text.trim().is_empty() {
                // The node starts at its first character that is not white space.
                let lead = (text.len() - text.trim_start().len()) as u32;
                self.seen(
                    &crate::rest::Seen::JsxText,
                    oxc_span::Span::new(it.span.start + lead, it.span.end),
                );
            }
        }
    }
    fn visit_jsx_child(&mut self, it: &JSXChild<'a>) {
        if !self.matchers.1.is_empty()
            && let JSXChild::ExpressionContainer(container) = it
        {
            let string = match &container.expression {
                JSXExpression::StringLiteral(_) => true,
                JSXExpression::TemplateLiteral(t) => t.expressions.is_empty(),
                _ => false,
            };
            if string {
                self.seen(&crate::rest::Seen::JsxStringChild, container.span);
            }
        }
        walk::walk_jsx_child(self, it);
    }
    fn visit_catch_clause(&mut self, it: &CatchClause<'a>) {
        if !self.whole {
            // The same walk, parameter then body, with no silent catch recorded.
            walk::walk_catch_clause(self, it);
            return;
        }
        self.decide();
        let site = Site {
            end: it.span.end,
            ..self.site(it.span.start)
        };
        let Some(param) = &it.param else {
            let message = "catch block has no error binding — error is silently discarded";
            self.facts.silent_catches.push((site, message.to_string()));
            walk::walk_catch_clause(self, it);
            return;
        };
        // The names the clause binds, read off the pattern's own identifiers.
        let mut names = Vec::new();
        collect_binding_names(&param.pattern, &mut names);
        let shown = self
            .text(oxc_span::GetSpan::span(&param.pattern))
            .to_string();
        self.visit_catch_parameter(param);
        self.catches.push(CatchFrame {
            names,
            referenced: false,
        });
        self.visit_block_statement(&it.body);
        #[expect(
            clippy::expect_used,
            reason = "pushed just above; every nested catch clause pops only its own frame"
        )]
        let frame = self.catches.pop().expect("catch frame");
        if !frame.names.is_empty() && !frame.referenced {
            let message = format!(
                "catch block binds '{shown}' but never references it — error is silently discarded"
            );
            self.facts.silent_catches.push((site, message));
        }
    }
}

/// The number an expression is, once what leaves a value unchanged is taken off: a sign,
/// parentheses, `as`, `satisfies`, `!` and `<T>`.
fn bare_number(expression: &Expression) -> Option<oxc_span::Span> {
    match expression {
        Expression::NumericLiteral(n) => Some(n.span),
        Expression::ParenthesizedExpression(e) => bare_number(&e.expression),
        Expression::TSAsExpression(e) => bare_number(&e.expression),
        Expression::TSSatisfiesExpression(e) => bare_number(&e.expression),
        Expression::TSNonNullExpression(e) => bare_number(&e.expression),
        Expression::TSTypeAssertion(e) => bare_number(&e.expression),
        Expression::UnaryExpression(e) if matches!(e.operator.as_str(), "-" | "+") => {
            bare_number(&e.argument)
        }
        _ => None,
    }
}

/// The defaults written inside a parameter's destructuring pattern.
fn pattern_defaults(
    pattern: &BindingPattern,
    regions: &mut Vec<oxc_span::Span>,
    named: &mut Vec<oxc_span::Span>,
) {
    match pattern {
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                // `codeOfBindingPattern`: a computed key is code too.
                if !matches!(
                    property.key,
                    PropertyKey::StaticIdentifier(_)
                        | PropertyKey::StaticStringLiteral(_)
                        | PropertyKey::StaticNumericLiteral(_)
                        | PropertyKey::StaticBigIntLiteral(_)
                        | PropertyKey::PrivateIdentifier(_)
                ) {
                    regions.push(oxc_span::GetSpan::span(&property.key));
                }
                pattern_defaults(&property.value, regions, named);
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for element in array.elements.iter().flatten() {
                pattern_defaults(element, regions, named);
            }
        }
        BindingPattern::AssignmentPattern(assignment) => {
            regions.push(oxc_span::GetSpan::span(&assignment.right));
            named.extend(bare_number(&assignment.right));
            pattern_defaults(&assignment.left, regions, named);
        }
        BindingPattern::BindingIdentifier(_) => {}
    }
}

fn collect_binding_names(pattern: &BindingPattern, out: &mut Vec<String>) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => out.push(id.name.as_str().to_string()),
        BindingPattern::ObjectPattern(object) => {
            for property in &object.properties {
                collect_binding_names(&property.value, out);
            }
            if let Some(rest) = &object.rest {
                collect_binding_names(&rest.argument, out);
            }
        }
        BindingPattern::ArrayPattern(array) => {
            for element in array.elements.iter().flatten() {
                collect_binding_names(element, out);
            }
            if let Some(rest) = &array.rest {
                collect_binding_names(&rest.argument, out);
            }
        }
        BindingPattern::AssignmentPattern(assignment) => {
            collect_binding_names(&assignment.left, out)
        }
    }
}

/// The literals blanked before the kernel reads a file's waiver directives: a directive quoted in one is not a directive.
/// Of a template it is its own text, from delimiter to delimiter, and not what its holes hold, which is code (bug 1176;
/// stock 8595143's `maskTsLiterals` blanked a template whole, and a template type not at all).
#[derive(Default)]
struct Literals {
    spans: Vec<(u32, u32)>,
}

impl Literals {
    /// Where the literals of `program` stand.
    fn of(program: &Program) -> Vec<(u32, u32)> {
        let mut literals = Self::default();
        literals.visit_program(program);
        literals.spans
    }
}

impl<'a> Visit<'a> for Literals {
    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        self.spans.push((it.span.start, it.span.end));
    }
    fn visit_template_element(&mut self, it: &TemplateElement<'a>) {
        // Its span is the text alone: a backtick or a `}` stands before it, and a backtick or a `${` behind.
        let behind = if it.tail { 1 } else { 2 };
        self.spans.push((it.span.start - 1, it.span.end + behind));
    }
    fn visit_reg_exp_literal(&mut self, it: &RegExpLiteral<'a>) {
        self.spans.push((it.span.start, it.span.end));
    }
    fn visit_jsx_text(&mut self, it: &JSXText<'a>) {
        self.spans.push((it.span.start, it.span.end));
    }
}

/// `maskTsLiterals(sourceText, filePath)`: the literals blanked, and the line that names an interpreter (`#!…`), then every
/// `/* … */` that is left, but a waiver in the braces of JSX, which the kernel reads (bug 1171). Line breaks stay. With the
/// literals gone a slash begins a comment, or divides, or is a tag's. So a `//` comment is stepped over: a `/*` in it opens
/// nothing (bug 1175). And a slash alone is blanked, for the kernel, which knows no tag, would take it for the start of a
/// regular expression and look for its end in the comment behind it (bug 1174). What is left are the file's `//` comments,
/// and nothing in which the kernel could see a literal (`the_mask_leaves_the_line_comments_and_nothing_to_guess_at`).
fn mask_ts_literals(source: &str, spans: &[(u32, u32)]) -> String {
    let mut bytes = source.as_bytes().to_vec();
    let blank = |bytes: &mut Vec<u8>, from: usize, to: usize| {
        for b in &mut bytes[from..to] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    };
    for &(start, end) in spans {
        blank(&mut bytes, start as usize, (end as usize).min(source.len()));
    }
    if source.starts_with("#!") {
        blank(&mut bytes, 0, source.find('\n').unwrap_or(source.len()));
    }
    let from = |bytes: &[u8], at: usize, mark: &[u8]| {
        let found = bytes[at..].windows(mark.len()).position(|w| w == mark);
        found.map(|p| p + at)
    };
    let mut at = 0;
    while let Some(slash) = from(&bytes, at, b"/") {
        at = match bytes.get(slash + 1) {
            Some(b'/') => from(&bytes, slash, b"\n").unwrap_or(bytes.len()),
            Some(b'*') => {
                let Some(close) = from(&bytes, slash + 2, b"*/").map(|p| p + 2) else {
                    break;
                };
                // Asked of the text as written: a literal beside the comment is blank in the other.
                if eess_kernel::mask::jsx_waiver_ends(source.as_bytes(), slash, close).is_none() {
                    blank(&mut bytes, slash, close);
                }
                close
            }
            _ => {
                blank(&mut bytes, slash, slash + 1);
                slash + 1
            }
        };
    }
    // Only whole characters were blanked or ASCII left: the bytes are text again.
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// The file's waiver directives: the kernel's parser behind this dialect's mask. The literals are
/// masked from TypeScript's parse of the file as its own kind (finding 6096; stock 8595143's
/// `maskTsLiterals` parses every file as `.tsx`, eess bug 0668): a `.ts`, `.mts` or `.cts` file's
/// without JSX, a `.tsx` or JavaScript file's with it (TypeScript reads JavaScript with JSX), each
/// from the file's own parse. Where the parse has an error (finding 5883), from
/// TypeScript's recovery ([`tsx_mask`]); `Err` where the text nests deeper than that mirror
/// follows. `parsed`: `None` of a file the parser gave up on.
///
/// A file that is not TypeScript or JavaScript is no text for their parser, and the kernel reads it by its own mask of that
/// kind (bug 1176): Markdown's, in whose prose a glob opens no comment; that of code for `.vue` and `.svelte`, which knows
/// no page, so a glob on one can hide what stands below; and of `.json` and what it has no lexer for, none of the text.
fn waivers(
    source: &str,
    path: &str,
    parsed: Option<&oxc_parser::ParserReturn>,
) -> Result<eess_kernel::exclusion_comments::ParseResult, String> {
    use eess_kernel::exclusion_comments::{ParseResult, parse_exclusion_comments};
    if !source.contains("eess-exclude") {
        return Ok(ParseResult::default());
    }
    if !json::is_code(path) {
        return Ok(parse_exclusion_comments(source, path, None));
    }
    let own = json::source_type(path);
    let spans = match parsed {
        Some(parsed) if own.is_typescript() && parsed.diagnostics.is_empty() => {
            Literals::of(&parsed.program)
        }
        _ => tsx_mask::literals_of(source, !own.is_typescript() || own.is_jsx())?,
    };
    let mask = |text: &str, _file: &str| mask_ts_literals(text, &spans);
    Ok(parse_exclusion_comments(source, path, Some(&mask)))
}

/// A text's waiver directives as [`read`] finds them in a file at `path` holding it: `Err` where
/// this engine does not read them as eess-ts does ([`waivers`]).
pub fn waivers_read(
    source: &str,
    path: &str,
) -> Result<eess_kernel::exclusion_comments::ParseResult, String> {
    let allocator = Allocator::default();
    let parsed = json::parse(&allocator, source, path);
    waivers(source, path, parsed.as_ref().ok())
}

/// [`waivers_read`] of a file a run reads from the disk: where this engine does not read its
/// directives as eess-ts does, unreadable, with why (the kernel says the directives were not
/// applied), never read otherwise (finding 5883).
pub fn waivers_of(source: &str, path: &str) -> eess_kernel::filters::Waivers {
    match waivers_read(source, path) {
        Ok(parsed) => eess_kernel::filters::Waivers::Read(std::sync::Arc::new(parsed)),
        Err(why) => eess_kernel::filters::Waivers::Unreadable(why),
    }
}

/// The directives of files a run's findings name that its project did not load (a rule file a
/// configuration finding names, a directory), read from the disk once each as eess-ts's
/// `applyFilters` reads them: `existsSync`, then the text behind this dialect's mask; a path that
/// exists and cannot be read is unreadable, with Node's message.
#[derive(Default)]
pub struct DiskWaivers {
    read: std::collections::HashMap<
        String,
        Result<Option<std::sync::Arc<eess_kernel::exclusion_comments::ParseResult>>, String>,
    >,
}

/// What Node's `readFileSync(path, 'utf-8')` throws, as its message says it.
fn node_read_error(path: &std::path::Path, error: &std::io::Error) -> String {
    match error.kind() {
        std::io::ErrorKind::IsADirectory => "EISDIR: illegal operation on a directory, read".into(),
        std::io::ErrorKind::PermissionDenied => {
            format!("EACCES: permission denied, open '{}'", path.display())
        }
        _ => format!("{error}, open '{}'", path.display()),
    }
}

impl eess_kernel::filters::WaiverSource for DiskWaivers {
    fn waivers(&mut self, file: &str) -> eess_kernel::filters::Waivers {
        use eess_kernel::filters::Waivers;
        if file.is_empty() {
            return Waivers::Absent;
        }
        let read = self.read.entry(file.to_string()).or_insert_with(|| {
            let path = std::path::Path::new(file);
            if !path.exists() {
                return Ok(None);
            }
            // A directory opens, and its read fails: Node says so at `read`.
            let bytes = if path.is_dir() {
                Err(std::io::Error::from(std::io::ErrorKind::IsADirectory))
            } else {
                std::fs::read(path)
            };
            match bytes {
                Ok(bytes) => waivers_read(&String::from_utf8_lossy(&bytes), file)
                    .map(|parsed| Some(std::sync::Arc::new(parsed))),
                Err(e) => Err(node_read_error(path, &e)),
            }
        });
        match read {
            Ok(Some(parsed)) => Waivers::Read(parsed.clone()),
            Ok(None) => Waivers::Absent,
            Err(message) => Waivers::Unreadable(message.clone()),
        }
    }

    /// The files a project did not load, for the source that holds the project (`ProjectWaivers`), which names its own.
    fn read_files(&mut self) -> eess_kernel::filters::ReadFiles {
        eess_kernel::filters::ReadFiles::NamesNone(eess_kernel::filters::NamesNone::HandedNoProject)
    }
}

/// The spans `expression()` tests in one file, with their text: a diagnostic.
pub fn spans(path: &str) -> Result<Vec<(u32, u32, u32, String)>, String> {
    let source = source_text(path).unwrap_or_default();
    let allocator = Allocator::default();
    let parsed =
        json::parse(&allocator, &source, path).map_err(|gave_up| gave_up.of(path, &source))?;
    Ok(crate::functions::all_spans(&parsed.program, &source)
        .0
        .into_iter()
        .map(|(start, end)| {
            (
                start,
                end,
                source[..start as usize].matches('\n').count() as u32 + 1,
                source[start as usize..end as usize]
                    .chars()
                    .take(60)
                    .collect(),
            )
        })
        .collect())
}

/// The facts of a file no project holds (one a project's program reaches outside its own files). A
/// project's own file is read through its read's door and [`read_held`].
pub fn read(path: &str, matchers: &Matchers) -> Facts {
    match source_text(path) {
        Ok(source) => read_held(path, source, matchers),
        Err(_) => unread(path),
    }
}

/// The facts of a file that cannot be read: an error, and nothing else. A project's own file that is
/// there refuses the project instead (`project::unread`, bugs 0910 and 0945).
pub fn unread(path: &str) -> Facts {
    Facts {
        file: path.to_string(),
        errors: 1,
        ..Facts::default()
    }
}

/// A source file's text as ts-morph reads it (Node's `fs.readFileSync(path, "utf-8")`): each
/// sequence that is not UTF-8 a U+FFFD (finding 5032; never an empty file), a byte order mark kept.
pub fn source_text(path: impl AsRef<std::path::Path>) -> std::io::Result<String> {
    Ok(lossy(std::fs::read(path)?))
}

/// `bytes` as [`source_text`] reads a file's: each sequence that is not UTF-8 a U+FFFD.
pub fn lossy(bytes: Vec<u8>) -> String {
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    }
}

/// [`read`], of a text already read: a project's read reads it through its door (`crate::disk`), and a
/// host holds that of a project it built in its memory (`crate::held`).
pub fn read_held(path: &str, source: String, matchers: &Matchers) -> Facts {
    read_text(path, source.into(), matchers, true, true)
}

/// What a file's matchers match, and nothing else: the facts a project read with no matcher does
/// not hold (finding 4377). `source` is the text the project read, so every span is the project's.
/// Body matchers (`functions()`) need the file parsed and walked by their own pass; eess-ts's
/// matcher functions are offered nodes by the reader's walk, so they need that walk, and none of
/// the passes after it.
#[derive(Default)]
pub struct Matched {
    pub matches: Vec<Match>,
    /// [`Facts::comments`], for a comment matcher.
    pub comments: (Vec<(u32, u32)>, u32),
    pub fn_hits: Vec<crate::functions::Hit>,
    /// The functions and callbacks again, with their comment matchers' lines: `None` where no
    /// body matcher is a comment matcher, and the project's are the same.
    pub functions: Option<Vec<crate::functions::FunctionFact>>,
    pub callbacks: Option<Vec<crate::functions::Callback>>,
}

/// The module edges of a file the program reaches outside the project (a package's declaration
/// file), read with no semantic model and nothing else (finding 5794).
pub fn edges_only(path: &str, source: String) -> Vec<Edge> {
    read_text(path, source.into(), &Matchers::none(), false, true).edges
}

/// [`Matched`] for one file of a project read with no matcher: `source` is its text as read.
pub fn matched(path: &str, source: &str, matchers: &Matchers) -> Matched {
    // A file none of whose matchers can match (each an `expression()` or a body matcher of a node's
    // own text that needs a word the text lacks) has no match and no hit, and is not parsed for
    // them (finding 4722).
    let lower = crate::words::Lowered::default();
    let none_can_match = matchers.0.is_empty()
        && matchers.1.iter().all(|builtin| {
            matches!(builtin, crate::rest::Builtin::Expression(pattern, _)
                if pattern.absent_from(source, &lower))
        });
    let (matches, trivia) = if none_can_match {
        Default::default()
    } else {
        let read = read_text(path, source.into(), matchers, false, false);
        (read.matches, read.comments)
    };
    if !matchers.2.iter().any(|m| m.may_match_in(source, &lower)) {
        return Matched {
            matches,
            comments: trivia,
            ..Matched::default()
        };
    }
    let line_starts = line_starts_of(source);
    let allocator = Allocator::default();
    #[cfg(test)]
    PARSES.with(|parses| parses.set(parses.get() + 1));
    let parsed = json::parse_again(&allocator, source, path);
    let comments = matchers
        .2
        .iter()
        .any(|m| matches!(m, crate::functions::FnMatcher::Comment(_)));
    let (fn_hits, _) = crate::functions::scan(&parsed.program, source, &line_starts, &matchers.2);
    Matched {
        matches,
        comments: trivia,
        fn_hits,
        functions: comments.then(|| {
            crate::functions::collect(
                &parsed.program,
                source,
                &line_starts,
                crate::project::is_declaration_file(path),
                exported_names(&parsed.program, path),
                &matchers.2,
            )
        }),
        callbacks: comments.then(|| {
            crate::functions::callbacks(&parsed.program, source, &line_starts, &matchers.2)
        }),
    }
}

/// The lines (from 1, ascending) that hold code: something on the line is neither blank nor inside
/// `not_code` (the comments and the hashbang), or a token that spans lines (`long_tokens`) covers
/// it. Each line is read up to its first code byte, past the comments in one step, and flagged once,
/// where a set of lines took an insertion per code byte (finding 4720).
fn code_lines(
    source: &str,
    not_code: &[oxc_span::Span],
    line_starts: &[u32],
    long_tokens: &[oxc_span::Span],
) -> Vec<u32> {
    let bytes = source.as_bytes();
    // The spans that are not code, in order and joined where they overlap or touch.
    let mut skips: Vec<(usize, usize)> = not_code
        .iter()
        .map(|span| (span.start as usize, span.end as usize))
        .filter(|&(start, end)| start <= end && end <= bytes.len())
        .collect();
    skips.sort_unstable();
    let mut joined: Vec<(usize, usize)> = Vec::with_capacity(skips.len());
    for (start, end) in skips {
        match joined.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => joined.push((start, end)),
        }
    }
    // A line is `line_starts`' index plus one: `code[line]`.
    let mut code = vec![false; line_starts.len() + 1];
    let mut skip = 0usize;
    for (index, &start) in line_starts.iter().enumerate() {
        let end = line_starts
            .get(index + 1)
            .map_or(bytes.len(), |&next| next as usize - 1);
        let mut at = start as usize;
        while at < end {
            while joined.get(skip).is_some_and(|&(_, to)| to <= at) {
                skip += 1;
            }
            if let Some(&(from, to)) = joined.get(skip)
                && from <= at
            {
                at = to;
                continue;
            }
            if !bytes[at].is_ascii_whitespace() {
                code[index + 1] = true;
                break;
            }
            at += 1;
        }
    }
    for span in long_tokens {
        let first = line_starts.partition_point(|&start| start <= span.start);
        let last = line_starts
            .partition_point(|&start| start <= span.end.saturating_sub(1).max(span.start));
        if let Some(flags) = code.get_mut(first..=last) {
            flags.fill(true);
        }
    }
    code.iter()
        .enumerate()
        .filter(|&(_, &holds)| holds)
        .map(|(line, _)| line as u32)
        .collect()
}

/// Where each line of `source` starts.
fn line_starts_of(source: &str) -> Vec<u32> {
    let mut line_starts = vec![0u32];
    // `match_indices` of a character searches with `memchr`, not byte by byte.
    line_starts.extend(source.match_indices('\n').map(|(i, _)| i as u32 + 1));
    line_starts
}

/// Innermost matches only, per matcher, as eess-ts's broad search keeps them; a matcher's kinds
/// are searched one after the other: all of the first, then the next.
fn innermost(all: Vec<Match>, matchers: &Matchers) -> Vec<Match> {
    let keep: Vec<bool> = all
        .iter()
        .enumerate()
        .map(|(i, m)| {
            !matchers.broad(m.matcher)
                || !all.iter().enumerate().any(|(j, o)| {
                    o.matcher == m.matcher
                        && j != i
                        && o.start >= m.start
                        && o.end <= m.end
                        && !(o.start == m.start && o.end == m.end && j <= i)
                })
        })
        .collect();
    let mut kept: Vec<Match> = all
        .into_iter()
        .zip(keep)
        .filter_map(|(m, keep)| keep.then_some(m))
        .collect();
    kept.sort_by_key(|m| (m.matcher, m.rank));
    kept
}

#[cfg(test)]
thread_local! {
    /// How many semantic models [`read_text`] built on this thread: a read for the matchers alone
    /// builds none (finding 4471).
    static SEMANTIC_MODELS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times a file was parsed on this thread: a file none of whose matchers can match
    /// is parsed for none (finding 4722).
    static PARSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// [`read`], of a file whose text is `source`; `whole: false` reads only what the matchers match
/// (the other facts are left empty), and the module edges where `edges`, and borrows the text
/// where the caller holds it.
fn read_text(
    path: &str,
    source: std::borrow::Cow<'_, str>,
    matchers: &Matchers,
    whole: bool,
    edges: bool,
) -> Facts {
    let line_starts = line_starts_of(&source);
    let allocator = Allocator::default();
    let source_type = json::source_type(path);
    #[cfg(test)]
    PARSES.with(|parses| parses.set(parses.get() + 1));
    let parsed = match json::parse(&allocator, &source, path) {
        Ok(parsed) => parsed,
        // Nothing is said of what is in the file, only that nobody read it: a project's own refuses the
        // project (`project::unread`).
        Err(gave_up) => {
            return Facts {
                gave_up: Some(gave_up),
                source: source.into_owned(),
                ..unread(path)
            };
        }
    };
    // A read for the matchers alone offers nodes and keeps frames: it needs no semantic model, no
    // bindings and no doc comments, which only the other facts read (finding 4471).
    let semantic = whole.then(|| {
        #[cfg(test)]
        SEMANTIC_MODELS.with(|built| built.set(built.get() + 1));
        oxc_semantic::SemanticBuilder::new()
            .build(&parsed.program)
            .semantic
    });
    let unscoped;
    let scoping = match &semantic {
        Some(semantic) => semantic.scoping(),
        None => {
            unscoped = oxc_semantic::Scoping::default();
            &unscoped
        }
    };
    let mut collector = BindingCollector {
        bindings: Bindings::new(),
    };
    if whole {
        collector.visit_program(&parsed.program);
    }
    let bindings = collector.bindings;
    let namespaces = if whole {
        let declared = crate::project::is_declaration_file(path);
        leads::Namespaces::of(&parsed.program, scoping, &line_starts, declared)
    } else {
        leads::Namespaces::none(scoping)
    };
    let mut reader = Reader {
        facts: Facts {
            file: path.to_string(),
            errors: parsed.diagnostics.len(),
            module: is_external_module(
                path,
                &parsed.program,
                !parsed.module_record.import_metas.is_empty(),
                source_type.is_javascript(),
            ),
            ..Facts::default()
        },
        declared: BTreeSet::new(),
        line_starts: &line_starts,
        source: &source,
        matchers,
        frames: Vec::new(),
        catches: Vec::new(),
        scoping,
        namespaces: &namespaces,
        bindings: &bindings,
        class_depth: 0,
        open_class: None,
        property_member: false,
        member_kind: 0,
        member_body: None,
        ambient_class: false,
        exported_class: None,
        documented_at: if whole {
            parsed
                .program
                .comments
                .iter()
                .filter(|c| source[c.span.start as usize..c.span.end as usize].starts_with("/**"))
                .map(|c| c.attached_to)
                .collect()
        } else {
            std::collections::HashSet::new()
        },
        code_regions: Vec::new(),
        named_numbers: Vec::new(),
        region_order: Vec::new(),
        next_region_order: Vec::new(),
        member_label: None,
        long_tokens: Vec::new(),
        decisions: Vec::new(),
        is_module: parsed.module_record.has_module_syntax,
        ambient: 0,
        is_javascript: source_type.is_javascript(),
        comment_matchers: matchers
            .1
            .iter()
            .any(|b| matches!(b, crate::rest::Builtin::Comment(_))),
        broad_builtins: matchers
            .1
            .iter()
            .any(|b| matches!(b, crate::rest::Builtin::Expression(..))),
        whole,
        edges,
    };
    reader.visit_program(&parsed.program);
    let mut jsdoc_named = Vec::new();
    // What the matchers match needs the walk's frames and nothing the passes after it read.
    if whole {
        reader.facts.references = crate::triple_slash::reference_paths(&source);
        reader.facts.type_references = crate::triple_slash::reference_types(&source);
        reader.facts.globals.libraries = crate::triple_slash::reference_libs(&source);
        reader.facts.globals.no_default_lib = crate::triple_slash::no_default_lib(&source);
        if source_type.is_javascript() {
            jsdoc_named = jsdoc::named(&parsed.program, &source);
            if reader.facts.module {
                reader.facts.typedefs = jsdoc::typedefs(&parsed.program, &source)
                    .into_iter()
                    .map(|t| {
                        let line = line_starts.partition_point(|&s| s <= t.at);
                        (t.name, u32::try_from(line).unwrap_or(u32::MAX))
                    })
                    .collect();
            }
            for named in &jsdoc_named {
                if named.import_type.is_some() {
                    let line = line_starts.partition_point(|&s| s <= named.start);
                    reader.facts.edges.push(Edge {
                        kind: "type-expression",
                        specifier: named.specifier.clone(),
                        pos: named.literal,
                        line: u32::try_from(line).unwrap_or(u32::MAX),
                        bound: None,
                        names: Vec::new(),
                        type_only: true,
                        decl_type_only: false,
                        written_mode: jsdoc_mode(named.options.as_deref()),
                    });
                } else {
                    reader
                        .facts
                        .jsdoc_imports
                        .push((named.specifier.clone(), named.literal));
                }
            }
        }
        let frames = std::mem::take(&mut reader.facts.rest.frames);
        reader.facts.rest =
            crate::rest::collect(&parsed.program, &source, &namespaces, &line_starts, path);
        reader.facts.rest.frames = frames;
        let exported: std::collections::HashSet<u32> =
            reader.facts.rest.exported_starts.iter().copied().collect();
        for class in &mut reader.facts.classes {
            class.extra.export_keyword = exported.contains(&class.extra.start);
        }
    }
    let found = Found {
        source: &source,
        line_starts: &line_starts,
        frames: &reader.facts.rest.frames,
        matchers,
    };
    let mut matched = Vec::new();
    if reader.comment_matchers {
        found.comments(&parsed.program.comments, &mut matched);
        reader.facts.comments = crate::ts_kinds::trivia_spans(&parsed.program);
    }
    if reader.broad_builtins {
        found.expressions(path, &parsed.program, &mut matched);
    }
    reader.facts.matches.append(&mut matched);
    if !whole {
        return Facts {
            matches: innermost(std::mem::take(&mut reader.facts.matches), matchers),
            comments: std::mem::take(&mut reader.facts.comments),
            edges: std::mem::take(&mut reader.facts.edges),
            ..Facts::default()
        };
    }
    reader.facts.declared = reader.declared.into_iter().collect();
    let not_code: Vec<oxc_span::Span> = parsed
        .program
        .comments
        .iter()
        .map(|comment| comment.span)
        .chain(
            parsed
                .program
                .hashbang
                .as_ref()
                .map(|hashbang| hashbang.span),
        )
        .collect();
    reader.facts.code_lines = code_lines(&source, &not_code, &line_starts, &reader.long_tokens);
    reader.facts.callbacks =
        crate::functions::callbacks(&parsed.program, &source, &line_starts, &matchers.2);
    (reader.facts.fn_hits, reader.facts.decisions) =
        crate::functions::scan(&parsed.program, &source, &line_starts, &matchers.2);
    for class in &mut reader.facts.classes {
        class.magic.sort_by_key(|m| m.order);
    }
    member_complexity(&mut reader.facts);
    let named = module_tables(
        scoping,
        &line_starts,
        &parsed.program,
        &namespaces,
        &mut reader.facts,
    );
    reader.facts.functions = crate::functions::collect(
        &parsed.program,
        &source,
        &line_starts,
        crate::project::is_declaration_file(path),
        named,
        &matchers.2,
    );
    // What a JSDoc comment's import type and `@import` tag use of their module (finding 5777).
    for named in jsdoc_named {
        let written_mode = jsdoc_mode(named.options.as_deref());
        let members = match named.import_type {
            Some(member) => member.into_iter().collect(),
            None => named.names,
        };
        for member in members {
            reader.facts.type_expression_uses.push(TypeUse {
                specifier: named.specifier.clone(),
                member,
                through: Through::Type,
                written_mode,
            });
        }
    }
    reader.facts.referenced = referenced(scoping, &parsed.program.comments, &source);
    match waivers(&source, path, Some(&parsed)) {
        Ok(read) => reader.facts.waivers = std::sync::Arc::new(read),
        Err(why) => reader.facts.waivers_unread = Some(why),
    }
    reader.facts.matches = innermost(std::mem::take(&mut reader.facts.matches), matchers);
    let mut facts = reader.facts;
    // Outer call first, as a pre-order walk of the compiler's tree lists them.
    facts
        .call_list
        .sort_by_key(|c| (c.start, std::cmp::Reverse(c.end)));
    drop(parsed);
    facts.source = source.into_owned();
    facts
}

/// The names of the declarations `around` keeps, outermost first, up to the innermost top one,
/// joined with `.`: a match's scope; `None` where none is named.
fn scope_of(
    frames: &[crate::rest::FrameSpan],
    around: impl Fn(&crate::rest::FrameSpan) -> bool,
) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for frame in frames.iter().rev().filter(|f| around(f)) {
        if let Some(name) = &frame.name {
            parts.insert(0, name);
        }
        if frame.top {
            break;
        }
    }
    (!parts.is_empty()).then(|| parts.join("."))
}

/// What the built-in comment and `expression()` matchers find, after the walk: they read the
/// walk's frames and nothing the passes after it read.
struct Found<'f> {
    source: &'f str,
    line_starts: &'f [u32],
    frames: &'f [crate::rest::FrameSpan],
    matchers: &'f Matchers,
}

impl Found<'_> {
    fn line(&self, offset: u32) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }

    /// A comment matcher takes each comment once, named by the declarations it lies inside.
    fn comments(&self, comments: &[Comment], out: &mut Vec<Match>) {
        let base = self.matchers.0.len();
        for comment in comments {
            let text = &self.source[comment.span.start as usize..comment.span.end as usize];
            for (index, builtin) in self.matchers.1.iter().enumerate() {
                let crate::rest::Builtin::Comment(test) = builtin else {
                    continue;
                };
                if !test.holds(text) {
                    continue;
                }
                let scope = scope_of(self.frames, |f| {
                    f.start < comment.span.start && comment.span.end <= f.end
                });
                out.push(Match {
                    matcher: base + index,
                    rank: 0,
                    line: self.line(comment.span.start),
                    scope,
                    start: comment.span.start,
                    end: comment.span.end,
                    trivia: true,
                    node: MatchedNode::Own,
                    after_list: None,
                });
            }
        }
    }

    /// An `expression()` matcher takes the innermost of eess-ts's nodes whose text holds: the node
    /// set `functions()` rebuilt, tokens and lists included. Each is named by the declarations
    /// around it, not by one it is itself.
    fn expressions(&self, path: &str, program: &Program, out: &mut Vec<Match>) {
        let source = self.source;
        let base = self.matchers.0.len();
        let (spans, late) = crate::functions::all_spans(program, source);
        let late: std::collections::HashMap<(u32, u32), (u32, u32)> = late.into_iter().collect();
        for (index, builtin) in self.matchers.1.iter().enumerate() {
            let crate::rest::Builtin::Expression(pattern, prune) = builtin else {
                continue;
            };
            // In eess-ts's walk order: a comment leading a list right after the list.
            let mut found: Vec<_> = crate::functions::innermost(&spans, source, pattern, prune)
                .into_iter()
                .map(|span| (span, late.get(&span).copied()))
                .collect();
            found.sort_by_key(|&((start, end), after)| match after {
                Some(list) => (list.0, std::cmp::Reverse(list.1), true),
                None => (start, std::cmp::Reverse(end), false),
            });
            for ((start, end), after_list) in found {
                let doc = documented_at(&program.comments, source, start, end);
                let scope = scope_of(self.frames, |f| match doc {
                    Some(at) => f.start <= at && at < f.end,
                    // A declaration that is nothing but its name (`class C { delta }`) shares its
                    // span with that name; the match is the name, the deepest of the two, and the
                    // declaration is around it.
                    None => {
                        f.start <= start
                            && end <= f.end
                            && (!(f.start == start && f.end == end)
                                || f.name.as_deref() == Some(&source[start as usize..end as usize]))
                    }
                });
                // In a doc comment this engine models a tag, its name and its type, not the nodes
                // inside a type: the matches are the innermost of ts-morph's nodes under this span
                // whose text holds, each a finding (finding 4052), where the file is rebuilt.
                let inner = doc
                    .and_then(|_| {
                        crate::match_identity::innermost_spans(path, source, start, end, &|text| {
                            pattern.within(text)
                        })
                    })
                    .map(|spans| {
                        if spans.is_empty() {
                            (vec![(start, end)], MatchedNode::Unknown)
                        } else {
                            (spans, MatchedNode::Own)
                        }
                    });
                let (spans, node) = inner.unwrap_or((vec![(start, end)], MatchedNode::Own));
                for (start, end) in spans {
                    out.push(Match {
                        matcher: base + index,
                        rank: 0,
                        line: self.line(start),
                        scope: scope.clone(),
                        start,
                        end,
                        trivia: false,
                        node,
                        after_list,
                    });
                }
            }
        }
    }
}

/// Where the declaration a doc comment holding `start..end` documents begins, past `export`,
/// `default` and `declare`: a doc comment is a node of the declaration it documents, which begins
/// after it. `None` where no doc comment holds the span.
fn documented_at(comments: &[Comment], source: &str, start: u32, end: u32) -> Option<u32> {
    comments
        .get(comments.partition_point(|c| c.span.end < end))
        .filter(|c| {
            c.span.start <= start
                && end <= c.span.end
                && source[c.span.start as usize..].starts_with("/**")
        })
        .map(|c| {
            let mut at = c.attached_to as usize;
            while let Some(word) = ["export", "default", "declare"]
                .iter()
                .find(|w| source[at..].starts_with(**w))
            {
                at += word.len();
                at += source[at..].len() - source[at..].trim_start().len();
            }
            at as u32
        })
}

/// `cyclomaticComplexity(member.getBody())`: 1 + the decisions strictly below the body. A
/// parameter's default is not in the body; a body that is itself a decision is not below itself.
fn member_complexity(facts: &mut Facts) {
    let decisions = &facts.decisions;
    for class in &mut facts.classes {
        for member in &mut class.members {
            member.complexity = match member.body {
                None => 1,
                Some((start, end)) => {
                    let from = decisions.partition_point(|d| d.0 < start);
                    1 + decisions[from..]
                        .iter()
                        .take_while(|d| d.0 < end)
                        .filter(|d| d.1 <= end && !(d.0 == start && d.1 == end))
                        .count() as u32
                }
            };
        }
    }
}

/// The symbols referred to: one something resolves to, one declared more than once (each overload
/// names the others), or one a doc comment links to (`{@link name}`), ascending.
fn referenced(scoping: &oxc_semantic::Scoping, comments: &[Comment], source: &str) -> Vec<u32> {
    let mut referenced: std::collections::BTreeSet<u32> = scoping
        .symbol_ids()
        .filter(|symbol| {
            !scoping.get_resolved_reference_ids(*symbol).is_empty()
                || !scoping.symbol_redeclarations(*symbol).is_empty()
        })
        .map(symbol_number)
        .collect();
    let root = scoping.root_scope_id();
    let top_level: std::collections::HashMap<&str, u32> = scoping
        .symbol_ids()
        .filter(|symbol| scoping.symbol_scope_id(*symbol) == root)
        .map(|symbol| (scoping.symbol_name(symbol), symbol_number(symbol)))
        .collect();
    for comment in comments {
        let text = &source[comment.span.start as usize..comment.span.end as usize];
        if !text.starts_with("/**") {
            continue;
        }
        for (at, _) in text.match_indices("{@link") {
            let rest = text[at + 6..]
                .trim_start_matches("code")
                .trim_start_matches("plain")
                .trim_start();
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$')
                .collect();
            if let Some(symbol) = top_level.get(name.as_str()) {
                referenced.insert(*symbol);
            }
        }
    }
    referenced.into_iter().collect()
}

#[cfg(test)]
mod tests;
