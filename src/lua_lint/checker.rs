//! Walks a parsed Lua file and reports every reference to a secret-capable
//! game API: calls, plain references, aliases and `_G` access.

use std::collections::HashMap;

use full_moon::ast::{
    Assignment, Ast, Expression, FunctionCall, Index, LocalAssignment, Prefix, Suffix, Var,
};
use full_moon::tokenizer::{TokenReference, TokenType};
use full_moon::visitors::Visitor;

use super::Finding;
use super::secret_apis::{is_secret_api, is_secret_api_namespace};

/// The global environment table, which can reach every game API by name.
const GLOBAL_TABLE: &str = "_G";

/// The statically known start of an access chain, such as
/// `C_Spell.GetSpellCooldown` in `C_Spell.GetSpellCooldown(id).isActive`.
struct Chain<'a> {
    /// Keys from the root on: `["C_Spell", "GetSpellCooldown"]`.
    names: Vec<String>,
    /// The token the chain starts with; findings point at it.
    start: &'a TokenReference,
    /// How many keys precede the first call, if the chain is called.
    call_after: Option<usize>,
}

/// A chain that names a listed API, after aliases and `_G` are resolved.
struct ApiUse {
    /// The listed name, such as `C_Spell.GetSpellCooldown`.
    api: String,
    /// The local or global name the chain used for the root table, if any.
    alias: Option<String>,
    /// The chain went through `_G`.
    via_global_table: bool,
    /// The API itself is called right away.
    called: bool,
}

/// Returns the findings for every listed API that `ast` references.
pub(super) fn check(label: &str, ast: &Ast) -> Vec<Finding> {
    let mut collector = AliasCollector::default();
    collector.visit_ast(ast);
    let mut checker = Checker {
        label,
        aliases: collector.aliases,
        findings: Vec::new(),
    };
    checker.visit_ast(ast);
    checker.findings
}

/// Records names bound to `_G` or to a namespace of a listed API, such as
/// `local Spell = C_Spell`. Scope is ignored: an alias holds for the whole
/// file, which can only report more, never less.
#[derive(Default)]
struct AliasCollector {
    /// Alias name to the table it stands for (`_G` or a namespace).
    aliases: HashMap<String, String>,
}

impl AliasCollector {
    /// Records `name` as an alias when `value` names an aliasable table.
    fn record(&mut self, name: &TokenReference, value: &Expression) {
        let Expression::Var(var) = value else {
            return;
        };
        let Some(chain) = chain_of_var(var) else {
            return;
        };
        if let Some(target) = aliased_table(&chain.names, &self.aliases) {
            self.aliases.insert(token_text(name), target);
        }
    }
}

impl Visitor for AliasCollector {
    fn visit_local_assignment(&mut self, node: &LocalAssignment) {
        for (name, value) in node.names().iter().zip(node.expressions().iter()) {
            self.record(name, value);
        }
    }

    fn visit_assignment(&mut self, node: &Assignment) {
        for (target, value) in node.variables().iter().zip(node.expressions().iter()) {
            if let Var::Name(name) = target {
                self.record(name, value);
            }
        }
    }
}

/// Returns the table a chain stands for when it is `_G`, a namespace of a
/// listed API, an alias of either, or `_G.Namespace`.
fn aliased_table(names: &[String], aliases: &HashMap<String, String>) -> Option<String> {
    let root = resolve_alias(&names[0], aliases);
    match (root, &names[1..]) {
        (GLOBAL_TABLE, []) => Some(GLOBAL_TABLE.to_string()),
        (GLOBAL_TABLE, [namespace]) if is_secret_api_namespace(namespace) => {
            Some(namespace.clone())
        }
        (namespace, []) if is_secret_api_namespace(namespace) => Some(namespace.to_string()),
        _ => None,
    }
}

/// Returns the table `name` is an alias of, or `name` itself.
fn resolve_alias<'a>(name: &'a str, aliases: &'a HashMap<String, String>) -> &'a str {
    aliases.get(name).map_or(name, String::as_str)
}

/// Reports listed APIs reached through variables and function calls.
struct Checker<'a> {
    /// The file label findings carry.
    label: &'a str,
    /// Aliases found by [`AliasCollector`].
    aliases: HashMap<String, String>,
    /// Findings so far, in source order.
    findings: Vec<Finding>,
}

impl Checker<'_> {
    /// Adds a finding when `chain` names a listed API.
    fn check_chain(&mut self, chain: &Chain) {
        let Some(api_use) = self.resolve(chain) else {
            return;
        };
        let position = chain.start.token().start_position();
        self.findings.push(Finding {
            label: self.label.to_string(),
            line: position.line(),
            column: position.character(),
            message: describe(&api_use),
        });
    }

    /// Resolves aliases and `_G` in `chain` and returns the listed API it
    /// names, if any. Only the first one or two keys can name an API.
    fn resolve(&self, chain: &Chain) -> Option<ApiUse> {
        let written_root = chain.names[0].as_str();
        let root = resolve_alias(written_root, &self.aliases);
        let alias = (root != written_root).then(|| written_root.to_string());
        let mut names: Vec<&str> = chain.names.iter().map(String::as_str).collect();
        names[0] = root;
        let via_global_table = root == GLOBAL_TABLE;
        let skipped = usize::from(via_global_table);
        let names = &names[skipped..];
        let first = *names.first()?;
        let (api, depth) = if is_secret_api(first) {
            (first.to_string(), 1)
        } else {
            let qualified = format!("{first}.{}", names.get(1)?);
            if !is_secret_api(&qualified) {
                return None;
            }
            (qualified, 2)
        };
        Some(ApiUse {
            api,
            alias,
            via_global_table,
            called: chain.call_after == Some(skipped + depth),
        })
    }
}

impl Visitor for Checker<'_> {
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

/// Returns the finding message for one use of a listed API.
fn describe(api_use: &ApiUse) -> String {
    let access = if api_use.via_global_table {
        "_G access to"
    } else if api_use.called {
        "call to"
    } else {
        "reference to"
    };
    let alias = api_use
        .alias
        .as_ref()
        .map(|alias| format!(" through alias `{alias}`"))
        .unwrap_or_default();
    format!(
        "{access} secret-capable game API `{}`{alias} outside a game-API boundary file \
         (only files marked `{}` may use it)",
        api_use.api,
        super::BOUNDARY_MARKER,
    )
}

/// Returns the access chain of a variable.
fn chain_of_var(var: &Var) -> Option<Chain<'_>> {
    match var {
        Var::Name(name) => Some(Chain {
            names: vec![token_text(name)],
            start: name,
            call_after: None,
        }),
        Var::Expression(expression) => chain_of(expression.prefix(), expression.suffixes()),
        _ => None,
    }
}

/// Returns the static access chain of a prefix and its suffixes. It stops at
/// the first call or at the first key that is not a name or string literal.
/// A prefix in parentheses has no chain; its inner expression is visited on
/// its own.
fn chain_of<'a>(
    prefix: &'a Prefix,
    suffixes: impl Iterator<Item = &'a Suffix>,
) -> Option<Chain<'a>> {
    let Prefix::Name(start) = prefix else {
        return None;
    };
    let mut names = vec![token_text(start)];
    let mut call_after = None;
    for suffix in suffixes {
        match suffix {
            Suffix::Index(index) => match static_key(index) {
                Some(key) => names.push(key),
                None => break,
            },
            Suffix::Call(_) => {
                call_after = Some(names.len());
                break;
            }
            _ => break,
        }
    }
    Some(Chain {
        names,
        start,
        call_after,
    })
}

/// Returns the key of `.name` or `["name"]`, or `None` for a computed key.
fn static_key(index: &Index) -> Option<String> {
    match index {
        Index::Dot { name, .. } => Some(token_text(name)),
        Index::Brackets { expression, .. } => match expression.as_ref() {
            Expression::String(token) => match token.token().token_type() {
                TokenType::StringLiteral { literal, .. } => Some(literal.to_string()),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

/// Returns the source text of a token without its surrounding trivia.
fn token_text(token: &TokenReference) -> String {
    token.token().to_string()
}
