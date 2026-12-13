//! Game-API boundary lint for addon Lua.
//!
//! In combat many game API values are secret: comparing them or doing math
//! on them throws in game, and the test harness cannot catch every misuse
//! (Lua 5.1 `secret == 5` is silently false). So only a few files may touch
//! the game functions that can return secret values: files that carry the
//! [`BOUNDARY_MARKER`] comment among their leading comment lines. This lint
//! reports every reference to a function from [`secret_apis::SECRET_API_NAMES`]
//! in any other file: calls, plain references (`local f = UnitPower`),
//! dotted access (`C_Spell.GetSpellCooldown`, `(C_Spell).GetSpellCooldown`),
//! namespace aliases (`local Spell = C_Spell or {}`) and `_G` access
//! (`_G.UnitPower`, `_G["UnitPower"]`). It also reports the escape routes
//! around the boundary: `getfenv`/`setfenv`, `_G` used other than as
//! `_G.Name` or `_G["Name"]`, and a namespace of a listed API used as a value
//! other than as an existence test (`if C_Spell then`). Parse errors are
//! findings too.
//!
//! Names are matched without regard to scope: a local that shadows a listed
//! global is reported as well. Rename it.

mod chain;
mod checker;
mod prepass;
pub mod secret_apis;

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The comment line that makes a Lua file a game-API boundary file. It must
/// stand on its own line among the comment lines at the top of the file.
pub const BOUNDARY_MARKER: &str = "-- nag: game-api-boundary";

/// One lint finding: where it is and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The file label (the path for files on disk).
    pub label: String,
    /// 1-based line.
    pub line: usize,
    /// 1-based column, in characters.
    pub column: usize,
    /// What is wrong.
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}:{}:{}: {}",
            self.label, self.line, self.column, self.message
        )
    }
}

/// Why [`lint_paths`] could not lint the paths it was given.
#[derive(Debug)]
pub enum LintError {
    /// A path given to the lint does not exist.
    MissingPath(PathBuf),
    /// A file or directory could not be read.
    Io {
        /// The path that failed.
        path: PathBuf,
        /// The underlying error.
        source: io::Error,
    },
}

impl fmt::Display for LintError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPath(path) => {
                write!(formatter, "{}: no such file or directory", path.display())
            }
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
        }
    }
}

impl std::error::Error for LintError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::MissingPath(_) => None,
            Self::Io { source, .. } => Some(source),
        }
    }
}

/// Returns true when `source` carries [`BOUNDARY_MARKER`] among its leading
/// comment lines (blank lines and lines starting with `--`).
pub fn is_boundary_file(source: &str) -> bool {
    source
        .lines()
        .map(|line| {
            line.trim_matches(|character: char| {
                character.is_whitespace() || character == '\u{feff}'
            })
        })
        .take_while(|line| line.is_empty() || line.starts_with("--"))
        .any(|line| line == BOUNDARY_MARKER)
}

/// Lints one Lua source. `label` names it in the findings.
///
/// Returns the parse errors if the source does not parse, nothing for a
/// boundary file, and one finding per reference to a secret-capable API
/// otherwise.
pub fn lint_source(label: &str, source: &str) -> Vec<Finding> {
    match full_moon::parse(source) {
        Err(errors) => errors
            .iter()
            .map(|error| {
                let (start, _) = error.range();
                Finding {
                    label: label.to_string(),
                    line: start.line(),
                    column: start.character(),
                    message: format!("parse error: {}", error.error_message()),
                }
            })
            .collect(),
        Ok(_) if is_boundary_file(source) => Vec::new(),
        Ok(ast) => checker::check(label, &ast),
    }
}

/// Lints Lua files and directories. A directory is searched recursively for
/// `*.lua` files; a file is linted whatever its extension. Findings are
/// labelled with the file path.
///
/// # Errors
///
/// [`LintError::MissingPath`] if a path does not exist, [`LintError::Io`] if
/// a file or directory cannot be read.
pub fn lint_paths<P: AsRef<Path>>(paths: &[P]) -> Result<Vec<Finding>, LintError> {
    let mut files = Vec::new();
    for path in paths {
        collect_lua_files(path.as_ref(), &mut files)?;
    }
    let mut findings = Vec::new();
    for file in files {
        let source = fs::read_to_string(&file).map_err(|source| LintError::Io {
            path: file.clone(),
            source,
        })?;
        findings.extend(lint_source(&file.display().to_string(), &source));
    }
    Ok(findings)
}

/// Adds `path` to `files` if it is a file, or every `*.lua` file below it,
/// in sorted order, if it is a directory.
fn collect_lua_files(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), LintError> {
    let io_error = |source: io::Error| LintError::Io {
        path: path.to_path_buf(),
        source,
    };
    let metadata = fs::metadata(path).map_err(|source| match source.kind() {
        io::ErrorKind::NotFound => LintError::MissingPath(path.to_path_buf()),
        _ => io_error(source),
    })?;
    if !metadata.is_dir() {
        files.push(path.to_path_buf());
        return Ok(());
    }
    let mut entries = fs::read_dir(path)
        .map_err(io_error)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<Result<Vec<_>, _>>()
        .map_err(io_error)?;
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            collect_lua_files(&entry, files)?;
        } else if entry
            .extension()
            .is_some_and(|extension| extension == "lua")
        {
            files.push(entry);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marker_counts_among_leading_comments() {
        let source = "-- Addon header\n\n-- nag: game-api-boundary\n-- why\nlocal x = 1\n";
        assert!(is_boundary_file(source));
    }

    #[test]
    fn marker_after_code_does_not_count() {
        let source = "local x = 1\n-- nag: game-api-boundary\n";
        assert!(!is_boundary_file(source));
    }

    #[test]
    fn marker_must_be_the_whole_line() {
        assert!(!is_boundary_file("-- nag: game-api-boundary, sort of\n"));
        assert!(!is_boundary_file("--nag: game-api-boundary\n"));
    }

    #[test]
    fn finding_prints_as_path_line_column_message() {
        let finding = Finding {
            label: "a.lua".to_string(),
            line: 3,
            column: 7,
            message: "boom".to_string(),
        };
        assert_eq!(finding.to_string(), "a.lua:3:7: boom");
    }

    #[test]
    fn boundary_file_still_reports_parse_errors() {
        let findings = lint_source("a.lua", "-- nag: game-api-boundary\nlocal = 1\n");
        // full_moon may report several errors for one mistake.
        assert!(!findings.is_empty());
        assert_eq!(findings[0].line, 2);
        assert!(
            findings
                .iter()
                .all(|f| f.message.starts_with("parse error"))
        );
    }

    #[test]
    fn findings_point_at_the_chain_start() {
        let findings = lint_source("a.lua", "local energy = UnitPower(\"player\", 3)\n");
        let positions: Vec<(usize, usize)> = findings.iter().map(|f| (f.line, f.column)).collect();
        assert_eq!(positions, [(1, 16)]);
    }
}
