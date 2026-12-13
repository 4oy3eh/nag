//! The WoWSims SIML rotation format: parser and syntax tree.
//!
//! Use [`parse_document`] to turn SIML text into a validated [`ast::Document`].

pub mod ast;
mod cursor;
mod document;
mod entry;
mod error;
mod expr;
mod lexer;
mod query;
mod validate;

pub use document::{parse_document, variable_key};
pub use error::ParseError;
