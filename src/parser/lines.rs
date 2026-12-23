use crate::quoting::is_escaped_at;

/// Splits a section into statements on semicolons outside strings and braces.
///
/// Empty statements are omitted and surrounding whitespace is trimmed.
pub fn line_parser(section: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut brace_depth = 0usize;

    for (index, character) in section.char_indices() {
        if let Some(quote_character) = quote {
            current.push(character);
            if character == quote_character && !is_escaped_at(section, index) {
                quote = None;
            }
            continue;
        }

        match character {
            '\'' | '"' => {
                quote = Some(character);
                current.push(character);
            }
            '{' => {
                brace_depth += 1;
                current.push(character);
            }
            '}' => {
                brace_depth = brace_depth.saturating_sub(1);
                current.push(character);
            }
            ';' if brace_depth == 0 => {
                push_non_empty_line(&mut lines, &mut current);
            }
            _ => current.push(character),
        }
    }

    push_non_empty_line(&mut lines, &mut current);
    lines
}

fn push_non_empty_line(lines: &mut Vec<String>, current: &mut String) {
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        lines.push(trimmed.to_owned());
    }
    current.clear();
}
