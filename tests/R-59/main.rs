//! R-59 Block extraction: fenced pytool blocks are found in a response and parsed one by one.

use faihelpers::pytool::extract;
use faihelpers::Call;

#[test]
fn a_closed_block_yields_its_calls() {
    let response = "Doing it now.\n```pytool\nhello_world()\nfoo(\"x\")\n```\nDone.";
    let extraction = extract(response);
    assert_eq!(extraction.calls, [Call::new("hello_world", &[]), Call::new("foo", &["x"])]);
    assert!(extraction.parse_errors.is_empty());
}

#[test]
fn an_unterminated_block_runs_to_the_end() {
    let extraction = extract("Here:\n```pytool\nfinish(\"done\")\n");
    assert_eq!(extraction.calls, [Call::new("finish", &["done"])]);
}

#[test]
fn calls_come_from_every_block_in_order_the_last_unterminated() {
    let response = "```pytool\na()\n```\ntext between\n```pytool\nb()\nc()";
    let extraction = extract(response);
    assert_eq!(extraction.calls, [Call::new("a", &[]), Call::new("b", &[]), Call::new("c", &[])]);
}

#[test]
fn fences_with_another_label_are_ignored() {
    let response = "```python\nignored()\n```\n```\nalso_ignored()\n```\n```pytool\nkept()\n```";
    assert_eq!(extract(response).calls, [Call::new("kept", &[])]);
}

#[test]
fn the_label_is_matched_in_any_letter_case() {
    assert_eq!(extract("```PyTool\nkept()\n```").calls, [Call::new("kept", &[])]);
}

#[test]
fn whitespace_may_follow_the_label() {
    assert_eq!(extract("```pytool   \nkept()\n```").calls, [Call::new("kept", &[])]);
}

#[test]
fn a_label_with_other_text_on_its_line_opens_nothing() {
    let extraction = extract("```pytool please\nnot_run()\n```");
    assert!(extraction.calls.is_empty());
    assert!(extraction.parse_errors.is_empty());
}

#[test]
fn a_label_at_the_very_end_opens_nothing() {
    let extraction = extract("text ```pytool");
    assert!(extraction.calls.is_empty());
    assert!(extraction.parse_errors.is_empty());
}

#[test]
fn a_fence_inside_a_string_closes_the_block() {
    let extraction = extract("```pytool\nf(\"a ``` b\")\n```");
    assert!(extraction.calls.is_empty());
    assert_eq!(extraction.parse_errors.len(), 1);
}

#[test]
fn a_block_that_fails_yields_one_parse_error_beside_the_others() {
    let response = "```pytool\ngood()\n```\n```pytool\nbad(42)\nworse(x)\n```\n```pytool\nalso_good()\n```";
    let extraction = extract(response);
    assert_eq!(extraction.calls, [Call::new("good", &[]), Call::new("also_good", &[])]);
    assert_eq!(extraction.parse_errors.len(), 1);
    assert!(extraction.parse_errors[0].starts_with("line 1, column 5: expected "), "{:?}", extraction.parse_errors);
}

#[test]
fn a_response_with_no_block_has_nothing() {
    let extraction = extract("Just prose, and hello_world() inline.");
    assert!(extraction.calls.is_empty());
    assert!(extraction.parse_errors.is_empty());
}
