//! What eess-ts's model adapters that wrap one node at a time answer of it (finding 5630):
//! `fromFunctionDeclaration`, `fromFunctionInitializerDeclaration`, `fromMethodDeclaration` and
//! `fromCallableNode` (a callback `extractCallbacks` hands back). The host asks once per file and
//! its text, finds the caller's node by its kind and span, and wraps it in these facts, as
//! `collectFunctions()` wraps what the engine collected (finding 5320); nothing is read off the
//! node in JavaScript.

use std::collections::{HashMap, HashSet};

use oxc_ast::ast::{
    Class, ClassElement, Declaration, ExportDefaultDeclarationKind, Expression, Function,
    FunctionType, MethodDefinitionKind, ModuleExportName, ObjectProperty, Program, PropertyKey,
    PropertyKind, Statement, TSAccessibility, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxc_syntax::scope::ScopeFlags;
use serde_json::{Value, json};

use super::{Called, Held};

/// A function-like node of the file and what the adapter wrapping it answers.
struct Fact {
    kind: &'static str,
    start: u32,
    end: u32,
    /// `getName()`: a declaration's own name; a method's `Class.method`.
    name: Option<String>,
    /// A method's own name (`getName()` of the node), as a callback's name is read.
    method: Option<String>,
    exported: bool,
    is_async: bool,
    /// `getScope()`: `public`, `protected` or `private`.
    scope: &'static str,
}

/// The facts of every node of a file an adapter wraps.
struct Facts<'s> {
    source: &'s str,
    /// The names of the file's own declarations `export { … }` and `export default …` name, which
    /// ts-morph's `isExported()` counts by the file's symbol.
    exported_names: HashSet<String>,
    /// The start of each declaration of the file's top level, which those names can name.
    top: HashSet<u32>,
    /// The start of each declaration written with `export`, and where its statement starts (the
    /// compiler's node of a function declaration holds its `export` and `default`).
    keyword: HashMap<u32, u32>,
    declaration_file: bool,
    /// A class expression a binding holds directly, by its start: the binding's name.
    binding: Option<(u32, Option<String>)>,
    /// The start of a function that is a method's value, which is no function expression.
    method_value: Option<u32>,
    out: Vec<Fact>,
}

/// `getScope()` of a class member: its access modifier, `public` where it has none.
fn scope_of(accessibility: Option<TSAccessibility>) -> &'static str {
    match accessibility {
        Some(TSAccessibility::Protected) => "protected",
        Some(TSAccessibility::Private) => "private",
        _ => "public",
    }
}

impl Facts<'_> {
    fn text(&self, span: oxc_span::Span) -> &str {
        &self.source[span.start as usize..span.end as usize]
    }

    /// `getName()` of a member named by `key`: the key as written; a computed one in brackets.
    fn key(&self, key: &PropertyKey) -> String {
        crate::computed_key::name_as_written(self.source, key)
    }

    /// `isExported()` of a declaration starting at `start` named `name`: written with `export`,
    /// or of the top level and named by the file's exports.
    fn exported(&self, start: u32, name: Option<&str>) -> bool {
        self.keyword.contains_key(&start)
            || (self.top.contains(&start) && name.is_some_and(|n| self.exported_names.contains(n)))
    }

    /// The members of a class `fromMethodDeclaration` wraps: its methods, named by the class's own
    /// name, else the binding that holds it, else `<anonymous>`; exported where the class is a
    /// declaration that is.
    fn class(&mut self, class: &Class) {
        let start = class.span.start;
        let binding = self
            .binding
            .take()
            .filter(|(at, _)| *at == start)
            .and_then(|(_, name)| name);
        let name = class.id.as_ref().map(|id| id.name.as_str().to_string());
        let owner = name
            .clone()
            .or(binding)
            .unwrap_or_else(|| "<anonymous>".to_string());
        let exported = class.is_declaration() && self.exported(start, name.as_deref());
        for element in &class.body.body {
            let ClassElement::MethodDefinition(m) = element else {
                continue;
            };
            let kind = match m.kind {
                MethodDefinitionKind::Method => "MethodDeclaration",
                MethodDefinitionKind::Get => "GetAccessor",
                MethodDefinitionKind::Set => "SetAccessor",
                MethodDefinitionKind::Constructor => continue,
            };
            let start = m
                .decorators
                .iter()
                .map(|d| d.span.start)
                .min()
                .map_or(m.span.start, |d| d.min(m.span.start));
            let key = self.key(&m.key);
            let method = kind == "MethodDeclaration";
            self.out.push(Fact {
                kind,
                start,
                end: m.span.end,
                name: method.then(|| format!("{owner}.{key}")),
                method: method.then_some(key),
                exported,
                is_async: method && m.value.r#async,
                scope: scope_of(m.accessibility),
            });
        }
    }

    /// An object literal's method or accessor, which `fromMethodDeclaration` names by no class.
    fn object_method(&mut self, p: &ObjectProperty) {
        let Expression::FunctionExpression(f) = &p.value else {
            return;
        };
        let kind = match p.kind {
            PropertyKind::Init => "MethodDeclaration",
            PropertyKind::Get => "GetAccessor",
            PropertyKind::Set => "SetAccessor",
        };
        let key = self.key(&p.key);
        let method = kind == "MethodDeclaration";
        self.out.push(Fact {
            kind,
            start: p.span.start,
            end: p.span.end,
            name: method.then(|| format!("<anonymous>.{key}")),
            method: method.then_some(key),
            exported: false,
            is_async: method && f.r#async,
            scope: "public",
        });
        self.method_value = Some(f.span.start);
    }
}

impl<'a> Visit<'a> for Facts<'_> {
    fn visit_program(&mut self, program: &Program<'a>) {
        let bare = crate::reader::exports_what_it_declares(self.declaration_file, program);
        for statement in &program.body {
            let declaration = match statement {
                Statement::ExportNamedDeclaration(e) => {
                    for specifier in &e.specifiers {
                        if let ModuleExportName::IdentifierReference(local) = &specifier.local {
                            self.exported_names.insert(local.name.as_str().to_string());
                        }
                    }
                    None
                }
                Statement::ExportDeclaration(e) => Some(e.declaration.span()),
                Statement::ExportDefaultDeclaration(e) => match &e.declaration {
                    ExportDefaultDeclarationKind::Identifier(local) => {
                        self.exported_names.insert(local.name.as_str().to_string());
                        None
                    }
                    ExportDefaultDeclarationKind::FunctionDeclaration(f) => Some(f.span),
                    ExportDefaultDeclarationKind::ClassDeclaration(c) => Some(c.span),
                    _ => None,
                },
                other => Some(other.span()),
            };
            if let Some(span) = declaration {
                self.top.insert(span.start);
            }
            // With no `export` before it, the declaration is the statement (bug 1165).
            if bare && let Some(declaration) = statement.as_declaration() {
                let start = declaration.span().start;
                self.keyword.insert(start, start);
            }
        }
        walk::walk_program(self, program);
    }

    fn visit_export_declaration(&mut self, it: &oxc_ast::ast::ExportDeclaration<'a>) {
        let start = match &it.declaration {
            Declaration::FunctionDeclaration(f) => Some(f.span.start),
            Declaration::ClassDeclaration(c) => Some(c.span.start),
            Declaration::VariableDeclaration(v) => Some(v.span.start),
            _ => None,
        };
        if let Some(start) = start {
            self.keyword.insert(start, it.span.start);
        }
        walk::walk_export_declaration(self, it);
    }

    fn visit_export_default_declaration(
        &mut self,
        it: &oxc_ast::ast::ExportDefaultDeclaration<'a>,
    ) {
        let start = match &it.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => Some(f.span.start),
            ExportDefaultDeclarationKind::ClassDeclaration(c) => Some(c.span.start),
            _ => None,
        };
        if let Some(start) = start {
            self.keyword.insert(start, it.span.start);
        }
        walk::walk_export_default_declaration(self, it);
    }

    fn visit_variable_declaration(&mut self, it: &oxc_ast::ast::VariableDeclaration<'a>) {
        let exported = self.keyword.contains_key(&it.span.start);
        for declarator in &it.declarations {
            self.declarator(declarator, exported);
        }
        walk::walk_variable_declaration(self, it);
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        match it.r#type {
            FunctionType::FunctionDeclaration | FunctionType::TSDeclareFunction => {
                let name = it.id.as_ref().map(|id| id.name.as_str().to_string());
                let start = it.span.start;
                self.out.push(Fact {
                    kind: "FunctionDeclaration",
                    start: self.keyword.get(&start).copied().unwrap_or(start),
                    end: it.span.end,
                    exported: self.exported(start, name.as_deref()),
                    name,
                    method: None,
                    is_async: it.r#async,
                    scope: "public",
                });
            }
            FunctionType::FunctionExpression if self.method_value != Some(it.span.start) => {
                self.out.push(Fact {
                    kind: "FunctionExpression",
                    start: it.span.start,
                    end: it.span.end,
                    name: it.id.as_ref().map(|id| id.name.as_str().to_string()),
                    method: None,
                    exported: false,
                    is_async: it.r#async,
                    scope: "public",
                });
            }
            _ => {}
        }
        walk::walk_function(self, it, flags);
    }

    fn visit_arrow_function_expression(&mut self, it: &oxc_ast::ast::ArrowFunctionExpression<'a>) {
        self.out.push(Fact {
            kind: "ArrowFunction",
            start: it.span.start,
            end: it.span.end,
            name: None,
            method: None,
            exported: false,
            is_async: it.r#async,
            scope: "public",
        });
        walk::walk_arrow_function_expression(self, it);
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        if let Some(Expression::ClassExpression(c)) = &it.init {
            self.binding = Some((c.span.start, Some(self.text(it.id.span()).to_string())));
        }
        walk::walk_variable_declarator(self, it);
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        self.class(it);
        walk::walk_class(self, it);
    }

    fn visit_property_definition(&mut self, it: &oxc_ast::ast::PropertyDefinition<'a>) {
        if let Some(Expression::ClassExpression(c)) = &it.value {
            self.binding = Some((c.span.start, Some(self.key(&it.key))));
        }
        walk::walk_property_definition(self, it);
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        if it.method || it.kind != PropertyKind::Init {
            self.object_method(it);
        } else if let Expression::ClassExpression(c) = &it.value {
            // `owningBindingName` of a property: a string key's value, no name for a computed one,
            // else the key as written.
            let name = match &it.key {
                PropertyKey::StaticStringLiteral(s) => {
                    Some(s.value.as_str().unwrap_or_default().to_string())
                }
                key if crate::computed_key::plain_key(key) => {
                    Some(self.text(key.span()).to_string())
                }
                _ => None,
            };
            self.binding = Some((c.span.start, name));
        }
        walk::walk_object_property(self, it);
    }
}

impl Facts<'_> {
    /// A variable that holds a function, directly or behind its wrappers, as
    /// `fromFunctionInitializerDeclaration` wraps it: named by its binding as written, exported
    /// where its statement is written with `export`, async where its function is.
    fn declarator(&mut self, declarator: &VariableDeclarator, exported: bool) {
        let name = self.text(declarator.id.span()).to_string();
        let is_async = match declarator.init.as_ref().map(crate::functions::unwrapped) {
            Some(Expression::ArrowFunctionExpression(f)) => f.r#async,
            Some(Expression::FunctionExpression(f)) => f.r#async,
            _ => return,
        };
        self.out.push(Fact {
            kind: "VariableDeclaration",
            start: declarator.span.start,
            end: declarator.span.end,
            name: Some(name),
            method: None,
            exported,
            is_async,
            scope: "public",
        });
    }
}

/// `functionFactsOf(sourceFile)`: each function-like node of the file a model adapter wraps (a
/// function declaration, a variable holding a function, a method or an accessor of a class or an
/// object literal, an arrow, a function expression), by its kind and its span in UTF-16 code units
/// (`getStart()`, `getEnd()`), with `getName()`, the method's own name, `isExported()`,
/// `isAsync()` and `getScope()` as the adapter answers them.
pub(super) fn function_facts(held: &Held) -> Result<Called, String> {
    let facts = super::models::parsed(held, |program, _| {
        let mut facts = Facts {
            source: &held.file.text,
            exported_names: HashSet::new(),
            top: HashSet::new(),
            keyword: HashMap::new(),
            declaration_file: crate::project::is_declaration_file(&held.file.path),
            binding: None,
            method_value: None,
            out: Vec::new(),
        };
        facts.visit_program(program);
        Ok(facts.out)
    })?;
    let utf16 = crate::host_view::utf16_offsets(&held.file.text);
    let at = |byte: u32| utf16.get(byte as usize).copied().unwrap_or_default();
    let found: Vec<Value> = facts
        .iter()
        .map(|f| {
            json!({
                "kind": f.kind,
                "start": at(f.start),
                "end": at(f.end),
                "name": f.name,
                "method": f.method,
                "exported": f.exported,
                "async": f.is_async,
                "scope": f.scope,
            })
        })
        .collect();
    Ok(Called::Value(Value::Array(found), String::new()))
}
