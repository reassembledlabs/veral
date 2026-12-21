//! The config, read through `veral emit` (R-138, R-139, R-148; scenario S-47 as far as reading goes).
mod common;

use common::Scratch;
use serde_json::json;
use veral_verify::config::Config;

fn config_text(origin: &str, stubs: &str) -> String {
    format!(
        "# Placeholder config\nSpec spec-a\n    schema     specs/schema.veral\n    files      specs/a.veral\n    files      specs/b.veral\n    stubs      {stubs}\n\nRoot root-a\n    spec       spec-a\n    language   rust\n    origin     {origin}\n    scenarios  tests/scenarios\n    tree       .\n    ignore     target\n    results    target/out.xml\n\nRoot root-b\n    spec       spec-a\n    language   python\n    origin     existing\n    scenarios  other/scenarios\n    tree       other\n    tree       shared\n    harness    other/support\n    ignore     other/out.xml\n    results    other/out.xml\n"
    )
}

fn read(scratch: &Scratch, text: &str) -> Result<Config, veral_verify::refusal::Refusal> {
    let path = scratch.write("veral.config.veral", text);
    Config::read_file(&path)
}

#[test]
fn r138_the_config_is_read_through_veral_emit_so_each_root_and_spec_has_an_item_hash() {
    let scratch = Scratch::new();
    let config = read(&scratch, &config_text("new", "ids")).expect("a good config");
    let spec = config.spec("spec-a").expect("spec");
    assert_eq!(
        (spec.schema.as_str(), spec.stubs.as_str()),
        ("specs/schema.veral", "ids")
    );
    assert_eq!(spec.files, ["specs/a.veral", "specs/b.veral"]);
    let root = config.root("root-a").expect("root");
    assert_eq!(
        (root.spec.as_str(), root.language.as_str(), root.origin.as_str()),
        ("spec-a", "rust", "new")
    );
    assert_eq!(
        (
            root.tree.as_slice(),
            root.ignore.as_slice(),
            root.results.as_slice()
        ),
        (
            &[".".to_string()][..],
            &["target".to_string()][..],
            &["target/out.xml".to_string()][..]
        )
    );
    let second = config.root("root-b").expect("second root");
    assert_eq!(
        (second.tree.len(), second.harness.as_slice(), second.ignore.len()),
        (2, &["other/support".to_string()][..], 1)
    );
    for hash in [&spec.hash, &root.hash, &second.hash] {
        assert!(
            hash.starts_with("h2:") && hash.len() == 3 + 64,
            "{hash} is an h2 item hash, which only veral emit gives"
        );
    }
    assert!(config.root("none").is_none() && config.spec("none").is_none());
    assert_eq!(
        scratch.files(),
        ["veral.config.veral"],
        "the read leaves nothing in the folder of the config"
    );
}

#[test]
fn r139_s47_the_root_and_spec_item_hashes_move_with_their_own_item_only() {
    let scratch = Scratch::new();
    let base = read(&scratch, &config_text("new", "ids")).expect("base");
    let again = read(&scratch, &config_text("new", "ids")).expect("again");
    assert_eq!(base, again, "the same config gives the same hashes");
    let origin = read(&scratch, &config_text("existing", "ids")).expect("origin changed");
    assert_ne!(
        base.root("root-a").expect("root").hash,
        origin.root("root-a").expect("root").hash
    );
    assert_eq!(
        base.spec("spec-a").expect("spec").hash,
        origin.spec("spec-a").expect("spec").hash
    );
    assert_eq!(
        base.root("root-b").expect("root").hash,
        origin.root("root-b").expect("root").hash
    );
    let stubs = read(&scratch, &config_text("new", "lines")).expect("stubs changed");
    assert_ne!(
        base.spec("spec-a").expect("spec").hash,
        stubs.spec("spec-a").expect("spec").hash
    );
    assert_eq!(
        base.root("root-a").expect("root").hash,
        stubs.root("root-a").expect("root").hash
    );
    let commented = read(
        &scratch,
        &format!("# another comment\n\n{}", config_text("new", "ids")),
    )
    .expect("commented");
    assert_eq!(base, commented, "a comment and a blank line move no hash");
}

#[test]
fn r138_a_config_with_a_fault_or_without_a_file_is_refused_with_what_veral_says() {
    let scratch = Scratch::new();
    let message = read(&scratch, &config_text("new", "ids").replace("rust", "cobol"))
        .expect_err("a bad value")
        .message()
        .to_string();
    assert!(
        message.contains("veral emit ended with code 1") && message.contains("cobol"),
        "{message}"
    );
    let message = read(&scratch, "Root root-a\n    spec  spec-a\n")
        .expect_err("a missing field")
        .message()
        .to_string();
    assert!(message.contains("veral emit"), "{message}");
    assert!(Config::read_file(&scratch.path().join("absent.veral")).is_err());
    assert!(read(&scratch, "").is_err(), "an empty config is refused");
}

#[test]
fn r136_s46_a_config_with_results_inside_the_tree_and_not_ignored_is_refused_when_it_is_read() {
    let scratch = Scratch::new();
    let inside = config_text("new", "ids").replace("    ignore     other/out.xml\n", "");
    let message = read(&scratch, &inside)
        .expect_err("refused at the read")
        .message()
        .to_string();
    assert!(
        message.contains("other/out.xml") && message.contains("root-b"),
        "{message}"
    );
    let from_json = r#"{"format":"veral-spec/1","hash_scheme":"h2","items":[{"class":"Spec","id":"spec-a","hash":"h2:aa","fields":[["schema","s"],["files","f"],["stubs","ids"]]},{"class":"Root","id":"root-a","hash":"h2:bb","fields":[["spec","spec-a"],["language","rust"],["origin","new"],["scenarios","t"],["tree","."],["results","out.xml"]]}]}"#;
    assert!(
        Config::from_emitted(from_json).is_err(),
        "the emitted config is checked too, so no Config holds such a root"
    );
}

#[test]
fn r138_reading_a_config_changes_nothing_that_belongs_to_the_whole_process() {
    // The test process runs in the folder of the package, so a relative name reads `Cargo.toml` unless something moved the
    // working folder, which other readers in the process depend on (ENGINEERING 8).
    let before = std::env::current_dir().expect("the working folder");
    let scratch = Scratch::new();
    let path = scratch.write("veral.config.veral", &config_text("new", "ids"));
    let readers: Vec<_> = (0..4)
        .map(|_| {
            let path = path.clone();
            std::thread::spawn(move || (0..25).all(|_| Config::read_file(&path).is_ok()))
        })
        .collect();
    let mut relative_reads_failed = 0;
    for _ in 0..400 {
        if std::fs::read_to_string("Cargo.toml").is_err() {
            relative_reads_failed += 1;
        }
    }
    for reader in readers {
        assert!(
            reader.join().expect("a reader"),
            "every read of the config worked"
        );
    }
    assert_eq!(
        relative_reads_failed, 0,
        "a relative name kept meaning the same file"
    );
    assert_eq!(std::env::current_dir().expect("the working folder"), before);
}

#[test]
fn r138_a_refusal_from_veral_names_the_file_that_was_read() {
    let scratch = Scratch::new();
    let path = scratch.write(
        "my-settings.veral",
        &config_text("new", "ids").replace("rust", "cobol"),
    );
    let message = Config::read_file(&path)
        .expect_err("a bad value")
        .message()
        .to_string();
    assert!(
        message.contains(&path.display().to_string()) && !message.contains("config.veral:"),
        "{message}"
    );
}

#[test]
fn r148_a_config_that_holds_no_root_or_no_spec_is_refused() {
    let scratch = Scratch::new();
    let only_spec = "Spec spec-a\n    schema  s.veral\n    files   a.veral\n    stubs   ids\n";
    assert!(
        read(&scratch, only_spec)
            .expect_err("no Root")
            .message()
            .contains("at least one Spec and one Root")
    );
}

#[test]
fn r148_emitted_config_json_that_lacks_a_field_the_binder_reads_is_refused() {
    let item = |class: &str, id: &str, fields: serde_json::Value| json!({"class": class, "id": id, "hash": "h2:aa", "fields": fields});
    let spec = item(
        "Spec",
        "spec-a",
        json!([["schema", "s.veral"], ["files", "a.veral"], ["stubs", "ids"]]),
    );
    let root_fields = json!([
        ["spec", "spec-a"],
        ["language", "rust"],
        ["origin", "new"],
        ["scenarios", "t"],
        ["tree", "."],
        ["ignore", "r"],
        ["results", "r"]
    ]);
    let good = json!({"format": "veral-spec/1", "hash_scheme": "h2", "items": [spec.clone(), item("Root", "root-a", root_fields.clone())]});
    assert!(Config::from_emitted(&good.to_string()).is_ok());
    for name in ["spec", "language", "origin", "scenarios", "tree", "results"] {
        let fields: Vec<_> = root_fields
            .as_array()
            .expect("list")
            .iter()
            .filter(|pair| pair[0] != name)
            .cloned()
            .collect();
        let broken = json!({"format": "veral-spec/1", "hash_scheme": "h2", "items": [spec.clone(), item("Root", "root-a", json!(fields))]});
        let message = Config::from_emitted(&broken.to_string())
            .expect_err("refused")
            .message()
            .to_string();
        assert!(message.contains(name), "{message}");
    }
    for name in ["schema", "files", "stubs"] {
        let fields: Vec<_> = spec["fields"]
            .as_array()
            .expect("list")
            .iter()
            .filter(|pair| pair[0] != name)
            .cloned()
            .collect();
        let broken = json!({"format": "veral-spec/1", "hash_scheme": "h2", "items": [item("Spec", "spec-a", json!(fields)), item("Root", "root-a", root_fields.clone())]});
        assert!(
            Config::from_emitted(&broken.to_string()).is_err(),
            "a Spec without `{name}` is refused"
        );
    }
    let unknown = json!({"format": "veral-spec/2", "hash_scheme": "h2", "items": []});
    assert!(
        Config::from_emitted(&unknown.to_string()).is_err(),
        "the gate applies to the emitted config too"
    );
}
