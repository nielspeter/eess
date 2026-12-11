//! What a whole module's first token turns on where it is a name, or `void`, `typeof`, `delete` or
//! `await` of a member (finding 5858, measured against stock eess 8595143 in
//! `.harness-data/l10/p5858.mjs`): whether the module declares the name as a value, what the
//! program declares globally, and whether a member's object declares the member: where the
//! object's type is the library's or the program's globals', or the member is not the object's
//! own, as the program's global declarations decide (finding 5880).
use oxc_ast::StaticPropertyName;
use oxc_ast::ast::*;
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::SymbolFlags;

use super::exports::symbol_number;
use super::{FirstToken, GlobalInterface, Globals, Typed};

/// A path's step that calls what it has read (finding 5910).
pub(crate) const CALL: &str = "()";
/// A path's step that constructs with what it has read (finding 5910).
pub(crate) const CONSTRUCT: &str = "new()";

/// The members every object has from the library's `Object` (and a function's from `Function`):
/// a namespace import's member of one of these names is not followed.
const LIBRARY_MEMBERS: [&str; 14] = [
    "constructor",
    "toString",
    "toLocaleString",
    "valueOf",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "apply",
    "call",
    "bind",
    "length",
    "name",
    "arguments",
    "caller",
];

/// The member of an object whose type this engine does not read.
const UNREAD: FirstToken = FirstToken::Unknown(
    "a `void`, `typeof`, `delete` or `await` of a member whose object's type this engine does not read",
);

/// How many declarations a value's or a type's shape is followed through (`const a = b`, an alias
/// of an alias, a base class): past it, not read.
const DEPTH: u8 = 8;

/// [`FirstToken`] of a name an expression leads with: a value the module declares or imports is
/// referred to in it (TypeScript looks a value up past a type of the name, as oxc does); any other
/// name is a global, judged against the program ([`FirstToken::Global`]).
pub(super) fn name_token(scoping: &Scoping, id: &IdentifierReference) -> FirstToken {
    if scoping
        .get_reference(id.reference_id())
        .symbol_id()
        .is_some()
    {
        return FirstToken::Referenced;
    }
    // `import type { a }`: TypeScript resolves a value to the alias (and reports it), oxc does not.
    let type_import = scoping
        .get_root_binding(id.name.as_str().into())
        .is_some_and(|symbol| {
            scoping
                .symbol_flags(symbol)
                .contains(SymbolFlags::TypeImport)
        });
    if type_import {
        FirstToken::Referenced
    } else {
        FirstToken::Global {
            name: id.name.as_str().to_string(),
        }
    }
}

/// What a member read's object is, as far as this engine reads its type.
enum Shape<'e, 'a> {
    /// `any`: any member of it has no symbol.
    Any,
    /// `unknown`, or `this` at a module's top: no member.
    NoMembers,
    Object(&'e ObjectExpression<'a>),
    TypeLiteral(&'e TSTypeLiteral<'a>),
    Namespace(Vec<&'e TSModuleBlock<'a>>),
    Enum(&'e TSEnumDeclaration<'a>),
    /// A class's static side.
    Class(&'e Class<'a>),
    /// An instance of a class (finding 5880).
    Instance(&'e Class<'a>),
    /// The interface the module declares of a name, each declaration of it (finding 5880).
    Interface(Vec<&'e TSInterfaceDeclaration<'a>>),
    /// A namespace import: the module's export ([`FirstToken::ImportMember`]).
    Import(u32),
    /// A name no file of the module declares: a global's member.
    Global(String),
    /// A type the program's global declarations decide, as a type code ([`Typed::Type`]): a
    /// primitive's, an array's, a function's, a global interface's (finding 5880).
    Typed(String),
    /// An array literal: an `Array`, a tuple where an array pattern destructures it (finding
    /// 5910).
    Array(&'e ArrayExpression<'a>),
    /// What a path of steps read of a type the program's global declarations decide gives: a
    /// global's member, a call's or a construction's result ([`FirstToken::Member`], finding
    /// 5910).
    Path(Typed, Vec<String>),
    Unread,
}

/// What looking a member up in an object's shape finds.
enum Looked<'e, 'a> {
    /// Declared: what it is, where this engine reads it.
    Found(Shape<'e, 'a>),
    /// Not declared, nor anywhere it could be: no symbol.
    NoSymbol,
    /// Not declared by the object itself: the program's global declarations decide, the member
    /// looked up in what the path's steps read of the type give.
    Defer(Typed, Vec<String>),
    /// Its references are this token's (a namespace import's export), where it is the last read.
    Token(FirstToken),
    Unread,
}

/// The module a first token is read in.
struct Module<'e, 'a, 's> {
    program: &'e Program<'a>,
    scoping: &'s Scoping,
}

/// [`FirstToken`] of `void`, `typeof`, `delete` or `await` of a member read (`o.p`, `o?.p`, `o.p.q`):
/// TypeScript refers to the member's declaration, which has no symbol where the object is `any`
/// or does not declare the member. Where the object's type is the library's or the program's
/// globals', or the member is not its own, the program decides ([`FirstToken::Member`], finding
/// 5880).
pub(super) fn member_token(
    program: &Program,
    scoping: &Scoping,
    expression: &Expression,
) -> FirstToken {
    let mut names = Vec::new();
    let mut at = expression;
    loop {
        at = match at {
            Expression::StaticMemberExpression(member) => {
                names.push(member.property.name.as_str());
                &member.object
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => {
                    names.push(member.property.name.as_str());
                    &member.object
                }
                _ => return UNREAD,
            },
            _ => break,
        };
    }
    names.reverse();
    let module = Module { program, scoping };
    let mut shape = module.root_shape(at);
    for (i, name) in names.iter().enumerate() {
        let last = i + 1 == names.len();
        shape = match module.member(shape, name, DEPTH) {
            Looked::Found(_) if last => return FirstToken::Referenced,
            Looked::Found(next) => next,
            Looked::NoSymbol => return FirstToken::NoSymbol,
            Looked::Defer(of, mut path) => {
                path.extend(names[i..].iter().map(|n| (*n).to_string()));
                return FirstToken::Member { of, path };
            }
            Looked::Token(token) if last => return token,
            Looked::Token(_) | Looked::Unread => return UNREAD,
        };
    }
    UNREAD
}

/// The name a property key has, where it is read: `Err` for a computed key whose name this engine
/// does not know; `Ok(None)` for a private name, which no `.name` reads.
fn key_name<'k>(key: &'k PropertyKey) -> Result<Option<StaticPropertyName<'k>>, ()> {
    match key.static_name() {
        Some(name) => Ok(Some(name)),
        None if matches!(key, PropertyKey::PrivateIdentifier(_)) => Ok(None),
        None => Err(()),
    }
}

/// Whether a key names `name`; `Err` where it is not known.
fn names(key: &PropertyKey, name: &str) -> Result<bool, ()> {
    Ok(key_name(key)?.is_some_and(|n| n.as_str() == Some(name)))
}

impl<'e, 'a> Module<'e, 'a, '_> {
    /// What looking `name` up in `shape` finds.
    fn member(&self, shape: Shape<'e, 'a>, name: &str, depth: u8) -> Looked<'e, 'a> {
        match shape {
            Shape::Any | Shape::NoMembers => Looked::NoSymbol,
            Shape::Global(global) => Looked::Defer(Typed::Value(global), Vec::new()),
            Shape::Typed(code) => Looked::Defer(Typed::Type(code), Vec::new()),
            Shape::Array(_) => Looked::Defer(Typed::Type("Array".to_string()), Vec::new()),
            Shape::Path(of, path) => Looked::Defer(of, path),
            Shape::Import(_) if LIBRARY_MEMBERS.contains(&name) => Looked::Unread,
            Shape::Import(symbol) => Looked::Token(FirstToken::ImportMember {
                symbol,
                member: name.to_string(),
            }),
            Shape::Object(object) => self.object_member(object, name, depth),
            Shape::TypeLiteral(literal) => self.type_member(literal, name, depth),
            Shape::Namespace(blocks) if namespace_exports(&blocks, name) => {
                Looked::Found(self.namespace_member(&blocks, name, depth))
            }
            Shape::Enum(declaration)
                if declaration
                    .body
                    .members
                    .iter()
                    .any(|m| m.id.static_name().as_str() == Some(name)) =>
            {
                Looked::Found(Shape::Unread)
            }
            Shape::Namespace(_) | Shape::Enum(_) => {
                Looked::Defer(Typed::Fallback { callable: false }, Vec::new())
            }
            Shape::Class(class) => static_member(class, name),
            Shape::Instance(class) => self.instance_member(class, name, depth),
            Shape::Interface(declarations) => self.interface_member(&declarations, name, depth),
            Shape::Unread => Looked::Unread,
        }
    }

    /// An object literal's member: the last of its own property and the spreads after it that
    /// declares it, else the program's `Object` ([`Typed::Fallback`]); a spread of `any` makes the
    /// whole object `any`.
    fn object_member(
        &self,
        object: &'e ObjectExpression<'a>,
        name: &str,
        depth: u8,
    ) -> Looked<'e, 'a> {
        let Some(depth) = depth.checked_sub(1) else {
            return Looked::Unread;
        };
        let mut own = None;
        let mut spreads = Vec::new();
        let mut unknown_key = false;
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(p) => match names(&p.key, name) {
                    Ok(true) => {
                        own = Some(p);
                        spreads.clear();
                    }
                    Ok(false) => {}
                    Err(()) => unknown_key = true,
                },
                // A spread of `any` makes the whole object `any`, wherever it is.
                ObjectPropertyKind::SpreadProperty(spread) => {
                    match self.expression_shape(&spread.argument, depth) {
                        Shape::Any => return Looked::NoSymbol,
                        shape => spreads.push(shape),
                    }
                }
            }
        }
        let mut later = Vec::new();
        for spread in spreads {
            match spread {
                Shape::Object(inner) => later.push(self.object_member(inner, name, depth)),
                Shape::Instance(class) => later.push(spread_instance_member(class, name)),
                _ => return Looked::Unread,
            }
        }
        // The last of its own property and the spreads after it that declares the member.
        match (
            own,
            later
                .into_iter()
                .rev()
                .find(|l| !matches!(l, Looked::Defer(..))),
        ) {
            (_, Some(Looked::Found(_))) => Looked::Found(Shape::Unread),
            (_, Some(other)) => other,
            (Some(p), None) if p.kind == PropertyKind::Init && !p.method => {
                Looked::Found(self.expression_shape(&p.value, depth))
            }
            (Some(p), None) if p.method => Looked::Found(Shape::Typed("()".to_string())),
            (Some(_), None) => Looked::Found(Shape::Unread),
            (None, None) if unknown_key => Looked::Unread,
            (None, None) => Looked::Defer(Typed::Fallback { callable: false }, Vec::new()),
        }
    }

    /// A type literal's member: a property's or a method's, else the program's `Function` (where it
    /// has a call or construct signature) and `Object`. An index signature declares no member.
    fn type_member(&self, literal: &'e TSTypeLiteral<'a>, name: &str, depth: u8) -> Looked<'e, 'a> {
        signatures_member(self, &literal.members, name, depth).unwrap_or_else(|callable| {
            callable.map_or(Looked::Unread, |callable| {
                Looked::Defer(Typed::Fallback { callable }, Vec::new())
            })
        })
    }

    /// An interface's member: its own declarations', else what it extends, the module's interfaces
    /// or one global interface; else the program's `Function` and `Object`.
    fn interface_member(
        &self,
        declarations: &[&'e TSInterfaceDeclaration<'a>],
        name: &str,
        depth: u8,
    ) -> Looked<'e, 'a> {
        let Some(depth) = depth.checked_sub(1) else {
            return Looked::Unread;
        };
        let mut callable = false;
        let mut bases = Vec::new();
        for declaration in declarations {
            match signatures_member(self, &declaration.body.body, name, depth) {
                Ok(found) => return found,
                Err(None) => return Looked::Unread,
                Err(Some(c)) => callable |= c,
            }
            for heritage in &declaration.extends {
                bases.push(self.type_name_shape(&heritage.type_name, depth));
            }
        }
        // A class merged with the interface declares more: not read.
        if declarations
            .first()
            .is_some_and(|d| self.top_class(d.id.name.as_str()).is_some())
        {
            return Looked::Unread;
        }
        let mut global = None;
        for base in bases {
            match base {
                Shape::Interface(inner) => match self.interface_member(&inner, name, depth) {
                    Looked::Defer(Typed::Fallback { .. }, _) => {}
                    other => return other,
                },
                Shape::Typed(code) if global.is_none() && !callable => global = Some(code),
                _ => return Looked::Unread,
            }
        }
        match global {
            Some(code) => Looked::Defer(Typed::Type(code), Vec::new()),
            None => Looked::Defer(Typed::Fallback { callable }, Vec::new()),
        }
    }

    /// A class instance's member: an instance property, method or accessor, a constructor's
    /// parameter property; else its base class's, where the module declares it; else `Object`'s.
    fn instance_member(&self, class: &'e Class<'a>, name: &str, depth: u8) -> Looked<'e, 'a> {
        let Some(depth) = depth.checked_sub(1) else {
            return Looked::Unread;
        };
        // An interface merged with the class declares more: not read.
        if class
            .id
            .as_ref()
            .is_some_and(|id| !self.top_interfaces(id.name.as_str()).is_empty())
        {
            return Looked::Unread;
        }
        match instance_own(class, name, false) {
            Ok(Some(found)) => return Looked::Found(self.instance_shape(found, depth)),
            Ok(None) => {}
            Err(()) => return Looked::Unread,
        }
        match &class.heritage {
            None => Looked::Defer(Typed::Fallback { callable: false }, Vec::new()),
            Some(heritage) => match self.value_shape(&heritage.expression, depth) {
                Shape::Class(base) => self.instance_member(base, name, depth),
                _ => Looked::Unread,
            },
        }
    }

    /// What an instance member is: a property by its annotation or initializer, a method a
    /// function.
    fn instance_shape(&self, element: InstanceMember<'e, 'a>, depth: u8) -> Shape<'e, 'a> {
        match element {
            InstanceMember::Method => Shape::Typed("()".to_string()),
            InstanceMember::Property(p) => match (&p.type_annotation, &p.value) {
                (Some(annotation), _) => self.type_shape(&annotation.type_annotation, depth),
                (None, Some(value)) => self.expression_shape(value, depth),
                (None, None) => Shape::Unread,
            },
            InstanceMember::Parameter(p) => p.type_annotation.as_ref().map_or(Shape::Unread, |a| {
                self.type_shape(&a.type_annotation, depth)
            }),
            InstanceMember::Other => Shape::Unread,
        }
    }

    /// What a value expression is, where this engine reads it: an object literal (through
    /// parentheses, `as const` and `satisfies`), a literal, an array, a function, an instance of a
    /// class the module declares, what a name it reads is, and (finding 5910) a member it reads, a
    /// call's or a construction's result.
    fn expression_shape(&self, expression: &'e Expression<'a>, depth: u8) -> Shape<'e, 'a> {
        let typed = |code: &str| Shape::Typed(code.to_string());
        match expression {
            Expression::ObjectExpression(object) => Shape::Object(object),
            Expression::ParenthesizedExpression(e) => self.expression_shape(&e.expression, depth),
            Expression::TSSatisfiesExpression(e) => self.expression_shape(&e.expression, depth),
            Expression::TSAsExpression(e) => match &e.type_annotation {
                TSType::TSTypeReference(reference) if matches!(&reference.type_name, TSTypeName::IdentifierReference(id) if id.name == "const") => {
                    self.expression_shape(&e.expression, depth)
                }
                other => self.type_shape(other, depth),
            },
            Expression::NumericLiteral(_) => typed("number"),
            Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => typed("string"),
            Expression::BooleanLiteral(_) => typed("boolean"),
            Expression::BigIntLiteral(_) => typed("bigint"),
            Expression::RegExpLiteral(_) => typed("RegExp"),
            Expression::ArrayExpression(array) => Shape::Array(array),
            Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                typed("()")
            }
            Expression::NewExpression(new) => match self.stepped(&new.callee, depth) {
                Some(Shape::Class(class)) => Shape::Instance(class),
                Some(callee) => step(callee, CONSTRUCT),
                None => Shape::Unread,
            },
            Expression::CallExpression(call) if !call.optional => self.call_shape(call, depth),
            Expression::StaticMemberExpression(member) if !member.optional => {
                let Some(object) = self.stepped(&member.object, depth) else {
                    return Shape::Unread;
                };
                let name = member.property.name.as_str();
                match self.member(object, name, depth) {
                    Looked::Found(shape) => shape,
                    Looked::Defer(of, mut path) => {
                        path.push(name.to_string());
                        Shape::Path(of, path)
                    }
                    _ => Shape::Unread,
                }
            }
            Expression::Identifier(_) => self.value_shape(expression, depth),
            _ => Shape::Unread,
        }
    }

    /// What an expression a step (a member read, a call) reads from is, one declaration fewer
    /// left: `None` past [`DEPTH`].
    fn stepped(&self, expression: &'e Expression<'a>, depth: u8) -> Option<Shape<'e, 'a>> {
        let depth = depth.checked_sub(1)?;
        Some(self.expression_shape(expression, depth))
    }

    /// What a call gives (finding 5910): a function the module declares, by its one declaration's
    /// return type; a value whose type the program's global declarations decide, its call's result
    /// there; `any`'s, `any`.
    fn call_shape(&self, call: &'e CallExpression<'a>, depth: u8) -> Shape<'e, 'a> {
        if let Expression::Identifier(id) = &call.callee
            && let Some(symbol) = self.scoping.get_reference(id.reference_id()).symbol_id()
        {
            return self.returned_shape(symbol_number(symbol), depth);
        }
        match self.stepped(&call.callee, depth) {
            Some(callee) => step(callee, CALL),
            None => Shape::Unread,
        }
    }

    /// What calling a function the module declares gives: its one declaration's return type, as
    /// written.
    fn returned_shape(&self, symbol: u32, depth: u8) -> Shape<'e, 'a> {
        let mut found = top_declarations(self.program).filter_map(|d| match d {
            Declaration::FunctionDeclaration(f)
                if f.id
                    .as_ref()
                    .is_some_and(|id| symbol_number(id.symbol_id()) == symbol) =>
            {
                Some(f)
            }
            _ => None,
        });
        match (found.next(), found.next()) {
            (Some(f), None) => f.return_type.as_ref().map_or(Shape::Unread, |annotation| {
                self.type_shape(&annotation.type_annotation, depth)
            }),
            _ => Shape::Unread,
        }
    }

    /// What a name read as a value is: what the module's declaration of it is, else a global.
    fn value_shape(&self, expression: &'e Expression<'a>, depth: u8) -> Shape<'e, 'a> {
        let Expression::Identifier(id) = expression else {
            return Shape::Unread;
        };
        let Some(depth) = depth.checked_sub(1) else {
            return Shape::Unread;
        };
        match self.scoping.get_reference(id.reference_id()).symbol_id() {
            None => Shape::Global(id.name.as_str().to_string()),
            Some(symbol) => self.declared_shape(symbol_number(symbol), depth),
        }
    }

    /// What a type is, where this engine reads it: `any`, `unknown`, a type literal, a keyword's or
    /// a literal's, an array's, a function's, or what a name it reads is.
    fn type_shape(&self, ty: &'e TSType<'a>, depth: u8) -> Shape<'e, 'a> {
        let typed = |code: &str| Shape::Typed(code.to_string());
        match ty {
            TSType::TSAnyKeyword(_) => Shape::Any,
            TSType::TSUnknownKeyword(_) => Shape::NoMembers,
            TSType::TSTypeLiteral(literal) => Shape::TypeLiteral(literal),
            TSType::TSParenthesizedType(inner) => self.type_shape(&inner.type_annotation, depth),
            TSType::TSTypeReference(reference) => self.type_name_shape(&reference.type_name, depth),
            other => keyword_code(other).map_or(Shape::Unread, typed),
        }
    }

    /// What a type's name is: the module's interface, class (its instance) or alias of it, else
    /// a global type of the name.
    fn type_name_shape(&self, name: &'e TSTypeName<'a>, depth: u8) -> Shape<'e, 'a> {
        let TSTypeName::IdentifierReference(id) = name else {
            return Shape::Unread;
        };
        let Some(depth) = depth.checked_sub(1) else {
            return Shape::Unread;
        };
        let Some(symbol) = self.scoping.get_reference(id.reference_id()).symbol_id() else {
            return Shape::Typed(id.name.as_str().to_string());
        };
        if self.scoping.symbol_scope_id(symbol) != self.scoping.root_scope_id() {
            return Shape::Unread;
        }
        let name = id.name.as_str();
        let interfaces = self.top_interfaces(name);
        let aliases: Vec<_> = top_declarations(self.program)
            .filter_map(|d| match d {
                Declaration::TSTypeAliasDeclaration(a) if a.id.name == name => Some(a),
                _ => None,
            })
            .collect();
        match (
            interfaces.is_empty(),
            self.top_class(name),
            aliases.as_slice(),
        ) {
            (false, None, []) => Shape::Interface(interfaces),
            (true, Some(class), []) => Shape::Instance(class),
            (true, None, [alias]) if alias.type_parameters.is_none() => {
                self.type_shape(&alias.type_annotation, depth)
            }
            _ => Shape::Unread,
        }
    }

    fn top_interfaces(&self, name: &str) -> Vec<&'e TSInterfaceDeclaration<'a>> {
        top_declarations(self.program)
            .filter_map(|d| match d {
                Declaration::TSInterfaceDeclaration(i) if i.id.name == name => Some(&**i),
                _ => None,
            })
            .collect()
    }

    fn top_class(&self, name: &str) -> Option<&'e Class<'a>> {
        top_declarations(self.program).find_map(|d| match d {
            Declaration::ClassDeclaration(c) if c.id.as_ref().is_some_and(|id| id.name == name) => {
                Some(&**c)
            }
            _ => None,
        })
    }

    /// What the object a member chain starts from is.
    fn root_shape(&self, root: &'e Expression<'a>) -> Shape<'e, 'a> {
        match root {
            // `this` at a module's top is `undefined`.
            Expression::ThisExpression(_) => Shape::NoMembers,
            Expression::ParenthesizedExpression(e) => self.root_shape(&e.expression),
            Expression::TSAsExpression(e) => self.type_shape(&e.type_annotation, DEPTH),
            // A name, a call's result, a literal (finding 5910).
            Expression::Identifier(_)
            | Expression::CallExpression(_)
            | Expression::NewExpression(_)
            | Expression::NumericLiteral(_)
            | Expression::StringLiteral(_)
            | Expression::TemplateLiteral(_)
            | Expression::BooleanLiteral(_)
            | Expression::BigIntLiteral(_)
            | Expression::RegExpLiteral(_)
            | Expression::ArrayExpression(_) => self.expression_shape(root, DEPTH),
            _ => Shape::Unread,
        }
    }

    /// What a symbol the module's top level declares is: a variable by its annotation or
    /// initializer (a destructured one by its initializer's member), a function, a namespace, an
    /// enum, a class, a namespace import.
    fn declared_shape(&self, symbol: u32, depth: u8) -> Shape<'e, 'a> {
        let is = |id: &BindingIdentifier| symbol_number(id.symbol_id()) == symbol;
        let mut shapes = Vec::new();
        let mut blocks = Vec::new();
        for declaration in top_declarations(self.program) {
            match declaration {
                Declaration::VariableDeclaration(v) => {
                    for declarator in &v.declarations {
                        if declarator
                            .id
                            .get_binding_identifiers()
                            .iter()
                            .any(|id| is(id))
                        {
                            shapes.push(self.declarator_shape(declarator, &is, symbol, depth));
                        }
                    }
                }
                Declaration::TSEnumDeclaration(e) if is(&e.id) => shapes.push(Shape::Enum(e)),
                Declaration::ClassDeclaration(c) if c.id.as_ref().is_some_and(&is) => {
                    shapes.push(Shape::Class(c));
                }
                Declaration::FunctionDeclaration(f) if f.id.as_ref().is_some_and(&is) => {
                    shapes.push(self.function_shape(symbol));
                }
                // An ambient namespace exports what it declares unless it exports explicitly:
                // not read here.
                Declaration::TSNamespaceDeclaration(n) if is(&n.id) => match &n.body {
                    TSNamespaceDeclarationBody::TSModuleBlock(block) if !n.declare => {
                        blocks.push(&**block);
                    }
                    _ => shapes.push(Shape::Unread),
                },
                _ => {}
            }
        }
        shapes.extend(import_shapes(self.program, symbol));
        if !blocks.is_empty() {
            // A namespace merged with anything else is not read here.
            return if shapes.is_empty() {
                Shape::Namespace(blocks)
            } else {
                Shape::Unread
            };
        }
        match (shapes.pop(), shapes.is_empty()) {
            (Some(shape), true) => shape,
            _ => Shape::Unread,
        }
    }

    /// What a declarator's binding `symbol` is: by the annotation, else the initializer (`any`
    /// with neither: TypeScript reads it as `any`, or `undefined` before its first assignment);
    /// a destructured name by the initializer's member.
    fn declarator_shape(
        &self,
        declarator: &'e VariableDeclarator<'a>,
        is: &dyn Fn(&BindingIdentifier) -> bool,
        symbol: u32,
        depth: u8,
    ) -> Shape<'e, 'a> {
        match (
            &declarator.id,
            &declarator.type_annotation,
            &declarator.init,
        ) {
            (BindingPattern::BindingIdentifier(_), Some(annotation), _) => {
                self.type_shape(&annotation.type_annotation, depth)
            }
            (BindingPattern::BindingIdentifier(_), None, Some(init)) => {
                match self.expression_shape(init, depth) {
                    Shape::Typed(code) if code == "()" => self.function_shape(symbol),
                    shape => shape,
                }
            }
            (BindingPattern::BindingIdentifier(_), None, None) => Shape::Any,
            (pattern, None, Some(init)) => {
                self.pattern_shape(pattern, self.expression_shape(init, depth), is, depth)
            }
            _ => Shape::Unread,
        }
    }

    /// What the binding in `pattern` that `is` names is, where the pattern's value is `shape`:
    /// through an object pattern's properties, with no default and no rest, and (finding 5910) an
    /// array pattern's elements of an array literal with no spread, which TypeScript reads as a
    /// tuple there.
    fn pattern_shape(
        &self,
        pattern: &'e BindingPattern<'a>,
        shape: Shape<'e, 'a>,
        is: &dyn Fn(&BindingIdentifier) -> bool,
        depth: u8,
    ) -> Shape<'e, 'a> {
        let BindingPattern::ObjectPattern(object) = pattern else {
            return match (pattern, shape) {
                (BindingPattern::BindingIdentifier(id), shape) if is(id) => shape,
                (BindingPattern::ArrayPattern(array), Shape::Array(literal)) => {
                    self.element_shape(array, literal, is, depth)
                }
                _ => Shape::Unread,
            };
        };
        let holds = |p: &BindingPattern| p.get_binding_identifiers().iter().any(|id| is(id));
        let Some(property) = object.properties.iter().find(|p| holds(&p.value)) else {
            return Shape::Unread;
        };
        let Ok(Some(key)) = key_name(&property.key) else {
            return Shape::Unread;
        };
        let Some(name) = key.as_str() else {
            return Shape::Unread;
        };
        match self.member(shape, name, depth) {
            Looked::Found(inner) => self.pattern_shape(&property.value, inner, is, depth),
            _ => Shape::Unread,
        }
    }

    /// What the binding an array pattern's element holds is, where the pattern destructures an
    /// array literal: the literal's element at its place, with no default, rest or spread.
    fn element_shape(
        &self,
        array: &'e ArrayPattern<'a>,
        literal: &'e ArrayExpression<'a>,
        is: &dyn Fn(&BindingIdentifier) -> bool,
        depth: u8,
    ) -> Shape<'e, 'a> {
        let holds = |p: &BindingPattern| p.get_binding_identifiers().iter().any(|id| is(id));
        let spread = literal
            .elements
            .iter()
            .any(|e| matches!(e, ArrayExpressionElement::SpreadElement(_)));
        let at = array
            .elements
            .iter()
            .position(|e| e.as_ref().is_some_and(holds));
        let (Some(at), false) = (at, spread) else {
            return Shape::Unread;
        };
        let (Some(Some(element)), Some(value)) = (
            array.elements.get(at),
            literal.elements.get(at).and_then(|e| e.as_expression()),
        ) else {
            return Shape::Unread;
        };
        if matches!(element, BindingPattern::AssignmentPattern(_)) {
            return Shape::Unread;
        }
        self.pattern_shape(element, self.expression_shape(value, depth), is, depth)
    }

    /// What a function the module declares is: a function, unless the module assigns it members
    /// (TypeScript's expando declarations), which are not read.
    fn function_shape(&self, symbol: u32) -> Shape<'e, 'a> {
        struct Expandos<'s> {
            scoping: &'s Scoping,
            symbol: u32,
            found: bool,
        }
        impl<'v> Visit<'v> for Expandos<'_> {
            fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'v>) {
                if let Some(member) = it.left.as_member_expression()
                    && let Expression::Identifier(object) = member.object()
                    && self
                        .scoping
                        .get_reference(object.reference_id())
                        .symbol_id()
                        .is_some_and(|s| symbol_number(s) == self.symbol)
                {
                    self.found = true;
                }
                walk::walk_assignment_expression(self, it);
            }
        }
        let mut expandos = Expandos {
            scoping: self.scoping,
            symbol,
            found: false,
        };
        expandos.visit_program(self.program);
        if expandos.found {
            Shape::Unread
        } else {
            Shape::Typed("()".to_string())
        }
    }

    /// A namespace's member read further (`NA.v.p`): an exported variable by its annotation or
    /// initializer.
    fn namespace_member(
        &self,
        blocks: &[&'e TSModuleBlock<'a>],
        name: &str,
        depth: u8,
    ) -> Shape<'e, 'a> {
        let found: Vec<_> = blocks
            .iter()
            .filter_map(|block| namespace_value(block, name))
            .collect();
        let [Declaration::VariableDeclaration(v)] = found.as_slice() else {
            return Shape::Unread;
        };
        let declarator = v.declarations.iter().find(|d| {
            d.id.get_binding_identifiers()
                .iter()
                .any(|id| id.name == name)
        });
        match declarator.map(|d| (&d.id, &d.type_annotation, &d.init)) {
            Some((BindingPattern::BindingIdentifier(_), Some(annotation), _)) => {
                self.type_shape(&annotation.type_annotation, depth)
            }
            Some((BindingPattern::BindingIdentifier(_), None, Some(init))) => {
                self.expression_shape(init, depth)
            }
            _ => Shape::Unread,
        }
    }
}

/// A member the signatures (a type literal's, an interface's) declare: `Ok` with it; `Err` with
/// whether they have a call or construct signature where none declares it, `Err(None)` where a
/// key's name is not known.
fn signatures_member<'e, 'a>(
    module: &Module<'e, 'a, '_>,
    signatures: &'e [TSSignature<'a>],
    name: &str,
    depth: u8,
) -> Result<Looked<'e, 'a>, Option<bool>> {
    let mut callable = false;
    let mut unknown_key = false;
    for signature in signatures {
        match signature {
            TSSignature::TSPropertySignature(p) => match names(&p.key, name) {
                Ok(true) if p.optional => return Ok(Looked::Found(Shape::Unread)),
                Ok(true) => {
                    return Ok(Looked::Found(
                        p.type_annotation.as_ref().map_or(Shape::Unread, |a| {
                            module.type_shape(&a.type_annotation, depth)
                        }),
                    ));
                }
                Ok(false) => {}
                Err(()) => unknown_key = true,
            },
            TSSignature::TSMethodSignature(m) => match names(&m.key, name) {
                Ok(true) if m.kind == TSMethodSignatureKind::Method && !m.optional => {
                    return Ok(Looked::Found(Shape::Typed("()".to_string())));
                }
                Ok(true) => return Ok(Looked::Found(Shape::Unread)),
                Ok(false) => {}
                Err(()) => unknown_key = true,
            },
            TSSignature::TSCallSignatureDeclaration(_)
            | TSSignature::TSConstructSignatureDeclaration(_) => callable = true,
            TSSignature::TSIndexSignature(_) => {}
        }
    }
    Err((!unknown_key).then_some(callable))
}

/// A class's instance member, as it is declared.
enum InstanceMember<'e, 'a> {
    Method,
    Property(&'e PropertyDefinition<'a>),
    Parameter(&'e FormalParameter<'a>),
    Other,
}

/// The class's own instance member `name`: `Err` where a key's name is not known. A spread keeps
/// no method or accessor of a class (`spread`).
fn instance_own<'e, 'a>(
    class: &'e Class<'a>,
    name: &str,
    spread: bool,
) -> Result<Option<InstanceMember<'e, 'a>>, ()> {
    for element in &class.body.body {
        match element {
            ClassElement::MethodDefinition(m) if m.kind == MethodDefinitionKind::Constructor => {
                let parameter = m.value.params.items.iter().find(|p| {
                    (p.accessibility.is_some() || p.readonly || p.r#override)
                        && matches!(&p.pattern, BindingPattern::BindingIdentifier(id) if id.name == name)
                });
                if let Some(p) = parameter {
                    return Ok(Some(InstanceMember::Parameter(p)));
                }
            }
            ClassElement::MethodDefinition(m) if !m.r#static && !spread && names(&m.key, name)? => {
                return Ok(Some(if m.kind == MethodDefinitionKind::Method {
                    InstanceMember::Method
                } else {
                    InstanceMember::Other
                }));
            }
            ClassElement::PropertyDefinition(p) if !p.r#static && names(&p.key, name)? => {
                return Ok(Some(InstanceMember::Property(p)));
            }
            ClassElement::AccessorProperty(a) if !a.r#static && !spread && names(&a.key, name)? => {
                return Ok(Some(InstanceMember::Other));
            }
            _ => {}
        }
    }
    Ok(None)
}

/// A spread instance's member: its own properties (no method or accessor), the base class's not
/// read.
fn spread_instance_member<'e, 'a>(class: &'e Class<'a>, name: &str) -> Looked<'e, 'a> {
    match (instance_own(class, name, true), &class.heritage) {
        (Ok(Some(_)), _) => Looked::Found(Shape::Unread),
        (Ok(None), None) => Looked::Defer(Typed::Fallback { callable: false }, Vec::new()),
        _ => Looked::Unread,
    }
}

/// A static member of a class with no base: a declared one (or `prototype`) is referred to; one
/// it does not declare is the program's `Function`'s or `Object`'s.
fn static_member<'e, 'a>(class: &'e Class<'a>, name: &str) -> Looked<'e, 'a> {
    if name == "prototype" {
        return Looked::Found(Shape::Instance(class));
    }
    let mut unknown_key = false;
    for element in &class.body.body {
        let is_static = match element {
            ClassElement::MethodDefinition(m) => m.r#static,
            ClassElement::PropertyDefinition(p) => p.r#static,
            ClassElement::AccessorProperty(a) => a.r#static,
            _ => false,
        };
        let Some(key) = element.property_key().filter(|_| is_static) else {
            continue;
        };
        match names(key, name) {
            Ok(true) => return Looked::Found(Shape::Unread),
            Ok(false) => {}
            Err(()) => unknown_key = true,
        }
    }
    if class.heritage.is_some() || unknown_key {
        Looked::Unread
    } else {
        Looked::Defer(Typed::Fallback { callable: true }, Vec::new())
    }
}

/// What a step of a path (a call, a construction) of what `callee` is gives: a path where the
/// program's global declarations decide it; `any`'s, `any`.
fn step<'e, 'a>(callee: Shape<'e, 'a>, step: &str) -> Shape<'e, 'a> {
    let (of, mut path) = match callee {
        Shape::Any => return Shape::Any,
        Shape::Global(name) => (Typed::Value(name), Vec::new()),
        Shape::Typed(code) => (Typed::Type(code), Vec::new()),
        Shape::Path(of, path) => (of, path),
        _ => return Shape::Unread,
    };
    path.push(step.to_string());
    Shape::Path(of, path)
}

/// A keyword's, a literal's, an array's or a function's type code ([`Typed::Type`]).
fn keyword_code(ty: &TSType) -> Option<&'static str> {
    Some(match ty {
        TSType::TSNumberKeyword(_) => "number",
        TSType::TSStringKeyword(_) | TSType::TSTemplateLiteralType(_) => "string",
        TSType::TSBooleanKeyword(_) => "boolean",
        TSType::TSBigIntKeyword(_) => "bigint",
        TSType::TSSymbolKeyword(_) => "symbol",
        TSType::TSObjectKeyword(_) => "{}",
        TSType::TSAnyKeyword(_) => "any",
        TSType::TSUnknownKeyword(_) => "unknown",
        TSType::TSArrayType(_) => "Array",
        TSType::TSFunctionType(_) | TSType::TSConstructorType(_) => "()",
        TSType::TSLiteralType(literal) => match &literal.literal {
            TSLiteral::NumericLiteral(_) => "number",
            TSLiteral::StringLiteral(_) | TSLiteral::TemplateLiteral(_) => "string",
            TSLiteral::BooleanLiteral(_) => "boolean",
            TSLiteral::BigIntLiteral(_) => "bigint",
            TSLiteral::UnaryExpression(_) => return None,
        },
        _ => return None,
    })
}

/// The declarations of the module's top level, `export` aside.
fn top_declarations<'e, 'a>(program: &'e Program<'a>) -> impl Iterator<Item = &'e Declaration<'a>> {
    program.body.iter().filter_map(|statement| match statement {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        other => other.as_declaration(),
    })
}

/// A namespace import binding `symbol` is the module's namespace; another import is not read.
fn import_shapes<'e, 'a>(program: &'e Program<'a>, symbol: u32) -> Vec<Shape<'e, 'a>> {
    let mut shapes = Vec::new();
    for statement in &program.body {
        if let Statement::ImportDeclaration(import) = statement
            && let Some(specifiers) = &import.specifiers
        {
            for specifier in specifiers {
                if symbol_number(specifier.local().symbol_id()) == symbol {
                    shapes.push(match specifier {
                        ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => {
                            Shape::Import(symbol)
                        }
                        _ => Shape::Unread,
                    });
                }
            }
        }
    }
    shapes
}

/// Whether the blocks of a namespace export a value of `name` (an ambient namespace's every
/// declaration is exported).
fn namespace_exports(blocks: &[&TSModuleBlock], name: &str) -> bool {
    blocks
        .iter()
        .any(|block| namespace_value(block, name).is_some())
}

/// The declaration of a value a namespace block exports as `name`.
fn namespace_value<'e, 'a>(
    block: &'e TSModuleBlock<'a>,
    name: &str,
) -> Option<&'e Declaration<'a>> {
    block.body.iter().find_map(|statement| {
        let declaration = match statement {
            Statement::ExportDeclaration(export) => &export.declaration,
            _ => return None,
        };
        let names = match declaration {
            Declaration::VariableDeclaration(v) => v
                .declarations
                .iter()
                .flat_map(|d| d.id.get_binding_identifiers())
                .map(|id| id.name.as_str())
                .collect::<Vec<_>>(),
            Declaration::FunctionDeclaration(f) => f.id.iter().map(|id| id.name.as_str()).collect(),
            Declaration::ClassDeclaration(c) => c.id.iter().map(|id| id.name.as_str()).collect(),
            Declaration::TSEnumDeclaration(e) => vec![e.id.name.as_str()],
            Declaration::TSNamespaceDeclaration(n) => {
                vec![n.id.name.as_str()]
            }
            _ => Vec::new(),
        };
        names.contains(&name).then_some(declaration)
    })
}

/// What a file declares in the global scope ([`super::Globals`], findings 5858 and 5880): a
/// script's top-level declarations; a module's `declare global` blocks (also inside a `declare
/// module`); and in a JavaScript file a top-level member assignment to a name it does not declare
/// (the binder's `jsGlobalAugmentations`). Its values, their types, its interfaces and its other
/// types.
pub(super) fn read_globals(
    program: &Program,
    scoping: &Scoping,
    module: bool,
    javascript: bool,
    out: &mut Globals,
) {
    let reading = GlobalReading {
        scoping,
        module,
        javascript,
    };
    for statement in &program.body {
        match statement {
            Statement::TSGlobalDeclaration(global) => reading.block(&global.body.body, out),
            Statement::TSExternalModuleDeclaration(m) => {
                if let Some(body) = &m.body {
                    for inner in &body.body {
                        if let Statement::TSGlobalDeclaration(global) = inner {
                            reading.block(&global.body.body, out);
                        }
                    }
                }
            }
            Statement::ExpressionStatement(e) if javascript => {
                if let Expression::AssignmentExpression(assignment) = &e.expression
                    && let Some(member) = assignment.left.as_member_expression()
                    && let Expression::Identifier(root) = member.object()
                    && !matches!(root.name.as_str(), "exports" | "module")
                    && scoping
                        .get_reference(root.reference_id())
                        .symbol_id()
                        .is_none()
                {
                    out.values.push(root.name.as_str().to_string());
                    out.types
                        .push((root.name.as_str().to_string(), "?".to_string()));
                }
            }
            _ => {}
        }
    }
    if !module {
        reading.block(&program.body, out);
    }
}

/// How a file's global declarations are read.
struct GlobalReading<'s> {
    scoping: &'s Scoping,
    /// A module's `declare global`: a type name it reads may be the module's own.
    module: bool,
    /// A JavaScript file: its JSDoc types are not read.
    javascript: bool,
}

impl GlobalReading<'_> {
    /// The globals a block's declarations declare: variables, functions, classes, enums,
    /// instantiated namespaces and `import x =` aliases as values (the block-scoped apart); a
    /// TypeScript class's static side and instance as interfaces (finding 5910); interfaces;
    /// aliases, a JavaScript file's classes and enums as other types.
    fn block(&self, body: &[Statement], out: &mut Globals) {
        for statement in body {
            let declaration = match statement {
                Statement::ExportDeclaration(export) => &export.declaration,
                other => match other.as_declaration() {
                    Some(declaration) => declaration,
                    None => continue,
                },
            };
            let mut value = |name: &str, code: &str| {
                out.values.push(name.to_string());
                let code = if self.javascript { "?" } else { code };
                out.types.push((name.to_string(), code.to_string()));
            };
            match declaration {
                Declaration::VariableDeclaration(v) => {
                    for declarator in &v.declarations {
                        let mut code = self.declarator_code(declarator);
                        // A type literal's members: an interface of the value's own, `#name`
                        // (finding 5910).
                        if let (BindingPattern::BindingIdentifier(id), Some(annotation), false) =
                            (&declarator.id, &declarator.type_annotation, self.javascript)
                            && let TSType::TSTypeLiteral(literal) = &annotation.type_annotation
                        {
                            let mut own = GlobalInterface {
                                name: format!("#{}", id.name),
                                ..GlobalInterface::default()
                            };
                            self.signatures(&literal.members, &mut own);
                            code.clone_from(&own.name);
                            out.interfaces.push(own);
                        }
                        for id in declarator.id.get_binding_identifiers() {
                            value(id.name.as_str(), &code);
                            if v.kind.is_lexical() {
                                out.block_scoped.push(id.name.as_str().to_string());
                            }
                        }
                    }
                }
                Declaration::FunctionDeclaration(f) => {
                    if let Some(id) = &f.id {
                        let code = f.return_type.as_ref().map_or("()".to_string(), |r| {
                            format!("()->{}", self.type_code(&r.type_annotation))
                        });
                        value(id.name.as_str(), &code);
                    }
                }
                Declaration::ClassDeclaration(c) => {
                    if let Some(id) = &c.id {
                        let name = id.name.as_str();
                        out.block_scoped.push(name.to_string());
                        if self.javascript {
                            value(name, "?");
                            out.other_types.push(name.to_string());
                        } else {
                            value(name, &format!("#{name}"));
                            let [statics, instance] = self.class(name, c);
                            out.interfaces.push(statics);
                            out.interfaces.push(instance);
                        }
                    }
                }
                Declaration::TSEnumDeclaration(e) => {
                    value(e.id.name.as_str(), "?");
                    out.block_scoped.push(e.id.name.as_str().to_string());
                    out.other_types.push(e.id.name.as_str().to_string());
                }
                Declaration::TSImportEqualsDeclaration(i) => value(i.id.name.as_str(), "?"),
                Declaration::TSNamespaceDeclaration(n) if instantiated(n, &[body]) => {
                    value(n.id.name.as_str(), "?");
                }
                Declaration::TSInterfaceDeclaration(i) => out.interfaces.push(self.interface(i)),
                Declaration::TSTypeAliasDeclaration(a) => {
                    out.other_types.push(a.id.name.as_str().to_string());
                }
                _ => {}
            }
        }
    }

    /// A global variable's type code ([`Typed::Type`]): by its annotation, else its initializer
    /// (a literal's, an array's, a function's), `any` with neither; `?` otherwise.
    fn declarator_code(&self, declarator: &VariableDeclarator) -> String {
        if !matches!(declarator.id, BindingPattern::BindingIdentifier(_)) {
            return "?".to_string();
        }
        match (&declarator.type_annotation, &declarator.init) {
            (Some(annotation), _) => self.type_code(&annotation.type_annotation),
            (None, Some(init)) => init_code(init).to_string(),
            (None, None) => "any".to_string(),
        }
    }

    /// A global type's code ([`Typed::Type`]): a keyword's, or a name read in the global scope
    /// (in a module's `declare global`, a name the module resolves is not read; a type parameter
    /// is not either); finding 5910: a function type's with its return's, an intersection's, a
    /// global value's type (`typeof x`).
    fn type_code(&self, ty: &TSType) -> String {
        match ty {
            TSType::TSParenthesizedType(inner) => self.type_code(&inner.type_annotation),
            TSType::TSTypeReference(reference) => match &reference.type_name {
                TSTypeName::IdentifierReference(id) if self.global_name(id) => {
                    id.name.as_str().to_string()
                }
                _ => "?".to_string(),
            },
            TSType::TSFunctionType(function) => format!(
                "()->{}",
                self.type_code(&function.return_type.type_annotation)
            ),
            TSType::TSIntersectionType(intersection) => format!(
                "&({})",
                intersection
                    .types
                    .iter()
                    .map(|t| self.type_code(t))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            TSType::TSTypeQuery(query) if query.type_arguments.is_none() => {
                match &query.expr_name {
                    TSTypeQueryExprName::IdentifierReference(id) if self.global_name(id) => {
                        format!("typeof:{}", id.name)
                    }
                    _ => "?".to_string(),
                }
            }
            other => keyword_code(other).unwrap_or("?").to_string(),
        }
    }

    /// Whether a name a global type reads is read in the global scope: not a type parameter, nor,
    /// in a module's `declare global`, a name the module resolves.
    fn global_name(&self, id: &IdentifierReference) -> bool {
        match self.scoping.get_reference(id.reference_id()).symbol_id() {
            None => true,
            Some(symbol) => {
                !self.module
                    && !self
                        .scoping
                        .symbol_flags(symbol)
                        .contains(SymbolFlags::TypeParameter)
            }
        }
    }

    /// A global class's two sides as interfaces (finding 5910): its static side `#name` (its
    /// static members, `prototype`, constructed into its instance; extending its base's static
    /// side) and its instance `name` (its instance members and parameter properties; extending
    /// what constructing its base gives). A key whose name is not known leaves a side not read.
    fn class(&self, name: &str, class: &Class) -> [GlobalInterface; 2] {
        let base = class.heritage.as_ref().map(|h| match &h.expression {
            Expression::Identifier(id) => id.name.as_str().to_string(),
            _ => "?".to_string(),
        });
        let mut statics = GlobalInterface {
            name: format!("#{name}"),
            heritage: base.iter().map(|b| format!("typeof:{b}")).collect(),
            callable: true,
            returns: vec![format!("new->{name}")],
            members: vec![("prototype".to_string(), name.to_string())],
        };
        let mut instance = GlobalInterface {
            name: name.to_string(),
            heritage: base.iter().map(|b| format!("new:{b}")).collect(),
            ..GlobalInterface::default()
        };
        for element in &class.body.body {
            let (key, is_static, code) = match element {
                ClassElement::MethodDefinition(m)
                    if m.kind == MethodDefinitionKind::Constructor =>
                {
                    for p in &m.value.params.items {
                        if (p.accessibility.is_some() || p.readonly || p.r#override)
                            && let BindingPattern::BindingIdentifier(id) = &p.pattern
                        {
                            let code = p
                                .type_annotation
                                .as_ref()
                                .map_or("?".to_string(), |a| self.type_code(&a.type_annotation));
                            instance.members.push((id.name.as_str().to_string(), code));
                        }
                    }
                    continue;
                }
                ClassElement::MethodDefinition(m) => {
                    let code = if m.kind == MethodDefinitionKind::Method && !m.optional {
                        self.method_code(m.value.return_type.as_deref())
                    } else {
                        "?".to_string()
                    };
                    (&m.key, m.r#static, code)
                }
                ClassElement::PropertyDefinition(p) => {
                    let code = match (&p.type_annotation, &p.value) {
                        _ if p.optional => "?".to_string(),
                        (Some(a), _) => self.type_code(&a.type_annotation),
                        (None, Some(value)) => init_code(value).to_string(),
                        (None, None) => "any".to_string(),
                    };
                    (&p.key, p.r#static, code)
                }
                ClassElement::AccessorProperty(a) => (&a.key, a.r#static, "?".to_string()),
                ClassElement::StaticBlock(_) | ClassElement::TSIndexSignature(_) => continue,
            };
            let side = if is_static {
                &mut statics
            } else {
                &mut instance
            };
            match key_name(key) {
                Ok(Some(key)) => {
                    if let Some(key) = key.as_str() {
                        side.members.push((key.to_string(), code));
                    }
                }
                Ok(None) => {}
                Err(()) => side.heritage.push("?".to_string()),
            }
        }
        [statics, instance]
    }

    /// A method's type code: a function's, with its return's where it is written.
    fn method_code(&self, annotation: Option<&TSTypeAnnotation>) -> String {
        annotation.map_or("()".to_string(), |a| {
            format!("()->{}", self.type_code(&a.type_annotation))
        })
    }

    /// A signature's return's type code, `?` where it has none written.
    fn returned(&self, annotation: Option<&TSTypeAnnotation>) -> String {
        annotation.map_or("?".to_string(), |a| self.type_code(&a.type_annotation))
    }

    fn interface(&self, interface: &TSInterfaceDeclaration) -> GlobalInterface {
        let mut read = GlobalInterface {
            name: interface.id.name.as_str().to_string(),
            ..GlobalInterface::default()
        };
        // A base the global scope does not name (a module's import, a type parameter) is not read.
        for heritage in &interface.extends {
            read.heritage.push(match &heritage.type_name {
                TSTypeName::IdentifierReference(id) if self.global_name(id) => {
                    id.name.as_str().to_string()
                }
                _ => "?".to_string(),
            });
        }
        self.signatures(&interface.body.body, &mut read);
        read
    }

    /// The members, call and construct signatures a type literal or an interface declares.
    fn signatures(&self, signatures: &[TSSignature], read: &mut GlobalInterface) {
        for signature in signatures {
            let (key, code) = match signature {
                TSSignature::TSPropertySignature(p) if p.optional => (&p.key, "?".to_string()),
                TSSignature::TSPropertySignature(p) => (
                    &p.key,
                    p.type_annotation
                        .as_ref()
                        .map_or("?".to_string(), |a| self.type_code(&a.type_annotation)),
                ),
                TSSignature::TSMethodSignature(m)
                    if m.kind == TSMethodSignatureKind::Method && !m.optional =>
                {
                    (&m.key, self.method_code(m.return_type.as_deref()))
                }
                TSSignature::TSMethodSignature(m) => (&m.key, "?".to_string()),
                TSSignature::TSCallSignatureDeclaration(call) => {
                    read.callable = true;
                    read.returns
                        .push(format!("->{}", self.returned(call.return_type.as_deref())));
                    continue;
                }
                TSSignature::TSConstructSignatureDeclaration(new) => {
                    read.callable = true;
                    read.returns.push(format!(
                        "new->{}",
                        self.returned(new.return_type.as_deref())
                    ));
                    continue;
                }
                TSSignature::TSIndexSignature(_) => continue,
            };
            match key_name(key) {
                Ok(Some(name)) => {
                    if let Some(name) = name.as_str() {
                        read.members.push((name.to_string(), code));
                    }
                }
                Ok(None) => {}
                // A key whose name is not known: the interface is not read.
                Err(()) => read.heritage.push("?".to_string()),
            }
        }
    }
}

/// An initializer's type code ([`Typed::Type`]): a literal's, an array's, a function's; `?`
/// otherwise.
fn init_code(init: &Expression) -> &'static str {
    match init {
        Expression::NumericLiteral(_) => "number",
        Expression::StringLiteral(_) | Expression::TemplateLiteral(_) => "string",
        Expression::BooleanLiteral(_) => "boolean",
        Expression::BigIntLiteral(_) => "bigint",
        Expression::RegExpLiteral(_) => "RegExp",
        Expression::ArrayExpression(_) => "Array",
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => "()",
        Expression::ParenthesizedExpression(e) => init_code(&e.expression),
        _ => "?",
    }
}

/// Whether a namespace holds a value (`getModuleInstanceState`): anything but types, imports and
/// namespaces of those; an `export { a }` holds what the declaration it names does, looked up in
/// the namespace's block and then in the blocks around it (`outer`, the innermost first), a value
/// where none declares it (finding 5910).
fn instantiated(namespace: &TSNamespaceDeclaration, outer: &[&[Statement]]) -> bool {
    match &namespace.body {
        TSNamespaceDeclarationBody::TSNamespaceDeclaration(inner) => instantiated(inner, outer),
        TSNamespaceDeclarationBody::TSModuleBlock(block) => {
            let lists: Vec<&[Statement]> = std::iter::once(block.body.as_slice())
                .chain(outer.iter().copied())
                .collect();
            block.body.iter().any(|statement| {
                let declaration = match statement {
                    Statement::ExportDeclaration(export) => &export.declaration,
                    Statement::ExportNamedDeclaration(export) => {
                        return export
                            .specifiers
                            .iter()
                            .any(|s| alias_instantiated(&s.local.name(), &lists));
                    }
                    other => match other.as_declaration() {
                        Some(declaration) => declaration,
                        None => return true,
                    },
                };
                declaration_instantiated(declaration, statement, &lists)
            })
        }
    }
}

/// Whether a declaration in a namespace's block (the first of `lists`) holds a value.
fn declaration_instantiated(
    declaration: &Declaration,
    statement: &Statement,
    lists: &[&[Statement]],
) -> bool {
    match declaration {
        Declaration::TSInterfaceDeclaration(_) | Declaration::TSTypeAliasDeclaration(_) => false,
        Declaration::TSImportEqualsDeclaration(_) => {
            matches!(statement, Statement::ExportDeclaration(_))
        }
        Declaration::TSNamespaceDeclaration(inner) => instantiated(inner, lists),
        _ => true,
    }
}

/// Whether what an `export { name }` names holds a value (`getModuleInstanceStateForAliasTarget`):
/// the declarations of the name in the nearest block of `lists` that has one (an `import x =` a
/// value); a value where none does.
fn alias_instantiated(name: &str, lists: &[&[Statement]]) -> bool {
    for (at, list) in lists.iter().enumerate() {
        let mut found = None;
        for statement in *list {
            let declaration = match statement {
                Statement::ExportDeclaration(export) => &export.declaration,
                other => match other.as_declaration() {
                    Some(declaration) => declaration,
                    None => continue,
                },
            };
            if !declares(declaration, name) {
                continue;
            }
            let state = matches!(declaration, Declaration::TSImportEqualsDeclaration(_))
                || declaration_instantiated(declaration, statement, &lists[at..]);
            if state {
                return true;
            }
            found = Some(false);
        }
        if let Some(state) = found {
            return state;
        }
    }
    true
}

/// Whether a declaration is one of `name` (`nodeHasName`).
fn declares(declaration: &Declaration, name: &str) -> bool {
    match declaration {
        Declaration::VariableDeclaration(v) => v.declarations.iter().any(|d| {
            d.id.get_binding_identifiers()
                .iter()
                .any(|id| id.name == name)
        }),
        Declaration::FunctionDeclaration(f) => f.id.as_ref().is_some_and(|id| id.name == name),
        Declaration::ClassDeclaration(c) => c.id.as_ref().is_some_and(|id| id.name == name),
        Declaration::TSInterfaceDeclaration(i) => i.id.name == name,
        Declaration::TSTypeAliasDeclaration(a) => a.id.name == name,
        Declaration::TSEnumDeclaration(e) => e.id.name == name,
        Declaration::TSNamespaceDeclaration(n) => n.id.name == name,
        Declaration::TSImportEqualsDeclaration(i) => i.id.name == name,
        _ => false,
    }
}
