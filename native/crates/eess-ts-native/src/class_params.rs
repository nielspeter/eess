//! The parameters `acceptParameterOfType()` and `notAcceptParameterOfType()` of `classes()` read
//! (finding 5956's E16): each parameter of ts-morph's `getConstructors()`, then `getMethods()`, then
//! `getSetAccessors()`, in that order, with its member's name (`constructor`, or the member's
//! `getName()`) and its own (`getName()`), and its span (`getStart()`, `getEnd()`, UTF-16), by
//! which the host's checker types it. ts-morph leaves out a constructor or a method with no body
//! but in an ambient context (`getAllMembers`: a declaration file, or the class or an ancestor
//! written `declare`), and keeps an abstract method (`isNodeAmbientOrInAmbientContext`). A rule's
//! classes and the classes a caller holds are named alike (finding 5983).
//!
//! The same for the other two reads of nodes beside the checker (finding 5983): a function's
//! `getParameters()` (`parameters`: each one's name and span) and a class's `getProperties()`
//! (`noAnyProperties()`: each property declaration's span). The host's checker only types each span.

use oxc_ast::ast::{
    BindingPattern, Class, ClassElement, FormalParameter, FormalParameterRest, FormalParameters,
    Function, MethodDefinitionKind, MethodDefinitionType, TSExternalModuleDeclaration,
    TSGlobalDeclaration, TSNamespaceDeclaration,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use serde_json::{Value, json};

/// One parameter: its member's name, its own, and its span in bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassParam {
    pub member: String,
    pub name: String,
    pub span: (u32, u32),
}

/// The parameters of the class of `path` that ends at byte `end`, as ts-morph lists them.
pub fn of_class(path: &str, source: &str, end: u32) -> Result<Vec<ClassParam>, String> {
    let allocator = oxc_allocator::Allocator::default();
    let parsed = crate::reader::json::parse(&allocator, source, path);
    let mut found = Found {
        source,
        end,
        declared: declaration_file(path),
        ambient_depth: 0,
        params: None,
    };
    found.visit_program(&parsed.program);
    found
        .params
        .ok_or_else(|| format!("{path}: no class ends at byte {end}"))
}

/// [`of_class`] as the host is sent them: `[member, name, start, end]`, the span in UTF-16 units.
pub fn sent(path: &str, source: &str, end: u32) -> Result<Value, String> {
    let params = of_class(path, source, end)?;
    let spans = utf16_spans(path, source, params.iter().map(|p| p.span))?;
    let spans = spans.as_array().map_or(&[][..], Vec::as_slice);
    Ok(params
        .iter()
        .zip(spans)
        .map(|(p, s)| json!([p.member, p.name, s[0], s[1]]))
        .collect())
}

/// Each of `spans` (bytes of `source`) in UTF-16 units, as the host is sent them: `[start, end]`.
fn utf16_spans(
    path: &str,
    source: &str,
    spans: impl Iterator<Item = (u32, u32)>,
) -> Result<Value, String> {
    let at = crate::host_view::Utf16At::of(source);
    let utf16 = |b: u32| {
        at.at(b)
            .ok_or_else(|| format!("{path}: an offset past its text"))
    };
    let mut out = Vec::new();
    for (start, end) in spans {
        out.push(json!([utf16(start)?, utf16(end)?]));
    }
    Ok(Value::Array(out))
}

/// The spans of the `k`-th class's property declarations of `file` (ts-morph's `getProperties()`,
/// `noAnyProperties()`), as the host is sent them: its checker types each by its span (finding
/// 5983).
pub fn property_spans(file: &crate::project::File, k: usize) -> Result<Value, String> {
    let class = file
        .facts
        .classes
        .get(k)
        .ok_or_else(|| format!("{}: no class {k}", file.path))?;
    let spans = class.extra.declared.iter().map(|p| (p.start, p.end));
    utf16_spans(&file.path, &file.facts.source, spans)
}

/// Each parameter of `function` (`getParameters()`, a `this` parameter first) as the host is sent
/// it: `[name, start, end]`, the span in UTF-16 units; its checker types each by its span and the
/// engine names it (finding 5983).
pub fn function_params(
    path: &str,
    source: &str,
    function: &crate::functions::FunctionFact,
) -> Result<Value, String> {
    let spans = utf16_spans(path, source, function.params.iter().map(|p| p.span))?;
    let spans = spans.as_array().map_or(&[][..], Vec::as_slice);
    Ok(function
        .params
        .iter()
        .zip(spans)
        .map(|(p, s)| json!([p.name, s[0], s[1]]))
        .collect())
}

/// TypeScript's `isDeclarationFileName`: a declaration extension, or a `.ts` file whose base name
/// holds `.d.`.
fn declaration_file(path: &str) -> bool {
    if [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|e| path.ends_with(e))
    {
        return true;
    }
    let base = path.rsplit('/').next().unwrap_or(path);
    path.ends_with(".ts") && base.contains(".d.")
}

/// Where TypeScript's node of a parameter is: from its first decorator (or modifier) to its end.
pub(crate) fn parameter_span(p: &FormalParameter) -> (u32, u32) {
    let start = p
        .decorators
        .iter()
        .map(|d| d.span.start)
        .fold(p.span.start, u32::min);
    (start, p.span.end)
}

/// [`parameter_span`] of a rest parameter, its `...` included.
pub(crate) fn rest_span(rest: &FormalParameterRest) -> (u32, u32) {
    let start = rest
        .decorators
        .iter()
        .map(|d| d.span.start)
        .fold(rest.span.start, u32::min);
    (start, rest.span.end)
}

struct Found<'s> {
    source: &'s str,
    end: u32,
    declared: bool,
    /// How many `declare` module or namespace declarations the walk is inside.
    ambient_depth: u32,
    params: Option<Vec<ClassParam>>,
}

impl<'a> Visit<'a> for Found<'_> {
    fn visit_ts_namespace_declaration(&mut self, it: &TSNamespaceDeclaration<'a>) {
        self.ambient_depth += u32::from(it.declare);
        walk::walk_ts_namespace_declaration(self, it);
        self.ambient_depth -= u32::from(it.declare);
    }

    fn visit_ts_external_module_declaration(&mut self, it: &TSExternalModuleDeclaration<'a>) {
        self.ambient_depth += u32::from(it.declare);
        walk::walk_ts_external_module_declaration(self, it);
        self.ambient_depth -= u32::from(it.declare);
    }

    fn visit_ts_global_declaration(&mut self, it: &TSGlobalDeclaration<'a>) {
        self.ambient_depth += u32::from(it.declare);
        walk::walk_ts_global_declaration(self, it);
        self.ambient_depth -= u32::from(it.declare);
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        if self.params.is_none() && it.span.end == self.end {
            let ambient = self.declared || it.declare || self.ambient_depth > 0;
            self.params = Some(self.listed(it, ambient));
        }
        walk::walk_class(self, it);
    }
}

impl Found<'_> {
    fn text(&self, start: u32, end: u32) -> String {
        self.source
            .get(start as usize..end as usize)
            .unwrap_or_default()
            .to_string()
    }

    /// The class's parameters: constructors', then methods', then set accessors'.
    fn listed(&self, class: &Class, ambient: bool) -> Vec<ClassParam> {
        let mut ranked: [Vec<ClassParam>; 3] = Default::default();
        for element in &class.body.body {
            let ClassElement::MethodDefinition(m) = element else {
                continue;
            };
            let abstract_ = m.r#type == MethodDefinitionType::TSAbstractMethodDefinition;
            let has_body = m.value.body.is_some();
            let (rank, member) = match m.kind {
                MethodDefinitionKind::Constructor if has_body || ambient => {
                    (0, "constructor".to_string())
                }
                MethodDefinitionKind::Method if has_body || ambient || abstract_ => {
                    let key = m.key.span();
                    (1, self.text(key.start, key.end))
                }
                MethodDefinitionKind::Set => {
                    let key = m.key.span();
                    (2, self.text(key.start, key.end))
                }
                _ => continue,
            };
            ranked[rank].extend(self.parameters(&member, &m.value));
        }
        ranked.into_iter().flatten().collect()
    }

    /// A function's parameters, its `this` parameter first, as TypeScript lists them.
    fn parameters(&self, member: &str, f: &Function) -> Vec<ClassParam> {
        let mut out = Vec::new();
        if let Some(this) = &f.this_param {
            out.push(ClassParam {
                member: member.to_string(),
                name: "this".to_string(),
                span: (this.span.start, this.span.end),
            });
        }
        out.extend(self.formal(member, &f.params));
        out
    }

    fn formal(&self, member: &str, params: &FormalParameters) -> Vec<ClassParam> {
        let mut out = Vec::new();
        for p in &params.items {
            out.push(ClassParam {
                member: member.to_string(),
                name: self.name(&p.pattern),
                span: parameter_span(p),
            });
        }
        if let Some(rest) = &params.rest {
            out.push(ClassParam {
                member: member.to_string(),
                name: self.name(&rest.rest.argument),
                span: rest_span(rest),
            });
        }
        out
    }

    fn name(&self, pattern: &BindingPattern) -> String {
        let span = pattern.span();
        self.text(span.start, span.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(path: &str, text: &str, class: &str) -> Vec<(String, String, String)> {
        let at = text.find(class).unwrap();
        let end = at + text[at..].find("\n}\n").unwrap() + 2;
        of_class(path, text, end as u32)
            .unwrap()
            .into_iter()
            .map(|p| {
                (
                    p.member,
                    p.name,
                    text[p.span.0 as usize..p.span.1 as usize].to_string(),
                )
            })
            .collect()
    }

    fn s(v: &[(&str, &str, &str)]) -> Vec<(String, String, String)> {
        v.iter()
            .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()))
            .collect()
    }

    #[test]
    fn overloads_are_left_out_but_in_an_ambient_class_and_an_abstract_method_kept() {
        let text = "export declare class Ambient {\n  constructor(n: number)\n  m(a: number): void\n  set v(x: number)\n}\nexport class Over {\n  constructor(n: number)\n  constructor(x: number | string) {}\n  m(a: number): void\n  m(c: number | string): void {}\n  get v(): number { return 1 }\n  set v(x: number) {}\n}\nexport abstract class Abs {\n  abstract run(job: number): void\n  constructor(@d() private readonly id: string, { a }: { a: boolean }, ...rest: boolean[]) {}\n  ping(this: Abs, n?: number = 1): void {}\n}\n";
        assert_eq!(
            listed("/p/a.ts", text, "class Ambient"),
            s(&[
                ("constructor", "n", "n: number"),
                ("m", "a", "a: number"),
                ("v", "x", "x: number"),
            ])
        );
        assert_eq!(
            listed("/p/a.ts", text, "class Over"),
            s(&[
                ("constructor", "x", "x: number | string"),
                ("m", "c", "c: number | string"),
                ("v", "x", "x: number"),
            ])
        );
        assert_eq!(
            listed("/p/a.ts", text, "class Abs"),
            s(&[
                ("constructor", "id", "@d() private readonly id: string"),
                ("constructor", "{ a }", "{ a }: { a: boolean }"),
                ("constructor", "rest", "...rest: boolean[]"),
                ("run", "job", "job: number"),
                ("ping", "this", "this: Abs"),
                ("ping", "n", "n?: number = 1"),
            ])
        );
    }

    /// The text of each `[…, start, end]` the host is sent (UTF-16 units of `text`).
    fn texts(text: &str, sent: &Value) -> Vec<String> {
        let utf16: Vec<u16> = text.encode_utf16().collect();
        sent.as_array()
            .unwrap()
            .iter()
            .map(|p| {
                let p = p.as_array().unwrap();
                let at = |k: usize| p[p.len() - k].as_u64().unwrap() as usize;
                String::from_utf16(&utf16[at(2)..at(1)]).unwrap()
            })
            .collect()
    }

    fn file(path: &str, text: &str) -> crate::project::File {
        let facts =
            crate::reader::read_held(path, text.to_string(), &crate::reader::Matchers::none());
        crate::project::File::read(path.to_string(), Vec::new(), facts)
    }

    #[test]
    fn a_function_s_parameters_are_sent_by_name_and_span() {
        // A character outside ASCII before them: the spans are UTF-16 units, as ts-morph counts.
        let text = "const é = 1\nexport function f(this: Window, @d() { a }: { a: string }, n = 1, ...rest: string[]): void {}\nexport const g = (s?: string) => s\n";
        let f = file("/p/f.ts", text);
        let sent: Vec<Value> = f
            .functions()
            .iter()
            .map(|fact| function_params("/p/f.ts", text, fact).unwrap())
            .collect();
        let names = |v: &Value| -> Vec<String> {
            v.as_array()
                .unwrap()
                .iter()
                .map(|p| p[0].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(names(&sent[0]), ["this", "{ a }", "n", "rest"]);
        assert_eq!(
            texts(text, &sent[0]),
            [
                "this: Window",
                "@d() { a }: { a: string }",
                "n = 1",
                "...rest: string[]"
            ]
        );
        assert_eq!(names(&sent[1]), ["s"]);
        assert_eq!(texts(text, &sent[1]), ["s?: string"]);
    }

    #[test]
    fn a_class_s_property_declarations_are_sent_by_span() {
        let text = "const é = 1\nexport class P {\n  @d() static a: any = 1;\n  #b = make()\n  constructor(public c: any) {}\n  get k(): any { return 1 }\n  readonly e?: string\n}\n";
        let f = file("/p/p.ts", text);
        let sent = property_spans(&f, 0).unwrap();
        assert_eq!(
            texts(text, &sent),
            [
                "@d() static a: any = 1;",
                "#b = make()",
                "readonly e?: string"
            ]
        );
        assert!(property_spans(&f, 1).is_err());
    }

    #[test]
    fn a_declaration_file_or_a_declared_namespace_is_ambient() {
        let text = "export class D {\n  constructor(n: number)\n  m(q: number): void\n}\n";
        assert_eq!(listed("/p/d.d.mts", text, "class D").len(), 2);
        assert_eq!(listed("/p/d.ts", text, "class D").len(), 0);
        let text = "declare namespace N {\n  class D {\n    m(q: number): void\n  }\n}\n";
        let end = text.find("  }\n").unwrap() as u32 + 3;
        assert_eq!(of_class("/p/n.ts", text, end).unwrap().len(), 1);
        assert!(of_class("/p/n.ts", text, 2).is_err());
    }
}
