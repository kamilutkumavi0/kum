use super::line_parser;
use crate::quoting::is_escaped_at;

/// The direction in which a conditional statement evaluates its first block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementKind {
    /// Runs the first block when the condition is true.
    If,
    /// Runs the first block when the condition is false.
    NotIf,
}

/// A parsed conditional statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Statement {
    pub kind: StatementKind,
    /// The condition expression, preserved for the expression parser/evaluator.
    pub condition: String,
    /// Statements in the conditional block (`->`, `?->`, or `!->`).
    pub then_branch: Vec<String>,
    /// Statements in the optional `->` block.
    pub else_branch: Option<Vec<String>>,
}

/// Errors returned when a conditional statement does not match the supported syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatementParseError {
    MissingConditionalOperator,
    EmptyCondition,
    ExpectedBlock { position: usize },
    UnterminatedString { position: usize },
    UnclosedBlock { position: usize },
    UnexpectedTrailingInput { position: usize },
}

impl std::fmt::Display for StatementParseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingConditionalOperator => formatter.write_str("missing conditional operator"),
            Self::EmptyCondition => formatter.write_str("conditional has an empty condition"),
            Self::ExpectedBlock { position } => {
                write!(
                    formatter,
                    "expected a block starting at character {position}"
                )
            }
            Self::UnterminatedString { position } => {
                write!(
                    formatter,
                    "unterminated string starting at character {position}"
                )
            }
            Self::UnclosedBlock { position } => {
                write!(formatter, "unclosed block starting at character {position}")
            }
            Self::UnexpectedTrailingInput { position } => {
                write!(
                    formatter,
                    "unexpected trailing input at character {position}"
                )
            }
        }
    }
}

impl std::error::Error for StatementParseError {}

/// Parses one conditional statement.
///
/// Supported forms include `condition -> { process }` and
/// `condition ?-> { process } !-> { otherwise }`. `->` and `?->` run their
/// first block when the condition is true; `!->` runs it when the condition is
/// false. An optional `!->` or `->` block after a true conditional is the
/// false branch. Expressions are preserved as text.
pub fn statement_parser(source: &str) -> Result<Statement, StatementParseError> {
    let Some((operator_index, operator_len, kind)) = find_conditional_operator(source)? else {
        return Err(StatementParseError::MissingConditionalOperator);
    };
    let condition = source[..operator_index].trim();
    if condition.is_empty() {
        return Err(StatementParseError::EmptyCondition);
    }

    let mut cursor = operator_index + operator_len;
    let then_branch = parse_block(source, &mut cursor)?;
    skip_whitespace(source, &mut cursor);

    let else_branch = if source[cursor..].starts_with("!->") {
        cursor += 3;
        Some(parse_block(source, &mut cursor)?)
    } else if source[cursor..].starts_with("->") {
        cursor += 2;
        Some(parse_block(source, &mut cursor)?)
    } else {
        None
    };

    skip_whitespace(source, &mut cursor);
    if cursor != source.len() {
        return Err(StatementParseError::UnexpectedTrailingInput {
            position: character_position(source, cursor),
        });
    }

    Ok(Statement {
        kind,
        condition: condition.to_owned(),
        then_branch,
        else_branch,
    })
}

fn find_conditional_operator(
    source: &str,
) -> Result<Option<(usize, usize, StatementKind)>, StatementParseError> {
    let bytes = source.as_bytes();
    let mut index = 0;
    let mut quote = None;
    let mut quote_start = None;

    while index < bytes.len() {
        if let Some(quote_character) = quote {
            if bytes[index] == quote_character && !is_escaped_at(source, index) {
                quote = None;
                quote_start = None;
            }
            index += 1;
            continue;
        }
        if bytes[index] == b'\'' || bytes[index] == b'"' {
            quote = Some(bytes[index]);
            quote_start = Some(index);
            index += 1;
            continue;
        }
        if bytes[index..].starts_with(b"!?->") {
            index += 4;
            continue;
        }
        if bytes[index..].starts_with(b"!->") {
            return Ok(Some((index, 3, StatementKind::NotIf)));
        }
        if bytes[index..].starts_with(b"?->") {
            return Ok(Some((index, 3, StatementKind::If)));
        }
        if bytes[index..].starts_with(b"->") {
            return Ok(Some((index, 2, StatementKind::If)));
        }
        index += 1;
    }

    if let Some(quote_start) = quote_start {
        return Err(StatementParseError::UnterminatedString {
            position: character_position(source, quote_start),
        });
    }
    Ok(None)
}

fn parse_block(source: &str, cursor: &mut usize) -> Result<Vec<String>, StatementParseError> {
    skip_whitespace(source, cursor);
    if !source[*cursor..].starts_with('{') {
        return Err(StatementParseError::ExpectedBlock {
            position: character_position(source, *cursor),
        });
    }

    let opening_position = character_position(source, *cursor);
    let block_start = *cursor + 1;
    let mut depth = 1usize;
    let mut quote = None;
    let mut quote_start = None;
    let mut index = block_start;
    let bytes = source.as_bytes();

    while index < bytes.len() {
        match bytes[index] {
            b'\'' | b'"' if quote.is_none() => {
                quote = Some(bytes[index]);
                quote_start = Some(index);
            }
            character if quote == Some(character) && !is_escaped_at(source, index) => {
                quote = None;
                quote_start = None;
            }
            b'{' if quote.is_none() => depth += 1,
            b'}' if quote.is_none() => {
                depth -= 1;
                if depth == 0 {
                    let statements = line_parser(&source[block_start..index]);
                    *cursor = index + 1;
                    return Ok(statements);
                }
            }
            _ => {}
        }
        index += 1;
    }

    if let Some(quote_start) = quote_start {
        return Err(StatementParseError::UnterminatedString {
            position: character_position(source, quote_start),
        });
    }
    Err(StatementParseError::UnclosedBlock {
        position: opening_position,
    })
}

fn character_position(source: &str, byte_index: usize) -> usize {
    source[..byte_index].chars().count() + 1
}

fn skip_whitespace(source: &str, cursor: &mut usize) {
    while *cursor < source.len() {
        let character = source[*cursor..]
            .chars()
            .next()
            .expect("cursor is within the source");
        if !character.is_whitespace() {
            break;
        }
        *cursor += character.len_utf8();
    }
}
