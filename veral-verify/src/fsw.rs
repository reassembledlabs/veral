//! Writing files that are new or replaced whole, so that a failure leaves no half-written file.

use crate::refusal::Refusal;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Makes the names of the temporary files differ within one process.
static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A temporary file beside `path` with the bytes in it, flushed to disk. A failure removes what it made, and nothing else: a
/// file or a link that is already at the name is never written, followed or removed.
fn temporary_beside(path: &Path, bytes: &[u8]) -> Result<PathBuf, Refusal> {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(
        ".tmp-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let temporary = PathBuf::from(name);
    let refusal =
        |error: std::io::Error| Refusal::new(format!("cannot write {}: {error}", temporary.display()));
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(refusal)?;
    if let Err(error) = file.write_all(bytes).and_then(|()| file.sync_all()) {
        let _ = std::fs::remove_file(&temporary);
        return Err(refusal(error));
    }
    Ok(temporary)
}

/// Writes a file that must not be there yet: the bytes go to a temporary file beside it (flushed to disk), which is then linked
/// to the name. A file or a link already at the name is never replaced and is a refusal.
pub fn write_new(path: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    let temporary = temporary_beside(path, bytes)?;
    let linked = std::fs::hard_link(&temporary, path);
    let _ = std::fs::remove_file(&temporary);
    linked.map_err(|error| {
        if error.kind() == ErrorKind::AlreadyExists {
            Refusal::new(format!(
                "{} is already there and is never replaced",
                path.display()
            ))
        } else {
            Refusal::new(format!("cannot make {}: {error}", path.display()))
        }
    })
}

/// Writes a file whole by a temporary file beside it and a rename; the old file is kept until the new one is complete.
pub fn replace(path: &Path, bytes: &[u8]) -> Result<(), Refusal> {
    let temporary = temporary_beside(path, bytes)?;
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        Refusal::new(format!("cannot replace {}: {error}", path.display()))
    })
}
