//! R-57 Pytool grammar: function calls with string-literal arguments only. Ports the
//! call, name, comment, whitespace, error and realistic cases of
//! browser/js/pytool/test_pytool_parser.html.

use faihelpers::pytool::parse_block;
use faihelpers::Call;

fn calls(expected: &[(&str, &[&str])]) -> Vec<Call> {
    expected.iter().map(|(name, args)| Call::new(name, args)).collect()
}

fn parses(input: &str, expected: &[(&str, &[&str])]) {
    assert_eq!(parse_block(input), Ok(calls(expected)), "input {input:?}");
}

fn fails(input: &str) -> String {
    parse_block(input).expect_err(&format!("{input:?} should not parse"))
}

// ─── Basic function calls ───────────────────────────────────────────────────

#[test]
fn no_arg_function_call() {
    parses("hello_world()", &[("hello_world", &[])]);
}

#[test]
fn single_string_arg() {
    parses(r#"greet("hello")"#, &[("greet", &["hello"])]);
}

#[test]
fn multiple_string_args() {
    parses(r#"cmd("a", "b", "c")"#, &[("cmd", &["a", "b", "c"])]);
}

#[test]
fn trailing_comma_allowed() {
    parses(r#"cmd("a", "b",)"#, &[("cmd", &["a", "b"])]);
}

#[test]
fn multiple_function_calls() {
    parses("foo(\"x\")\nbar(\"y\")", &[("foo", &["x"]), ("bar", &["y"])]);
}

#[test]
fn calls_need_no_separator() {
    parses("foo()bar()", &[("foo", &[]), ("bar", &[])]);
}

#[test]
fn empty_input_returns_empty_list() {
    parses("", &[]);
}

#[test]
fn whitespace_only_returns_empty_list() {
    parses("   \n  \n  ", &[]);
}

// ─── Function names ─────────────────────────────────────────────────────────

#[test]
fn underscore_in_name() {
    parses(r#"docmem_create("test")"#, &[("docmem_create", &["test"])]);
}

#[test]
fn hyphen_in_name() {
    parses(r#"append-child("node")"#, &[("append-child", &["node"])]);
}

#[test]
fn mixed_hyphen_and_underscore() {
    parses(r#"docmem_create-node("a")"#, &[("docmem_create-node", &["a"])]);
}

#[test]
fn leading_underscore() {
    parses("_private()", &[("_private", &[])]);
}

#[test]
fn name_with_digits() {
    parses("step2_run()", &[("step2_run", &[])]);
}

// ─── Comments ───────────────────────────────────────────────────────────────

#[test]
fn standalone_comment_line() {
    parses("# this is a comment\nhello_world()", &[("hello_world", &[])]);
}

#[test]
fn inline_comment_after_call() {
    parses("hello_world() # greeting", &[("hello_world", &[])]);
}

#[test]
fn comment_between_calls() {
    parses("foo()\n# middle comment\nbar()", &[("foo", &[]), ("bar", &[])]);
}

#[test]
fn comment_between_args() {
    parses("f(\n  \"a\",\n  # comment\n  \"b\"\n)", &[("f", &["a", "b"])]);
}

#[test]
fn only_comments_returns_empty() {
    parses("# just a comment\n# another one", &[]);
}

#[test]
fn a_hash_inside_a_string_is_not_a_comment() {
    parses(r##"f("# not a comment")"##, &[("f", &["# not a comment"])]);
}

// ─── Whitespace handling ────────────────────────────────────────────────────

#[test]
fn spaces_around_parens() {
    parses(r#"f(  "a"  ,  "b"  )"#, &[("f", &["a", "b"])]);
}

#[test]
fn newlines_between_args() {
    parses("f(\n\"a\",\n\"b\"\n)", &[("f", &["a", "b"])]);
}

#[test]
fn space_between_name_and_paren() {
    parses(r#"f ("a")"#, &[("f", &["a"])]);
}

#[test]
fn leading_and_trailing_whitespace() {
    parses("\n\n  foo()  \n\n", &[("foo", &[])]);
}

// ─── Error cases ────────────────────────────────────────────────────────────

#[test]
fn missing_parens_is_a_parse_error() {
    fails("hello_world");
}

#[test]
fn bare_word_arg_fails() {
    fails("f(bare)");
}

#[test]
fn kwarg_fails() {
    fails(r#"f(key="value")"#);
}

#[test]
fn number_arg_fails() {
    fails("f(42)");
}

#[test]
fn nested_call_fails() {
    fails(r#"f(g("x"))"#);
}

#[test]
fn missing_comma_fails() {
    fails(r#"f("a" "b")"#);
}

#[test]
fn an_error_names_line_column_expected_and_found() {
    let message = fails("foo()\nf(42)");
    assert!(message.starts_with("line 2, column 3: expected one of "), "{message}");
    assert!(message.contains(r#""'''""#), "{message}");
    assert!(message.ends_with(" but found '4'"), "{message}");
}

#[test]
fn an_error_at_the_end_says_end_of_input() {
    let message = fails("hello_world");
    assert!(message.starts_with("line 1, column 12: expected "), "{message}");
    assert!(message.ends_with(" but found end of input"), "{message}");
}

// ─── Realistic usage ────────────────────────────────────────────────────────

#[test]
fn realistic_docmem_create() {
    parses(r#"docmem_create("my-notes")"#, &[("docmem_create", &["my-notes"])]);
}

#[test]
fn realistic_docmem_create_node_with_content() {
    parses(
        "docmem_create_node(\"append-child\", \"abc123\", \"note\", \"topic\", \"general\", \"\"\"This is\nsome content\"\"\")",
        &[("docmem_create_node", &["append-child", "abc123", "note", "topic", "general", "This is\nsome content"])],
    );
}

#[test]
fn realistic_delegate_task() {
    let text = "Search all docmems for nodes related to authentication and summarize your findings.";
    parses(&format!("delegate(\"{text}\")"), &[("delegate", &[text])]);
}

#[test]
fn realistic_complete_with_summary() {
    let text = "I found 3 authentication-related nodes and created a summary.";
    parses(&format!("complete(\"{text}\")"), &[("complete", &[text])]);
}

#[test]
fn realistic_multiple_operations_in_sequence() {
    parses(
        "docmem_create(\"project\")\n\
         docmem_create_node(\"append-child\", \"project\", \"section\", \"name\", \"intro\", \"Introduction\")\n\
         docmem_create_node(\"append-child\", \"project\", \"section\", \"name\", \"body\", \"Main content\")",
        &[
            ("docmem_create", &["project"]),
            ("docmem_create_node", &["append-child", "project", "section", "name", "intro", "Introduction"]),
            ("docmem_create_node", &["append-child", "project", "section", "name", "body", "Main content"]),
        ],
    );
}
