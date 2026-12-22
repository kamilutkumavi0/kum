/// A whitespace-delimited input table. Each non-empty line is one row.
///
/// Single- or double-quoted fields may contain whitespace; quotes are removed
/// from the stored field values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputTable {
    pub rows: Vec<Vec<String>>,
}

/// Errors returned when a quoted input field is not closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputParseError {
    UnterminatedQuote { line: usize },
}

/// Parses rows from lines of whitespace-separated fields.
pub fn parse_input(source: &str) -> Result<InputTable, InputParseError> {
    let mut rows = Vec::new();
    for (line_index, line) in source.lines().enumerate() {
        let row = parse_row(line, line_index + 1)?;
        if !row.is_empty() {
            rows.push(row);
        }
    }
    Ok(InputTable { rows })
}

fn parse_row(line: &str, line_number: usize) -> Result<Vec<String>, InputParseError> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quote = None;
    let mut has_field = false;
    let mut characters = line.chars().peekable();

    while let Some(character) = characters.next() {
        if let Some(quote_character) = quote {
            if character == quote_character {
                quote = None;
            } else if character == '\\' && characters.peek() == Some(&quote_character) {
                field.push(characters.next().expect("peeked character exists"));
            } else {
                field.push(character);
            }
        } else if !has_field && (character == '\'' || character == '"') {
            quote = Some(character);
            has_field = true;
        } else if character.is_whitespace() {
            if has_field {
                fields.push(std::mem::take(&mut field));
                has_field = false;
            }
        } else {
            field.push(character);
            has_field = true;
        }
    }

    if quote.is_some() {
        return Err(InputParseError::UnterminatedQuote { line: line_number });
    }
    if has_field {
        fields.push(field);
    }
    Ok(fields)
}
