//! `@import` as TypeScript parses it (`parseImportTag`): the clause of an import declaration, its
//! module and its attributes, read by the ordinary scanner, which passes over a line's leading `*`
//! while it reads what the braces or the `* as` hold (`setSkipJsDocLeadingAsterisks`).
//!
//! What TypeScript reads there with an error (words after `@import` that are no import, a module that
//! is no string) is declined by name: it makes an expression of them, with nodes that end before they
//! start.
use super::{Emitter, Node, Parsed, Parser, T, reserved_word};

/// A name or a string where it stands: its start and its end.
type Span = (u32, u32);

/// `ImportClause`, from where its first token's trivia starts.
#[derive(Clone)]
pub(in crate::ts_kinds) struct Clause {
    span: Span,
    default: Option<Span>,
    bindings: Option<Bindings>,
}

#[derive(Clone)]
enum Bindings {
    /// `* as name`.
    Namespace { start: u32, name: Span },
    /// `{ … }`: its span, its specifiers, and where their list ends (after a last comma).
    Named {
        span: Span,
        specifiers: Vec<Named>,
        list_end: u32,
    },
}

/// `ImportSpecifier`, or `ImportAttribute`: its span and the names in it, each with whether it is a
/// string.
#[derive(Clone)]
struct Named {
    span: Span,
    names: Vec<(Span, bool)>,
}

/// `ImportAttributes`, from where its keyword's trivia starts.
#[derive(Clone)]
pub(in crate::ts_kinds) struct Attributes {
    from: u32,
    span: Span,
    entries: Vec<Named>,
    open: u32,
    list_end: u32,
}

impl Clause {
    pub(super) fn start(&self) -> u32 {
        self.span.0
    }

    pub(super) fn end(&self) -> u32 {
        self.span.1
    }
}

impl Attributes {
    pub(super) fn start(&self) -> u32 {
        self.span.0
    }

    pub(super) fn end(&self) -> u32 {
        self.span.1
    }
}

const CLAUSE: &str = "a JSDoc @import whose clause is no import's";
const MODULE: &str = "a JSDoc @import whose module is no string";
const ATTRIBUTES: &str = "a JSDoc @import whose attributes are no import's";

impl Parser<'_> {
    /// `parseImportTag`, after the tag's name: the clause, the module, the attributes.
    pub(super) fn import_tag(&mut self) -> Parsed<Vec<Node>> {
        let mut nodes = Vec::new();
        let from = self.full;
        let named = self.tok == T::Ident && !reserved_word(self.text());
        if named || matches!(self.tok, T::Star | T::LBrace) {
            let default = if named {
                Some(self.identifier()?)
            } else {
                None
            };
            nodes.push(Node::Clause(self.import_clause(from, default)?));
            if self.text() != "from" {
                return Err(CLAUSE.to_string());
            }
            self.next_ordinary()?;
        }
        if !self.at_string() {
            return Err(MODULE.to_string());
        }
        nodes.push(Node::Doc("StringLiteral", self.full, self.pos, Vec::new()));
        self.next_ordinary()?;
        if matches!(self.text(), "with" | "assert") && !self.newline_before {
            nodes.push(Node::Attributes(self.import_attributes()?));
        }
        Ok(nodes)
    }

    /// The current token is a string, closed on its line.
    fn at_string(&self) -> bool {
        let text = self.text();
        text.len() > 1 && text.starts_with(['"', '\'']) && text.ends_with(&text[..1])
    }

    /// `parseImportClause`.
    fn import_clause(&mut self, from: u32, default: Option<Span>) -> Parsed<Clause> {
        let mut bindings = None;
        let comma = default.is_some() && self.tok == T::Comma;
        if comma {
            self.next_ordinary()?;
        }
        if default.is_none() || comma {
            self.skip_asterisks = true;
            let read = if self.tok == T::Star {
                self.namespace_import()
            } else {
                self.named_imports()
            };
            self.skip_asterisks = false;
            bindings = Some(read?);
        }
        Ok(Clause {
            span: (from, self.full),
            default,
            bindings,
        })
    }

    fn namespace_import(&mut self) -> Parsed<Bindings> {
        let start = self.ts;
        self.next_ordinary()?;
        if self.text() != "as" {
            return Err(CLAUSE.to_string());
        }
        self.next_ordinary()?;
        if self.tok != T::Ident || reserved_word(self.text()) {
            return Err(CLAUSE.to_string());
        }
        let name = (self.ts, self.pos);
        self.next_ordinary()?;
        Ok(Bindings::Namespace { start, name })
    }

    fn named_imports(&mut self) -> Parsed<Bindings> {
        let start = self.ts;
        let (specifiers, list_end) = self.braced_list(CLAUSE, Self::import_specifier)?;
        Ok(Bindings::Named {
            span: (start, self.full),
            specifiers,
            list_end,
        })
    }

    /// `{ element, … }` at its `{`, a comma after the last one allowed: the elements, where their
    /// list ends, and the token after the `}` read.
    fn braced_list(
        &mut self,
        no: &str,
        element: fn(&mut Self) -> Parsed<Named>,
    ) -> Parsed<(Vec<Named>, u32)> {
        if self.tok != T::LBrace {
            return Err(no.to_string());
        }
        self.next_ordinary()?;
        let mut elements = Vec::new();
        while self.tok != T::RBrace {
            elements.push(element(self)?);
            if self.tok == T::Comma {
                self.next_ordinary()?;
            } else if self.tok != T::RBrace {
                return Err(no.to_string());
            }
        }
        let list_end = self.full;
        self.next_ordinary()?;
        Ok((elements, list_end))
    }

    /// A name, a keyword's too, or a string (`parseModuleExportName`), the next token read.
    fn export_name(&mut self, no: &str) -> Parsed<(Span, bool)> {
        let string = self.at_string();
        if self.tok != T::Ident && !string {
            return Err(no.to_string());
        }
        let name = ((self.ts, self.pos), string);
        self.next_ordinary()?;
        Ok(name)
    }

    /// `parseImportOrExportSpecifier`: `type` before a name is a keyword, and is a name before
    /// what is none, or before one `as` and a name.
    fn import_specifier(&mut self) -> Parsed<Named> {
        let start = self.ts;
        let is_type = self.text() == "type";
        let first = self.export_name(CLAUSE)?;
        let as_next = |me: &Self| me.text() == "as";
        let can_name = |me: &Self| me.tok == T::Ident || me.at_string();
        let mut names = vec![first];
        let mut renamed = as_next(self);
        if is_type && renamed {
            let first_as = self.export_name(CLAUSE)?;
            if as_next(self) {
                let second_as = self.export_name(CLAUSE)?;
                names = if can_name(self) {
                    vec![first_as, self.export_name(CLAUSE)?]
                } else {
                    vec![first, second_as]
                };
            } else if can_name(self) {
                names.push(self.export_name(CLAUSE)?);
            } else {
                names = vec![first_as];
            }
            renamed = false;
        } else if is_type && can_name(self) {
            names = vec![self.export_name(CLAUSE)?];
            renamed = as_next(self);
        }
        if renamed {
            self.next_ordinary()?;
            names.push(self.export_name(CLAUSE)?);
        }
        if names.last().is_some_and(|(_, string)| *string) {
            return Err(CLAUSE.to_string());
        }
        Ok(Named {
            span: (start, self.full),
            names,
        })
    }

    /// `parseImportAttributes`, at `with` or `assert`.
    fn import_attributes(&mut self) -> Parsed<Attributes> {
        let (from, start) = (self.full, self.ts);
        self.next_ordinary()?;
        let open = self.ts;
        let (entries, list_end) = self.braced_list(ATTRIBUTES, |me| {
            let start = me.ts;
            let name = me.export_name(ATTRIBUTES)?;
            if me.text() != ":" {
                return Err(ATTRIBUTES.to_string());
            }
            me.next_ordinary()?;
            if !me.at_string() {
                return Err(ATTRIBUTES.to_string());
            }
            let value = me.export_name(ATTRIBUTES)?;
            Ok(Named {
                span: (start, me.full),
                names: vec![name, value],
            })
        })?;
        Ok(Attributes {
            from,
            span: (start, self.full),
            entries,
            open,
            list_end,
        })
    }
}

impl Emitter<'_, '_> {
    /// Its tokens are scanned as a JSDoc type's are: a line's leading `*` before a node is that
    /// node's, a token where an identifier or a token comes after it.
    pub(super) fn import_clause_tag(&mut self, clause: &Clause) {
        self.typed.push(clause.span);
        self.open("ImportClause", clause.span.0);
        if let Some((s, e)) = clause.default {
            self.leaf("Identifier", s, e);
        }
        match &clause.bindings {
            Some(Bindings::Namespace { start, name }) => {
                self.open("NamespaceImport", *start);
                self.leaf("Identifier", name.0, name.1);
                self.close(name.1);
            }
            Some(Bindings::Named {
                span,
                specifiers,
                list_end,
            }) => {
                self.open("NamedImports", span.0);
                self.named_list("ImportSpecifier", span.0 + 1, specifiers, *list_end);
                self.close(span.1);
            }
            None => {}
        }
        self.close(clause.span.1);
    }

    pub(super) fn import_attributes_tag(&mut self, attributes: &Attributes) {
        let (start, end) = attributes.span;
        self.typed.push((attributes.from, end));
        self.open("ImportAttributes", start);
        let entries = &attributes.entries;
        self.named_list(
            "ImportAttribute",
            attributes.open + 1,
            entries,
            attributes.list_end,
        );
        self.close(end);
    }

    /// The list of a pair of braces, from after the first, each element's names in it.
    fn named_list(&mut self, kind: &'static str, open: u32, elements: &[Named], list_end: u32) {
        let first = elements.first().map_or(open, |n| n.span.0);
        self.open("SyntaxList", first);
        for element in elements {
            self.open(kind, element.span.0);
            for &((s, e), string) in &element.names {
                self.leaf(
                    if string {
                        "StringLiteral"
                    } else {
                        "Identifier"
                    },
                    s,
                    e,
                );
            }
            self.close(element.span.1);
        }
        self.close(if elements.is_empty() { open } else { list_end });
    }
}
