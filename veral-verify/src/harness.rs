//! What `accept` and `verify` both load for one root, and the harness hash (R-53, R-140; `FORMATS.md`, section 5).
//!
//! The harness hash is the hash of the sorted pairs of relative path and file hash over the root's declared `harness` paths,
//! minus the scenario files of the spec (those are in the row as `test_file_hash`), in the bytes of the tree fingerprint. The config
//! file is not hashed into it: the `Root` and `Spec` item hashes of the row cover it (R-140).

use crate::adapter::{Adapter, adapter_for};
use crate::config::{Config, RootDecl, SpecDecl};
use crate::fingerprint::{hash_paths, parts_of};
use crate::refusal::Refusal;
use crate::spec::SpecJson;
use std::path::{Path, PathBuf};

/// One root with everything read for it.
pub(crate) struct Setup {
    pub root: RootDecl,
    pub spec: SpecDecl,
    pub adapter: &'static dyn Adapter,
    /// The real path of the folder of the config.
    pub base: PathBuf,
}

/// The compiled spec at a path.
pub(crate) fn read_spec(spec_json: &Path) -> Result<SpecJson, Refusal> {
    let text = std::fs::read_to_string(spec_json)
        .map_err(|error| Refusal::new(format!("spec.json: cannot read {}: {error}", spec_json.display())))?;
    SpecJson::read(&text)
}

/// The setup of one root of a read config, with the compiled spec checked to be the root's.
pub(crate) fn setup_of(
    config: &Config,
    config_file: &Path,
    root: &str,
    compiled: &SpecJson,
) -> Result<Setup, Refusal> {
    let declared = config
        .root(root)
        .ok_or_else(|| Refusal::new(format!("config: it has no Root `{root}`")))?;
    let spec = config.spec(&declared.spec).ok_or_else(|| {
        Refusal::new(format!(
            "config: the Root {root} uses the spec `{}`, which is not declared",
            declared.spec
        ))
    })?;
    if compiled.spec.as_deref() != Some(declared.spec.as_str()) {
        return Err(Refusal::new(format!(
            "spec.json: it is not the compiled form of the spec `{}` of the Root {root}",
            declared.spec
        )));
    }
    Ok(Setup {
        root: declared.clone(),
        spec: spec.clone(),
        adapter: adapter_for(&declared.language)?,
        base: Config::folder_of(config_file)?,
    })
}

/// The harness hash of a root (R-53).
pub(crate) fn harness_hash(setup: &Setup, compiled: &SpecJson) -> Result<String, Refusal> {
    let folder = parts_of(&setup.root.scenarios, "scenarios")?;
    let mut skip = Vec::new();
    for item in compiled.items.iter().filter(|item| item.class == "Scenario") {
        if let Ok(token) = setup.adapter.token(&item.id) {
            let mut parts = folder.clone();
            parts.push(setup.adapter.file_name(&token));
            skip.push(parts);
        }
    }
    hash_paths(&setup.base, &setup.root.harness, "harness", &skip)
}
