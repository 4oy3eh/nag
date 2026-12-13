//! A first walk over the file that finds table aliases (`local S = C_Spell`)
//! and existence guards (`if C_Spell then`) before the checker runs.

use std::collections::{HashMap, HashSet};

use full_moon::ast::{
    Assignment, BinOp, ElseIf, Expression, If, LocalAssignment, Repeat, UnOp, Var, While,
};
use full_moon::tokenizer::TokenReference;
use full_moon::visitors::Visitor;

use super::chain::{chain_of_expression, token_text, unwrap_parentheses};
use super::secret_apis::is_secret_api_namespace;

/// The global environment table, which can reach every game API by name.
pub(super) const GLOBAL_TABLE: &str = "_G";

/// What the checker needs to know about the whole file.
#[derive(Default)]
pub(super) struct Context {
    /// Alias name to the table it stands for (`_G` or a namespace of a
    /// listed API). Scope is ignored: an alias holds for the whole file,
    /// which can only report more, never less.
    pub(super) aliases: HashMap<String, String>,
    /// Byte offsets of chains used only as a truth test: the condition of
    /// `if`, `elseif`, `while` or `until`, the operand of `not`, or the left
    /// operand of `and`. Their value never flows anywhere.
    pub(super) guards: HashSet<usize>,
}

impl Context {
    /// Returns the table `name` is an alias of, or `name` itself.
    pub(super) fn resolve_alias<'a>(&'a self, name: &'a str) -> &'a str {
        self.aliases.get(name).map_or(name, String::as_str)
    }

    /// Records `name` as an alias when `value` (or an operand of `and`/`or`
    /// in it) names `_G` or a namespace of a listed API.
    fn record_alias(&mut self, name: &TokenReference, value: &Expression) {
        for source in alias_sources(value) {
            if let Some(target) = self.aliased_table(source) {
                self.aliases.insert(token_text(name), target);
            }
        }
    }

    /// Returns `_G` or the namespace `expression` names, if it names one.
    fn aliased_table(&self, expression: &Expression) -> Option<String> {
        let chain = chain_of_expression(expression).filter(|chain| chain.complete)?;
        let (names, _) = strip_global_table(self.resolve_root(&chain.names));
        match names.as_slice() {
            [GLOBAL_TABLE] => Some(GLOBAL_TABLE.to_string()),
            [namespace] if is_secret_api_namespace(namespace) => Some(namespace.to_string()),
            _ => None,
        }
    }

    /// Returns `names` with the root replaced by the table it aliases.
    pub(super) fn resolve_root<'a>(&'a self, names: &'a [String]) -> Vec<&'a str> {
        let mut resolved: Vec<&str> = names.iter().map(String::as_str).collect();
        resolved[0] = self.resolve_alias(resolved[0]);
        resolved
    }

    /// Records `expression` as a guard when it is a variable chain.
    fn record_guard(&mut self, expression: &Expression) {
        if let Some(chain) = chain_of_expression(expression) {
            self.guards.insert(chain.start_offset());
        }
    }
}

/// Drops leading `_G` keys (`_G._G.UnitPower` is `UnitPower`) but keeps a
/// lone `_G`. Returns the rest and whether anything was dropped.
pub(super) fn strip_global_table(mut names: Vec<&str>) -> (Vec<&str>, bool) {
    let mut stripped = false;
    while names.len() > 1 && names[0] == GLOBAL_TABLE {
        names.remove(0);
        stripped = true;
    }
    (names, stripped)
}

/// Returns the expressions whose value `expression` can take: itself, or
/// both operands of `and`/`or`, through parentheses.
fn alias_sources(expression: &Expression) -> Vec<&Expression> {
    match unwrap_parentheses(expression) {
        Expression::BinaryOperator {
            lhs,
            binop: BinOp::And(_) | BinOp::Or(_),
            rhs,
        } => [alias_sources(lhs), alias_sources(rhs)].concat(),
        other => vec![other],
    }
}

impl Visitor for Context {
    fn visit_local_assignment(&mut self, node: &LocalAssignment) {
        for (name, value) in node.names().iter().zip(node.expressions().iter()) {
            self.record_alias(name, value);
        }
    }

    fn visit_assignment(&mut self, node: &Assignment) {
        for (target, value) in node.variables().iter().zip(node.expressions().iter()) {
            if let Var::Name(name) = target {
                self.record_alias(name, value);
            }
        }
    }

    fn visit_if(&mut self, node: &If) {
        self.record_guard(node.condition());
    }

    fn visit_else_if(&mut self, node: &ElseIf) {
        self.record_guard(node.condition());
    }

    fn visit_while(&mut self, node: &While) {
        self.record_guard(node.condition());
    }

    fn visit_repeat(&mut self, node: &Repeat) {
        self.record_guard(node.until());
    }

    fn visit_expression(&mut self, node: &Expression) {
        match node {
            Expression::BinaryOperator {
                lhs,
                binop: BinOp::And(_),
                ..
            } => self.record_guard(lhs),
            Expression::UnaryOperator {
                unop: UnOp::Not(_),
                expression,
            } => self.record_guard(expression),
            _ => {}
        }
    }
}
