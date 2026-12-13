//! Walks a parsed Lua file and reports every use of a secret-capable game
//! API (calls, references, aliases, `_G` access) and every escape route
//! around the boundary (`getfenv`/`setfenv`, `_G` or a namespace of a listed
//! API used as a value).

use std::collections::HashSet;

use full_moon::ast::{Assignment, Ast, FunctionCall, Var};
use full_moon::visitors::Visitor;

use super::chain::{Chain, chain_of, chain_of_var, token_text};
use super::prepass::{Context, GLOBAL_TABLE, strip_global_table};
use super::secret_apis::{is_secret_api, is_secret_api_namespace};
use super::{BOUNDARY_MARKER, Finding};

/// Functions that hand out the global environment table.
const ENVIRONMENT_FUNCTIONS: &[&str] = &["getfenv", "setfenv"];

/// What a chain does that the boundary forbids.
enum Violation {
    /// Uses a listed API, such as `C_Spell.GetSpellCooldown`.
    Api {
        /// The listed name.
        api: String,
        /// The API itself is called right away.
        called: bool,
    },
    /// Uses `_G` other than as `_G.Name` or `_G["Name"]`.
    GlobalTableValue,
    /// Uses a namespace of a listed API other than as `Namespace.Field`.
    NamespaceValue(String),
    /// Uses `getfenv` or `setfenv`.
    Environment(String),
}

/// One violation and how the chain spelled it.
struct Use {
    /// What the chain does.
    violation: Violation,
    /// The local or global name the chain used for the root table, if any.
    alias: Option<String>,
    /// The chain went through `_G`.
    via_global_table: bool,
}

/// Returns the findings for every boundary violation in `ast`.
pub(super) fn check(label: &str, ast: &Ast) -> Vec<Finding> {
    let mut context = Context::default();
    context.visit_ast(ast);
    let mut checker = Checker {
        label,
        context,
        seen: HashSet::new(),
        findings: Vec::new(),
    };
    checker.visit_ast(ast);
    checker.findings
}

/// Reports violations reached through variables and function calls.
struct Checker<'a> {
    /// The file label findings carry.
    label: &'a str,
    /// Aliases and guards found by the first walk.
    context: Context,
    /// Byte offsets of chains already checked. `(C_Spell).X` is checked as
    /// a whole first; the inner `C_Spell` is then skipped.
    seen: HashSet<usize>,
    /// Findings so far, in source order.
    findings: Vec<Finding>,
}

impl Checker<'_> {
    /// Adds a finding when `chain` violates the boundary.
    fn check_chain(&mut self, chain: &Chain) {
        if !self.seen.insert(chain.start_offset()) {
            return;
        }
        let Some(found) = self.classify(chain) else {
            return;
        };
        let is_guard = chain.complete && self.context.guards.contains(&chain.start_offset());
        if is_guard && matches!(found.violation, Violation::NamespaceValue(_)) {
            return;
        }
        let position = chain.start.token().start_position();
        self.findings.push(Finding {
            label: self.label.to_string(),
            line: position.line(),
            column: position.character(),
            message: describe(&found),
        });
    }

    /// Resolves aliases and `_G` in `chain` and returns what it does that
    /// the boundary forbids, if anything.
    fn classify(&self, chain: &Chain) -> Option<Use> {
        let written_root = chain.names[0].as_str();
        let resolved = self.context.resolve_root(&chain.names);
        let alias = (resolved[0] != written_root).then(|| written_root.to_string());
        let (names, via_global_table) = strip_global_table(resolved);
        let violation = classify_names(&names, chain.called)?;
        Some(Use {
            violation,
            alias,
            via_global_table,
        })
    }
}

/// Classifies resolved chain keys; `called` says the chain ends in a call.
fn classify_names(names: &[&str], called: bool) -> Option<Violation> {
    let first = names[0];
    let ends_at = |depth: usize| called && depth == names.len();
    if first == GLOBAL_TABLE {
        return Some(Violation::GlobalTableValue);
    }
    if ENVIRONMENT_FUNCTIONS.contains(&first) {
        return Some(Violation::Environment(first.to_string()));
    }
    if is_secret_api(first) {
        return Some(Violation::Api {
            api: first.to_string(),
            called: ends_at(1),
        });
    }
    if !is_secret_api_namespace(first) {
        return None;
    }
    let Some(field) = names.get(1) else {
        return Some(Violation::NamespaceValue(first.to_string()));
    };
    let api = format!("{first}.{field}");
    is_secret_api(&api).then(|| Violation::Api {
        called: ends_at(2),
        api,
    })
}

impl Visitor for Checker<'_> {
    /// Assigning to an alias (`Auras = _G.C_UnitAuras`) is not a use of the
    /// table it aliases; the value assigned is checked on its own.
    fn visit_assignment(&mut self, node: &Assignment) {
        for target in node.variables() {
            if let Var::Name(name) = target
                && self.context.aliases.contains_key(&token_text(name))
            {
                self.seen.insert(name.token().start_position().bytes());
            }
        }
    }

    fn visit_var(&mut self, node: &Var) {
        if let Some(chain) = chain_of_var(node) {
            self.check_chain(&chain);
        }
    }

    fn visit_function_call(&mut self, node: &FunctionCall) {
        if let Some(chain) = chain_of(node.prefix(), node.suffixes()) {
            self.check_chain(&chain);
        }
    }
}

/// Returns the finding message for one violation.
fn describe(found: &Use) -> String {
    let alias = found
        .alias
        .as_ref()
        .map(|alias| format!(" through alias `{alias}`"))
        .unwrap_or_default();
    let escape = "is an escape route around the game-API boundary";
    let only = format!("(only files marked `{BOUNDARY_MARKER}` may do this)");
    match &found.violation {
        Violation::Api { api, called } => {
            let access = if found.via_global_table {
                "_G access to"
            } else if *called {
                "call to"
            } else {
                "reference to"
            };
            format!(
                "{access} secret-capable game API `{api}`{alias} outside a game-API boundary \
                 file (only files marked `{BOUNDARY_MARKER}` may use it)"
            )
        }
        Violation::GlobalTableValue => format!(
            "`_G`{alias} used as a value (passed, stored, called or indexed with a computed \
             key) {escape}: it reaches every game API; use only `_G.Name` or `_G[\"Name\"]` {only}"
        ),
        Violation::NamespaceValue(namespace) => format!(
            "namespace `{namespace}`{alias} used as a value {escape}: it holds secret-capable \
             functions; use only `{namespace}.Field` {only}"
        ),
        Violation::Environment(function) => format!(
            "`{function}`{alias} {escape}: it reaches the global environment, and with it \
             every game API {only}"
        ),
    }
}
