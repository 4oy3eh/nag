//! Parses one entry of a block: `<action> [if <condition>]`.

use super::ast::{Action, Entry, PrepullEntry, SpellKind, SpellRef};
use super::cursor::Cursor;
use super::error::ParseError;
use super::expr::parse_expression;
use super::lexer::{Token, tokenize};

/// Parses an entry whose text starts on `line`; the text may span several lines.
pub fn parse_entry(text: &str, line: usize) -> Result<Entry, ParseError> {
    let last_line = line + text.matches('\n').count();
    let mut cursor = Cursor::new(tokenize(text, line)?, last_line);
    let action = parse_action(&mut cursor)?;
    let condition = if cursor.eat_keyword("if") {
        Some(parse_expression(&mut cursor)?)
    } else {
        None
    };
    if !cursor.at_end() {
        return Err(cursor.error("expected 'if' or the end of the entry"));
    }
    Ok(Entry {
        action,
        condition,
        line,
    })
}

/// Parses a prepull entry: `<offset> <action> [if <condition>]`, e.g. `-2s cast premeditation`.
pub fn parse_prepull_entry(text: &str, line: usize) -> Result<PrepullEntry, ParseError> {
    let (offset_text, rest) = text
        .split_once(char::is_whitespace)
        .ok_or_else(|| ParseError::new(line, "prepull entry needs a time and an action"))?;
    let offset_seconds = parse_offset(offset_text)
        .ok_or_else(|| ParseError::new(line, format!("bad prepull time '{offset_text}'")))?;
    Ok(PrepullEntry {
        offset_seconds,
        entry: parse_entry(rest, line)?,
    })
}

/// Reads `-3s`, `-1.5m` or a bare `-3` (seconds) as seconds.
fn parse_offset(text: &str) -> Option<f64> {
    let (number, scale) = if let Some(minutes) = text.strip_suffix('m') {
        (minutes, 60.0)
    } else {
        (text.strip_suffix('s').unwrap_or(text), 1.0)
    };
    number.parse::<f64>().ok().map(|value| value * scale)
}

fn parse_action(cursor: &mut Cursor) -> Result<Action, ParseError> {
    let word = cursor.expect_ident("an action")?;
    match word.as_str() {
        "cast" => parse_cast_target(cursor).map(Action::Cast),
        "group" => match cursor.next()? {
            Token::Text(name) => Ok(Action::Group(name)),
            _ => Err(ParseError::new(cursor.line(), "group needs a quoted name")),
        },
        "strict_sequence" => parse_sequence(cursor),
        "wait" => {
            if !cursor.eat_keyword("until") {
                return Err(cursor.error("expected 'until' after 'wait'"));
            }
            Ok(Action::WaitUntil(parse_expression(cursor)?))
        }
        "autocast_other_cooldowns" => Ok(Action::AutocastOtherCooldowns),
        other => Err(ParseError::new(
            cursor.line(),
            format!("unknown action '{other}'"),
        )),
    }
}

/// Parses what follows `cast`: `name`, `item.name` or `other.name`.
fn parse_cast_target(cursor: &mut Cursor) -> Result<SpellRef, ParseError> {
    let first = cursor.expect_ident("a spell name")?;
    let kind = match first.as_str() {
        "item" => SpellKind::Item,
        "other" => SpellKind::Other,
        _ => return Ok(SpellRef::from_ident(SpellKind::Spell, &first)),
    };
    cursor.expect(&Token::Dot, &format!("'.' after '{first}'"))?;
    let name = cursor.expect_ident("a name")?;
    Ok(SpellRef::from_ident(kind, &name))
}

fn parse_sequence(cursor: &mut Cursor) -> Result<Action, ParseError> {
    cursor.expect(&Token::LeftParen, "'(' after strict_sequence")?;
    let mut steps = vec![parse_action(cursor)?];
    while cursor.eat(&Token::Comma) {
        steps.push(parse_action(cursor)?);
    }
    cursor.expect(&Token::RightParen, "')'")?;
    Ok(Action::StrictSequence(steps))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::siml::ast::Expr;

    #[test]
    fn reads_sequence_with_condition_on_next_line() {
        let entry = parse_entry(
            "strict_sequence(cast blood_fury, cast blade_flurry)\n    if $x",
            20,
        )
        .unwrap();
        assert_eq!(entry.line, 20);
        assert!(matches!(entry.action, Action::StrictSequence(ref steps) if steps.len() == 2));
        assert_eq!(entry.condition, Some(Expr::Variable("x".into())));
    }

    #[test]
    fn reads_items_and_other_slots() {
        let entry = parse_entry("cast item.thistle_tea", 1).unwrap();
        assert_eq!(
            entry.action,
            Action::Cast(SpellRef {
                kind: SpellKind::Item,
                name: "thistle_tea".into(),
                spell_id: None
            })
        );
    }

    #[test]
    fn reads_prepull_offsets() {
        assert_eq!(parse_offset("-3"), Some(-3.0));
        assert_eq!(parse_offset("-2s"), Some(-2.0));
        assert_eq!(parse_offset("-0.5m"), Some(-30.0));
        assert_eq!(parse_offset("soon"), None);
    }

    #[test]
    fn rejects_trailing_tokens_and_unknown_actions() {
        assert!(parse_entry("cast vanish now", 1).is_err());
        assert!(parse_entry("dance", 1).is_err());
        assert!(parse_entry("wait current_energy >= 90", 1).is_err());
    }
}
