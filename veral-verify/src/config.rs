//! The config (Term `config`), read only through `veral emit` (R-138).
//!
//! The config is written in Veral, against the schema in `schema/config.veral` that ships with the binder. The binder copies the
//! config and the schema into a folder of its own, runs `veral emit` there, in this process, and reads the emitted JSON. So each
//! `Root` and `Spec` item has an item hash, which the lock keeps (R-139).
//!
//! `veral emit` wants every input inside its working folder. The binder gives it the folder of its own as an argument
//! (`veral_core::run_in`), so the working folder of the process is never changed and any number of reads may run at once. The folder
//! is made under the system temporary folder (`std::env::temp_dir`, which follows the `TMPDIR` environment variable), so a
//! read refuses when that folder cannot be written. A process that is killed during a read leaves its folder
//! (`veral-emit-<pid>-<n>`) behind.

use crate::fingerprint::check_results;
use crate::refusal::Refusal;
use crate::spec::{Item, read_envelope, read_items};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// The schema of the config.
const SCHEMA: &str = include_str!("../schema/config.veral");
/// Makes the names of the binder's own folders differ within one process.
static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A `Spec` of the config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecDecl {
    /// The id.
    pub id: String,
    /// The schema file, as written.
    pub schema: String,
    /// The data files, in the order written.
    pub files: Vec<String>,
    /// `lines` or `ids`.
    pub stubs: String,
    /// The item hash (R-139).
    pub hash: String,
}

/// A `Root` of the config. Every path is relative to the folder of the config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootDecl {
    /// The id.
    pub id: String,
    /// The id of its `Spec`.
    pub spec: String,
    /// The language, as written.
    pub language: String,
    /// `new` or `existing`.
    pub origin: String,
    /// The scenario folder.
    pub scenarios: String,
    /// The declared tree paths.
    pub tree: Vec<String>,
    /// The declared ignored paths.
    pub ignore: Vec<String>,
    /// The declared harness paths.
    pub harness: Vec<String>,
    /// The declared result paths.
    pub results: Vec<String>,
    /// The item hash (R-139).
    pub hash: String,
}

/// A config read through `veral emit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// Every `Spec`, in the order of the emit.
    pub specs: Vec<SpecDecl>,
    /// Every `Root`, in the order of the emit.
    pub roots: Vec<RootDecl>,
}

impl Config {
    /// The root of an id.
    #[must_use]
    pub fn root(&self, id: &str) -> Option<&RootDecl> {
        self.roots.iter().find(|root| root.id == id)
    }

    /// The spec of an id.
    #[must_use]
    pub fn spec(&self, id: &str) -> Option<&SpecDecl> {
        self.specs.iter().find(|spec| spec.id == id)
    }

    /// The real path of the folder of a config file, which every path of the config is relative to.
    pub fn folder_of(config_file: &Path) -> Result<std::path::PathBuf, Refusal> {
        let folder = match config_file.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        folder.canonicalize().map_err(|error| {
            Refusal::new(format!(
                "config: cannot open the folder {}: {error}",
                folder.display()
            ))
        })
    }

    /// Reads the config file through `veral emit`. A fault of the config (`veral emit` exits 1) and a failure to run it (exit 2)
    /// are both refusals, with the faults as `veral` prints them and the name of this file in place of the copy's.
    pub fn read_file(path: &Path) -> Result<Self, Refusal> {
        let bytes = std::fs::read(path)
            .map_err(|error| Refusal::new(format!("config: cannot read {}: {error}", path.display())))?;
        let emitted = emit(&bytes, path)?;
        Self::from_emitted(&emitted)
    }

    /// Reads the JSON that `veral emit` wrote for a config: both classes must be there with the fields the binder reads, and
    /// no root may lie open to R-136 (a result path inside its tree and not ignored) or hide its tree (R-137).
    pub fn from_emitted(text: &str) -> Result<Self, Refusal> {
        let what = "config";
        let (object, _) = read_envelope(text, what)?;
        let items = read_items(&object, what)?;
        let specs = items
            .iter()
            .filter(|item| item.class == "Spec")
            .map(spec_decl)
            .collect::<Result<Vec<_>, _>>()?;
        let roots = items
            .iter()
            .filter(|item| item.class == "Root")
            .map(root_decl)
            .collect::<Result<Vec<_>, _>>()?;
        if specs.is_empty() || roots.is_empty() {
            return Err(Refusal::new(format!(
                "{what}: it needs at least one Spec and one Root"
            )));
        }
        for root in &roots {
            check_results(root)?;
        }
        Ok(Self { specs, roots })
    }
}

fn single(item: &Item, name: &str) -> Result<String, Refusal> {
    item.first(name).map(str::to_string).ok_or_else(|| {
        Refusal::new(format!(
            "config: the {} {} lacks the field `{name}`",
            item.class, item.id
        ))
    })
}

fn many(item: &Item, name: &str) -> Vec<String> {
    item.values(name).map(str::to_string).collect()
}

fn spec_decl(item: &Item) -> Result<SpecDecl, Refusal> {
    let files = many(item, "files");
    if files.is_empty() {
        return Err(Refusal::new(format!(
            "config: the Spec {} lacks the field `files`",
            item.id
        )));
    }
    Ok(SpecDecl {
        id: item.id.clone(),
        schema: single(item, "schema")?,
        files,
        stubs: single(item, "stubs")?,
        hash: item.hash.clone(),
    })
}

fn root_decl(item: &Item) -> Result<RootDecl, Refusal> {
    let (tree, results) = (many(item, "tree"), many(item, "results"));
    for (name, list) in [("tree", &tree), ("results", &results)] {
        if list.is_empty() {
            return Err(Refusal::new(format!(
                "config: the Root {} lacks the field `{name}`",
                item.id
            )));
        }
    }
    Ok(RootDecl {
        id: item.id.clone(),
        spec: single(item, "spec")?,
        language: single(item, "language")?,
        origin: single(item, "origin")?,
        scenarios: single(item, "scenarios")?,
        tree,
        ignore: many(item, "ignore"),
        harness: many(item, "harness"),
        results,
        hash: item.hash.clone(),
    })
}

/// Runs `veral emit` on the config bytes and the shipped schema in a folder of the binder's own, and returns the JSON it wrote.
/// `shown` is the file the bytes came from; it stands in the refusal for the name of the copy.
fn emit(config: &[u8], shown: &Path) -> Result<String, Refusal> {
    let folder = std::env::temp_dir().join(format!(
        "veral-emit-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let fail = |what: &str, error: &dyn std::fmt::Display| Refusal::new(format!("config: {what}: {error}"));
    std::fs::create_dir(&folder).map_err(|error| fail("cannot make a working folder", &error))?;
    let result = emit_in(&folder, config, shown);
    let _ = std::fs::remove_dir_all(&folder);
    result
}

fn emit_in(folder: &Path, config: &[u8], shown: &Path) -> Result<String, Refusal> {
    let fail = |what: &str, error: &dyn std::fmt::Display| Refusal::new(format!("config: {what}: {error}"));
    std::fs::write(folder.join("schema.veral"), SCHEMA)
        .map_err(|error| fail("cannot write the schema", &error))?;
    std::fs::write(folder.join("config.veral"), config)
        .map_err(|error| fail("cannot copy the config", &error))?;
    let arguments: Vec<String> = ["emit", "schema.veral", "config.veral", "--out", "emitted.json"]
        .iter()
        .map(ToString::to_string)
        .collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = veral_core::run_in(folder, &arguments, &mut out, &mut err);
    if code != 0 {
        let text = String::from_utf8_lossy(&err)
            .trim()
            .replace("config.veral", &shown.display().to_string());
        return Err(Refusal::new(format!(
            "config: veral emit ended with code {code}: {text}"
        )));
    }
    std::fs::read_to_string(folder.join("emitted.json"))
        .map_err(|error| fail("cannot read the emitted file", &error))
}
