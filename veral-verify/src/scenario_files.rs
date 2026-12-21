//! The scenario files of a root: which file claims which scenario, and the files that claim wrongly (R-1, R-3, R-24, R-82, R-85).
//!
//! A file claims a scenario when its name is the token of a scenario of the spec and its first line is the header of that scenario.
//! A file with a header of its own spec that claims in another way is an orphan or a duplicate; a file with no header is no one's.

use crate::fingerprint::place;
use crate::harness::Setup;
use crate::hash::h2;
use crate::refusal::Refusal;
use crate::spec::SpecJson;
use std::collections::BTreeMap;
use std::io::Read;

/// How much of a scenario file is read to find its header.
const HEADER_READ_LIMIT: u64 = 4096;

/// A scenario file that claims a scenario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Claim {
    pub token: String,
    pub file_hash: String,
    pub stub: bool,
}

/// An orphan or a duplicate: what it is about and why.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Finding {
    pub subject: String,
    pub why: String,
}

/// The files of a root.
#[derive(Debug, Default)]
pub(crate) struct Scan {
    /// The claim of each scenario id that has a file.
    pub claims: BTreeMap<String, Claim>,
    pub orphans: Vec<Finding>,
    pub duplicates: Vec<Finding>,
}

fn finding(subject: &str, why: &str) -> Finding {
    Finding {
        subject: subject.to_string(),
        why: why.to_string(),
    }
}

/// The scenario files of a root, read once.
pub(crate) fn scan(setup: &Setup, compiled: &SpecJson) -> Result<Scan, Refusal> {
    let adapter = setup.adapter;
    let folder = place(&setup.base, &setup.root.scenarios, "scenarios", true)?;
    let mut tokens: BTreeMap<String, String> = BTreeMap::new();
    for item in compiled.items.iter().filter(|item| item.class == "Scenario") {
        if let Ok(token) = adapter.token(&item.id) {
            tokens.insert(item.id.clone(), token);
        }
    }
    let mut names = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&folder) {
        for entry in entries {
            let entry = entry.map_err(|error| {
                Refusal::new(format!("scenarios: cannot list {}: {error}", folder.display()))
            })?;
            let is_file = entry.metadata().is_ok_and(|meta| meta.is_file());
            if let (true, Some(name)) = (is_file, entry.file_name().to_str().map(str::to_string)) {
                names.push(name);
            }
        }
    }
    names.sort();
    let mut result = Scan::default();
    let mut canonical: BTreeMap<String, String> = BTreeMap::new();
    let mut others: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in &names {
        let Some(file_token) = adapter.scenario_file_token(name) else {
            continue;
        };
        let Some((spec, id)) = first_line(&folder.join(name)).and_then(|line| adapter.parse_header(&line))
        else {
            continue;
        };
        if spec != setup.root.spec {
            result.orphans.push(finding(&file_token, "header-mismatch"));
        } else if !tokens.contains_key(&id) {
            result.orphans.push(finding(&file_token, "unknown-scenario"));
        } else if tokens.get(&id) == Some(&file_token) {
            canonical.insert(id, name.clone());
        } else {
            others.entry(id).or_default().push(file_token);
        }
    }
    for (id, others_tokens) in others {
        if canonical.contains_key(&id) {
            result.duplicates.push(finding(&id, "two-files"));
        } else {
            result.orphans.extend(
                others_tokens
                    .iter()
                    .map(|token| finding(token, "header-mismatch")),
            );
        }
    }
    for (id, name) in canonical {
        let bytes = std::fs::read(folder.join(&name))
            .map_err(|error| Refusal::new(format!("scenarios: cannot read {name}: {error}")))?;
        let stub = adapter.holds_stub_marker(&String::from_utf8_lossy(&bytes));
        let token = tokens.get(&id).cloned().unwrap_or_default();
        result.claims.insert(
            id,
            Claim {
                token,
                file_hash: h2(&bytes),
                stub,
            },
        );
    }
    result.orphans.sort();
    result.duplicates.sort();
    Ok(result)
}

/// The first line of a file (the first `HEADER_READ_LIMIT` bytes are read).
fn first_line(path: &std::path::Path) -> Option<String> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(HEADER_READ_LIMIT)
        .read_to_end(&mut bytes)
        .ok()?;
    String::from_utf8_lossy(&bytes).lines().next().map(str::to_string)
}
