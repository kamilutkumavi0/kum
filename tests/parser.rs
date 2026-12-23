use kum::{
    BinaryOperator, Expression, ExpressionParseError, Sections, Statement, StatementKind,
    StatementParseError, UnaryOperator, expression_parser, line_parser, section_parser,
    statement_parser,
};

#[test]
fn parses_expressions_with_operator_precedence() {
    assert_eq!(
        expression_parser("1 + 2 * 3"),
        Ok(Expression::Binary {
            operator: BinaryOperator::Add,
            left: Box::new(Expression::Number("1".to_owned())),
            right: Box::new(Expression::Binary {
                operator: BinaryOperator::Multiply,
                left: Box::new(Expression::Number("2".to_owned())),
                right: Box::new(Expression::Number("3".to_owned())),
            }),
        })
    );
    assert_eq!(
        expression_parser("a || b && c == d > e"),
        Ok(Expression::Binary {
            operator: BinaryOperator::Or,
            left: Box::new(Expression::Identifier("a".to_owned())),
            right: Box::new(Expression::Binary {
                operator: BinaryOperator::And,
                left: Box::new(Expression::Identifier("b".to_owned())),
                right: Box::new(Expression::Binary {
                    operator: BinaryOperator::Equal,
                    left: Box::new(Expression::Identifier("c".to_owned())),
                    right: Box::new(Expression::Binary {
                        operator: BinaryOperator::GreaterThan,
                        left: Box::new(Expression::Identifier("d".to_owned())),
                        right: Box::new(Expression::Identifier("e".to_owned())),
                    }),
                }),
            }),
        })
    );
}

#[test]
fn parses_nested_function_calls_and_parenthesized_arguments() {
    assert_eq!(
        expression_parser("$red($bold('warning'))"),
        Ok(Expression::Call {
            function: "$red".to_owned(),
            arguments: vec![Expression::Call {
                function: "$bold".to_owned(),
                arguments: vec![Expression::String("warning".to_owned())],
            }],
        })
    );
    assert_eq!(
        expression_parser("$len(('kum'))"),
        Ok(Expression::Call {
            function: "$len".to_owned(),
            arguments: vec![Expression::String("kum".to_owned())],
        })
    );
}

#[test]
fn parses_each_supported_binary_operator() {
    for (source, operator) in [
        ("a + b", BinaryOperator::Add),
        ("a - b", BinaryOperator::Subtract),
        ("a * b", BinaryOperator::Multiply),
        ("a / b", BinaryOperator::Divide),
        ("a % b", BinaryOperator::Modulo),
        ("a > b", BinaryOperator::GreaterThan),
        ("a >= b", BinaryOperator::GreaterThanOrEqual),
        ("a < b", BinaryOperator::LessThan),
        ("a <= b", BinaryOperator::LessThanOrEqual),
        ("a == b", BinaryOperator::Equal),
        ("a != b", BinaryOperator::NotEqual),
        ("a ~ b", BinaryOperator::Contains),
        ("a !~ b", BinaryOperator::DoesNotContain),
        ("a && b", BinaryOperator::And),
        ("a || b", BinaryOperator::Or),
    ] {
        assert_eq!(
            expression_parser(source),
            Ok(Expression::Binary {
                operator,
                left: Box::new(Expression::Identifier("a".to_owned())),
                right: Box::new(Expression::Identifier("b".to_owned())),
            }),
            "{source}"
        );
    }
}

#[test]
fn parses_expression_operands_unary_ops_and_parentheses() {
    assert_eq!(
        expression_parser("!(#1 + -2)"),
        Ok(Expression::Unary {
            operator: UnaryOperator::Not,
            operand: Box::new(Expression::Binary {
                operator: BinaryOperator::Add,
                left: Box::new(Expression::Column(1)),
                right: Box::new(Expression::Unary {
                    operator: UnaryOperator::Negate,
                    operand: Box::new(Expression::Number("2".to_owned())),
                }),
            }),
        })
    );
    assert_eq!(
        expression_parser("'ğüşiöç' ~ message"),
        Ok(Expression::Binary {
            operator: BinaryOperator::Contains,
            left: Box::new(Expression::String("ğüşiöç".to_owned())),
            right: Box::new(Expression::Identifier("message".to_owned())),
        })
    );
    assert_eq!(
        expression_parser(r#""a;;b" ~ ';;'"#),
        Ok(Expression::Binary {
            operator: BinaryOperator::Contains,
            left: Box::new(Expression::String("a;;b".to_owned())),
            right: Box::new(Expression::String(";;".to_owned())),
        })
    );
    assert_eq!(
        expression_parser("true && @ != false"),
        Ok(Expression::Binary {
            operator: BinaryOperator::And,
            left: Box::new(Expression::Boolean(true)),
            right: Box::new(Expression::Binary {
                operator: BinaryOperator::NotEqual,
                left: Box::new(Expression::Row),
                right: Box::new(Expression::Boolean(false)),
            }),
        })
    );
    assert_eq!(
        expression_parser("@4"),
        Ok(Expression::FieldAccess {
            target: Box::new(Expression::Row),
            column: 4,
        })
    );
    assert_eq!(
        expression_parser("saved@1"),
        Ok(Expression::FieldAccess {
            target: Box::new(Expression::Identifier("saved".to_owned())),
            column: 1,
        })
    );
}

#[test]
fn parses_escaped_quotes_and_syntax_characters_inside_both_string_quotes() {
    assert_eq!(
        expression_parser(r#""a; ;; >= + && !~ \"x\"" == 'a; ;; >= + && !~ \'x\''"#),
        Ok(Expression::Binary {
            operator: BinaryOperator::Equal,
            left: Box::new(Expression::String(r#"a; ;; >= + && !~ "x""#.to_owned())),
            right: Box::new(Expression::String("a; ;; >= + && !~ 'x'".to_owned())),
        })
    );
}

#[test]
fn rejects_malformed_expressions() {
    assert_eq!(
        expression_parser(""),
        Err(ExpressionParseError::EmptyExpression)
    );
    assert_eq!(
        expression_parser("'unterminated"),
        Err(ExpressionParseError::UnterminatedString { position: 1 })
    );
    assert_eq!(
        expression_parser("1 +"),
        Err(ExpressionParseError::ExpectedExpression)
    );
    assert_eq!(
        expression_parser("(1 + 2"),
        Err(ExpressionParseError::UnclosedParenthesis)
    );
    assert_eq!(
        expression_parser("1 = 2"),
        Err(ExpressionParseError::UnexpectedCharacter {
            character: '=',
            position: 3,
        })
    );
    assert_eq!(
        expression_parser("$unknown('value')"),
        Err(ExpressionParseError::UnknownFunction("$unknown".to_owned()))
    );
    assert_eq!(
        expression_parser("$red()"),
        Err(ExpressionParseError::InvalidFunctionArity {
            function: "$red".to_owned(),
            expected: 1,
            actual: 0,
        })
    );
    assert_eq!(
        expression_parser("$red('one', 'two')"),
        Err(ExpressionParseError::InvalidFunctionArity {
            function: "$red".to_owned(),
            expected: 1,
            actual: 2,
        })
    );
}

#[test]
fn parses_single_loop_stage() {
    let sections = section_parser("#1 > 400 ?-> { $print #0 }");

    assert_eq!(
        sections,
        Sections {
            begin: None,
            loop_: vec!["#1 > 400 ?-> { $print #0 }".to_owned()],
            end: None,
        }
    );
}

#[test]
fn parses_loop_and_end_stages() {
    let sections = section_parser("largest = 0 ;; $print largest");

    assert_eq!(sections.begin, None);
    assert_eq!(sections.loop_, vec!["largest = 0"]);
    assert_eq!(sections.end, Some(vec!["$print largest".to_owned()]));
}

#[test]
fn parses_three_stages_and_ignores_additional_stages() {
    let sections = section_parser("a = 1 ;; b = 2 ;; c = 3 ;; d = 4");

    assert_eq!(sections.begin, Some(vec!["a = 1".to_owned()]));
    assert_eq!(sections.loop_, vec!["b = 2"]);
    assert_eq!(sections.end, Some(vec!["c = 3".to_owned()]));
}

#[test]
fn preserves_stage_separators_inside_strings() {
    let sections = section_parser("x = 'a;;b' ;; y = 'c;;d' ;; $print x");

    assert_eq!(sections.begin, Some(vec!["x = 'a;;b'".to_owned()]));
    assert_eq!(sections.loop_, vec!["y = 'c;;d'"]);
    assert_eq!(sections.end, Some(vec!["$print x".to_owned()]));

    let sections = section_parser(r#"$print "a;;b" ;; $print "c;;d""#);
    assert_eq!(sections.loop_, vec![r#"$print "a;;b""#.to_owned()]);
    assert_eq!(sections.end, Some(vec![r#"$print "c;;d""#.to_owned()]));
}

#[test]
fn ignores_stage_and_line_separators_after_escaped_quotes() {
    let source = r#"$print "a; \" ;; b"; $print 'c; \' ;; d' ;; $print "end""#;
    assert_eq!(
        section_parser(source),
        Sections {
            begin: None,
            loop_: vec![
                r#"$print "a; \" ;; b""#.to_owned(),
                r#"$print 'c; \' ;; d'"#.to_owned()
            ],
            end: Some(vec![r#"$print "end""#.to_owned()]),
        }
    );
}

#[test]
fn preserves_empty_stages() {
    let sections = section_parser(";; #1 > 0 ?-> { $print #0 } ;;");

    assert_eq!(sections.begin, Some(Vec::new()));
    assert_eq!(sections.loop_, vec!["#1 > 0 ?-> { $print #0 }"]);
    assert_eq!(sections.end, Some(Vec::new()));
}

#[test]
fn empty_input_has_no_optional_stages() {
    assert_eq!(
        section_parser(""),
        Sections {
            begin: None,
            loop_: Vec::new(),
            end: None,
        }
    );
}

#[test]
fn line_parser_splits_only_outside_strings_and_braces() {
    let lines = line_parser("#1 > 0 ?-> { message = 'inside; string'; other = 2 }; $print 'a;b'");

    assert_eq!(
        lines,
        vec![
            "#1 > 0 ?-> { message = 'inside; string'; other = 2 }",
            "$print 'a;b'"
        ]
    );
    assert_eq!(
        line_parser(r#"$print "inside; string"; $print 'next'"#),
        vec![
            r#"$print "inside; string""#.to_owned(),
            "$print 'next'".to_owned()
        ]
    );
}

#[test]
fn supports_multiple_lines_and_unicode() {
    let sections = section_parser("mesaj = 'ğüşiöç'; value = 'a > b' ;; $print mesaj");

    assert_eq!(sections.loop_, vec!["mesaj = 'ğüşiöç'", "value = 'a > b'"]);
    assert_eq!(sections.end, Some(vec!["$print mesaj".to_owned()]));
}

#[test]
fn a_single_semicolon_separates_lines_not_stages() {
    let sections = section_parser("a = 1; b = 2");

    assert_eq!(sections.begin, None);
    assert_eq!(sections.loop_, vec!["a = 1", "b = 2"]);
    assert_eq!(sections.end, None);
}

#[test]
fn parses_if_with_else() {
    assert_eq!(
        statement_parser("#1 > 400 ?-> { $print #0 } -> { $print 'other' }"),
        Ok(Statement {
            kind: StatementKind::If,
            condition: "#1 > 400".to_owned(),
            then_branch: vec!["$print #0".to_owned()],
            else_branch: Some(vec!["$print 'other'".to_owned()]),
        })
    );
}

#[test]
fn parses_short_true_conditional_arrow() {
    assert_eq!(
        statement_parser("ready -> { work }"),
        Ok(Statement {
            kind: StatementKind::If,
            condition: "ready".to_owned(),
            then_branch: vec!["work".to_owned()],
            else_branch: None,
        })
    );
}

#[test]
fn parses_not_if_without_else() {
    assert_eq!(
        statement_parser("ready !-> { $print 'not ready' }"),
        Ok(Statement {
            kind: StatementKind::NotIf,
            condition: "ready".to_owned(),
            then_branch: vec!["$print 'not ready'".to_owned()],
            else_branch: None,
        })
    );
}

#[test]
fn parses_if_with_not_arrow_else_branch() {
    assert_eq!(
        statement_parser("ready ?-> { proceed } !-> { wait }"),
        Ok(Statement {
            kind: StatementKind::If,
            condition: "ready".to_owned(),
            then_branch: vec!["proceed".to_owned()],
            else_branch: Some(vec!["wait".to_owned()]),
        })
    );
}

#[test]
fn parses_not_if_with_else() {
    assert_eq!(
        statement_parser("hazır !-> { wait } -> { proceed }"),
        Ok(Statement {
            kind: StatementKind::NotIf,
            condition: "hazır".to_owned(),
            then_branch: vec!["wait".to_owned()],
            else_branch: Some(vec!["proceed".to_owned()]),
        })
    );
}

#[test]
fn parses_nested_blocks_and_splits_their_processes() {
    assert_eq!(
        statement_parser("ready ?-> { a = 1; nested ?-> { b = 2; c = 3 } }"),
        Ok(Statement {
            kind: StatementKind::If,
            condition: "ready".to_owned(),
            then_branch: vec!["a = 1".to_owned(), "nested ?-> { b = 2; c = 3 }".to_owned(),],
            else_branch: None,
        })
    );
}

#[test]
fn ignores_conditional_tokens_inside_strings() {
    assert_eq!(
        statement_parser("message = '?->' ?-> { $print '->' }"),
        Ok(Statement {
            kind: StatementKind::If,
            condition: "message = '?->'".to_owned(),
            then_branch: vec!["$print '->'".to_owned()],
            else_branch: None,
        })
    );
    assert_eq!(
        statement_parser(r#"message = "?->" ?-> { $print "->" }"#),
        Ok(Statement {
            kind: StatementKind::If,
            condition: r#"message = "?->""#.to_owned(),
            then_branch: vec![r#"$print "->""#.to_owned()],
            else_branch: None,
        })
    );
}

#[test]
fn conditional_and_block_scanners_respect_escaped_quotes() {
    assert_eq!(
        statement_parser(
            r#"message = "arrow ?-> and quote \";\""; message == "arrow ?-> and quote \";\"" ?-> { $print "inside; and ;; \"quoted\"" }"#
        ),
        Ok(Statement {
            kind: StatementKind::If,
            condition:
                r#"message = "arrow ?-> and quote \";\""; message == "arrow ?-> and quote \";\"""#
                    .to_owned(),
            then_branch: vec![r#"$print "inside; and ;; \"quoted\"""#.to_owned()],
            else_branch: None,
        })
    );
}

#[test]
fn reports_malformed_conditionals() {
    assert_eq!(
        statement_parser("ready ?-> { work"),
        Err(StatementParseError::UnclosedBlock { position: 11 })
    );
    assert_eq!(
        statement_parser("ready ?-> { work } trailing"),
        Err(StatementParseError::UnexpectedTrailingInput { position: 20 })
    );
    assert_eq!(
        statement_parser("?-> { work }"),
        Err(StatementParseError::EmptyCondition)
    );
    assert_eq!(
        statement_parser("ready !?-> { work }"),
        Err(StatementParseError::MissingConditionalOperator)
    );
}

#[test]
fn reports_unterminated_strings_and_blocks_at_character_positions() {
    assert_eq!(
        statement_parser(r#"ready ?-> { $print "unfinished }"#),
        Err(StatementParseError::UnterminatedString { position: 20 })
    );
    assert_eq!(
        expression_parser("'ğ' = 1"),
        Err(ExpressionParseError::UnexpectedCharacter {
            character: '=',
            position: 5,
        })
    );
    assert_eq!(
        StatementParseError::UnclosedBlock { position: 12 }.to_string(),
        "unclosed block starting at character 12"
    );
}
