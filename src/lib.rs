//! Parsing utilities for the kum scripting language.

pub mod parser;

pub use parser::{
    Sections, Statement, StatementKind, StatementParseError, line_parser, section_parser,
    statement_parser,
};
