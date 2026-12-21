//! Hashes in the scheme `h2` (the scheme of `veral emit`): `h2:` and the lowercase hexadecimal SHA-256.

use sha2::{Digest, Sha256};
use std::fmt::Write;

/// The scheme name that this binder knows (R-145).
pub const HASH_SCHEME: &str = "h2";

/// `h2:` and the lowercase hex SHA-256 of the bytes.
#[must_use]
pub fn h2(bytes: &[u8]) -> String {
    let mut text = format!("{HASH_SCHEME}:");
    for byte in Sha256::digest(bytes).as_slice() {
        let _ = write!(text, "{byte:02x}");
    }
    text
}
