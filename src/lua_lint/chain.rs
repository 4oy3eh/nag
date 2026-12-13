//! Static access chains such as `C_Spell.GetSpellCooldown`, `_G["UnitPower"]`
//! or `(C_Spell).GetSpellCooldown`, read from the full_moon syntax tree.

use full_moon::ast::{Expression, Index, Prefix, Suffix, Var};
use full_moon::tokenizer::{TokenReference, TokenType};

/// The statically known start of an access chain, such as
/// `C_Spell.GetSpellCooldown` in `C_Spell.GetSpellCooldown(id).isActive`.
pub(super) struct Chain<'a> {
    /// Keys from the root on: `["C_Spell", "GetSpellCooldown"]`.
    pub(super) names: Vec<String>,
    /// The root name token; findings point at it.
    pub(super) start: &'a TokenReference,
    /// The chain ends in a call (`f()`, `t.f()`, `t:m()`).
    pub(super) called: bool,
    /// Every suffix was a static key: no call and no computed key follows.
    pub(super) complete: bool,
}

impl Chain<'_> {
    /// The byte offset of the root token, which identifies the chain.
    pub(super) fn start_offset(&self) -> usize {
        self.start.token().start_position().bytes()
    }
}

/// Returns the access chain of a variable.
pub(super) fn chain_of_var(var: &Var) -> Option<Chain<'_>> {
    match var {
        Var::Name(name) => Some(Chain {
            names: vec![token_text(name)],
            start: name,
            called: false,
            complete: true,
        }),
        Var::Expression(expression) => chain_of(expression.prefix(), expression.suffixes()),
        _ => None,
    }
}

/// Returns the access chain of an expression that is a variable, possibly in
/// parentheses: `C_Spell`, `(_G)`, `(_G.C_Spell)`.
pub(super) fn chain_of_expression(expression: &Expression) -> Option<Chain<'_>> {
    match unwrap_parentheses(expression) {
        Expression::Var(var) => chain_of_var(var),
        _ => None,
    }
}

/// Returns the expression inside any number of parentheses.
pub(super) fn unwrap_parentheses(mut expression: &Expression) -> &Expression {
    while let Expression::Parentheses {
        expression: inner, ..
    } = expression
    {
        expression = inner;
    }
    expression
}

/// Returns the static access chain of a prefix and its suffixes. It stops at
/// the first call or at the first key that is not a name or string literal.
/// A parenthesised prefix continues the chain inside it: `(C_Spell).X` is
/// `C_Spell.X`.
pub(super) fn chain_of<'a>(
    prefix: &'a Prefix,
    suffixes: impl Iterator<Item = &'a Suffix>,
) -> Option<Chain<'a>> {
    let mut chain = match prefix {
        Prefix::Name(start) => Chain {
            names: vec![token_text(start)],
            start,
            called: false,
            complete: true,
        },
        Prefix::Expression(expression) => {
            chain_of_expression(expression).filter(|inner| inner.complete)?
        }
        _ => return None,
    };
    for suffix in suffixes {
        let key = match suffix {
            Suffix::Index(index) => static_key(index),
            _ => None,
        };
        if let Some(key) = key {
            chain.names.push(key);
            continue;
        }
        chain.called = matches!(suffix, Suffix::Call(_));
        chain.complete = false;
        break;
    }
    Some(chain)
}

/// Returns the key of `.name` or `["name"]`, or `None` for a computed key.
fn static_key(index: &Index) -> Option<String> {
    match index {
        Index::Dot { name, .. } => Some(token_text(name)),
        Index::Brackets { expression, .. } => match unwrap_parentheses(expression) {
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
pub(super) fn token_text(token: &TokenReference) -> String {
    token.token().to_string()
}
