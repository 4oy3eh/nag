//! Checks that every `$variable` and `group "..."` reference points somewhere.

use std::collections::HashSet;

use super::ast::{Action, Document, Entry, Expr};
use super::error::ParseError;

/// Validates the references of a parsed document.
pub fn validate(document: &Document) -> Result<(), ParseError> {
    check_unique_variables(document)?;
    for variable in &document.variables {
        check_expr(document, &variable.value, variable.line)?;
    }
    let prepull = document.prepull.iter().map(|prepull| &prepull.entry);
    let grouped = document.groups.iter().flat_map(|group| &group.entries);
    for entry in prepull.chain(&document.priority).chain(grouped) {
        check_entry(document, entry)?;
    }
    Ok(())
}

fn check_unique_variables(document: &Document) -> Result<(), ParseError> {
    let mut seen = HashSet::new();
    for variable in &document.variables {
        if !seen.insert(variable.key.as_str()) {
            return Err(ParseError::new(
                variable.line,
                format!("variable '${}' is defined twice", variable.key),
            ));
        }
    }
    Ok(())
}

fn check_entry(document: &Document, entry: &Entry) -> Result<(), ParseError> {
    check_action(document, &entry.action, entry.line)?;
    if let Some(condition) = &entry.condition {
        check_expr(document, condition, entry.line)?;
    }
    Ok(())
}

fn check_action(document: &Document, action: &Action, line: usize) -> Result<(), ParseError> {
    match action {
        Action::Group(name) if document.group(name).is_none() => {
            Err(ParseError::new(line, format!("unknown group \"{name}\"")))
        }
        Action::StrictSequence(steps) => steps
            .iter()
            .try_for_each(|step| check_action(document, step, line)),
        Action::WaitUntil(condition) => check_expr(document, condition, line),
        _ => Ok(()),
    }
}

fn check_expr(document: &Document, expr: &Expr, line: usize) -> Result<(), ParseError> {
    match expr {
        Expr::Variable(key) if document.variable(key).is_none() => {
            Err(ParseError::new(line, format!("unknown variable '${key}'")))
        }
        Expr::Not(inner) => check_expr(document, inner, line),
        Expr::And(left, right) | Expr::Or(left, right) | Expr::Add(left, right) => {
            check_expr(document, left, line)?;
            check_expr(document, right, line)
        }
        Expr::Compare(left, _, right) => {
            check_expr(document, left, line)?;
            check_expr(document, right, line)
        }
        _ => Ok(()),
    }
}
