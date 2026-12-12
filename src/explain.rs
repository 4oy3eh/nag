//! Renders a parsed rotation as readable text (`nag explain`).
//!
//! The text is for people checking a rotation by eye: spell names in title
//! case, variables by their display names, conditions with only the
//! parentheses the precedence needs.

use std::fmt::Write;

use crate::siml::ast::{
    Action, AuraField, AuraUnit, CompareOp, Document, Entry, Expr, Query, SpellField, SpellKind,
    SpellRef, TalentRef,
};

/// Binding strength of an expression, loosest first; used to place parentheses.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Precedence {
    Or,
    And,
    Not,
    Compare,
    Sum,
    Atom,
}

/// Small words kept lowercase in spell names, unless they come first.
const SMALL_WORDS: [&str; 8] = ["and", "of", "the", "for", "or", "a", "in", "to"];

/// Renders the whole rotation.
pub fn explain(document: &Document) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Rotation: {} (SIML {})",
        document.spec, document.version
    );
    write_options(&mut out, document);
    write_variables(&mut out, document);
    write_prepull(&mut out, document);
    let _ = writeln!(
        out,
        "\nPriority (the first entry whose condition holds wins)"
    );
    write_entries(&mut out, document, &document.priority);
    for group in &document.groups {
        let _ = writeln!(out, "\nGroup \"{}\"", group.name);
        write_entries(&mut out, document, &group.entries);
    }
    out
}

fn write_options(out: &mut String, document: &Document) {
    let _ = writeln!(out, "\nOptions");
    for variable in &document.variables {
        if let Some(enabled) = variable.toggle_default() {
            let mark = if enabled { "x" } else { " " };
            let _ = writeln!(out, "  [{mark}] {}", variable.display_name);
        }
    }
}

fn write_variables(out: &mut String, document: &Document) {
    let _ = writeln!(out, "\nVariables");
    for variable in &document.variables {
        if variable.toggle_default().is_none() {
            let value = render_expr(document, &variable.value, Precedence::Or);
            let _ = writeln!(out, "  [{}] = {value}", variable.display_name);
        }
    }
}

fn write_prepull(out: &mut String, document: &Document) {
    if document.prepull.is_empty() {
        return;
    }
    let _ = writeln!(out, "\nBefore the pull");
    for prepull in &document.prepull {
        let seconds = format_number(prepull.offset_seconds.abs());
        let entry = render_entry(document, &prepull.entry);
        let _ = writeln!(out, "  {seconds} s before: {entry}");
    }
}

fn write_entries(out: &mut String, document: &Document, entries: &[Entry]) {
    for (index, entry) in entries.iter().enumerate() {
        let _ = writeln!(out, "  {:>2}. {}", index + 1, render_entry(document, entry));
    }
}

fn render_entry(document: &Document, entry: &Entry) -> String {
    let action = render_action(document, &entry.action);
    match &entry.condition {
        Some(condition) => {
            let condition = render_expr(document, condition, Precedence::Or);
            format!("{action}, if {condition}")
        }
        None => action,
    }
}

fn render_action(document: &Document, action: &Action) -> String {
    match action {
        Action::Cast(target) => spell_name(target),
        Action::Group(name) => format!("group \"{name}\""),
        Action::StrictSequence(steps) => {
            let steps: Vec<String> = steps
                .iter()
                .map(|step| render_action(document, step))
                .collect();
            format!("in order: {}", steps.join(", then "))
        }
        Action::WaitUntil(condition) => {
            format!(
                "wait until {}",
                render_expr(document, condition, Precedence::Or)
            )
        }
        Action::AutocastOtherCooldowns => "other offensive cooldowns".to_string(),
    }
}

/// Renders an expression, adding parentheses when it binds looser than `parent`.
fn render_expr(document: &Document, expr: &Expr, parent: Precedence) -> String {
    let (text, own) = match expr {
        Expr::Or(left, right) => (
            binary(document, left, "or", right, Precedence::Or),
            Precedence::Or,
        ),
        Expr::And(left, right) => (
            binary(document, left, "and", right, Precedence::And),
            Precedence::And,
        ),
        // Anything but a single value is wrapped after `not`, so `not (energy < 5)`
        // cannot be misread, even though the grammar would not need it.
        Expr::Not(inner) => (
            format!("not {}", render_expr(document, inner, Precedence::Atom)),
            Precedence::Not,
        ),
        Expr::Compare(left, operator, right) => {
            let symbol = compare_symbol(*operator);
            let operand = Precedence::Sum;
            (
                binary(document, left, symbol, right, operand),
                Precedence::Compare,
            )
        }
        Expr::Add(left, right) => (
            binary(document, left, "+", right, Precedence::Sum),
            Precedence::Sum,
        ),
        atom => (render_atom(document, atom), Precedence::Atom),
    };
    if own < parent {
        format!("({text})")
    } else {
        text
    }
}

fn binary(
    document: &Document,
    left: &Expr,
    word: &str,
    right: &Expr,
    operand: Precedence,
) -> String {
    let left = render_expr(document, left, operand);
    let right = render_expr(document, right, operand);
    format!("{left} {word} {right}")
}

fn render_atom(document: &Document, expr: &Expr) -> String {
    match expr {
        Expr::Bool(value) => if *value { "yes" } else { "no" }.to_string(),
        Expr::Number(value) => format_number(*value),
        Expr::Seconds(value) => format!("{} s", format_number(*value)),
        Expr::Variable(key) => document.variable(key).map_or_else(
            || format!("${key}"),
            |variable| format!("[{}]", variable.display_name),
        ),
        Expr::Query(query) => render_query(query),
        _ => unreachable!("composite expressions are rendered by render_expr"),
    }
}

fn render_query(query: &Query) -> String {
    match query {
        Query::CurrentEnergy => "energy".to_string(),
        Query::CurrentComboPoints => "combo points".to_string(),
        Query::CurrentTime => "fight time".to_string(),
        Query::RemainingTime => "fight time left".to_string(),
        Query::FrontOfTarget => "in front of the target".to_string(),
        Query::Aura { unit, spell, field } => {
            let place = match unit {
                AuraUnit::Player => "on me",
                AuraUnit::Target => "on the target",
            };
            render_aura(&format!("{} {place}", spell_name(spell)), *field)
        }
        Query::Dot { spell, field } => render_aura(&format!("my {}", spell_name(spell)), *field),
        Query::Spell { spell, field } => render_spell_field(&spell_name(spell), *field),
        Query::TalentKnown(TalentRef::Named(talent)) => format!("talent {}", spell_name(talent)),
        Query::TalentKnown(TalentRef::Rank { spell_id, rank }) => {
            format!("talent #{spell_id} rank {rank}")
        }
    }
}

fn render_aura(subject: &str, field: AuraField) -> String {
    match field {
        AuraField::IsActive {
            include_reaction_time: false,
        } => format!("{subject} is up"),
        AuraField::IsActive {
            include_reaction_time: true,
        } => format!("{subject} is up (after reaction time)"),
        AuraField::RemainingTime => format!("{subject} time left"),
    }
}

fn render_spell_field(name: &str, field: SpellField) -> String {
    match field {
        SpellField::IsKnown => format!("{name} is known"),
        SpellField::IsReady => format!("{name} is ready"),
        SpellField::TimeToReady => format!("{name} cooldown left"),
        SpellField::FullCooldown => format!("{name} full cooldown"),
        SpellField::CurrentCost => format!("{name} cost"),
    }
}

/// `slice_and_dice` -> `Slice and Dice`; adds `#id`, `item`, or `(slot)` as needed.
fn spell_name(spell: &SpellRef) -> String {
    let words: Vec<String> = spell
        .name
        .split('_')
        .filter(|word| !word.is_empty())
        .enumerate()
        .map(|(index, word)| title_word(word, index == 0))
        .collect();
    let mut name = words.join(" ");
    if let Some(spell_id) = spell.spell_id {
        let _ = write!(name, " #{spell_id}");
    }
    match spell.kind {
        SpellKind::Spell => name,
        SpellKind::Item => format!("item {name}"),
        SpellKind::Other => format!("{name} (slot)"),
    }
}

fn title_word(word: &str, first: bool) -> String {
    if !first && SMALL_WORDS.contains(&word) {
        return word.to_string();
    }
    let mut characters = word.chars();
    match characters.next() {
        Some(head) => head.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

fn compare_symbol(operator: CompareOp) -> &'static str {
    match operator {
        CompareOp::Equal => "==",
        CompareOp::Less => "<",
        CompareOp::LessOrEqual => "<=",
        CompareOp::Greater => ">",
        CompareOp::GreaterOrEqual => ">=",
    }
}

/// `3.0` -> `3`, `1.5` -> `1.5`.
fn format_number(value: f64) -> String {
    let text = format!("{value}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::siml::parse_document;

    fn explain_source(body: &str) -> String {
        let source = format!("siml 1\nspec rogue\n{body}");
        explain(&parse_document(&source).expect("test source parses"))
    }

    #[test]
    fn renders_names_and_minimal_parentheses() {
        let text = explain_source(
            "var ${Low} = (not dot(garrote).is_active or current_energy >= 40) and true\n\
             priority:\n  cast slice_and_dice if $low\n",
        );
        assert!(
            text.contains("[Low] = (not my Garrote is up or energy >= 40) and yes"),
            "{text}"
        );
        assert!(text.contains(" 1. Slice and Dice, if [Low]"), "{text}");
    }

    #[test]
    fn renders_sequences_items_and_ids() {
        let text = explain_source(
            "priority:\n  strict_sequence(cast blood_fury, cast death_mark_1316709)\n  \
             cast item.thistle_tea\n",
        );
        assert!(
            text.contains("in order: Blood Fury, then Death Mark #1316709"),
            "{text}"
        );
        assert!(text.contains("item Thistle Tea"), "{text}");
    }
}
