//! The Rust adapter (R-16, R-17, R-20, R-64, R-72, R-82, R-149) and the tolerant `JUnit` reader under it. The fixtures are small
//! files in the shape of cargo-nextest's `JUnit` output. The layout of a failing testcase was observed in a real run of the
//! `scenarios` profile on the crate `tests/fixtures/nextest-red`; the file it wrote is `junit-observed.xml` there (`FORMATS.md`,
//! section 8). The panic text that decides a failure kind is the text of the `failure` element; `system-err` also holds the
//! panics a test caught.
use veral_verify::adapter::{Adapter, ScenarioText, StubText, adapter_for};
use veral_verify::closed::{FailureKind, SkipReason, TestResult};

fn rust() -> &'static dyn Adapter {
    adapter_for("rust").expect("the Rust adapter")
}

const OBSERVED: &str = include_str!("fixtures/nextest-red/junit-observed.xml");

const SUITE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- a comment is skipped -->
<testsuites name='nextest-run' tests="3" failures="1" errors="1">
  <testsuite name="crate-a::scenarios" tests="3">
    <properties><property name="unknown" value="kept out"/></properties>
    <testcase name="s_1::then_1" classname="crate-a::scenarios" time="0.001"/>
    <testcase name="s_2::then_2" classname="crate-a::scenarios">
      <error type="test error"/>
    </testcase>
    <testcase name="s_3::then_1" classname="crate-a::scenarios"><skipped/></testcase>
  </testsuite>
</testsuites>
"#;

const NOTE: &str = "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace";

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The text of a panic as libtest prints it: the header, the message, the note.
fn panic_at(name: &str, location: &str, message: &str) -> String {
    format!("thread '{name}' (1) panicked at {location}:\n{message}\n{NOTE}")
}

/// One failing testcase in the observed layout: the panic is the text of `failure`, and `system-err` holds what the test printed.
fn failing(name: &str, failure_text: &str, system_err: &str) -> String {
    format!(
        r#"<testsuites><testsuite name="crate-a::scenarios"><testcase name="{name}" classname="crate-a::scenarios"><failure message="m" type="test failure with exit code 101">{}</failure><system-err>{}</system-err></testcase></testsuite></testsuites>"#,
        escape(failure_text),
        escape(system_err)
    )
}

fn kind_of(name: &str, failure_text: &str, system_err: &str) -> Option<FailureKind> {
    let xml = failing(name, failure_text, system_err);
    let tests = rust()
        .parse_results(xml.as_bytes(), "tests/scenarios")
        .expect("a good file");
    assert_eq!(tests.len(), 1);
    assert_eq!(tests[0].result, TestResult::Fail);
    tests[0].failure_kind.clone()
}

const EQ: &str = "assertion `left == right` failed\n  left: 1\n right: 2";

#[test]
fn r64_only_an_assertion_in_the_test_s_own_scenario_file_is_a_failure_of_kind_assert() {
    let at = |name: &str, location: &str, message: &str| {
        (
            name.to_string(),
            kind_of(name, &panic_at(name, location, message), ""),
        )
    };
    let assert_kind = Some(FailureKind::Assert);
    let other = Some(FailureKind::Other);
    let cases = [
        // the two signatures of an assertion that nextest and libtest print (observed in junit-observed.xml)
        (
            at("s_1::then_1", "tests/scenarios/s_1.rs:9:5", EQ),
            assert_kind.clone(),
        ),
        (
            at(
                "s_1::then_1",
                "tests/scenarios/s_1.rs:9:5",
                "assertion failed: 1 < 0",
            ),
            assert_kind.clone(),
        ),
        (
            at(
                "s_1::then_1",
                "tests/scenarios/s_1.rs:9:5",
                "assertion `left != right` failed: Placeholder message\n  left: 1\n right: 1",
            ),
            assert_kind.clone(),
        ),
        // a folder in front of the scenario folder is allowed (a crate inside a workspace)
        (
            at(
                "s_1::then_1",
                "crate-a/tests/scenarios/s_1.rs:12:9",
                "assertion failed: x > 0",
            ),
            assert_kind,
        ),
        // an assertion in another scenario file, in a helper file, below the folder or in a folder of another name is `other`
        (at("s_1::then_1", "tests/scenarios/s_2.rs:9:5", EQ), other.clone()),
        (
            at("s_1::then_1", "tests/scenarios/helper.rs:9:5", EQ),
            other.clone(),
        ),
        (
            at("s_1::then_1", "tests/scenarios/support/mod.rs:3:9", EQ),
            other.clone(),
        ),
        (
            at("s_1::then_1", "tests/scenarios_other/s_1.rs:4:5", EQ),
            other.clone(),
        ),
        // a panic that only starts like an assertion is not one
        (
            at("s_1::then_1", "tests/scenarios/s_1.rs:9:5", "assertion: later"),
            other.clone(),
        ),
        (
            at(
                "s_1::then_1",
                "tests/scenarios/s_1.rs:9:5",
                "assertion `left == right` failed",
            ),
            other.clone(),
        ),
        (
            at("s_1::then_1", "tests/scenarios/s_1.rs:9:5", "assertion failed: "),
            other.clone(),
        ),
        (
            at(
                "s_1::then_1",
                "tests/scenarios/s_1.rs:9:5",
                "assertion `left == right` failed\nPlaceholder\n right: 2",
            ),
            other.clone(),
        ),
        (
            at(
                "s_1::then_1",
                "tests/scenarios/s_1.rs:9:5",
                "assertion `left == right` failed\n  left: 1\nPlaceholder",
            ),
            other.clone(),
        ),
        // `assert!(cond, "msg")` prints only the message, which `panic!("msg")` prints too, so it is `other`
        (
            at("s_1::then_1", "tests/scenarios/s_1.rs:9:5", "x must be positive"),
            other.clone(),
        ),
        (
            at(
                "s_2::then_1",
                "tests/scenarios/s_2.rs:4:5",
                "stub: then_1 of S-2 is not written",
            ),
            other.clone(),
        ),
        // a test with no module has no token, so no file is its own
        (at("then_1", "tests/scenarios/then_1.rs:9:5", EQ), other),
    ];
    for ((name, got), wanted) in cases {
        assert_eq!(got, wanted, "{name}");
    }
}

#[test]
fn r64_the_first_panic_of_the_failure_text_decides_in_both_orders() {
    let location = "tests/scenarios/s_1.rs:9:5";
    let stub = panic_at("s_1::then_1", location, "Placeholder early panic");
    let assertion = panic_at("s_1::then_1", location, EQ);
    assert_eq!(
        kind_of("s_1::then_1", &format!("{stub}\n\n{assertion}"), ""),
        Some(FailureKind::Other),
        "a stub panic first, then an assertion: the first decides, a scan of every panic would say assert"
    );
    assert_eq!(
        kind_of("s_1::then_1", &format!("{assertion}\n\n{stub}"), ""),
        Some(FailureKind::Assert),
        "an assertion first, then a stub panic: the first decides, so the last does not"
    );
}

#[test]
fn r64_a_panic_that_only_the_system_err_holds_does_not_make_a_failure_an_assertion() {
    let assertion = panic_at("s_1::then_1", "tests/scenarios/s_1.rs:9:5", EQ);
    assert_eq!(
        kind_of("s_1::then_1", "", &assertion),
        Some(FailureKind::Other),
        "a failure with no panic text of its own (a timeout, an abort) is other, whatever the test printed"
    );
    assert_eq!(
        kind_of("s_1::then_1", "Placeholder text with no panic header", &assertion),
        Some(FailureKind::Other)
    );
}

#[test]
fn r64_a_line_that_only_holds_the_words_panicked_at_is_not_a_panic_header() {
    let forged = "Placeholder panicked at tests/scenarios/s_1.rs:9:5:\nassertion failed: x";
    assert_eq!(kind_of("s_1::then_1", forged, ""), Some(FailureKind::Other));
}

#[test]
fn r64_r65_the_real_nextest_file_of_failing_tests_reads_as_observed() {
    let tests = rust()
        .parse_results(OBSERVED.as_bytes(), "tests/scenarios")
        .expect("the observed file");
    let seen: Vec<(String, TestResult, Option<FailureKind>)> = tests
        .iter()
        .map(|test| {
            (
                test.test_id.clone(),
                test.result.clone(),
                test.failure_kind.clone(),
            )
        })
        .collect();
    let wanted = [
        (
            "fails_by_assert_in_helper",
            TestResult::Fail,
            Some(FailureKind::Other),
        ),
        ("fails_by_assert_eq", TestResult::Fail, Some(FailureKind::Assert)),
        (
            "fails_by_assert_with_message",
            TestResult::Fail,
            Some(FailureKind::Other),
        ),
        (
            "fails_by_assert_without_message",
            TestResult::Fail,
            Some(FailureKind::Assert),
        ),
        (
            "fails_by_caught_assert_then_stub",
            TestResult::Fail,
            Some(FailureKind::Other),
        ),
        ("fails_by_bare_panic", TestResult::Fail, Some(FailureKind::Other)),
        (
            "fails_by_stub_then_caught_assert",
            TestResult::Fail,
            Some(FailureKind::Assert),
        ),
        (
            "fails_by_panic_that_imitates_an_assertion",
            TestResult::Fail,
            Some(FailureKind::Other),
        ),
        ("passes", TestResult::Pass, None),
        ("fails_by_unwrap", TestResult::Fail, Some(FailureKind::Other)),
    ];
    assert_eq!(
        seen.len(),
        wanted.len(),
        "an ignored test is not in the file: {seen:?}"
    );
    for (got, (name, result, kind)) in seen.iter().zip(wanted) {
        assert_eq!(got.0, format!("nextest-red::scenarios cases::{name}"));
        assert_eq!((got.1.clone(), got.2.clone()), (result, kind), "{name}");
    }
}

#[test]
fn r64_a_failure_with_no_text_or_an_error_element_is_a_failure_of_kind_other() {
    let tests = rust()
        .parse_results(SUITE.as_bytes(), "tests/scenarios")
        .expect("a good file");
    assert_eq!(tests.len(), 3);
    assert_eq!(tests[0].result, TestResult::Pass);
    assert_eq!(
        (tests[1].result.clone(), tests[1].failure_kind.clone()),
        (TestResult::Fail, Some(FailureKind::Other))
    );
}

#[test]
fn r16_r17_a_skipped_test_is_a_skip_with_a_reason_from_the_fixed_list_and_never_a_pass() {
    let tests = rust()
        .parse_results(SUITE.as_bytes(), "tests/scenarios")
        .expect("a good file");
    let skipped = tests
        .iter()
        .find(|test| test.test_id.ends_with("s_3::then_1"))
        .expect("the skip");
    assert_eq!(skipped.result, TestResult::Skip);
    assert_eq!(skipped.skip_reason, Some(SkipReason::Ignored));
    assert!(skipped.skip_reason.as_ref().is_some_and(SkipReason::is_known));
    assert!(skipped.failure_kind.is_none());
}

#[test]
fn r20_a_result_with_a_retry_is_refused_because_a_test_is_never_rerun() {
    for element in ["flakyFailure", "flakyError", "rerunFailure", "rerunError"] {
        let text = format!(
            r#"<testsuites><testsuite name="a"><testcase name="s_1::then_1" classname="a"><{element} type="x"/></testcase></testsuite></testsuites>"#
        );
        let refused = rust()
            .parse_results(text.as_bytes(), "tests/scenarios")
            .expect_err(element);
        assert!(refused.message().contains("retr"), "{element}: {refused}");
    }
}

#[test]
fn r148_a_result_file_that_is_not_well_formed_is_refused() {
    let bad: [(&str, &[u8]); 10] = [
        ("an empty document", b""),
        ("a document with only a comment", b"<!-- nothing -->"),
        ("text beside the root element", b"junk<testsuites/>"),
        (
            "an end tag that closes another tag",
            b"<testsuites><testsuite></testsuites></testsuite>",
        ),
        ("a tag that is never closed", b"<testsuites><testsuite>"),
        ("text that is not xml", b"this is not xml"),
        ("bytes that are not utf-8", &[0xff, 0xfe, 0x3c]),
        (
            "a testcase without a name",
            b"<testsuites><testcase classname=\"a\"/></testsuites>",
        ),
        (
            "a testcase without a class name",
            b"<testsuites><testcase name=\"a\"/></testsuites>",
        ),
        (
            "an attribute without a value",
            b"<testsuites a b=\"c\"><testcase name=\"x\" classname=\"y\"/></testsuites>",
        ),
    ];
    for (what, bytes) in bad {
        let refused = rust().parse_results(bytes, "tests/scenarios");
        assert!(refused.is_err(), "{what} is refused");
    }
}

#[test]
fn r148_a_result_file_nested_deeper_than_the_limit_is_refused_and_does_not_overflow_the_stack() {
    let deep = format!("{}{}", "<a>".repeat(5000), "</a>".repeat(5000));
    assert!(rust().parse_results(deep.as_bytes(), "tests/scenarios").is_err());
}

#[test]
fn a_result_file_with_no_testcase_is_read_as_no_test() {
    let tests = rust()
        .parse_results(
            b"<testsuites><testsuite name=\"a\"/></testsuites>",
            "tests/scenarios",
        )
        .expect("read");
    assert!(tests.is_empty(), "no test is claimed");
}

#[test]
fn r72_a_language_with_no_adapter_is_a_fault_of_the_config() {
    assert!(adapter_for("rust").is_ok());
    for language in ["kotlin", "python", "cpp", "swift", "typescript", "nonsense"] {
        let refused = adapter_for(language).err().expect(language);
        assert!(
            refused.message().contains("config") && refused.message().contains(language),
            "{refused}"
        );
    }
}

#[test]
fn r149_the_scenario_token_is_the_lowercase_id_with_underscores_and_nothing_else_is_taken() {
    assert_eq!(rust().token("S-1").expect("token"), "s_1");
    assert_eq!(rust().token("S-10").expect("token"), "s_10");
    assert_eq!(rust().file_name("s_1"), "s_1.rs");
    assert_eq!(rust().harness_line("s_1"), "mod s_1;");
    assert_eq!(rust().harness_file(), "main.rs");
    assert_eq!(rust().header_line("spec-a", "S-1"), "//! veral: spec-a:S-1");
    for id in ["1S", "", "S 1", "S/1", "S-\u{e9}", "-S", "S-1;"] {
        assert!(rust().token(id).is_err(), "`{id}` is refused");
    }
}

#[test]
fn r1_a_test_id_carries_its_scenario_token_as_the_module_segment() {
    let adapter = rust();
    assert_eq!(
        adapter.token_of_test("crate-a::scenarios s_1::then_1").as_deref(),
        Some("s_1")
    );
    assert_eq!(
        adapter
            .token_of_test("crate-a::scenarios s_1::inner::then_1")
            .as_deref(),
        Some("s_1")
    );
    assert_eq!(adapter.token_of_test("crate-a::scenarios then_1"), None);
    assert_eq!(adapter.token_of_test("s_1::then_1"), None);
    assert_eq!(adapter.token_of_test(""), None);
}

fn scenario() -> ScenarioText {
    ScenarioText {
        id: "S-1".to_string(),
        verifies: vec!["R-1".to_string(), "R-2".to_string()],
        given: vec!["Placeholder line A".to_string()],
        when: vec!["Placeholder line B".to_string()],
        then: vec!["Placeholder line C".to_string(), "Placeholder line D".to_string()],
    }
}

#[test]
fn r82_the_stub_marker_line_is_in_each_stub_and_is_found_only_as_a_whole_line() {
    let adapter = rust();
    let stub = adapter
        .stub("spec-a", &scenario(), StubText::Ids)
        .expect("a stub");
    assert!(adapter.holds_stub_marker(&stub));
    let removed: String = stub
        .lines()
        .filter(|line| !line.contains("veral-stub:"))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !adapter.holds_stub_marker(&removed),
        "a file without the marker line is not a stub"
    );
    let marker = stub
        .lines()
        .find(|line| line.contains("veral-stub:"))
        .expect("the marker line")
        .to_string();
    assert!(!adapter.holds_stub_marker(&format!("// not alone: {marker}\n")));
    assert!(
        adapter.holds_stub_marker(&format!("first\n{marker}  \nlast\n")),
        "trailing blanks do not hide it"
    );
}

#[test]
fn r70_r149_a_stub_fails_loudly_in_each_test_and_names_them_then_n_whatever_the_lines_say() {
    let adapter = rust();
    for text in [StubText::Ids, StubText::Lines] {
        let stub = adapter.stub("spec-a", &scenario(), text).expect("a stub");
        let names: Vec<&str> = stub.lines().filter_map(|line| line.strip_prefix("fn ")).collect();
        assert_eq!(names, ["then_1() {", "then_2() {"]);
        assert_eq!(stub.matches("#[test]").count(), 2);
        assert_eq!(stub.matches("panic!(").count(), 2, "each test panics");
        assert!(!stub.contains("#[ignore"), "a stub is never a skip");
        assert!(
            stub.starts_with("//! veral: spec-a:S-1\n"),
            "the header is the first line"
        );
    }
}

#[test]
fn r87_a_stub_of_ids_copies_no_scenario_line_and_a_stub_of_lines_copies_them() {
    let adapter = rust();
    let ids = adapter
        .stub("spec-a", &scenario(), StubText::Ids)
        .expect("a stub");
    for line in [
        "Placeholder line A",
        "Placeholder line B",
        "Placeholder line C",
        "Placeholder line D",
    ] {
        assert!(!ids.contains(line), "ids mode copies `{line}`");
    }
    assert!(
        ids.contains("//! verifies R-1\n") && ids.contains("//! verifies R-2\n"),
        "ids are copied"
    );
    let lines = adapter
        .stub("spec-a", &scenario(), StubText::Lines)
        .expect("a stub");
    for line in [
        "//! given Placeholder line A\n",
        "//! when  Placeholder line B\n",
        "//! then  Placeholder line C\n",
        "//! then  Placeholder line D\n",
    ] {
        assert!(lines.contains(line), "lines mode copies `{line}`");
    }
}

#[test]
fn r70_a_scenario_with_no_then_line_or_a_line_that_would_break_a_comment_gets_no_stub() {
    let adapter = rust();
    let mut without = scenario();
    without.then.clear();
    assert!(
        adapter.stub("spec-a", &without, StubText::Ids).is_err(),
        "a stub with no test is silent"
    );
    for broken in ["two\nlines", "carriage\rreturn"] {
        let mut bad = scenario();
        bad.given = vec![broken.to_string()];
        assert!(
            adapter.stub("spec-a", &bad, StubText::Lines).is_err(),
            "{broken:?}"
        );
    }
    let mut bad_verifies = scenario();
    bad_verifies.verifies = vec!["R-1\n//! extra".to_string()];
    assert!(adapter.stub("spec-a", &bad_verifies, StubText::Ids).is_err());
}

#[test]
fn r87_the_stub_text_of_a_config_is_lines_or_ids_and_nothing_else() {
    assert_eq!(StubText::parse("lines").expect("lines"), StubText::Lines);
    assert_eq!(StubText::parse("ids").expect("ids"), StubText::Ids);
    assert!(StubText::parse("Ids").is_err());
    assert!(StubText::parse("").is_err());
}
