//! veral: reset:S-2
//! verifies R-5

#[test]
fn then_1() {
    let mut password = "original";
    assert!(!reset::reuse(&mut password, "replacement"));
}

#[test]
fn then_2() {
    let mut password = "original";
    let _ = reset::reuse(&mut password, "replacement");
    assert_eq!(password, "original");
}
