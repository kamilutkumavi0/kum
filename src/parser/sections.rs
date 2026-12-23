use super::line_parser;
use crate::quoting::is_escaped_at;

/// The optional begin and end stages and the required loop stage of a script.
///
/// `None` means that a stage is absent. `Some(vec![])` means that the stage
/// exists but contains no statements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sections {
    pub begin: Option<Vec<String>>,
    pub loop_: Vec<String>,
    pub end: Option<Vec<String>>,
}

/// Parses a script into begin, loop, and end stages.
///
/// The `;;` stage separator is ignored inside quoted strings. A single stage
/// is interpreted as the loop; two stages as loop and end; and three or more
/// stages as begin, loop, and end. Any stages after the third are ignored.
///
/// An empty input has no stages.
pub fn section_parser(all_sections: &str) -> Sections {
    let parts = split_stages(all_sections);

    match parts.len() {
        0 => Sections {
            begin: None,
            loop_: Vec::new(),
            end: None,
        },
        1 => Sections {
            begin: None,
            loop_: line_parser(&parts[0]),
            end: None,
        },
        2 => Sections {
            begin: None,
            loop_: line_parser(&parts[0]),
            end: Some(line_parser(&parts[1])),
        },
        _ => Sections {
            begin: Some(line_parser(&parts[0])),
            loop_: line_parser(&parts[1]),
            end: Some(line_parser(&parts[2])),
        },
    }
}

fn split_stages(source: &str) -> Vec<String> {
    if source.is_empty() {
        return Vec::new();
    }

    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quote = None;
    let mut characters = source.chars().peekable();
    let mut index = 0;

    while let Some(character) = characters.next() {
        current.push(character);

        if let Some(quote_character) = quote {
            if character == quote_character && !is_escaped_at(source, index) {
                quote = None;
            }
            index += character.len_utf8();
            continue;
        }

        if character == '\'' || character == '"' {
            quote = Some(character);
        } else if character == ';' && characters.peek() == Some(&';') {
            current.pop();
            parts.push(std::mem::take(&mut current));
            characters.next();
            index += character.len_utf8() * 2;
            continue;
        }
        index += character.len_utf8();
    }

    parts.push(current);
    parts
}
