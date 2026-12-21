//! The acceptance event and the event file (R-142, R-143, R-156).
//!
//! One JSON object per line, in canonical form, with the names of an evidence log's entry:
//! `kind`, `key`, `subject` and `inputs` at the top
//! and a `claim` of `property`, `evidence_kind`, `verdict` and `error_side`. The line also carries the root, the red kind,
//! `accepted_by`, the approval reference where R-60 applies, the red commit id, the record digests and the run id of each record,
//! and `format_minor`. It leaves out the chain fields of
//! the evidence log (`v`, `run`, `seq`, `prev`, `id`, `signer`, `sig`, `links`, `mode`, `ts`): the log adds them when it ingests the
//! line. The file is append-only: the code opens it for appending and never truncates, rewrites or removes a line. The bytes of
//! the line are written down in `FORMATS.md`.

use crate::closed::{EventKind, EvidenceKind, RedKind};
use crate::json;
use crate::lock::{Lock, LockRow};
use crate::refusal::Refusal;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

// OPEN CHOICES (the field names are fixed, these values are not): the kind of an
// acceptance event is `test_result` and its evidence kind is `executed_examples`, as the two constants below say. What
// `property`, `verdict` and `error_side` hold for an acceptance is fixed by stage D1 (`FORMATS.md`, section 5): the three
// constants below.
/// The entry kind of an acceptance event (open choice, see above).
pub const ACCEPTANCE_KIND: EventKind = EventKind::TestResult;
/// The evidence kind of an acceptance event (open choice, see above).
pub const ACCEPTANCE_EVIDENCE_KIND: EvidenceKind = EvidenceKind::ExecutedExamples;
/// The property of the claim of an acceptance event.
pub const ACCEPTANCE_PROPERTY: &str = "tests-bound-to-scenario";
/// The verdict of the claim of an acceptance event.
pub const ACCEPTANCE_VERDICT: &str = "pass";
/// The error side of the claim of an acceptance event: a green that is false.
pub const ACCEPTANCE_ERROR_SIDE: &str = "false-green";
/// The tool name that the action key of an acceptance names.
pub const ACTION_TOOL: &str = "veral/1";
/// The minor version of the event format: 1 is the first with an added field, `run_ids`.
pub const FORMAT_MINOR: u64 = 1;

/// An event names the run id of each record it used, next to the digests (R-209).
fn check_run_ids(digests: &[String], run_ids: &[String], what: &str) -> Result<(), Refusal> {
    if run_ids.is_empty() || run_ids.len() != digests.len() || run_ids.iter().any(String::is_empty) {
        return Err(Refusal::new(format!(
            "{what}: it needs in `run_ids` one run id for each record digest (R-209)"
        )));
    }
    Ok(())
}

/// One acceptance event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// The entry kind.
    pub kind: EventKind,
    /// The action key: a hash of the input hashes.
    pub key: String,
    /// The id the claim is about, such as `S-1`.
    pub subject: String,
    /// Role to hash, for example the scenario, the requirement and the test file.
    pub inputs: BTreeMap<String, String>,
    /// What the claim says holds (the `property` of the claim).
    pub property: String,
    /// One of the five evidence kinds.
    pub evidence_kind: EvidenceKind,
    /// The verdict of the claim.
    pub verdict: String,
    /// The side of the error the claim guards against (the `error_side` of the claim).
    pub error_side: String,
    /// The id of the root.
    pub root: Option<String>,
    /// The red kind.
    pub red_kind: Option<RedKind>,
    /// Who accepted.
    pub accepted_by: Option<String>,
    /// The approval reference where R-60 applies.
    pub approval: Option<String>,
    /// The red commit id: an opaque locator, here and in no other file.
    pub red_commit: Option<String>,
    /// The digests of the red and green run records.
    pub record_digests: Vec<String>,
    /// The run id of each of those records, in the same order.
    pub run_ids: Vec<String>,
}

impl Event {
    /// The canonical line (no newline) of an event that may be written: its kinds are known, and `key`, `subject`, the claim's
    /// `property`, `verdict` and `error_side`, `root`, `red_kind` and `accepted_by` are there (R-156: the evidence kind is one
    /// of the five).
    pub fn to_line(&self) -> Result<String, Refusal> {
        let what = "acceptance event";
        if !self.kind.is_known() {
            return Err(Refusal::new(format!(
                "{what}: the kind `{}` is not an entry kind",
                self.kind.as_str()
            )));
        }
        if !self.evidence_kind.is_known() {
            return Err(Refusal::new(format!(
                "{what}: the evidence_kind `{}` is not one of the five evidence kinds",
                self.evidence_kind.as_str()
            )));
        }
        if self.key.is_empty() || self.subject.is_empty() {
            return Err(Refusal::new(format!(
                "{what}: the key and the subject must not be empty"
            )));
        }
        if self.property.is_empty() || self.verdict.is_empty() || self.error_side.is_empty() {
            return Err(Refusal::new(format!(
                "{what}: the claim's property, verdict and error_side must not be empty"
            )));
        }
        let (Some(root), Some(red_kind), Some(accepted_by)) = (&self.root, &self.red_kind, &self.accepted_by)
        else {
            return Err(Refusal::new(format!(
                "{what}: it needs a root, a red kind and accepted_by"
            )));
        };
        if !red_kind.is_known() {
            return Err(Refusal::new(format!(
                "{what}: the red kind `{}` is not known",
                red_kind.as_str()
            )));
        }
        if accepted_by.is_empty() {
            return Err(Refusal::new(format!("{what}: accepted_by must not be empty")));
        }
        if self.record_digests.is_empty() {
            return Err(Refusal::new(format!(
                "{what}: it needs the record digests, at least the one of its green record (R-8, R-99)"
            )));
        }
        check_run_ids(&self.record_digests, &self.run_ids, what)?;
        let mut object = Map::new();
        object.insert("format_minor".into(), json!(FORMAT_MINOR));
        object.insert("kind".into(), json!(self.kind.as_str()));
        object.insert("key".into(), json!(self.key));
        object.insert("subject".into(), json!(self.subject));
        object.insert("inputs".into(), json::object_of(&self.inputs));
        object.insert(
            "claim".into(),
            json!({
                "property": self.property,
                "evidence_kind": self.evidence_kind.as_str(),
                "verdict": self.verdict,
                "error_side": self.error_side,
            }),
        );
        object.insert("root".into(), json!(root));
        object.insert("red_kind".into(), json!(red_kind.as_str()));
        object.insert("accepted_by".into(), json!(accepted_by));
        object.insert("record_digests".into(), json!(self.record_digests));
        object.insert("run_ids".into(), json!(self.run_ids));
        if let Some(approval) = &self.approval {
            object.insert("approval".into(), json!(approval));
        }
        if let Some(commit) = &self.red_commit {
            object.insert("red_commit".into(), json!(commit));
        }
        Ok(json::canonical(&Value::Object(object)))
    }

    /// Reads one line: `kind`, `key`, `subject`, `inputs` and a `claim` with `property`, `evidence_kind`, `verdict` and
    /// `error_side` must be there (R-143). An unknown kind or evidence kind is kept, not refused (R-120).
    pub fn read_line(text: &str) -> Result<Self, Refusal> {
        let what = "event line";
        let object = json::parse_object(text, what)?;
        let claim = json::required_object(&object, "claim", what)?;
        let list_of = |field: &str| match object.get(field) {
            None => Ok(Vec::new()),
            Some(Value::Array(list)) => json::strings(list, field, what),
            Some(_) => Err(Refusal::new(format!("{what}: the field `{field}` is not a list"))),
        };
        let record_digests = list_of("record_digests")?;
        let run_ids = list_of("run_ids")?;
        check_run_ids(&record_digests, &run_ids, what)?;
        Ok(Self {
            kind: EventKind::parse(&json::required_string(&object, "kind", what)?),
            key: json::required_string(&object, "key", what)?,
            subject: json::required_string(&object, "subject", what)?,
            inputs: json::string_map(json::required_object(&object, "inputs", what)?, "inputs", what)?,
            property: json::required_string(claim, "property", what)?,
            evidence_kind: EvidenceKind::parse(&json::required_string(claim, "evidence_kind", what)?),
            verdict: json::required_string(claim, "verdict", what)?,
            error_side: json::required_string(claim, "error_side", what)?,
            root: json::optional_string(&object, "root", what)?,
            red_kind: json::optional_string(&object, "red_kind", what)?.map(|text| RedKind::parse(&text)),
            accepted_by: json::optional_string(&object, "accepted_by", what)?,
            approval: json::optional_string(&object, "approval", what)?,
            red_commit: json::optional_string(&object, "red_commit", what)?,
            record_digests,
            run_ids,
        })
    }

    /// Reads the text of an event file: every line is checked.
    pub fn read_all(text: &str) -> Result<Vec<Self>, Refusal> {
        let cut_last = !text.is_empty() && !text.ends_with('\n');
        let lines: Vec<&str> = text.lines().collect();
        let mut events = Vec::new();
        for (number, line) in lines.iter().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            match Self::read_line(line) {
                Ok(event) => events.push(event),
                Err(refusal) if cut_last && number + 1 == lines.len() => return Err(cut_line(&refusal)),
                Err(refusal) => return Err(refusal),
            }
        }
        Ok(events)
    }

    /// Appends the event to the file as one line, creating the file when it is not there. Nothing already in it changes. A file
    /// that does not end in a newline (a crash cut the last append short) gets one first, so that two lines never share a row.
    pub fn append(&self, path: &Path) -> Result<(), Refusal> {
        let mut line = format!("{}\n", self.to_line()?);
        let fail = |what: &str, error: &std::io::Error| {
            Refusal::new(format!("event file: cannot {what} {}: {error}", path.display()))
        };
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .append(true)
            .open(path)
            .map_err(|error| fail("open", &error))?;
        let length = file.metadata().map_err(|error| fail("read", &error))?.len();
        if length > 0 {
            let mut last = [0_u8; 1];
            file.seek(SeekFrom::End(-1))
                .and_then(|_| file.read_exact(&mut last))
                .map_err(|error| fail("read", &error))?;
            if last[0] != b'\n' {
                let mut text = String::new();
                file.seek(SeekFrom::Start(0))
                    .and_then(|_| file.read_to_string(&mut text))
                    .map_err(|error| fail("read", &error))?;
                let tail = text.rsplit('\n').next().unwrap_or("");
                if let Err(refusal) = Self::read_line(tail) {
                    return Err(cut_line(&refusal));
                }
                line.insert(0, '\n');
            }
        }
        file.write_all(line.as_bytes())
            .and_then(|()| file.sync_all())
            .map_err(|error| fail("append to", &error))
    }
}

/// The refusal for an event line that a crash cut short: the fix is by hand, because the binder never rewrites an event file.
fn cut_line(reason: &Refusal) -> Refusal {
    Refusal::new(format!(
        "event file: the last line is cut short ({reason}); remove that line by hand (no lock row was written for it), then run the accept again"
    ))
}

/// The right to write one lock: a file made beside it for the length of an accept and removed at its end, so that two accepts
/// of one lock never read the same old rows. It holds the process id of its owner, so that the guard of a process that is gone
/// can be cleared.
struct AcceptGuard {
    path: PathBuf,
}

/// The file beside the lock with the given ending.
fn beside(lock_file: &Path, ending: &str) -> PathBuf {
    let mut name = lock_file.as_os_str().to_owned();
    name.push(ending);
    PathBuf::from(name)
}

/// Whether a process of that id is there. On Linux the answer comes from `/proc`, because a slim image has no `ps`; elsewhere
/// from `ps`.
fn process_is_there(pid: u32) -> bool {
    if cfg!(target_os = "linux") {
        process_may_be_there(Path::new("/proc"), pid)
    } else {
        ps_finds(pid)
    }
}

/// Whether `ps -p` finds the process (any owner). When `ps` cannot be run the process counts as there.
fn ps_finds(pid: u32) -> bool {
    std::process::Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "pid="])
        .output()
        .ok()
        .is_none_or(|output| output.status.success())
}

/// Whether the process may be there, by the process folder (`/proc` on Linux). It is public so that a test can give it a folder of
/// its own. It fails closed: the process counts as gone only when the folder lists this very process (so it is a working `/proc`
/// of our own process space), lists process 1 (a sign that it does not hide other users' processes, as the mount option `hidepid`
/// does), and the lookup of `<folder>/<pid>` says plainly "not found". Any other answer or error counts as there.
///
/// Two limits, which `ps` has too, because it reads the same folder. With `hidepid` and a process 1 of our own user, another
/// user's live process counts as gone. And so does a live process of another machine or container that shares the lock's folder:
/// the accepts of one lock must run in one process space, as one user.
#[must_use]
pub fn process_may_be_there(proc_folder: &Path, pid: u32) -> bool {
    let lookup = |id: u32| std::fs::metadata(proc_folder.join(id.to_string()));
    let sees_everyone = lookup(std::process::id()).is_ok() && lookup(1).is_ok();
    let is_gone = matches!(lookup(pid), Err(error) if error.kind() == std::io::ErrorKind::NotFound);
    !(sees_everyone && is_gone)
}

/// The process id that a guard names: `pid=<id> start=<secs>`.
fn guard_pid(text: &str) -> Option<u32> {
    let pid: u32 = text
        .split_whitespace()
        .next()?
        .strip_prefix("pid=")?
        .parse()
        .ok()?;
    (pid > 0).then_some(pid)
}

/// The step of clearing a stale guard that is done under the `.clearing` file: replaces the guard of the dead process `dead_pid`
/// with one of our own. It is public so that a test can call it, because the race it guards against cannot be made on purpose from
/// outside. The guard is read again under the `.clearing` file: another accept may have cleared it and put a live guard of its own in
/// its place since the caller read it, and that guard must stay. Returns whether it was replaced.
pub fn replace_stale_guard(guard: &Path, dead_pid: u32) -> std::io::Result<bool> {
    let now = std::fs::read_to_string(guard).unwrap_or_default();
    if guard_pid(&now) != Some(dead_pid) {
        return Ok(false);
    }
    std::fs::remove_file(guard).and_then(|()| AcceptGuard::make(guard))?;
    Ok(true)
}

impl AcceptGuard {
    fn make(path: &Path) -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        let start = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        writeln!(file, "pid={} start={start}", std::process::id())
    }

    /// Takes the guard of a lock; the second item is the note of a stale guard that was cleared.
    fn take(lock_file: &Path) -> Result<(Self, Option<String>), Refusal> {
        let path = beside(lock_file, ".accepting");
        let busy = |why: &str| {
            Refusal::new(format!(
                "accept: another accept holds {}{why}; wait for it, or remove that file if no accept is running",
                path.display()
            ))
        };
        match Self::make(&path) {
            Ok(()) => return Ok((Self { path }, None)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(Refusal::new(format!(
                    "accept: cannot make {}: {error}",
                    path.display()
                )));
            }
        }
        let held = std::fs::read_to_string(&path).unwrap_or_default();
        let Some(pid) = guard_pid(&held) else {
            return Err(busy(" (it names no process)"));
        };
        if process_is_there(pid) {
            return Err(busy(""));
        }
        // The owner is gone. Clearing is one step at a time under a guard of its own, so two accepts never both clear.
        let clearing = beside(lock_file, ".clearing");
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&clearing)
            .map_err(|_| {
                busy(&format!(
                    " (another accept is clearing it; if none is, remove {})",
                    clearing.display()
                ))
            })?;
        let cleared = replace_stale_guard(&path, pid);
        let _ = std::fs::remove_file(&clearing);
        let replaced = cleared.map_err(|error| {
            Refusal::new(format!(
                "accept: cannot clear the stale guard {}: {error}",
                path.display()
            ))
        })?;
        if !replaced {
            return Err(busy(" (it changed while it was being cleared)"));
        }
        let note = format!(
            "accept: cleared the stale guard {}: the process {pid} that held it is not running",
            path.display()
        );
        Ok((Self { path }, Some(note)))
    }
}

impl Drop for AcceptGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// The write of an acceptance in the order of R-142: the event is appended first, then the lock row is rewritten. Everything
/// that can be checked is checked before the first write, so that a bad event, a red kind that is not known or a lock that
/// cannot be read changes no file. One accept at a time holds a lock (`<lock>.accepting`); another one is refused.
pub fn write_acceptance(
    event_file: &Path,
    lock_file: &Path,
    event: &Event,
    row: LockRow,
) -> Result<Option<String>, Refusal> {
    write_acceptances(event_file, lock_file, &[(event.clone(), row)], &|_| Ok(()))
}

/// What a batch of acceptances is checked against once the lock is read under the guard.
pub type Precheck<'a> = &'a dyn Fn(&Lock) -> Result<(), Refusal>;

/// The write of several acceptances under one guard and in one write of the lock (R-142): every event and every
/// row is checked first, then the guard is taken, the lock is read under it and `precheck` judges that lock, then every event is
/// appended and the lock is rewritten once. A batch that cannot be written whole changes no file.
pub fn write_acceptances(
    event_file: &Path,
    lock_file: &Path,
    batch: &[(Event, LockRow)],
    precheck: Precheck<'_>,
) -> Result<Option<String>, Refusal> {
    for (event, row) in batch {
        event.to_line()?;
        if !row.red_kind.is_known() {
            return Err(Refusal::new(format!(
                "lock row of {}: the red kind `{}` is not known",
                row.scenario,
                row.red_kind.as_str()
            )));
        }
    }
    let (_guard, note) = AcceptGuard::take(lock_file)?;
    let earlier = Lock::read_file(lock_file)?;
    precheck(&earlier)?;
    let mut lock = earlier;
    for (_, row) in batch {
        lock = lock.with_row(row.clone());
    }
    for (event, _) in batch {
        event.append(event_file)?;
    }
    lock.write_file(lock_file).map(|()| note)
}
