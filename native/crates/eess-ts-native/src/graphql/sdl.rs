//! What `graphql`'s `buildSchema(sdl)` (graphql 16.13.2, the version eess-ts runs) builds of a
//! schema, as much of it as eess-ts's schema rules read: every named type that has fields (object,
//! interface, input object) in `getTypeMap()` order, its fields in order, each field's printed
//! type and its arguments' names.
//!
//! A subset of the language is read, and everything outside it is declined by a named reason:
//! type, interface, input, enum, scalar and union definitions with descriptions, `implements`,
//! arguments with default values, list and non-null types, and `@deprecated` (bare or with a string
//! `reason`) where graphql allows it. Inside the subset, every input `buildSchema` rejects (a syntax
//! error, or a rule of `specifiedSDLRules`: a duplicate type, field, argument, enum value or object
//! field name, an unknown type) is declined too, so this reader never answers where graphql throws.
//! eess-ts's own error text for such an input is not ported.
//!
//! The order: `buildASTSchema` hands `GraphQLSchema` the types in declaration order, and its
//! constructor re-adds each of them in that order (the scalars it inserts between them have no
//! fields), so the declared types keep their declaration order.
use std::collections::HashSet;

/// A type with fields, as eess-ts's `SchemaElement` reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeDef {
    pub name: String,
    pub fields: Vec<FieldDef>,
}

/// One field: its name, its type as `String(type)` prints it (`[User!]!`), and its arguments'
/// names; `None` for a field of an input object, which has no `args` at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldDef {
    pub name: String,
    pub ty: String,
    pub args: Option<Vec<String>>,
}

/// The standard scalars: always known, and a definition of one is not read (`buildSchema` keeps
/// the standard type in its place).
const STANDARD: [&str; 5] = ["String", "Int", "Float", "Boolean", "ID"];

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Name(String),
    Punct(char),
    /// An int or a float; its text is never read.
    Number,
    /// A string or a block string; its value is never read.
    Str,
    Eof,
}

fn decline(why: impl Into<String>) -> String {
    format!("a GraphQL schema this reader declines: {}", why.into())
}

/// The lexer of `graphql/language/lexer.js`, for the tokens the type-system subset uses.
struct Lexer {
    chars: Vec<char>,
    at: usize,
}

impl Lexer {
    fn new(source: &str) -> Self {
        Lexer {
            chars: source.chars().collect(),
            at: 0,
        }
    }

    fn peek_at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn next_token(&mut self) -> Result<Token, String> {
        while let Some(c) = self.peek_at(self.at) {
            match c {
                '\u{feff}' | '\t' | ' ' | ',' | '\n' | '\r' => self.at += 1,
                '#' => {
                    // A comment runs to the end of the line.
                    while let Some(c) = self.peek_at(self.at) {
                        if c == '\n' || c == '\r' {
                            break;
                        }
                        self.at += 1;
                    }
                }
                '!' | '&' | '(' | ')' | ':' | '=' | '@' | '[' | ']' | '{' | '|' | '}' => {
                    self.at += 1;
                    return Ok(Token::Punct(c));
                }
                '"' => return self.string(),
                '-' | '0'..='9' => return self.number(),
                'a'..='z' | 'A'..='Z' | '_' => {
                    let start = self.at;
                    while self
                        .peek_at(self.at)
                        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        self.at += 1;
                    }
                    return Ok(Token::Name(self.chars[start..self.at].iter().collect()));
                }
                '$' => return Err(decline("a variable (`$`), which only an operation has")),
                '.' => return Err(decline("a spread (`...`), which only an operation has")),
                other => return Err(decline(format!("the character {other:?}"))),
            }
        }
        Ok(Token::Eof)
    }

    fn string(&mut self) -> Result<Token, String> {
        if self.peek_at(self.at + 1) == Some('"') && self.peek_at(self.at + 2) == Some('"') {
            // A block string, closed by `"""`; `\"""` is an escaped triple quote.
            self.at += 3;
            loop {
                match self.peek_at(self.at) {
                    None => return Err(decline("an unterminated block string")),
                    Some('"')
                        if self.peek_at(self.at + 1) == Some('"')
                            && self.peek_at(self.at + 2) == Some('"') =>
                    {
                        self.at += 3;
                        return Ok(Token::Str);
                    }
                    Some('\\')
                        if self.peek_at(self.at + 1) == Some('"')
                            && self.peek_at(self.at + 2) == Some('"')
                            && self.peek_at(self.at + 3) == Some('"') =>
                    {
                        self.at += 4;
                    }
                    Some(_) => self.at += 1,
                }
            }
        }
        self.at += 1;
        loop {
            match self.peek_at(self.at) {
                None | Some('\n' | '\r') => return Err(decline("an unterminated string")),
                Some('"') => {
                    self.at += 1;
                    return Ok(Token::Str);
                }
                Some('\\') => match self.peek_at(self.at + 1) {
                    Some('"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't') => self.at += 2,
                    Some('u') => return Err(decline("a `\\u` escape in a string")),
                    _ => return Err(decline("an invalid escape in a string")),
                },
                Some(_) => self.at += 1,
            }
        }
    }

    /// `readNumber`: `-`? (`0` | [1-9][0-9]*) (`.` [0-9]+)? ([eE] [+-]? [0-9]+)?, not followed by
    /// `.` or a name start.
    fn number(&mut self) -> Result<Token, String> {
        let invalid = || Err(decline("an invalid number"));
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        if self.peek_at(self.at) == Some('-') {
            self.at += 1;
        }
        if self.peek_at(self.at) == Some('0') {
            self.at += 1;
            if digit(self.peek_at(self.at)) {
                return invalid();
            }
        } else if !self.digits() {
            return invalid();
        }
        if self.peek_at(self.at) == Some('.') {
            self.at += 1;
            if !self.digits() {
                return invalid();
            }
        }
        if matches!(self.peek_at(self.at), Some('e' | 'E')) {
            self.at += 1;
            if matches!(self.peek_at(self.at), Some('+' | '-')) {
                self.at += 1;
            }
            if !self.digits() {
                return invalid();
            }
        }
        if self
            .peek_at(self.at)
            .is_some_and(|c| c == '.' || c == '_' || c.is_ascii_alphabetic())
        {
            return invalid();
        }
        Ok(Token::Number)
    }

    /// One or more digits; `false` when there is none.
    fn digits(&mut self) -> bool {
        let start = self.at;
        while self.peek_at(self.at).is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        self.at > start
    }
}

/// A definition as read: its kind, name and what it references and declares.
struct Definition {
    name: String,
    /// Object, interface or input object: the types with fields.
    fields: Option<Vec<FieldDef>>,
    /// Field, argument and input-field names that must be unique, per scope.
    scopes: Vec<(String, Vec<String>)>,
    /// The named types it references.
    references: Vec<String>,
}

struct Parser {
    lexer: Lexer,
    token: Token,
}

impl Parser {
    fn new(source: &str) -> Result<Self, String> {
        let mut lexer = Lexer::new(source);
        let token = lexer.next_token()?;
        Ok(Parser { lexer, token })
    }

    fn advance(&mut self) -> Result<Token, String> {
        let next = self.lexer.next_token()?;
        Ok(std::mem::replace(&mut self.token, next))
    }

    fn is_punct(&self, c: char) -> bool {
        self.token == Token::Punct(c)
    }

    fn skip_punct(&mut self, c: char) -> Result<bool, String> {
        if self.is_punct(c) {
            self.advance()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn expect_punct(&mut self, c: char) -> Result<(), String> {
        if self.skip_punct(c)? {
            Ok(())
        } else {
            Err(decline(format!("a syntax error (`{c}` expected)")))
        }
    }

    fn name(&mut self) -> Result<String, String> {
        match self.advance()? {
            Token::Name(name) => Ok(name),
            _ => Err(decline("a syntax error (a name expected)")),
        }
    }

    fn skip_description(&mut self) -> Result<bool, String> {
        if self.token == Token::Str {
            self.advance()?;
            return Ok(true);
        }
        Ok(false)
    }

    /// `Type`: a named type, a list, either made non-null; printed as `String(type)` prints it.
    fn type_reference(&mut self, references: &mut Vec<String>) -> Result<String, String> {
        let mut printed = if self.skip_punct('[')? {
            let inner = self.type_reference(references)?;
            self.expect_punct(']')?;
            format!("[{inner}]")
        } else {
            let name = self.name()?;
            references.push(name.clone());
            name
        };
        if self.skip_punct('!')? {
            printed.push('!');
        }
        Ok(printed)
    }

    /// `Value[Const]`: read and dropped (`valueFromAST` never throws on a default value).
    fn const_value(&mut self) -> Result<(), String> {
        match self.advance()? {
            Token::Punct('[') => {
                while !self.skip_punct(']')? {
                    self.const_value()?;
                }
                Ok(())
            }
            Token::Punct('{') => {
                // `UniqueInputFieldNamesRule`
                let mut seen = HashSet::new();
                while !self.skip_punct('}')? {
                    let name = self.name()?;
                    if !seen.insert(name) {
                        return Err(decline("an object value that names a field twice"));
                    }
                    self.expect_punct(':')?;
                    self.const_value()?;
                }
                Ok(())
            }
            Token::Number | Token::Str | Token::Name(_) => Ok(()),
            _ => Err(decline("a syntax error (a value expected)")),
        }
    }

    /// `Directives[Const]` where graphql allows `@deprecated`: that one, once, bare or with a
    /// string `reason`. Any other directive is declined.
    fn deprecated_only(&mut self) -> Result<(), String> {
        let mut seen = false;
        while self.skip_punct('@')? {
            let name = self.name()?;
            if name != "deprecated" {
                return Err(decline(format!("the directive @{name}")));
            }
            if seen {
                return Err(decline("@deprecated twice on one definition"));
            }
            seen = true;
            if self.skip_punct('(')? {
                if self.name()? != "reason" {
                    return Err(decline("@deprecated with an argument other than `reason`"));
                }
                self.expect_punct(':')?;
                if self.advance()? != Token::Str {
                    return Err(decline("@deprecated(reason:) that is not a string"));
                }
                self.expect_punct(')')?;
            }
        }
        Ok(())
    }

    fn no_directives(&mut self, at: &str) -> Result<(), String> {
        if self.is_punct('@') {
            return Err(decline(format!("a directive on {at}")));
        }
        Ok(())
    }

    /// `InputValueDefinition`: an argument or an input field. Returns its name.
    fn input_value(&mut self, references: &mut Vec<String>) -> Result<(String, String), String> {
        self.skip_description()?;
        let name = self.name()?;
        self.expect_punct(':')?;
        let ty = self.type_reference(references)?;
        if self.skip_punct('=')? {
            self.const_value()?;
        }
        self.deprecated_only()?;
        Ok((name, ty))
    }

    /// `implements` `&`? NamedType (`&` NamedType)*, when the keyword is there.
    fn implements(&mut self, references: &mut Vec<String>) -> Result<(), String> {
        if self.token != Token::Name("implements".to_string()) {
            return Ok(());
        }
        self.advance()?;
        self.delimited('&', references)
    }

    /// `delimitedMany(delimiter, parseNamedType)`.
    fn delimited(&mut self, delimiter: char, references: &mut Vec<String>) -> Result<(), String> {
        self.skip_punct(delimiter)?;
        loop {
            references.push(self.name()?);
            if !self.skip_punct(delimiter)? {
                return Ok(());
            }
        }
    }

    fn definition(&mut self) -> Result<Definition, String> {
        if self.is_punct('{') {
            return Err(decline("an operation (a selection set)"));
        }
        self.skip_description()?;
        let keyword = match self.advance()? {
            Token::Name(keyword) => keyword,
            _ => return Err(decline("a syntax error (a definition expected)")),
        };
        let name = match keyword.as_str() {
            "type" | "interface" | "input" | "enum" | "scalar" | "union" => self.name()?,
            "schema" | "directive" | "extend" | "query" | "mutation" | "subscription"
            | "fragment" => return Err(decline(format!("a `{keyword}` definition"))),
            _ => return Err(decline("a syntax error (a definition expected)")),
        };
        let mut definition = Definition {
            name,
            fields: None,
            scopes: Vec::new(),
            references: Vec::new(),
        };
        let references = &mut definition.references;
        match keyword.as_str() {
            "type" | "interface" => {
                self.implements(references)?;
                self.no_directives("a type")?;
                let mut fields = Vec::new();
                if self.skip_punct('{')? {
                    loop {
                        self.skip_description()?;
                        let field = self.name()?;
                        let mut args = Vec::new();
                        if self.skip_punct('(')? {
                            loop {
                                args.push(self.input_value(references)?.0);
                                if self.skip_punct(')')? {
                                    break;
                                }
                            }
                        }
                        self.expect_punct(':')?;
                        let ty = self.type_reference(references)?;
                        self.deprecated_only()?;
                        definition
                            .scopes
                            .push((format!("the arguments of {field}"), args.clone()));
                        fields.push(FieldDef {
                            name: field,
                            ty,
                            args: Some(args),
                        });
                        if self.skip_punct('}')? {
                            break;
                        }
                    }
                }
                definition.scopes.push((
                    "the fields".to_string(),
                    fields.iter().map(|f| f.name.clone()).collect(),
                ));
                definition.fields = Some(fields);
            }
            "input" => {
                self.no_directives("an input type")?;
                let mut fields = Vec::new();
                if self.skip_punct('{')? {
                    loop {
                        let (field, ty) = self.input_value(references)?;
                        fields.push(FieldDef {
                            name: field,
                            ty,
                            args: None,
                        });
                        if self.skip_punct('}')? {
                            break;
                        }
                    }
                }
                definition.scopes.push((
                    "the fields".to_string(),
                    fields.iter().map(|f| f.name.clone()).collect(),
                ));
                definition.fields = Some(fields);
            }
            "enum" => {
                self.no_directives("an enum")?;
                let mut values = Vec::new();
                if self.skip_punct('{')? {
                    loop {
                        self.skip_description()?;
                        let value = self.name()?;
                        if ["true", "false", "null"].contains(&value.as_str()) {
                            return Err(decline(format!(
                                "the enum value {value}, a reserved name"
                            )));
                        }
                        self.deprecated_only()?;
                        values.push(value);
                        if self.skip_punct('}')? {
                            break;
                        }
                    }
                }
                definition.scopes.push(("the values".to_string(), values));
            }
            "scalar" => self.no_directives("a scalar")?,
            _ => {
                // union
                self.no_directives("a union")?;
                if self.skip_punct('=')? {
                    self.delimited('|', references)?;
                }
            }
        }
        Ok(definition)
    }
}

/// `buildSchema(sdl)`'s types with fields, in `getTypeMap()` order, or why this reader declines
/// the schema.
pub fn read(sdl: &str) -> Result<Vec<TypeDef>, String> {
    let mut parser = Parser::new(sdl)?;
    let mut definitions = Vec::new();
    // `many(SOF, parseDefinition, EOF)`: at least one definition.
    loop {
        definitions.push(parser.definition()?);
        if parser.token == Token::Eof {
            break;
        }
    }
    let mut names: HashSet<&str> = HashSet::new();
    for definition in &definitions {
        let name = definition.name.as_str();
        if STANDARD.contains(&name) {
            return Err(decline(format!("a definition of the standard type {name}")));
        }
        if name.starts_with("__") {
            return Err(decline(format!(
                "a type named {name}, as an introspection type is"
            )));
        }
        // `UniqueTypeNamesRule`
        if !names.insert(name) {
            return Err(decline(format!("two types named {name}")));
        }
    }
    for definition in &definitions {
        // `UniqueFieldDefinitionNamesRule`, `UniqueArgumentDefinitionNamesRule`, `UniqueEnumValueNamesRule`
        for (scope, list) in &definition.scopes {
            let mut seen = HashSet::new();
            if let Some(twice) = list.iter().find(|n| !seen.insert(n.as_str())) {
                return Err(decline(format!(
                    "{scope} of {} name {twice} twice",
                    definition.name
                )));
            }
        }
        // `KnownTypeNamesRule`
        for reference in &definition.references {
            if reference.starts_with("__") {
                return Err(decline(format!(
                    "a reference to {reference}, an introspection type"
                )));
            }
            if !names.contains(reference.as_str()) && !STANDARD.contains(&reference.as_str()) {
                return Err(decline(format!("the unknown type {reference}")));
            }
        }
    }
    Ok(definitions
        .into_iter()
        .filter_map(|d| {
            d.fields.map(|fields| TypeDef {
                name: d.name,
                fields,
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field as a tuple: its name, printed type and argument names.
    type Field = (String, String, Option<Vec<String>>);

    fn shapes(sdl: &str) -> Vec<(String, Vec<Field>)> {
        read(sdl)
            .unwrap()
            .into_iter()
            .map(|t| {
                (
                    t.name,
                    t.fields
                        .into_iter()
                        .map(|f| (f.name, f.ty, f.args))
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn reads_types_with_fields_in_declaration_order() {
        let read = shapes(
            "input I { a: Int = 1 }\n\"\"\"doc\"\"\"\ntype Z implements & N { u(x: [I!]! = [{a: 2}]): [U]! @deprecated }\nunion U = | Z\ninterface N { id: ID }\nenum E { A B }\nscalar D",
        );
        let names: Vec<&str> = read.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["I", "Z", "N"]);
        assert_eq!(read[0].1[0], ("a".to_string(), "Int".to_string(), None));
        assert_eq!(
            read[1].1[0],
            (
                "u".to_string(),
                "[U]!".to_string(),
                Some(vec!["x".to_string()])
            )
        );
    }

    #[test]
    fn declines_what_build_schema_rejects() {
        for sdl in [
            "",
            "type A {}",
            "type A { a: B }",
            "type A { a: Int } type A { b: Int }",
            "type A { a: Int a: Int }",
            "type A { a(x: Int, x: Int): Int }",
            "enum E { A A }",
            "enum E { true }",
            "type A { a(x: Int = {b: 1, b: 2}): Int }",
            "type A { a: Int @deprecated @deprecated }",
            "type A { a: Int @deprecated(reason: 1) }",
            "type A { a: Int!! }",
            "type A { a: Int = 1 }",
            "type A { a: 01 }",
            "type A implements B C { a: Int } interface B { a: Int } interface C { a: Int }",
        ] {
            assert!(read(sdl).is_err(), "{sdl:?} was read");
        }
    }

    #[test]
    fn declines_what_it_does_not_read() {
        for sdl in [
            "schema { query: Q } type Q { a: Int }",
            "extend type A { b: Int }",
            "directive @x on FIELD_DEFINITION",
            "type A @key { a: Int }",
            "type A { a: Int @external }",
            "scalar String",
            "type __A { a: Int }",
            "query { a }",
            "type A { a: String } \"\\u0041\" scalar B",
        ] {
            assert!(read(sdl).is_err(), "{sdl:?} was read");
        }
    }
}
