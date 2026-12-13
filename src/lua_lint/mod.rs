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

use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use full_moon::LuaVersion;
use full_moon::tokenizer::{Lexer, LexerResult, TokenType};

/// The comment line that makes a Lua file a game-API boundary file. It must
/// be a line comment of its own among the comments at the top of the file.
pub const BOUNDARY_MARKER: &str = "-- nag: game-api-boundary";

/// Directories a directory walk skips, besides every hidden directory (name
/// starting with `.`). Paths given explicitly are always linted.
pub const SKIPPED_DIRECTORIES: &[&str] = &["target", "reference", "tests", ".git", ".claude"];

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

/// Returns true when `source` carries [`BOUNDARY_MARKER`] as a line comment
/// before the first token of code. Text inside a `--[[ ]]` block comment does
/// not count.
pub fn is_boundary_file(source: &str) -> bool {
    let source = strip_byte_order_mark(source);
    let tokens = match Lexer::new(source, LuaVersion::new()).collect() {
        LexerResult::Ok(tokens) | LexerResult::Recovered(tokens, _) => tokens,
        _ => return false,
    };
    let marker_text = &BOUNDARY_MARKER["--".len()..];
    for token in tokens {
        match token.token_type() {
            TokenType::SingleLineComment { comment } if comment.trim_end() == marker_text => {
                return true;
            }
            TokenType::SingleLineComment { .. }
            | TokenType::MultiLineComment { .. }
            | TokenType::Whitespace { .. }
            | TokenType::Shebang { .. } => {}
            _ => return false,
        }
    }
    false
}

/// Returns `source` without a leading UTF-8 byte order mark.
fn strip_byte_order_mark(source: &str) -> &str {
    source.strip_prefix('\u{feff}').unwrap_or(source)
}

/// Lints one Lua source. `label` names it in the findings.
///
/// Returns the parse errors if the source does not parse, nothing for a
/// boundary file, and one finding per reference to a secret-capable API
/// otherwise.
pub fn lint_source(label: &str, source: &str) -> Vec<Finding> {
    let source = strip_byte_order_mark(source);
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
/// `*.lua` files; the walk skips [`SKIPPED_DIRECTORIES`], hidden directories
/// and symbolic links. A path given explicitly is linted whatever its name or
/// extension. Findings are labelled with the file path.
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

/// Returns true when a directory walk skips a directory with this name.
pub fn is_skipped_directory(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with('.') || SKIPPED_DIRECTORIES.contains(&name.as_ref())
}

/// Adds `path` to `files` if it is a file, or walks it if it is a directory.
fn collect_lua_files(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), LintError> {
    let metadata = fs::metadata(path).map_err(|source| match source.kind() {
        io::ErrorKind::NotFound => LintError::MissingPath(path.to_path_buf()),
        _ => LintError::Io {
            path: path.to_path_buf(),
            source,
        },
    })?;
    if metadata.is_dir() {
        walk_directory(path, files)
    } else {
        files.push(path.to_path_buf());
        Ok(())
    }
}

/// Adds every `*.lua` file below `directory` to `files`, in sorted order.
/// Skipped directories and symbolic links (which could loop) are left out.
fn walk_directory(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), LintError> {
    let io_error = |source: io::Error| LintError::Io {
        path: directory.to_path_buf(),
        source,
    };
    let mut entries = fs::read_dir(directory)
        .map_err(io_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(io_error)?;
    entries.sort_by_key(fs::DirEntry::path);
    for entry in entries {
        let file_type = entry.file_type().map_err(io_error)?;
        let path = entry.path();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if !is_skipped_directory(&entry.file_name()) {
                walk_directory(&path, files)?;
            }
        } else if path.extension().is_some_and(|extension| extension == "lua") {
            files.push(path);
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
    fn marker_inside_a_block_comment_does_not_count() {
        assert!(!is_boundary_file(
            "--[[\n-- nag: game-api-boundary\n]]\nlocal x = 1\n"
        ));
        assert!(!is_boundary_file(
            "--[==[\n-- nag: game-api-boundary\n]==]\n"
        ));
    }

    #[test]
    fn marker_after_a_block_comment_counts() {
        assert!(is_boundary_file(
            "--[[ header ]]\n-- nag: game-api-boundary\nlocal x = 1\n"
        ));
    }

    #[test]
    fn marker_after_a_byte_order_mark_counts() {
        assert!(is_boundary_file("\u{feff}-- nag: game-api-boundary\n"));
    }

    #[test]
    fn skipped_directories() {
        for name in ["target", "reference", "tests", ".git", ".claude", ".vscode"] {
            assert!(is_skipped_directory(OsStr::new(name)), "{name}");
        }
        for name in ["dist", "tools", "addon"] {
            assert!(!is_skipped_directory(OsStr::new(name)), "{name}");
        }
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
