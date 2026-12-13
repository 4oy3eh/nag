//! A cursor over the tokens of one entry, shared by the entry and expression parsers.

use super::error::ParseError;
use super::lexer::{Spanned, Token};

/// Walks the tokens of one entry and reports errors with line numbers.
pub struct Cursor {
    tokens: Vec<Spanned>,
    position: usize,
    last_line: usize,
}

impl Cursor {
    /// Creates a cursor; `last_line` is used for errors at the end of the input.
    pub fn new(tokens: Vec<Spanned>, last_line: usize) -> Self {
        Self {
            tokens,
            position: 0,
            last_line,
        }
    }

    /// The current token, if any.
    pub fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position).map(|spanned| &spanned.token)
    }

    /// The token after the current one, if any.
    pub fn peek_second(&self) -> Option<&Token> {
        self.tokens
            .get(self.position + 1)
            .map(|spanned| &spanned.token)
    }

    /// The line of the current token, or the last line at the end of the input.
    pub fn line(&self) -> usize {
        self.tokens
            .get(self.position)
            .map_or(self.last_line, |spanned| spanned.line)
    }

    /// Takes the current token.
    pub fn next(&mut self) -> Result<Token, ParseError> {
        let line = self.line();
        let spanned = self
            .tokens
            .get(self.position)
            .ok_or_else(|| ParseError::new(line, "unexpected end of the entry"))?;
        self.position += 1;
        Ok(spanned.token.clone())
    }

    /// Whether every token has been taken.
    pub fn at_end(&self) -> bool {
        self.position >= self.tokens.len()
    }

    /// Takes the current token if it equals `expected`.
    pub fn eat(&mut self, expected: &Token) -> bool {
        if self.peek() == Some(expected) {
            self.position += 1;
            return true;
        }
        false
    }

    /// Takes the current token if it is the keyword `word`.
    pub fn eat_keyword(&mut self, word: &str) -> bool {
        if self.peek_is_keyword(word) {
            self.position += 1;
            return true;
        }
        false
    }

    /// Whether the current token is the keyword `word`.
    pub fn peek_is_keyword(&self, word: &str) -> bool {
        matches!(self.peek(), Some(Token::Ident(name)) if name == word)
    }

    /// Takes the current token, which must equal `expected`; `what` names it in the error.
    pub fn expect(&mut self, expected: &Token, what: &str) -> Result<(), ParseError> {
        if self.eat(expected) {
            return Ok(());
        }
        Err(self.error(format!("expected {what}")))
    }

    /// Takes an identifier and returns its name.
    pub fn expect_ident(&mut self, what: &str) -> Result<String, ParseError> {
        match self.peek() {
            Some(Token::Ident(name)) => {
                let name = name.clone();
                self.position += 1;
                Ok(name)
            }
            _ => Err(self.error(format!("expected {what}"))),
        }
    }

    /// An error at the current token, naming what was found there.
    pub fn error(&self, message: impl Into<String>) -> ParseError {
        let found = match self.peek() {
            Some(token) => describe(token),
            None => "the end of the entry".to_string(),
        };
        ParseError::new(self.line(), format!("{}, found {found}", message.into()))
    }
}

/// Describes a token for error messages.
fn describe(token: &Token) -> String {
    match token {
        Token::Ident(name) => format!("'{name}'"),
        Token::Number(value) | Token::Seconds(value) => format!("number {value}"),
        Token::Variable(key) => format!("'${key}'"),
        Token::Text(text) => format!("\"{text}\""),
        Token::Raw(text) => format!("`{text}`"),
        Token::LeftParen => "'('".into(),
        Token::RightParen => "')'".into(),
        Token::Comma => "','".into(),
        Token::Dot => "'.'".into(),
        Token::Assign => "'='".into(),
        Token::Plus => "'+'".into(),
        Token::Compare(_) => "a comparison".into(),
    }
}
