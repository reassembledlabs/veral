//! The public model API (`veral_core::model`): the error of a parse carries the name of the file it was given, and shows it.
use veral_core::model::{parse_data, parse_schema};

#[test]
fn a_parse_error_carries_the_name_of_the_file_and_shows_it() {
    let error = parse_data("stray.veral", "    word  x\n").expect_err("a field line with no block above it");
    assert_eq!(error.file(), "stray.veral");
    assert!(error.to_string().contains("stray.veral:1:5"), "{error}");

    let error = parse_schema("bad.veral", "thing Item\n").expect_err("an unknown keyword");
    assert_eq!(error.file(), "bad.veral");
    assert!(
        error.to_string().starts_with("error: syntax\n  bad.veral:1:1\n"),
        "{error}"
    );
    assert_eq!(error.faults()[0].line, 1);
}
