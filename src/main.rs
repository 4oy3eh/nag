//! Command-line entry point of the `nag` build tool.
//!
//! ```text
//! nag explain <rotation.siml>   print the rotation as readable text
//! ```

use std::process::ExitCode;

use nag::explain::explain;
use nag::siml::parse_document;

const USAGE: &str = "usage: nag explain <rotation.siml>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.as_slice() {
        [command, path] if command == "explain" => run_explain(path),
        _ => Err(USAGE.to_string()),
    };
    match result {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Reads and parses a SIML file and returns its explanation.
fn run_explain(path: &str) -> Result<String, String> {
    let source = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let document = parse_document(&source)
        .map_err(|error| format!("{path}:{}: {}", error.line, error.message))?;
    Ok(explain(&document))
}
