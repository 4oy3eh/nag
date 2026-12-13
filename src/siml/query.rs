//! Parses game-state queries such as `aura(x).remaining_time` into [`Query`] values.
//!
//! A query is first read as a dotted path of segments (`target`, `aura(x)`,
//! `is_active(include_reaction_time=true)`), then turned into a [`Query`]. Any path
//! that does not match a known shape is an error with its line number.

use super::ast::{AuraField, AuraUnit, Expr, Query, SpellField, SpellKind, SpellRef, TalentRef};
use super::cursor::Cursor;
use super::error::ParseError;
use super::expr::parse_expression;
use super::lexer::Token;

/// One step of a dotted path: a name with optional call arguments.
struct Segment {
    name: String,
    args: Option<Vec<Argument>>,
}

/// A call argument.
enum Argument {
    /// A bare name: `slice_and_dice`.
    Name(String),
    /// A backquoted raw value: `` `{"spellId":1,"rank":2}` ``.
    Raw(String),
    /// `name=value`.
    Named(String, Expr),
}

/// Parses a query at the cursor.
pub fn parse_query(cursor: &mut Cursor) -> Result<Expr, ParseError> {
    let line = cursor.line();
    let segments = parse_segments(cursor)?;
    lower(&segments).map(Expr::Query).map_err(|message| {
        let path = render_path(&segments);
        ParseError::new(line, format!("{message} in '{path}'"))
    })
}

fn parse_segments(cursor: &mut Cursor) -> Result<Vec<Segment>, ParseError> {
    let mut segments = Vec::new();
    loop {
        let name = cursor.expect_ident("a name")?;
        let args = if cursor.peek() == Some(&Token::LeftParen) {
            Some(parse_arguments(cursor)?)
        } else {
            None
        };
        segments.push(Segment { name, args });
        if !cursor.eat(&Token::Dot) {
            return Ok(segments);
        }
    }
}

fn parse_arguments(cursor: &mut Cursor) -> Result<Vec<Argument>, ParseError> {
    cursor.expect(&Token::LeftParen, "'('")?;
    let mut arguments = Vec::new();
    if cursor.eat(&Token::RightParen) {
        return Ok(arguments);
    }
    loop {
        arguments.push(parse_argument(cursor)?);
        if !cursor.eat(&Token::Comma) {
            cursor.expect(&Token::RightParen, "')'")?;
            return Ok(arguments);
        }
    }
}

fn parse_argument(cursor: &mut Cursor) -> Result<Argument, ParseError> {
    match (cursor.peek(), cursor.peek_second()) {
        (Some(Token::Ident(name)), Some(Token::Assign)) => {
            let name = name.clone();
            cursor.next()?;
            cursor.next()?;
            Ok(Argument::Named(name, parse_expression(cursor)?))
        }
        (Some(Token::Ident(name)), _) => {
            let name = name.clone();
            cursor.next()?;
            Ok(Argument::Name(name))
        }
        (Some(Token::Raw(text)), _) => {
            let text = text.clone();
            cursor.next()?;
            Ok(Argument::Raw(text))
        }
        _ => Err(cursor.error("expected a spell name")),
    }
}

/// Turns a path into a query, or explains what is wrong with it.
fn lower(segments: &[Segment]) -> Result<Query, String> {
    match segments {
        [single] if single.args.is_none() => bare_query(&single.name),
        [call] if call.name == "talent_is_known" => talent_query(call),
        [owner, field] => owner_query(owner, field, AuraUnit::Player),
        [target, owner, field] if target.name == "target" && target.args.is_none() => {
            if owner.name != "aura" {
                return Err(format!(
                    "'target.' supports only aura(...), not '{}'",
                    owner.name
                ));
            }
            owner_query(owner, field, AuraUnit::Target)
        }
        _ => Err("unknown query".to_string()),
    }
}

fn bare_query(name: &str) -> Result<Query, String> {
    match name {
        "current_energy" => Ok(Query::CurrentEnergy),
        "current_combo_points" => Ok(Query::CurrentComboPoints),
        "current_time" => Ok(Query::CurrentTime),
        "remaining_time" => Ok(Query::RemainingTime),
        "front_of_target" => Ok(Query::FrontOfTarget),
        _ => Err(format!("unknown value '{name}'")),
    }
}

fn talent_query(call: &Segment) -> Result<Query, String> {
    match call.args.as_deref() {
        Some([Argument::Name(name)]) => Ok(Query::TalentKnown(TalentRef::Named(
            SpellRef::from_ident(SpellKind::Spell, name),
        ))),
        Some([Argument::Raw(json)]) => parse_talent_rank(json).map(Query::TalentKnown),
        _ => Err("talent_is_known needs one talent".to_string()),
    }
}

fn owner_query(owner: &Segment, field: &Segment, unit: AuraUnit) -> Result<Query, String> {
    let spell = single_spell(owner)?;
    match owner.name.as_str() {
        "aura" => Ok(Query::Aura {
            unit,
            spell,
            field: aura_field(field)?,
        }),
        "dot" => Ok(Query::Dot {
            spell,
            field: aura_field(field)?,
        }),
        "spell" => Ok(Query::Spell {
            spell,
            field: spell_field(field)?,
        }),
        other => Err(format!("unknown query '{other}'")),
    }
}

fn single_spell(owner: &Segment) -> Result<SpellRef, String> {
    match owner.args.as_deref() {
        Some([Argument::Name(name)]) => Ok(SpellRef::from_ident(SpellKind::Spell, name)),
        _ => Err(format!("{}(...) needs one spell name", owner.name)),
    }
}

fn aura_field(field: &Segment) -> Result<AuraField, String> {
    match field.name.as_str() {
        "is_active" => Ok(AuraField::IsActive {
            include_reaction_time: reaction_time_option(field.args.as_deref())?,
        }),
        "remaining_time" if field.args.is_none() => Ok(AuraField::RemainingTime),
        other => Err(format!("unknown aura field '{other}'")),
    }
}

fn reaction_time_option(args: Option<&[Argument]>) -> Result<bool, String> {
    match args {
        None => Ok(false),
        Some([Argument::Named(name, Expr::Bool(value))]) if name == "include_reaction_time" => {
            Ok(*value)
        }
        Some(_) => Err("is_active takes only include_reaction_time=true|false".to_string()),
    }
}

fn spell_field(field: &Segment) -> Result<SpellField, String> {
    if field.args.is_some() {
        return Err(format!("spell field '{}' takes no arguments", field.name));
    }
    match field.name.as_str() {
        "is_known" => Ok(SpellField::IsKnown),
        "is_ready" => Ok(SpellField::IsReady),
        "time_to_ready" => Ok(SpellField::TimeToReady),
        "full_cooldown" => Ok(SpellField::FullCooldown),
        "current_cost" => Ok(SpellField::CurrentCost),
        other => Err(format!("unknown spell field '{other}'")),
    }
}

/// Reads ``{"spellId":1329286,"rank":5}`` (the only JSON shape SIML uses).
fn parse_talent_rank(json: &str) -> Result<TalentRef, String> {
    let body = json
        .trim()
        .strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .ok_or("talent rank must be a {...} object")?;
    let mut spell_id = None;
    let mut rank = None;
    for pair in body.split(',') {
        let (key, value) = pair
            .split_once(':')
            .ok_or("talent rank needs key:value pairs")?;
        let number: u32 = value
            .trim()
            .parse()
            .map_err(|_| format!("talent rank value '{}' is not a number", value.trim()))?;
        match key.trim().trim_matches('"') {
            "spellId" => spell_id = Some(number),
            "rank" => rank = Some(number),
            other => return Err(format!("unknown talent rank key '{other}'")),
        }
    }
    match (spell_id, rank) {
        (Some(spell_id), Some(rank)) => Ok(TalentRef::Rank { spell_id, rank }),
        _ => Err("talent rank needs both spellId and rank".to_string()),
    }
}

fn render_path(segments: &[Segment]) -> String {
    let parts: Vec<String> = segments
        .iter()
        .map(|segment| match segment.args {
            Some(_) => format!("{}(...)", segment.name),
            None => segment.name.clone(),
        })
        .collect();
    parts.join(".")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::siml::lexer::tokenize;

    fn query(text: &str) -> Result<Expr, ParseError> {
        let mut cursor = Cursor::new(tokenize(text, 7)?, 7);
        parse_query(&mut cursor)
    }

    fn spell(name: &str, spell_id: Option<u32>) -> SpellRef {
        SpellRef {
            kind: SpellKind::Spell,
            name: name.into(),
            spell_id,
        }
    }

    #[test]
    fn reads_target_aura_with_reaction_time() {
        assert_eq!(
            query("target.aura(hemorrhage).is_active(include_reaction_time=true)").unwrap(),
            Expr::Query(Query::Aura {
                unit: AuraUnit::Target,
                spell: spell("hemorrhage", None),
                field: AuraField::IsActive {
                    include_reaction_time: true
                },
            })
        );
    }

    #[test]
    fn reads_spell_id_suffix() {
        assert_eq!(
            query("aura(ghostly_strike_1329326).remaining_time").unwrap(),
            Expr::Query(Query::Aura {
                unit: AuraUnit::Player,
                spell: spell("ghostly_strike", Some(1_329_326)),
                field: AuraField::RemainingTime,
            })
        );
    }

    #[test]
    fn reads_talent_rank_json() {
        assert_eq!(
            query(r#"talent_is_known(`{"spellId":1329286,"rank":5}`)"#).unwrap(),
            Expr::Query(Query::TalentKnown(TalentRef::Rank {
                spell_id: 1_329_286,
                rank: 5
            }))
        );
    }

    #[test]
    fn rejects_unknown_fields_with_line_and_path() {
        let error = query("spell(vanish).is_glowing").unwrap_err();
        assert_eq!(error.line, 7);
        assert!(error.message.contains("is_glowing"), "{}", error.message);
        assert!(
            error.message.contains("spell(...).is_glowing"),
            "{}",
            error.message
        );
    }

    #[test]
    fn rejects_unknown_values() {
        assert!(query("current_rage").is_err());
        assert!(query("target.dot(rupture).is_active").is_err());
    }
}
