//! The tree fingerprint (Term `tree-fingerprint`; R-135 to R-137): the hash of the sorted pairs of relative path and file
//! hash over the declared tree paths of a root, minus its ignored paths, its result paths and the record folder. The last two
//! are always out, whatever the config says. No git is used. The bytes of the hash are written
//! down in `FORMATS.md`.
//!
//! Every path of a root is relative to the folder of the config and stays inside it. A symbolic link is hashed by the text of
//! its target and never followed; a link whose target leaves the folder of the config, or a tree path that passes through such a
//! link, is refused. A file that is neither a file, a folder nor a link is left out.

use crate::config::RootDecl;
use crate::hash::h2;
use crate::refusal::Refusal;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// What the binder writes that no tree fingerprint may hold. An absolute path.
#[derive(Debug, Clone, Copy)]
pub struct Outside<'a> {
    /// The folder where the binder writes its run records.
    pub record_folder: &'a Path,
}

/// A tree fingerprint, and the ignore list that was in force when it was taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    /// `h2:` and the hash.
    pub value: String,
    /// The effective ignore list: the declared ignores, then the result paths and the record folder. It is
    /// printed as text beside the verdict (R-137) and is never stored in a file.
    pub ignore_list: Vec<String>,
}

/// The parts of a path from the config: no absolute path and no `..`.
pub(crate) fn parts_of(path: &str, what: &str) -> Result<Vec<String>, Refusal> {
    let mut parts = Vec::new();
    for component in Path::new(path).components() {
        match component {
            Component::CurDir => {}
            Component::Normal(name) => match name.to_str() {
                Some(text) => parts.push(text.to_string()),
                None => {
                    return Err(Refusal::new(format!(
                        "config: the {what} path `{path}` is not valid text"
                    )));
                }
            },
            _ => {
                return Err(Refusal::new(format!(
                    "config: the {what} path `{path}` must stay inside the folder of the config (no absolute path, no `..`)"
                )));
            }
        }
    }
    Ok(parts)
}

/// The parts as printed in the ignore list: joined by `/`, and `.` for the folder itself.
fn shown(parts: &[String]) -> String {
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// The real path of an absolute path that may not be there yet: the part that exists is resolved (links followed), and the
/// names that do not exist are put back after it.
pub(crate) fn resolve(path: &Path) -> Option<PathBuf> {
    let mut missing = Vec::new();
    let mut head = path;
    loop {
        if let Ok(real) = head.canonicalize() {
            return Some(missing.iter().rev().fold(real, |folder, name| folder.join(name)));
        }
        missing.push(head.file_name()?);
        head = head.parent()?;
    }
}

/// The place of a path of the config below `base` (a real path, as `Path::canonicalize` gives it), for a write or a delete. The
/// path may not be there yet. With `follow_last` the whole path is resolved through links and must stay inside `base`: for a
/// folder that the binder writes into. Without it only the folder that holds the path is resolved: for a file that the binder
/// replaces or deletes as itself, even when it is a link.
pub(crate) fn place(base: &Path, path: &str, what: &str, follow_last: bool) -> Result<PathBuf, Refusal> {
    let parts = parts_of(path, what)?;
    let joined = parts
        .iter()
        .fold(base.to_path_buf(), |folder, part| folder.join(part));
    let checked = if follow_last || parts.is_empty() {
        Some(joined.as_path())
    } else {
        joined.parent()
    };
    if checked
        .and_then(resolve)
        .is_some_and(|real| real.starts_with(base))
    {
        Ok(joined)
    } else {
        Err(Refusal::new(format!(
            "config: the {what} path `{path}` leads outside the folder of the config through a link"
        )))
    }
}

/// The parts of an absolute folder that lies inside `base`, or `None` for a folder outside it.
fn parts_inside(base: &Path, folder: &Path) -> Option<Vec<String>> {
    let relative = resolve(folder)?;
    let relative = relative.strip_prefix(base).ok()?;
    let mut parts = Vec::new();
    for component in relative.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(name) => parts.push(name.to_str()?.to_string()),
            _ => return None,
        }
    }
    Some(parts)
}

fn is_inside(parts: &[String], list: &[Vec<String>]) -> bool {
    list.iter().any(|each| parts.starts_with(each))
}

/// Refuses a root whose result paths lie inside its tree and are not ignored (R-136), and a root with an ignore that covers a
/// whole tree path, which would leave the fingerprint with nothing to see (R-137).
pub fn check_results(root: &RootDecl) -> Result<(), Refusal> {
    let tree = root
        .tree
        .iter()
        .map(|path| parts_of(path, "tree"))
        .collect::<Result<Vec<_>, _>>()?;
    let ignore = root
        .ignore
        .iter()
        .map(|path| parts_of(path, "ignore"))
        .collect::<Result<Vec<_>, _>>()?;
    for (covered, path) in tree.iter().zip(&root.tree) {
        if let Some((_, text)) = ignore
            .iter()
            .zip(&root.ignore)
            .find(|(each, _)| covered.starts_with(each))
        {
            return Err(Refusal::new(format!(
                "config: the Root {} ignores `{text}`, which covers the whole tree path `{path}`",
                root.id
            )));
        }
    }
    for result in &root.results {
        let parts = parts_of(result, "results")?;
        if is_inside(&parts, &tree) && !is_inside(&parts, &ignore) {
            return Err(Refusal::new(format!(
                "config: the Root {} declares the result path `{result}` inside its tree and does not ignore it",
                root.id
            )));
        }
    }
    Ok(())
}

/// The tree fingerprint of a root, with its result paths and the record folder left out whatever the config ignores. It does not
/// check the config: see `check_results` (which `Config` runs on every root it reads) and `checked_fingerprint`. The record folder
/// must be an absolute path.
pub fn fingerprint(base: &Path, root: &RootDecl, outside: Outside<'_>) -> Result<Fingerprint, Refusal> {
    let base = base.canonicalize().map_err(|error| {
        Refusal::new(format!(
            "fingerprint: cannot open the folder {}: {error}",
            base.display()
        ))
    })?;
    let record_folder = outside.record_folder;
    if !record_folder.is_absolute() {
        return Err(Refusal::new(format!(
            "fingerprint: the record folder `{}` must be an absolute path",
            record_folder.display()
        )));
    }
    let mut skip: Vec<Vec<String>> = Vec::new();
    let mut ignore_list: Vec<String> = Vec::new();
    let mut leave_out = |text: String, parts: Option<Vec<String>>| {
        if !ignore_list.contains(&text) {
            ignore_list.push(text);
        }
        if let Some(parts) = parts {
            skip.push(parts);
        }
    };
    for (path, what) in root
        .ignore
        .iter()
        .map(|path| (path, "ignore"))
        .chain(root.results.iter().map(|path| (path, "results")))
    {
        let parts = parts_of(path, what)?;
        leave_out(shown(&parts), Some(parts));
    }
    let parts = parts_inside(&base, record_folder);
    leave_out(
        parts
            .as_ref()
            .map_or_else(|| record_folder.display().to_string(), |each| shown(each)),
        parts,
    );
    Ok(Fingerprint {
        value: hash_paths(&base, &root.tree, "tree", &skip)?,
        ignore_list,
    })
}

/// The hash of the sorted pairs of relative path and file hash below the given paths of the config, minus the `skip` parts. The
/// tree fingerprint and the harness hash are both this, so their bytes are one format (`FORMATS.md`, sections 2 and 5). `base`
/// is a real path.
pub(crate) fn hash_paths(
    base: &Path,
    paths: &[String],
    what: &str,
    skip: &[Vec<String>],
) -> Result<String, Refusal> {
    let mut files = BTreeMap::new();
    for path in paths {
        let parts = parts_of(path, what)?;
        let start = parts
            .iter()
            .fold(base.to_path_buf(), |folder, part| folder.join(part));
        if let Some(parent) = start.parent().filter(|_| !parts.is_empty())
            && parent.canonicalize().is_ok_and(|real| !real.starts_with(base))
        {
            return Err(Refusal::new(format!(
                "fingerprint: the {what} path `{path}` passes through a link that leaves the folder of the config"
            )));
        }
        walk(base, &start, &parts, skip, &mut files)?;
    }
    let mut bytes = Vec::new();
    for (path, hash) in &files {
        bytes.extend_from_slice(path.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(hash.as_bytes());
        bytes.push(b'\n');
    }
    Ok(h2(&bytes))
}

/// `check_results`, then `fingerprint`.
pub fn checked_fingerprint(
    base: &Path,
    root: &RootDecl,
    outside: Outside<'_>,
) -> Result<Fingerprint, Refusal> {
    check_results(root)?;
    fingerprint(base, root, outside)
}

/// The line of text that prints the ignore list of a root (R-137).
#[must_use]
pub fn ignore_line(root: &str, list: &[String]) -> String {
    format!("ignore {root}: {}", list.join(", "))
}

/// A path with its `.` and `..` parts worked out by the text alone.
fn normalized(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    normal
}

/// Whether a link points into `base`: its real target when the link leads somewhere, else the path its text names.
fn link_stays_inside(base: &Path, link: &Path, target: &Path) -> bool {
    match link.canonicalize() {
        Ok(real) => real.starts_with(base),
        Err(_) => normalized(&link.parent().unwrap_or(base).join(target)).starts_with(base),
    }
}

fn walk(
    base: &Path,
    path: &Path,
    parts: &[String],
    skip: &[Vec<String>],
    files: &mut BTreeMap<String, String>,
) -> Result<(), Refusal> {
    if is_inside(parts, skip) {
        return Ok(());
    }
    let shown = path.display();
    let metadata = std::fs::symlink_metadata(path)
        .map_err(|error| Refusal::new(format!("fingerprint: cannot read {shown}: {error}")))?;
    if metadata.is_dir() {
        let entries = std::fs::read_dir(path)
            .map_err(|error| Refusal::new(format!("fingerprint: cannot list {shown}: {error}")))?;
        for entry in entries {
            let name = entry
                .map_err(|error| Refusal::new(format!("fingerprint: cannot list {shown}: {error}")))?
                .file_name();
            let Some(text) = name.to_str() else {
                return Err(Refusal::new(format!(
                    "fingerprint: a name in {shown} is not valid text"
                )));
            };
            let mut child = parts.to_vec();
            child.push(text.to_string());
            walk(base, &path.join(&name), &child, skip, files)?;
        }
    } else if metadata.is_file() {
        let bytes = std::fs::read(path)
            .map_err(|error| Refusal::new(format!("fingerprint: cannot read {shown}: {error}")))?;
        files.insert(parts.join("/"), h2(&bytes));
    } else if metadata.is_symlink() {
        let target = std::fs::read_link(path)
            .map_err(|error| Refusal::new(format!("fingerprint: cannot read the link {shown}: {error}")))?;
        if !link_stays_inside(base, path, &target) {
            return Err(Refusal::new(format!(
                "fingerprint: the link {shown} leaves the folder of the config (it points to {})",
                target.display()
            )));
        }
        files.insert(
            parts.join("/"),
            h2(format!("link:{}", target.display()).as_bytes()),
        );
    }
    Ok(())
}
