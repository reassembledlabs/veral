//! Cases for the red-kind reader. Placeholder text only.

#[test]
fn passes() {
    assert_eq!(1, 1);
}

#[test]
fn fails_by_assert_eq() {
    assert_eq!(1, 2);
}

#[test]
fn fails_by_assert_with_message() {
    let x = 0;
    assert!(x > 0, "Placeholder message");
}

#[test]
fn fails_by_assert_without_message() {
    let x = 0;
    assert!(x > 0);
}

#[test]
fn fails_by_bare_panic() {
    panic!("Placeholder bare panic");
}

#[test]
fn fails_by_panic_that_imitates_an_assertion() {
    panic!("assertion: Placeholder imitation");
}

#[test]
fn fails_by_unwrap() {
    let value: Option<u8> = None;
    value.unwrap();
}

#[test]
fn fails_by_stub_then_caught_assert() {
    let _ = std::panic::catch_unwind(|| {
        panic!("Placeholder early panic");
    });
    assert_eq!(3, 4);
}

#[test]
fn fails_by_caught_assert_then_stub() {
    let _ = std::panic::catch_unwind(|| {
        assert_eq!(5, 6);
    });
    panic!("Placeholder late panic");
}

#[test]
fn fails_by_assert_in_helper() {
    super::helper::check_in_helper();
}

#[test]
#[ignore]
fn is_ignored() {
    panic!("Placeholder never runs");
}
