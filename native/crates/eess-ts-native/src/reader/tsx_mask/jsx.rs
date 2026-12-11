//! TypeScript's JSX parse (`parseJsxElementOrSelfClosingElementOrFragment` and what it calls).
use super::scanner::*;
use super::{Context, Expr, Parser};

/// What the parser later asks of a JSX node: its kind, and the names of its tags
/// (`tagNamesAreEquivalent` compares them).
pub(super) struct Jsx {
    kind: JsxKind,
    opening: Option<String>,
    closing: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JsxKind {
    Element,
    SelfClosing,
    Fragment,
    /// An element followed by another in an expression: a binary expression of the two.
    Several,
}

impl Jsx {
    pub(super) fn expr(&self) -> Expr {
        if self.kind == JsxKind::Several {
            Expr::Other
        } else {
            Expr::LeftHandSide
        }
    }

    /// A `JsxElement` whose closing tag names another element than its opening tag.
    fn mismatched(&self) -> bool {
        self.kind == JsxKind::Element && self.opening != self.closing
    }
}

/// What `parseJsxOpeningOrSelfClosingElementOrOpeningFragment` read.
enum Opening {
    Element(String),
    SelfClosing(String),
    Fragment,
}

impl Parser<'_> {
    /// `parseJsxElementOrSelfClosingElementOrFragment`.
    pub(super) fn parse_jsx_element(&mut self, in_expression: bool, must_be_unary: bool) -> Jsx {
        if !self.enter() {
            return Jsx {
                kind: JsxKind::SelfClosing,
                opening: None,
                closing: None,
            };
        }
        let result = match self.parse_jsx_opening(in_expression) {
            Opening::Element(name) => self.parse_jsx_element_rest(name, in_expression),
            Opening::Fragment => {
                self.parse_jsx_children(None);
                self.parse_jsx_closing_fragment(in_expression);
                Jsx {
                    kind: JsxKind::Fragment,
                    opening: None,
                    closing: None,
                }
            }
            Opening::SelfClosing(name) => Jsx {
                kind: JsxKind::SelfClosing,
                opening: Some(name),
                closing: None,
            },
        };
        self.leave();
        if !must_be_unary && in_expression && self.at(LESS_THAN) {
            self.parse_jsx_element(true, false);
            return Jsx {
                kind: JsxKind::Several,
                opening: None,
                closing: None,
            };
        }
        result
    }

    /// An element's children and closing tag, after its opening tag `name`.
    fn parse_jsx_element_rest(&mut self, name: String, in_expression: bool) -> Jsx {
        let last = self.parse_jsx_children(Some(&name));
        let closing = match last {
            Some(last) if last.mismatched() && last.closing.as_deref() == Some(name.as_str()) => {
                last.closing
            }
            _ => Some(self.parse_jsx_closing_element(&name, in_expression)),
        };
        Jsx {
            kind: JsxKind::Element,
            opening: Some(name),
            closing,
        }
    }

    /// `parseJsxChildren`: the last child, where it is an element.
    fn parse_jsx_children(&mut self, opening: Option<&str>) -> Option<Jsx> {
        let saved = self.parsing_context;
        self.parsing_context |= Context::JsxChildren.bit();
        let mut last = None;
        loop {
            self.token = self.scanner.rescan_jsx_token();
            match self.token {
                EOF => {
                    self.error();
                    break;
                }
                LESS_THAN_SLASH | CONFLICT_MARKER => break,
                JSX_TEXT | JSX_TEXT_WHITE => {
                    self.parse_jsx_text();
                    last = None;
                }
                OPEN_BRACE => {
                    self.parse_jsx_expression(false);
                    last = None;
                }
                _ => {
                    let child = self.parse_jsx_element(false, false);
                    let ends = opening.is_some()
                        && child.mismatched()
                        && child.closing.as_deref() == opening;
                    last = Some(child);
                    if ends {
                        break;
                    }
                }
            }
        }
        self.parsing_context = saved;
        last
    }

    /// `parseJsxText`: masked from its first character that is no white space.
    fn parse_jsx_text(&mut self) {
        let (start, end) = (self.scanner.start(), self.scanner.end());
        let first = self.scanner.skip_trivia(start, true);
        if first < end {
            self.spans.push(super::span(first, end));
        }
        self.scan_jsx_text();
    }

    fn scan_jsx_text(&mut self) {
        self.token = self.scanner.scan_jsx_token();
    }

    /// `parseJsxOpeningOrSelfClosingElementOrOpeningFragment`.
    fn parse_jsx_opening(&mut self, in_expression: bool) -> Opening {
        self.parse_expected(LESS_THAN);
        if self.at(GREATER_THAN) {
            self.scan_jsx_text();
            return Opening::Fragment;
        }
        let name = self.parse_jsx_element_name();
        self.try_parse_type_arguments();
        self.parse_list(Context::JsxAttributes, Parser::parse_jsx_attribute);
        if self.at(GREATER_THAN) {
            self.scan_jsx_text();
            return Opening::Element(name);
        }
        self.parse_expected(SLASH);
        if self.expect_in_place(GREATER_THAN) {
            if in_expression {
                self.next_token();
            } else {
                self.scan_jsx_text();
            }
        }
        Opening::SelfClosing(name)
    }

    /// `parseJsxElementName`: the name as `tagNamesAreEquivalent` compares it.
    fn parse_jsx_element_name(&mut self) -> String {
        self.token = self.scanner.scan_jsx_identifier();
        let mut name = self.jsx_name_part();
        if self.parse_optional(COLON) {
            self.token = self.scanner.scan_jsx_identifier();
            let local = self.jsx_name_part();
            return format!("{name}:{local}");
        }
        while self.parse_optional(DOT) {
            name.push('.');
            if identifier_or_keyword(self.token) && !self.dot_name_is_missing() {
                name.push_str(self.scanner.token_text());
            }
            self.parse_right_side_of_dot(true);
        }
        name
    }

    /// Whether `parseRightSideOfDot` gives a missing name here: a line break before a name another
    /// name follows on its line.
    fn dot_name_is_missing(&mut self) -> bool {
        self.scanner.preceding_line_break()
            && self.look_ahead(Parser::next_is_identifier_or_keyword_on_same_line)
    }

    /// `parseIdentifierNameErrorOnUnicodeEscapeSequence` of a JSX name: its text, empty where
    /// missing.
    fn jsx_name_part(&mut self) -> String {
        let text = if identifier_or_keyword(self.token) {
            self.scanner.token_text().to_string()
        } else {
            String::new()
        };
        self.parse_identifier_name();
        text
    }

    /// `parseJsxAttribute`.
    fn parse_jsx_attribute(&mut self) {
        if self.at(OPEN_BRACE) {
            self.next_token();
            self.parse_expected(DOT_DOT_DOT);
            self.parse_expression();
            self.parse_expected(CLOSE_BRACE);
            return;
        }
        self.token = self.scanner.scan_jsx_identifier();
        self.parse_identifier_name();
        if self.parse_optional(COLON) {
            self.token = self.scanner.scan_jsx_identifier();
            self.parse_identifier_name();
        }
        if self.at(EQUALS) {
            self.token = self.scanner.scan_jsx_attribute_value();
            self.take_scan_errors();
            match self.token {
                STRING => self.parse_literal(),
                OPEN_BRACE => self.parse_jsx_expression(true),
                LESS_THAN => {
                    self.parse_jsx_element(true, false);
                }
                _ => {}
            }
        }
    }

    /// `parseJsxExpression`.
    fn parse_jsx_expression(&mut self, in_expression: bool) {
        if !self.parse_expected(OPEN_BRACE) {
            return;
        }
        if !self.at(CLOSE_BRACE) {
            if !in_expression {
                self.parse_optional(DOT_DOT_DOT);
            }
            self.parse_expression();
        }
        if in_expression {
            self.parse_expected(CLOSE_BRACE);
        } else if self.expect_in_place(CLOSE_BRACE) {
            self.scan_jsx_text();
        }
    }

    /// `parseJsxClosingElement`: the closing tag's name.
    fn parse_jsx_closing_element(&mut self, opening: &str, in_expression: bool) -> String {
        self.parse_expected(LESS_THAN_SLASH);
        let name = self.parse_jsx_element_name();
        if self.expect_in_place(GREATER_THAN) {
            if in_expression || opening != name {
                self.next_token();
            } else {
                self.scan_jsx_text();
            }
        }
        name
    }

    /// `parseExpected(kind, undefined, false)`: the token is there, not read past (what follows it
    /// is scanned as code or as JSX text by the caller).
    fn expect_in_place(&mut self, kind: Kind) -> bool {
        if self.at(kind) {
            return true;
        }
        self.error();
        false
    }

    /// `parseJsxClosingFragment`.
    fn parse_jsx_closing_fragment(&mut self, in_expression: bool) {
        self.parse_expected(LESS_THAN_SLASH);
        if self.expect_in_place(GREATER_THAN) {
            if in_expression {
                self.next_token();
            } else {
                self.scan_jsx_text();
            }
        }
    }
}
