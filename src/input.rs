/// An input table. Each non-empty line is one row.
///
/// Single- or double-quoted fields may contain whitespace; quotes are removed
/// from the stored field values. A backslash escapes the matching quote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputTable {
    pub rows: Vec<Vec<String>>,
}

/// Errors returned when a quoted input field is not closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputParseError {
    UnterminatedQuote { line: usize },
}

impl std::fmt::Display for InputParseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnterminatedQuote { line } => {
                write!(
                    formatter,
                    "unterminated quoted input field on input line {line}"
                )
            }
        }
    }
}

impl std::error::Error for InputParseError {}

/// Parses rows from lines of whitespace-separated fields.
pub fn parse_input(source: &str) -> Result<InputTable, InputParseError> {
    parse_input_with_optional_delimiter(source, None)
}

/// Parses rows separated by `delimiter`. Surrounding whitespace on unquoted
/// fields is ignored; whitespace inside quoted fields is preserved.
pub fn parse_input_with_delimiter(
    source: &str,
    delimiter: char,
) -> Result<InputTable, InputParseError> {
    parse_input_with_optional_delimiter(source, Some(delimiter))
}

fn parse_input_with_optional_delimiter(
    source: &str,
    delimiter: Option<char>,
) -> Result<InputTable, InputParseError> {
    let mut rows = Vec::new();
    for (line_index, line) in source.lines().enumerate() {
        let row = parse_row(line, line_index + 1, delimiter)?;
        if !row.is_empty() {
            rows.push(row);
        }
    }
    Ok(InputTable { rows })
}

fn parse_row(
    line: &str,
    line_number: usize,
    delimiter: Option<char>,
) -> Result<Vec<String>, InputParseError> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quote = None;
    let mut has_field = false;
    let mut quoted_field = false;
    for (index, character) in line.char_indices() {
        if let Some(quote_character) = quote {
            if character == quote_character && !crate::quoting::is_escaped_at(line, index) {
                quote = None;
            } else if character == quote_character {
                field.pop();
                field.push(character);
            } else {
                field.push(character);
            }
        } else if !has_field && (character == '\'' || character == '"') {
            quote = Some(character);
            has_field = true;
            quoted_field = true;
        } else if delimiter.is_some_and(|delimiter| delimiter == character)
            || (delimiter.is_none() && character.is_whitespace())
        {
            if delimiter.is_some() {
                fields.push(finish_field(&mut field, quoted_field, true));
                has_field = false;
                quoted_field = false;
            } else if has_field {
                fields.push(finish_field(&mut field, quoted_field, false));
                has_field = false;
            }
        } else if delimiter.is_some() && character.is_whitespace() && !has_field {
            continue;
        } else {
            field.push(character);
            has_field = true;
        }
    }

    if quote.is_some() {
        return Err(InputParseError::UnterminatedQuote { line: line_number });
    }
    if has_field || (delimiter.is_some() && !line.is_empty()) {
        fields.push(finish_field(&mut field, quoted_field, delimiter.is_some()));
    }
    Ok(fields)
}

fn finish_field(field: &mut String, quoted: bool, trim: bool) -> String {
    let value = if trim && !quoted {
        field.trim().to_owned()
    } else {
        std::mem::take(field)
    };
    field.clear();
    value
}
