//! `stubs` (R-1, R-70, R-71, R-72, R-82, R-87, R-88, R-149): a file for each scenario with none, never an overwrite, with the line
//! of the harness that includes it. A stub that cannot be written changes nothing else.
mod common;

use common::{Scratch, config_text, scenario_item, spec_text};
use serde_json::Value;
use veral_verify::config::Config;
use veral_verify::refusal::Refusal;
use veral_verify::spec::SpecJson;
use veral_verify::stubs::{StubReport, claimed_tokens, write_stubs};

/// A config folder `cfg` in a scratch folder, with the config written, and the config read.
fn project(scratch: &Scratch, stubs: &str, language: &str) -> Config {
    let path = scratch.write("cfg/veral.config.veral", &config_text(stubs, language));
    Config::read_file(&path).expect("a good config")
}

fn stubs(scratch: &Scratch, config: &Config, scenarios: &[Value]) -> Result<StubReport, Refusal> {
    let compiled = SpecJson::read(&spec_text(scenarios)).expect("a good spec.json");
    let root = config.root("root-a").expect("root");
    let spec = config.spec("spec-a").expect("spec");
    write_stubs(&scratch.path().join("cfg"), root, spec, &compiled)
}

fn two_scenarios() -> Vec<Value> {
    vec![
        scenario_item(
            "S-1",
            &["Placeholder line A"],
            "Placeholder line B",
            &["Placeholder line C"],
        ),
        scenario_item(
            "S-2",
            &[],
            "Placeholder line E",
            &["Placeholder line F", "Placeholder line G", "Placeholder line H"],
        ),
    ]
}

fn read(scratch: &Scratch, relative: &str) -> String {
    std::fs::read_to_string(scratch.path().join(relative)).expect("the file is there")
}

#[test]
fn r70_a_stub_is_written_for_each_scenario_with_no_file_and_it_fails_loudly() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    let report = stubs(&scratch, &config, &two_scenarios()).expect("stubs");
    assert_eq!(report.written, ["S-1", "S-2"]);
    assert!(report.kept.is_empty(), "nothing is kept");
    let first = read(&scratch, "cfg/tests/scenarios/s_1.rs");
    assert!(first.starts_with("//! veral: spec-a:S-1\n"));
    assert_eq!(first.matches("panic!(").count(), 1);
    assert_eq!(
        read(&scratch, "cfg/tests/scenarios/s_2.rs")
            .matches("panic!(")
            .count(),
        3
    );
}

#[test]
fn r71_an_existing_scenario_file_is_never_overwritten_and_is_reported_as_kept() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    scratch.write(
        "cfg/tests/scenarios/s_1.rs",
        "//! veral: spec-a:S-1\n// an author wrote this\n",
    );
    let report = stubs(&scratch, &config, &two_scenarios()).expect("stubs");
    assert_eq!(
        (report.written.as_slice(), report.kept.as_slice()),
        (&["S-2".to_string()][..], &["S-1".to_string()][..])
    );
    assert_eq!(
        read(&scratch, "cfg/tests/scenarios/s_1.rs"),
        "//! veral: spec-a:S-1\n// an author wrote this\n"
    );
    let again = stubs(&scratch, &config, &two_scenarios()).expect("a second run");
    assert!(again.written.is_empty(), "a second run writes nothing");
}

#[cfg(unix)]
#[test]
fn r71_a_link_at_the_name_of_a_scenario_file_is_never_followed_or_replaced() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    let target = scratch.write("outside.txt", "outside text");
    std::fs::create_dir_all(scratch.path().join("cfg/tests/scenarios")).expect("folder");
    std::os::unix::fs::symlink(&target, scratch.path().join("cfg/tests/scenarios/s_1.rs")).expect("link");
    let report = stubs(&scratch, &config, &two_scenarios()).expect("stubs");
    assert_eq!(report.kept, ["S-1"]);
    assert_eq!(std::fs::read_to_string(&target).expect("read"), "outside text");
}

#[test]
fn r87_stubs_ids_copy_no_scenario_line_and_stubs_lines_copy_them() {
    let ids = Scratch::new();
    stubs(&ids, &project(&ids, "ids", "rust"), &two_scenarios()).expect("stubs");
    let text = read(&ids, "cfg/tests/scenarios/s_1.rs");
    assert!(
        !text.contains("Placeholder line"),
        "ids mode copies no line: {text}"
    );
    let lines = Scratch::new();
    stubs(&lines, &project(&lines, "lines", "rust"), &two_scenarios()).expect("stubs");
    let text = read(&lines, "cfg/tests/scenarios/s_1.rs");
    assert!(
        text.contains("//! given Placeholder line A\n") && text.contains("//! then  Placeholder line C\n"),
        "{text}"
    );
}

#[test]
fn r149_stubs_ids_name_each_test_then_n_for_the_number_of_its_then_line() {
    let scratch = Scratch::new();
    stubs(&scratch, &project(&scratch, "ids", "rust"), &two_scenarios()).expect("stubs");
    let names: Vec<String> = read(&scratch, "cfg/tests/scenarios/s_2.rs")
        .lines()
        .filter_map(|line| {
            line.strip_prefix("fn ")
                .map(|rest| rest.trim_end_matches(" {").to_string())
        })
        .collect();
    assert_eq!(names, ["then_1()", "then_2()", "then_3()"]);
}

#[test]
fn r88_a_stub_comes_with_its_harness_line_and_the_harness_keeps_what_it_held() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    scratch.write("cfg/tests/scenarios/main.rs", "mod support;\n");
    stubs(&scratch, &config, &two_scenarios()).expect("stubs");
    assert_eq!(
        read(&scratch, "cfg/tests/scenarios/main.rs"),
        "mod support;\nmod s_1;\nmod s_2;\n"
    );
}

#[test]
fn r88_a_harness_that_is_new_or_has_no_final_newline_is_written_whole() {
    let fresh = Scratch::new();
    stubs(&fresh, &project(&fresh, "ids", "rust"), &two_scenarios()).expect("stubs");
    assert_eq!(
        read(&fresh, "cfg/tests/scenarios/main.rs"),
        "mod s_1;\nmod s_2;\n"
    );
    let cut = Scratch::new();
    let config = project(&cut, "ids", "rust");
    cut.write("cfg/tests/scenarios/main.rs", "mod support;");
    stubs(&cut, &config, &two_scenarios()).expect("stubs");
    assert_eq!(
        read(&cut, "cfg/tests/scenarios/main.rs"),
        "mod support;\nmod s_1;\nmod s_2;\n"
    );
}

#[test]
fn r88_a_run_after_a_stop_between_the_harness_and_the_stub_writes_the_stub_and_no_second_line() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    scratch.write("cfg/tests/scenarios/main.rs", "mod s_1;\n");
    let report = stubs(&scratch, &config, &two_scenarios()).expect("stubs");
    assert_eq!(report.written, ["S-1", "S-2"]);
    assert_eq!(
        read(&scratch, "cfg/tests/scenarios/main.rs"),
        "mod s_1;\nmod s_2;\n"
    );
}

#[cfg(unix)]
#[test]
fn r88_a_harness_file_that_is_a_link_is_refused_and_no_stub_is_written() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    let real = scratch.write("real-main.rs", "mod support;\n");
    std::fs::create_dir_all(scratch.path().join("cfg/tests/scenarios")).expect("folder");
    std::os::unix::fs::symlink(&real, scratch.path().join("cfg/tests/scenarios/main.rs")).expect("link");
    let refused = stubs(&scratch, &config, &two_scenarios()).expect_err("a link");
    assert!(refused.message().contains("not a regular file"), "{refused}");
    assert_eq!(std::fs::read_to_string(&real).expect("read"), "mod support;\n");
    assert!(!scratch.path().join("cfg/tests/scenarios/s_1.rs").exists());
}

#[test]
fn r82_a_stub_holds_the_marker_line_until_an_implementer_removes_it() {
    let scratch = Scratch::new();
    stubs(&scratch, &project(&scratch, "ids", "rust"), &two_scenarios()).expect("stubs");
    let adapter = veral_verify::adapter::adapter_for("rust").expect("adapter");
    assert!(adapter.holds_stub_marker(&read(&scratch, "cfg/tests/scenarios/s_1.rs")));
}

#[test]
fn r72_a_root_whose_language_has_no_adapter_gets_no_stub() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "kotlin");
    let refused = stubs(&scratch, &config, &two_scenarios()).expect_err("no adapter");
    assert!(refused.message().contains("kotlin"), "{refused}");
    assert!(
        scratch.files().iter().all(|file| !file.contains("scenarios")),
        "{:?}",
        scratch.files()
    );
}

#[test]
fn r70_a_scenario_that_cannot_be_stubbed_stops_everything_before_the_first_write() {
    let cases: [(&str, Vec<Value>); 4] = [
        (
            "no then line",
            vec![scenario_item("S-1", &[], "Placeholder line B", &[])],
        ),
        (
            "a token that is not a name",
            vec![scenario_item(
                "1-S",
                &[],
                "Placeholder line B",
                &["Placeholder line C"],
            )],
        ),
        (
            "two ids with one token",
            vec![
                scenario_item("S-1", &[], "Placeholder line B", &["Placeholder line C"]),
                scenario_item("S_1", &[], "Placeholder line B", &["Placeholder line C"]),
            ],
        ),
        (
            "a later scenario that is bad",
            vec![
                scenario_item("S-1", &[], "Placeholder line B", &["Placeholder line C"]),
                scenario_item("S-2", &[], "Placeholder line B", &[]),
            ],
        ),
    ];
    for (what, scenarios) in cases {
        let scratch = Scratch::new();
        let config = project(&scratch, "ids", "rust");
        assert!(stubs(&scratch, &config, &scenarios).is_err(), "{what}");
        assert!(
            scratch.files().iter().all(|file| !file.contains("scenarios")),
            "{what}: nothing is written: {:?}",
            scratch.files()
        );
    }
}

#[test]
fn r148_stubs_for_the_compiled_form_of_another_spec_are_refused() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    let other = spec_text(&two_scenarios()).replace("\"spec\":\"spec-a\"", "\"spec\":\"spec-z\"");
    let compiled = SpecJson::read(&other).expect("a good spec.json");
    let refused = write_stubs(
        &scratch.path().join("cfg"),
        config.root("root-a").expect("root"),
        config.spec("spec-a").expect("spec"),
        &compiled,
    )
    .expect_err("another spec");
    assert!(refused.message().contains("spec-z"), "{refused}");
    assert!(scratch.files().iter().all(|file| !file.contains("scenarios")));
}

#[test]
fn r135_a_scenario_folder_that_leaves_the_config_folder_is_refused_and_nothing_is_written() {
    let scratch = Scratch::new();
    let text = config_text("ids", "rust").replace("tests/scenarios", "../elsewhere");
    let path = scratch.write("cfg/veral.config.veral", &text);
    let config = Config::read_file(&path).expect("the config itself is well formed");
    let refused = stubs(&scratch, &config, &two_scenarios()).expect_err("outside");
    assert!(refused.message().contains(".."), "{refused}");
    assert!(!scratch.path().join("elsewhere").exists());
}

#[cfg(unix)]
#[test]
fn r135_a_scenario_folder_that_is_a_link_to_outside_is_refused_and_nothing_is_written() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    std::fs::create_dir_all(scratch.path().join("outside")).expect("folder");
    std::fs::create_dir_all(scratch.path().join("cfg/tests")).expect("folder");
    std::os::unix::fs::symlink(
        scratch.path().join("outside"),
        scratch.path().join("cfg/tests/scenarios"),
    )
    .expect("link");
    let refused = stubs(&scratch, &config, &two_scenarios()).expect_err("outside");
    assert!(
        refused.message().contains("outside the folder of the config"),
        "{refused}"
    );
    assert!(
        std::fs::read_dir(scratch.path().join("outside"))
            .expect("read")
            .next()
            .is_none()
    );
}

#[test]
fn r1_a_scenario_file_claims_only_through_its_name_and_a_header_that_agree_with_the_spec() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    scratch.write("cfg/tests/scenarios/s_1.rs", "//! veral: spec-a:S-1\n");
    scratch.write("cfg/tests/scenarios/s_2.rs", "//! veral: spec-a:S-1\n");
    scratch.write("cfg/tests/scenarios/s_3.rs", "// no header\n");
    scratch.write("cfg/tests/scenarios/s_4.rs", "//! veral: spec-z:S-4\n");
    scratch.write("cfg/tests/scenarios/s_9.rs", "//! veral: spec-a:S-9\n");
    scratch.write("cfg/tests/scenarios/notes.txt", "//! veral: spec-a:S-1\n");
    let scenarios: Vec<Value> = ["S-1", "S-2", "S-3", "S-4"]
        .iter()
        .map(|id| scenario_item(id, &[], "Placeholder line B", &["Placeholder line C"]))
        .collect();
    let compiled = SpecJson::read(&spec_text(&scenarios)).expect("spec.json");
    let claims = claimed_tokens(
        &scratch.path().join("cfg"),
        config.root("root-a").expect("root"),
        &compiled,
    )
    .expect("claims");
    let seen: Vec<(&str, &str)> = claims
        .iter()
        .map(|(token, id)| (token.as_str(), id.as_str()))
        .collect();
    assert_eq!(seen, [("s_1", "S-1")]);
}

#[test]
fn r1_a_root_with_no_scenario_folder_claims_nothing() {
    let scratch = Scratch::new();
    let config = project(&scratch, "ids", "rust");
    let compiled = SpecJson::read(&spec_text(&two_scenarios())).expect("spec.json");
    let claims = claimed_tokens(
        &scratch.path().join("cfg"),
        config.root("root-a").expect("root"),
        &compiled,
    )
    .expect("claims");
    assert!(claims.is_empty(), "nothing is claimed");
}
