//! Command-line entry point of the `nag` build tool.
//!
//! ```text
//! nag explain <rotation.siml>   print the rotation as readable text
//! nag lint <path>...            check addon Lua against the game-API boundary
//! ```

use std::process::ExitCode;

use nag::explain::explain;
use nag::lua_lint::lint_paths;
use nag::siml::parse_document;

const USAGE: &str = "usage: nag explain <rotation.siml> | nag lint <path>...";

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
        _ => Err(USAGE.to_string()),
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
