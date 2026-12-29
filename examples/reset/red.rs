pub fn reuse(password: &mut &'static str, new: &'static str) -> bool {
    *password = new;
    true
}
