//! The JSDoc tags that hold other tags, as TypeScript parses them: `@typedef` with its `@property`
//! tags (`parseTypedefTag`), `@callback` and `@overload` with their `@param` and `@returns`
//! (`parseCallbackTag`, `parseOverloadTag`), and the members of a `@param` or `@property` whose type
//! is `Object` (`parseNestedTypeLiteral`).
use super::{Comment, Node, Parsed, Parser, T, TypeEvent};

/// What a tag's child tags are asked to be (`PropertyLikeParse`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Property,
    Parameter,
}

/// A child tag (`tryParseChildTag`).
enum Child {
    /// `@param` or `@property`.
    Member(Node),
    /// `@type`: its type, no more.
    Type(Node),
    Template,
    This(Node),
}

impl Parser<'_> {
    /// `isObjectOrObjectArrayTypeReference` of a type expression: `Object` or `object`, or an array of
    /// either.
    fn object_expression(&self, ty: &Node) -> bool {
        let Node::TypeExpr(_, _, events) = ty else {
            return false;
        };
        let array = |e: &&TypeEvent| matches!(e, TypeEvent::Open("ArrayType", _));
        let arrays = events.iter().take_while(array).count();
        match events[arrays..] {
            [TypeEvent::Leaf("ObjectKeyword", ..), ..] => true,
            [
                TypeEvent::Open("TypeReference", _),
                TypeEvent::Leaf("Identifier", s, e),
                TypeEvent::Close(_),
                ..,
            ] => self.src.get(s as usize..e as usize) == Some("Object"),
            _ => false,
        }
    }

    /// `parseTypedefTag`, after the tag's name (`tag`): the tag's children after it, and its end.
    pub(super) fn typedef_tag(
        &mut self,
        (start, tag_end): (u32, u32),
        margin: i64,
        indent_text: &str,
    ) -> Parsed<(Vec<Node>, u32)> {
        let mut ty = self.try_type()?;
        self.skip_ws_or_asterisk();
        let name = self.name_with_namespace()?;
        self.skip_ws();
        let mut comment = self.tag_comment(margin, None)?;
        let mut literal = None;
        let mut held = false;
        if ty.as_ref().is_none_or(|ty| self.object_expression(ty)) {
            let (mut members, mut child_type) = (Vec::new(), None);
            while let Some(child) = self.child_tag(Target::Property, margin, None)? {
                // The tag it stops at is read, and is no node.
                held |= !matches!(child, Child::Template);
                match child {
                    Child::Template => break,
                    Child::Type(_) if child_type.is_some() => break,
                    Child::Type(ty) => child_type = Some(ty),
                    Child::Member(node) | Child::This(node) => members.push(node),
                }
            }
            if held {
                ty = child_type.filter(|ty| !self.object_expression(ty));
                if ty.is_none() {
                    literal = Some(Node::Doc("JSDocTypeLiteral", start, self.full, members));
                }
            }
        }
        // Where the scanner is after a comment or children; else where the last part ends.
        let end = if held || !matches!(comment, Comment::None) {
            self.full
        } else {
            let last = name.as_ref().or(ty.as_ref());
            last.map_or(tag_end, Node::end)
        };
        if matches!(comment, Comment::None) {
            comment = self.trailing_from(start, end, margin, indent_text)?;
        }
        // `forEachChild`: a type expression before the name, a literal after it.
        let mut children: Vec<Node> = ty.into_iter().chain(name).chain(literal).collect();
        children.extend(comment.nodes());
        Ok((children, end))
    }

    /// `parseCallbackTag` after its name, and `parseOverloadTag`: the signature and the comment, and
    /// the tag's end.
    pub(super) fn signature_tag(
        &mut self,
        start: u32,
        margin: i64,
        indent_text: &str,
    ) -> Parsed<(Vec<Node>, u32)> {
        self.skip_ws();
        let mut comment = self.tag_comment(margin, None)?;
        let signature = self.signature(start, margin)?;
        let signature_end = signature.end();
        if matches!(comment, Comment::None) {
            comment = self.trailing_from(start, self.full, margin, indent_text)?;
        }
        let end = match comment {
            Comment::None => signature_end,
            _ => self.full,
        };
        let mut children = vec![signature];
        children.extend(comment.nodes());
        Ok((children, end))
    }

    /// `parseJSDocSignature`: the `@param` tags that follow, up to another tag, and a `@returns`
    /// right after them. A `@template` ends them, and is read and no node.
    fn signature(&mut self, start: u32, margin: i64) -> Parsed<Node> {
        let mut children = Vec::new();
        while let Some(child) = self.child_tag(Target::Parameter, margin, None)? {
            match child {
                Child::Template => break,
                Child::Type(node) | Child::Member(node) | Child::This(node) => children.push(node),
            }
        }
        let saved = self.save();
        let mut returns = None;
        // The comment before an `@` stops at it, and it is read again.
        if self.tok == T::At && self.next() == T::At {
            let tag = self.tag(margin)?;
            returns = matches!(tag, Node::Doc("JSDocReturnTag", ..)).then_some(tag);
        }
        if returns.is_none() {
            self.restore(saved);
        }
        children.extend(returns);
        Ok(Node::Doc("JSDocSignature", start, self.full, children))
    }

    /// `parseJSDocTypeNameWithNamespace`: `Name`, or `NS.Inner.Name`, a namespace in a namespace.
    pub(super) fn name_with_namespace(&mut self) -> Parsed<Option<Node>> {
        if !matches!(self.tok, T::Ident | T::Private) {
            return Ok(None);
        }
        let name = (self.ts, self.pos);
        self.next();
        if self.text() != "." {
            return Ok(Some(Node::Ident(name.0, name.1)));
        }
        self.next_ordinary()?;
        let body = self.name_with_namespace()?.map(Box::new);
        Ok(Some(Node::Namespace(name, body, self.full)))
    }

    /// `parseNestedTypeLiteral`: the tags right after a tag whose type is `Object`, as long as each
    /// names a member of `parent` (`parent.x`); `None` when none does. The literal and its type
    /// expression run from the first of them to where the last ends.
    pub(super) fn nested_literal(
        &mut self,
        ty: &Node,
        parent: &Node,
        target: Target,
        margin: i64,
    ) -> Parsed<Option<Node>> {
        if !self.object_expression(ty) {
            return Ok(None);
        }
        let parent = self.name_parts(parent);
        let pos = self.full;
        let mut children = Vec::new();
        while let Some(child) = self.child_tag(target, margin, Some(&parent))? {
            // Any other child is read and dropped.
            if let Child::Member(member) = child {
                children.push(member);
            }
        }
        if children.is_empty() {
            return Ok(None);
        }
        let end = self.full;
        Ok(Some(Node::Doc(
            "JSDocTypeExpression",
            pos,
            end,
            vec![Node::Doc("JSDocTypeLiteral", pos, end, children)],
        )))
    }

    /// The names a dotted name is of, as written.
    fn name_parts(&self, name: &Node) -> Vec<String> {
        let text = |(s, e): (u32, u32)| self.src[s as usize..e as usize].trim().to_string();
        match name {
            Node::Ident(s, e) => vec![text((*s, *e))],
            Node::Qualified { left, name, .. } => {
                let mut parts = self.name_parts(left);
                parts.push(text(*name));
                parts
            }
            _ => Vec::new(),
        }
    }

    /// `tryParse(() => parseChildParameterOrPropertyTag(…))`: the next tag that starts a line, or
    /// follows the current token, if it is a child; else the scanner is where it was.
    fn child_tag(
        &mut self,
        target: Target,
        margin: i64,
        parent: Option<&[String]>,
    ) -> Parsed<Option<Child>> {
        let saved = self.save();
        let (mut can_be_tag, mut seen_asterisk) = (true, false);
        let child = loop {
            match self.next() {
                T::At if can_be_tag => break self.child_at(target, margin, parent)?,
                T::At => seen_asterisk = false,
                T::Nl => (can_be_tag, seen_asterisk) = (true, false),
                T::Star => {
                    can_be_tag &= !seen_asterisk;
                    seen_asterisk = true;
                }
                T::Ident => can_be_tag = false,
                T::Eof => break None,
                _ => {}
            }
        };
        if child.is_none() {
            self.restore(saved);
        }
        Ok(child)
    }

    /// `tryParseChildTag`, at an `@`. A `@param` or `@property` whose name is no
    /// `parent.<member>`, where there is a parent, is no child.
    fn child_at(
        &mut self,
        target: Target,
        margin: i64,
        parent: Option<&[String]>,
    ) -> Parsed<Option<Child>> {
        let start = self.full;
        // `parseJSDocIdentifierName`: a missing name (`@>`, `@ x`) is empty, which is no child
        // (finding 5490).
        if self.next() != T::Ident {
            return Ok(None);
        }
        let tag_name = Node::Ident(self.ts, self.pos);
        let name = self.text();
        self.next();
        let indent_text = self.skip_ws_or_asterisk();
        let kind = match (name, target) {
            ("type", Target::Property) => {
                return Ok(Some(Child::Type(self.type_with_or_without_braces(name)?)));
            }
            ("template", _) => {
                self.template_tag(start, margin, &indent_text)?;
                return Ok(Some(Child::Template));
            }
            ("this", _) => {
                let mut children = vec![tag_name];
                children.extend(self.typed_tag(name, start, margin, &indent_text)?);
                let tag = Node::Doc("JSDocThisTag", start, self.full, children);
                return Ok(Some(Child::This(tag)));
            }
            ("prop" | "property", Target::Property) => "JSDocPropertyTag",
            ("arg" | "argument" | "param", Target::Parameter) => "JSDocParameterTag",
            _ => return Ok(None),
        };
        let (own_name, rest) = self.parameter_tag(target, start, margin)?;
        if let Some(parent) = parent {
            let parts = self.name_parts(&own_name);
            if parts.len() < 2 || parts[..parts.len() - 1] != *parent {
                return Ok(None);
            }
        }
        let mut children = vec![tag_name];
        children.extend(rest);
        Ok(Some(Child::Member(Node::Doc(
            kind, start, self.full, children,
        ))))
    }
}
