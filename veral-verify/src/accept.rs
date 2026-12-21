//! `accept`: the write of the lock (R-126). Only an accept writes a row. The event is appended first and then
//! the row is rewritten, through `write_acceptance` (R-142). The binder does not check who accepts: the name is recorded, and the
//! lock and event files stay under the normal change review of their repository.
//!
//! The order of the checks: the approval reference; the config, the root and the spec; a scenario file that claims the scenario and
//! is no stub; the green record (of the tree now, a valid run, every claimed test of the scenario passed); the test names under
//! `stubs ids`; the red kind and the red run; the approval of a changed requirement (R-60). Nothing is written before the last
//! check.

use crate::closed::{RedKind, TestResult};
use crate::config::Config;
use crate::event::{Event, write_acceptances};
use crate::evidence::{Extras, acceptance_event, hashes_of};
use crate::fingerprint::{Outside, checked_fingerprint, place};
use crate::gate::{RedTree, check_red, check_red_file, check_red_tree};
use crate::harness::{Setup, harness_hash, read_spec, setup_of};
use crate::hash::h2;
use crate::lock::{Lock, LockRow};
use crate::record::RunRecord;
use crate::redkind::single;
use crate::refusal::{Refusal, invalid_run};
use crate::run::judge;
use crate::scenario_files::{Claim, Scan, scan};
use crate::spec::{Item, SpecJson};
use crate::verify::is_waived;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What one accept needs.
#[derive(Debug, Clone, Copy)]
pub struct AcceptRequest<'a> {
    /// The config file.
    pub config: &'a Path,
    /// The root id.
    pub root: &'a str,
    /// The compiled spec.
    pub spec_json: &'a Path,
    /// The scenario id.
    pub scenario: &'a str,
    /// The folder of the lock and the event file; it must be there.
    pub lock_folder: &'a Path,
    /// The record folder.
    pub record_folder: &'a Path,
    /// The green run record.
    pub green: &'a Path,
    /// The red run record (red kind `tdd` only).
    pub red: Option<&'a Path>,
    /// The red kind: one of `tdd`, `demo`, `none`.
    pub red_kind: &'a str,
    /// The commit of the red run, an opaque locator for the event (red kind `tdd` only).
    pub red_commit: Option<&'a str>,
    /// The repository that holds the red commit (red kind `tdd` only): the scenario file at the red commit must be the file now.
    pub repo: Option<&'a Path>,
    /// The reference of the approval of a changed requirement or a new waiver (R-60).
    pub approval: Option<&'a str>,
    /// Who accepts, recorded as `accepted_by`.
    pub by: &'a str,
}

/// What an accept did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accepted {
    /// The scenario that was accepted.
    pub scenario: String,
    /// A note for the caller: a stale guard was cleared.
    pub note: Option<String>,
}

/// The lock file and the event file of a root in a lock folder.
pub(crate) fn bind_files(folder: &Path, root: &str) -> (PathBuf, PathBuf) {
    (
        folder.join(format!("veral.{root}.lock")),
        folder.join(format!("veral.{root}.events")),
    )
}

/// A green record that was checked: it is of the tree now, a valid run, and holds a claimed test.
struct Green {
    record: RunRecord,
    digest: String,
    tree: String,
}

fn read_green(setup: &Setup, scanned: &Scan, file: &Path, record_folder: &Path) -> Result<Green, Refusal> {
    let bytes = std::fs::read(file).map_err(|error| {
        Refusal::new(format!(
            "accept: cannot read the green record {}: {error}",
            file.display()
        ))
    })?;
    let record = RunRecord::read(&String::from_utf8_lossy(&bytes))?;
    let now = checked_fingerprint(&setup.base, &setup.root, Outside { record_folder })?.value;
    if record.tree_fingerprint != now {
        return Err(Refusal::new(format!(
            "accept: the green record is of another tree ({}), not the tree now ({now})",
            record.tree_fingerprint
        )));
    }
    let claimed: BTreeSet<&str> = scanned
        .claims
        .values()
        .map(|claim| claim.token.as_str())
        .collect();
    let is_claimed = |id: &str| {
        setup
            .adapter
            .token_of_test(id)
            .is_some_and(|token| claimed.contains(token.as_str()))
    };
    judge(&record.tests, record.exit_code, &is_claimed).map_err(invalid_run)?;
    Ok(Green {
        record,
        digest: h2(&bytes),
        tree: now,
    })
}

/// The ids of the scenario's tests in a record, sorted, each of which must have passed.
/// A claimed test is its test binary and its full name (R-7): a test of the same module name in another binary is not one.
fn passed_ids(setup: &Setup, green: &Green, token: &str, scenario: &str) -> Result<Vec<String>, Refusal> {
    let binary = setup.adapter.scenario_binary(&setup.root.scenarios);
    let mut ids = BTreeSet::new();
    for test in &green.record.tests {
        let of_scenario = setup.adapter.token_of_test(&test.test_id).as_deref() == Some(token);
        if !of_scenario || !setup.adapter.is_in_binary(&test.test_id, &binary) {
            continue;
        }
        if test.result != TestResult::Pass {
            return Err(Refusal::new(format!(
                "accept: the test {} of {scenario} has not passed ({}); every claimed test of the scenario must have passed",
                test.test_id,
                test.result.as_str()
            )));
        }
        ids.insert(test.test_id.clone());
    }
    if ids.is_empty() {
        return Err(Refusal::new(format!(
            "accept: the green record holds no test of {scenario} in the test binary `{binary}`, none has passed"
        )));
    }
    Ok(ids.into_iter().collect())
}

/// Under `stubs ids` the tests are `then_1` to `then_<n>`, one for each `then` line (R-150).
fn check_names(setup: &Setup, compiled: &SpecJson, scenario: &str, ids: &[String]) -> Result<(), Refusal> {
    if setup.spec.stubs != "ids" {
        return Ok(());
    }
    let count = compiled
        .item("Scenario", scenario)
        .map_or(0, |item| item.values("then").count());
    let wanted: Vec<String> = (1..=count).map(|number| format!("then_{number}")).collect();
    let found: Vec<&str> = ids
        .iter()
        .map(|id| id.split_once(' ').map_or(id.as_str(), |(_, name)| name))
        .map(|name| name.split_once("::").map_or(name, |(_, rest)| rest))
        .collect();
    if let Some(bad) = found.iter().find(|name| !wanted.iter().any(|each| each == *name)) {
        return Err(Refusal::new(format!(
            "accept: the test `{bad}` of {scenario} is not named then_<n> for one of its {count} `then` lines (stubs ids)"
        )));
    }
    if let Some(missing) = wanted.iter().find(|name| !found.iter().any(|each| each == name)) {
        return Err(Refusal::new(format!(
            "accept: the scenario {scenario} has {count} `then` lines and its tests are then_<n>: {missing} is missing (stubs ids)"
        )));
    }
    Ok(())
}

/// Checks the red record and the red commit against the red kind; what is returned is the run id and the digest of the red record,
/// if there is one.
fn red_records(
    request: &AcceptRequest<'_>,
    red_kind: &RedKind,
    setup: &Setup,
    green: &Green,
    claim: &Claim,
) -> Result<Vec<(String, String)>, Refusal> {
    let mut used = Vec::new();
    match (red_kind, request.red, request.red_commit) {
        (RedKind::Tdd, Some(file), Some(commit)) => {
            let bytes = std::fs::read(file).map_err(|error| {
                Refusal::new(format!(
                    "accept: cannot read the red record {}: {error}",
                    file.display()
                ))
            })?;
            let red = RunRecord::read(&String::from_utf8_lossy(&bytes))?;
            check_red(&red, &green.record, &claim.token, setup.adapter)?;
            let repo = request.repo.ok_or_else(|| {
                Refusal::new(
                    "accept: the red kind tdd needs the repository of the red commit (--repo), to check the scenario file at that commit",
                )
            })?;
            let scenario_file = place(&setup.base, &setup.root.scenarios, "scenarios", true)?
                .join(setup.adapter.file_name(&claim.token));
            check_red_file(repo, commit, &scenario_file, &claim.file_hash)?;
            check_red_tree(
                &RedTree {
                    repo,
                    commit,
                    base: &setup.base,
                    root: &setup.root,
                    outside: Outside {
                        record_folder: request.record_folder,
                    },
                },
                &red.tree_fingerprint,
            )?;
            used.push((red.run_id, h2(&bytes)));
        }
        (RedKind::Tdd, Some(_), None) => {
            return Err(Refusal::new(
                "accept: the red kind tdd needs the red commit with the red record",
            ));
        }
        (RedKind::Tdd, None, _) => {
            return Err(Refusal::new(
                "accept: the red kind tdd needs a red record (and the red commit)",
            ));
        }
        (_, None, None) => {}
        _ => {
            return Err(Refusal::new(format!(
                "accept: a red record or a red commit goes only with the red kind tdd, not {}",
                request.red_kind
            )));
        }
    }
    Ok(used)
}

/// Accepts one scenario: checks everything, appends the event and rewrites the lock row.
pub fn accept(request: &AcceptRequest<'_>) -> Result<Accepted, Refusal> {
    check_name("accept", request.by)?;
    if let Some(approval) = request.approval {
        check_approval(approval)?;
    }
    let config = Config::read_file(request.config)?;
    let compiled = read_spec(request.spec_json)?;
    let setup = setup_of(&config, request.config, request.root, &compiled)?;
    let scenario = compiled
        .item("Scenario", request.scenario)
        .ok_or_else(|| Refusal::new(format!("accept: the spec has no Scenario {}", request.scenario)))?;
    let scanned = scan(&setup, &compiled)?;
    let claim = scanned.claims.get(&scenario.id).ok_or_else(|| {
        Refusal::new(format!(
            "accept: no scenario file claims {} (its name is the token `{}` and its first line the header of the scenario)",
            scenario.id,
            setup.adapter.token(&scenario.id).unwrap_or_default()
        ))
    })?;
    if claim.stub {
        return Err(Refusal::new(format!(
            "accept: the scenario file of {} is still a stub (it holds the stub marker line)",
            scenario.id
        )));
    }
    if !request.lock_folder.is_dir() {
        return Err(Refusal::new(format!(
            "accept: the lock folder {} is not there",
            request.lock_folder.display()
        )));
    }
    let green = read_green(&setup, &scanned, request.green, request.record_folder)?;
    let ids = passed_ids(&setup, &green, &claim.token, &scenario.id)?;
    check_names(&setup, &compiled, &scenario.id, &ids)?;
    let red_kind = single(&[request.red_kind])?;
    let mut records = red_records(request, &red_kind, &setup, &green, claim)?;
    records.push((green.record.run_id.clone(), green.digest.clone()));
    let hashes = hashes_of(&compiled, scenario, true)?;
    let row = LockRow {
        scenario: scenario.id.clone(),
        scenario_pin: scenario.pin(),
        requirements: hashes.requirements,
        terms: hashes.terms,
        test_file_hash: claim.file_hash.clone(),
        harness_hash: harness_hash(&setup, &compiled)?,
        root_hash: setup.root.hash.clone(),
        spec_hash: setup.spec.hash.clone(),
        test_ids: ids,
        red_kind,
        accepted_by: request.by.to_string(),
    };
    let (lock_file, event_file) = bind_files(request.lock_folder, request.root);
    let event = acceptance_event(
        &row,
        &Extras {
            root: request.root,
            scenario_hash: &scenario.hash,
            tree: &green.tree,
            records,
            red_commit: request.red_commit,
            approval: request.approval,
        },
    );
    // The lock is judged as the guarded write reads it (R-60, R-142), not as it was before the guard was taken.
    let checked = row.clone();
    let word_is_given = |earlier: &Lock| {
        let why = why_a_word_is_needed(earlier.row(&checked.scenario), &checked, scenario, &compiled);
        match why {
            Some(why) if request.approval.is_none() => Err(Refusal::new(why)),
            _ => Ok(()),
        }
    };
    let note = write_acceptances(&event_file, &lock_file, &[(event, row)], &word_is_given)?;
    Ok(Accepted {
        scenario: scenario.id.clone(),
        note,
    })
}

/// The name given by `--by` is recorded as it is written, so one that holds only spaces names nobody (R-126).
fn check_name(command: &str, by: &str) -> Result<(), Refusal> {
    if by.trim().is_empty() {
        return Err(Refusal::new(format!(
            "{command}: --by holds no name; give the name of who accepts"
        )));
    }
    Ok(())
}

/// An approval reference is one word that is not empty (R-60).
fn check_approval(approval: &str) -> Result<(), Refusal> {
    if approval.is_empty() || approval.chars().any(char::is_whitespace) {
        return Err(Refusal::new(format!(
            "accept: the approval reference `{}` is not one word; give the reference of the approval of the change (--approval)",
            approval.escape_debug()
        )));
    }
    Ok(())
}

/// Why this accept needs an approval reference (R-60), when it does: a requirement changed since the last accept of the
/// scenario, or the scenario has no earlier row and a requirement that it verifies holds a waiver that no accept has taken in.
fn why_a_word_is_needed(
    earlier: Option<&LockRow>,
    row: &LockRow,
    scenario: &Item,
    compiled: &SpecJson,
) -> Option<String> {
    match earlier {
        Some(old) if old.requirements != row.requirements => Some(format!(
            "accept: a requirement of {} changed since its last accept; accept it with the reference of the approval of the change (--approval)",
            row.scenario
        )),
        None if scenario
            .values("verifies")
            .any(|id| compiled.item("Requirement", id).is_some_and(is_waived)) =>
        {
            Some(format!(
                "accept: a requirement of {} holds a waiver that no accept has taken in yet; accept it with the reference of the approval of the waiver (--approval)",
                row.scenario
            ))
        }
        _ => None,
    }
}

/// What a harness accept needs.
#[derive(Debug, Clone, Copy)]
pub struct HarnessAcceptRequest<'a> {
    /// The config file.
    pub config: &'a Path,
    /// The root id.
    pub root: &'a str,
    /// The compiled spec.
    pub spec_json: &'a Path,
    /// The folder of the lock and the event file.
    pub lock_folder: &'a Path,
    /// The record folder.
    pub record_folder: &'a Path,
    /// The green run record of the new harness.
    pub green: &'a Path,
    /// Who accepts, recorded as `accepted_by`.
    pub by: &'a str,
}

/// Accepts a changed harness, config or spec for every scenario of a root at once (R-97, R-140). A row is rewritten
/// only when its scenario file, its pin and its requirements are what they were and the green record holds each of its tests
/// passed; if one row is not so, nothing is written.
pub fn accept_harness(request: &HarnessAcceptRequest<'_>) -> Result<Vec<Accepted>, Refusal> {
    check_name("accept-harness", request.by)?;
    let config = Config::read_file(request.config)?;
    let compiled = read_spec(request.spec_json)?;
    let setup = setup_of(&config, request.config, request.root, &compiled)?;
    let scanned = scan(&setup, &compiled)?;
    let green = read_green(&setup, &scanned, request.green, request.record_folder)?;
    let (lock_file, event_file) = bind_files(request.lock_folder, request.root);
    let lock = Lock::read_file(&lock_file)?;
    if lock.rows().is_empty() {
        return Err(Refusal::new(format!(
            "accept-harness: the root {} has no accepted scenario",
            request.root
        )));
    }
    let harness = harness_hash(&setup, &compiled)?;
    let mut changes = Vec::new();
    for old in lock.rows() {
        let id = &old.scenario;
        let not_so = |what: &str| {
            Refusal::new(format!(
                "accept-harness: {id} {what}; accept it alone, and nothing was written"
            ))
        };
        let item = compiled
            .item("Scenario", id)
            .ok_or_else(|| not_so("is not in the spec any more"))?;
        let claim = scanned
            .claims
            .get(id)
            .ok_or_else(|| not_so("has no scenario file that claims it"))?;
        if claim.file_hash != old.test_file_hash {
            return Err(not_so("has a scenario file that changed since its accept"));
        }
        let hashes = hashes_of(&compiled, item, false)?;
        if item.pin() != old.scenario_pin
            || hashes.requirements != old.requirements
            || hashes.terms != old.terms
        {
            return Err(not_so("changed in the spec since its accept"));
        }
        if passed_ids(&setup, &green, &claim.token, id)? != old.test_ids {
            return Err(not_so(
                "has tests in the green record that are not the tests of its row",
            ));
        }
        let mut row = old.clone();
        row.harness_hash.clone_from(&harness);
        row.root_hash.clone_from(&setup.root.hash);
        row.spec_hash.clone_from(&setup.spec.hash);
        row.accepted_by = request.by.to_string();
        changes.push((row, item.hash.clone()));
    }
    let scenarios: Vec<String> = changes.iter().map(|(row, _)| row.scenario.clone()).collect();
    let batch: Vec<(Event, LockRow)> = changes
        .into_iter()
        .map(|(row, scenario_hash)| {
            let event = acceptance_event(
                &row,
                &Extras {
                    root: request.root,
                    scenario_hash: &scenario_hash,
                    tree: &green.tree,
                    records: vec![(green.record.run_id.clone(), green.digest.clone())],
                    red_commit: None,
                    approval: None,
                },
            );
            (event, row)
        })
        .collect();
    // One guard and one write of the lock for every row, so that a failure cannot leave some rows changed (R-142).
    let note = write_acceptances(&event_file, &lock_file, &batch, &|_| Ok(()))?;
    let mut done: Vec<Accepted> = scenarios
        .into_iter()
        .map(|scenario| Accepted { scenario, note: None })
        .collect();
    if let Some(first) = done.first_mut() {
        first.note = note;
    }
    Ok(done)
}
