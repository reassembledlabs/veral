//! `verify`, layers L1a and L1b: the state of each pair of scenario and root, with the hole reasons in their fixed order, the orphans
//! and duplicates, the two modes and the verdict file (R-9 to R-13, R-15, R-16, R-22 to R-31, R-33, R-36, R-44 to R-46,
//! R-53 to R-56, R-68, R-69, R-77, R-78, R-81 to R-86, R-93, R-98, R-118, R-119, R-128, R-133, R-134, R-137, R-140, R-144, R-154).
//!
//! `verify` reads the spec, the config, the lock, the event files and the run records, and never a result file (R-46). It reads only
//! the records whose fingerprint is the tree now (R-133), and every record that it reads must be a valid run (R-30, R-44, R-93).

use crate::closed::{RedKind, TestResult};
use crate::config::Config;
use crate::event::Event;
use crate::evidence::{backs, hashes_of};
use crate::fingerprint::{Outside, checked_fingerprint, ignore_line};
use crate::harness::{Setup, harness_hash, read_spec, setup_of};
use crate::lock::{Lock, LockRow, natural_cmp};
use crate::record::RunRecord;
use crate::redkind::red_line;
use crate::refusal::{Refusal, invalid_run};
use crate::run::{judge, record_name};
use crate::scenario_files::{Finding, Scan, scan};
use crate::spec::{Item, SpecJson};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What a verify needs.
#[derive(Debug, Clone, Copy)]
pub struct VerifyRequest<'a> {
    /// The config file.
    pub config: &'a Path,
    /// The compiled spec.
    pub spec_json: &'a Path,
    /// The record folder.
    pub record_folder: &'a Path,
    /// The folder of the lock files and the event files.
    pub lock_folder: &'a Path,
    /// The strict mode: a hole exits 1 (R-27, R-29).
    pub strict: bool,
}

/// The verdict: the text of the verdict file, the text printed and the exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// The text of the verdict file (R-26, R-144): the same in both modes.
    pub file: String,
    /// The text printed (R-137: the ignore list is only here).
    pub print: String,
    /// 0, or 1 for a finding (an orphan, a duplicate, or in the strict mode a hole).
    pub code: u8,
}

/// The state of one pair of scenario and root.
struct Pair {
    scenario: String,
    root: String,
    state: &'static str,
    gating: bool,
    reasons: Vec<&'static str>,
    red_kind: Option<RedKind>,
    /// The requirements that the scenario verifies and that are approved.
    approved: Vec<String>,
}

/// What the records say about one test id (R-133, R-134).
#[derive(PartialEq, Eq)]
enum Seen {
    Pass,
    Fail,
    Skip,
    Absent,
    Undecided,
}

/// Every record of the tree now must say it, so a record that lacks the id makes it `Absent`, and records that disagree make it
/// `Undecided`.
fn observe(records: &[RunRecord], id: &str) -> Seen {
    if records.is_empty() {
        return Seen::Absent;
    }
    let mut results = Vec::new();
    for record in records {
        let found: Vec<&TestResult> = record
            .tests
            .iter()
            .filter(|test| test.test_id == id)
            .map(|test| &test.result)
            .collect();
        if found.is_empty() {
            return Seen::Absent;
        }
        results.extend(found);
    }
    for (wanted, seen) in [
        (TestResult::Pass, Seen::Pass),
        (TestResult::Fail, Seen::Fail),
        (TestResult::Skip, Seen::Skip),
    ] {
        if results.iter().all(|each| **each == wanted) {
            return seen;
        }
    }
    Seen::Undecided
}

/// The records of the tree now for one root, and how many of the root's records are of another tree.
struct Records {
    now: Vec<RunRecord>,
    other: usize,
    /// The files of the root whose name is not the name of their run id: they are not read, and the print says so.
    misnamed: Vec<String>,
}

fn read_records(
    setup: &Setup,
    request: &VerifyRequest<'_>,
    tree: &str,
    claimed: &BTreeSet<String>,
) -> Result<Records, Refusal> {
    let root = &setup.root.id;
    let mut names = Vec::new();
    if let Ok(entries) = std::fs::read_dir(request.record_folder) {
        for entry in entries {
            let entry = entry.map_err(|error| {
                Refusal::new(format!(
                    "records: cannot list {}: {error}",
                    request.record_folder.display()
                ))
            })?;
            let is_file = entry.metadata().is_ok_and(|meta| meta.is_file());
            if let (true, Some(name)) = (is_file, entry.file_name().to_str().map(str::to_string))
                && name.starts_with(&format!("run.{root}."))
                && Path::new(&name).extension().is_some_and(|ext| ext == "json")
            {
                names.push(name);
            }
        }
    }
    names.sort();
    let mut records = Records {
        now: Vec::new(),
        other: 0,
        misnamed: Vec::new(),
    };
    for name in names {
        let path = request.record_folder.join(&name);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| Refusal::new(format!("records: cannot read {}: {error}", path.display())))?;
        let record = RunRecord::read(&text)?;
        if record_name(root, &record.run_id).ok().as_deref() != Some(name.as_str()) {
            records.misnamed.push(name);
            continue;
        }
        if record.tree_fingerprint != tree {
            records.other += 1;
            continue;
        }
        let is_claimed = |id: &str| {
            setup
                .adapter
                .token_of_test(id)
                .is_some_and(|token| claimed.contains(&token))
        };
        judge(&record.tests, record.exit_code, &is_claimed)
            .map_err(|reason| invalid_run(format!("the record {name}: {reason}")))?;
        records.now.push(record);
    }
    Ok(records)
}

pub(crate) fn is_waived(requirement: &Item) -> bool {
    requirement
        .first("waiver")
        .is_some_and(|text| !text.trim().is_empty())
}

/// Everything one root's pairs are judged by.
struct RootView<'a> {
    setup: &'a Setup,
    compiled: &'a SpecJson,
    scanned: &'a Scan,
    lock: &'a Lock,
    events: &'a [Event],
    records: &'a [RunRecord],
    harness: &'a str,
}

fn pair_of(view: &RootView<'_>, scenario: &Item) -> Pair {
    let root = &view.setup.root.id;
    let row = view.lock.row(&scenario.id);
    let hashes = hashes_of(view.compiled, scenario, false).unwrap_or_default();
    let approved: Vec<String> = scenario
        .values("verifies")
        .filter(|id| {
            view.compiled
                .item("Requirement", id)
                .and_then(|each| each.first("status"))
                == Some("approved")
        })
        .map(str::to_string)
        .collect();
    let mut pair = Pair {
        scenario: scenario.id.clone(),
        root: root.clone(),
        state: "bound",
        gating: !approved.is_empty(),
        reasons: Vec::new(),
        red_kind: row.map(|each| each.red_kind.clone()),
        approved,
    };
    let Some(claim) = view.scanned.claims.get(&scenario.id) else {
        pair.reasons.push("no-file");
        pair.state = "hole";
        return pair;
    };
    let backed = row.is_some_and(|each| backs(each, root, view.events));
    if !backed {
        pair.reasons.push("unaccepted");
    }
    if claim.stub {
        pair.reasons.push("stub");
    }
    if let Some(row) = row {
        row_reasons(
            view,
            scenario,
            claim.file_hash.as_str(),
            &hashes.requirements,
            &hashes.terms,
            row,
            &mut pair,
        );
    }
    pair.state = if pair.reasons.is_empty() { "bound" } else { "hole" };
    let waived = row.is_some_and(|each| {
        backed
            && !pair.approved.is_empty()
            && each.requirements == hashes.requirements
            && pair
                .approved
                .iter()
                .all(|id| view.compiled.item("Requirement", id).is_some_and(is_waived))
    });
    if waived {
        pair.state = "waived";
        pair.reasons.clear();
    }
    pair
}

/// The reasons that a row adds, in the fixed order of the Term `hole-reason`.
fn row_reasons(
    view: &RootView<'_>,
    scenario: &Item,
    file_hash: &str,
    requirements: &BTreeMap<String, String>,
    terms: &BTreeMap<String, String>,
    row: &LockRow,
    pair: &mut Pair,
) {
    let setup = view.setup;
    let token = view
        .scanned
        .claims
        .get(&scenario.id)
        .map_or("", |claim| claim.token.as_str());
    if row.scenario_pin != scenario.pin() {
        pair.reasons.push("stale-scenario");
    }
    if &row.requirements != requirements || &row.terms != terms {
        pair.reasons.push("stale-requirement");
    }
    let extra = view.records.iter().flat_map(|record| &record.tests).any(|test| {
        setup.adapter.token_of_test(&test.test_id).as_deref() == Some(token)
            && !row.test_ids.contains(&test.test_id)
    });
    if row.test_file_hash != file_hash || extra {
        pair.reasons.push("judge-changed");
    }
    if row.harness_hash != view.harness
        || row.root_hash != setup.root.hash
        || row.spec_hash != setup.spec.hash
    {
        pair.reasons.push("harness-changed");
    }
    let seen: Vec<Seen> = row.test_ids.iter().map(|id| observe(view.records, id)).collect();
    for (wanted, name) in [
        (Seen::Fail, "failing"),
        (Seen::Skip, "skipped"),
        (Seen::Absent, "not-run"),
        (Seen::Undecided, "undecided"),
    ] {
        if seen.contains(&wanted) {
            pair.reasons.push(name);
        }
    }
    if setup.root.origin == "new" && row.red_kind == RedKind::None {
        pair.reasons.push("unproven");
    }
}

/// What one root contributes to the verdict.
struct RootReport {
    pairs: Vec<Pair>,
    orphans: Vec<Finding>,
    duplicates: Vec<Finding>,
    lines: Vec<String>,
    after_pairs: Vec<String>,
}

fn pair_text(pair: &Pair) -> String {
    let state = match pair.state {
        "hole" => format!("hole {} [{}]", pair.reasons[0], pair.reasons.join(", ")),
        other => other.to_string(),
    };
    let mut text = format!("{} {}: {state}", pair.scenario, pair.root);
    if !pair.gating {
        text.push_str(" (draft: not counted)");
    }
    text
}

/// Reads the event file of a root; a file that is not there is no events.
fn read_events(event_file: &Path) -> Result<Vec<Event>, Refusal> {
    match std::fs::read_to_string(event_file) {
        Ok(text) => Event::read_all(&text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(Refusal::new(format!(
            "events: cannot read {}: {error}",
            event_file.display()
        ))),
    }
}

/// The test ids that the records of the tree now hold, sorted by what claims them.
struct TestCensus {
    plain_ids: BTreeSet<String>,
    claimed_ids: BTreeSet<String>,
    failed_plain: BTreeSet<String>,
}

/// Counts the tests of the records, and adds the stray segments to the orphans and the ids that appear twice to the duplicates.
fn census_of_tests(
    setup: &Setup,
    records: &[RunRecord],
    claimed: &BTreeSet<String>,
    spec_tokens: &BTreeSet<String>,
    (orphans, duplicates): (&mut Vec<Finding>, &mut Vec<Finding>),
) -> TestCensus {
    let mut census = TestCensus {
        plain_ids: BTreeSet::new(),
        claimed_ids: BTreeSet::new(),
        failed_plain: BTreeSet::new(),
    };
    for record in records {
        let mut counted = BTreeMap::<&str, usize>::new();
        for test in &record.tests {
            *counted.entry(test.test_id.as_str()).or_default() += 1;
            let token = setup.adapter.token_of_test(&test.test_id);
            if token.as_ref().is_some_and(|each| claimed.contains(each)) {
                census.claimed_ids.insert(test.test_id.clone());
                continue;
            }
            census.plain_ids.insert(test.test_id.clone());
            if test.result == TestResult::Fail {
                census.failed_plain.insert(test.test_id.clone());
            }
            if let Some(stray) = token.filter(|each| spec_tokens.contains(each)) {
                orphans.push(Finding {
                    subject: stray,
                    why: "stray-segment".to_string(),
                });
            }
        }
        duplicates.extend(
            counted
                .into_iter()
                .filter(|(_, number)| *number > 1)
                .map(|(id, _)| Finding {
                    subject: id.to_string(),
                    why: "test-id-twice".to_string(),
                }),
        );
    }
    census
}

/// The lines about the records and the tests of one root.
fn record_lines(root: &str, records: &Records, census: &TestCensus) -> Vec<String> {
    let mut lines = vec![format!(
        "records {root}: {} read, {} of another tree",
        records.now.len(),
        records.other
    )];
    if !records.misnamed.is_empty() {
        lines.push(format!(
            "records {root}: not read, its name does not match its run id: {}",
            records.misnamed.join(", ")
        ));
    }
    if !records.now.is_empty() {
        lines.push(format!(
            "tests {root}: {} claimed, {} plain",
            census.claimed_ids.len(),
            census.plain_ids.len()
        ));
    }
    if !census.failed_plain.is_empty() {
        lines.push(format!(
            "unclaimed failures {root}: {}",
            census.failed_plain.iter().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    lines
}

fn verify_root(
    setup: &Setup,
    compiled: &SpecJson,
    request: &VerifyRequest<'_>,
) -> Result<RootReport, Refusal> {
    let root = &setup.root.id;
    let scanned = scan(setup, compiled)?;
    let fingerprint = checked_fingerprint(
        &setup.base,
        &setup.root,
        Outside {
            record_folder: request.record_folder,
        },
    )?;
    let claimed: BTreeSet<String> = scanned.claims.values().map(|claim| claim.token.clone()).collect();
    let records = read_records(setup, request, &fingerprint.value, &claimed)?;
    let (lock_file, event_file) = crate::accept::bind_files(request.lock_folder, root);
    let lock = Lock::read_file(&lock_file)?;
    let events = read_events(&event_file)?;
    let harness = harness_hash(setup, compiled)?;
    let view = RootView {
        setup,
        compiled,
        scanned: &scanned,
        lock: &lock,
        events: &events,
        records: &records.now,
        harness: &harness,
    };
    let mut scenarios: Vec<&Item> = compiled
        .items
        .iter()
        .filter(|item| item.class == "Scenario")
        .collect();
    scenarios.sort_by(|left, right| natural_cmp(&left.id, &right.id));
    let pairs: Vec<Pair> = scenarios
        .iter()
        .map(|scenario| pair_of(&view, scenario))
        .collect();

    let mut orphans = scanned.orphans.clone();
    let mut duplicates = scanned.duplicates.clone();
    for row in lock.rows() {
        if !scanned.claims.contains_key(&row.scenario) {
            orphans.push(Finding {
                subject: row.scenario.clone(),
                why: "lock-row-without-file".to_string(),
            });
        }
    }
    let spec_tokens: BTreeSet<String> = scenarios
        .iter()
        .filter_map(|scenario| setup.adapter.token(&scenario.id).ok())
        .collect();
    let census = census_of_tests(
        setup,
        &records.now,
        &claimed,
        &spec_tokens,
        (&mut orphans, &mut duplicates),
    );
    orphans.sort();
    orphans.dedup();
    duplicates.sort();
    duplicates.dedup();

    let lines = record_lines(root, &records, &census);
    let mut after_pairs = Vec::new();
    after_pairs.extend(
        orphans
            .iter()
            .map(|each| format!("orphan {root}: {} {}", each.subject, each.why)),
    );
    after_pairs.extend(
        duplicates
            .iter()
            .map(|each| format!("duplicate {root}: {} {}", each.subject, each.why)),
    );
    after_pairs.push(ignore_line(root, &fingerprint.ignore_list));
    Ok(RootReport {
        pairs,
        orphans,
        duplicates,
        lines,
        after_pairs,
    })
}

/// The `red` object of a requirement line: `tdd`, `demo` and `none` always, then any other kind by name.
fn red_object(kinds: &[RedKind]) -> Value {
    let mut counts: BTreeMap<String, usize> = ["tdd", "demo", "none"]
        .iter()
        .map(|name| ((*name).to_string(), 0))
        .collect();
    for kind in kinds {
        *counts.entry(kind.as_str().to_string()).or_default() += 1;
    }
    json!(counts)
}

/// Verifies every pair of scenario and root. A refusal (an invalid run, an unreadable input) is exit 2 and writes no verdict.
pub fn verify(request: &VerifyRequest<'_>) -> Result<Verdict, Refusal> {
    let config = Config::read_file(request.config)?;
    let compiled = read_spec(request.spec_json)?;
    let mut reports = Vec::new();
    for root in &config.roots {
        let setup = setup_of(&config, request.config, &root.id, &compiled)?;
        reports.push(verify_root(&setup, &compiled, request)?);
    }
    let mut requirements: Vec<&Item> = compiled
        .items
        .iter()
        .filter(|item| item.class == "Requirement")
        .collect();
    requirements.sort_by(|left, right| natural_cmp(&left.id, &right.id));
    let all_pairs: Vec<&Pair> = reports.iter().flat_map(|report| &report.pairs).collect();
    let mut print = vec![format!(
        "mode: {}",
        if request.strict { "strict" } else { "non-strict" }
    )];
    let mut file = Vec::new();
    for requirement in requirements {
        let status = requirement.first("status").unwrap_or("");
        let counted: Vec<&&Pair> = all_pairs
            .iter()
            .filter(|pair| status == "approved" && pair.approved.contains(&requirement.id))
            .collect();
        let count = |state: &str| counted.iter().filter(|pair| pair.state == state).count();
        let kinds: Vec<RedKind> = counted.iter().filter_map(|pair| pair.red_kind.clone()).collect();
        print.push(format!(
            "requirement {} ({status}): bound {}, hole {}, waived {}; {}",
            requirement.id,
            count("bound"),
            count("hole"),
            count("waived"),
            red_line(&kinds)
        ));
        file.push(crate::json::canonical(&json!({
            "kind": "requirement",
            "requirement": requirement.id,
            "status": status,
            "counts": {"bound": count("bound"), "hole": count("hole"), "waived": count("waived")},
            "red": red_object(&kinds),
        })));
    }
    for report in &reports {
        print.extend(report.lines.iter().cloned());
        for pair in &report.pairs {
            print.push(pair_text(pair));
            let mut line = json!({
                "kind": "pair", "scenario": pair.scenario, "root": pair.root, "state": pair.state,
                "gating": pair.gating, "reasons": pair.reasons,
            });
            if pair.state == "hole" {
                line["reason"] = json!(pair.reasons[0]);
            }
            if let Some(kind) = &pair.red_kind {
                line["red_kind"] = json!(kind.as_str());
            }
            file.push(crate::json::canonical(&line));
        }
        print.extend(report.after_pairs.iter().cloned());
    }
    let root_of = |index: usize| config.roots[index].id.as_str();
    for (kind, pick) in [("orphan", true), ("duplicate", false)] {
        for (index, report) in reports.iter().enumerate() {
            let findings = if pick { &report.orphans } else { &report.duplicates };
            for each in findings {
                file.push(crate::json::canonical(
                    &json!({"kind": kind, "root": root_of(index), "subject": each.subject, "why": each.why}),
                ));
            }
        }
    }
    let gating = |state: &str| {
        all_pairs
            .iter()
            .filter(|pair| pair.gating && pair.state == state)
            .count()
    };
    let orphans: usize = reports.iter().map(|report| report.orphans.len()).sum();
    let duplicates: usize = reports.iter().map(|report| report.duplicates.len()).sum();
    let draft = all_pairs.iter().filter(|pair| !pair.gating).count();
    let (bound, hole, waived) = (gating("bound"), gating("hole"), gating("waived"));
    print.push(format!(
        "counts: bound {bound}, hole {hole}, waived {waived}, orphan {orphans}, duplicate {duplicates}, draft {draft}"
    ));
    print.push("note: one clean run does not show a test to be stable".to_string());
    file.push(crate::json::canonical(&json!({
        "kind": "counts", "bound": bound, "hole": hole, "waived": waived,
        "orphan": orphans, "duplicate": duplicates, "draft": draft,
    })));
    let found = orphans + duplicates > 0 || (request.strict && hole > 0);
    Ok(Verdict {
        file: format!("{}\n", file.join("\n")),
        print: format!("{}\n", print.join("\n")),
        code: u8::from(found),
    })
}
