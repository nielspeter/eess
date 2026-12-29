//! TypeScript's statement and declaration parse (`parseStatement`, `parseDeclaration`, classes,
//! modifiers, bindings, imports and exports).
use super::scanner::*;
use super::types::TYPE_FLAG;
use super::{
    AWAIT_CONTEXT, Context, DECORATOR_CONTEXT, DISALLOW_IN, Expr, Modifiers, Parser, YIELD_CONTEXT,
};

/// `SignatureFlags`.
pub(super) const YIELD_FLAG: u8 = 1;
pub(super) const AWAIT_FLAG: u8 = 2;
const IGNORE_MISSING_OPEN_BRACE: u8 = 16;

/// The `SignatureFlags` of a generator and of an async function.
pub(super) fn function_flags(generator: bool, is_async: bool) -> u8 {
    (if generator { YIELD_FLAG } else { 0 }) | (if is_async { AWAIT_FLAG } else { 0 })
}

impl Parser<'_> {
    /// `parseStatement`.
    pub(super) fn parse_statement(&mut self) {
        if !self.enter() {
            return;
        }
        self.statement();
        self.leave();
    }

    fn statement(&mut self) {
        let declaration = match self.token {
            LET => self.look_ahead(Parser::next_is_binding_identifier_or_destructuring),
            AWAIT => self.is_await_using_declaration(),
            USING => self.is_using_declaration(),
            _ => false,
        };
        match self.token {
            SEMICOLON => {
                self.next_token();
            }
            OPEN_BRACE => self.parse_block(false),
            VAR => self.parse_variable_statement(),
            LET | AWAIT | USING if declaration => self.parse_variable_statement(),
            FUNCTION => self.parse_function_declaration(Modifiers::default()),
            CLASS => self.parse_class(Modifiers::default()),
            IF => self.parse_if(),
            DO => self.parse_do(),
            WHILE => self.parse_while(),
            FOR => self.parse_for(),
            CONTINUE | BREAK => {
                self.next_token();
                if !self.can_parse_semicolon() {
                    self.parse_identifier();
                }
                self.parse_semicolon();
            }
            RETURN => {
                self.next_token();
                if !self.can_parse_semicolon() {
                    self.with_context(DISALLOW_IN, false, Parser::parse_expression);
                }
                self.parse_semicolon();
            }
            _ => self.statement_rest(),
        }
    }

    fn statement_rest(&mut self) {
        let declaration = matches!(
            self.token,
            ASYNC
                | INTERFACE
                | TYPE
                | MODULE
                | NAMESPACE
                | DECLARE
                | CONST
                | ENUM
                | EXPORT
                | IMPORT
                | PRIVATE
                | PROTECTED
                | PUBLIC
                | ABSTRACT
                | ACCESSOR
                | STATIC
                | READONLY
                | GLOBAL
        ) && self.look_ahead(Parser::is_declaration);
        match self.token {
            WITH => {
                self.next_token();
                self.parse_parenthesized_condition();
                self.parse_statement();
            }
            SWITCH => self.parse_switch(),
            THROW => {
                self.next_token();
                if !self.scanner.preceding_line_break() {
                    self.with_context(DISALLOW_IN, false, Parser::parse_expression);
                }
                self.try_parse_semicolon();
            }
            TRY | CATCH | FINALLY => self.parse_try(),
            DEBUGGER => {
                self.next_token();
                self.parse_semicolon();
            }
            AT => self.parse_declaration(),
            _ if declaration => self.parse_declaration(),
            _ => self.parse_expression_or_labeled_statement(),
        }
    }

    /// `parseExpressionOrLabeledStatement`.
    fn parse_expression_or_labeled_statement(&mut self) {
        let expr = self.with_context(DISALLOW_IN, false, Parser::parse_expression_kind);
        if expr == Expr::Identifier && self.parse_optional(COLON) {
            self.parse_statement();
        } else if !self.try_parse_semicolon() {
            self.error();
            self.write(";");
        }
    }

    /// `(` condition `)`, as `if`, `while` and `with` read it.
    fn parse_parenthesized_condition(&mut self) {
        self.parse_expected(OPEN_PAREN);
        self.with_context(DISALLOW_IN, false, Parser::parse_expression);
        self.parse_expected(CLOSE_PAREN);
    }

    fn parse_if(&mut self) {
        self.next_token();
        self.parse_parenthesized_condition();
        self.parse_statement();
        if self.parse_optional(ELSE) {
            self.parse_statement();
        }
    }

    fn parse_do(&mut self) {
        self.next_token();
        self.parse_statement();
        self.parse_expected(WHILE);
        self.parse_parenthesized_condition();
        self.parse_optional(SEMICOLON);
    }

    fn parse_while(&mut self) {
        self.next_token();
        self.parse_parenthesized_condition();
        self.parse_statement();
    }

    /// `parseForOrForInOrForOfStatement`.
    fn parse_for(&mut self) {
        self.next_token();
        let is_await = self.parse_optional(AWAIT);
        self.parse_expected(OPEN_PAREN);
        if !self.at(SEMICOLON) {
            let declaration = matches!(self.token, VAR | LET | CONST)
                || (self.at(USING)
                    && self.look_ahead(|p| p.next_is_binding_identifier_on_same_line(true)))
                || (self.at(AWAIT)
                    && self.look_ahead(|p| {
                        p.next_token() == USING && p.next_is_binding_identifier_on_same_line(false)
                    }));
            if declaration {
                self.parse_variable_declaration_list(true);
            } else {
                self.with_context(DISALLOW_IN, true, Parser::parse_expression);
            }
        }
        let of = if is_await {
            self.parse_expected(OF)
        } else {
            self.parse_optional(OF)
        };
        if of {
            self.with_context(DISALLOW_IN, false, |p| p.parse_assignment(true));
            self.parse_expected(CLOSE_PAREN);
        } else if self.parse_optional(IN) {
            self.with_context(DISALLOW_IN, false, Parser::parse_expression);
            self.parse_expected(CLOSE_PAREN);
        } else {
            self.parse_expected(SEMICOLON);
            if !self.at(SEMICOLON) && !self.at(CLOSE_PAREN) {
                self.with_context(DISALLOW_IN, false, Parser::parse_expression);
            }
            self.parse_expected(SEMICOLON);
            if !self.at(CLOSE_PAREN) {
                self.with_context(DISALLOW_IN, false, Parser::parse_expression);
            }
            self.parse_expected(CLOSE_PAREN);
        }
        self.parse_statement();
    }

    fn parse_switch(&mut self) {
        self.next_token();
        self.parse_expected(OPEN_PAREN);
        self.with_context(DISALLOW_IN, false, Parser::parse_expression);
        self.parse_expected(CLOSE_PAREN);
        self.parse_expected(OPEN_BRACE);
        self.parse_list(Context::SwitchClauses, |p| {
            if p.parse_optional(CASE) {
                p.with_context(DISALLOW_IN, false, Parser::parse_expression);
            } else {
                p.parse_expected(DEFAULT);
            }
            p.parse_expected(COLON);
            p.parse_list(Context::SwitchClauseStatements, Parser::parse_statement);
        });
        self.parse_expected(CLOSE_BRACE);
    }

    fn parse_try(&mut self) {
        self.parse_expected(TRY);
        self.parse_block(false);
        let catch = self.at(CATCH);
        if catch {
            self.next_token();
            if self.parse_optional(OPEN_PAREN) {
                self.parse_variable_declaration(false);
                self.parse_expected(CLOSE_PAREN);
            }
            self.parse_block(false);
        }
        if !catch || self.at(FINALLY) {
            self.parse_expected(FINALLY);
            self.parse_block(false);
        }
    }

    /// `parseBlock`.
    pub(super) fn parse_block(&mut self, ignore_missing_open_brace: bool) {
        self.unread("a block");
        let open = self.parse_expected(OPEN_BRACE);
        if open || ignore_missing_open_brace {
            self.parse_list(Context::BlockStatements, Parser::parse_statement);
            self.parse_expected(CLOSE_BRACE);
            if self.at(EQUALS) {
                self.skip_token();
            }
        }
    }

    /// `parseFunctionBlock`.
    pub(super) fn parse_function_block(&mut self, flags: u8, ignore_missing_open_brace: bool) {
        let saved = self.context_flags & (YIELD_CONTEXT | AWAIT_CONTEXT | DECORATOR_CONTEXT);
        self.set_context(YIELD_CONTEXT, flags & YIELD_FLAG != 0);
        self.set_context(AWAIT_CONTEXT, flags & AWAIT_FLAG != 0);
        self.set_context(DECORATOR_CONTEXT, false);
        self.parse_block(ignore_missing_open_brace || flags & IGNORE_MISSING_OPEN_BRACE != 0);
        self.context_flags =
            (self.context_flags & !(YIELD_CONTEXT | AWAIT_CONTEXT | DECORATOR_CONTEXT)) | saved;
    }

    /// `parseFunctionBlockOrSemicolon`.
    fn parse_function_block_or_semicolon(&mut self, flags: u8) {
        if !self.at(OPEN_BRACE) {
            if flags & TYPE_FLAG != 0 {
                self.parse_type_member_semicolon();
                return;
            }
            if self.can_parse_semicolon() {
                self.parse_semicolon();
                return;
            }
        }
        self.parse_function_block(flags, false);
    }

    /// `isDeclaration`, in a lookahead.
    fn is_declaration(&mut self) -> bool {
        loop {
            match self.token {
                VAR | LET | CONST | FUNCTION | CLASS | ENUM => return true,
                USING => return self.is_using_declaration(),
                AWAIT => return self.is_await_using_declaration(),
                INTERFACE | TYPE | DEFER => {
                    self.next_token();
                    return !self.scanner.preceding_line_break() && self.is_identifier();
                }
                MODULE | NAMESPACE => {
                    self.next_token();
                    return !self.scanner.preceding_line_break()
                        && (self.is_identifier() || self.at(STRING));
                }
                ABSTRACT | ACCESSOR | ASYNC | DECLARE | PRIVATE | PROTECTED | PUBLIC | READONLY => {
                    let previous = self.token;
                    self.next_token();
                    if self.scanner.preceding_line_break() {
                        return false;
                    }
                    if previous == DECLARE && self.at(TYPE) {
                        return true;
                    }
                }
                GLOBAL => {
                    self.next_token();
                    return matches!(self.token, OPEN_BRACE | IDENTIFIER | EXPORT);
                }
                IMPORT => {
                    self.next_token();
                    return matches!(self.token, DEFER | STRING | ASTERISK | OPEN_BRACE)
                        || identifier_or_keyword(self.token);
                }
                EXPORT => {
                    let mut next = self.next_token();
                    if next == TYPE {
                        next = self.look_ahead(Parser::next_token);
                    }
                    if matches!(next, EQUALS | ASTERISK | OPEN_BRACE | DEFAULT | AS | AT) {
                        return true;
                    }
                }
                STATIC => {
                    self.next_token();
                }
                _ => return false,
            }
        }
    }

    /// `isStartOfStatement`.
    pub(super) fn is_start_of_statement(&mut self) -> bool {
        match self.token {
            AT | SEMICOLON | OPEN_BRACE | VAR | LET | USING | FUNCTION | CLASS | ENUM | IF | DO
            | WHILE | FOR | CONTINUE | BREAK | RETURN | WITH | SWITCH | THROW | TRY | DEBUGGER
            | CATCH | FINALLY => true,
            IMPORT => {
                self.look_ahead(Parser::is_declaration)
                    || self.look_ahead(|p| matches!(p.next_token(), OPEN_PAREN | LESS_THAN | DOT))
            }
            CONST | EXPORT => self.look_ahead(Parser::is_declaration),
            ASYNC | DECLARE | INTERFACE | MODULE | NAMESPACE | TYPE | GLOBAL | DEFER => true,
            ACCESSOR | PUBLIC | PRIVATE | PROTECTED | STATIC | READONLY => {
                self.look_ahead(Parser::is_declaration)
                    || !self.look_ahead(Parser::next_is_identifier_or_keyword_on_same_line)
            }
            _ => self.is_start_of_expression(),
        }
    }

    /// `nextTokenIsBindingIdentifierOrStartOfDestructuring`.
    fn next_is_binding_identifier_or_destructuring(&mut self) -> bool {
        self.next_token();
        self.is_binding_identifier() || self.at(OPEN_BRACE) || self.at(OPEN_BRACKET)
    }

    /// `nextTokenIsBindingIdentifierOrStartOfDestructuringOnSameLine`.
    fn next_is_binding_identifier_on_same_line(&mut self, disallow_of: bool) -> bool {
        self.next_token();
        if disallow_of && self.at(OF) {
            return self.look_ahead(|p| matches!(p.next_token(), EQUALS | SEMICOLON | COLON));
        }
        (self.is_binding_identifier() || self.at(OPEN_BRACE))
            && !self.scanner.preceding_line_break()
    }

    fn is_using_declaration(&mut self) -> bool {
        self.look_ahead(|p| p.next_is_binding_identifier_on_same_line(false))
    }

    fn is_await_using_declaration(&mut self) -> bool {
        self.look_ahead(|p| {
            p.next_token() == USING && p.next_is_binding_identifier_on_same_line(false)
        })
    }

    /// `parseDeclaration`.
    fn parse_declaration(&mut self) {
        let modifiers = self.parse_modifiers(true, false, false);
        match self.token {
            VAR | LET | CONST | USING | AWAIT => self.parse_variable_statement(),
            FUNCTION => self.parse_function_declaration(modifiers),
            CLASS => self.parse_class(modifiers),
            INTERFACE => {
                self.next_token();
                self.parse_identifier();
                self.parse_type_parameters();
                self.parse_heritage_clauses();
                self.parse_object_type_members();
            }
            TYPE => self.parse_type_alias(),
            ENUM => self.parse_enum(),
            GLOBAL | MODULE | NAMESPACE => self.parse_module_declaration(),
            IMPORT => self.parse_import_declaration(),
            EXPORT => {
                self.next_token();
                match self.token {
                    DEFAULT | EQUALS => self.parse_export_assignment(),
                    AS => {
                        self.next_token();
                        self.parse_expected(NAMESPACE);
                        self.parse_identifier();
                        self.parse_semicolon();
                    }
                    _ => self.parse_export_declaration(),
                }
            }
            _ => {
                if modifiers.any {
                    self.error();
                    self.unfollowed();
                }
            }
        }
    }

    /// `parseVariableStatement` without its modifiers.
    fn parse_variable_statement(&mut self) {
        self.parse_variable_declaration_list(false);
        self.parse_semicolon();
    }

    /// `parseVariableDeclarationList`.
    fn parse_variable_declaration_list(&mut self, in_for_initializer: bool) {
        if self.at(AWAIT) {
            self.next_token();
        }
        self.next_token();
        if self.at(OF)
            && self.look_ahead(|p| p.next_is_identifier() && p.next_token() == CLOSE_PAREN)
        {
            return;
        }
        let saved = self.in_context(DISALLOW_IN);
        self.set_context(DISALLOW_IN, in_for_initializer);
        let element: fn(&mut Self) -> bool = if in_for_initializer {
            |p| {
                p.parse_variable_declaration(false);
                true
            }
        } else {
            |p| {
                p.parse_variable_declaration(true);
                true
            }
        };
        self.parse_delimited_list(Context::VariableDeclarations, element);
        self.set_context(DISALLOW_IN, saved);
    }

    /// `parseVariableDeclaration`.
    fn parse_variable_declaration(&mut self, allow_exclamation: bool) {
        let identifier = !self.at(OPEN_BRACKET) && !self.at(OPEN_BRACE);
        self.parse_identifier_or_pattern();
        if allow_exclamation
            && identifier
            && self.at(EXCLAMATION)
            && !self.scanner.preceding_line_break()
        {
            self.next_token();
        }
        self.parse_type_annotation();
        if !(self.at(IN) || self.at(OF)) {
            self.parse_initializer();
        }
    }

    /// `parseIdentifierOrPattern`: `false` where a name is missing.
    pub(super) fn parse_identifier_or_pattern(&mut self) -> bool {
        let mark = self.mark();
        match self.token {
            OPEN_BRACKET => {
                self.next_token();
                self.with_context(DISALLOW_IN, false, |p| {
                    p.parse_delimited_list(Context::ArrayBindingElements, |p| {
                        let element = p.mark();
                        if p.at(COMMA) {
                            p.hole_node();
                        } else {
                            p.parse_optional(DOT_DOT_DOT);
                            p.parse_identifier_or_pattern();
                            p.parse_initializer();
                            p.node("BindingElement", element);
                        }
                        true
                    })
                });
                self.parse_expected(CLOSE_BRACKET);
                self.node("ArrayBindingPattern", mark);
                true
            }
            OPEN_BRACE => {
                self.next_token();
                self.with_context(DISALLOW_IN, false, |p| {
                    p.parse_delimited_list(Context::ObjectBindingElements, |p| {
                        let element = p.mark();
                        p.parse_object_binding_element();
                        p.node("BindingElement", element);
                        true
                    })
                });
                self.parse_expected(CLOSE_BRACE);
                self.node("ObjectBindingPattern", mark);
                true
            }
            _ => self.parse_binding_identifier(),
        }
    }

    /// `parseObjectBindingElement`.
    fn parse_object_binding_element(&mut self) {
        self.parse_optional(DOT_DOT_DOT);
        let identifier = self.is_binding_identifier();
        self.parse_property_name();
        if !(identifier && !self.at(COLON)) {
            self.parse_expected(COLON);
            self.parse_identifier_or_pattern();
        }
        self.parse_initializer();
    }

    /// `parseFunctionDeclaration` after its modifiers.
    fn parse_function_declaration(&mut self, modifiers: Modifiers) {
        let saved = self.in_context(AWAIT_CONTEXT);
        self.parse_expected(FUNCTION);
        let generator = self.parse_optional(ASTERISK);
        if !modifiers.default || self.is_binding_identifier() {
            self.parse_binding_identifier();
        }
        let flags = function_flags(generator, modifiers.is_async);
        self.parse_type_parameters();
        if modifiers.export {
            self.set_context(AWAIT_CONTEXT, true);
        }
        self.parse_parameters(flags);
        self.parse_return_type(COLON, false);
        self.parse_function_block_or_semicolon(flags);
        self.set_context(AWAIT_CONTEXT, saved);
    }

    /// `parseMethodDeclaration` after its name.
    pub(super) fn parse_method(&mut self, generator: bool, is_async: bool, extra: u8) {
        let flags = function_flags(generator, is_async);
        self.parse_type_parameters();
        self.parse_parameters(flags);
        self.parse_return_type(COLON, false);
        self.parse_function_block_or_semicolon(flags | extra);
    }

    /// `parseAccessorDeclaration` after its `get` or `set`.
    pub(super) fn parse_accessor(&mut self, flags: u8) {
        self.parse_property_name();
        self.parse_type_parameters();
        self.parse_parameters(0);
        self.parse_return_type(COLON, false);
        self.parse_function_block_or_semicolon(flags);
    }

    /// `parseClassDeclarationOrExpression` after its modifiers.
    pub(super) fn parse_class(&mut self, modifiers: Modifiers) {
        let saved = self.in_context(AWAIT_CONTEXT);
        self.parse_expected(CLASS);
        if self.is_binding_identifier()
            && !(self.at(IMPLEMENTS) && self.look_ahead(|p| identifier_or_keyword(p.next_token())))
        {
            self.next_token();
        }
        self.parse_type_parameters();
        if modifiers.export {
            self.set_context(AWAIT_CONTEXT, true);
        }
        self.parse_heritage_clauses();
        if self.parse_expected(OPEN_BRACE) {
            self.parse_list(Context::ClassMembers, Parser::parse_class_element);
            self.parse_expected(CLOSE_BRACE);
        }
        self.set_context(AWAIT_CONTEXT, saved);
    }

    /// `parseHeritageClauses`.
    fn parse_heritage_clauses(&mut self) {
        if self.at(EXTENDS) || self.at(IMPLEMENTS) {
            self.parse_list(Context::HeritageClauses, |p| {
                p.next_token();
                p.parse_delimited_list(Context::HeritageClauseElement, |p| {
                    let expr = p.parse_left_hand_side();
                    if expr != Expr::WithTypeArguments {
                        p.try_parse_type_arguments();
                    }
                    true
                });
            });
        }
    }

    /// `isClassMemberStart`, in a lookahead.
    pub(super) fn is_class_member_start(&mut self) -> bool {
        if self.at(AT) {
            return true;
        }
        let mut id_token = None;
        while super::modifier_kind(self.token) {
            id_token = Some(self.token);
            if super::class_member_modifier(self.token) {
                return true;
            }
            self.next_token();
        }
        if self.at(ASTERISK) {
            return true;
        }
        if self.is_literal_property_name() {
            id_token = Some(self.token);
            self.next_token();
        }
        if self.at(OPEN_BRACKET) {
            return true;
        }
        let Some(id_token) = id_token else {
            return false;
        };
        if !keyword(id_token) || id_token == SET || id_token == GET {
            return true;
        }
        matches!(
            self.token,
            OPEN_PAREN | LESS_THAN | EXCLAMATION | COLON | EQUALS | QUESTION
        ) || self.can_parse_semicolon()
    }

    /// `parseClassElement`.
    fn parse_class_element(&mut self) {
        if self.parse_optional(SEMICOLON) {
            return;
        }
        let modifiers = self.parse_modifiers(true, true, true);
        if self.at(STATIC) && self.look_ahead(|p| p.next_token() == OPEN_BRACE) {
            self.next_token();
            let saved = self.context_flags & (YIELD_CONTEXT | AWAIT_CONTEXT);
            self.set_context(YIELD_CONTEXT, false);
            self.set_context(AWAIT_CONTEXT, true);
            self.parse_block(false);
            self.context_flags = (self.context_flags & !(YIELD_CONTEXT | AWAIT_CONTEXT)) | saved;
            return;
        }
        if self.parse_contextual_modifier(GET) || self.parse_contextual_modifier(SET) {
            self.parse_accessor(0);
            return;
        }
        if (self.at(CONSTRUCTOR) || self.at(STRING)) && self.try_parse_constructor() {
            return;
        }
        if self.is_index_signature() {
            self.parse_index_signature();
            return;
        }
        if identifier_or_keyword(self.token)
            || matches!(
                self.token,
                STRING | NUMERIC | BIGINT | ASTERISK | OPEN_BRACKET
            )
        {
            self.parse_property_or_method(modifiers);
            return;
        }
        if modifiers.any {
            self.error();
            self.unfollowed();
            self.parse_property_rest(false);
        }
    }

    /// `tryParseConstructorDeclaration`.
    fn try_parse_constructor(&mut self) -> bool {
        self.try_parse_bool(|p| {
            let named = if p.at(CONSTRUCTOR) {
                p.next_token();
                true
            } else {
                p.look_ahead(|q| q.next_token() == OPEN_PAREN)
                    && p.try_parse_bool(|q| {
                        let constructor =
                            matches!(q.scanner.token_text(), "\"constructor\"" | "'constructor'");
                        q.parse_literal();
                        constructor
                    })
            };
            if !named {
                return false;
            }
            p.parse_type_parameters();
            p.parse_parameters(0);
            p.parse_return_type(COLON, false);
            p.parse_function_block_or_semicolon(0);
            true
        })
    }

    /// `parsePropertyOrMethodDeclaration`.
    fn parse_property_or_method(&mut self, modifiers: Modifiers) {
        let asterisk = self.parse_optional(ASTERISK);
        self.parse_property_name();
        let question = self.parse_optional(QUESTION);
        if asterisk || self.at(OPEN_PAREN) || self.at(LESS_THAN) {
            self.parse_method(asterisk, modifiers.is_async, 0);
            return;
        }
        self.parse_property_rest(question);
    }

    /// `parsePropertyDeclaration` after its name.
    fn parse_property_rest(&mut self, question: bool) {
        if !question && !self.scanner.preceding_line_break() {
            self.parse_optional(EXCLAMATION);
        }
        let typed = self.at(COLON);
        self.parse_type_annotation();
        self.with_context(
            YIELD_CONTEXT | AWAIT_CONTEXT | DISALLOW_IN,
            false,
            Parser::parse_initializer,
        );
        self.parse_semicolon_after_property_name(typed);
    }

    /// `parseSemicolonAfterPropertyName`.
    fn parse_semicolon_after_property_name(&mut self, typed: bool) {
        if self.at(AT) && !self.scanner.preceding_line_break() {
            self.error();
            return;
        }
        if self.at(OPEN_PAREN) {
            self.error();
            self.skip_token();
            return;
        }
        if typed && !self.can_parse_semicolon() {
            self.error();
            return;
        }
        if !self.try_parse_semicolon() {
            self.error();
        }
    }

    /// `parseModifiers`.
    pub(super) fn parse_modifiers(
        &mut self,
        allow_decorators: bool,
        permit_const: bool,
        stop_on_static_block: bool,
    ) -> Modifiers {
        let mark = self.mark();
        let mut modifiers = Modifiers::default();
        let mut seen_static = false;
        if allow_decorators && self.at(AT) {
            while self.try_parse_decorator() {
                modifiers.any = true;
            }
        }
        let mut leading = false;
        while let Some(kind) =
            self.try_parse_modifier(seen_static, permit_const, stop_on_static_block)
        {
            seen_static |= kind == STATIC;
            modifiers.note(kind);
            leading = true;
        }
        let mut trailing = false;
        if leading && allow_decorators && self.at(AT) {
            while self.try_parse_decorator() {
                trailing = true;
            }
        }
        if trailing {
            while let Some(kind) =
                self.try_parse_modifier(seen_static, permit_const, stop_on_static_block)
            {
                seen_static |= kind == STATIC;
                modifiers.note(kind);
            }
        }
        if modifiers.any {
            self.node("SyntaxList", mark);
        }
        modifiers
    }

    /// `tryParseDecorator`.
    fn try_parse_decorator(&mut self) -> bool {
        if !self.parse_optional(AT) {
            return false;
        }
        self.unread("a decorator");
        self.with_context(DECORATOR_CONTEXT, true, |p| {
            if p.in_context(AWAIT_CONTEXT) && p.at(AWAIT) {
                p.parse_identifier();
                p.next_token();
                let expr = p.parse_member_rest(Expr::Identifier, true);
                p.parse_call_rest(expr);
            } else {
                p.parse_left_hand_side();
            }
        });
        true
    }

    /// `tryParseModifier`.
    fn try_parse_modifier(
        &mut self,
        seen_static: bool,
        permit_const: bool,
        stop_on_static_block: bool,
    ) -> Option<Kind> {
        let kind = self.token;
        let saved = self.nodes.as_ref().map(|n| n.events.len());
        self.keyword_node();
        let read = if kind == CONST && permit_const {
            self.try_parse_bool(Parser::next_is_on_same_line_and_can_follow_modifier)
        } else if kind == STATIC
            && ((stop_on_static_block && self.look_ahead(|p| p.next_token() == OPEN_BRACE))
                || seen_static)
        {
            false
        } else {
            super::modifier_kind(kind) && self.try_parse_bool(Parser::next_can_follow_modifier)
        };
        if !read && let (Some(nodes), Some(saved)) = (&mut self.nodes, saved) {
            nodes.events.truncate(saved);
        }
        read.then_some(kind)
    }

    /// `parseContextualModifier`.
    pub(super) fn parse_contextual_modifier(&mut self, kind: Kind) -> bool {
        self.at(kind) && self.try_parse_bool(Parser::next_can_follow_modifier)
    }

    /// `nextTokenCanFollowModifier`.
    fn next_can_follow_modifier(&mut self) -> bool {
        match self.token {
            CONST => self.next_token() == ENUM,
            EXPORT => {
                self.next_token();
                if self.at(DEFAULT) {
                    return self.look_ahead(Parser::next_can_follow_default);
                }
                if self.at(TYPE) {
                    return self.look_ahead(|p| {
                        p.next_token();
                        p.can_follow_export_modifier()
                    });
                }
                self.can_follow_export_modifier()
            }
            DEFAULT => self.next_can_follow_default(),
            STATIC => {
                self.next_token();
                self.can_follow_modifier()
            }
            GET | SET => {
                self.next_token();
                self.at(OPEN_BRACKET) || self.is_literal_property_name()
            }
            _ => self.next_is_on_same_line_and_can_follow_modifier(),
        }
    }

    fn next_is_on_same_line_and_can_follow_modifier(&mut self) -> bool {
        self.next_token();
        !self.scanner.preceding_line_break() && self.can_follow_modifier()
    }

    fn can_follow_export_modifier(&mut self) -> bool {
        self.at(AT)
            || (!matches!(self.token, ASTERISK | AS | OPEN_BRACE) && self.can_follow_modifier())
    }

    /// `canFollowModifier`.
    fn can_follow_modifier(&self) -> bool {
        matches!(
            self.token,
            OPEN_BRACKET | OPEN_BRACE | ASTERISK | DOT_DOT_DOT
        ) || self.is_literal_property_name()
    }

    /// `nextTokenCanFollowDefaultKeyword`.
    fn next_can_follow_default(&mut self) -> bool {
        self.next_token();
        match self.token {
            CLASS | FUNCTION | INTERFACE | AT => true,
            ABSTRACT => {
                self.look_ahead(|p| p.next_token() == CLASS && !p.scanner.preceding_line_break())
            }
            ASYNC => {
                self.look_ahead(|p| p.next_token() == FUNCTION && !p.scanner.preceding_line_break())
            }
            _ => false,
        }
    }

    /// `parseTypeAliasDeclaration` from its `type`.
    fn parse_type_alias(&mut self) {
        self.parse_expected(TYPE);
        self.parse_identifier();
        self.parse_type_parameters();
        self.parse_expected(EQUALS);
        let intrinsic = self.at(INTRINSIC)
            && self.try_parse_bool(|p| {
                p.next_token();
                !p.at(DOT)
            });
        if !intrinsic {
            self.parse_type();
        }
        self.parse_semicolon();
    }

    /// `parseEnumDeclaration` from its `enum`.
    fn parse_enum(&mut self) {
        self.parse_expected(ENUM);
        self.parse_identifier();
        if self.parse_expected(OPEN_BRACE) {
            self.with_context(YIELD_CONTEXT | AWAIT_CONTEXT, false, |p| {
                p.parse_delimited_list(Context::EnumMembers, |p| {
                    p.parse_property_name();
                    p.with_context(DISALLOW_IN, false, Parser::parse_initializer);
                    true
                })
            });
            self.parse_expected(CLOSE_BRACE);
        }
    }

    /// `parseModuleDeclaration` from its keyword.
    fn parse_module_declaration(&mut self) {
        if self.at(GLOBAL) {
            self.parse_identifier();
            self.parse_ambient_module_rest();
            return;
        }
        if !self.parse_optional(NAMESPACE) {
            self.parse_expected(MODULE);
            if self.at(STRING) {
                self.parse_literal();
                self.parse_ambient_module_rest();
                return;
            }
        }
        self.parse_identifier();
        while self.parse_optional(DOT) {
            self.parse_identifier_name();
        }
        self.parse_module_block();
    }

    fn parse_ambient_module_rest(&mut self) {
        if self.at(OPEN_BRACE) {
            self.parse_module_block();
        } else {
            self.parse_semicolon();
        }
    }

    /// `parseModuleBlock`.
    fn parse_module_block(&mut self) {
        if self.parse_expected(OPEN_BRACE) {
            self.parse_list(Context::BlockStatements, Parser::parse_statement);
            self.parse_expected(CLOSE_BRACE);
        }
    }

    /// `parseExportAssignment` from its `=` or `default`.
    fn parse_export_assignment(&mut self) {
        let saved = self.in_context(AWAIT_CONTEXT);
        self.set_context(AWAIT_CONTEXT, true);
        if !self.parse_optional(EQUALS) {
            self.parse_expected(DEFAULT);
        }
        self.parse_assignment(true);
        self.parse_semicolon();
        self.set_context(AWAIT_CONTEXT, saved);
    }

    /// `parseExportDeclaration` after its `export`.
    fn parse_export_declaration(&mut self) {
        let saved = self.in_context(AWAIT_CONTEXT);
        self.set_context(AWAIT_CONTEXT, true);
        self.parse_optional(TYPE);
        let mut specifier = false;
        if self.parse_optional(ASTERISK) {
            if self.parse_optional(AS) {
                self.parse_module_export_name();
            }
            self.parse_expected(FROM);
            self.parse_module_specifier();
            specifier = true;
        } else {
            self.parse_bracketed_list(
                Context::ImportOrExportSpecifiers,
                Parser::parse_import_or_export_specifier,
                OPEN_BRACE,
                CLOSE_BRACE,
            );
            if self.at(FROM) || (self.at(STRING) && !self.scanner.preceding_line_break()) {
                self.parse_expected(FROM);
                self.parse_module_specifier();
                specifier = true;
            }
        }
        if specifier && (self.at(WITH) || self.at(ASSERT)) && !self.scanner.preceding_line_break() {
            self.parse_import_attributes(false);
        }
        self.parse_semicolon();
        self.set_context(AWAIT_CONTEXT, saved);
    }

    /// `parseModuleExportName(parseIdentifierName)`.
    fn parse_module_export_name(&mut self) {
        if self.at(STRING) {
            self.parse_literal();
        } else {
            self.parse_identifier_name();
        }
    }

    fn can_parse_module_export_name(&self) -> bool {
        identifier_or_keyword(self.token) || self.at(STRING)
    }

    /// `parseImportOrExportSpecifier`.
    fn parse_import_or_export_specifier(&mut self) -> bool {
        let type_name = self.at(TYPE);
        self.parse_module_export_name();
        let mut can_parse_as = true;
        if type_name {
            if self.at(AS) {
                self.parse_identifier_name();
                if self.at(AS) {
                    self.parse_identifier_name();
                    if self.can_parse_module_export_name() {
                        self.parse_module_export_name();
                    }
                    can_parse_as = false;
                } else if self.can_parse_module_export_name() {
                    can_parse_as = false;
                    self.parse_module_export_name();
                }
            } else if self.can_parse_module_export_name() {
                self.parse_module_export_name();
            }
        }
        if can_parse_as && self.at(AS) {
            self.next_token();
            self.parse_module_export_name();
        }
        true
    }

    /// `parseModuleSpecifier`.
    fn parse_module_specifier(&mut self) {
        if self.at(STRING) {
            self.parse_literal();
        } else {
            self.parse_expression();
        }
    }

    /// `parseImportAttributes`: `with`/`assert` (unless `skip_keyword`), then `{` attributes `}`.
    pub(super) fn parse_import_attributes(&mut self, skip_keyword: bool) {
        let mark = self.mark();
        if !skip_keyword {
            self.next_token();
        }
        if self.parse_expected(OPEN_BRACE) {
            self.parse_delimited_list(Context::ImportAttributes, |p| {
                let attribute = p.mark();
                if identifier_or_keyword(p.token) {
                    p.parse_identifier_name();
                } else {
                    p.parse_literal();
                }
                p.parse_expected(COLON);
                // A string alone is the literal it is, written down where a type's nodes are.
                if p.at(STRING) && p.look_ahead(|p| matches!(p.next_token(), COMMA | CLOSE_BRACE)) {
                    p.parse_literal();
                } else {
                    p.parse_assignment(true);
                }
                p.node("ImportAttribute", attribute);
                true
            });
            self.parse_expected(CLOSE_BRACE);
        } else {
            self.node_list(self.mark(), self.scanner.full_start());
        }
        self.node("ImportAttributes", mark);
    }

    /// `parseImportDeclarationOrImportEqualsDeclaration` from its `import`.
    fn parse_import_declaration(&mut self) {
        self.parse_expected(IMPORT);
        let mut identifier = None;
        if self.is_identifier() {
            identifier = Some(self.scanner.token_text());
            self.parse_identifier();
        }
        let mut deferred = false;
        if identifier == Some("type")
            && (!self.at(FROM)
                || (self.is_identifier()
                    && self.look_ahead(|p| matches!(p.next_token(), FROM | EQUALS))))
            && (self.is_identifier() || self.at(ASTERISK) || self.at(OPEN_BRACE))
        {
            identifier = self.is_identifier().then_some("");
            if identifier.is_some() {
                self.parse_identifier();
            }
        } else if identifier == Some("defer")
            && (if self.at(FROM) {
                !self.look_ahead(|p| p.next_token() == STRING)
            } else {
                !self.at(COMMA) && !self.at(EQUALS)
            })
        {
            deferred = true;
            identifier = self.is_identifier().then_some("");
            if identifier.is_some() {
                self.parse_identifier();
            }
        }
        if identifier.is_some() && !matches!(self.token, COMMA | FROM) && !deferred {
            self.parse_expected(EQUALS);
            if self.at(REQUIRE) && self.look_ahead(|p| p.next_token() == OPEN_PAREN) {
                self.next_token();
                self.parse_expected(OPEN_PAREN);
                self.parse_module_specifier();
                self.parse_expected(CLOSE_PAREN);
            } else {
                self.parse_entity_name(false);
            }
            self.parse_semicolon();
            return;
        }
        if identifier.is_some() || self.at(ASTERISK) || self.at(OPEN_BRACE) {
            if identifier.is_none() || self.parse_optional(COMMA) {
                if self.parse_optional(ASTERISK) {
                    self.parse_expected(AS);
                    self.parse_identifier();
                } else {
                    self.parse_bracketed_list(
                        Context::ImportOrExportSpecifiers,
                        Parser::parse_import_or_export_specifier,
                        OPEN_BRACE,
                        CLOSE_BRACE,
                    );
                }
            }
            self.parse_expected(FROM);
        }
        self.parse_module_specifier();
        if (self.at(WITH) || self.at(ASSERT)) && !self.scanner.preceding_line_break() {
            self.parse_import_attributes(false);
        }
        self.parse_semicolon();
    }
}

impl Modifiers {
    fn note(&mut self, kind: Kind) {
        self.any = true;
        match kind {
            ASYNC => self.is_async = true,
            DECLARE => self.declare = true,
            EXPORT => self.export = true,
            DEFAULT => self.default = true,
            _ => {}
        }
    }
}
