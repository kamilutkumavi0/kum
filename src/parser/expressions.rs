use crate::quoting::is_escaped_at;

/// A parsed expression. Binary operators are grouped according to the
/// language's precedence rules, with operators at the same level grouping
/// from left to right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expression {
    Number(String),
    String(String),
    Boolean(bool),
    Identifier(String),
    Column(usize),
    FieldAccess {
        target: Box<Expression>,
        column: usize,
    },
    Call {
        function: String,
        arguments: Vec<Expression>,
    },
    Row,
    Unary {
        operator: UnaryOperator,
        operand: Box<Expression>,
    },
    Binary {
        operator: BinaryOperator,
        left: Box<Expression>,
        right: Box<Expression>,
    },
}

/// Unary operators supported in expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOperator {
    Not,
    Negate,
    Positive,
}

/// Binary operators supported in expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    GreaterThan,
    GreaterThanOrEqual,
    LessThan,
    LessThanOrEqual,
    Equal,
    NotEqual,
    Contains,
    DoesNotContain,
    And,
    Or,
}

/// Errors returned when an expression contains invalid or incomplete syntax.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionParseError {
    EmptyExpression,
    UnterminatedString {
        position: usize,
    },
    UnexpectedCharacter {
        character: char,
        position: usize,
    },
    ExpectedExpression,
    UnclosedParenthesis,
    ExpectedFunctionCall,
    UnknownFunction(String),
    InvalidFunctionArity {
        function: String,
        expected: usize,
        actual: usize,
    },
    UnexpectedTrailingInput,
}

impl std::fmt::Display for ExpressionParseError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyExpression => formatter.write_str("expected an expression"),
            Self::UnterminatedString { position } => {
                write!(
                    formatter,
                    "unterminated string starting at character {position}"
                )
            }
            Self::UnexpectedCharacter {
                character,
                position,
            } => write!(
                formatter,
                "unexpected character {character:?} at character {position}"
            ),
            Self::ExpectedExpression => formatter.write_str("expected an expression"),
            Self::UnclosedParenthesis => formatter.write_str("unclosed parenthesis"),
            Self::ExpectedFunctionCall => formatter.write_str("expected function call parentheses"),
            Self::UnknownFunction(function) => write!(formatter, "unknown function {function}"),
            Self::InvalidFunctionArity {
                function,
                expected,
                actual,
            } => write!(
                formatter,
                "{function} expects {expected} argument(s), but got {actual}"
            ),
            Self::UnexpectedTrailingInput => formatter.write_str("unexpected trailing input"),
        }
    }
}

impl std::error::Error for ExpressionParseError {}

/// Parses an expression into an abstract syntax tree.
///
/// Precedence, from highest to lowest, is unary (`!`, `-`, `+`), multiplication
/// and division (`*`, `/`, `%`), addition and subtraction (`+`, `-`), ordered
/// comparisons and containment (`>`, `>=`, `<`, `<=`, `~`, `!~`), equality
/// (`==`, `!=`), logical AND (`&&`), and logical OR (`||`). Operators at the
/// same precedence level are left-associative.
pub fn expression_parser(source: &str) -> Result<Expression, ExpressionParseError> {
    let tokens = tokenize(source)?;
    if tokens.is_empty() {
        return Err(ExpressionParseError::EmptyExpression);
    }

    let mut parser = Parser { tokens, cursor: 0 };
    let expression = parser.parse_precedence(1)?;
    if parser.cursor != parser.tokens.len() {
        return Err(ExpressionParseError::UnexpectedTrailingInput);
    }
    Ok(expression)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Number(String),
    String(String),
    Boolean(bool),
    Identifier(String),
    Column(usize),
    FieldAccess(String, usize),
    Row,
    Operator(Operator),
    LeftParenthesis,
    RightParenthesis,
    Comma,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    Not,
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    GreaterThan,
    GreaterThanOrEqual,
    LessThan,
    LessThanOrEqual,
    Equal,
    NotEqual,
    Contains,
    DoesNotContain,
    And,
    Or,
}

fn tokenize(source: &str) -> Result<Vec<Token>, ExpressionParseError> {
    let mut tokens = Vec::new();
    let mut cursor = 0;

    while cursor < source.len() {
        let character = source[cursor..]
            .chars()
            .next()
            .expect("cursor is within the source");
        if character.is_whitespace() {
            cursor += character.len_utf8();
            continue;
        }

        if character == '\'' || character == '"' {
            let quote = character;
            let quote_position = character_position(source, cursor);
            cursor += 1;
            let mut string = String::new();
            let mut closed = false;
            while cursor < source.len() {
                let character = source[cursor..]
                    .chars()
                    .next()
                    .expect("cursor is within the source");
                if character == quote {
                    if is_escaped_at(source, cursor) {
                        string.pop();
                        string.push(character);
                        cursor += character.len_utf8();
                        continue;
                    }
                    closed = true;
                    cursor += character.len_utf8();
                    break;
                }
                string.push(character);
                cursor += character.len_utf8();
            }
            if !closed {
                return Err(ExpressionParseError::UnterminatedString {
                    position: quote_position,
                });
            }
            tokens.push(Token::String(string));
            continue;
        }

        if let Some((operator, length)) = match_operator(&source[cursor..]) {
            tokens.push(Token::Operator(operator));
            cursor += length;
            continue;
        }

        match character {
            ',' => {
                tokens.push(Token::Comma);
                cursor += 1;
            }
            '(' => {
                tokens.push(Token::LeftParenthesis);
                cursor += 1;
            }
            ')' => {
                tokens.push(Token::RightParenthesis);
                cursor += 1;
            }
            '=' | '&' | '|' | '!' | '>' | '<' | '~' | '+' | '-' | '*' | '/' | '%' => {
                return Err(ExpressionParseError::UnexpectedCharacter {
                    character,
                    position: character_position(source, cursor),
                });
            }
            _ => {
                let atom_start = cursor;
                while cursor < source.len() {
                    let next = source[cursor..]
                        .chars()
                        .next()
                        .expect("cursor is within the source");
                    if next.is_whitespace()
                        || matches!(
                            next,
                            '(' | ')'
                                | ','
                                | '\''
                                | '='
                                | '&'
                                | '|'
                                | '!'
                                | '>'
                                | '<'
                                | '~'
                                | '+'
                                | '-'
                                | '*'
                                | '/'
                                | '%'
                        )
                    {
                        break;
                    }
                    cursor += next.len_utf8();
                }

                let atom = &source[atom_start..cursor];
                tokens.push(classify_atom(atom));
            }
        }
    }

    Ok(tokens)
}

fn character_position(source: &str, byte_index: usize) -> usize {
    source[..byte_index].chars().count() + 1
}

fn match_operator(source: &str) -> Option<(Operator, usize)> {
    [
        ("&&", Operator::And),
        ("||", Operator::Or),
        ("==", Operator::Equal),
        ("!=", Operator::NotEqual),
        (">=", Operator::GreaterThanOrEqual),
        ("<=", Operator::LessThanOrEqual),
        ("!~", Operator::DoesNotContain),
        (">", Operator::GreaterThan),
        ("<", Operator::LessThan),
        ("~", Operator::Contains),
        ("!", Operator::Not),
        ("+", Operator::Add),
        ("-", Operator::Subtract),
        ("*", Operator::Multiply),
        ("/", Operator::Divide),
        ("%", Operator::Modulo),
    ]
    .into_iter()
    .find_map(|(text, operator)| source.starts_with(text).then_some((operator, text.len())))
}

fn classify_atom(atom: &str) -> Token {
    if atom == "@" {
        return Token::Row;
    }
    if let Some(column) = atom
        .strip_prefix('@')
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|digits| digits.parse().ok())
    {
        return Token::FieldAccess("@".to_owned(), column);
    }
    if let Some((target, digits)) = atom.rsplit_once('@')
        && !target.is_empty()
        && !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(column) = digits.parse()
    {
        return Token::FieldAccess(target.to_owned(), column);
    }
    if let Some((target, digits)) = atom.rsplit_once('#')
        && !target.is_empty()
        && !digits.is_empty()
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && let Ok(column) = digits.parse()
    {
        return Token::FieldAccess(target.to_owned(), column);
    }
    if let Some(column) = atom
        .strip_prefix('#')
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|digits| digits.parse().ok())
    {
        return Token::Column(column);
    }
    if is_number(atom) {
        return Token::Number(atom.to_owned());
    }

    match atom {
        "true" => Token::Boolean(true),
        "false" => Token::Boolean(false),
        _ => Token::Identifier(atom.to_owned()),
    }
}

fn is_number(atom: &str) -> bool {
    let mut decimal_point_seen = false;
    let mut digit_seen = false;
    for byte in atom.bytes() {
        match byte {
            b'0'..=b'9' => digit_seen = true,
            b'.' if !decimal_point_seen => decimal_point_seen = true,
            _ => return false,
        }
    }
    digit_seen
}

struct Parser {
    tokens: Vec<Token>,
    cursor: usize,
}

impl Parser {
    fn parse_precedence(
        &mut self,
        minimum_precedence: u8,
    ) -> Result<Expression, ExpressionParseError> {
        let mut left = self.parse_prefix()?;

        while let Some(Token::Operator(operator)) = self.tokens.get(self.cursor) {
            let Some((precedence, binary_operator)) = binary_operator(*operator) else {
                break;
            };
            if precedence < minimum_precedence {
                break;
            }

            self.cursor += 1;
            let right = self.parse_precedence(precedence + 1)?;
            left = Expression::Binary {
                operator: binary_operator,
                left: Box::new(left),
                right: Box::new(right),
            };
        }

        Ok(left)
    }

    fn parse_prefix(&mut self) -> Result<Expression, ExpressionParseError> {
        let token = self
            .tokens
            .get(self.cursor)
            .cloned()
            .ok_or(ExpressionParseError::ExpectedExpression)?;
        self.cursor += 1;

        match token {
            Token::Number(number) => Ok(Expression::Number(number)),
            Token::String(string) => Ok(Expression::String(string)),
            Token::Boolean(boolean) => Ok(Expression::Boolean(boolean)),
            Token::Identifier(identifier) if identifier.starts_with('$') => {
                self.parse_function_call(identifier)
            }
            Token::Identifier(identifier) => Ok(Expression::Identifier(identifier)),
            Token::Column(column) => Ok(Expression::Column(column)),
            Token::FieldAccess(target, column) => Ok(Expression::FieldAccess {
                target: Box::new(if target == "@" {
                    Expression::Row
                } else {
                    Expression::Identifier(target)
                }),
                column,
            }),
            Token::Row => Ok(Expression::Row),
            Token::LeftParenthesis => {
                let expression = self.parse_precedence(1)?;
                if self.tokens.get(self.cursor) != Some(&Token::RightParenthesis) {
                    return Err(ExpressionParseError::UnclosedParenthesis);
                }
                self.cursor += 1;
                Ok(expression)
            }
            Token::Operator(operator) => {
                let unary_operator = match operator {
                    Operator::Not => UnaryOperator::Not,
                    Operator::Subtract => UnaryOperator::Negate,
                    Operator::Add => UnaryOperator::Positive,
                    _ => return Err(ExpressionParseError::ExpectedExpression),
                };
                let operand = self.parse_precedence(7)?;
                Ok(Expression::Unary {
                    operator: unary_operator,
                    operand: Box::new(operand),
                })
            }
            Token::RightParenthesis => Err(ExpressionParseError::ExpectedExpression),
            Token::Comma => Err(ExpressionParseError::ExpectedExpression),
        }
    }

    fn parse_function_call(
        &mut self,
        function: String,
    ) -> Result<Expression, ExpressionParseError> {
        if self.tokens.get(self.cursor) != Some(&Token::LeftParenthesis) {
            return Err(ExpressionParseError::ExpectedFunctionCall);
        }
        self.cursor += 1;

        let mut arguments = Vec::new();
        if self.tokens.get(self.cursor) != Some(&Token::RightParenthesis) {
            loop {
                arguments.push(self.parse_precedence(1)?);
                match self.tokens.get(self.cursor) {
                    Some(Token::Comma) => {
                        self.cursor += 1;
                        if self.tokens.get(self.cursor) == Some(&Token::RightParenthesis) {
                            return Err(ExpressionParseError::ExpectedExpression);
                        }
                    }
                    Some(Token::RightParenthesis) => break,
                    None => return Err(ExpressionParseError::UnclosedParenthesis),
                    _ => return Err(ExpressionParseError::UnexpectedTrailingInput),
                }
            }
        }
        if self.tokens.get(self.cursor) != Some(&Token::RightParenthesis) {
            return Err(ExpressionParseError::UnclosedParenthesis);
        }
        self.cursor += 1;

        let expected = match function.as_str() {
            "$len" | "$upper" | "$lower" | "$red" | "$green" | "$blue" | "$yellow" | "$magenta"
            | "$cyan" | "$white" | "$black" | "$bold" | "$italic" | "$underline" | "$dim" => 1,
            _ => return Err(ExpressionParseError::UnknownFunction(function)),
        };
        if arguments.len() != expected {
            return Err(ExpressionParseError::InvalidFunctionArity {
                function,
                expected,
                actual: arguments.len(),
            });
        }

        Ok(Expression::Call {
            function,
            arguments,
        })
    }
}

fn binary_operator(operator: Operator) -> Option<(u8, BinaryOperator)> {
    Some(match operator {
        Operator::Or => (1, BinaryOperator::Or),
        Operator::And => (2, BinaryOperator::And),
        Operator::Equal => (3, BinaryOperator::Equal),
        Operator::NotEqual => (3, BinaryOperator::NotEqual),
        Operator::GreaterThan => (4, BinaryOperator::GreaterThan),
        Operator::GreaterThanOrEqual => (4, BinaryOperator::GreaterThanOrEqual),
        Operator::LessThan => (4, BinaryOperator::LessThan),
        Operator::LessThanOrEqual => (4, BinaryOperator::LessThanOrEqual),
        Operator::Contains => (4, BinaryOperator::Contains),
        Operator::DoesNotContain => (4, BinaryOperator::DoesNotContain),
        Operator::Add => (5, BinaryOperator::Add),
        Operator::Subtract => (5, BinaryOperator::Subtract),
        Operator::Multiply => (6, BinaryOperator::Multiply),
        Operator::Divide => (6, BinaryOperator::Divide),
        Operator::Modulo => (6, BinaryOperator::Modulo),
        Operator::Not => return None,
    })
}
