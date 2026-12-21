//! The command line: `read` (every input the binder reads, with its shape checks), `fingerprint`, `stubs`, `run` (stages B and C),
//! `accept`, `accept-harness`, `verify` and `red check` (stage D1).
//!
//! Exit codes: 0 read or taken, a run that left a record, stubs made or kept, an accept written, a verdict with no finding (or,
//! in the non-strict mode, no orphan or duplicate); 1 a verdict with a finding (an orphan or a duplicate, or in the strict mode a
//! hole); 2 a refusal, an invalid run or a use that cannot run (R-29, R-30, R-78, R-148).

use crate::accept::{AcceptRequest, HarnessAcceptRequest, accept, accept_harness};
use crate::config::Config;
use crate::event::Event;
use crate::fingerprint::{Outside, checked_fingerprint, ignore_line};
use crate::fsw::replace;
use crate::gate::check_red;
use crate::harness::{read_spec, setup_of};
use crate::links::{ApprovalRecord, ImplementsRecord};
use crate::lock::Lock;
use crate::record::RunRecord;
use crate::refusal::{EXIT_REFUSED, Refusal};
use crate::run::{RunRequest, run as run_test_command};
use crate::spec::SpecJson;
use crate::stubs::write_stubs;
use crate::verify::{VerifyRequest, verify};
use std::io::Write;
use std::path::Path;

/// The text printed for a use that cannot run.
const USAGE: &str = "usage: veral read <spec|lock|run-record|events|approval|implements|config> <file>\n       veral fingerprint <config> <root> <record folder>\n       veral stubs <config> <root> <spec.json>\n       veral run <config> <root> <spec.json> <record folder> [--run-id <id>] -- <test command>...
       veral accept <config> <root> <spec.json> <scenario> <lock folder> <record folder> <green record> <red kind> --by <name> [--red <red record>] [--red-commit <commit> --repo <repository>] [--approval <reference>]
       veral accept-harness <config> <root> <spec.json> <lock folder> <record folder> <green record> --by <name>
       veral verify <config> <spec.json> <record folder> <lock folder> <verdict file> [--strict]
       veral red check <config> <root> <spec.json> <scenario> <red record> <green record>

Run `veral --help` for all commands.";

/// The options after the fixed arguments of a command: each is a name that takes a value, and each may be given once.
fn options<'a>(
    rest: &[&'a str],
    allowed: &[&str],
    flags: &[&str],
) -> Result<Vec<(&'a str, Option<&'a str>)>, Refusal> {
    let mut found: Vec<(&str, Option<&str>)> = Vec::new();
    let mut words = rest.iter();
    while let Some(&word) = words.next() {
        let takes_value = allowed.contains(&word);
        if !takes_value && !flags.contains(&word) {
            return Err(Refusal::new(format!("unknown option `{word}`\n{USAGE}")));
        }
        if found.iter().any(|(name, _)| *name == word) {
            return Err(Refusal::new(format!("the option `{word}` is given twice")));
        }
        let value = if takes_value {
            Some(
                *words
                    .next()
                    .ok_or_else(|| Refusal::new(format!("the option `{word}` needs a value")))?,
            )
        } else {
            None
        };
        found.push((word, value));
    }
    Ok(found)
}

fn option_of<'a>(found: &[(&str, Option<&'a str>)], name: &str) -> Option<&'a str> {
    found
        .iter()
        .find(|(each, _)| *each == name)
        .and_then(|(_, value)| *value)
}

fn accept_command(fixed: &[&str], rest: &[&str]) -> Result<(u8, String), Refusal> {
    let [
        config,
        root,
        spec_json,
        scenario,
        lock_folder,
        record_folder,
        green,
        red_kind,
    ] = fixed
    else {
        return Err(Refusal::new(USAGE));
    };
    let found = options(
        rest,
        &["--by", "--red", "--red-commit", "--repo", "--approval"],
        &[],
    )?;
    let by = option_of(&found, "--by").ok_or_else(|| Refusal::new("accept: --by is needed"))?;
    let accepted = accept(&AcceptRequest {
        config: Path::new(config),
        root,
        spec_json: Path::new(spec_json),
        scenario,
        lock_folder: Path::new(lock_folder),
        record_folder: Path::new(record_folder),
        green: Path::new(green),
        red: option_of(&found, "--red").map(Path::new),
        red_kind,
        red_commit: option_of(&found, "--red-commit"),
        repo: option_of(&found, "--repo").map(Path::new),
        approval: option_of(&found, "--approval"),
        by,
    })?;
    let mut text = format!("accept {root} {}: written", accepted.scenario);
    if let Some(note) = accepted.note {
        text.push('\n');
        text.push_str(&note);
    }
    Ok((0, text))
}

fn accept_harness_command(fixed: &[&str], rest: &[&str]) -> Result<(u8, String), Refusal> {
    let [config, root, spec_json, lock_folder, record_folder, green] = fixed else {
        return Err(Refusal::new(USAGE));
    };
    let found = options(rest, &["--by"], &[])?;
    let by = option_of(&found, "--by").ok_or_else(|| Refusal::new("accept-harness: --by is needed"))?;
    let done = accept_harness(&HarnessAcceptRequest {
        config: Path::new(config),
        root,
        spec_json: Path::new(spec_json),
        lock_folder: Path::new(lock_folder),
        record_folder: Path::new(record_folder),
        green: Path::new(green),
        by,
    })?;
    let mut lines = vec![format!("accept-harness {root}: {} rows written", done.len())];
    lines.extend(done.into_iter().filter_map(|each| each.note));
    Ok((0, lines.join("\n")))
}

fn verify_command(fixed: &[&str], rest: &[&str]) -> Result<(u8, String), Refusal> {
    let [config, spec_json, record_folder, lock_folder, verdict_file] = fixed else {
        return Err(Refusal::new(USAGE));
    };
    let found = options(rest, &[], &["--strict"])?;
    let verdict = verify(&VerifyRequest {
        config: Path::new(config),
        spec_json: Path::new(spec_json),
        record_folder: Path::new(record_folder),
        lock_folder: Path::new(lock_folder),
        strict: found.iter().any(|(name, _)| *name == "--strict"),
    });
    let verdict = match verdict {
        Ok(verdict) => verdict,
        Err(refusal) => {
            // R-30, R-78: no verdict of an invalid run is trusted, so the verdict file of an earlier run goes too.
            let removed = std::fs::remove_file(verdict_file);
            return Err(match removed {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => Refusal::new(format!(
                    "{}\nverify: cannot remove the old verdict file {verdict_file}: {error}",
                    refusal.message()
                )),
                _ => refusal,
            });
        }
    };
    replace(Path::new(verdict_file), verdict.file.as_bytes())?;
    Ok((verdict.code, verdict.print.trim_end().to_string()))
}

fn red_check(
    config: &str,
    root: &str,
    spec_json: &str,
    scenario: &str,
    red: &str,
    green: &str,
) -> Result<String, Refusal> {
    let loaded = Config::read_file(Path::new(config))?;
    let compiled = read_spec(Path::new(spec_json))?;
    let setup = setup_of(&loaded, Path::new(config), root, &compiled)?;
    let token = setup.adapter.token(scenario)?;
    let run_record = |file: &str| {
        std::fs::read_to_string(file)
            .map_err(|error| Refusal::new(format!("red check: cannot read {file}: {error}")))
            .and_then(|text| RunRecord::read(&text))
    };
    check_red(&run_record(red)?, &run_record(green)?, &token, setup.adapter)?;
    Ok(format!(
        "red check {root} {scenario}: every claimed test failed by assertion"
    ))
}

/// Runs the command (the arguments without the program name) and returns the exit code.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let plain = |result: Result<String, Refusal>| result.map(|text| (0, text));
    let result = match words.as_slice() {
        ["read", kind, file] => plain(read(kind, Path::new(file))),
        ["fingerprint", config, root, record_folder] => {
            plain(fingerprint(Path::new(config), root, Path::new(record_folder)))
        }
        ["stubs", config, root, spec_json] => plain(stubs(Path::new(config), root, Path::new(spec_json))),
        ["accept", rest @ ..] if rest.len() >= 8 => accept_command(&rest[..8], &rest[8..]),
        ["accept-harness", rest @ ..] if rest.len() >= 6 => accept_harness_command(&rest[..6], &rest[6..]),
        ["verify", rest @ ..] if rest.len() >= 5 => verify_command(&rest[..5], &rest[5..]),
        ["red", "check", config, root, spec_json, scenario, red, green] => {
            plain(red_check(config, root, spec_json, scenario, red, green))
        }
        ["run", config, root, spec_json, record_folder, rest @ ..] => {
            plain(run_words(config, root, spec_json, record_folder, rest))
        }
        _ => Err(Refusal::new(USAGE)),
    };
    match result {
        Ok((code, text)) => {
            let _ = writeln!(out, "{text}");
            code
        }
        Err(refusal) => {
            let _ = writeln!(err, "{refusal}");
            EXIT_REFUSED
        }
    }
}

fn read(kind: &str, file: &Path) -> Result<String, Refusal> {
    if kind == "config" {
        let config = Config::read_file(file)?;
        return Ok(format!(
            "ok: config: {} roots, {} specs",
            config.roots.len(),
            config.specs.len()
        ));
    }
    let text = std::fs::read_to_string(file)
        .map_err(|error| Refusal::new(format!("{kind}: cannot read {}: {error}", file.display())))?;
    match kind {
        "spec" => Ok(format!("ok: spec: {} items", SpecJson::read(&text)?.items.len())),
        "lock" => Ok(format!("ok: lock: {} rows", Lock::read(&text)?.rows().len())),
        "run-record" => Ok(format!(
            "ok: run-record: {} tests",
            RunRecord::read(&text)?.tests.len()
        )),
        "events" => Ok(format!("ok: events: {} lines", Event::read_all(&text)?.len())),
        "approval" => ApprovalRecord::read(&text).map(|_| "ok: approval".to_string()),
        "implements" => ImplementsRecord::read(&text).map(|_| "ok: implements".to_string()),
        other => Err(Refusal::new(format!("unknown kind `{other}`\n{USAGE}"))),
    }
}

fn stubs(config: &Path, root: &str, spec_json: &Path) -> Result<String, Refusal> {
    let loaded = Config::read_file(config)?;
    let declared = loaded
        .root(root)
        .ok_or_else(|| Refusal::new(format!("config: it has no Root `{root}`")))?;
    let spec = loaded.spec(&declared.spec).ok_or_else(|| {
        Refusal::new(format!(
            "config: the Root {root} uses the spec `{}`, which is not declared",
            declared.spec
        ))
    })?;
    let text = std::fs::read_to_string(spec_json)
        .map_err(|error| Refusal::new(format!("spec.json: cannot read {}: {error}", spec_json.display())))?;
    let folder = Config::folder_of(config)?;
    let report = write_stubs(&folder, declared, spec, &SpecJson::read(&text)?)?;
    Ok(format!(
        "stubs {root}: wrote {}, kept {}",
        report.written.len(),
        report.kept.len()
    ))
}

/// `run` after its fixed arguments: the options, `--`, then the test command.
fn run_words(
    config: &str,
    root: &str,
    spec_json: &str,
    record_folder: &str,
    rest: &[&str],
) -> Result<String, Refusal> {
    let Some(end) = rest.iter().position(|word| *word == "--") else {
        return Err(Refusal::new(USAGE));
    };
    let found = options(&rest[..end], &["--run-id"], &[])?;
    let command: Vec<String> = rest[end + 1..].iter().map(ToString::to_string).collect();
    run_command(&RunRequest {
        run_id: option_of(&found, "--run-id"),
        config: Path::new(config),
        root,
        spec_json: Path::new(spec_json),
        record_folder: Path::new(record_folder),
        command: &command,
    })
}

fn run_command(request: &RunRequest<'_>) -> Result<String, Refusal> {
    let summary = run_test_command(request)?;
    let name = summary
        .record_file
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().to_string());
    let mut text = format!(
        "run {}: run id {}, claimed {}, record {name}",
        request.root, summary.record.run_id, summary.claimed
    );
    if !summary.unclaimed_failures.is_empty() {
        text = format!(
            "{text}\nunclaimed failures: {}",
            summary.unclaimed_failures.join(", ")
        );
    }
    text.push('\n');
    text.push_str(&summary.ignore_line);
    Ok(text)
}

fn fingerprint(config: &Path, root: &str, record_folder: &Path) -> Result<String, Refusal> {
    let loaded = Config::read_file(config)?;
    let declared = loaded
        .root(root)
        .ok_or_else(|| Refusal::new(format!("config: it has no Root `{root}`")))?;
    let folder = match config.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let taken = checked_fingerprint(folder, declared, Outside { record_folder })?;
    Ok(format!(
        "fingerprint {root}: {}\n{}",
        taken.value,
        ignore_line(root, &taken.ignore_list)
    ))
}
