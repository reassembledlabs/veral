//! The tree fingerprint (R-135, R-136, R-137; scenario S-46).
mod common;

use common::Scratch;
use std::path::Path;
use veral_verify::config::RootDecl;
use veral_verify::fingerprint::{
    Fingerprint, Outside, check_results, checked_fingerprint, fingerprint, ignore_line,
};
use veral_verify::hash::h2;

fn root(tree: &[&str], ignore: &[&str], results: &[&str]) -> RootDecl {
    let own = |list: &[&str]| list.iter().map(ToString::to_string).collect::<Vec<_>>();
    RootDecl {
        id: "root-a".to_string(),
        spec: "spec-a".to_string(),
        language: "rust".to_string(),
        origin: "new".to_string(),
        scenarios: "tests/scenarios".to_string(),
        tree: own(tree),
        ignore: own(ignore),
        harness: Vec::new(),
        results: own(results),
        hash: "h2:root".to_string(),
    }
}

/// A folder with a source file, a result file and a record.
fn project() -> Scratch {
    let scratch = Scratch::new();
    scratch.write("src/a.txt", "Placeholder line A");
    scratch.write("src/b.txt", "Placeholder line B");
    scratch.write("target/out.xml", "Placeholder result");
    scratch.write("records/job.json", "Placeholder record");
    scratch
}

fn take(scratch: &Scratch, root: &RootDecl) -> Fingerprint {
    let outside = Outside {
        record_folder: &scratch.path().join("records"),
    };
    fingerprint(scratch.path(), root, outside).expect("a fingerprint")
}

#[test]
fn r135_s46_the_result_paths_and_the_record_folder_are_outside_every_fingerprint() {
    let scratch = project();
    let unignored = root(&["."], &[], &["target/out.xml"]);
    let before = take(&scratch, &unignored).value;
    for (path, text) in [
        ("target/out.xml", "Placeholder result, changed"),
        ("records/job.json", "Placeholder record, changed"),
        ("records/new.json", "Placeholder new record"),
    ] {
        scratch.write(path, text);
        assert_eq!(
            take(&scratch, &unignored).value,
            before,
            "a change to {path} moves nothing"
        );
    }
    scratch.write("src/a.txt", "Placeholder line A, changed");
    assert_ne!(
        take(&scratch, &unignored).value,
        before,
        "a change to a source file moves the fingerprint"
    );
}

#[test]
fn r135_a_result_folder_is_outside_with_everything_under_it() {
    let scratch = project();
    let folder_root = root(&["."], &[], &["target"]);
    let before = take(&scratch, &folder_root).value;
    scratch.write("target/deeper/more.xml", "Placeholder");
    assert_eq!(take(&scratch, &folder_root).value, before);
}

#[test]
fn r135_the_declared_ignores_are_outside_too_and_a_wider_tree_than_ignored_is_inside() {
    let scratch = project();
    let ignoring = root(&["."], &["src/b.txt"], &["target/out.xml"]);
    let before = take(&scratch, &ignoring).value;
    scratch.write("src/b.txt", "Placeholder line B, changed");
    assert_eq!(take(&scratch, &ignoring).value, before);
    scratch.write("src/a.txt", "Placeholder line A, changed");
    assert_ne!(take(&scratch, &ignoring).value, before);
}

#[test]
fn the_fingerprint_is_the_hash_of_the_sorted_pairs_of_path_and_file_hash() {
    let scratch = Scratch::new();
    scratch.write("a.txt", "x");
    scratch.write("dir/b.txt", "y");
    let outside = Outside {
        record_folder: Path::new("/nowhere/records"),
    };
    let taken = fingerprint(scratch.path(), &root(&["."], &[], &["r.xml"]), outside).expect("fingerprint");
    assert_eq!(
        h2(b"x"),
        "h2:2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881"
    );
    let expected = format!("a.txt\0{}\ndir/b.txt\0{}\n", h2(b"x"), h2(b"y"));
    assert_eq!(taken.value, h2(expected.as_bytes()));
}

#[test]
fn the_fingerprint_follows_content_and_path_and_not_the_order_of_the_tree_paths() {
    let scratch = project();
    let one = take(&scratch, &root(&["src"], &[], &["target/out.xml"])).value;
    let both_ways = take(&scratch, &root(&["src", "src/a.txt"], &[], &["target/out.xml"])).value;
    assert_eq!(one, both_ways, "a file named twice counts once");
    std::fs::rename(scratch.path().join("src/a.txt"), scratch.path().join("src/c.txt")).expect("rename");
    assert_ne!(
        take(&scratch, &root(&["src"], &[], &["target/out.xml"])).value,
        one,
        "a renamed file moves it"
    );
}

#[test]
fn r136_s46_results_inside_the_tree_and_not_ignored_are_refused() {
    let inside = root(&["."], &[], &["target/out.xml"]);
    let message = check_results(&inside).expect_err("refused").message().to_string();
    assert!(
        message.contains("target/out.xml") && message.contains("root-a"),
        "{message}"
    );
    let scratch = project();
    let outside = Outside {
        record_folder: &scratch.path().join("records"),
    };
    assert!(
        checked_fingerprint(scratch.path(), &inside, outside).is_err(),
        "the checked fingerprint refuses too"
    );
    assert!(
        check_results(&root(&["src"], &[], &["target/out.xml"])).is_ok(),
        "a result path outside the tree is fine"
    );
    assert!(
        check_results(&root(&["."], &["target"], &["target/out.xml"])).is_ok(),
        "an ignored folder covers the path"
    );
    assert!(
        check_results(&root(&["."], &["target/out.xml"], &["target/out.xml"])).is_ok(),
        "the path itself ignored"
    );
    assert!(
        check_results(&root(&["."], &["target/other"], &["target/out.xml"])).is_err(),
        "an ignore beside it is no cover"
    );
    assert!(
        check_results(&root(&["."], &["target/out.xml/deeper"], &["target/out.xml"])).is_err(),
        "nor an ignore below it"
    );
    assert!(
        check_results(&root(&["src"], &[], &["src/out.xml"])).is_err(),
        "inside a named tree folder"
    );
}

#[test]
fn r137_the_effective_ignore_list_is_the_declared_ignores_then_the_results_and_the_record_folder() {
    let scratch = project();
    let declared = root(&["."], &["target", "src/b.txt"], &["target/out.xml"]);
    let taken = take(&scratch, &declared);
    assert_eq!(
        taken.ignore_list,
        ["target", "src/b.txt", "target/out.xml", "records"]
    );
    assert_eq!(
        ignore_line("root-a", &taken.ignore_list),
        "ignore root-a: target, src/b.txt, target/out.xml, records"
    );
}

#[test]
fn r137_a_folder_outside_the_config_folder_is_listed_as_given_and_cuts_nothing() {
    let scratch = project();
    let elsewhere = Scratch::new();
    let outside = Outside {
        record_folder: elsewhere.path(),
    };
    let taken = fingerprint(scratch.path(), &root(&["."], &[], &["target"]), outside).expect("fingerprint");
    assert_eq!(
        taken.ignore_list,
        ["target".to_string(), elsewhere.path().display().to_string()]
    );
}

#[test]
fn r135_a_record_folder_that_is_not_an_absolute_path_is_refused() {
    let scratch = project();
    for record_folder in [Path::new("records"), Path::new("../records"), Path::new("")] {
        let outside = Outside { record_folder };
        let message = fingerprint(scratch.path(), &root(&["."], &[], &["target"]), outside)
            .expect_err("a relative folder is refused")
            .message()
            .to_string();
        assert!(message.contains("absolute"), "{message}");
    }
}

#[test]
fn r135_a_folder_given_through_a_link_to_the_config_folder_is_inside_even_when_it_is_not_made_yet() {
    let scratch = project();
    let holder = Scratch::new();
    std::os::unix::fs::symlink(scratch.path(), holder.path().join("alias")).expect("a link in a test folder");
    let outside = Outside {
        record_folder: &holder.path().join("alias").join("not-made-yet"),
    };
    let taken = fingerprint(scratch.path(), &root(&["."], &[], &["target"]), outside).expect("fingerprint");
    assert_eq!(taken.ignore_list, ["target", "not-made-yet"]);
}

#[test]
fn r137_a_path_that_is_the_whole_folder_is_printed_as_a_dot() {
    let scratch = project();
    let taken = take(&scratch, &root(&["src"], &["."], &["target/out.xml"]));
    assert_eq!(taken.ignore_list[0], ".");
    assert_eq!(
        ignore_line("root-a", &taken.ignore_list),
        "ignore root-a: ., target/out.xml, records"
    );
}

#[test]
fn r137_an_ignore_that_covers_a_whole_tree_path_is_refused() {
    for (tree, ignore) in [
        (&["src"][..], &["."][..]),
        (&["src"][..], &["src"][..]),
        (&["src/a.txt"][..], &["src"][..]),
        (&["."][..], &["."][..]),
    ] {
        let message = check_results(&root(tree, ignore, &["out.xml"]))
            .expect_err("an ignore that blinds the fingerprint is refused")
            .message()
            .to_string();
        assert!(message.contains("covers"), "{message}");
    }
    assert!(check_results(&root(&["."], &["src"], &["src/out.xml"])).is_ok());
    assert!(check_results(&root(&["src"], &["src/b.txt"], &["src/b.txt"])).is_ok());
}

#[cfg(unix)]
mod links {
    use super::{Fingerprint, Outside, Path, RootDecl, Scratch, fingerprint, h2, project, root, take};
    use std::os::unix::fs::symlink;
    use veral_verify::refusal::Refusal;

    fn try_take(scratch: &Scratch, declared: &RootDecl) -> Result<Fingerprint, Refusal> {
        let outside = Outside {
            record_folder: &scratch.path().join("records"),
        };
        fingerprint(scratch.path(), declared, outside)
    }

    #[test]
    fn r135_a_link_inside_the_folder_is_hashed_by_the_text_of_its_target_and_never_followed() {
        let scratch = Scratch::new();
        scratch.write("a.txt", "x");
        symlink("a.txt", scratch.path().join("l")).expect("a link in a test folder");
        let both = take(&scratch, &root(&["."], &[], &["t"])).value;
        let expected = format!("a.txt\0{}\nl\0{}\n", h2(b"x"), h2(b"link:a.txt"));
        assert_eq!(both, h2(expected.as_bytes()));
        let only_link = take(&scratch, &root(&["l"], &[], &["t"])).value;
        assert_eq!(only_link, h2(format!("l\0{}\n", h2(b"link:a.txt")).as_bytes()));
        scratch.write("a.txt", "x, changed");
        assert_eq!(
            take(&scratch, &root(&["l"], &[], &["t"])).value,
            only_link,
            "a change behind the link moves nothing"
        );
    }

    #[test]
    fn r135_a_link_whose_target_leaves_the_folder_is_refused() {
        let scratch = project();
        let elsewhere = Scratch::new();
        elsewhere.write("f.txt", "Placeholder outside");
        for (name, target) in [
            ("absolute", elsewhere.path().join("f.txt")),
            ("dangling", Path::new("/nonexistent-veral-target").to_path_buf()),
            (
                "relative",
                Path::new("../../../../../../../../../../../tmp").to_path_buf(),
            ),
        ] {
            let link = scratch.path().join(format!("src/{name}"));
            symlink(&target, &link).expect("a link in a test folder");
            let message = try_take(&scratch, &root(&["."], &[], &["t"]))
                .expect_err("a link that leaves the folder is refused")
                .message()
                .to_string();
            assert!(
                message.contains("leaves the folder") && message.contains(name),
                "{name}: {message}"
            );
            std::fs::remove_file(&link).expect("the link is removed");
        }
    }

    #[test]
    fn r135_a_tree_path_through_a_link_that_leaves_the_folder_is_refused() {
        let scratch = project();
        let elsewhere = Scratch::new();
        elsewhere.write("x/f.txt", "Placeholder outside");
        symlink(elsewhere.path(), scratch.path().join("vendor")).expect("a link in a test folder");
        let message = try_take(&scratch, &root(&["vendor/x"], &[], &["t"]))
            .expect_err("refused")
            .message()
            .to_string();
        assert!(message.contains("leaves the folder"), "{message}");
    }

    #[test]
    fn r135_a_file_that_is_neither_a_file_nor_a_folder_nor_a_link_is_left_out() {
        let scratch = Scratch::new();
        scratch.write("a.txt", "x");
        let before = take(&scratch, &root(&["."], &[], &["t"])).value;
        let made = std::process::Command::new("mkfifo")
            .arg(scratch.path().join("pipe"))
            .status()
            .expect("mkfifo runs");
        assert!(made.success(), "a pipe is made in the test folder");
        assert_eq!(take(&scratch, &root(&["."], &[], &["t"])).value, before);
    }

    #[test]
    fn r135_a_tree_path_through_a_link_that_stays_inside_the_folder_is_read() {
        let scratch = project();
        scratch.write("real/x/f.txt", "Placeholder inside");
        symlink("real", scratch.path().join("vendor")).expect("a link in a test folder");
        let one = take(&scratch, &root(&["vendor/x"], &[], &["t"])).value;
        assert_eq!(
            one,
            h2(format!("vendor/x/f.txt\0{}\n", h2(b"Placeholder inside")).as_bytes())
        );
    }
}

#[test]
fn a_tree_path_that_leaves_the_config_folder_or_is_missing_is_refused() {
    let scratch = project();
    let outside = Outside {
        record_folder: Path::new("/nowhere/records"),
    };
    for bad in ["src/..", "../src", "/etc", "src/../../x"] {
        assert!(
            fingerprint(scratch.path(), &root(&[bad], &[], &["t"]), outside).is_err(),
            "`{bad}` is refused"
        );
    }
    assert!(
        fingerprint(scratch.path(), &root(&["missing"], &[], &["t"]), outside).is_err(),
        "a missing tree path is refused"
    );
    assert!(
        fingerprint(scratch.path(), &root(&["."], &["../x"], &["t"]), outside).is_err(),
        "an ignore with `..` is refused"
    );
    assert!(fingerprint(&scratch.path().join("none"), &root(&["."], &[], &["t"]), outside).is_err());
}
