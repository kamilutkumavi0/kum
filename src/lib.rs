//! Parsing utilities for the kum scripting language.

pub mod evaluator;
pub mod input;
pub mod parser;

pub use evaluator::{EvaluationError, ExecutionResult, Value, evaluate, run_script};
pub use input::{InputParseError, InputTable, parse_input};
pub use parser::{
    BinaryOperator, Expression, ExpressionParseError, Sections, Statement, StatementKind,
    StatementParseError, UnaryOperator, expression_parser, line_parser, section_parser,
    statement_parser,
};
