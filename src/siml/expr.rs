//! Parses SIML expressions.
//!
//! Binding, from loosest to tightest: `or`, `and`, `not`, comparison, `+`.
//! So `not a < b` means `not (a < b)`, and `not a and b` means `(not a) and b`.

use super::ast::Expr;
use super::cursor::Cursor;
use super::error::ParseError;
use super::lexer::Token;
use super::query::parse_query;

/// Words that cannot start a game-state query.
const KEYWORDS: [&str; 6] = ["and", "or", "not", "if", "true", "false"];

/// Parses one expression from the cursor.
pub fn parse_expression(cursor: &mut Cursor) -> Result<Expr, ParseError> {
    parse_or(cursor)
}

fn parse_or(cursor: &mut Cursor) -> Result<Expr, ParseError> {
    let mut left = parse_and(cursor)?;
    while cursor.eat_keyword("or") {
        let right = parse_and(cursor)?;
        left = Expr::Or(Box::new(left), Box::new(right));
    }
    Ok(left)
}

fn parse_and(cursor: &mut Cursor) -> Result<Expr, ParseError> {
    let mut left = parse_not(cursor)?;
    while cursor.eat_keyword("and") {
        let right = parse_not(cursor)?;
        left = Expr::And(Box::new(left), Box::new(right));
    }
    Ok(left)
}

fn parse_not(cursor: &mut Cursor) -> Result<Expr, ParseError> {
    if cursor.eat_keyword("not") {
        let inner = parse_not(cursor)?;
        return Ok(Expr::Not(Box::new(inner)));
    }
    parse_comparison(cursor)
}

fn parse_comparison(cursor: &mut Cursor) -> Result<Expr, ParseError> {
    let left = parse_sum(cursor)?;
    if let Some(Token::Compare(operator)) = cursor.peek() {
        let operator = *operator;
        cursor.next()?;
        let right = parse_sum(cursor)?;
        return Ok(Expr::Compare(Box::new(left), operator, Box::new(right)));
    }
    Ok(left)
}

fn parse_sum(cursor: &mut Cursor) -> Result<Expr, ParseError> {
    let mut left = parse_primary(cursor)?;
    while cursor.eat(&Token::Plus) {
        let right = parse_primary(cursor)?;
        left = Expr::Add(Box::new(left), Box::new(right));
    }
    Ok(left)
}

fn parse_primary(cursor: &mut Cursor) -> Result<Expr, ParseError> {
    match cursor.peek() {
        Some(Token::Number(value)) => {
            let value = *value;
            cursor.next()?;
            Ok(Expr::Number(value))
        }
        Some(Token::Seconds(value)) => {
            let value = *value;
            cursor.next()?;
            Ok(Expr::Seconds(value))
        }
        Some(Token::Variable(key)) => {
            let key = key.clone();
            cursor.next()?;
            Ok(Expr::Variable(key))
        }
        Some(Token::LeftParen) => {
            cursor.next()?;
            let inner = parse_expression(cursor)?;
            cursor.expect(&Token::RightParen, "')'")?;
            Ok(inner)
        }
        Some(Token::Ident(word)) => parse_word(cursor, &word.clone()),
        _ => Err(cursor.error("expected a value")),
    }
}

/// Parses a primary that starts with a word: a literal, `and(...)`/`or(...)`, or a query.
fn parse_word(cursor: &mut Cursor, word: &str) -> Result<Expr, ParseError> {
    match word {
        "true" | "false" => {
            cursor.next()?;
            Ok(Expr::Bool(word == "true"))
        }
        "and" | "or" if cursor.peek_second() == Some(&Token::LeftParen) => {
            parse_logic_call(cursor, word == "and")
        }
        _ if KEYWORDS.contains(&word) => Err(cursor.error("expected a value")),
        _ => parse_query(cursor),
    }
}

/// Parses the call form `and(x, y, ...)` / `or(x, y, ...)`.
fn parse_logic_call(cursor: &mut Cursor, is_and: bool) -> Result<Expr, ParseError> {
    cursor.next()?;
    cursor.expect(&Token::LeftParen, "'('")?;
    let mut result = parse_expression(cursor)?;
    while cursor.eat(&Token::Comma) {
        let next = parse_expression(cursor)?;
        result = if is_and {
            Expr::And(Box::new(result), Box::new(next))
        } else {
            Expr::Or(Box::new(result), Box::new(next))
        };
    }
    cursor.expect(&Token::RightParen, "')'")?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::siml::ast::{CompareOp, Query};
    use crate::siml::lexer::tokenize;

    fn parse(text: &str) -> Result<Expr, ParseError> {
        let mut cursor = Cursor::new(tokenize(text, 1)?, 1);
        let expr = parse_expression(&mut cursor)?;
        assert!(cursor.at_end(), "tokens left after the expression");
        Ok(expr)
    }

    fn var(key: &str) -> Box<Expr> {
        Box::new(Expr::Variable(key.into()))
    }

    #[test]
    fn and_binds_tighter_than_or() {
        assert_eq!(
            parse("$a or $b and $c").unwrap(),
            Expr::Or(var("a"), Box::new(Expr::And(var("b"), var("c"))))
        );
    }

    #[test]
    fn not_binds_tighter_than_and_but_looser_than_comparison() {
        let energy = Box::new(Expr::Query(Query::CurrentEnergy));
        assert_eq!(
            parse("not current_energy < 5 and $b").unwrap(),
            Expr::And(
                Box::new(Expr::Not(Box::new(Expr::Compare(
                    energy,
                    CompareOp::Less,
                    Box::new(Expr::Number(5.0))
                )))),
                var("b")
            )
        );
    }

    #[test]
    fn call_form_and_with_one_argument_is_the_argument() {
        assert_eq!(parse("and($a)").unwrap(), Expr::Variable("a".into()));
    }

    #[test]
    fn parentheses_group() {
        assert_eq!(
            parse("($a or $b) and $c").unwrap(),
            Expr::And(Box::new(Expr::Or(var("a"), var("b"))), var("c"))
        );
    }

    #[test]
    fn keywords_cannot_start_a_value() {
        assert!(parse("if").is_err());
        assert!(parse("$a and").is_err());
    }
}
