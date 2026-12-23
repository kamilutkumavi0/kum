//! Parsing utilities for the kum scripting language.

pub mod evaluator;
pub mod input;
pub mod parser;
mod quoting;

pub use evaluator::{
    EvaluationError, ExecutionResult, Value, evaluate, run_script, run_script_with_delimiter,
};
pub use input::{InputParseError, InputTable, parse_input, parse_input_with_delimiter};
pub use parser::{
    BinaryOperator, Expression, ExpressionParseError, Sections, Statement, StatementKind,
    StatementParseError, UnaryOperator, expression_parser, line_parser, section_parser,
    statement_parser,
};
