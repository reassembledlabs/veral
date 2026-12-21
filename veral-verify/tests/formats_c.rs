//! `FORMATS.md`, sections 8 and 9, against the code of stage C: each example in a block marked `example <name>` is what the code
//! writes or reads, and the limits that the text names are the limits of the code.
use veral_verify::adapter::{Adapter, ScenarioText, StubText, adapter_for};
use veral_verify::closed::RedKind;
use veral_verify::redkind::red_line;

const DOCUMENT: &str = include_str!("../FORMATS.md");
const NEXTEST: &str = include_str!("../../.config/nextest.toml");

/// The text of the block marked `example <name>` in `FORMATS.md`, without its fence lines.
fn example(name: &str) -> String {
    let start = format!("```example {name}\n");
    let from = DOCUMENT
        .find(&start)
        .unwrap_or_else(|| panic!("FORMATS.md has no block `example {name}`"))
        + start.len();
    let length = DOCUMENT[from..].find("\n```").expect("the block is closed");
    DOCUMENT[from..from + length].to_string()
}

fn rust() -> &'static dyn Adapter {
    adapter_for("rust").expect("the Rust adapter")
}

fn scenario(given: &[&str], when: &[&str]) -> ScenarioText {
    let own = |lines: &[&str]| lines.iter().map(ToString::to_string).collect::<Vec<_>>();
    ScenarioText {
        id: "S-1".to_string(),
        verifies: own(&["R-1", "R-2"]),
        given: own(given),
        when: own(when),
        then: own(&["Placeholder line C", "Placeholder line D"]),
    }
}

#[test]
fn the_stub_of_ids_is_the_example_of_the_document() {
    let stub = rust()
        .stub("spec-a", &scenario(&[], &[]), StubText::Ids)
        .expect("a stub");
    assert_eq!(format!("{}\n", example("stub-ids")), stub);
}

#[test]
fn the_stub_of_lines_is_the_example_of_the_document() {
    let mut one = scenario(&["Placeholder line A"], &["Placeholder line B"]);
    one.verifies.truncate(1);
    one.then.truncate(1);
    let stub = rust().stub("spec-a", &one, StubText::Lines).expect("a stub");
    assert_eq!(format!("{}\n", example("stub-lines")), stub);
}

#[test]
fn the_marker_line_the_harness_line_and_the_test_id_are_the_examples_of_the_document() {
    let stub = rust()
        .stub("spec-a", &scenario(&[], &[]), StubText::Ids)
        .expect("a stub");
    assert_eq!(
        stub.lines().nth(1).expect("the second line"),
        example("stub-marker")
    );
    assert_eq!(rust().harness_line("s_1"), example("rust-harness-line"));
    let xml = r#"<testsuites><testsuite><testcase name="s_1::then_1" classname="crate-a::scenarios"/></testsuite></testsuites>"#;
    let tests = rust()
        .parse_results(xml.as_bytes(), "tests/scenarios")
        .expect("read");
    assert_eq!(tests[0].test_id, example("rust-test-id"));
}

#[test]
fn the_red_line_is_the_example_of_the_document() {
    let kinds = [RedKind::Tdd, RedKind::Demo, RedKind::None, RedKind::Tdd];
    assert_eq!(red_line(&kinds), example("red-line"));
}

#[test]
fn the_nextest_profile_of_the_document_is_in_the_repository_config() {
    assert!(
        NEXTEST.contains(&example("nextest-profile")),
        "the profile in .config/nextest.toml is the one in FORMATS.md"
    );
}

#[test]
fn a_result_file_may_nest_64_levels_and_not_65() {
    let nested = |depth: usize| format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth));
    assert!(
        rust()
            .parse_results(nested(64).as_bytes(), "tests/scenarios")
            .is_ok()
    );
    assert!(
        rust()
            .parse_results(nested(65).as_bytes(), "tests/scenarios")
            .is_err()
    );
}
