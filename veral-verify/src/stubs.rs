//! `stubs`: a file for each scenario that has none, and the harness line that includes it (R-70, R-71, R-87, R-88, R-149).
//!
//! Everything that can be checked is checked before the first write. Then the folder of the scenario files is made, the harness
//! file is written whole (keeping what it held), and then each stub is made new. A stop between the harness and a stub leaves a
//! harness line with no file (a loud compile failure), and the next run writes the file and adds no second line.

use crate::adapter::{Adapter, ScenarioText, StubText, adapter_for};
use crate::config::{RootDecl, SpecDecl};
use crate::fingerprint::place;
use crate::fsw::{replace, write_new};
use crate::refusal::Refusal;
use crate::spec::SpecJson;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// How much of a scenario file is read to find its header.
const HEADER_READ_LIMIT: u64 = 4096;

/// What `stubs` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StubReport {
    /// The scenario ids for which a stub file was written.
    pub written: Vec<String>,
    /// The scenario ids that had a file already and were left alone.
    pub kept: Vec<String>,
}

/// The scenarios of a compiled spec, in the order written.
fn scenarios_of(compiled: &SpecJson) -> Vec<ScenarioText> {
    let lines =
        |item: &crate::spec::Item, name: &str| item.values(name).map(str::to_string).collect::<Vec<_>>();
    compiled
        .items
        .iter()
        .filter(|item| item.class == "Scenario")
        .map(|item| ScenarioText {
            id: item.id.clone(),
            verifies: lines(item, "verifies"),
            given: lines(item, "given"),
            when: lines(item, "when"),
            then: lines(item, "then"),
        })
        .collect()
}

/// The compiled form must be that of the spec of the root.
fn check_spec(root: &RootDecl, compiled: &SpecJson) -> Result<(), Refusal> {
    match compiled.spec.as_deref() {
        Some(found) if found == root.spec => Ok(()),
        Some(found) => Err(Refusal::new(format!(
            "spec.json is the compiled form of the spec `{found}`, and the Root {} uses the spec `{}`",
            root.id, root.spec
        ))),
        None => Err(Refusal::new("spec.json does not name its spec")),
    }
}

/// The scenario folder of a root, inside the folder of the config (links followed): it may not be there yet.
fn scenario_folder(base: &Path, root: &RootDecl) -> Result<PathBuf, Refusal> {
    place(base, &root.scenarios, "scenarios", true)
}

/// The real path of the folder of the config.
fn real_folder(base: &Path) -> Result<PathBuf, Refusal> {
    base.canonicalize().map_err(|error| {
        Refusal::new(format!(
            "config: cannot open the folder {}: {error}",
            base.display()
        ))
    })
}

fn is_there(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// Writes the stubs of a root. `base` is the folder of the config. Everything that can be checked is checked before the first
/// write.
pub fn write_stubs(
    base: &Path,
    root: &RootDecl,
    spec: &SpecDecl,
    compiled: &SpecJson,
) -> Result<StubReport, Refusal> {
    let adapter = adapter_for(&root.language)?;
    let text = StubText::parse(&spec.stubs)?;
    check_spec(root, compiled)?;
    let base = real_folder(base)?;
    let folder = scenario_folder(&base, root)?;
    let mut tokens: BTreeMap<String, String> = BTreeMap::new();
    let mut report = StubReport {
        written: Vec::new(),
        kept: Vec::new(),
    };
    let mut files: Vec<(String, String, PathBuf)> = Vec::new();
    for scenario in scenarios_of(compiled) {
        let token = adapter.token(&scenario.id)?;
        if let Some(other) = tokens.insert(token.clone(), scenario.id.clone()) {
            return Err(Refusal::new(format!(
                "stubs: the scenarios {other} and {} have one file name, `{}`",
                scenario.id,
                adapter.file_name(&token)
            )));
        }
        let content = adapter.stub(&root.spec, &scenario, text)?;
        let path = folder.join(adapter.file_name(&token));
        if is_there(&path) {
            report.kept.push(scenario.id);
        } else {
            report.written.push(scenario.id);
            files.push((token, content, path));
        }
    }
    if files.is_empty() {
        return Ok(report);
    }
    let harness = harness_text(adapter, &folder, files.iter().map(|(token, _, _)| token.as_str()))?;
    std::fs::create_dir_all(&folder)
        .map_err(|error| Refusal::new(format!("stubs: cannot make {}: {error}", folder.display())))?;
    if let Some((path, text)) = harness {
        replace(&path, text.as_bytes())?;
    }
    for (_, content, path) in &files {
        write_new(path, content.as_bytes())?;
    }
    Ok(report)
}

/// The new text of the harness file, with a line for each token that has none, or `None` when it has them all. The file is
/// there as a regular file or not at all.
fn harness_text<'a>(
    adapter: &dyn Adapter,
    folder: &Path,
    tokens: impl Iterator<Item = &'a str>,
) -> Result<Option<(PathBuf, String)>, Refusal> {
    let path = folder.join(adapter.harness_file());
    let mut text = if is_there(&path) {
        if !std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file()) {
            return Err(Refusal::new(format!(
                "stubs: {} is not a regular file, so no line can be added to it",
                path.display()
            )));
        }
        std::fs::read_to_string(&path)
            .map_err(|error| Refusal::new(format!("stubs: cannot read {}: {error}", path.display())))?
    } else {
        String::new()
    };
    let mut added = false;
    for token in tokens {
        let line = adapter.harness_line(token);
        if text.lines().any(|each| each.trim() == line) {
            continue;
        }
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&line);
        text.push('\n');
        added = true;
    }
    Ok(added.then_some((path, text)))
}

/// The scenario files that claim a scenario of the spec: the token of each, with the scenario id. A file claims only when its
/// name is the token of a scenario of the spec and its first line is the header of that scenario (R-1).
pub fn claimed_tokens(
    base: &Path,
    root: &RootDecl,
    compiled: &SpecJson,
) -> Result<BTreeMap<String, String>, Refusal> {
    let adapter = adapter_for(&root.language)?;
    let base = real_folder(base)?;
    let folder = scenario_folder(&base, root)?;
    let mut claims = BTreeMap::new();
    for scenario in scenarios_of(compiled) {
        let Ok(token) = adapter.token(&scenario.id) else {
            continue;
        };
        let path = folder.join(adapter.file_name(&token));
        let regular = std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file());
        if regular
            && first_line(&path).as_deref() == Some(adapter.header_line(&root.spec, &scenario.id).as_str())
        {
            claims.insert(token, scenario.id);
        }
    }
    Ok(claims)
}

/// The first line of a file (the first `HEADER_READ_LIMIT` bytes are read).
fn first_line(path: &Path) -> Option<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(HEADER_READ_LIMIT)
        .read_to_end(&mut bytes)
        .ok()?;
    String::from_utf8_lossy(&bytes).lines().next().map(str::to_string)
}
