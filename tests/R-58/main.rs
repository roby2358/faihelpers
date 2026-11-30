//! R-58 Pytool string literals: the eight forms, their escapes, and unterminated strings.
//! Ports the string cases of browser/js/pytool/test_pytool_parser.html.

use faihelpers::pytool::parse_block;
use faihelpers::Call;

/// The one argument of the one call in the input.
fn value(input: &str) -> String {
    let calls = parse_block(input).unwrap_or_else(|e| panic!("{input:?} failed: {e}"));
    assert_eq!(calls.len(), 1, "input {input:?}");
    assert_eq!(calls[0].args.len(), 1, "input {input:?}");
    calls[0].args[0].clone()
}

fn args(input: &str) -> Vec<String> {
    let calls = parse_block(input).unwrap_or_else(|e| panic!("{input:?} failed: {e}"));
    assert_eq!(calls.len(), 1, "input {input:?}");
    calls[0].args.clone()
}

// ─── Double quoted ──────────────────────────────────────────────────────────

#[test]
fn simple_double_quoted() {
    assert_eq!(value(r#"f("hello world")"#), "hello world");
}

#[test]
fn empty_double_quoted() {
    assert_eq!(value(r#"f("")"#), "");
}

#[test]
fn escape_sequences_in_double_quotes() {
    assert_eq!(value(r#"f("line1\nline2\ttab")"#), "line1\nline2\ttab");
}

#[test]
fn escaped_quote_in_double_quotes() {
    assert_eq!(value(r#"f("say \"hello\"")"#), "say \"hello\"");
}

#[test]
fn escaped_backslash() {
    assert_eq!(value(r#"f("path\\to\\file")"#), "path\\to\\file");
}

#[test]
fn all_escape_sequences() {
    assert_eq!(value(r#"f("\n\t\r\0\a\b\f\v\\\'\"" )"#), "\n\t\r\0\x07\x08\x0c\x0b\\'\"");
}

#[test]
fn unknown_escape_preserved() {
    assert_eq!(value(r#"f("\x41")"#), "\\x41");
}

#[test]
fn unicode_escapes_are_not_processed() {
    assert_eq!(value(r#"f("\u00e9 \N{DASH}")"#), "\\u00e9 \\N{DASH}");
}

#[test]
fn double_quoted_spans_lines() {
    assert_eq!(value("f(\"one\ntwo\")"), "one\ntwo");
}

#[test]
fn unicode_passes_through() {
    assert_eq!(value("f(\"café — 日本 🎉\")"), "café — 日本 🎉");
}

// ─── Single quoted ──────────────────────────────────────────────────────────

#[test]
fn simple_single_quoted() {
    assert_eq!(value("f('hello')"), "hello");
}

#[test]
fn empty_single_quoted() {
    assert_eq!(value("f('')"), "");
}

#[test]
fn escapes_in_single_quotes() {
    assert_eq!(value(r"f('line1\nline2')"), "line1\nline2");
}

#[test]
fn escaped_single_quote() {
    assert_eq!(value(r"f('it\'s')"), "it's");
}

// ─── Triple double quoted ───────────────────────────────────────────────────

#[test]
fn simple_triple_double() {
    assert_eq!(value(r#"f("""hello""")"#), "hello");
}

#[test]
fn multi_line_triple_double() {
    assert_eq!(value("f(\"\"\"line1\nline2\nline3\"\"\")"), "line1\nline2\nline3");
}

#[test]
fn triple_double_with_embedded_double_quotes() {
    assert_eq!(value(r#"f("""say "hello" world""")"#), "say \"hello\" world");
}

#[test]
fn triple_double_with_escapes() {
    assert_eq!(value(r#"f("""tab\there""")"#), "tab\there");
}

#[test]
fn empty_triple_double() {
    assert_eq!(value(r#"f("""""" )"#), "");
}

// ─── Triple single quoted ───────────────────────────────────────────────────

#[test]
fn simple_triple_single() {
    assert_eq!(value("f('''hello''')"), "hello");
}

#[test]
fn triple_single_with_embedded_single_quotes() {
    assert_eq!(value("f('''it's a test''')"), "it's a test");
}

// ─── Raw strings ────────────────────────────────────────────────────────────

#[test]
fn raw_double_quoted() {
    assert_eq!(value(r#"f(r"hello\nworld")"#), r"hello\nworld");
}

#[test]
fn raw_single_quoted() {
    assert_eq!(value(r"f(r'path\to\file')"), r"path\to\file");
}

#[test]
fn raw_triple_double_quoted() {
    assert_eq!(value(r#"f(r"""back\slash""")"#), r"back\slash");
}

#[test]
fn raw_triple_single_quoted() {
    assert_eq!(value(r"f(r'''raw\ntext''')"), r"raw\ntext");
}

#[test]
fn raw_empty_string() {
    assert_eq!(value(r#"f(r"")"#), "");
}

#[test]
fn raw_preserves_all_backslashes() {
    assert_eq!(value(r#"f(r"\n\t\r\\")"#), r"\n\t\r\\");
}

#[test]
fn raw_triple_spans_lines() {
    assert_eq!(value("f(r'''a\\b\nc''')"), "a\\b\nc");
}

#[test]
fn an_upper_case_raw_prefix_is_not_a_string() {
    assert!(parse_block(r#"f(R"x")"#).is_err());
}

// ─── Mixed string types ─────────────────────────────────────────────────────

#[test]
fn double_and_single_in_same_call() {
    assert_eq!(args(r#"f("double", 'single')"#), ["double", "single"]);
}

#[test]
fn all_string_types() {
    assert_eq!(args(r#"f("a", 'b', """c""", r"d")"#), ["a", "b", "c", "d"]);
}

#[test]
fn every_form_in_one_call() {
    let input = r#"f("1", '2', """3""", '''4''', r"5", r'6', r"""7""", r'''8''')"#;
    assert_eq!(parse_block(input), Ok(vec![Call::new("f", &["1", "2", "3", "4", "5", "6", "7", "8"])]));
}

// ─── Unterminated ───────────────────────────────────────────────────────────

#[test]
fn unterminated_strings_are_parse_errors() {
    for input in [r#"f("abc)"#, "f('abc)", r#"f("""abc")"#, "f('''abc')", r#"f(r"abc)"#, r#"f("abc\")"#] {
        assert!(parse_block(input).is_err(), "{input:?} should not parse");
    }
}
