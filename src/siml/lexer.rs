//! Splits the text of one SIML entry or expression into tokens.

use super::ast::CompareOp;
use super::error::ParseError;

/// A token of an SIML entry or expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    /// A name or keyword: `cast`, `aura`, `slice_and_dice`, `and`.
    Ident(String),
    /// A plain number.
    Number(f64),
    /// A duration converted to seconds: `2s`, `1.9m`.
    Seconds(f64),
    /// `$key`, without the dollar sign.
    Variable(String),
    /// `"text"`, without the quotes.
    Text(String),
    /// `` `raw` ``, without the backquotes.
    Raw(String),
    /// `(`
    LeftParen,
    /// `)`
    RightParen,
    /// `,`
    Comma,
    /// `.`
    Dot,
    /// `=`
    Assign,
    /// `+`
    Plus,
    /// `==`, `<`, `<=`, `>`, `>=`.
    Compare(CompareOp),
}

/// A token with the line it starts on.
#[derive(Debug, Clone, PartialEq)]
pub struct Spanned {
    /// The token.
    pub token: Token,
    /// 1-based line number in the SIML file.
    pub line: usize,
}

/// Tokenizes `text`, whose first character sits on `first_line`.
///
/// Newlines inside `text` advance the line counter, so continuation lines keep
/// their own line numbers in errors.
pub fn tokenize(text: &str, first_line: usize) -> Result<Vec<Spanned>, ParseError> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    let mut line = first_line;
    while index < chars.len() {
        let current = chars[index];
        if current == '\n' {
            line += 1;
            index += 1;
        } else if current.is_whitespace() {
            index += 1;
        } else {
            let (token, next) = read_token(&chars, index, line)?;
            tokens.push(Spanned { token, line });
            index = next;
        }
    }
    Ok(tokens)
}

/// Reads the token starting at `start`; returns it and the index after it.
fn read_token(chars: &[char], start: usize, line: usize) -> Result<(Token, usize), ParseError> {
    let current = chars[start];
    let next = chars.get(start + 1).copied();
    if is_ident_start(current) {
        let end = scan_while(chars, start, is_ident_char);
        return Ok((Token::Ident(collect(chars, start, end)), end));
    }
    if current.is_ascii_digit() {
        return read_number(chars, start, line);
    }
    match (current, next) {
        ('$', Some(first)) if is_ident_start(first) => {
            let end = scan_while(chars, start + 1, is_ident_char);
            Ok((Token::Variable(collect(chars, start + 1, end)), end))
        }
        ('"', _) => {
            read_quoted(chars, start, '"', line).map(|(text, end)| (Token::Text(text), end))
        }
        ('`', _) => read_quoted(chars, start, '`', line).map(|(text, end)| (Token::Raw(text), end)),
        ('=', Some('=')) => Ok((Token::Compare(CompareOp::Equal), start + 2)),
        ('<', Some('=')) => Ok((Token::Compare(CompareOp::LessOrEqual), start + 2)),
        ('>', Some('=')) => Ok((Token::Compare(CompareOp::GreaterOrEqual), start + 2)),
        ('<', _) => Ok((Token::Compare(CompareOp::Less), start + 1)),
        ('>', _) => Ok((Token::Compare(CompareOp::Greater), start + 1)),
        ('=', _) => Ok((Token::Assign, start + 1)),
        ('(', _) => Ok((Token::LeftParen, start + 1)),
        (')', _) => Ok((Token::RightParen, start + 1)),
        (',', _) => Ok((Token::Comma, start + 1)),
        ('.', _) => Ok((Token::Dot, start + 1)),
        ('+', _) => Ok((Token::Plus, start + 1)),
        _ => Err(ParseError::new(
            line,
            format!("unexpected character '{current}'"),
        )),
    }
}

/// Reads a number, and a duration when it ends in `s` (seconds) or `m` (minutes).
fn read_number(chars: &[char], start: usize, line: usize) -> Result<(Token, usize), ParseError> {
    let end = scan_while(chars, start, |character| {
        character.is_ascii_digit() || character == '.'
    });
    let text = collect(chars, start, end);
    let value: f64 = text
        .parse()
        .map_err(|_| ParseError::new(line, format!("bad number '{text}'")))?;
    let unit = chars.get(end).copied();
    let unit_ends = chars
        .get(end + 1)
        .is_none_or(|&after| !is_ident_char(after));
    match unit {
        Some('s') if unit_ends => Ok((Token::Seconds(value), end + 1)),
        Some('m') if unit_ends => Ok((Token::Seconds(value * 60.0), end + 1)),
        Some(after) if is_ident_char(after) => Err(ParseError::new(
            line,
            format!("bad number '{text}{after}...'"),
        )),
        _ => Ok((Token::Number(value), end)),
    }
}

/// Reads text between two `quote` characters; returns the inner text and the index after it.
fn read_quoted(
    chars: &[char],
    start: usize,
    quote: char,
    line: usize,
) -> Result<(String, usize), ParseError> {
    let end = scan_while(chars, start + 1, |character| character != quote);
    if end >= chars.len() {
        return Err(ParseError::new(line, format!("missing closing {quote}")));
    }
    Ok((collect(chars, start + 1, end), end + 1))
}

fn scan_while(chars: &[char], start: usize, keep: impl Fn(char) -> bool) -> usize {
    let mut end = start;
    while end < chars.len() && keep(chars[end]) {
        end += 1;
    }
    end
}

fn collect(chars: &[char], start: usize, end: usize) -> String {
    chars[start..end].iter().collect()
}

fn is_ident_start(character: char) -> bool {
    character.is_ascii_alphabetic() || character == '_'
}

fn is_ident_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(text: &str) -> Vec<Token> {
        tokenize(text, 1)
            .unwrap()
            .into_iter()
            .map(|spanned| spanned.token)
            .collect()
    }

    #[test]
    fn reads_durations_in_seconds() {
        assert_eq!(
            tokens("2s 1.9m 75"),
            vec![
                Token::Seconds(2.0),
                Token::Seconds(114.0),
                Token::Number(75.0)
            ]
        );
    }

    #[test]
    fn reads_comparisons_and_assignment() {
        assert_eq!(
            tokens("a <= 1 == = >"),
            vec![
                Token::Ident("a".into()),
                Token::Compare(CompareOp::LessOrEqual),
                Token::Number(1.0),
                Token::Compare(CompareOp::Equal),
                Token::Assign,
                Token::Compare(CompareOp::Greater),
            ]
        );
    }

    #[test]
    fn reads_variables_text_and_raw() {
        assert_eq!(
            tokens(r#"$snd_fall "Maintain Expose" `{"rank":5}`"#),
            vec![
                Token::Variable("snd_fall".into()),
                Token::Text("Maintain Expose".into()),
                Token::Raw(r#"{"rank":5}"#.into()),
            ]
        );
    }

    #[test]
    fn keeps_line_numbers_across_newlines() {
        let spanned = tokenize("a\n  and b", 10).unwrap();
        let lines: Vec<usize> = spanned.iter().map(|token| token.line).collect();
        assert_eq!(lines, vec![10, 11, 11]);
    }

    #[test]
    fn rejects_unknown_characters_with_their_line() {
        let error = tokenize("a\n  ! b", 4).unwrap_err();
        assert_eq!(error.line, 5);
    }

    #[test]
    fn rejects_unclosed_text() {
        assert!(tokenize("group \"Maintain", 1).is_err());
    }
}
