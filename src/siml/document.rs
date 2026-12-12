//! Parses a whole SIML file: headers, variables and blocks.
//!
//! A statement starts at column 0. Lines indented under it belong to it: for
//! `var` they continue the expression; for a block, lines at the block's entry
//! indentation start entries and deeper lines continue the current entry.

use super::ast::{Document, Entry, Group, PrepullEntry, Variable};
use super::cursor::Cursor;
use super::entry::{parse_entry, parse_prepull_entry};
use super::error::ParseError;
use super::expr::parse_expression;
use super::lexer::tokenize;
use super::validate::validate;

/// A non-blank line of the file.
#[derive(Clone, Copy)]
struct Line<'a> {
    number: usize,
    indent: usize,
    text: &'a str,
}

/// A column-0 line and the indented lines under it.
struct Statement<'a> {
    head: Line<'a>,
    body: Vec<Line<'a>>,
}

/// Piece of text that starts on `line` (may span several lines).
struct Chunk {
    line: usize,
    text: String,
}

/// The parts of a document collected so far.
#[derive(Default)]
struct Builder {
    version: Option<u32>,
    spec: Option<String>,
    variables: Vec<Variable>,
    prepull: Option<Vec<PrepullEntry>>,
    priority: Option<Vec<Entry>>,
    groups: Vec<Group>,
}

/// Parses SIML source text into a validated [`Document`].
pub fn parse_document(source: &str) -> Result<Document, ParseError> {
    let mut builder = Builder::default();
    for statement in statements(&lines(source)?)? {
        parse_statement(&mut builder, &statement)?;
    }
    let document = finish(builder, source)?;
    validate(&document)?;
    Ok(document)
}

fn lines(source: &str) -> Result<Vec<Line<'_>>, ParseError> {
    let mut result = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        let number = index + 1;
        let text = raw.trim_end();
        if text.is_empty() {
            continue;
        }
        let content = text.trim_start_matches(' ');
        if content.starts_with('\t') {
            return Err(ParseError::new(
                number,
                "use spaces, not tabs, for indentation",
            ));
        }
        result.push(Line {
            number,
            indent: text.len() - content.len(),
            text: content,
        });
    }
    Ok(result)
}

fn statements<'a>(lines: &'a [Line<'a>]) -> Result<Vec<Statement<'a>>, ParseError> {
    let mut result: Vec<Statement> = Vec::new();
    for line in lines {
        if line.indent == 0 {
            result.push(Statement {
                head: *line,
                body: Vec::new(),
            });
        } else if let Some(current) = result.last_mut() {
            current.body.push(*line);
        } else {
            return Err(ParseError::new(
                line.number,
                "indented line outside a block",
            ));
        }
    }
    Ok(result)
}

fn parse_statement(builder: &mut Builder, statement: &Statement) -> Result<(), ParseError> {
    let head = &statement.head;
    let text = head.text;
    if let Some(version) = text.strip_prefix("siml ") {
        let version = version.trim().parse().map_err(|_| {
            ParseError::new(
                head.number,
                format!("bad SIML version '{}'", version.trim()),
            )
        })?;
        return set_once(&mut builder.version, version, head.number, "siml");
    }
    if let Some(spec) = text.strip_prefix("spec ") {
        return set_once(
            &mut builder.spec,
            spec.trim().to_string(),
            head.number,
            "spec",
        );
    }
    if text.starts_with("var ") {
        builder.variables.push(parse_variable(statement)?);
        return Ok(());
    }
    match text {
        "prepull:" => {
            let entries = parse_block(statement, parse_prepull_entry)?;
            set_once(&mut builder.prepull, entries, head.number, "prepull:")
        }
        "priority:" => {
            let entries = parse_block(statement, parse_entry)?;
            set_once(&mut builder.priority, entries, head.number, "priority:")
        }
        _ => {
            builder.groups.push(parse_group(statement)?);
            Ok(())
        }
    }
}

fn set_once<T>(slot: &mut Option<T>, value: T, line: usize, what: &str) -> Result<(), ParseError> {
    if slot.is_some() {
        return Err(ParseError::new(line, format!("'{what}' appears twice")));
    }
    *slot = Some(value);
    Ok(())
}

fn parse_variable(statement: &Statement) -> Result<Variable, ParseError> {
    let line = statement.head.number;
    let rest = statement.head.text["var ".len()..].trim_start();
    let (display_name, after_name) = rest
        .strip_prefix("${")
        .and_then(|inner| inner.split_once('}'))
        .ok_or_else(|| ParseError::new(line, "expected 'var ${Name} = ...'"))?;
    let value_text = after_name
        .trim_start()
        .strip_prefix('=')
        .ok_or_else(|| ParseError::new(line, "expected '=' after the variable name"))?;
    let chunk = join(line, value_text, &statement.body);
    let last_line = line + chunk.text.matches('\n').count();
    let mut cursor = Cursor::new(tokenize(&chunk.text, line)?, last_line);
    let value = parse_expression(&mut cursor)?;
    if !cursor.at_end() {
        return Err(cursor.error("expected the end of the variable"));
    }
    Ok(Variable {
        display_name: display_name.to_string(),
        key: variable_key(display_name),
        value,
        line,
    })
}

fn parse_group(statement: &Statement) -> Result<Group, ParseError> {
    let head = &statement.head;
    let name = head
        .text
        .strip_prefix("group \"")
        .and_then(|rest| rest.strip_suffix("\":"))
        .ok_or_else(|| {
            ParseError::new(head.number, format!("unknown statement '{}'", head.text))
        })?;
    Ok(Group {
        name: name.to_string(),
        entries: parse_block(statement, parse_entry)?,
        line: head.number,
    })
}

/// Splits a block body into entries and parses each with `parse`.
fn parse_block<T>(
    statement: &Statement,
    parse: fn(&str, usize) -> Result<T, ParseError>,
) -> Result<Vec<T>, ParseError> {
    let Some(first) = statement.body.first() else {
        return Err(ParseError::new(statement.head.number, "empty block"));
    };
    let entry_indent = first.indent;
    let mut chunks: Vec<Chunk> = Vec::new();
    for line in &statement.body {
        if line.indent < entry_indent {
            return Err(ParseError::new(
                line.number,
                "indentation does not match the block",
            ));
        }
        if line.indent == entry_indent {
            chunks.push(Chunk {
                line: line.number,
                text: line.text.to_string(),
            });
        } else if let Some(current) = chunks.last_mut() {
            append(current, line);
        }
    }
    chunks
        .iter()
        .map(|chunk| parse(&chunk.text, chunk.line))
        .collect()
}

/// Joins a first piece of text and its continuation lines into one chunk.
fn join(line: usize, first: &str, continuation: &[Line]) -> Chunk {
    let mut chunk = Chunk {
        line,
        text: first.to_string(),
    };
    for next in continuation {
        append(&mut chunk, next);
    }
    chunk
}

/// Appends a continuation line, keeping one `\n` per source line so tokens keep their lines.
fn append(chunk: &mut Chunk, line: &Line) {
    let current_last = chunk.line + chunk.text.matches('\n').count();
    let gap = line.number.saturating_sub(current_last).max(1);
    chunk.text.push_str(&"\n".repeat(gap));
    chunk.text.push_str(line.text);
}

fn finish(builder: Builder, source: &str) -> Result<Document, ParseError> {
    let end_line = source.lines().count().max(1);
    Ok(Document {
        version: builder
            .version
            .ok_or_else(|| ParseError::new(1, "missing 'siml <version>' header"))?,
        spec: builder
            .spec
            .ok_or_else(|| ParseError::new(1, "missing 'spec <class>' header"))?,
        variables: builder.variables,
        prepull: builder.prepull.unwrap_or_default(),
        priority: builder
            .priority
            .ok_or_else(|| ParseError::new(end_line, "missing 'priority:' block"))?,
        groups: builder.groups,
    })
}

/// Turns a display name into its reference key: `Expose - Low Duration` -> `expose_low_duration`.
pub fn variable_key(display_name: &str) -> String {
    let mut key = String::new();
    for character in display_name.chars() {
        if character.is_ascii_alphanumeric() {
            key.push(character.to_ascii_lowercase());
        } else if !key.is_empty() && !key.ends_with('_') {
            key.push('_');
        }
    }
    key.trim_end_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variable_keys_collapse_punctuation() {
        assert_eq!(variable_key("Expose - Low Duration"), "expose_low_duration");
        assert_eq!(
            variable_key("Hemo+Ghostly - Check for Timers"),
            "hemo_ghostly_check_for_timers"
        );
        assert_eq!(variable_key("Current Points is 0"), "current_points_is_0");
    }

    #[test]
    fn reports_missing_priority_block() {
        let error = parse_document("siml 1\nspec rogue\n").unwrap_err();
        assert!(error.message.contains("priority"), "{}", error.message);
    }

    #[test]
    fn reports_bad_indentation_with_its_line() {
        let source = "siml 1\nspec rogue\npriority:\n    cast a\n  cast b\n";
        assert_eq!(parse_document(source).unwrap_err().line, 5);
    }

    #[test]
    fn keeps_line_numbers_across_blank_lines_inside_an_entry() {
        let source = "siml 1\nspec rogue\npriority:\n  cast a\n      if $missing_one\n\n      and current_rage\n";
        assert_eq!(parse_document(source).unwrap_err().line, 7);
    }

    #[test]
    fn reports_unknown_statements() {
        let error = parse_document("siml 1\nspec rogue\nrotation:\n  cast a\n").unwrap_err();
        assert_eq!(error.line, 3);
    }
}
