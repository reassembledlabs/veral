//! `run`: one test command, and the run record it leaves (R-37 to R-45, R-48, R-93). It reads the results the command wrote.
//!
//! The order: the run id is taken or made (R-37) and checked, then the config and the spec; the declared result paths are deleted;
//! the tree is fingerprinted; the command runs; the tree is fingerprinted again; the results are read; the run is judged by its
//! claimed tests; the record is written new. An invalid run writes no record and ends with exit code 2.

use crate::adapter::{Adapter, adapter_for};
use crate::config::{Config, RootDecl};
use crate::fingerprint::{Outside, checked_fingerprint, fingerprint, ignore_line, parts_of, place, resolve};
use crate::fsw::write_new;
use crate::record::{RunRecord, TestOutcome};
use crate::refusal::{Refusal, invalid_run};
use crate::spec::SpecJson;
use crate::stubs::claimed_tokens;
use std::path::{Path, PathBuf};

/// What one run needs.
#[derive(Debug, Clone, Copy)]
pub struct RunRequest<'a> {
    /// The id of the run; when none is given, one is made from the time and the process id.
    pub run_id: Option<&'a str>,
    /// The config file; its folder is the working folder of the command.
    pub config: &'a Path,
    /// The root id.
    pub root: &'a str,
    /// The compiled spec of the root.
    pub spec_json: &'a Path,
    /// The folder for the run records.
    pub record_folder: &'a Path,
    /// The test command and its arguments.
    pub command: &'a [String],
}

/// What a valid run left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummary {
    /// The record file.
    pub record_file: PathBuf,
    /// The record, as written.
    pub record: RunRecord,
    /// How many claimed tests the run holds.
    pub claimed: usize,
    /// The ids of the unclaimed tests that failed (R-45).
    pub unclaimed_failures: Vec<String>,
    /// The effective ignore list, printed beside the verdict (R-137).
    pub ignore_line: String,
}

/// The judgement of a run by its claimed tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judgement {
    /// How many claimed tests the run holds.
    pub claimed: usize,
    /// The ids of the unclaimed tests that failed.
    pub unclaimed_failures: Vec<String>,
}

/// A root id or a run id as part of a file name: 1 to 128 of `A-Z a-z 0-9 . _ -`, and not `.` or `..`.
fn plain(what: &str, text: &str) -> Result<(), Refusal> {
    let allowed = |each: char| each.is_ascii_alphanumeric() || matches!(each, '.' | '_' | '-');
    if (1..=128).contains(&text.len()) && text.chars().all(allowed) && text != "." && text != ".." {
        Ok(())
    } else {
        Err(Refusal::new(format!(
            "run: the {what} `{text}` is not a plain name (1 to 128 of A-Z a-z 0-9 . _ -)"
        )))
    }
}

/// The file name of a run record.
pub fn record_name(root: &str, run_id: &str) -> Result<String, Refusal> {
    plain("root id", root)?;
    plain("run id", run_id)?;
    Ok(format!("run.{root}.{run_id}.json"))
}

/// A run id for a run that was given none: the time in nanoseconds since 1970 and the process id.
fn made_run_id() -> String {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    format!(
        "{}-{}",
        since.map_or(0, |time| time.as_nanos()),
        std::process::id()
    )
}

/// Judges the tests of a run by the claimed ones. The text of an error is the reason the run is invalid.
pub fn judge(
    tests: &[TestOutcome],
    exit_code: i64,
    is_claimed: &dyn Fn(&str) -> bool,
) -> Result<Judgement, String> {
    let claimed = tests.iter().filter(|test| is_claimed(&test.test_id)).count();
    if claimed == 0 {
        return Err("the run holds no claimed test".to_string());
    }
    let failed = |test: &&TestOutcome| test.result == crate::closed::TestResult::Fail;
    if exit_code != 0 && !tests.iter().any(|test| failed(&test)) {
        return Err(format!(
            "the command exited with code {exit_code} while no test failed"
        ));
    }
    let unclaimed_failures = tests
        .iter()
        .filter(|test| failed(test) && !is_claimed(&test.test_id))
        .map(|test| test.test_id.clone())
        .collect();
    Ok(Judgement {
        claimed,
        unclaimed_failures,
    })
}

/// The file system object that a path names, itself and not what a link leads to; `None` where there is none. It tells two
/// spellings of one object apart from two objects, whatever the case of the names.
#[cfg(unix)]
fn object_of(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    std::fs::symlink_metadata(path)
        .ok()
        .map(|meta| (meta.dev(), meta.ino()))
}

#[cfg(not(unix))]
fn object_of(_path: &Path) -> Option<(u64, u64)> {
    None
}

/// Whether deleting `removed` would take `kept` with it: the real place of `kept` lies at or below it, or `removed` is a folder or
/// a link that one of the two spellings of `kept` passes through. `None` where the place of `kept` cannot be told.
fn goes_with(removed: &Path, kept: &Path) -> Option<bool> {
    let spelled = std::path::absolute(kept).ok()?;
    let real = resolve(&spelled)?;
    let object = object_of(removed);
    let passes = object.is_some()
        && spelled
            .ancestors()
            .chain(real.ancestors())
            .any(|step| object_of(step) == object);
    Some(real.starts_with(removed) || passes)
}

/// Whether the path is, or is a folder that holds, a lock file or an event file of an accept. A link is not followed, as the
/// delete does not follow it.
fn holds_bind_files(path: &Path) -> std::io::Result<bool> {
    let meta = match std::fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        found => found?,
    };
    if meta.is_dir() {
        for entry in std::fs::read_dir(path)? {
            if holds_bind_files(&entry?.path())? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    // whatever the letter case: a disk that ignores case opens `Bind.a.LOCK` as the lock file
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let named = name.starts_with("veral.");
    let kind = Path::new(&name)
        .extension()
        .is_some_and(|end| end == "lock" || end == "events");
    Ok(named && kind)
}

/// Refuses a result path whose delete would lose what the binder or git keeps: `.git`, the record folder, the config file, or a
/// lock folder. `run` is not told where the lock folder is, so a lock folder is known by the files in it.
fn check_removable(
    base: &Path,
    path: &Path,
    result: &str,
    record_folder: &Path,
    config: &Path,
) -> Result<(), Refusal> {
    let refused = |why: &str| {
        Refusal::new(format!(
            "run: the result path `{result}` {why}, so it is not deleted"
        ))
    };
    let removed = path
        .parent()
        .and_then(resolve)
        .zip(path.file_name())
        .map(|(parent, name)| parent.join(name))
        .ok_or_else(|| refused("cannot be resolved"))?;
    let below = removed.strip_prefix(base).unwrap_or(&removed);
    if below
        .components()
        .any(|each| each.as_os_str().eq_ignore_ascii_case(".git"))
    {
        return Err(refused("is `.git` or inside it"));
    }
    for (what, kept) in [("record folder", record_folder), ("config file", config)] {
        match goes_with(&removed, kept) {
            Some(false) => {}
            Some(true) => return Err(refused(&format!("is or holds the {what}"))),
            None => return Err(refused(&format!("cannot be told apart from the {what}"))),
        }
    }
    match holds_bind_files(path) {
        Ok(false) => Ok(()),
        Ok(true) => Err(refused(
            "is or holds a lock folder (it holds a lock or event file)",
        )),
        Err(error) => Err(refused(&format!("cannot be searched for lock files ({error})"))),
    }
}

/// Deletes the declared result paths. Every path is checked first and nothing is deleted when one is refused: a path that is the
/// folder itself, or covers (or is) a tree path, or that `check_removable` refuses, is never deleted. A link is removed as a link
/// and never followed.
fn delete_results(base: &Path, root: &RootDecl, record_folder: &Path, config: &Path) -> Result<(), Refusal> {
    let tree = root
        .tree
        .iter()
        .map(|path| parts_of(path, "tree"))
        .collect::<Result<Vec<_>, _>>()?;
    let mut paths = Vec::new();
    for result in &root.results {
        let parts = parts_of(result, "results")?;
        if parts.is_empty() || tree.iter().any(|each| each.starts_with(&parts)) {
            return Err(Refusal::new(format!(
                "run: the result path `{result}` covers a tree path of the Root {}, so it is not deleted",
                root.id
            )));
        }
        let path = place(base, result, "results", false)?;
        check_removable(base, &path, result, record_folder, config)?;
        paths.push(path);
    }
    for path in paths {
        let removed = match std::fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Ok(meta) if meta.is_dir() => std::fs::remove_dir_all(&path),
            Ok(_) => std::fs::remove_file(&path),
            Err(error) => Err(error),
        };
        removed.map_err(|error| Refusal::new(format!("run: cannot delete {}: {error}", path.display())))?;
    }
    Ok(())
}

/// The files of one result path: the file itself, or the `.xml` files of a folder in the byte order of their names.
fn result_files(path: &Path, shown: &str) -> Result<Vec<PathBuf>, Refusal> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|_| invalid_run(format!("the result path `{shown}` is missing after the run")))?;
    if meta.is_file() {
        return Ok(vec![path.to_path_buf()]);
    }
    if !meta.is_dir() {
        return Err(invalid_run(format!(
            "the result path `{shown}` is not a regular file or a folder"
        )));
    }
    let unreadable =
        |error: &std::io::Error| invalid_run(format!("cannot read the result folder `{shown}`: {error}"));
    let mut files = Vec::new();
    for entry in std::fs::read_dir(path).map_err(|error| unreadable(&error))? {
        let file = entry.map_err(|error| unreadable(&error))?.path();
        let is_xml = file.extension().is_some_and(|extension| extension == "xml");
        if is_xml && std::fs::symlink_metadata(&file).is_ok_and(|each| each.is_file()) {
            files.push(file);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(invalid_run(format!(
            "the result folder `{shown}` holds no .xml file after the run"
        )));
    }
    Ok(files)
}

fn read_results(base: &Path, root: &RootDecl, adapter: &dyn Adapter) -> Result<Vec<TestOutcome>, Refusal> {
    let mut tests = Vec::new();
    for result in &root.results {
        let path = place(base, result, "results", false)?;
        for file in result_files(&path, result)? {
            let shown = file.strip_prefix(base).unwrap_or(&file).display().to_string();
            let bytes = std::fs::read(&file)
                .map_err(|error| invalid_run(format!("cannot read the result file `{shown}`: {error}")))?;
            let parsed = adapter
                .parse_results(&bytes, &root.scenarios)
                .map_err(|refusal| {
                    invalid_run(format!("the result file `{shown}` cannot be used: {refusal}"))
                })?;
            tests.extend(parsed);
        }
    }
    // The order of a result file is the order in which the tests finished, which differs from run to run; the record is not.
    tests.sort_by(|a, b| a.test_id.as_bytes().cmp(b.test_id.as_bytes()));
    Ok(tests)
}

/// Runs the command and writes the run record; an invalid run is a refusal that starts with `invalid run:` and writes no record.
pub fn run(request: &RunRequest<'_>) -> Result<RunSummary, Refusal> {
    let run_id = request.run_id.map_or_else(made_run_id, str::to_string);
    let record_file = request.record_folder.join(record_name(request.root, &run_id)?);
    let Some((program, arguments)) = request.command.split_first() else {
        return Err(Refusal::new("run: the test command is empty"));
    };
    let config = Config::read_file(request.config)?;
    let root = config
        .root(request.root)
        .ok_or_else(|| Refusal::new(format!("config: it has no Root `{}`", request.root)))?;
    let adapter = adapter_for(&root.language)?;
    let spec_text = std::fs::read_to_string(request.spec_json).map_err(|error| {
        Refusal::new(format!(
            "spec.json: cannot read {}: {error}",
            request.spec_json.display()
        ))
    })?;
    let compiled = SpecJson::read(&spec_text)?;
    if compiled.spec.as_deref() != Some(root.spec.as_str()) {
        return Err(Refusal::new(format!(
            "spec.json: it is not the compiled form of the spec `{}` of the Root {}",
            root.spec, root.id
        )));
    }
    if std::fs::symlink_metadata(&record_file).is_ok() {
        return Err(Refusal::new(format!(
            "run: the record {} is already there, and a record is never replaced",
            record_file.display()
        )));
    }
    let base = Config::folder_of(request.config)?;
    let claims = claimed_tokens(&base, root, &compiled)?;
    delete_results(&base, root, request.record_folder, request.config)?;
    let outside = Outside {
        record_folder: request.record_folder,
    };
    let before = checked_fingerprint(&base, root, outside)?;
    let status = std::process::Command::new(program)
        .args(arguments)
        .current_dir(&base)
        .status()
        .map_err(|error| Refusal::new(format!("run: cannot start `{program}`: {error}")))?;
    let exit_code = i64::from(status.code().unwrap_or(-1));
    let after = fingerprint(&base, root, outside)?;
    if after.value != before.value {
        return Err(invalid_run("the tree moved while the command ran"));
    }
    let tests = read_results(&base, root, adapter)?;
    let is_claimed = |id: &str| {
        adapter
            .token_of_test(id)
            .is_some_and(|token| claims.contains_key(&token))
    };
    let judgement = judge(&tests, exit_code, &is_claimed).map_err(invalid_run)?;
    let record = RunRecord {
        run_id,
        tree_fingerprint: after.value,
        exit_code,
        tests,
    };
    std::fs::create_dir_all(request.record_folder).map_err(|error| {
        Refusal::new(format!(
            "run: cannot make {}: {error}",
            request.record_folder.display()
        ))
    })?;
    write_new(&record_file, record.to_text().as_bytes())?;
    Ok(RunSummary {
        record_file,
        record,
        claimed: judgement.claimed,
        unclaimed_failures: judgement.unclaimed_failures,
        ignore_line: ignore_line(&root.id, &after.ignore_list),
    })
}
