//! ts-morph's `SourceFile.getExportedDeclarations()`, answered natively with no TypeScript program
//! (finding 5160): what TypeScript's binder puts in a module's export table, read off the file's
//! walk ([`crate::ts_kinds::file_tree`], whose kinds and spans are the compiler's), merged with the
//! modules its `export *` names as the checker's `getExportsOfModule` merges them, and each
//! declaration followed through specifiers, imports, `* as ns` and `export =` as ts-morph's own
//! `getDeclarationHandlingImportsAndExports` follows it. Recorded from ts-morph 27 as
//! `native/conformance/cases/ts-view/exports.json` (`record/ts-exports.mjs`) and replayed by
//! `tests/export_cases.rs`.
//!
//! What the binder does that is read here:
//! - a container's functions are bound before its other statements (`bindEachFunctionsFirst`), so
//!   they lead its export table, and a function's declaration leads a name it shares;
//! - a declaration is exported by its `export` modifier, or by its container being an export
//!   context: a declaration file, or a namespace in one or under `declare`, with no export
//!   declaration and no export assignment (`setExportContextFlag`);
//! - `export default` and `export =` are the names `default` and `export=`; `export *` adds the
//!   names of the module it names that the module does not have itself, the first `export *` of a
//!   name winning, never `default`, each module visited once per question;
//! - a module with `export =` exports the members of what it assigns (a namespace's exports, a
//!   class's static members, an enum's members), nothing else.
//!
//! What it does not read is declined by name, never guessed: a module augmentation (`declare
//! module "x"` in a module), a global a specifier names, an `import =` of a namespace's member
//! followed further, a member of a module with `export =` asked by name, a JavaScript or JSON
//! module, a file that does not parse.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::ts_kinds::{Tree, file_tree};

/// One declaration of an exported name: its file, its kind and its span as the view counts it
/// (`getStart()`, `getEnd()`, UTF-16 code units).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declaration {
    pub path: String,
    pub kind: &'static str,
    pub start: u32,
    pub end: u32,
}

/// A module's exported declarations: each name in ts-morph's order, with its declarations.
pub type Exported = Vec<(String, Vec<Declaration>)>;

/// The files read, by path, kept between questions while their text is the same.
pub type Cache = HashMap<String, Arc<ModuleFile>>;

/// How a specifier written in a file is resolved: the file the compiler reads for it, if any.
pub type Resolve<'r> = dyn Fn(&str, &str) -> Option<String> + 'r;

/// One container's tables: what it exports, in the order the binder enters the names, what it
/// binds locally, and its `export *` declarations.
#[derive(Default)]
struct Tables {
    exports: Vec<(String, Vec<usize>)>,
    export_at: HashMap<String, usize>,
    locals: HashMap<String, Vec<usize>>,
    stars: Vec<usize>,
}

impl Tables {
    fn export(&mut self, name: String, node: usize) {
        match self.export_at.get(&name) {
            Some(&at) => self.exports[at].1.push(node),
            None => {
                self.export_at.insert(name.clone(), self.exports.len());
                self.exports.push((name, vec![node]));
            }
        }
    }
    fn local(&mut self, name: String, node: usize) {
        self.locals.entry(name).or_default().push(node);
    }
    fn exported(&self, name: &str) -> Option<&[usize]> {
        self.export_at
            .get(name)
            .and_then(|&at| self.exports.get(at))
            .map(|(_, nodes)| nodes.as_slice())
    }
}

/// What binding one container gives: its tables, the namespaces in it (each bound after it, and
/// whether its body is ambient), and the modules it augments.
#[derive(Default)]
struct Binding {
    tables: Tables,
    namespaces: Vec<(usize, bool)>,
    augments: Vec<String>,
}

/// One file as the binder reads it: its walk, and the tables of the file and of each namespace.
pub struct ModuleFile {
    path: String,
    tree: Tree,
    kids: Vec<Vec<usize>>,
    utf16: Vec<u32>,
    /// Whether the compiler reads it as a module (`isFileProbablyExternalModule`).
    is_module: bool,
    /// The modules a `declare module "x"` in it augments, as written.
    augments: Vec<String>,
    /// The tables by container: 0 the file, else a namespace's `ModuleDeclaration`.
    tables: HashMap<usize, Tables>,
}

const MODIFIER_KINDS: [&str; 16] = [
    "Decorator",
    "ExportKeyword",
    "DefaultKeyword",
    "DeclareKeyword",
    "AbstractKeyword",
    "AsyncKeyword",
    "ConstKeyword",
    "AccessorKeyword",
    "InKeyword",
    "PublicKeyword",
    "PrivateKeyword",
    "ProtectedKeyword",
    "ReadonlyKeyword",
    "OutKeyword",
    "OverrideKeyword",
    "StaticKeyword",
];

impl ModuleFile {
    fn read(path: &str, text: &str) -> Result<ModuleFile, String> {
        let tree = file_tree(path, text).map_err(|why| format!("{path}: {why}"))?;
        let mut kids: Vec<Vec<usize>> = vec![Vec::new(); tree.nodes.len()];
        for (i, node) in tree.nodes.iter().enumerate() {
            if let Some(p) = tree.walk_parent(i)
                && !matches!(
                    node.kind,
                    "JSDoc" | "SingleLineCommentTrivia" | "MultiLineCommentTrivia"
                )
            {
                kids[p].push(i);
            }
        }
        let utf16 = crate::host_view::utf16_offsets(text);
        let mut file = ModuleFile {
            path: path.to_string(),
            tree,
            kids,
            utf16,
            is_module: false,
            augments: Vec::new(),
            tables: HashMap::new(),
        };
        let statements = file.statements_of(0);
        file.is_module = statements.iter().any(|&s| file.indicates_module(s));
        let ambient = is_declaration_file(path);
        file.bind(0, &statements, ambient);
        Ok(file)
    }

    fn kind(&self, i: usize) -> &'static str {
        self.tree.nodes.get(i).map_or("", |n| n.kind)
    }
    fn children(&self, i: usize) -> &[usize] {
        self.kids.get(i).map_or(&[], Vec::as_slice)
    }
    fn text(&self, i: usize) -> &str {
        self.tree.node_text(i)
    }
    /// A list's elements, its commas left out.
    fn elements(&self, list: usize) -> Vec<usize> {
        if self.kind(list) != "SyntaxList" {
            return Vec::new();
        }
        self.children(list)
            .iter()
            .copied()
            .filter(|&c| self.kind(c) != "CommaToken")
            .collect()
    }
    fn child_of(&self, i: usize, kind: &str) -> Option<usize> {
        self.children(i)
            .iter()
            .copied()
            .find(|&c| self.kind(c) == kind)
    }
    fn child_after(&self, i: usize, token: &str) -> Option<usize> {
        let k = self.children(i);
        let at = k.iter().position(|&c| self.kind(c) == token)?;
        k.get(at + 1).copied()
    }
    /// The statements of a container: the file's, or a namespace's block's.
    fn statements_of(&self, container: usize) -> Vec<usize> {
        let block = if container == 0 {
            Some(0)
        } else {
            self.child_of(container, "ModuleBlock")
        };
        let Some(block) = block else {
            return Vec::new();
        };
        let list = if block == 0 {
            self.children(0).first().copied()
        } else {
            self.child_of(block, "SyntaxList")
        };
        list.map(|l| self.elements(l)).unwrap_or_default()
    }
    /// A node's modifiers' kinds: its first child, when that is a list of modifiers only.
    fn modifiers(&self, i: usize) -> Vec<&'static str> {
        let Some(&first) = self.children(i).first() else {
            return Vec::new();
        };
        let all = self.elements(first);
        if all.is_empty() || !all.iter().all(|&c| MODIFIER_KINDS.contains(&self.kind(c))) {
            return Vec::new();
        }
        all.iter().map(|&c| self.kind(c)).collect()
    }
    fn has_modifier(&self, i: usize, kind: &str) -> bool {
        self.modifiers(i).contains(&kind)
    }
    fn indicates_module(&self, s: usize) -> bool {
        match self.kind(s) {
            "ImportDeclaration" | "ExportDeclaration" | "ExportAssignment" => true,
            "ImportEqualsDeclaration" => self.child_of(s, "ExternalModuleReference").is_some(),
            _ => self.has_modifier(s, "ExportKeyword"),
        }
    }
    /// A declaration's name: the identifier after its keyword.
    fn declared_name(&self, s: usize) -> Option<usize> {
        let keyword = match self.kind(s) {
            "FunctionDeclaration" => {
                return self
                    .children(s)
                    .iter()
                    .copied()
                    .skip_while(|&c| self.kind(c) != "FunctionKeyword")
                    .skip(1)
                    .find(|&c| self.kind(c) != "AsteriskToken")
                    .filter(|&c| self.kind(c) == "Identifier");
            }
            "ClassDeclaration" => "ClassKeyword",
            "InterfaceDeclaration" => "InterfaceKeyword",
            "TypeAliasDeclaration" => "TypeKeyword",
            "EnumDeclaration" => "EnumKeyword",
            "ImportEqualsDeclaration" => {
                return self
                    .children(s)
                    .iter()
                    .copied()
                    .find(|&c| self.kind(c) == "Identifier");
            }
            _ => return None,
        };
        self.child_after(s, keyword)
            .filter(|&c| self.kind(c) == "Identifier")
    }
    /// The names a variable statement declares: each declaration's identifier, or each binding
    /// element's under a pattern, with the node that declares it.
    fn variable_names(&self, s: usize) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        let Some(list) = self.child_of(s, "VariableDeclarationList") else {
            return out;
        };
        let Some(inner) = self.child_of(list, "SyntaxList") else {
            return out;
        };
        for d in self.elements(inner) {
            if self.kind(d) != "VariableDeclaration" {
                continue;
            }
            if let Some(&name) = self.children(d).first() {
                self.binding_names(d, name, &mut out);
            }
        }
        out
    }
    fn binding_names(&self, declaration: usize, name: usize, out: &mut Vec<(usize, usize)>) {
        match self.kind(name) {
            "Identifier" => out.push((declaration, name)),
            "ObjectBindingPattern" | "ArrayBindingPattern" => {
                let Some(list) = self.child_of(name, "SyntaxList") else {
                    return;
                };
                for e in self.elements(list) {
                    if self.kind(e) != "BindingElement" {
                        continue;
                    }
                    let own = self.child_after(e, "ColonToken").or_else(|| {
                        self.children(e)
                            .iter()
                            .copied()
                            .find(|&c| self.kind(c) != "DotDotDotToken")
                    });
                    if let Some(own) = own {
                        self.binding_names(e, own, out);
                    }
                }
            }
            _ => {}
        }
    }
    /// A specifier's two names: the one it names in the module (`propertyName`, else its name) and
    /// its own.
    fn specifier_names(&self, s: usize) -> Option<(String, String)> {
        let names: Vec<usize> = self
            .children(s)
            .iter()
            .copied()
            .filter(|&c| !matches!(self.kind(c), "TypeKeyword" | "AsKeyword"))
            .collect();
        match names.as_slice() {
            [only] => Some((self.name_text(*only)?, self.name_text(*only)?)),
            [property, name] => Some((self.name_text(*property)?, self.name_text(*name)?)),
            _ => None,
        }
    }
    /// The name an identifier or a string literal writes.
    fn name_text(&self, i: usize) -> Option<String> {
        match self.kind(i) {
            "StringLiteral" => unquoted(self.text(i)),
            "Identifier" | "DefaultKeyword" => Some(self.text(i).to_string()),
            _ => None,
        }
    }
    /// The module a declaration names: its string literal (an `import =`'s, its `require()`'s).
    fn specifier_of(&self, s: usize) -> Option<String> {
        let holder = self.child_of(s, "ExternalModuleReference").unwrap_or(s);
        self.child_of(holder, "StringLiteral")
            .and_then(|l| unquoted(self.text(l)))
    }

    /// Bind a container's statements into its tables, its functions first.
    fn bind(&mut self, container: usize, statements: &[usize], ambient: bool) {
        let context = ambient
            && !statements
                .iter()
                .any(|&s| matches!(self.kind(s), "ExportDeclaration" | "ExportAssignment"));
        let mut b = Binding::default();
        let functions = statements
            .iter()
            .filter(|&&s| self.kind(s) == "FunctionDeclaration");
        let rest = statements
            .iter()
            .filter(|&&s| self.kind(s) != "FunctionDeclaration");
        for &s in functions.chain(rest) {
            self.bind_statement(s, context, ambient, &mut b);
        }
        self.augments.extend(b.augments);
        self.tables.insert(container, b.tables);
        for (namespace, inner_ambient) in b.namespaces {
            // `namespace A.B {}`: A's body is the namespace B, whose body is the block.
            let mut body = namespace;
            while let Some(inner) = self.child_of(body, "ModuleDeclaration") {
                body = inner;
            }
            let statements = self.statements_of(body);
            self.bind(namespace, &statements, inner_ambient);
        }
    }

    /// One statement of a container bound: a declaration, an import, an export.
    fn bind_statement(&self, s: usize, context: bool, ambient: bool, b: &mut Binding) {
        let exported = context || self.has_modifier(s, "ExportKeyword");
        let t = &mut b.tables;
        match self.kind(s) {
            "FunctionDeclaration"
            | "ClassDeclaration"
            | "InterfaceDeclaration"
            | "TypeAliasDeclaration"
            | "EnumDeclaration" => {
                let name = self.declared_name(s).map(|n| self.text(n).to_string());
                if exported {
                    if self.has_modifier(s, "DefaultKeyword") {
                        t.export("default".to_string(), s);
                    } else if let Some(n) = &name {
                        t.export(n.clone(), s);
                    }
                }
                if let Some(n) = name {
                    t.local(n, s);
                }
            }
            "ModuleDeclaration" => self.bind_module(s, exported, ambient, b),
            "VariableStatement" => {
                for (declaration, name) in self.variable_names(s) {
                    let n = self.text(name).to_string();
                    if exported {
                        t.export(n.clone(), declaration);
                    }
                    t.local(n, declaration);
                }
            }
            "ImportDeclaration" => self.bind_import(s, t),
            "ImportEqualsDeclaration" => {
                if let Some(n) = self.declared_name(s) {
                    let n = self.text(n).to_string();
                    if self.has_modifier(s, "ExportKeyword") {
                        t.export(n.clone(), s);
                    }
                    t.local(n, s);
                }
            }
            "ExportDeclaration" => self.bind_export(s, t),
            "ExportAssignment" => {
                let name = if self.child_of(s, "EqualsToken").is_some() {
                    "export="
                } else {
                    "default"
                };
                t.export(name.to_string(), s);
            }
            _ => {}
        }
    }

    /// A namespace (bound, its body after), or `declare module "x"` in a module, which augments x;
    /// `declare global` changes no module's exports.
    fn bind_module(&self, s: usize, exported: bool, ambient: bool, b: &mut Binding) {
        let keyword = self
            .children(s)
            .iter()
            .any(|&c| matches!(self.kind(c), "NamespaceKeyword" | "ModuleKeyword"));
        let name = self
            .children(s)
            .iter()
            .copied()
            .find(|&c| matches!(self.kind(c), "Identifier" | "StringLiteral"));
        match name {
            Some(n) if keyword && self.kind(n) == "Identifier" => {
                let n = self.text(n).to_string();
                if exported {
                    b.tables.export(n.clone(), s);
                }
                b.tables.local(n, s);
                let inner = ambient || self.has_modifier(s, "DeclareKeyword");
                b.namespaces.push((s, inner));
            }
            Some(n) if self.kind(n) == "StringLiteral" && self.is_module => {
                b.augments.extend(unquoted(self.text(n)));
            }
            _ => {}
        }
    }

    /// An import's names, each a local alias: its default (the clause), `* as ns`, `{ a as b }`.
    fn bind_import(&self, s: usize, t: &mut Tables) {
        let Some(clause) = self.child_of(s, "ImportClause") else {
            return;
        };
        if let Some(d) = self.child_of(clause, "Identifier") {
            t.local(self.text(d).to_string(), clause);
        }
        if let Some(ns) = self.child_of(clause, "NamespaceImport")
            && let Some(n) = self.child_of(ns, "Identifier")
        {
            t.local(self.text(n).to_string(), ns);
        }
        if let Some(named) = self.child_of(clause, "NamedImports")
            && let Some(list) = self.child_of(named, "SyntaxList")
        {
            for spec in self.elements(list) {
                if let Some((_, local)) = self.specifier_names(spec) {
                    t.local(local, spec);
                }
            }
        }
    }

    /// An export declaration: each `{ a as b }` an export, `* as ns` one, `*` a star.
    fn bind_export(&self, s: usize, t: &mut Tables) {
        if let Some(named) = self.child_of(s, "NamedExports") {
            if let Some(list) = self.child_of(named, "SyntaxList") {
                for spec in self.elements(list) {
                    if let Some((_, name)) = self.specifier_names(spec) {
                        t.export(name, spec);
                    }
                }
            }
        } else if let Some(ns) = self.child_of(s, "NamespaceExport") {
            if let Some(n) = self.children(ns).last().and_then(|&n| self.name_text(n)) {
                t.export(n, ns);
            }
        } else {
            t.stars.push(s);
        }
    }

    fn table(&self, container: usize) -> Option<&Tables> {
        self.tables.get(&container)
    }
    fn declaration(&self, i: usize) -> Declaration {
        let n = &self.tree.nodes[i];
        let at = |b: u32| {
            self.utf16
                .get(b as usize)
                .copied()
                .unwrap_or_else(|| self.utf16.last().copied().unwrap_or(0))
        };
        Declaration {
            path: self.path.clone(),
            kind: n.kind,
            start: at(n.start),
            end: at(n.end),
        }
    }
    /// An `export =` or `export default`'s expression.
    fn assigned(&self, s: usize) -> Option<usize> {
        self.children(s).iter().copied().find(|&c| {
            !matches!(
                self.kind(c),
                "ExportKeyword"
                    | "EqualsToken"
                    | "DefaultKeyword"
                    | "SemicolonToken"
                    | "SyntaxList"
            )
        })
    }
}

fn is_declaration_file(path: &str) -> bool {
    [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|e| path.ends_with(e))
        || path.contains(".d.") && path.ends_with(".ts")
}

/// A string literal's value, where it has no escape to read.
fn unquoted(text: &str) -> Option<String> {
    let inner = text
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .or_else(|| text.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')))?;
    (!inner.contains('\\')).then(|| inner.to_string())
}

/// A symbol: a name in one of a container's tables, a module, or declarations of no table (a
/// class's static members, an enum's members).
#[derive(Clone)]
enum Sym {
    Entry {
        file: Arc<ModuleFile>,
        container: usize,
        exports: bool,
        name: String,
    },
    Module(Arc<ModuleFile>),
    Nodes(Arc<ModuleFile>, Vec<usize>),
}

impl Sym {
    /// Its declarations: its file and each node.
    fn declarations(&self) -> (Arc<ModuleFile>, Vec<usize>) {
        match self {
            Sym::Entry {
                file,
                container,
                exports,
                name,
            } => {
                let nodes = file.table(*container).and_then(|t| {
                    if *exports {
                        t.exported(name).map(<[usize]>::to_vec)
                    } else {
                        t.locals.get(name).cloned()
                    }
                });
                (Arc::clone(file), nodes.unwrap_or_default())
            }
            Sym::Module(file) => (Arc::clone(file), vec![0]),
            Sym::Nodes(file, nodes) => (Arc::clone(file), nodes.clone()),
        }
    }
}

const ALIASES: [&str; 6] = [
    "ImportSpecifier",
    "ImportClause",
    "NamespaceImport",
    "NamespaceExport",
    "ExportSpecifier",
    "ImportEqualsDeclaration",
];

/// The questions of one answer: files read once, each module's exports computed once.
pub struct Reader<'r> {
    resolve: &'r Resolve<'r>,
    /// The text of a file the project's read holds, as it read it: such a file is read from its read,
    /// not the disk, so its exports are the read's (bug 0727).
    held: &'r dyn Fn(&str) -> Option<&'r str>,
    cache: &'r mut Cache,
    exports: HashMap<String, Arc<Vec<(String, Sym)>>>,
    /// The files read in this question, whose augmentations are checked at its end.
    read: Vec<Arc<ModuleFile>>,
    /// Files that may augment a module though no question reads them: a project's own.
    augmenting: Vec<String>,
}

/// How deep an alias is followed before the answer is declined: a chain this long is a cycle.
const ALIAS_DEPTH: usize = 64;

impl<'r> Reader<'r> {
    /// A reader resolving with `resolve`, keeping files in `cache`; `augmenting` names the files
    /// of the project that may augment a module (`declare module "x"`), read for that alone.
    pub fn new(
        resolve: &'r Resolve<'r>,
        held: &'r dyn Fn(&str) -> Option<&'r str>,
        cache: &'r mut Cache,
        augmenting: Vec<String>,
    ) -> Reader<'r> {
        Reader {
            resolve,
            held,
            cache,
            exports: HashMap::new(),
            read: Vec::new(),
            augmenting,
        }
    }

    /// The file at `path`: as the project's read holds it, else read now (or kept, while its text is
    /// the same).
    fn file(&mut self, path: &str) -> Result<Arc<ModuleFile>, String> {
        if [".js", ".jsx", ".mjs", ".cjs", ".json"]
            .iter()
            .any(|e| path.ends_with(e))
        {
            return Err(format!(
                "{path}: a JavaScript or JSON module's exports are not read natively"
            ));
        }
        let read;
        let text = match (self.held)(path) {
            Some(text) => text,
            None => {
                read = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
                read.as_str()
            }
        };
        if let Some(kept) = self.cache.get(path)
            && kept.tree.source() == text
        {
            let kept = Arc::clone(kept);
            self.read.push(Arc::clone(&kept));
            return Ok(kept);
        }
        let file = Arc::new(ModuleFile::read(path, text)?);
        self.cache.insert(path.to_string(), Arc::clone(&file));
        self.read.push(Arc::clone(&file));
        Ok(file)
    }

    /// The module a declaration of `file` names, if it resolves to a module.
    fn module_of(
        &mut self,
        file: &ModuleFile,
        s: usize,
    ) -> Result<Option<Arc<ModuleFile>>, String> {
        let Some(specifier) = file.specifier_of(s) else {
            return Err(format!(
                "{}: a module specifier the native exports do not read",
                file.path
            ));
        };
        let Some(path) = (self.resolve)(&file.path, &specifier) else {
            return Ok(None);
        };
        let module = self.file(&path)?;
        Ok(module.is_module.then_some(module))
    }

    /// `SourceFile.getExportedDeclarations()` of the file at `path`.
    pub fn exported_declarations(&mut self, path: &str) -> Result<Exported, String> {
        let file = self.file(path)?;
        let mut out: Exported = Vec::new();
        for (name, sym) in self.exports_of(&file)?.iter() {
            let (of, nodes) = sym.declarations();
            let mut found = Vec::new();
            for node in nodes {
                self.walk(&of, sym, node, &mut found, 0)?;
            }
            out.push((name.clone(), found));
        }
        self.unaugmented()?;
        Ok(out)
    }

    /// Declines the answer if a module whose exports it read is augmented (`declare module "x"`
    /// in a file read, or in a file of the project), which merges declarations into its exports
    /// that the native exports do not read.
    fn unaugmented(&mut self) -> Result<(), String> {
        for path in std::mem::take(&mut self.augmenting) {
            // A project's file that does not read is no augmentation the compiler reads either.
            let _ = self.file(&path);
        }
        let mut targets: Vec<(String, String)> = Vec::new();
        for file in &self.read {
            for written in &file.augments {
                if let Some(target) = (self.resolve)(&file.path, written) {
                    targets.push((target, file.path.clone()));
                }
            }
        }
        match targets.iter().find(|(t, _)| self.exports.contains_key(t)) {
            None => Ok(()),
            Some((target, by)) => Err(format!(
                "{target} is augmented by {by} (`declare module \"…\"`), which the native exports do not read"
            )),
        }
    }

    /// The checker's `getExportsOfModule`: none for a file that is no module; the members of what
    /// `export =` assigns; else the module's own exports and those its `export *` adds.
    fn exports_of(&mut self, file: &Arc<ModuleFile>) -> Result<Arc<Vec<(String, Sym)>>, String> {
        if let Some(kept) = self.exports.get(&file.path) {
            return Ok(Arc::clone(kept));
        }
        let made = if !file.is_module {
            Vec::new()
        } else if file.table(0).and_then(|t| t.exported("export=")).is_some() {
            let assigned = Sym::Entry {
                file: Arc::clone(file),
                container: 0,
                exports: true,
                name: "export=".to_string(),
            };
            match self.resolved(assigned, 0)? {
                None => Vec::new(),
                Some(target) => members(&target),
            }
        } else {
            self.visit(file, &mut Vec::new())?.unwrap_or_default()
        };
        let made = Arc::new(made);
        self.exports.insert(file.path.clone(), Arc::clone(&made));
        Ok(made)
    }

    /// `getExportsOfModuleWorker`'s `visit`: a module's own exports, then those of each module its
    /// `export *` names that it lacks; a module visited before in this question gives none.
    fn visit(
        &mut self,
        file: &Arc<ModuleFile>,
        visited: &mut Vec<String>,
    ) -> Result<Option<Vec<(String, Sym)>>, String> {
        if visited.contains(&file.path) {
            return Ok(None);
        }
        visited.push(file.path.clone());
        let Some(t) = file.table(0) else {
            return Ok(Some(Vec::new()));
        };
        let mut symbols: Vec<(String, Sym)> = t
            .exports
            .iter()
            .map(|(name, _)| {
                (
                    name.clone(),
                    Sym::Entry {
                        file: Arc::clone(file),
                        container: 0,
                        exports: true,
                        name: name.clone(),
                    },
                )
            })
            .collect();
        let mut nested: Vec<(String, Sym)> = Vec::new();
        for &star in &t.stars {
            let Some(module) = self.module_of(file, star)? else {
                continue;
            };
            if module
                .table(0)
                .and_then(|t| t.exported("export="))
                .is_some()
            {
                return Err(format!(
                    "{}: an `export *` of a module with `export =` ({}) is not read natively",
                    file.path, module.path
                ));
            }
            for (name, sym) in self.visit(&module, visited)?.unwrap_or_default() {
                if name != "default" && !nested.iter().any(|(n, _)| *n == name) {
                    nested.push((name, sym));
                }
            }
        }
        for (name, sym) in nested {
            if name != "default" && !symbols.iter().any(|(n, _)| *n == name) {
                symbols.push((name, sym));
            }
        }
        Ok(Some(symbols))
    }

    /// The export `name` of a module, as `getExternalModuleMember` finds it.
    fn member(&mut self, module: &Arc<ModuleFile>, name: &str) -> Result<Option<Sym>, String> {
        if module
            .table(0)
            .and_then(|t| t.exported("export="))
            .is_some()
        {
            return Err(format!(
                "a member of {}, a module with `export =`, is not read natively",
                module.path
            ));
        }
        Ok(self
            .exports_of(module)?
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, s)| s.clone()))
    }

    /// A name a container binds locally, where a specifier or an assignment names it.
    fn local(file: &Arc<ModuleFile>, container: usize, name: &str) -> Result<Sym, String> {
        if file
            .table(container)
            .is_some_and(|t| t.locals.contains_key(name))
        {
            Ok(Sym::Entry {
                file: Arc::clone(file),
                container,
                exports: false,
                name: name.to_string(),
            })
        } else {
            Err(format!(
                "{}: `{name}` names no declaration of the module (a global), which the native exports do not read",
                file.path
            ))
        }
    }

    /// The module itself as an import's namespace names it (`resolveExternalModuleSymbol`).
    fn namespace(
        &mut self,
        module: Option<Arc<ModuleFile>>,
        at: &str,
    ) -> Result<Option<Sym>, String> {
        match module {
            None => Ok(None),
            Some(m) if m.table(0).and_then(|t| t.exported("export=")).is_some() => Err(format!(
                "{at}: the namespace of {}, a module with `export =`, is not read natively",
                m.path
            )),
            Some(m) => Ok(Some(Sym::Module(m))),
        }
    }

    /// One step of an alias: what its declaration names, unresolved.
    fn step(
        &mut self,
        file: &Arc<ModuleFile>,
        container: usize,
        d: usize,
    ) -> Result<Option<Sym>, String> {
        match file.kind(d) {
            "ImportSpecifier" => {
                let declaration = import_declaration_of(file, d);
                let (imported, _) = file
                    .specifier_names(d)
                    .ok_or_else(|| format!("{}: an import specifier not read", file.path))?;
                match self.module_of(file, declaration)? {
                    None => Ok(None),
                    Some(m) => self.member(&m, &imported),
                }
            }
            "ImportClause" => {
                let declaration = file.tree.walk_parent(d).unwrap_or(0);
                match self.module_of(file, declaration)? {
                    None => Ok(None),
                    Some(m) => self.member(&m, "default"),
                }
            }
            "NamespaceImport" | "NamespaceExport" => {
                let declaration = import_declaration_of(file, d);
                let module = self.module_of(file, declaration)?;
                self.namespace(module, &file.path)
            }
            "ExportSpecifier" => {
                let declaration = import_declaration_of(file, d);
                let (property, _) = file
                    .specifier_names(d)
                    .ok_or_else(|| format!("{}: an export specifier not read", file.path))?;
                if file.specifier_of(declaration).is_some() {
                    match self.module_of(file, declaration)? {
                        None => Ok(None),
                        Some(m) => self.member(&m, &property),
                    }
                } else {
                    Self::local(file, container, &property).map(Some)
                }
            }
            "ImportEqualsDeclaration" => {
                if file.child_of(d, "ExternalModuleReference").is_none() {
                    return Err(format!(
                        "{}: an `import =` of a namespace's member, followed, is not read natively",
                        file.path
                    ));
                }
                match self.module_of(file, d)? {
                    None => Ok(None),
                    Some(m) if m.table(0).and_then(|t| t.exported("export=")).is_some() => {
                        Ok(Some(Sym::Entry {
                            file: m,
                            container: 0,
                            exports: true,
                            name: "export=".to_string(),
                        }))
                    }
                    Some(m) => Ok(Some(Sym::Module(m))),
                }
            }
            "ExportAssignment" => {
                let Some(e) = file.assigned(d) else {
                    return Ok(None);
                };
                if file.kind(e) != "Identifier" {
                    return Err(format!(
                        "{}: an `export =` of an expression is not read natively",
                        file.path
                    ));
                }
                Self::local(file, container, file.text(e)).map(Some)
            }
            _ => Ok(None),
        }
    }

    /// Whether a symbol is an alias: its first declaration is a specifier, an import, `* as ns`,
    /// or an assignment of a name.
    fn alias_of(sym: &Sym) -> Option<(Arc<ModuleFile>, usize, usize)> {
        let Sym::Entry {
            file, container, ..
        } = sym
        else {
            return None;
        };
        let (_, nodes) = sym.declarations();
        let &first = nodes.first()?;
        let alias = ALIASES.contains(&file.kind(first))
            || (file.kind(first) == "ExportAssignment"
                && file
                    .assigned(first)
                    .is_some_and(|e| file.kind(e) == "Identifier"));
        alias.then(|| (Arc::clone(file), *container, first))
    }

    /// `resolveAlias`: an alias followed to what it finally names; `None` where it names nothing.
    fn resolved(&mut self, sym: Sym, depth: usize) -> Result<Option<Sym>, String> {
        let mut at = sym;
        for _ in depth..ALIAS_DEPTH {
            let Some((file, container, d)) = Self::alias_of(&at) else {
                return Ok(Some(at));
            };
            match self.step(&file, container, d)? {
                None => return Ok(None),
                Some(next) => at = next,
            }
        }
        Err("an alias that names itself, which the native exports do not follow".to_string())
    }

    /// ts-morph's `getDeclarationHandlingImportsAndExports`: a declaration of `sym`, followed.
    fn walk(
        &mut self,
        file: &Arc<ModuleFile>,
        sym: &Sym,
        d: usize,
        out: &mut Vec<Declaration>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > ALIAS_DEPTH {
            return Err(
                "an export that names itself, which the native exports do not follow".to_string(),
            );
        }
        let container = match sym {
            Sym::Entry { container, .. } => *container,
            _ => 0,
        };
        let follow =
            |r: &mut Self, target: Option<Sym>, out: &mut Vec<Declaration>| -> Result<(), String> {
                if let Some(t) = target {
                    let (of, nodes) = t.declarations();
                    for n in nodes {
                        r.walk(&of, &t, n, out, depth + 1)?;
                    }
                }
                Ok(())
            };
        match file.kind(d) {
            "ExportSpecifier" => {
                let declaration = import_declaration_of(file, d);
                let (property, _) = file
                    .specifier_names(d)
                    .ok_or_else(|| format!("{}: an export specifier not read", file.path))?;
                let target = if file.specifier_of(declaration).is_some() {
                    match self.module_of(file, declaration)? {
                        None => None,
                        Some(m) => match self.member(&m, &property)? {
                            None => None,
                            Some(s) => self.resolved(s, 0)?,
                        },
                    }
                } else {
                    Some(Self::local(file, container, &property)?)
                };
                follow(self, target, out)
            }
            "ExportAssignment" => {
                let Some(e) = file.assigned(d) else {
                    return Ok(());
                };
                if file.kind(e) != "Identifier" {
                    out.push(file.declaration(e));
                    return Ok(());
                }
                let target = Self::local(file, container, file.text(e))?;
                follow(self, Some(target), out)
            }
            "ImportSpecifier" | "ImportClause" | "NamespaceImport" | "NamespaceExport" => {
                let name = match file.kind(d) {
                    "ImportSpecifier" => file.specifier_names(d).map(|(_, local)| local),
                    "ImportClause" => file
                        .child_of(d, "Identifier")
                        .map(|n| file.text(n).to_string()),
                    _ => file.children(d).last().and_then(|&n| file.name_text(n)),
                };
                let Some(name) = name else {
                    return Ok(());
                };
                let alias = Sym::Entry {
                    file: Arc::clone(file),
                    container,
                    exports: file.kind(d) == "NamespaceExport",
                    name,
                };
                let target = self.resolved(alias, 0)?;
                follow(self, target, out)
            }
            _ => {
                out.push(file.declaration(d));
                Ok(())
            }
        }
    }
}

/// `getExportedDeclarations()` of the file at `path` in `project`: each specifier resolved as the
/// project's own edges resolve it, else as its loading resolves (a file outside the project); the
/// project's files that write `declare module` are read for the modules they augment.
pub fn of_project(
    project: &crate::project::Project,
    path: &str,
    cache: &mut Cache,
) -> Result<Exported, String> {
    if project.held.is_some() {
        return Err("the exports of a project the host holds are not read natively".to_string());
    }
    let mut edges: HashMap<(&str, &str), Option<&str>> = HashMap::new();
    for f in &project.files {
        for e in &f.edges {
            edges
                .entry((f.path.as_str(), e.specifier.as_str()))
                .or_insert(e.resolved_path.as_deref());
        }
    }
    let resolver = crate::judging::resolver(
        &project.custom_conditions,
        project.maps_paths.then_some(project.config_path.as_str()),
    );
    let holds: HashSet<&str> = project.files.iter().map(|f| f.path.as_str()).collect();
    let resolve = |from: &str, specifier: &str| -> Option<String> {
        match edges.get(&(from, specifier)) {
            Some(found) => found.map(str::to_string),
            None => crate::judging::resolve(&resolver, from, specifier, &project.takes_js, &|to| {
                holds.contains(to)
            }),
        }
    };
    let augmenting: Vec<String> = project
        .files
        .iter()
        .filter(|f| f.facts.source.contains("declare module"))
        .map(|f| f.path.clone())
        .collect();
    let texts = project.texts();
    let held = |path: &str| texts.get(path).copied();
    Reader::new(&resolve, &held, cache, augmenting).exported_declarations(path)
}

/// The import or export declaration a specifier, a clause or `* as ns` lies in.
fn import_declaration_of(file: &ModuleFile, d: usize) -> usize {
    let mut at = file.tree.walk_parent(d);
    while let Some(i) = at {
        if matches!(file.kind(i), "ImportDeclaration" | "ExportDeclaration") {
            return i;
        }
        at = file.tree.walk_parent(i);
    }
    d
}

/// What a module with `export =` exports: the members of what it assigns, merged by name in the
/// order of its declarations: a namespace's exports, a class's static members, an enum's members.
fn members(target: &Sym) -> Vec<(String, Sym)> {
    let (file, nodes) = target.declarations();
    let mut out: Vec<(String, Sym)> = Vec::new();
    let mut add = |name: String, sym: Sym| {
        if !out.iter().any(|(n, _)| *n == name) {
            out.push((name, sym));
        }
    };
    for d in nodes {
        match file.kind(d) {
            "ModuleDeclaration" => {
                if let Some(t) = file.table(d) {
                    for (name, _) in &t.exports {
                        add(
                            name.clone(),
                            Sym::Entry {
                                file: Arc::clone(&file),
                                container: d,
                                exports: true,
                                name: name.clone(),
                            },
                        );
                    }
                }
            }
            "ClassDeclaration" => {
                let mut statics: Vec<(String, Vec<usize>)> = Vec::new();
                let list = file
                    .child_after(d, "OpenBraceToken")
                    .map(|l| file.elements(l))
                    .unwrap_or_default();
                for m in list {
                    if !file.has_modifier(m, "StaticKeyword") {
                        continue;
                    }
                    let Some(name) = file
                        .children(m)
                        .iter()
                        .copied()
                        .find(|&c| matches!(file.kind(c), "Identifier" | "StringLiteral"))
                        .and_then(|n| file.name_text(n))
                    else {
                        continue;
                    };
                    match statics.iter_mut().find(|(n, _)| *n == name) {
                        Some((_, ms)) => ms.push(m),
                        None => statics.push((name, vec![m])),
                    }
                }
                for (name, ms) in statics {
                    add(name, Sym::Nodes(Arc::clone(&file), ms));
                }
            }
            "EnumDeclaration" => {
                let list = file
                    .child_after(d, "OpenBraceToken")
                    .map(|l| file.elements(l))
                    .unwrap_or_default();
                for m in list {
                    if let Some(name) = file.children(m).first().and_then(|&n| file.name_text(n)) {
                        add(name, Sym::Nodes(Arc::clone(&file), vec![m]));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests;
