use kum::{Sections, line_parser, section_parser};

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
