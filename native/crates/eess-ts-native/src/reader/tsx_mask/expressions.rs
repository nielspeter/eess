//! TypeScript's expression parse (`parseExpression` to `parsePrimaryExpression`, arrow functions,
//! templates, object and array literals).
use super::scanner::{self, *};
use super::{
    AWAIT_CONTEXT, DECORATOR_CONTEXT, DISALLOW_IN, Expr, Parser, YIELD_CONTEXT, binary_precedence,
};

/// `Tristate`.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tristate {
    False,
    True,
    Unknown,
}

impl Parser<'_> {
    /// `parseExpression`.
    pub(super) fn parse_expression(&mut self) {
        self.parse_expression_kind();
    }

    pub(super) fn parse_expression_kind(&mut self) -> Expr {
        let decorator = self.in_context(DECORATOR_CONTEXT);
        self.set_context(DECORATOR_CONTEXT, false);
        let mut expr = self.parse_assignment(true);
        while self.parse_optional(COMMA) {
            self.parse_assignment(true);
            expr = Expr::Other;
        }
        if decorator {
            self.set_context(DECORATOR_CONTEXT, true);
        }
        expr
    }

    /// `parseInitializer`.
    pub(super) fn parse_initializer(&mut self) {
        if self.parse_optional(EQUALS) {
            self.parse_assignment(true);
        }
    }

    /// `parseAssignmentExpressionOrHigher`.
    pub(super) fn parse_assignment(&mut self, allow_return_type: bool) -> Expr {
        self.unread("an expression");
        if !self.enter() {
            return Expr::Other;
        }
        let expr = self.assignment(allow_return_type);
        self.leave();
        expr
    }

    fn assignment(&mut self, allow_return_type: bool) -> Expr {
        if self.is_yield_expression() {
            self.next_token();
            if !self.scanner.preceding_line_break()
                && (self.at(ASTERISK) || self.is_start_of_expression())
            {
                self.parse_optional(ASTERISK);
                self.parse_assignment(true);
            }
            return Expr::Other;
        }
        if self.try_parenthesized_arrow(allow_return_type)
            || self.try_async_simple_arrow(allow_return_type)
        {
            return Expr::Other;
        }
        let expr = self.parse_binary(0);
        if expr == Expr::Identifier && self.at(ARROW) {
            self.parse_simple_arrow_rest(false, allow_return_type);
            return Expr::Other;
        }
        if expr.left_hand_side() && is_assignment_operator(self.scanner_rescan_greater()) {
            self.next_token();
            self.parse_assignment(allow_return_type);
            return Expr::Other;
        }
        self.parse_conditional_rest(expr, allow_return_type)
    }

    pub(super) fn scanner_rescan_greater(&mut self) -> Kind {
        self.token = self.scanner.rescan_greater();
        self.token
    }

    /// `isYieldExpression`.
    fn is_yield_expression(&mut self) -> bool {
        if !self.at(YIELD) {
            return false;
        }
        self.in_context(YIELD_CONTEXT)
            || self.look_ahead(Parser::next_is_identifier_keyword_or_literal)
    }

    /// `nextTokenIsIdentifierOrKeywordOrLiteralOnSameLine`.
    fn next_is_identifier_keyword_or_literal(&mut self) -> bool {
        self.next_token();
        (identifier_or_keyword(self.token) || matches!(self.token, NUMERIC | BIGINT | STRING))
            && !self.scanner.preceding_line_break()
    }

    /// `parseSimpleArrowFunctionExpression` after its parameter: `=>` and the body.
    fn parse_simple_arrow_rest(&mut self, is_async: bool, allow_return_type: bool) {
        self.parse_expected(ARROW);
        self.parse_arrow_body(is_async, allow_return_type);
    }

    /// `tryParseParenthesizedArrowFunctionExpression`: whether an arrow was read.
    fn try_parenthesized_arrow(&mut self, allow_return_type: bool) -> bool {
        match self.is_parenthesized_arrow() {
            Tristate::False => false,
            Tristate::True => self.parse_parenthesized_arrow(true, true).is_some(),
            Tristate::Unknown => self
                .try_parse(|p| {
                    let at = p.scanner.start();
                    if p.not_parenthesized_arrow.contains(&at) {
                        return None;
                    }
                    let result = p.parse_parenthesized_arrow(false, allow_return_type);
                    if result.is_none() {
                        p.not_parenthesized_arrow.insert(at);
                    }
                    result
                })
                .is_some(),
        }
    }

    /// `isParenthesizedArrowFunctionExpression`.
    fn is_parenthesized_arrow(&mut self) -> Tristate {
        if matches!(self.token, OPEN_PAREN | LESS_THAN | ASYNC) {
            return self.look_ahead(Parser::is_parenthesized_arrow_worker);
        }
        if self.at(ARROW) {
            return Tristate::True;
        }
        Tristate::False
    }

    fn is_parenthesized_arrow_worker(&mut self) -> Tristate {
        if self.at(ASYNC) {
            self.next_token();
            if self.scanner.preceding_line_break() || !matches!(self.token, OPEN_PAREN | LESS_THAN)
            {
                return Tristate::False;
            }
        }
        let first = self.token;
        let second = self.next_token();
        if first == OPEN_PAREN {
            return self.is_parenthesized_arrow_paren(second);
        }
        if !self.is_identifier() && !self.at(CONST) {
            return Tristate::False;
        }
        if !self.scanner.jsx {
            return Tristate::Unknown;
        }
        // In JSX `<T` opens an element, unless `,`, `=` or `extends` (and no `=`, `>` or `/`) follows.
        let arrow = self.look_ahead(|p| {
            p.parse_optional(CONST);
            let third = p.next_token();
            if third == EXTENDS {
                return !matches!(p.next_token(), EQUALS | GREATER_THAN | SLASH);
            }
            matches!(third, COMMA | EQUALS)
        });
        if arrow {
            Tristate::True
        } else {
            Tristate::False
        }
    }

    fn is_parenthesized_arrow_paren(&mut self, second: Kind) -> Tristate {
        if second == CLOSE_PAREN {
            return match self.next_token() {
                ARROW | COLON | OPEN_BRACE => Tristate::True,
                _ => Tristate::False,
            };
        }
        if matches!(second, OPEN_BRACKET | OPEN_BRACE) {
            return Tristate::Unknown;
        }
        if second == DOT_DOT_DOT {
            return Tristate::True;
        }
        if super::modifier_kind(second)
            && second != ASYNC
            && self.look_ahead(Parser::next_is_identifier)
        {
            if self.next_token() == AS {
                return Tristate::False;
            }
            return Tristate::True;
        }
        if !self.is_identifier() && second != THIS {
            return Tristate::False;
        }
        match self.next_token() {
            COLON => Tristate::True,
            QUESTION => {
                self.next_token();
                if matches!(self.token, COLON | COMMA | EQUALS | CLOSE_PAREN) {
                    Tristate::True
                } else {
                    Tristate::False
                }
            }
            COMMA | EQUALS | CLOSE_PAREN => Tristate::Unknown,
            _ => Tristate::False,
        }
    }

    /// `tryParseAsyncSimpleArrowFunctionExpression`.
    fn try_async_simple_arrow(&mut self, allow_return_type: bool) -> bool {
        if !self.at(ASYNC) {
            return false;
        }
        let arrow = self.look_ahead(|p| {
            p.next_token();
            if p.scanner.preceding_line_break() || p.at(ARROW) {
                return false;
            }
            let expr = p.parse_binary(0);
            !p.scanner.preceding_line_break() && expr == Expr::Identifier && p.at(ARROW)
        });
        if !arrow {
            return false;
        }
        self.next_token();
        self.parse_binary(0);
        self.parse_simple_arrow_rest(true, allow_return_type);
        true
    }

    /// `parseParenthesizedArrowFunctionExpression`: `None` where, unambiguous only, it is none.
    fn parse_parenthesized_arrow(
        &mut self,
        allow_ambiguity: bool,
        allow_return_type: bool,
    ) -> Option<()> {
        let is_async = self.parse_optional(ASYNC);
        self.parse_type_parameters();
        if !self.parse_expected(OPEN_PAREN) {
            if !allow_ambiguity {
                return None;
            }
        } else {
            let flags = if is_async {
                super::statements::AWAIT_FLAG
            } else {
                0
            };
            if !self.parse_parameters_worker(flags, allow_ambiguity) {
                return None;
            }
            if !self.parse_expected(CLOSE_PAREN) && !allow_ambiguity {
                return None;
            }
        }
        let has_return_colon = self.at(COLON);
        let return_type = self.parse_return_type(COLON, false);
        if let Some(found) = return_type
            && !allow_ambiguity
            && found.blocking
        {
            return None;
        }
        let jsdoc_function = return_type.is_some_and(|found| found.jsdoc_function);
        if !allow_ambiguity && !self.at(ARROW) && (jsdoc_function || !self.at(OPEN_BRACE)) {
            return None;
        }
        let last = self.token;
        self.parse_expected(ARROW);
        if matches!(last, ARROW | OPEN_BRACE) {
            self.parse_arrow_body(is_async, allow_return_type);
        } else {
            self.parse_identifier();
        }
        if !allow_return_type && has_return_colon && !self.at(COLON) {
            return None;
        }
        Some(())
    }

    /// `parseArrowFunctionExpressionBody`.
    fn parse_arrow_body(&mut self, is_async: bool, allow_return_type: bool) {
        let flags = if is_async {
            super::statements::AWAIT_FLAG
        } else {
            0
        };
        if self.at(OPEN_BRACE) {
            self.parse_function_block(flags, false);
            return;
        }
        if !matches!(self.token, SEMICOLON | FUNCTION | CLASS)
            && self.is_start_of_statement()
            && !self.is_start_of_expression_statement()
        {
            self.parse_function_block(flags, true);
            return;
        }
        let saved = self.in_context(YIELD_CONTEXT);
        self.set_context(YIELD_CONTEXT, false);
        self.with_context(AWAIT_CONTEXT, is_async, |p| {
            p.parse_assignment(allow_return_type)
        });
        self.set_context(YIELD_CONTEXT, saved);
    }

    /// `parseConditionalExpressionRest`.
    fn parse_conditional_rest(&mut self, expr: Expr, allow_return_type: bool) -> Expr {
        if !self.parse_optional(QUESTION) {
            return expr;
        }
        self.with_context(DISALLOW_IN | DECORATOR_CONTEXT, false, |p| {
            p.parse_assignment(false)
        });
        if self.parse_expected(COLON) {
            self.parse_assignment(allow_return_type);
        } else {
            self.error();
            self.missing_name();
        }
        Expr::Other
    }

    /// `parseBinaryExpressionOrHigher`.
    pub(super) fn parse_binary(&mut self, precedence: i8) -> Expr {
        let left = self.parse_unary();
        self.parse_binary_rest(precedence, left)
    }

    /// `parseBinaryExpressionRest`.
    fn parse_binary_rest(&mut self, precedence: i8, mut left: Expr) -> Expr {
        loop {
            self.scanner_rescan_greater();
            let next = binary_precedence(self.token);
            let consume = if self.at(ASTERISK_ASTERISK) {
                next >= precedence
            } else {
                next > precedence
            };
            if !consume || (self.at(IN) && self.in_context(DISALLOW_IN)) {
                return left;
            }
            if self.at(AS) || self.at(SATISFIES) {
                if self.scanner.preceding_line_break() {
                    return left;
                }
                self.next_token();
                self.parse_type();
            } else {
                self.next_token();
                self.parse_binary(next);
            }
            left = Expr::Other;
        }
    }

    /// `isBinaryOperator`.
    fn is_binary_operator(&self) -> bool {
        if self.in_context(DISALLOW_IN) && self.at(IN) {
            return false;
        }
        binary_precedence(self.token) > 0
    }

    /// `parseUnaryExpressionOrHigher`.
    pub(super) fn parse_unary(&mut self) -> Expr {
        self.unread("an expression");
        if !self.enter() {
            return Expr::Other;
        }
        let expr = if matches!(
            self.token,
            PLUS | MINUS | TILDE | EXCLAMATION | DELETE | TYPE_OF | VOID | AWAIT
        ) || (self.at(LESS_THAN) && !self.scanner.jsx)
        {
            self.parse_simple_unary()
        } else {
            let update = self.parse_update();
            if self.at(ASTERISK_ASTERISK) {
                self.parse_binary_rest(binary_precedence(ASTERISK_ASTERISK), update)
            } else {
                update
            }
        };
        self.leave();
        expr
    }

    /// `parseSimpleUnaryExpression`.
    fn parse_simple_unary(&mut self) -> Expr {
        let await_expression = self.is_await_expression();
        match self.token {
            PLUS | MINUS | TILDE | EXCLAMATION | DELETE | TYPE_OF | VOID => {
                self.next_token();
                self.parse_simple_unary_nested();
                Expr::Other
            }
            LESS_THAN if self.scanner.jsx => self.parse_jsx_element(true, true).expr(),
            LESS_THAN => {
                // `parseTypeAssertion`, outside JSX.
                self.next_token();
                self.parse_type();
                self.parse_expected(GREATER_THAN);
                self.parse_simple_unary_nested();
                Expr::Other
            }
            AWAIT if await_expression => {
                self.next_token();
                self.parse_simple_unary_nested();
                Expr::Other
            }
            _ => self.parse_update(),
        }
    }

    fn parse_simple_unary_nested(&mut self) {
        if self.enter() {
            self.parse_simple_unary();
        }
        self.leave();
    }

    /// `isAwaitExpression`.
    fn is_await_expression(&mut self) -> bool {
        if !self.at(AWAIT) {
            return false;
        }
        self.in_context(AWAIT_CONTEXT)
            || self.look_ahead(Parser::next_is_identifier_keyword_or_literal)
    }

    /// `parseUpdateExpression`.
    fn parse_update(&mut self) -> Expr {
        if self.at(PLUS_PLUS) || self.at(MINUS_MINUS) {
            self.next_token();
            self.parse_left_hand_side();
            return Expr::Other;
        }
        if self.at(LESS_THAN)
            && self.scanner.jsx
            && self.look_ahead(|p| {
                p.next_token();
                p.at(GREATER_THAN) || identifier_or_keyword(p.token)
            })
        {
            return self.parse_jsx_element(true, false).expr();
        }
        let expr = self.parse_left_hand_side();
        if (self.at(PLUS_PLUS) || self.at(MINUS_MINUS)) && !self.scanner.preceding_line_break() {
            self.next_token();
            return Expr::Other;
        }
        expr
    }

    /// `parseLeftHandSideExpressionOrHigher`.
    pub(super) fn parse_left_hand_side(&mut self) -> Expr {
        let expr = if self.at(IMPORT) {
            if self.look_ahead(|p| matches!(p.next_token(), OPEN_PAREN | LESS_THAN)) {
                self.next_token();
                Expr::LeftHandSide
            } else if self.look_ahead(|p| p.next_token() == DOT) {
                self.next_token();
                self.next_token();
                self.parse_identifier_name();
                Expr::LeftHandSide
            } else {
                self.parse_member_or_higher()
            }
        } else if self.at(SUPER) {
            self.parse_super()
        } else {
            self.parse_member_or_higher()
        };
        self.parse_call_rest(expr)
    }

    fn parse_member_or_higher(&mut self) -> Expr {
        let primary = self.parse_primary();
        self.parse_member_rest(primary, true)
    }

    /// `parseSuperExpression`.
    fn parse_super(&mut self) -> Expr {
        self.next_token();
        let mut expr = Expr::LeftHandSide;
        if self.at(LESS_THAN)
            && self
                .try_parse(Parser::parse_type_arguments_in_expression)
                .is_some()
            && !self.is_template_start()
        {
            expr = Expr::WithTypeArguments;
        }
        if matches!(self.token, OPEN_PAREN | DOT | OPEN_BRACKET) {
            return expr;
        }
        self.parse_expected(DOT);
        self.parse_right_side_of_dot(true);
        Expr::LeftHandSide
    }

    /// `parseRightSideOfDot`: a name, or a missing one where a line break precedes a name another
    /// name follows on its line.
    pub(super) fn parse_right_side_of_dot(&mut self, allow_identifier_names: bool) {
        if self.scanner.preceding_line_break()
            && identifier_or_keyword(self.token)
            && self.look_ahead(Parser::next_is_identifier_or_keyword_on_same_line)
        {
            self.error();
            self.missing_name();
            self.missing_node();
            return;
        }
        if self.at(PRIVATE_IDENTIFIER) {
            // `createMissingNode`: the name read is no node.
            self.next_token();
            self.missing_node();
            return;
        }
        if allow_identifier_names {
            self.parse_identifier_name();
        } else {
            self.parse_identifier();
        }
    }

    fn is_template_start(&self) -> bool {
        matches!(self.token, NO_SUBSTITUTION_TEMPLATE | TEMPLATE_HEAD)
    }

    /// `isStartOfOptionalPropertyOrElementAccessChain`.
    fn is_optional_chain_start(&mut self) -> bool {
        self.at(QUESTION_DOT)
            && self.look_ahead(|p| {
                p.next_token();
                identifier_or_keyword(p.token) || p.at(OPEN_BRACKET) || p.is_template_start()
            })
    }

    /// `parseMemberExpressionRest`.
    pub(super) fn parse_member_rest(&mut self, mut expr: Expr, allow_optional_chain: bool) -> Expr {
        loop {
            let mut question_dot = false;
            let is_property = if allow_optional_chain && self.is_optional_chain_start() {
                self.next_token();
                question_dot = true;
                identifier_or_keyword(self.token)
            } else {
                self.parse_optional(DOT)
            };
            if is_property {
                self.parse_right_side_of_dot(true);
                expr = Expr::LeftHandSide;
                continue;
            }
            if (question_dot || !self.in_context(DECORATOR_CONTEXT))
                && self.parse_optional(OPEN_BRACKET)
            {
                if self.at(CLOSE_BRACKET) {
                    self.error();
                    self.missing_name();
                } else {
                    self.with_context(DISALLOW_IN, false, Parser::parse_expression);
                }
                self.parse_expected(CLOSE_BRACKET);
                expr = Expr::LeftHandSide;
                continue;
            }
            if self.is_template_start() {
                self.parse_tagged_template();
                expr = Expr::LeftHandSide;
                continue;
            }
            if !question_dot {
                if self.at(EXCLAMATION) && !self.scanner.preceding_line_break() {
                    self.next_token();
                    expr = Expr::LeftHandSide;
                    continue;
                }
                if self
                    .try_parse(Parser::parse_type_arguments_in_expression)
                    .is_some()
                {
                    expr = Expr::WithTypeArguments;
                    continue;
                }
            }
            return expr;
        }
    }

    /// `parseTaggedTemplateRest`'s template.
    fn parse_tagged_template(&mut self) {
        if self.at(NO_SUBSTITUTION_TEMPLATE) {
            self.token = self.scanner.rescan_template();
            self.parse_literal();
        } else {
            self.parse_template_expression();
        }
    }

    /// `parseCallExpressionRest`.
    pub(super) fn parse_call_rest(&mut self, mut expr: Expr) -> Expr {
        loop {
            expr = self.parse_member_rest(expr, true);
            let question_dot = self.parse_optional(QUESTION_DOT);
            let mut type_arguments = false;
            if question_dot {
                type_arguments = self
                    .try_parse(Parser::parse_type_arguments_in_expression)
                    .is_some();
                if self.is_template_start() {
                    self.parse_tagged_template();
                    expr = Expr::LeftHandSide;
                    continue;
                }
            }
            if type_arguments || self.at(OPEN_PAREN) {
                self.parse_argument_list();
                expr = Expr::LeftHandSide;
                continue;
            }
            if question_dot {
                self.error();
                self.missing_name();
                expr = Expr::LeftHandSide;
            }
            return expr;
        }
    }

    /// `parseArgumentList`.
    pub(super) fn parse_argument_list(&mut self) {
        self.parse_expected(OPEN_PAREN);
        self.parse_delimited_list(super::Context::ArgumentExpressions, |p| {
            p.with_context(
                DISALLOW_IN | DECORATOR_CONTEXT,
                false,
                Parser::parse_element,
            );
            true
        });
        self.parse_expected(CLOSE_PAREN);
    }

    /// `parseArgumentOrArrayLiteralElement`.
    fn parse_element(&mut self) {
        // A spread's operand, or an element unless a hole (`,`) is there.
        if self.parse_optional(DOT_DOT_DOT) || !self.at(COMMA) {
            self.parse_assignment(true);
        }
    }

    /// `parseTypeArgumentsInExpression`.
    fn parse_type_arguments_in_expression(&mut self) -> Option<()> {
        // A `.json` file is a JavaScript file's context: no type arguments in an expression.
        if self.json.is_some() {
            return None;
        }
        self.token = self.scanner.rescan_less_than();
        if !self.at(LESS_THAN) {
            return None;
        }
        self.next_token();
        self.parse_delimited_list(super::Context::TypeArguments, |p| {
            p.parse_type();
            true
        });
        if self.scanner_rescan_greater() != GREATER_THAN {
            return None;
        }
        self.next_token();
        self.can_follow_type_arguments().then_some(())
    }

    /// `canFollowTypeArgumentsInExpression`.
    fn can_follow_type_arguments(&mut self) -> bool {
        match self.token {
            OPEN_PAREN | NO_SUBSTITUTION_TEMPLATE | TEMPLATE_HEAD => true,
            LESS_THAN | GREATER_THAN | PLUS | MINUS => false,
            _ => {
                self.scanner.preceding_line_break()
                    || self.is_binary_operator()
                    || !self.is_start_of_expression()
            }
        }
    }

    /// `parsePrimaryExpression`.
    fn parse_primary(&mut self) -> Expr {
        let async_function = self.at(ASYNC)
            && self.look_ahead(|p| p.next_token() == FUNCTION && !p.scanner.preceding_line_break());
        match self.token {
            NO_SUBSTITUTION_TEMPLATE
            | NUMERIC
            | BIGINT
            | STRING
            | THIS
            | SUPER
            | NULL
            | TRUE
            | FALSE => {
                self.parse_literal();
                Expr::LeftHandSide
            }
            OPEN_PAREN => {
                self.next_token();
                self.with_context(DISALLOW_IN, false, Parser::parse_expression);
                self.parse_expected(CLOSE_PAREN);
                Expr::LeftHandSide
            }
            OPEN_BRACKET => {
                self.parse_array_literal();
                Expr::LeftHandSide
            }
            OPEN_BRACE => {
                self.parse_object_literal();
                Expr::LeftHandSide
            }
            ASYNC if async_function => {
                self.parse_function_expression();
                Expr::LeftHandSide
            }
            FUNCTION => {
                self.parse_function_expression();
                Expr::LeftHandSide
            }
            _ => self.parse_primary_rest(),
        }
    }

    fn parse_primary_rest(&mut self) -> Expr {
        match self.token {
            AT => {
                let modifiers = self.parse_modifiers(true, false, false);
                if self.at(CLASS) {
                    self.parse_class(modifiers);
                } else {
                    self.error();
                    self.unfollowed();
                }
                Expr::LeftHandSide
            }
            CLASS => {
                self.parse_class(super::Modifiers::default());
                Expr::LeftHandSide
            }
            NEW => {
                self.parse_new();
                Expr::LeftHandSide
            }
            SLASH | SLASH_EQUALS => {
                self.token = self.scanner.rescan_slash();
                self.parse_literal();
                Expr::LeftHandSide
            }
            TEMPLATE_HEAD => {
                self.parse_template_expression();
                Expr::LeftHandSide
            }
            PRIVATE_IDENTIFIER => {
                self.next_token();
                Expr::LeftHandSide
            }
            _ => {
                self.parse_identifier();
                Expr::Identifier
            }
        }
    }

    /// `parseTemplateExpression`: masked whole, from its head to where it ends.
    fn parse_template_expression(&mut self) {
        let start = self.scanner.start();
        self.next_token();
        loop {
            self.with_context(DISALLOW_IN, false, Parser::parse_expression);
            if !self.at(CLOSE_BRACE) {
                // A missing tail: the template ends here.
                self.error();
                self.write("}`");
                break;
            }
            self.token = self.scanner.rescan_template();
            let middle = self.at(TEMPLATE_MIDDLE);
            self.close_unterminated();
            self.next_token();
            if !middle {
                break;
            }
        }
        self.spans
            .push(super::span(start, self.scanner.full_start()));
    }

    /// `parseArrayLiteralExpression`.
    fn parse_array_literal(&mut self) {
        self.parse_expected(OPEN_BRACKET);
        self.parse_delimited_list(super::Context::ArrayLiteralMembers, |p| {
            p.parse_element();
            true
        });
        self.parse_expected(CLOSE_BRACKET);
    }

    /// `parseObjectLiteralExpression`.
    fn parse_object_literal(&mut self) {
        self.parse_expected(OPEN_BRACE);
        self.parse_delimited(
            super::Context::ObjectLiteralMembers,
            |p| {
                p.parse_object_literal_element();
                true
            },
            true,
        );
        self.parse_expected(CLOSE_BRACE);
    }

    /// `parseObjectLiteralElement`.
    pub(super) fn parse_object_literal_element(&mut self) {
        if self.parse_optional(DOT_DOT_DOT) {
            self.parse_assignment(true);
            return;
        }
        let modifiers = self.parse_modifiers(true, false, false);
        if self.parse_contextual_modifier(GET) || self.parse_contextual_modifier(SET) {
            self.parse_accessor(0);
            return;
        }
        let asterisk = self.parse_optional(ASTERISK);
        let identifier = self.is_identifier();
        self.parse_property_name();
        self.parse_optional(QUESTION);
        self.parse_optional(EXCLAMATION);
        if asterisk || self.at(OPEN_PAREN) || self.at(LESS_THAN) {
            self.parse_method(asterisk, modifiers.is_async, 0);
            return;
        }
        if identifier && !self.at(COLON) {
            if self.parse_optional(EQUALS) {
                self.with_context(DISALLOW_IN, false, |p| p.parse_assignment(true));
            }
        } else {
            self.parse_expected(COLON);
            self.with_context(DISALLOW_IN, false, |p| p.parse_assignment(true));
        }
    }

    /// `parseFunctionExpression`.
    fn parse_function_expression(&mut self) {
        let decorator = self.in_context(DECORATOR_CONTEXT);
        self.set_context(DECORATOR_CONTEXT, false);
        let modifiers = self.parse_modifiers(false, false, false);
        self.parse_expected(FUNCTION);
        let generator = self.parse_optional(ASTERISK);
        let flags = super::statements::function_flags(generator, modifiers.is_async);
        if self.is_binding_identifier() {
            self.parse_binding_identifier();
        }
        self.parse_type_parameters();
        self.parse_parameters(flags);
        self.parse_return_type(COLON, false);
        self.parse_function_block(flags, false);
        self.set_context(DECORATOR_CONTEXT, decorator);
    }

    /// `parseNewExpressionOrNewDotTarget`.
    fn parse_new(&mut self) {
        self.parse_expected(NEW);
        if self.parse_optional(DOT) {
            self.parse_identifier_name();
            return;
        }
        let primary = self.parse_primary();
        self.parse_member_rest(primary, false);
        if self.at(QUESTION_DOT) {
            self.error();
        }
        if self.at(OPEN_PAREN) {
            self.parse_argument_list();
        }
    }

    /// `isStartOfLeftHandSideExpression`.
    pub(super) fn is_start_of_left_hand_side_expression(&mut self) -> bool {
        match self.token {
            THIS
            | SUPER
            | NULL
            | TRUE
            | FALSE
            | NUMERIC
            | BIGINT
            | STRING
            | NO_SUBSTITUTION_TEMPLATE
            | TEMPLATE_HEAD
            | OPEN_PAREN
            | OPEN_BRACKET
            | OPEN_BRACE
            | FUNCTION
            | CLASS
            | NEW
            | SLASH
            | SLASH_EQUALS
            | IDENTIFIER => true,
            IMPORT => self.look_ahead(|p| matches!(p.next_token(), OPEN_PAREN | LESS_THAN | DOT)),
            _ => self.is_identifier(),
        }
    }

    /// `isStartOfExpression`.
    pub(super) fn is_start_of_expression(&mut self) -> bool {
        if self.is_start_of_left_hand_side_expression() {
            return true;
        }
        match self.token {
            PLUS | MINUS | TILDE | EXCLAMATION | DELETE | TYPE_OF | VOID | PLUS_PLUS
            | MINUS_MINUS | LESS_THAN | AWAIT | YIELD | PRIVATE_IDENTIFIER | AT => true,
            _ => self.is_binary_operator() || self.is_identifier(),
        }
    }

    /// `isStartOfExpressionStatement`.
    pub(super) fn is_start_of_expression_statement(&mut self) -> bool {
        !matches!(self.token, OPEN_BRACE | FUNCTION | CLASS | AT) && self.is_start_of_expression()
    }
}

/// `isAssignmentOperator`.
fn is_assignment_operator(kind: Kind) -> bool {
    (EQUALS..=scanner::LAST_ASSIGNMENT).contains(&kind)
}
