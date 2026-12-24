use std::collections::HashMap;

use crate::{
    input::{InputParseError, parse_input, parse_input_with_delimiter},
    parser::{
        BinaryOperator, Expression, ExpressionParseError, StatementKind, StatementParseError,
        UnaryOperator, expression_parser, section_parser, statement_parser,
    },
    quoting::is_escaped_at,
};

/// A runtime value produced by expression evaluation.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    String(String),
    Boolean(bool),
    Row(Vec<Value>),
    Null,
}

impl std::fmt::Display for Value {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Number(number) => write!(formatter, "{number}"),
            Self::String(string) => formatter.write_str(string),
            Self::Boolean(boolean) => write!(formatter, "{boolean}"),
            Self::Row(fields) => {
                for (index, field) in fields.iter().enumerate() {
                    if index > 0 {
                        formatter.write_str(" ")?;
                    }
                    write!(formatter, "{field}")?;
                }
                Ok(())
            }
            Self::Null => Ok(()),
        }
    }
}

/// Errors returned while evaluating expressions or executing a script.
#[derive(Debug, Clone, PartialEq)]
pub enum EvaluationError {
    Parse(ExpressionParseError),
    Input(InputParseError),
    Statement(StatementParseError),
    TypeMismatch,
    DivisionByZero,
    ModuloByZero,
    InvalidAssignment,
    UnsupportedCommand(String),
}

impl std::fmt::Display for EvaluationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(error) => write!(formatter, "expression error: {error}"),
            Self::Input(error) => write!(formatter, "input error: {error}"),
            Self::Statement(error) => write!(formatter, "statement error: {error}"),
            Self::TypeMismatch => formatter.write_str("type mismatch"),
            Self::DivisionByZero => formatter.write_str("division by zero"),
            Self::ModuloByZero => formatter.write_str("modulo by zero"),
            Self::InvalidAssignment => formatter.write_str("invalid assignment target"),
            Self::UnsupportedCommand(command) => {
                write!(formatter, "unsupported command: {command}")
            }
        }
    }
}

impl std::error::Error for EvaluationError {}

/// The output captured from a script's `$print` calls.
#[derive(Debug, Clone, PartialEq)]
pub struct ExecutionResult {
    pub output: Vec<String>,
}

/// Evaluates an expression against one row of input fields.
pub fn evaluate(source: &str, row: &[String]) -> Result<Value, EvaluationError> {
    let expression = expression_parser(source).map_err(EvaluationError::Parse)?;
    let values = row
        .iter()
        .map(|field| value_from_input(field))
        .collect::<Vec<_>>();
    evaluate_tree(&expression, &values, &HashMap::new())
}

/// Executes a script for an input table and returns its printed output.
///
/// The begin stage runs once, the loop stage runs once per input row, and the
/// end stage runs once after all rows. Supported statements are assignments,
/// conditionals, and `$print expression`.
pub fn run_script(script: &str, input: &str) -> Result<ExecutionResult, EvaluationError> {
    run_script_with_input_table(script, parse_input(input).map_err(EvaluationError::Input)?)
}

/// Executes a script using rows parsed with the supplied field delimiter.
pub fn run_script_with_delimiter(
    script: &str,
    input: &str,
    delimiter: char,
) -> Result<ExecutionResult, EvaluationError> {
    let table = parse_input_with_delimiter(input, delimiter).map_err(EvaluationError::Input)?;
    run_script_with_input_table(script, table)
}

fn run_script_with_input_table(
    script: &str,
    table: crate::input::InputTable,
) -> Result<ExecutionResult, EvaluationError> {
    let sections = section_parser(script);
    let mut interpreter = Interpreter {
        variables: HashMap::new(),
        output: Vec::new(),
        pending_line: None,
    };
    let empty_row = Vec::new();

    if let Some(begin) = sections.begin {
        interpreter.start_output_line();
        for line in &begin {
            interpreter.execute_line(line, &empty_row)?;
        }
        interpreter.finish_output_line();
    }
    for row in &table.rows {
        interpreter.start_output_line();
        let values = row
            .iter()
            .map(|field| value_from_input(field))
            .collect::<Vec<_>>();
        for line in &sections.loop_ {
            interpreter.execute_line(line, &values)?;
        }
        interpreter.finish_output_line();
    }
    if let Some(end) = sections.end {
        interpreter.start_output_line();
        for line in &end {
            interpreter.execute_line(line, &empty_row)?;
        }
        interpreter.finish_output_line();
    }

    Ok(ExecutionResult {
        output: interpreter.output,
    })
}

struct Interpreter {
    variables: HashMap<String, Value>,
    output: Vec<String>,
    pending_line: Option<String>,
}

impl Interpreter {
    fn start_output_line(&mut self) {
        debug_assert!(self.pending_line.is_none());
        self.pending_line = None;
    }

    fn finish_output_line(&mut self) {
        if let Some(line) = self.pending_line.take() {
            self.output.push(line);
        }
    }

    fn execute_line(&mut self, line: &str, row: &[Value]) -> Result<(), EvaluationError> {
        match statement_parser(line) {
            Ok(statement) => {
                let condition = evaluate_tree(
                    &expression_parser(&statement.condition).map_err(EvaluationError::Parse)?,
                    row,
                    &self.variables,
                )?;
                let condition = as_boolean(condition)?;
                let run_then = match statement.kind {
                    StatementKind::If => condition,
                    StatementKind::NotIf => !condition,
                };
                let branch = if run_then {
                    &statement.then_branch
                } else if let Some(else_branch) = &statement.else_branch {
                    else_branch
                } else {
                    return Ok(());
                };
                for branch_line in branch {
                    self.execute_line(branch_line, row)?;
                }
                Ok(())
            }
            Err(StatementParseError::MissingConditionalOperator) => self.execute_command(line, row),
            Err(error) => Err(EvaluationError::Statement(error)),
        }
    }

    fn execute_command(&mut self, line: &str, row: &[Value]) -> Result<(), EvaluationError> {
        if let Some(expression) = line.strip_prefix("$print")
            && (expression.is_empty()
                || expression.chars().next().is_some_and(char::is_whitespace)
                || expression.starts_with('('))
        {
            let expression = expression.trim();
            let expression = if expression.starts_with('(') && expression.ends_with(')') {
                &expression[1..expression.len() - 1]
            } else {
                expression
            };
            let value = self.evaluate_source(expression, row)?;
            self.pending_line
                .get_or_insert_with(String::new)
                .push_str(&value.to_string());
            return Ok(());
        }

        if let Some(index) = assignment_index(line) {
            let name = line[..index].trim();
            if !valid_identifier(name) {
                return Err(EvaluationError::InvalidAssignment);
            }
            let value = self.evaluate_source(line[index + 1..].trim(), row)?;
            self.variables.insert(name.to_owned(), value);
            return Ok(());
        }

        Err(EvaluationError::UnsupportedCommand(line.to_owned()))
    }

    fn evaluate_source(&self, source: &str, row: &[Value]) -> Result<Value, EvaluationError> {
        let expression = expression_parser(source).map_err(EvaluationError::Parse)?;
        evaluate_tree(&expression, row, &self.variables)
    }
}

fn assignment_index(source: &str) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut cursor = 0;
    let mut quote = None;
    while cursor < bytes.len() {
        if let Some(quote_character) = quote {
            if bytes[cursor] == quote_character && !is_escaped_at(source, cursor) {
                quote = None;
            }
            cursor += 1;
            continue;
        }
        if bytes[cursor] == b'\'' || bytes[cursor] == b'"' {
            quote = Some(bytes[cursor]);
            cursor += 1;
            continue;
        }
        if quote.is_none()
            && bytes[cursor] == b'='
            && bytes.get(cursor.wrapping_sub(1)) != Some(&b'=')
            && bytes.get(cursor + 1) != Some(&b'=')
        {
            return Some(cursor);
        }
        cursor += 1;
    }
    None
}

fn valid_identifier(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first == '_' || first.is_alphabetic())
        && characters.all(|character| character == '_' || character.is_alphanumeric())
}

fn value_from_input(field: &str) -> Value {
    if field == "true" {
        Value::Boolean(true)
    } else if field == "false" {
        Value::Boolean(false)
    } else if let Ok(number) = field.parse::<f64>() {
        Value::Number(number)
    } else {
        Value::String(field.to_owned())
    }
}

fn evaluate_tree(
    expression: &Expression,
    row: &[Value],
    variables: &HashMap<String, Value>,
) -> Result<Value, EvaluationError> {
    match expression {
        Expression::Number(number) => number
            .parse::<f64>()
            .map(Value::Number)
            .map_err(|_| EvaluationError::TypeMismatch),
        Expression::String(string) => Ok(Value::String(string.clone())),
        Expression::Boolean(boolean) => Ok(Value::Boolean(*boolean)),
        Expression::Identifier(identifier) => {
            Ok(variables.get(identifier).cloned().unwrap_or(Value::Null))
        }
        Expression::Column(column) => Ok(row.get(*column).cloned().unwrap_or(Value::Null)),
        Expression::FieldAccess { target, column } => {
            let target = evaluate_tree(target, row, variables)?;
            match target {
                Value::Row(fields) => Ok(fields.get(*column).cloned().unwrap_or(Value::Null)),
                _ => Ok(Value::Null),
            }
        }
        Expression::Call {
            function,
            arguments,
        } => {
            let argument = evaluate_tree(&arguments[0], row, variables)?;
            evaluate_function(function, argument)
        }
        Expression::Row => Ok(Value::Row(row.to_vec())),
        Expression::Unary { operator, operand } => {
            let operand = evaluate_tree(operand, row, variables)?;
            match (operator, operand) {
                (UnaryOperator::Not, Value::Boolean(value)) => Ok(Value::Boolean(!value)),
                (UnaryOperator::Negate, Value::Number(value)) => Ok(Value::Number(-value)),
                (UnaryOperator::Positive, Value::Number(value)) => Ok(Value::Number(value)),
                _ => Err(EvaluationError::TypeMismatch),
            }
        }
        Expression::Binary {
            operator: BinaryOperator::And,
            left,
            right,
        } => {
            let left = as_boolean(evaluate_tree(left, row, variables)?)?;
            if !left {
                return Ok(Value::Boolean(false));
            }
            Ok(Value::Boolean(as_boolean(evaluate_tree(
                right, row, variables,
            )?)?))
        }
        Expression::Binary {
            operator: BinaryOperator::Or,
            left,
            right,
        } => {
            let left = as_boolean(evaluate_tree(left, row, variables)?)?;
            if left {
                return Ok(Value::Boolean(true));
            }
            Ok(Value::Boolean(as_boolean(evaluate_tree(
                right, row, variables,
            )?)?))
        }
        Expression::Binary {
            operator,
            left,
            right,
        } => {
            let left = evaluate_tree(left, row, variables)?;
            let right = evaluate_tree(right, row, variables)?;
            evaluate_binary(*operator, left, right)
        }
    }
}

fn evaluate_function(function: &str, value: Value) -> Result<Value, EvaluationError> {
    let value = match function {
        "$len" => match value {
            Value::String(text) => Value::Number(text.chars().count() as f64),
            Value::Null => Value::Null,
            _ => return Err(EvaluationError::TypeMismatch),
        },
        "$upper" => match value {
            Value::String(text) => Value::String(text.to_uppercase()),
            Value::Null => Value::Null,
            _ => return Err(EvaluationError::TypeMismatch),
        },
        "$lower" => match value {
            Value::String(text) => Value::String(text.to_lowercase()),
            Value::Null => Value::Null,
            _ => return Err(EvaluationError::TypeMismatch),
        },
        "$red" => ansi_value(value, "31", "39"),
        "$green" => ansi_value(value, "32", "39"),
        "$yellow" => ansi_value(value, "33", "39"),
        "$blue" => ansi_value(value, "34", "39"),
        "$magenta" => ansi_value(value, "35", "39"),
        "$cyan" => ansi_value(value, "36", "39"),
        "$white" => ansi_value(value, "37", "39"),
        "$black" => ansi_value(value, "30", "39"),
        "$bold" => ansi_value(value, "1", "22"),
        "$dim" => ansi_value(value, "2", "22"),
        "$italic" => ansi_value(value, "3", "23"),
        "$underline" => ansi_value(value, "4", "24"),
        _ => return Err(EvaluationError::TypeMismatch),
    };
    Ok(value)
}

fn ansi_value(value: Value, start: &str, reset: &str) -> Value {
    if value == Value::Null {
        return Value::String(String::new());
    }
    Value::String(format!("\x1b[{start}m{value}\x1b[{reset}m"))
}

fn evaluate_binary(
    operator: BinaryOperator,
    left: Value,
    right: Value,
) -> Result<Value, EvaluationError> {
    use BinaryOperator as Op;
    match (operator, left, right) {
        (
            Op::GreaterThan | Op::GreaterThanOrEqual | Op::LessThan | Op::LessThanOrEqual,
            Value::Null,
            _,
        )
        | (
            Op::GreaterThan | Op::GreaterThanOrEqual | Op::LessThan | Op::LessThanOrEqual,
            _,
            Value::Null,
        ) => Ok(Value::Boolean(false)),
        (Op::Add, Value::Number(left), Value::Number(right)) => Ok(Value::Number(left + right)),
        (Op::Subtract, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Number(left - right))
        }
        (Op::Multiply, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Number(left * right))
        }
        (Op::Divide, Value::Number(_), Value::Number(0.0)) => Err(EvaluationError::DivisionByZero),
        (Op::Divide, Value::Number(left), Value::Number(right)) => Ok(Value::Number(left / right)),
        (Op::Modulo, Value::Number(_), Value::Number(0.0)) => Err(EvaluationError::ModuloByZero),
        (Op::Modulo, Value::Number(left), Value::Number(right)) => Ok(Value::Number(left % right)),
        (Op::GreaterThan, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Boolean(left > right))
        }
        (Op::GreaterThanOrEqual, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Boolean(left >= right))
        }
        (Op::LessThan, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Boolean(left < right))
        }
        (Op::LessThanOrEqual, Value::Number(left), Value::Number(right)) => {
            Ok(Value::Boolean(left <= right))
        }
        (Op::Equal, left, right) => Ok(Value::Boolean(left == right)),
        (Op::NotEqual, left, right) => Ok(Value::Boolean(left != right)),
        (Op::Contains, left, right) => compare_containment(left, right, false),
        (Op::DoesNotContain, left, right) => compare_containment(left, right, true),
        _ => Err(EvaluationError::TypeMismatch),
    }
}

fn compare_containment(left: Value, right: Value, negate: bool) -> Result<Value, EvaluationError> {
    let (Some(left), Some(right)) = (textual_value(left), textual_value(right)) else {
        return Err(EvaluationError::TypeMismatch);
    };
    Ok(Value::Boolean(left.contains(&right) != negate))
}

fn textual_value(value: Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value),
        Value::Number(value) => Some(value.to_string()),
        Value::Boolean(value) => Some(value.to_string()),
        Value::Row(_) | Value::Null => None,
    }
}

fn as_boolean(value: Value) -> Result<bool, EvaluationError> {
    match value {
        Value::Boolean(value) => Ok(value),
        _ => Err(EvaluationError::TypeMismatch),
    }
}
