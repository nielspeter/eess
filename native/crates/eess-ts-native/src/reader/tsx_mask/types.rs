//! TypeScript's type parse (`parseType` to `parseNonArrayType`, type members, parameters).
use super::jsdoc_types::Mark;
use super::scanner::*;
use super::{AWAIT_CONTEXT, Context, DISALLOW_CONDITIONAL_TYPES, Parser, Type, YIELD_CONTEXT};

/// `SignatureFlags.Type`: a signature of a type, whose body is a member's semicolon.
pub(super) const TYPE_FLAG: u8 = 4;

impl Parser<'_> {
    /// `parseType`.
    pub(super) fn parse_type(&mut self) -> Type {
        if !self.enter() {
            return Type::default();
        }
        let found = self.with_context(YIELD_CONTEXT | AWAIT_CONTEXT, false, Parser::type_worker);
        self.leave();
        found
    }

    fn type_worker(&mut self) -> Type {
        if self.is_start_of_function_or_constructor_type() {
            return self.parse_function_or_constructor_type();
        }
        let mark = self.mark();
        let found = self.parse_union_or_intersection(BAR);
        if !self.in_context(DISALLOW_CONDITIONAL_TYPES)
            && !self.scanner.preceding_line_break()
            && self.parse_optional(EXTENDS)
        {
            self.with_context(DISALLOW_CONDITIONAL_TYPES, true, Parser::parse_type);
            self.parse_expected(QUESTION);
            self.with_context(DISALLOW_CONDITIONAL_TYPES, false, Parser::parse_type);
            self.parse_expected(COLON);
            self.with_context(DISALLOW_CONDITIONAL_TYPES, false, Parser::parse_type);
            self.node("ConditionalType", mark);
            return Type::default();
        }
        found
    }

    /// `parseTypeAnnotation`.
    pub(super) fn parse_type_annotation(&mut self) {
        if self.parse_optional(COLON) {
            self.parse_type();
        }
    }

    /// `parseReturnType`: the type, where one is read.
    pub(super) fn parse_return_type(&mut self, return_token: Kind, is_type: bool) -> Option<Type> {
        let read = if return_token == ARROW {
            self.parse_expected(ARROW);
            true
        } else if self.parse_optional(COLON) {
            true
        } else if is_type && self.at(ARROW) {
            self.error();
            self.unfollowed();
            self.next_token();
            true
        } else {
            false
        };
        read.then(|| {
            self.with_context(
                DISALLOW_CONDITIONAL_TYPES,
                false,
                Parser::parse_type_or_type_predicate,
            )
        })
    }

    /// `parseTypeOrTypePredicate`.
    pub(super) fn parse_type_or_type_predicate(&mut self) -> Type {
        let mark = self.mark();
        let predicate = self.is_identifier()
            && self
                .try_parse(|p| {
                    p.parse_identifier();
                    (p.at(IS) && !p.scanner.preceding_line_break()).then(|| {
                        p.next_token();
                    })
                })
                .is_some();
        let found = self.parse_type();
        if !predicate {
            return found;
        }
        self.node("TypePredicate", mark);
        Type::default()
    }

    /// `isStartOfFunctionTypeOrConstructorType`.
    fn is_start_of_function_or_constructor_type(&mut self) -> bool {
        if self.at(LESS_THAN) {
            return true;
        }
        if self.at(OPEN_PAREN) && self.look_ahead(Parser::is_unambiguously_start_of_function_type) {
            return true;
        }
        self.at(NEW) || (self.at(ABSTRACT) && self.look_ahead(|p| p.next_token() == NEW))
    }

    /// `isUnambiguouslyStartOfFunctionType`.
    fn is_unambiguously_start_of_function_type(&mut self) -> bool {
        self.next_token();
        if self.at(CLOSE_PAREN) || self.at(DOT_DOT_DOT) {
            return true;
        }
        if self.skip_parameter_start() {
            if matches!(self.token, COLON | COMMA | QUESTION | EQUALS) {
                return true;
            }
            if self.at(CLOSE_PAREN) && self.next_token() == ARROW {
                return true;
            }
        }
        false
    }

    /// `skipParameterStart`.
    fn skip_parameter_start(&mut self) -> bool {
        if super::modifier_kind(self.token) {
            self.parse_modifiers(false, false, false);
        }
        if self.is_identifier() || self.at(THIS) {
            self.next_token();
            return true;
        }
        if self.at(OPEN_BRACKET) || self.at(OPEN_BRACE) {
            let errors = self.diagnostics.len();
            self.parse_identifier_or_pattern();
            return errors == self.diagnostics.len();
        }
        false
    }

    /// `parseFunctionOrConstructorType`.
    fn parse_function_or_constructor_type(&mut self) -> Type {
        let mark = self.mark();
        if self.at(ABSTRACT) {
            self.keyword_node();
            self.next_token();
            self.node("SyntaxList", mark);
        }
        let constructs = self.parse_optional(NEW);
        self.parse_type_parameters();
        let missing = !self.parse_parameters(TYPE_FLAG);
        let returned = self.parse_return_type(ARROW, false).unwrap_or_default();
        self.node(
            if constructs {
                "ConstructorType"
            } else {
                "FunctionType"
            },
            mark,
        );
        Type {
            blocking: missing || returned.blocking,
            jsdoc_function: false,
        }
    }

    /// `parseUnionTypeOrHigher` (`BAR`) and `parseIntersectionTypeOrHigher` (`AMPERSAND`).
    fn parse_union_or_intersection(&mut self, operator: Kind) -> Type {
        let mark = self.mark();
        let leading = self.parse_optional(operator);
        let first = self.union_constituent(operator, leading);
        if !(self.at(operator) || leading) {
            return first;
        }
        while self.parse_optional(operator) {
            self.union_constituent(operator, true);
        }
        self.node("SyntaxList", mark);
        self.node(
            if operator == BAR {
                "UnionType"
            } else {
                "IntersectionType"
            },
            mark,
        );
        Type::default()
    }

    /// `parseFunctionOrConstructorTypeToError(...) || parseConstituentType()`.
    fn union_constituent(&mut self, operator: Kind, after_operator: bool) -> Type {
        if after_operator && self.is_start_of_function_or_constructor_type() {
            self.error();
            return self.parse_function_or_constructor_type();
        }
        if operator == BAR {
            self.parse_union_or_intersection(AMPERSAND)
        } else {
            self.parse_type_operator_or_higher()
        }
    }

    /// `parseTypeOperatorOrHigher`.
    fn parse_type_operator_or_higher(&mut self) -> Type {
        let mark = self.mark();
        match self.token {
            KEY_OF | UNIQUE | READONLY => {
                self.next_token();
                if self.enter() {
                    self.parse_type_operator_or_higher();
                }
                self.leave();
                self.node("TypeOperator", mark);
                Type::default()
            }
            INFER => {
                self.next_token();
                let parameter = self.mark();
                self.parse_identifier();
                self.try_parse(|p| {
                    if !p.parse_optional(EXTENDS) {
                        return None;
                    }
                    p.with_context(DISALLOW_CONDITIONAL_TYPES, true, Parser::parse_type);
                    (p.in_context(DISALLOW_CONDITIONAL_TYPES) || !p.at(QUESTION)).then_some(())
                });
                self.node("TypeParameter", parameter);
                self.node("InferType", mark);
                Type::default()
            }
            _ => self.with_context(
                DISALLOW_CONDITIONAL_TYPES,
                false,
                Parser::parse_postfix_type,
            ),
        }
    }

    /// `parsePostfixTypeOrHigher`.
    fn parse_postfix_type(&mut self) -> Type {
        let mark = self.mark();
        let mut found = self.parse_non_array_type();
        while !self.scanner.preceding_line_break() {
            let kind = match self.token {
                EXCLAMATION => {
                    self.next_token();
                    "JSDocNonNullableType"
                }
                QUESTION => {
                    if self.look_ahead(|p| {
                        p.next_token();
                        p.is_start_of_type(false)
                    }) {
                        return found;
                    }
                    self.next_token();
                    "JSDocNullableType"
                }
                OPEN_BRACKET => {
                    self.next_token();
                    let indexed = self.is_start_of_type(false);
                    if indexed {
                        self.parse_type();
                    }
                    self.parse_expected(CLOSE_BRACKET);
                    if indexed {
                        "IndexedAccessType"
                    } else {
                        "ArrayType"
                    }
                }
                _ => return found,
            };
            self.node(kind, mark);
            found = Type::default();
        }
        found
    }

    /// `parseNonArrayType`.
    fn parse_non_array_type(&mut self) -> Type {
        let mark = self.mark();
        match self.token {
            ANY | UNKNOWN_KEYWORD | STRING_KEYWORD | NUMBER | BIGINT_KEYWORD | SYMBOL | BOOLEAN
            | UNDEFINED | NEVER | OBJECT => {
                let keyword = self.try_parse(|p| {
                    p.keyword_node();
                    p.next_token();
                    (!p.at(DOT)).then_some(())
                });
                match keyword {
                    Some(()) => Type::default(),
                    None => self.parse_type_reference(),
                }
            }
            ASTERISK_EQUALS | ASTERISK => {
                if self.at(ASTERISK_EQUALS) {
                    self.token = self.scanner.rescan_asterisk_equals();
                }
                self.next_token();
                self.node("JSDocAllType", mark);
                Type::default()
            }
            QUESTION_QUESTION | QUESTION => {
                if self.at(QUESTION_QUESTION) {
                    self.token = self.scanner.rescan_question();
                }
                self.next_token();
                if matches!(
                    self.token,
                    COMMA | CLOSE_BRACE | CLOSE_PAREN | GREATER_THAN | EQUALS | BAR
                ) {
                    self.node("JSDocUnknownType", mark);
                } else {
                    self.parse_type();
                    self.node("JSDocNullableType", mark);
                }
                Type::default()
            }
            FUNCTION => self.parse_jsdoc_function_type(),
            EXCLAMATION => {
                self.next_token();
                if self.enter() {
                    self.parse_non_array_type();
                }
                self.leave();
                self.node("JSDocNonNullableType", mark);
                Type::default()
            }
            _ => self.parse_non_array_type_rest(),
        }
    }

    fn parse_non_array_type_rest(&mut self) -> Type {
        let ahead = match self.token {
            MINUS => self.look_ahead(|p| matches!(p.next_token(), NUMERIC | BIGINT)),
            TYPE_OF => self.look_ahead(|p| p.next_token() == IMPORT),
            OPEN_BRACE => self.look_ahead(Parser::is_start_of_mapped_type),
            ASSERTS => self.look_ahead(Parser::next_is_identifier_or_keyword_on_same_line),
            _ => false,
        };
        let mark = self.mark();
        match self.token {
            NO_SUBSTITUTION_TEMPLATE | STRING | NUMERIC | BIGINT | TRUE | FALSE | NULL => {
                self.parse_literal();
                self.node("LiteralType", mark);
                Type::default()
            }
            MINUS if ahead => {
                self.next_token();
                self.parse_literal();
                self.node("PrefixUnaryExpression", mark);
                self.node("LiteralType", mark);
                Type::default()
            }
            VOID => {
                self.keyword_node();
                self.next_token();
                Type::default()
            }
            THIS => {
                self.next_token();
                self.node("ThisType", mark);
                if self.at(IS) && !self.scanner.preceding_line_break() {
                    self.next_token();
                    self.parse_type();
                    self.node("TypePredicate", mark);
                }
                Type::default()
            }
            TYPE_OF if ahead => self.parse_import_type(),
            TYPE_OF => self.parse_type_query(),
            OPEN_BRACE if ahead => {
                self.parse_mapped_type();
                Type::default()
            }
            OPEN_BRACE => {
                self.parse_object_type_members();
                self.node("TypeLiteral", mark);
                Type::default()
            }
            OPEN_BRACKET => {
                self.parse_bracketed_list(
                    Context::TupleElementTypes,
                    Parser::parse_tuple_element,
                    OPEN_BRACKET,
                    CLOSE_BRACKET,
                );
                self.node("TupleType", mark);
                Type::default()
            }
            OPEN_PAREN => {
                self.next_token();
                let inner = self.parse_type();
                self.parse_expected(CLOSE_PAREN);
                self.node("ParenthesizedType", mark);
                inner
            }
            IMPORT => self.parse_import_type(),
            ASSERTS if ahead => {
                self.keyword_node();
                self.next_token();
                let name = self.mark();
                if self.at(THIS) {
                    self.next_token();
                    self.node("ThisType", name);
                } else {
                    self.parse_identifier();
                }
                if self.parse_optional(IS) {
                    self.parse_type();
                }
                self.node("TypePredicate", mark);
                Type::default()
            }
            TEMPLATE_HEAD => {
                self.parse_template_type();
                self.node("TemplateLiteralType", mark);
                Type::default()
            }
            _ => self.parse_type_reference(),
        }
    }

    /// `parseJSDocFunctionType`: `function(…): T`, or a type named `function`.
    fn parse_jsdoc_function_type(&mut self) -> Type {
        let mark = self.mark();
        if self.try_parse_bool(|p| p.next_token() == OPEN_PAREN) {
            self.parse_expected(OPEN_PAREN);
            self.parse_delimited_list(Context::JsDocParameters, |p| {
                let parameter = p.mark();
                if p.at(THIS) || p.at(NEW) {
                    p.parse_identifier_name();
                    p.parse_expected(COLON);
                }
                p.parse_jsdoc_type();
                p.node("Parameter", parameter);
                true
            });
            self.parse_expected(CLOSE_PAREN);
            self.parse_return_type(COLON, false);
            self.node("JSDocFunctionType", mark);
            return Type {
                blocking: false,
                jsdoc_function: true,
            };
        }
        self.parse_identifier_name();
        self.node("TypeReference", mark);
        Type::default()
    }

    /// `parseTemplateType`: a template literal type, masked as a template is.
    fn parse_template_type(&mut self) {
        self.literal();
        self.token_node("TemplateHead");
        self.next_token();
        let list = self.mark();
        loop {
            let part = self.mark();
            self.parse_type();
            if !self.at(CLOSE_BRACE) {
                self.error();
                self.unfollowed();
                self.unread("an unclosed literal");
                return;
            }
            self.token = self.scanner.rescan_template();
            self.literal();
            let middle = self.at(TEMPLATE_MIDDLE);
            self.token_node(if middle {
                "TemplateMiddle"
            } else {
                "TemplateTail"
            });
            self.next_token();
            self.node("TemplateLiteralTypeSpan", part);
            if !middle {
                self.node("SyntaxList", list);
                return;
            }
        }
    }

    /// `parseTypeReference`: blocking where its name is missing.
    fn parse_type_reference(&mut self) -> Type {
        let mark = self.mark();
        let missing = !self.parse_identifier_name();
        let qualified = self.parse_entity_name_rest(true, mark);
        self.parse_type_arguments_of_type_reference();
        self.node("TypeReference", mark);
        Type {
            blocking: missing && !qualified,
            jsdoc_function: false,
        }
    }

    /// The `.name` parts of `parseEntityName`: whether one was read.
    fn parse_entity_name_rest(&mut self, allow_reserved_words: bool, mark: Mark) -> bool {
        let mut qualified = false;
        while self.parse_optional(DOT) {
            if self.at(LESS_THAN) {
                break;
            }
            qualified = true;
            self.parse_right_side_of_dot(allow_reserved_words);
            self.node("QualifiedName", mark);
        }
        qualified
    }

    /// `parseEntityName`.
    pub(super) fn parse_entity_name(&mut self, allow_reserved_words: bool) {
        let mark = self.mark();
        if allow_reserved_words {
            self.parse_identifier_name();
        } else {
            self.parse_identifier();
        }
        self.parse_entity_name_rest(allow_reserved_words, mark);
    }

    /// `parseTypeArgumentsOfTypeReference`.
    fn parse_type_arguments_of_type_reference(&mut self) {
        if !self.scanner.preceding_line_break() {
            self.token = self.scanner.rescan_less_than();
            if self.at(LESS_THAN) {
                self.parse_type_argument_list();
            }
        }
    }

    /// `parseBracketedList(TypeArguments, parseType, <, >)`.
    pub(super) fn parse_type_argument_list(&mut self) {
        self.parse_bracketed_list(
            Context::TypeArguments,
            |p| {
                p.parse_type();
                true
            },
            LESS_THAN,
            GREATER_THAN,
        );
    }

    /// `tryParseTypeArguments`.
    pub(super) fn try_parse_type_arguments(&mut self) {
        if self.at(LESS_THAN) {
            self.parse_type_argument_list();
        }
    }

    /// `parseTypeQuery`.
    fn parse_type_query(&mut self) -> Type {
        let mark = self.mark();
        self.parse_expected(TYPE_OF);
        self.parse_entity_name(true);
        if !self.scanner.preceding_line_break() {
            self.try_parse_type_arguments();
        }
        self.node("TypeQuery", mark);
        Type::default()
    }

    /// `parseImportType`.
    fn parse_import_type(&mut self) -> Type {
        let mark = self.mark();
        self.parse_optional(TYPE_OF);
        self.parse_expected(IMPORT);
        self.parse_expected(OPEN_PAREN);
        self.parse_type();
        if self.parse_optional(COMMA) {
            self.parse_expected(OPEN_BRACE);
            if self.at(WITH) || self.at(ASSERT) {
                self.next_token();
            } else {
                self.error();
                self.unfollowed();
            }
            self.parse_expected(COLON);
            self.parse_import_attributes(true);
            self.parse_optional(COMMA);
            self.parse_expected(CLOSE_BRACE);
        }
        self.parse_expected(CLOSE_PAREN);
        if self.parse_optional(DOT) {
            let qualifier = self.mark();
            self.parse_identifier_name();
            self.parse_entity_name_rest(true, qualifier);
        }
        self.parse_type_arguments_of_type_reference();
        self.node("ImportType", mark);
        Type::default()
    }

    /// `isStartOfMappedType`.
    fn is_start_of_mapped_type(&mut self) -> bool {
        self.next_token();
        if self.at(PLUS) || self.at(MINUS) {
            return self.next_token() == READONLY;
        }
        if self.at(READONLY) {
            self.next_token();
        }
        self.at(OPEN_BRACKET) && self.next_is_identifier() && self.next_token() == IN
    }

    /// `parseMappedType`.
    fn parse_mapped_type(&mut self) {
        let mark = self.mark();
        self.parse_expected(OPEN_BRACE);
        if matches!(self.token, READONLY | PLUS | MINUS) {
            let readonly = self.at(READONLY);
            self.sign_node();
            self.next_token();
            if !readonly {
                self.parse_expected(READONLY);
            }
        }
        self.parse_expected(OPEN_BRACKET);
        let parameter = self.mark();
        self.parse_identifier_name();
        self.parse_expected(IN);
        self.parse_type();
        self.node("TypeParameter", parameter);
        if self.parse_optional(AS) {
            self.parse_type();
        }
        self.parse_expected(CLOSE_BRACKET);
        if matches!(self.token, QUESTION | PLUS | MINUS) {
            let question = self.at(QUESTION);
            self.sign_node();
            self.next_token();
            if !question {
                self.parse_expected(QUESTION);
            }
        }
        self.parse_type_annotation();
        self.parse_semicolon();
        self.parse_list(Context::TypeMembers, Parser::parse_type_member);
        self.parse_expected(CLOSE_BRACE);
        self.node("MappedType", mark);
    }

    /// A mapped type's `readonly`, `+`, `-` or `?`, a child of its own.
    fn sign_node(&mut self) {
        match self.token {
            PLUS => self.token_node("PlusToken"),
            MINUS => self.token_node("MinusToken"),
            QUESTION => self.token_node("QuestionToken"),
            _ => self.keyword_node(),
        }
    }

    /// `parseObjectTypeMembers`.
    pub(super) fn parse_object_type_members(&mut self) {
        if self.parse_expected(OPEN_BRACE) {
            self.parse_list(Context::TypeMembers, Parser::parse_type_member);
            self.parse_expected(CLOSE_BRACE);
        }
    }

    /// `parseTupleElementNameOrTupleElementType`.
    fn parse_tuple_element(&mut self) -> bool {
        let named = self.look_ahead(|p| {
            if p.at(DOT_DOT_DOT) {
                p.next_token();
            }
            identifier_or_keyword(p.token)
                && (p.next_token() == COLON || (p.at(QUESTION) && p.next_token() == COLON))
        });
        let member = self.mark();
        if named {
            self.parse_optional(DOT_DOT_DOT);
            self.parse_identifier_name();
            self.parse_optional(QUESTION);
            self.parse_expected(COLON);
        }
        let mark = self.mark();
        let rest = self.parse_optional(DOT_DOT_DOT);
        self.parse_type();
        if rest {
            self.node("RestType", mark);
        } else {
            self.optional_element(mark);
        }
        if named {
            self.node("NamedTupleMember", member);
        }
        true
    }

    /// `isTypeMemberStart`.
    pub(super) fn is_type_member_start(&mut self) -> bool {
        if matches!(self.token, OPEN_PAREN | LESS_THAN | GET | SET) {
            return true;
        }
        let mut id_token = false;
        while super::modifier_kind(self.token) {
            id_token = true;
            self.next_token();
        }
        if self.at(OPEN_BRACKET) {
            return true;
        }
        if self.is_literal_property_name() {
            id_token = true;
            self.next_token();
        }
        id_token
            && (matches!(
                self.token,
                OPEN_PAREN | LESS_THAN | QUESTION | COLON | COMMA
            ) || self.can_parse_semicolon())
    }

    /// `parseTypeMember`.
    fn parse_type_member(&mut self) {
        let mark = self.mark();
        if self.at(OPEN_PAREN) || self.at(LESS_THAN) {
            self.parse_signature_member(false);
            return;
        }
        if self.at(NEW) && self.look_ahead(|p| matches!(p.next_token(), OPEN_PAREN | LESS_THAN)) {
            self.parse_signature_member(true);
            return;
        }
        self.parse_modifiers(false, false, false);
        let gets = self.parse_contextual_modifier(GET);
        if gets || self.parse_contextual_modifier(SET) {
            self.parse_accessor(TYPE_FLAG);
            self.node(if gets { "GetAccessor" } else { "SetAccessor" }, mark);
            return;
        }
        if self.is_index_signature() {
            self.parse_index_signature();
            self.node("IndexSignature", mark);
            return;
        }
        self.parse_property_name();
        self.parse_optional(QUESTION);
        let method = self.at(OPEN_PAREN) || self.at(LESS_THAN);
        if method {
            self.parse_type_parameters();
            self.parse_parameters(TYPE_FLAG);
            self.parse_return_type(COLON, true);
        } else {
            self.parse_type_annotation();
            if self.at(EQUALS) {
                self.parse_initializer();
            }
        }
        self.parse_type_member_semicolon();
        self.node(
            if method {
                "MethodSignature"
            } else {
                "PropertySignature"
            },
            mark,
        );
    }

    /// `parseSignatureMember`.
    fn parse_signature_member(&mut self, construct: bool) {
        let mark = self.mark();
        if construct {
            self.parse_expected(NEW);
        }
        self.parse_type_parameters();
        self.parse_parameters(TYPE_FLAG);
        self.parse_return_type(COLON, true);
        self.parse_type_member_semicolon();
        self.node(
            if construct {
                "ConstructSignature"
            } else {
                "CallSignature"
            },
            mark,
        );
    }

    /// `parseTypeMemberSemicolon`.
    pub(super) fn parse_type_member_semicolon(&mut self) {
        if !self.parse_optional(COMMA) {
            self.parse_semicolon();
        }
    }

    /// `isIndexSignature`.
    pub(super) fn is_index_signature(&mut self) -> bool {
        self.at(OPEN_BRACKET) && self.look_ahead(Parser::is_unambiguously_index_signature)
    }

    fn is_unambiguously_index_signature(&mut self) -> bool {
        self.next_token();
        if self.at(DOT_DOT_DOT) || self.at(CLOSE_BRACKET) {
            return true;
        }
        if super::modifier_kind(self.token) {
            self.next_token();
            if self.is_identifier() {
                return true;
            }
        } else if !self.is_identifier() {
            return false;
        } else {
            self.next_token();
        }
        if self.at(COLON) || self.at(COMMA) {
            return true;
        }
        if !self.at(QUESTION) {
            return false;
        }
        self.next_token();
        matches!(self.token, COLON | COMMA | CLOSE_BRACKET)
    }

    /// `parseIndexSignatureDeclaration` after its modifiers.
    pub(super) fn parse_index_signature(&mut self) {
        self.parse_bracketed_list(
            Context::Parameters,
            |p| {
                p.parse_parameter(false, true);
                true
            },
            OPEN_BRACKET,
            CLOSE_BRACKET,
        );
        self.parse_type_annotation();
        self.parse_type_member_semicolon();
    }

    /// `parseTypeParameters`.
    pub(super) fn parse_type_parameters(&mut self) {
        if self.at(LESS_THAN) {
            self.parse_bracketed_list(
                Context::TypeParameters,
                Parser::parse_type_parameter,
                LESS_THAN,
                GREATER_THAN,
            );
        }
    }

    /// `parseTypeParameter`.
    fn parse_type_parameter(&mut self) -> bool {
        let mark = self.mark();
        self.parse_modifiers(false, true, false);
        self.parse_identifier();
        if self.parse_optional(EXTENDS) {
            if self.is_start_of_type(false) || !self.is_start_of_expression() {
                self.parse_type();
            } else {
                self.parse_unary();
            }
        }
        if self.parse_optional(EQUALS) {
            self.parse_type();
        }
        self.node("TypeParameter", mark);
        true
    }

    /// `parseParameters`: `false` where the `(` is missing (a missing list).
    pub(super) fn parse_parameters(&mut self, flags: u8) -> bool {
        if !self.parse_expected(OPEN_PAREN) {
            self.unfollowed();
            self.node_list(self.mark(), self.scanner.full_start());
            return false;
        }
        self.parse_parameters_worker(flags, true);
        self.parse_expected(CLOSE_PAREN);
        true
    }

    /// `parseParametersWorker`: `false` where a speculative parameter gives up.
    pub(super) fn parse_parameters_worker(&mut self, flags: u8, allow_ambiguity: bool) -> bool {
        let saved = self.context_flags & (YIELD_CONTEXT | AWAIT_CONTEXT);
        let outer_await = self.in_context(AWAIT_CONTEXT);
        self.set_context(YIELD_CONTEXT, flags & super::statements::YIELD_FLAG != 0);
        self.set_context(AWAIT_CONTEXT, flags & super::statements::AWAIT_FLAG != 0);
        let element: fn(&mut Self) -> bool = match (allow_ambiguity, outer_await) {
            (true, true) => |p| p.parse_parameter(true, true),
            (true, false) => |p| p.parse_parameter(false, true),
            (false, true) => |p| p.parse_parameter(true, false),
            (false, false) => |p| p.parse_parameter(false, false),
        };
        let read = self.parse_delimited_list(Context::Parameters, element);
        self.context_flags = (self.context_flags & !(YIELD_CONTEXT | AWAIT_CONTEXT)) | saved;
        read
    }

    /// `parseParameterWorker`: `false` where, unambiguous only, no parameter name starts.
    pub(super) fn parse_parameter(&mut self, outer_await: bool, allow_ambiguity: bool) -> bool {
        let mark = self.mark();
        let modifiers = self.with_context(AWAIT_CONTEXT, outer_await, |p| {
            p.parse_modifiers(true, false, false)
        });
        if self.at(THIS) {
            self.token_node("Identifier");
            self.next_token();
            self.parse_type_annotation();
            self.node("Parameter", mark);
            return true;
        }
        self.parse_optional(DOT_DOT_DOT);
        if !allow_ambiguity && !self.is_parameter_name_start() {
            return false;
        }
        let named = self.parse_identifier_or_pattern();
        if !named && !modifiers.any && super::modifier_kind(self.token) {
            self.skip_token();
        }
        self.parse_optional(QUESTION);
        self.parse_type_annotation();
        self.parse_initializer();
        self.node("Parameter", mark);
        true
    }

    /// `isParameterNameStart`.
    fn is_parameter_name_start(&self) -> bool {
        self.is_binding_identifier() || self.at(OPEN_BRACKET) || self.at(OPEN_BRACE)
    }

    /// `isStartOfParameter(false)`.
    pub(super) fn is_start_of_parameter(&mut self, jsdoc: bool) -> bool {
        self.at(DOT_DOT_DOT)
            || self.is_binding_identifier_or_pattern()
            || super::modifier_kind(self.token)
            || self.at(AT)
            || self.is_start_of_type(!jsdoc)
    }

    /// `isStartOfType`.
    pub(super) fn is_start_of_type(&mut self, in_start_of_parameter: bool) -> bool {
        match self.token {
            ANY
            | UNKNOWN_KEYWORD
            | STRING_KEYWORD
            | NUMBER
            | BIGINT_KEYWORD
            | BOOLEAN
            | READONLY
            | SYMBOL
            | UNIQUE
            | VOID
            | UNDEFINED
            | NULL
            | THIS
            | TYPE_OF
            | NEVER
            | OPEN_BRACE
            | OPEN_BRACKET
            | LESS_THAN
            | BAR
            | AMPERSAND
            | NEW
            | STRING
            | NUMERIC
            | BIGINT
            | TRUE
            | FALSE
            | OBJECT
            | ASTERISK
            | QUESTION
            | EXCLAMATION
            | DOT_DOT_DOT
            | INFER
            | IMPORT
            | ASSERTS
            | NO_SUBSTITUTION_TEMPLATE
            | TEMPLATE_HEAD => true,
            FUNCTION => !in_start_of_parameter,
            MINUS => {
                !in_start_of_parameter
                    && self.look_ahead(|p| matches!(p.next_token(), NUMERIC | BIGINT))
            }
            OPEN_PAREN => {
                !in_start_of_parameter
                    && self.look_ahead(|p| {
                        p.next_token();
                        p.at(CLOSE_PAREN)
                            || p.is_start_of_parameter(false)
                            || p.is_start_of_type(false)
                    })
            }
            _ => self.is_identifier(),
        }
    }
}
