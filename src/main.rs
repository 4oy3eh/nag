//! Command-line entry point of the `nag` build tool.
//!
//! ```text
//! nag explain <rotation.siml>   print the rotation as readable text
//! nag lint <path>...            check addon Lua against the game-API boundary
//! nag --help                    print the usage, including what `lint` skips
//! ```

use std::process::ExitCode;

use nag::explain::explain;
use nag::lua_lint::{SKIPPED_DIRECTORIES, lint_paths};
use nag::siml::parse_document;

/// What a command prints on stdout and whether it passed.
struct Report {
    /// Text for stdout.
    text: String,
    /// False when the command found problems (lint findings).
    passed: bool,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.split_first() {
        Some((command, [path])) if command == "explain" => run_explain(path),
        Some((command, paths)) if command == "lint" && !paths.is_empty() => run_lint(paths),
        Some((command, [])) if ["--help", "-h", "help"].contains(&command.as_str()) => Ok(Report {
            text: usage(),
            passed: true,
        }),
        _ => Err(usage()),
    };
    match result {
        Ok(report) => {
            print!("{}", report.text);
            if report.passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Returns the usage text.
fn usage() -> String {
    format!(
        "usage:
  nag explain <rotation.siml>   print the rotation as readable text
  nag lint <path>...            check Lua against the game-API boundary: secret-capable
                                game APIs only in files marked `-- nag: game-api-boundary`.
                                Directories are searched for *.lua, skipping symbolic links,
                                hidden directories and: {}.
                                File paths are always linted.
                                Prints path:line:col: message per finding; exits 1 on any.
",
        SKIPPED_DIRECTORIES.join(", ")
    )
}

/// Reads and parses a SIML file and returns its explanation.
fn run_explain(path: &str) -> Result<Report, String> {
    let source = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let document = parse_document(&source)
        .map_err(|error| format!("{path}:{}: {}", error.line, error.message))?;
    Ok(Report {
        text: explain(&document),
        passed: true,
    })
}

/// Lints Lua files and directories; one `path:line:col: message` line per
/// finding, nothing when the files are clean.
fn run_lint(paths: &[String]) -> Result<Report, String> {
    let findings = lint_paths(paths).map_err(|error| error.to_string())?;
    let text: String = findings
        .iter()
        .map(|finding| format!("{finding}\n"))
        .collect();
    Ok(Report {
        passed: findings.is_empty(),
        text,
    })
}
