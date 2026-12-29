//! A whole source file as ts-morph walks it (`sourceFile.getDescendants()`), each node with its
//! full start, its start, its end and its parent, and what `getElementName`
//! (`core/violation.ts`) names a node by: what a baseline knows a body match by (finding 3925).
//!
//! The statements a function body cannot hold are rebuilt here (imports, exports, `declare`,
//! modules); everything else is the body rebuild's. A construct neither rebuilds declines the file
//! by its reason, and the identity it would have named is not given.

use super::*;

/// One node of the walk: TypeScript's kind, `getFullStart()` (`pos`), `getStart()`, `getEnd()`,
/// and the node `getParent()` returns (a syntax list is skipped, as the compiler's parent is).
#[derive(Clone, Debug, PartialEq)]
pub struct TreeNode {
    pub kind: &'static str,
    pub pos: u32,
    pub start: u32,
    pub end: u32,
    pub parent: Option<usize>,
}

/// The file's nodes in walk order: the `SourceFile` first, then its descendants.
pub struct Tree {
    source: String,
    pub nodes: Vec<TreeNode>,
    /// Each node's place among its walk parent's children: who walks it (syntax lists included).
    walk_parent: Vec<Option<usize>>,
    /// The comments, for the ranges the compiler reads around a node.
    comments: Vec<(u32, u32)>,
    shebang_end: u32,
}

/// The file's walk, or why this engine does not rebuild it. A `.json` file of several values is
/// walked as TypeScript reads it, one array of them (finding 5859, fixed in the native release:
/// ts-morph's `getChildren()` of that array fails TypeScript's assertion in stock 8595143); its
/// walk order is the one the array's brackets, were they written, would give.
pub fn file_tree(path: &str, source: &str) -> Result<Tree, String> {
    let allocator = Allocator::default();
    let source_type = crate::reader::json::source_type(path);
    // A `.json` file TypeScript reads otherwise than it is written is walked in the text as
    // TypeScript reads it, then moved back to the file's offsets (finding 5860).
    let recovery = crate::reader::json::parse_recovered(&allocator, source, path);
    let plain;
    let (parsed, text) = match &recovery {
        Some(r) => (&r.parsed, r.text),
        None => {
            plain = crate::reader::json::parse(&allocator, source, path)
                .map_err(|_| super::DOES_NOT_PARSE.to_string())?;
            (&plain, source)
        }
    };
    if !parsed.diagnostics.is_empty() {
        return Err(super::DOES_NOT_PARSE.to_string());
    }
    let (comments, shebang_end) = trivia_spans(&parsed.program);
    let len = text.len() as u32;
    let mut e = Emitter::new(text, &comments);
    e.jsx = source_type.is_jsx();
    e.frames.push(Frame {
        cursor: 0,
        at: usize::MAX,
        comments: Vec::new(),
    });
    e.open("SourceFile", 0);
    let program = &parsed.program;
    let mut children: Vec<(u32, u32)> = program
        .directives
        .iter()
        .map(|d| (d.span.start, d.span.end))
        .collect();
    children.extend(
        program
            .body
            .iter()
            .map(|s| (statement_start(s), s.span().end)),
    );
    e.open_container_list(0, &children);
    for d in &program.directives {
        let (start, end) = (d.span.start, d.span.end);
        e.open_documented("ExpressionStatement", start, end, Docs::Leading);
        e.leaf(
            "StringLiteral",
            d.expression.span.start,
            d.expression.span.end,
        );
        e.close(d.span.end);
    }
    for s in &program.body {
        e.top_statement(s);
    }
    e.close(len);
    e.leaf("EndOfFileToken", len, len);
    // The JSDoc TypeScript hangs on the end-of-file token (`withJSDoc` in `parseSourceFileWorker`):
    // the token's children, after it (finding 4343).
    e.docs(len, len, Docs::Leading);
    e.close(len);
    if let Some(reason) = e.err {
        return Err(reason);
    }
    let items = std::mem::take(&mut e.out);
    let kept = comments.clone();
    let tree = Tree::new(text, &e, items, kept, shebang_end);
    Ok(match &recovery {
        Some(r) => tree.moved_back(source, r),
        None => tree,
    })
}

/// The comments of a file in order, a shebang first as one (it is trivia to the compiler, as a
/// comment is), and where the shebang ends.
pub fn trivia_spans(program: &Program) -> (Vec<(u32, u32)>, u32) {
    let shebang_end = program.hashbang.as_ref().map_or(0, |h| h.span.end);
    let mut comments: Vec<(u32, u32)> = program
        .comments
        .iter()
        .map(|c| (c.span.start, c.span.end))
        .collect();
    if shebang_end > 0 {
        comments.insert(0, (0, shebang_end));
    }
    (comments, shebang_end)
}

/// Where a statement starts as TypeScript reads it: an exported class's decorators written before
/// `export` are its own (`@a export class C {}` is a class whose modifiers are `@a export`), where
/// oxc starts the export at `export` (finding 4414).
fn statement_start(s: &Statement) -> u32 {
    let class = match s {
        Statement::ExportDeclaration(d) => match &d.declaration {
            Declaration::ClassDeclaration(c) => Some(&**c),
            _ => None,
        },
        Statement::ExportDefaultDeclaration(d) => match &d.declaration {
            ExportDefaultDeclarationKind::ClassDeclaration(c) => Some(&**c),
            _ => None,
        },
        _ => None,
    };
    let start = s.span().start;
    class
        .and_then(|c| c.decorators.iter().map(|d| d.span.start).min())
        .map_or(start, |d| d.min(start))
}

impl Emitter<'_, '_> {
    /// A statement of a file or a module block: what only those hold, else a body's statement.
    pub(super) fn top_statement(&mut self, s: &Statement) {
        if self.err.is_some() {
            return;
        }
        let (start, end) = (statement_start(s), s.span().end);
        match s {
            Statement::ImportDeclaration(d) => self.import(d),
            Statement::ExportDeclaration(d) => self.declaration(&d.declaration, start, end),
            Statement::ExportNamedDeclaration(d) => {
                self.open_documented("ExportDeclaration", start, end, Docs::Leading);
                self.named_exports(&d.specifiers, end);
                self.close(end);
            }
            Statement::ExportFromDeclaration(d) => {
                self.open_documented("ExportDeclaration", start, end, Docs::Leading);
                self.named_exports(&d.specifiers, d.source.span.start);
                self.leaf("StringLiteral", d.source.span.start, d.source.span.end);
                if let Some(w) = &d.with_clause {
                    self.import_attributes(w, d.source.span.end);
                }
                self.close(end);
            }
            Statement::ExportAllDeclaration(d) => {
                self.open_documented("ExportDeclaration", start, end, Docs::Leading);
                if let Some(name) = &d.exported {
                    let star = self.find(start, "AsteriskToken");
                    self.open("NamespaceExport", star);
                    self.export_name(name);
                    self.close(name.span().end);
                }
                self.leaf("StringLiteral", d.source.span.start, d.source.span.end);
                if let Some(w) = &d.with_clause {
                    self.import_attributes(w, d.source.span.end);
                }
                self.close(end);
            }
            Statement::ExportDefaultDeclaration(d) => match &d.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                    self.function_declaration(f, start, end)
                }
                ExportDefaultDeclarationKind::ClassDeclaration(c) => {
                    self.class_at("ClassDeclaration", c, start)
                }
                ExportDefaultDeclarationKind::TSInterfaceDeclaration(i) => {
                    self.interface_at(i, start, end)
                }
                other => match other.as_expression() {
                    Some(x) => {
                        self.open_documented("ExportAssignment", start, end, Docs::Leading);
                        self.expression(x);
                        self.close(end);
                    }
                    None => self.fail("an export default this engine does not rebuild"),
                },
            },
            Statement::TSExportAssignment(a) => {
                self.open_documented("ExportAssignment", start, end, Docs::Leading);
                self.expression(&a.expression);
                self.close(end);
            }
            Statement::TSNamespaceExportDeclaration(n) => {
                self.open_documented("NamespaceExportDeclaration", start, end, Docs::Leading);
                self.leaf("Identifier", n.id.span.start, n.id.span.end);
                self.close(end);
            }
            Statement::VariableDeclaration(v) if v.declare => {
                self.variable_statement(v, start, end)
            }
            Statement::FunctionDeclaration(f) => self.function_declaration(f, start, end),
            Statement::ClassDeclaration(c) => self.class_at("ClassDeclaration", c, start),
            Statement::TSExternalModuleDeclaration(_)
            | Statement::TSNamespaceDeclaration(_)
            | Statement::TSGlobalDeclaration(_)
            | Statement::TSImportEqualsDeclaration(_) => {
                if let Some(d) = s.as_declaration() {
                    self.declaration(d, start, end);
                }
            }
            _ => self.statement(s),
        }
    }

    /// A declaration whose modifiers start at `start` (an `export` before it, or its own).
    fn declaration(&mut self, d: &Declaration, start: u32, end: u32) {
        match d {
            Declaration::VariableDeclaration(v) => self.variable_statement(v, start, end),
            Declaration::FunctionDeclaration(f) => self.function_declaration(f, start, end),
            Declaration::ClassDeclaration(c) => self.class_at("ClassDeclaration", c, start),
            Declaration::TSTypeAliasDeclaration(t) => self.type_alias_at(t, start, end),
            Declaration::TSInterfaceDeclaration(i) => self.interface_at(i, start, end),
            Declaration::TSEnumDeclaration(en) => self.enum_at(en, start, end),
            Declaration::TSExternalModuleDeclaration(m) => {
                self.open_documented("ModuleDeclaration", start, end, Docs::Leading);
                let keyword = self.find_after_modifiers(start, "ModuleKeyword");
                self.modifiers(start, &[], keyword);
                self.leaf("StringLiteral", m.id.span.start, m.id.span.end);
                if let Some(body) = &m.body {
                    self.module_block(body);
                }
                self.close(end);
            }
            Declaration::TSNamespaceDeclaration(n) => {
                let keyword = match n.kind {
                    TSNamespaceDeclarationKind::Module => "ModuleKeyword",
                    TSNamespaceDeclarationKind::Namespace => "NamespaceKeyword",
                };
                self.open_documented("ModuleDeclaration", start, end, Docs::Leading);
                let at = self.find_after_modifiers(start, keyword);
                self.modifiers(start, &[], at);
                self.leaf("Identifier", n.id.span.start, n.id.span.end);
                self.namespace_body(&n.body);
                self.close(end);
            }
            Declaration::TSGlobalDeclaration(g) => {
                self.open_documented("ModuleDeclaration", start, end, Docs::Leading);
                self.modifiers(start, &[], g.global_span.start);
                self.leaf("Identifier", g.global_span.start, g.global_span.end);
                self.module_block(&g.body);
                self.close(end);
            }
            Declaration::TSImportEqualsDeclaration(i) => {
                self.open_documented("ImportEqualsDeclaration", start, end, Docs::Leading);
                let keyword = self.find_after_modifiers(start, "ImportKeyword");
                self.modifiers(start, &[], keyword);
                self.leaf("Identifier", i.id.span.start, i.id.span.end);
                match &i.module_reference {
                    TSModuleReference::ExternalModuleReference(r) => {
                        let require = self.find(i.id.span.end, "RequireKeyword");
                        self.open("ExternalModuleReference", require);
                        self.leaf(
                            "StringLiteral",
                            r.expression.span.start,
                            r.expression.span.end,
                        );
                        self.close(r.span.end);
                    }
                    TSModuleReference::IdentifierReference(r) => {
                        self.leaf("Identifier", r.span.start, r.span.end)
                    }
                    TSModuleReference::QualifiedName(q) => self.qualified_name(q),
                }
                self.close(end);
            }
        }
    }

    /// `[modifiers] const|let|var <declarations>`, the list opening at its keyword.
    fn variable_statement(&mut self, v: &VariableDeclaration, start: u32, end: u32) {
        self.open_documented("VariableStatement", start, end, Docs::Leading);
        let keyword = match v.kind {
            VariableDeclarationKind::Const => "ConstKeyword",
            VariableDeclarationKind::Let => "LetKeyword",
            VariableDeclarationKind::Var => "VarKeyword",
            VariableDeclarationKind::Using => "UsingKeyword",
            VariableDeclarationKind::AwaitUsing => "AwaitKeyword",
        };
        // `const` is a modifier only before `enum`: here it starts the list.
        let at = self.find_after_modifiers(start, keyword);
        self.modifiers(start, &[], at);
        self.declaration_list_at(v, at);
        self.close(end);
    }

    /// The first token of `kind` after the modifier keywords from `start`.
    fn find_after_modifiers(&mut self, start: u32, kind: &str) -> u32 {
        let mut at = start;
        for _ in 0..16 {
            match self.token(at) {
                Ok((k, s, _)) if k == kind => return s,
                Ok((_, _, e)) => at = e,
                Err(reason) => {
                    self.fail(reason);
                    return at;
                }
            }
        }
        self.fail(format!("no {kind} after the modifiers at byte {start}"));
        at
    }

    /// `[modifiers] function [*] name(…)…[ { … }]`.
    fn function_declaration(&mut self, f: &Function, start: u32, end: u32) {
        self.open_documented("FunctionDeclaration", start, end, Docs::Leading);
        let keyword = self.find_after_modifiers(start, "FunctionKeyword");
        self.modifiers(start, &[], keyword);
        if let Some(id) = &f.id {
            self.leaf("Identifier", id.span.start, id.span.end);
        }
        self.signature(
            f.type_parameters.as_deref(),
            f.this_param.as_deref(),
            &f.params,
            f.return_type.as_deref(),
        );
        if let Some(body) = &f.body {
            self.function_body(body);
        }
        self.close(end);
    }

    /// What follows a namespace's name: its block, or the next name of a dotted one (`namespace
    /// A.B {}`), which TypeScript reads as a declaration inside the first, with no keyword and no
    /// JSDoc of its own, starting at its name.
    fn namespace_body(&mut self, body: &TSNamespaceDeclarationBody) {
        match body {
            TSNamespaceDeclarationBody::TSModuleBlock(block) => self.module_block(block),
            TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) => {
                self.open("ModuleDeclaration", inner.id.span.start);
                self.leaf("Identifier", inner.id.span.start, inner.id.span.end);
                self.namespace_body(&inner.body);
                self.close(inner.span.end);
            }
        }
    }

    /// `A.B.C` where TypeScript reads an entity name (`import x = A.B.C`).
    fn qualified_name(&mut self, q: &TSQualifiedName) {
        self.open("QualifiedName", q.span.start);
        self.type_name(&q.left);
        self.leaf("Identifier", q.right.span.start, q.right.span.end);
        self.close(q.span.end);
    }

    /// `with { type: "json" }` (or `assert { … }`) after the module specifier ending at `after`:
    /// TypeScript's `ImportAttributes`, from its keyword (oxc's clause starts at the brace), its
    /// entries in a list, each an `ImportAttribute` of a name and a string.
    fn import_attributes(&mut self, w: &WithClause, after: u32) {
        let (start, end) = (self.skip_trivia(after), w.span.end);
        self.open("ImportAttributes", start);
        let open = self.find(start, "OpenBraceToken");
        self.leaf("OpenBraceToken", open, open + 1);
        if let Some(first) = w.with_entries.first() {
            self.open("SyntaxList", first.span.start);
            for a in &w.with_entries {
                self.open("ImportAttribute", a.span.start);
                match &a.key {
                    ImportAttributeKey::Identifier(i) => {
                        self.leaf("Identifier", i.span.start, i.span.end)
                    }
                    ImportAttributeKey::StringLiteral(l) => {
                        self.leaf("StringLiteral", l.span.start, l.span.end)
                    }
                }
                self.leaf("StringLiteral", a.value.span.start, a.value.span.end);
                self.close(a.span.end);
            }
            let list_end =
                self.list_end_after(w.with_entries.last().map_or(open + 1, |a| a.span.end));
            self.close(list_end);
        } else {
            self.open("SyntaxList", open + 1);
            self.close(open + 1);
        }
        self.leaf("CloseBraceToken", end - 1, end);
        self.close(end);
    }

    /// A module's block: `{`, its statements, `}`.
    fn module_block(&mut self, b: &TSModuleBlock) {
        let (start, end) = (b.span.start, b.span.end);
        self.open("ModuleBlock", start);
        self.leaf("OpenBraceToken", start, start + 1);
        let mut children: Vec<(u32, u32)> = b
            .directives
            .iter()
            .map(|d| (d.span.start, d.span.end))
            .collect();
        children.extend(b.body.iter().map(|s| (statement_start(s), s.span().end)));
        self.open_container_list(start + 1, &children);
        if !b.directives.is_empty() {
            self.fail("a directive in a module block");
        }
        for s in &b.body {
            self.top_statement(s);
        }
        self.close(end - 1);
        self.leaf("CloseBraceToken", end - 1, end);
        self.close(end);
    }

    /// `import …`: the clause (a default name, then `{ … }` or `* as name`), the module.
    fn import(&mut self, d: &ImportDeclaration) {
        let (start, end) = (d.span.start, d.span.end);
        self.open_documented("ImportDeclaration", start, end, Docs::Leading);
        if d.phase.is_some() {
            self.fail("an import phase");
        }
        if let Some(specifiers) = &d.specifiers {
            let after_import = self.find(start, "ImportKeyword") + 6;
            let clause_start = self.skip_trivia(after_import);
            let named: Vec<&ImportSpecifier> = specifiers
                .iter()
                .filter_map(|s| match s {
                    ImportDeclarationSpecifier::ImportSpecifier(x) => Some(&**x),
                    _ => None,
                })
                .collect();
            let braces =
                self.source[clause_start as usize..d.source.span.start as usize].contains('{');
            let default_end = specifiers.iter().find_map(|s| match s {
                ImportDeclarationSpecifier::ImportDefaultSpecifier(x) => Some(x.span.end),
                _ => None,
            });
            let open =
                braces.then(|| self.find(default_end.unwrap_or(clause_start), "OpenBraceToken"));
            let close = open.map(|open| {
                let from = named.last().map_or(open + 1, |x| x.span.end);
                self.find(from, "CloseBraceToken")
            });
            let clause_end = close.map_or_else(
                || specifiers.last().map_or(clause_start, |s| s.span().end),
                |b| b + 1,
            );
            self.open("ImportClause", clause_start);
            for s in specifiers.iter() {
                match s {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(x) => {
                        self.leaf("Identifier", x.local.span.start, x.local.span.end)
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(x) => {
                        self.open("NamespaceImport", x.span.start);
                        self.leaf("Identifier", x.local.span.start, x.local.span.end);
                        self.close(x.span.end);
                    }
                    ImportDeclarationSpecifier::ImportSpecifier(_) => {}
                }
            }
            if let (Some(open), Some(close)) = (open, close) {
                self.open("NamedImports", open);
                self.leaf("OpenBraceToken", open, open + 1);
                if let Some(first) = named.first() {
                    self.open("SyntaxList", first.span.start);
                    for x in &named {
                        self.open("ImportSpecifier", x.span.start);
                        if x.imported.span() != x.local.span {
                            self.export_name(&x.imported);
                        }
                        self.leaf("Identifier", x.local.span.start, x.local.span.end);
                        self.close(x.span.end);
                    }
                    let list_end = self.list_end_after(named.last().map_or(open, |x| x.span.end));
                    self.close(list_end);
                } else {
                    self.open("SyntaxList", open + 1);
                    self.close(open + 1);
                }
                self.leaf("CloseBraceToken", close, close + 1);
                self.close(close + 1);
            }
            self.close(clause_end);
        }
        self.leaf("StringLiteral", d.source.span.start, d.source.span.end);
        if let Some(w) = &d.with_clause {
            self.import_attributes(w, d.source.span.end);
        }
        self.close(end);
    }

    /// The end of a comma list: its last element, or the comma after it.
    fn list_end_after(&self, last: u32) -> u32 {
        let next = self.skip_trivia(last);
        if self.byte(next) == b',' {
            next + 1
        } else {
            last
        }
    }

    /// `{ a, b as c }` of an export, ending before `stop`.
    fn named_exports(&mut self, specifiers: &[ExportSpecifier], stop: u32) {
        let from = self.frames.last().map_or(0, |f| f.cursor);
        let open = self.find(from, "OpenBraceToken");
        let close = {
            let last = specifiers.last().map_or(open + 1, |s| s.span.end);
            self.find(last, "CloseBraceToken")
        };
        if close >= stop {
            self.fail("an export list past its module");
            return;
        }
        self.open("NamedExports", open);
        self.leaf("OpenBraceToken", open, open + 1);
        if let Some(first) = specifiers.first() {
            self.open("SyntaxList", first.span.start);
            for x in specifiers {
                // `parseExportSpecifier` attaches its JSDoc, read as a parameter's is
                // (`getJSDocCommentRanges`: trailing ranges, then leading ones).
                self.open_documented(
                    "ExportSpecifier",
                    x.span.start,
                    x.span.end,
                    Docs::TrailingAndLeading,
                );
                if x.local.span() != x.exported.span() {
                    self.export_name(&x.local);
                }
                self.export_name(&x.exported);
                self.close(x.span.end);
            }
            let list_end = self.list_end_after(specifiers.last().map_or(open, |x| x.span.end));
            self.close(list_end);
        } else {
            self.open("SyntaxList", open + 1);
            self.close(open + 1);
        }
        self.leaf("CloseBraceToken", close, close + 1);
        self.close(close + 1);
    }

    fn export_name(&mut self, name: &ModuleExportName) {
        let span = name.span();
        let kind = match name {
            ModuleExportName::StringLiteral(_) => "StringLiteral",
            _ => "Identifier",
        };
        self.leaf(kind, span.start, span.end);
    }
}

/// A token: a leaf of the walk, never a parent.
fn is_token(kind: &str) -> bool {
    kind.ends_with("Token")
        || kind.ends_with("Keyword")
        || kind.ends_with("Trivia")
        || matches!(
            kind,
            "Identifier"
                | "PrivateIdentifier"
                | "StringLiteral"
                | "NumericLiteral"
                | "BigIntLiteral"
                | "RegularExpressionLiteral"
                | "NoSubstitutionTemplateLiteral"
                | "TemplateHead"
                | "TemplateMiddle"
                | "TemplateTail"
                | "JsxText"
                | "JsxTextAllWhiteSpaces"
        )
}

/// Kinds `getNodeName` names by their name (`core/violation.ts`).
const NAMED: [&str; 10] = [
    "ClassDeclaration",
    "FunctionDeclaration",
    "InterfaceDeclaration",
    "TypeAliasDeclaration",
    "EnumDeclaration",
    "MethodDeclaration",
    "GetAccessor",
    "SetAccessor",
    "PropertyDeclaration",
    "VariableDeclaration",
];

/// The kinds a declaration's name node can be.
const NAME_KINDS: [&str; 8] = [
    "Identifier",
    "PrivateIdentifier",
    "StringLiteral",
    "NumericLiteral",
    "BigIntLiteral",
    "ComputedPropertyName",
    "ObjectBindingPattern",
    "ArrayBindingPattern",
];

/// `isTopLevelDeclaration`: where the walk out of a node stops.
const TOP: [&str; 5] = [
    "ClassDeclaration",
    "InterfaceDeclaration",
    "TypeAliasDeclaration",
    "EnumDeclaration",
    "FunctionDeclaration",
];

impl Tree {
    fn new(
        source: &str,
        e: &Emitter,
        items: Vec<Item>,
        comments: Vec<(u32, u32)>,
        shebang_end: u32,
    ) -> Self {
        let mut nodes: Vec<TreeNode> = Vec::with_capacity(items.len());
        // JSX text is content, not trivia: a list ending with it ends where it does.
        let jsx_text_ends: std::collections::HashSet<u32> = items
            .iter()
            .filter(|i| i.0 == "JsxText" || i.0 == "JsxTextAllWhiteSpaces")
            .map(|i| i.2)
            .collect();
        // The JSDoc comment being walked, and the type expression in it: the JSDoc parser starts a
        // node where its first character is, and the type parser inside `{…}` where the token
        // before it ends, never before the `{`.
        let (mut doc, mut type_expression) = ((0u32, 0u32), (0u32, 0u32));
        // The end of the last JSX text walked: no node's trivia runs back over it.
        let mut text_end = 0u32;
        // Where a line's leading `*` in a JSDoc type is a token of the walk.
        let asterisks: std::collections::HashSet<u32> = items
            .iter()
            .filter(|i| i.0 == "AsteriskToken")
            .map(|i| i.1)
            .collect();
        // Where one is a type of its own (`*`, any type), which no node after it holds; and where a
        // module's path ends, whose last line break is its own and nothing's trivia.
        let ends_of = |kind: &str| -> std::collections::HashSet<u32> {
            items.iter().filter(|i| i.0 == kind).map(|i| i.2).collect()
        };
        let (any_types, paths) = (ends_of("JSDocAllType"), ends_of("JSDocNamepathType"));
        let none = |_: u32| false;
        // Whether a line's `*` was passed over before the token at `start` (`hasPrecedingJSDocLeadingAsterisks`).
        let skips_asterisk = |start: u32| {
            let at = e.pos_before(start);
            e.doc_asterisk_ends_at(at) && !any_types.contains(&at)
        };
        for (kind, start, end) in items {
            let pos_before = |at: u32| {
                let pos = e.pos_before(at);
                if pos < text_end && text_end <= at {
                    text_end
                } else {
                    pos
                }
            };
            let inside = |r: (u32, u32)| r.0 <= start && end <= r.1 && r.0 < r.1;
            if kind == "JSDoc" {
                doc = (start, end);
            } else if kind == "JSDocTypeExpression" && e.typed.contains(&(start, end)) {
                // A nested `@param` literal is no type written in braces: its tags are JSDoc's.
                type_expression = (start, end);
            } else if kind == "TypeParameter" && inside(doc) {
                let default = e.typed.iter().find(|d| start <= d.0 && d.1 <= end);
                type_expression = default.copied().unwrap_or(type_expression);
            } else if inside(doc)
                && matches!(
                    kind,
                    "ImportClause" | "ImportAttributes" | "ExpressionWithTypeArguments"
                )
            {
                // The class of an `@extends` or `@implements` tag, and what an `@import` names, are
                // read by TypeScript's own parser too.
                let clause = e.typed.iter().find(|d| d.0 <= start && end <= d.1);
                type_expression = clause.copied().unwrap_or((start, end));
            }
            let typed = inside(type_expression) && kind != "JSDocTypeExpression";
            let (pos, start, end) = if kind == "SourceFile" {
                (0, e.skip_trivia(0).min(end), end)
            } else if typed && kind == "SyntaxList" {
                // A list in a JSDoc type starts with the trivia of its first token, a line's leading
                // `*` in it, and ends where the parser read that it does.
                let pos = if paths.contains(&start) {
                    start
                } else {
                    e.pos_before_doc(start, &none).max(type_expression.0)
                };
                let first = if pos == end {
                    pos
                } else {
                    e.skip_doc_trivia(pos).min(end)
                };
                (pos, first, end)
            } else if typed {
                // The type parser's full start (finding 4413): back over spaces and a line's
                // leading `*`, never before the `{`. A token stops after a `*` the walk gives as
                // a token; a node starts before it (the `*` is its first child); an identifier
                // right after such a `*` starts where it stands, and so does a name of the class.
                let pos = if (kind == "Identifier"
                    && (skips_asterisk(start) || e.full_starts.contains(&(start, start))))
                    || paths.contains(&start)
                {
                    start
                } else if is_token(kind) {
                    e.pos_before_doc(start, &|at| asterisks.contains(&at))
                        .max(type_expression.0)
                } else {
                    e.pos_before_doc(start, &|at| any_types.contains(&(at + 1)))
                        .max(type_expression.0)
                };
                // `getStart()` passes over one `*` a line starts with, whatever its first child is,
                // but for JSDoc's own nodes (`isJSDocNode`); a node of no width starts where it is.
                let start = if kind.starts_with("JSDoc") {
                    e.skip_spaces(pos, end)
                } else if is_token(kind) || kind == "Identifier" || start == end {
                    start
                } else {
                    e.skip_doc_trivia(pos).min(end)
                };
                (pos, start, end)
            } else if kind.starts_with("JSDoc") || (inside(doc) && !inside(type_expression)) {
                // `getStart()` of a JSDoc node skips the spaces it starts with: all of them, where
                // it is nothing else (the text between two links).
                // A comment's text can end before it starts, where its tag's first tag stands.
                let first = if kind == "TypeParameter" {
                    e.skip_doc_trivia(start).min(end)
                } else {
                    e.skip_spaces(start, if end < start { u32::MAX } else { end })
                };
                (start, first, end)
            } else if matches!(kind, "SingleLineCommentTrivia" | "MultiLineCommentTrivia") {
                let full = e
                    .full_starts
                    .iter()
                    .find(|(s, _)| *s == start)
                    .map_or_else(|| e.pos_before(start), |(_, f)| *f);
                (full, start, end)
            } else if kind == "SyntaxList" {
                // A list starts where its first element's trivia does and ends where its last
                // element (or the comma after it) does; an empty one is where it would start.
                let pos = e.pos_before(start);
                let end = if jsx_text_ends.contains(&end) {
                    end
                } else {
                    e.pos_before(end).max(pos)
                };
                let first = if pos == end {
                    pos
                } else {
                    e.skip_trivia(pos).min(end)
                };
                (pos, first, end)
            } else if kind == "JsxText" {
                // Text in JSX is content: it starts where it does, and its first character that
                // is not a space is where `getStart()` puts it.
                let first = (start..end)
                    .find(|&at| !is_js_whitespace(e.byte(at) as char))
                    .unwrap_or(end);
                text_end = end;
                (start, first, end)
            } else if is_token(kind) || start == end {
                (pos_before(start), start, end)
            } else {
                // A node's first token, past the trivia (a JSDoc comment included).
                let pos = pos_before(start);
                (pos, e.skip_trivia(pos).clamp(start.min(end), end), end)
            };
            nodes.push(TreeNode {
                kind,
                pos,
                start,
                end,
                parent: None,
            });
        }
        // Each node's walk parent: the last node before it whose full span holds it.
        let mut walk_parent: Vec<Option<usize>> = vec![None; nodes.len()];
        let mut stack: Vec<usize> = Vec::new();
        // A node with no width is placed by the node it was opened in: by position it lies at the
        // edge of two. So is a comment node a list holds past its own end: ts-morph's comment
        // parser reads a case clause's statements on to the next clause (`getContainerChildren`).
        let opened_in: std::collections::HashMap<usize, usize> =
            e.opened_in.iter().copied().collect();
        let placed: std::collections::HashMap<usize, usize> = e.placed.iter().copied().collect();
        for i in 0..nodes.len() {
            let comment = matches!(
                nodes[i].kind,
                "SingleLineCommentTrivia" | "MultiLineCommentTrivia"
            );
            let edge = |parent: &&usize| {
                **parent < i
                    && (nodes[i].pos == nodes[i].end
                        || (comment && nodes[i].end > nodes[**parent].end))
            };
            if let Some(&parent) = placed.get(&i).or(opened_in.get(&i).filter(edge)) {
                while stack.last().is_some_and(|&top| top != parent) {
                    stack.pop();
                }
                walk_parent[i] = stack.last().copied();
                stack.push(i);
                continue;
            }
            while let Some(&top) = stack.last() {
                let (t, n) = (&nodes[top], &nodes[i]);
                // A node with no width at another's end comes after it. Of the tokens, only the
                // end-of-file token holds nodes: its JSDoc.
                let holds = t.pos <= n.pos
                    && n.end <= t.end
                    && (n.pos < n.end || n.pos < t.end)
                    && (!is_token(t.kind) || t.kind == "EndOfFileToken");
                if holds {
                    break;
                }
                stack.pop();
            }
            walk_parent[i] = stack.last().copied();
            stack.push(i);
        }
        // A list's `getStart()` is its first child's (`getTokenPosOfNode`): a line's leading `*` before
        // a union's first `|`, or the place of a hole (`[, second]`). ts-morph's comment nodes are none
        // of the compiler's children.
        for i in 1..nodes.len() {
            if walk_parent[i] == Some(i - 1)
                && nodes[i - 1].kind == "SyntaxList"
                && !nodes[i].kind.ends_with("CommentTrivia")
            {
                nodes[i - 1].start = nodes[i].start;
            }
        }
        for i in 0..nodes.len() {
            let mut up = walk_parent[i];
            while let Some(p) = up {
                if nodes[p].kind != "SyntaxList" {
                    break;
                }
                up = walk_parent[p];
            }
            nodes[i].parent = up;
        }
        Tree {
            source: source.to_string(),
            nodes,
            walk_parent,
            comments,
            shebang_end,
        }
    }

    /// The walk of a `.json` file's recovered text (`json::Recovery`) at the file's own offsets:
    /// the tokens TypeScript found missing left out (a missing name stays, of no width), every
    /// other offset moved back, and a full start right after a missing token where the token
    /// before it ends, as TypeScript's `getTokenFullStart()` puts it (finding 5860).
    fn moved_back(self, source: &str, recovery: &crate::reader::json::Recovery) -> Tree {
        let comments: Vec<(u32, u32)> = self
            .comments
            .iter()
            .map(|&(start, end)| (recovery.original(start), recovery.original(end)))
            .collect();
        let mut moved = Tree {
            source: source.to_string(),
            nodes: Vec::with_capacity(self.nodes.len()),
            walk_parent: Vec::with_capacity(self.nodes.len()),
            comments,
            shebang_end: 0,
        };
        // A missing name or template tail is a node of no width (`createMissingNode`).
        let missing = |n: &TreeNode| {
            is_token(n.kind)
                && !matches!(n.kind, "Identifier" | "TemplateTail")
                && recovery.inserted(n.start)
        };
        // Each kept node's index in the walk moved back; a missing token is never a parent.
        let mut index: Vec<Option<usize>> = vec![None; self.nodes.len()];
        let mut kept = 0;
        // A property whose `:` stands for a shorthand's `=` (finding 5884).
        let mut shorthand = vec![false; self.nodes.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            if !missing(n) {
                index[i] = Some(kept);
                kept += 1;
            } else if let Some(parent) = n.parent
                && recovery.shorthand(n.start)
            {
                shorthand[parent] = true;
            }
        }
        for (i, n) in self.nodes.iter().enumerate() {
            if index[i].is_none() {
                continue;
            }
            let pos = match recovery.after_insertion(n.pos) {
                // Back over trivia, not into a token that ends there (a literal ending in white
                // space, unterminated at the end of the text, finding 5884).
                Some(insertion) => {
                    let token_end = moved
                        .nodes
                        .iter()
                        .filter(|m| {
                            is_token(m.kind) && !m.kind.ends_with("Trivia") && m.start < m.end
                        })
                        .map(|m| m.end)
                        .filter(|&end| end <= insertion)
                        .max()
                        .unwrap_or(0);
                    moved.trivia().back(insertion).max(token_end)
                }
                None => recovery.original(n.pos),
            };
            moved.nodes.push(TreeNode {
                kind: if shorthand[i] {
                    "ShorthandPropertyAssignment"
                } else {
                    n.kind
                },
                pos,
                // A node whose first child is a name TypeScript found missing starts at its first
                // token (`getStart()` skips the trivia from its full start, finding 5884).
                start: if recovery.inserted(n.start)
                    && recovery.original(n.end) > recovery.original(n.start)
                {
                    moved.trivia().forward(recovery.original(n.start))
                } else {
                    recovery.original(n.start)
                },
                end: recovery.original(n.end),
                parent: n.parent.and_then(|p| index[p]),
            });
            moved
                .walk_parent
                .push(self.walk_parent[i].and_then(|p| index[p]));
        }
        moved.take_marks(recovery.marked());
        moved
    }

    /// A shorthand marked `?` or `!` (`{ a? }`, finding 5884): its node ends after the marks, and
    /// holds them.
    fn take_marks(&mut self, marked: &[(u32, u32)]) {
        for &(name_end, marks_end) in marked {
            let Some(k) = self
                .nodes
                .iter()
                .position(|n| n.kind == "ShorthandPropertyAssignment" && n.end == name_end)
            else {
                continue;
            };
            self.nodes[k].end = marks_end;
            for j in k + 1..self.nodes.len() {
                let n = &self.nodes[j];
                if n.start >= name_end && n.end <= marks_end && is_token(n.kind) {
                    self.nodes[j].parent = Some(k);
                    self.walk_parent[j] = Some(k);
                }
            }
        }
    }

    /// The file's text, as it was walked.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The text of node `i`, from its start (trivia left out) to its end.
    pub fn node_text(&self, i: usize) -> &str {
        self.text(i)
    }

    /// The node that walks node `i`: its parent in `getChildren()`, a syntax list included.
    pub fn walk_parent(&self, i: usize) -> Option<usize> {
        self.walk_parent.get(i).copied().flatten()
    }

    fn text(&self, i: usize) -> &str {
        let n = &self.nodes[i];
        self.source
            .get(n.start as usize..n.end as usize)
            .unwrap_or_default()
    }

    /// A declaration's name node: the first child of a name's kind (modifiers sit in a list).
    fn name_node(&self, i: usize) -> Option<usize> {
        (i + 1..self.nodes.len())
            .take_while(|&j| self.nodes[j].start <= self.nodes[i].end)
            .filter(|&j| self.walk_parent[j] == Some(i))
            .find(|&j| NAME_KINDS.contains(&self.nodes[j].kind))
    }

    /// `getNodeName`: a declaration's own name.
    fn own_name(&self, i: usize) -> Option<String> {
        let kind = self.nodes[i].kind;
        if kind == "Constructor" {
            return Some("constructor".to_string());
        }
        if !NAMED.contains(&kind) {
            return None;
        }
        self.name_node(i).map(|n| self.text(n).to_string())
    }

    /// `getStructuralName`: the name a member or a function held by a variable gives the walk out.
    fn structural_name(&self, i: usize) -> Option<String> {
        match self.nodes[i].kind {
            "Constructor" => Some("constructor".to_string()),
            "MethodDeclaration" | "GetAccessor" | "SetAccessor" | "PropertyDeclaration" => {
                self.name_node(i).map(|n| self.text(n).to_string())
            }
            "ArrowFunction" | "FunctionExpression" => {
                let parent = self.nodes[i].parent?;
                (self.nodes[parent].kind == "VariableDeclaration")
                    .then(|| self.own_name(parent))
                    .flatten()
            }
            _ => None,
        }
    }

    /// `enclosingScopeName`: the names of the declarations around a node, outermost first.
    pub fn enclosing_scope(&self, i: usize) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        let mut current = self.nodes[i].parent;
        while let Some(c) = current {
            if TOP.contains(&self.nodes[c].kind) {
                if let Some(name) = self.own_name(c) {
                    parts.insert(0, name);
                }
                break;
            }
            if let Some(name) = self.structural_name(c) {
                parts.insert(0, name);
            }
            current = self.nodes[c].parent;
        }
        (!parts.is_empty()).then(|| parts.join("."))
    }

    /// `getElementName(node)`'s name before its last resort: its own, else the declarations
    /// around it.
    pub fn own_or_enclosing_name(&self, i: usize) -> Option<String> {
        self.own_name(i).or_else(|| self.enclosing_scope(i))
    }

    /// `getElementName(node)`: its own name, else the declarations around it, else its kind.
    pub fn element_name(&self, i: usize) -> String {
        self.own_name(i)
            .or_else(|| self.enclosing_scope(i))
            .unwrap_or_else(|| self.nodes[i].kind.to_string())
    }

    /// The node a broad match of this span is: of the nodes sharing it, the last the walk visits.
    pub fn deepest_at(&self, start: u32, end: u32) -> Option<usize> {
        self.nodes
            .iter()
            .rposition(|n| n.start == start && n.end == end && n.kind != "SourceFile")
    }

    /// The node a search starts from, by its span: of the nodes sharing it, the first the walk
    /// visits (the outermost) that is not a syntax list. A search root is a node a caller holds
    /// (a statement, a body, an argument, an initializer), and the nodes inside it that share its
    /// span differ from it in kind only.
    pub fn root_at(&self, start: u32, end: u32) -> Option<usize> {
        self.nodes.iter().position(|n| {
            n.start == start && n.end == end && !matches!(n.kind, "SyntaxList" | "SourceFile")
        })
    }

    /// Whether node `i` is `root` or lies under it in the walk.
    pub fn is_under(&self, root: usize, i: usize) -> bool {
        let mut at = Some(i);
        while let Some(j) = at {
            if j == root {
                return true;
            }
            at = self.walk_parent[j];
        }
        false
    }

    /// `findMatchesBroad` from the node of this span (the outermost sharing it): of it and the
    /// nodes under it whose text holds, the innermost, a node with another inside it left out, of
    /// nodes sharing a span the last the walk visits. Empty where no node has the span.
    pub fn innermost_under(
        &self,
        start: u32,
        end: u32,
        holds: &dyn Fn(&str) -> bool,
    ) -> Vec<usize> {
        let Some(root) = self.root_at(start, end) else {
            return Vec::new();
        };
        let matching: Vec<usize> = (root..self.nodes.len())
            .take_while(|&i| self.is_under(root, i))
            .filter(|&i| holds(self.text(i)))
            .collect();
        let inside = |o: usize, m: usize| {
            let (a, b) = (&self.nodes[o], &self.nodes[m]);
            o != m
                && a.start >= b.start
                && a.end <= b.end
                && ((a.start, a.end) != (b.start, b.end) || o > m)
        };
        matching
            .iter()
            .copied()
            .filter(|&m| !matching.iter().any(|&o| inside(o, m)))
            .collect()
    }

    /// The node of a kind with this span.
    pub fn of_kind_at(&self, kind: &str, start: u32, end: u32) -> Option<usize> {
        self.nodes
            .iter()
            .position(|n| n.kind == kind && n.start == start && n.end == end)
    }

    /// The file's comments, for the ranges the compiler reads around a node.
    fn trivia(&self) -> Trivia<'_> {
        Trivia {
            source: &self.source,
            comments: &self.comments,
            shebang_end: self.shebang_end,
        }
    }

    /// Whether the comment starting at `comment` is among a node's leading or trailing ranges
    /// (`comment().matchedTriviaPositions`). A comment node reads none written after it.
    pub fn claims(&self, i: usize, comment: u32) -> bool {
        let n = &self.nodes[i];
        if n.kind == "SourceFile" {
            return false;
        }
        let comment_node = matches!(n.kind, "SingleLineCommentTrivia" | "MultiLineCommentTrivia");
        self.trivia()
            .leading(n.pos)
            .into_iter()
            .any(|c| c == comment && (!comment_node || c < n.start))
            || self.trivia().trailing(n.end).contains(&comment)
    }

    /// The node a comment is trivia of in a search from `root` (`triviaMatches`): the root, if it
    /// is; else the first node of the walk whose ranges hold it.
    pub fn trivia_owner(&self, comment: u32, root: Option<usize>) -> Option<usize> {
        if let Some(r) = root
            && self.claims(r, comment)
        {
            return Some(r);
        }
        // Only a node whose leading trivia runs over the comment, or that ends before it with
        // nothing but trivia between, can hold it.
        let before = self.trivia().back(comment);
        (0..self.nodes.len())
            .filter(|&i| {
                let n = &self.nodes[i];
                (before <= n.pos && n.pos <= comment) || (before <= n.end && n.end <= comment)
            })
            .find(|&i| self.claims(i, comment))
    }
}

/// The end of the token before `at` in `source`: back over whitespace and `comments`. A line comment
/// may end in spaces, which are its own: past them `from` lies in it, and it is passed over whole.
/// The one function that steps back, for the walk and for a finding's place alike (bug 1151).
pub(super) fn back_over_trivia(source: &str, comments: &[(u32, u32)], from: u32) -> u32 {
    let mut at = from;
    loop {
        let before = at;
        while at > 0 {
            match source[..at as usize].chars().next_back() {
                Some(c) if is_js_whitespace(c) || c == '\u{85}' => at -= c.len_utf8() as u32,
                _ => break,
            }
        }
        let i = comments.partition_point(|c| c.1 < at);
        if let Some(c) = comments.get(i)
            && c.0 < at
            && c.1 <= before
        {
            at = c.0;
        }
        if at == before {
            return at;
        }
    }
}

/// A file's comments, read by position as the compiler's comment-range scans read them, with no
/// walk: `source`, its comments in order (a shebang first, as one), and where a shebang ends.
pub struct Trivia<'a> {
    pub source: &'a str,
    pub comments: &'a [(u32, u32)],
    pub shebang_end: u32,
}

impl Trivia<'_> {
    /// The comments `ts.getLeadingCommentRanges(text, pos)` reads: from the first line break on,
    /// up to the first token.
    pub fn leading(&self, pos: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let bytes = self.source.as_bytes();
        let mut at = if pos == 0 { self.shebang_end } else { pos };
        let mut collecting = pos == 0;
        while (at as usize) < bytes.len() {
            let i = self.comments.partition_point(|c| c.0 < at);
            if let Some(&(s, e)) = self
                .comments
                .get(i)
                .filter(|c| c.0 == at && c.0 >= self.shebang_end)
            {
                if collecting {
                    out.push(s);
                }
                at = e;
                continue;
            }
            match self.source[at as usize..].chars().next() {
                // U+2028 and U+2029 are three bytes: stepping one would land inside them (finding 5023).
                Some(c @ ('\n' | '\r' | '\u{2028}' | '\u{2029}')) => {
                    collecting = true;
                    at += c.len_utf8() as u32;
                }
                Some(c) if is_js_whitespace(c) => at += c.len_utf8() as u32,
                _ => break,
            }
        }
        out
    }

    /// The comments `ts.getTrailingCommentRanges(text, end)` reads: on the same line.
    pub fn trailing(&self, end: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let bytes = self.source.as_bytes();
        let mut at = end;
        while (at as usize) < bytes.len() {
            let i = self.comments.partition_point(|c| c.0 < at);
            if let Some(&(s, e)) = self
                .comments
                .get(i)
                .filter(|c| c.0 == at && c.0 >= self.shebang_end)
            {
                out.push(s);
                let single = self.source[s as usize..].starts_with("//");
                at = e;
                if single {
                    break;
                }
                continue;
            }
            match self.source[at as usize..].chars().next() {
                Some('\n') | Some('\r') | Some('\u{2028}') | Some('\u{2029}') => break,
                Some(c) if is_js_whitespace(c) => at += c.len_utf8() as u32,
                _ => break,
            }
        }
        out
    }

    /// The start of the token at or after `at`: on over whitespace and comments (`skipTrivia`).
    pub fn forward(&self, mut at: u32) -> u32 {
        loop {
            let before = at;
            let white: usize = self.source[at as usize..]
                .chars()
                .take_while(|&c| is_js_whitespace(c) || c == '\u{85}')
                .map(char::len_utf8)
                .sum();
            at = u32::try_from(at as usize + white).unwrap_or(u32::MAX);
            let i = self.comments.partition_point(|c| c.0 < at);
            if let Some(c) = self.comments.get(i)
                && c.0 == at
            {
                at = c.1;
            }
            if at == before {
                return at;
            }
        }
    }

    /// The end of the token before `at`: back over whitespace and comments.
    pub fn back(&self, at: u32) -> u32 {
        back_over_trivia(self.source, self.comments, at)
    }

    /// The comments a search from the node spanning `start` to `end` finds on the node itself
    /// (`triviaMatches` asks the root first): its leading ranges, from its full start (the end of
    /// the token before it), and its trailing ranges, from its end (finding 4050).
    pub fn own(&self, start: u32, end: u32) -> Vec<u32> {
        let mut out = self.leading(self.back(start));
        out.extend(self.trailing(end));
        out
    }
}
