use kum::{
    EvaluationError, Value, evaluate, parse_input, parse_input_with_delimiter, run_script,
    run_script_with_delimiter,
};

#[test]
fn parses_whitespace_rows_and_quoted_fields() {
    let table = parse_input("Ada 320 'systems engineer'\n\nLin 510 \"data scientist\"\n")
        .expect("input is valid");

    assert_eq!(
        table.rows,
        vec![
            vec!["Ada", "320", "systems engineer"],
            vec!["Lin", "510", "data scientist"],
        ]
    );
}

#[test]
fn skips_empty_rows_and_preserves_empty_delimited_fields() {
    let whitespace_table = parse_input("\nAda 320\n   \nLin 510\n").expect("input is valid");
    assert_eq!(
        whitespace_table.rows,
        vec![vec!["Ada", "320"], vec!["Lin", "510"]]
    );

    let delimited_table =
        parse_input_with_delimiter("Ada,,320,\n\nLin,510,", ',').expect("input is valid");
    assert_eq!(
        delimited_table.rows,
        vec![vec!["Ada", "", "320", ""], vec!["Lin", "510", ""],]
    );
}

#[test]
fn input_fields_unescape_only_the_matching_quote() {
    let table = parse_input(r#"one "say \"hello\"" 'it\'s fine' "a 'single' quote""#)
        .expect("input is valid");

    assert_eq!(
        table.rows,
        vec![vec![
            "one",
            "say \"hello\"",
            "it's fine",
            "a 'single' quote"
        ]]
    );
}

#[test]
fn reports_unterminated_input_fields_with_line_number() {
    assert_eq!(
        parse_input("Ada 320\nLin 'unfinished"),
        Err(kum::InputParseError::UnterminatedQuote { line: 2 })
    );
}

#[test]
fn parses_custom_delimited_rows_with_quoted_and_empty_fields() {
    let table =
        parse_input_with_delimiter("Ada, 320, 'systems engineer'\nLin,,\"data scientist\"", ',')
            .expect("input is valid");

    assert_eq!(
        table.rows,
        vec![
            vec!["Ada", "320", "systems engineer"],
            vec!["Lin", "", "data scientist"],
        ]
    );
}

#[test]
fn evaluates_arithmetic_comparison_logic_and_containment() {
    assert_eq!(evaluate("2 + 3 * 4", &[]), Ok(Value::Number(14.0)));
    assert_eq!(evaluate("!false || false", &[]), Ok(Value::Boolean(true)));
    assert_eq!(evaluate("'kum' ~ 'u'", &[]), Ok(Value::Boolean(true)));
    assert_eq!(evaluate("'kum' !~ 'x'", &[]), Ok(Value::Boolean(true)));
    assert_eq!(
        evaluate("#0 >= 400 && #0 < 600", &["510".to_owned()]),
        Ok(Value::Boolean(true))
    );
}

#[test]
fn evaluates_nested_string_color_and_style_functions() {
    assert_eq!(evaluate("$len('é🙂')", &[]), Ok(Value::Number(2.0)));
    assert_eq!(
        evaluate("$upper($lower('Kum'))", &[]),
        Ok(Value::String("KUM".into()))
    );
    assert_eq!(
        evaluate("$red($bold('warning'))", &[]),
        Ok(Value::String(
            "\x1b[31m\x1b[1mwarning\x1b[22m\x1b[39m".into()
        ))
    );
    assert_eq!(
        evaluate("$blue(42)", &[]),
        Ok(Value::String("\x1b[34m42\x1b[39m".into()))
    );
    assert_eq!(
        run_script("$print($green('ready'))", "row")
            .expect("script is valid")
            .output,
        vec!["\x1b[32mready\x1b[39m"]
    );
}

#[test]
fn string_functions_require_strings_and_propagate_null() {
    assert_eq!(evaluate("$upper(missing)", &[]), Ok(Value::Null));
    assert_eq!(
        evaluate("$len(42)", &[]),
        Err(EvaluationError::TypeMismatch)
    );
    assert_eq!(
        evaluate("$underline(true)", &[]),
        Ok(Value::String("\x1b[4mtrue\x1b[24m".into()))
    );
}

#[test]
fn containment_matches_numeric_input_as_text_without_changing_its_number_type() {
    let result = run_script(
        "#0 ~ '132' ?-> { $print #0 }; #0 ~ '.txt' ?-> { $print #0 }",
        "132\nutku.txt",
    )
    .expect("script and input are valid");

    assert_eq!(result.output, vec!["132", "utku.txt"]);
    assert_eq!(
        evaluate("#0 > 100", &["132".to_owned()]),
        Ok(Value::Boolean(true))
    );
}

#[test]
fn assignments_and_conditions_accept_escaped_quotes_in_both_quote_styles() {
    let result = run_script(
        r#"message = "a=b; ;; \"quote\" and 'other'" ;; message == "a=b; ;; \"quote\" and 'other'" ?-> { $print 'it\'s; still ;; text' }"#,
        "row",
    )
    .expect("script is valid");

    assert_eq!(result.output, vec!["it's; still ;; text"]);
}

#[test]
fn undefined_variables_evaluate_to_null_and_print_as_empty_output() {
    assert_eq!(evaluate("unknown", &[]), Ok(Value::Null));

    let result = run_script("$print unknown", "row").expect("script and input are valid");
    assert_eq!(result.output, vec![""]);
}

#[test]
fn missing_columns_evaluate_to_null_and_print_as_empty_output() {
    assert_eq!(evaluate("#2", &["Ada".to_owned()]), Ok(Value::Null));

    let result = run_script("$print @2; saved = @; $print saved@2", "Ada")
        .expect("script and input are valid");
    assert_eq!(result.output, vec![""]);
}

#[test]
fn print_calls_concat_within_each_stage_invocation() {
    let result = run_script(
        "$print 'begin-' ;; $print 'A'; $print 'B' ;; $print '-end'",
        "row",
    )
    .expect("script is valid");

    assert_eq!(result.output, vec!["begin-", "AB", "-end"]);
}

#[test]
fn print_calls_are_separate_per_loop_row() {
    let result = run_script("$print @0; $print '-'", "Ada\nLin").expect("script is valid");

    assert_eq!(result.output, vec!["Ada-", "Lin-"]);
}

#[test]
fn reports_invalid_arithmetic_and_types() {
    assert_eq!(evaluate("4 / 0", &[]), Err(EvaluationError::DivisionByZero));
    assert_eq!(
        evaluate("'word' * 2", &[]),
        Err(EvaluationError::TypeMismatch)
    );
}

#[test]
fn runs_the_filter_example_over_five_rows() {
    let input = "\
Ada 320 'systems engineer'
Lin 510 'data scientist'
Sam 275 'product designer'
Mina 720 'software engineer'
Noor 410 'research scientist'";

    let result = run_script("#1 > 400 ?-> { $print #0 }", input).expect("script is valid");

    assert_eq!(result.output, vec!["Lin", "Mina", "Noor"]);
}

#[test]
fn filters_rows_using_double_quoted_string_literals() {
    let result = run_script(
        r#"@0 ~ "-" && @4 > 100 ?-> { $print @8 }"#,
        "-rw-r--r-- 1 owner group 4900 Ara 22 18:54 Cargo.lock\n\
drwxr-xr-x 1 owner group   80 Ara 22 18:54 .",
    )
    .expect("script is valid");

    assert_eq!(result.output, vec!["Cargo.lock"]);
}

#[test]
fn filters_ls_rows_with_missing_size_columns() {
    let result = run_script(
        "@4 > 10000 -> { $print @8 }",
        "total 20\n\
-rw-r--r-- 1 owner group 12000 Ara 22 18:54 large.bin\n\
-rw-r--r-- 1 owner group 9000 Ara 22 18:54 small.bin",
    )
    .expect("script is valid");

    assert_eq!(result.output, vec!["large.bin"]);
}

#[test]
fn runs_a_filter_with_custom_delimiter_and_short_arrow() {
    let result = run_script_with_delimiter("#1 > 100 -> { $print #0 }", "Ada,50\nLin,150", ',')
        .expect("script and input are valid");

    assert_eq!(result.output, vec!["Lin"]);
}

#[test]
fn runs_begin_loop_end_stages_with_variables_and_row_fields() {
    let input = "Ada 320\nLin 510\nMina 720";
    let script = "largest = 0 ;; #1 > largest ?-> { largest = #1; output = @ } ;; $print output#0";

    let result = run_script(script, input).expect("script is valid");

    assert_eq!(result.output, vec!["Mina"]);
}

#[test]
fn runs_begin_and_end_once_even_when_the_loop_has_no_rows() {
    let result = run_script("$print 'begin' ;; $print 'loop' ;; $print 'end'", "")
        .expect("script and input are valid");

    assert_eq!(result.output, vec!["begin", "end"]);
}

#[test]
fn accesses_columns_through_the_current_or_saved_row_reference() {
    let result =
        run_script("saved = @; $print @4; $print saved@1", "a b c d e").expect("script is valid");

    assert_eq!(result.output, vec!["eb"]);
}

#[test]
fn cli_reads_piped_input_and_accepts_script_and_delimiter_flags() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    let mut child = Command::new(env!("CARGO_BIN_EXE_kum"))
        .args(["--script", "#1 > 100 -> { $print #0 }", "--delimiter", ","])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("CLI starts");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(b"Ada,50\nLin,150\n")
        .expect("input is written");

    let output = child.wait_with_output().expect("CLI completes");
    assert!(output.status.success());
    assert_eq!(output.stdout, b"Lin\n");
}

#[test]
fn cli_accepts_script_as_a_positional_argument() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    let mut child = Command::new(env!("CARGO_BIN_EXE_kum"))
        .arg("#1 > 100 -> { $print #0 }")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("CLI starts");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(b"Ada 50\nLin 150\n")
        .expect("input is written");

    let output = child.wait_with_output().expect("CLI completes");
    assert!(output.status.success());
    assert_eq!(output.stdout, b"Lin\n");
}

#[test]
fn cli_reports_readable_script_errors_with_character_positions() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    let mut child = Command::new(env!("CARGO_BIN_EXE_kum"))
        .arg(r#"ready ?-> { $print "unfinished }"#)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("CLI starts");
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(b"row\n")
        .expect("stdin is written");

    let output = child.wait_with_output().expect("CLI completes");
    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8(output.stderr).expect("stderr is UTF-8"),
        "kum: statement error: unterminated string starting at character 20\n"
    );
}
