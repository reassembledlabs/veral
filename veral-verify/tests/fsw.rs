//! Files that are new or replaced whole (R-48, R-71, R-88): a failure leaves no half-written file and no temporary file.
mod common;

use common::{Scratch, at_temporary_names};
use veral_verify::fsw::{replace, write_new};

#[test]
fn r48_a_file_already_at_the_temporary_name_is_neither_written_nor_removed() {
    let scratch = Scratch::new();
    let old = scratch.write("a.txt", "old");
    let new = scratch.path().join("b.txt");
    let plant = |name: &std::path::Path| std::fs::write(name, "planted").expect("planted");
    let mut planted = at_temporary_names(&old, plant);
    planted.extend(at_temporary_names(&new, plant));
    let replaced = replace(&old, b"new");
    let written = write_new(&new, b"new");
    for name in &planted {
        assert_eq!(
            std::fs::read_to_string(name).expect("the planted file is kept"),
            "planted"
        );
    }
    assert!(replaced.is_err() && written.is_err());
    assert_eq!(std::fs::read_to_string(&old).expect("read"), "old");
    assert!(!new.exists());
}

#[test]
fn r48_a_new_file_is_written_whole_and_leaves_no_temporary_file() {
    let scratch = Scratch::new();
    let path = scratch.path().join("a.txt");
    write_new(&path, b"Placeholder line A\n").expect("written");
    assert_eq!(std::fs::read(&path).expect("read"), b"Placeholder line A\n");
    assert_eq!(scratch.files(), ["a.txt"]);
}

#[test]
fn r48_r71_a_file_or_a_link_at_the_name_is_never_replaced_and_leaves_no_temporary_file() {
    let scratch = Scratch::new();
    let path = scratch.write("a.txt", "kept");
    let refused = write_new(&path, b"new").expect_err("there already");
    assert!(refused.message().contains("already"), "{refused}");
    assert_eq!(std::fs::read_to_string(&path).expect("read"), "kept");
    #[cfg(unix)]
    {
        let outside = scratch.write("outside.txt", "outside");
        let link = scratch.path().join("link.txt");
        std::os::unix::fs::symlink(&outside, &link).expect("link");
        assert!(write_new(&link, b"new").is_err());
        assert_eq!(std::fs::read_to_string(&outside).expect("read"), "outside");
    }
    let names: Vec<String> = scratch.files();
    assert!(names.iter().all(|name| !name.contains(".tmp")), "{names:?}");
}

#[test]
fn r88_a_file_that_is_replaced_is_replaced_whole_and_a_folder_that_is_not_there_changes_nothing() {
    let scratch = Scratch::new();
    let path = scratch.write("a.txt", "old");
    replace(&path, b"new").expect("replaced");
    assert_eq!(std::fs::read_to_string(&path).expect("read"), "new");
    assert_eq!(scratch.files(), ["a.txt"]);
    assert!(replace(&scratch.path().join("no-folder/a.txt"), b"x").is_err());
    assert!(write_new(&scratch.path().join("no-folder/a.txt"), b"x").is_err());
    assert_eq!(scratch.files(), ["a.txt"]);
}
