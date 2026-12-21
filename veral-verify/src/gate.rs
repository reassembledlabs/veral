//! The red run of an accept (R-63, R-64, R-75, R-124, R-125, R-152, R-153).
//!
//! An accept with the red kind tdd makes a worktree of the red commit in a new folder of its own, in the system temporary folder,
//! takes the tree fingerprint of the root there and removes that folder, and nothing else, whatever the result was. A folder that
//! is already there is never used and never removed. The commit id is only ever given to git here and written to the acceptance
//! event.

use crate::adapter::Adapter;
use crate::closed::{FailureKind, TestResult};
use crate::config::RootDecl;
use crate::fingerprint::{Outside, checked_fingerprint, resolve};
use crate::hash::h2;
use crate::record::{RunRecord, TestOutcome};
use crate::refusal::Refusal;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};

/// What the refusal of a failure of kind `other` says to do (R-64).
const FIX: &str = "assert without a message, or with assert_eq!/assert_ne!";

/// The variables that change where git looks or what it reads; none of them reaches the git that the gate runs.
const GIT_VARIABLES: [&str; 12] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_EXEC_PATH",
    "GIT_CONFIG",
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_GLOBAL",
];

/// Whether the file is a program that can be started.
fn is_program(file: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(file) else {
        return false;
    };
    #[cfg(unix)]
    let may_run = std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o111 != 0;
    #[cfg(not(unix))]
    let may_run = true;
    meta.is_file() && may_run
}

/// The git of the machine: the first one on the `PATH`, looked for once. A relative entry of the `PATH` (and an empty one, which
/// means the working folder) is skipped, so that a `git` in the tree that is being judged is never run (ENGINEERING 8).
fn git_program() -> Result<&'static Path, Refusal> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let path = std::env::var_os("PATH")?;
            std::env::split_paths(&path)
                .filter(|folder| folder.is_absolute())
                .map(|folder| folder.join(format!("git{}", std::env::consts::EXE_SUFFIX)))
                .find(|file| is_program(file))
        })
        .as_deref()
        .ok_or_else(|| {
            Refusal::new("gate: no git was found on the PATH (relative entries of the PATH are skipped)")
        })
}

/// Runs git in a repository. The hooks of the repository do not run: a red commit is not trusted code.
fn git(repo: &Path, arguments: &[&str]) -> Result<std::process::Output, Refusal> {
    let mut command = Command::new(git_program()?);
    command
        .arg("-C")
        .arg(repo)
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(arguments)
        .env("GIT_CONFIG_NOSYSTEM", "1");
    for name in GIT_VARIABLES {
        command.env_remove(name);
    }
    command
        .output()
        .map_err(|error| Refusal::new(format!("gate: cannot run git: {error}")))
}

/// A commit name is given to git only when it is plain: it is not empty, does not start with `-` and holds no character that git
/// reads as more than a name (R-152).
fn check_commit_name(commit: &str) -> Result<(), Refusal> {
    let plain = commit
        .chars()
        .all(|each| each.is_ascii_alphanumeric() || matches!(each, '.' | '_' | '-' | '/' | '~' | '^' | '@'));
    if commit.is_empty() || commit.starts_with('-') || !plain {
        return Err(Refusal::new(format!(
            "gate: the commit `{commit}` is not a commit name"
        )));
    }
    Ok(())
}

/// The id of the commit that a plain commit name means in a repository.
fn commit_id(repo: &Path, commit: &str) -> Result<String, Refusal> {
    check_commit_name(commit)?;
    let spec = format!("{commit}^{{commit}}");
    let found = git(repo, &["rev-parse", "--verify", "--quiet", &spec])?;
    if !found.status.success() {
        return Err(Refusal::new(format!(
            "gate: the commit `{commit}` is not in {}",
            repo.display()
        )));
    }
    Ok(String::from_utf8_lossy(&found.stdout).trim().to_string())
}

/// The real path of the repository.
fn real_repository(repo: &Path) -> Result<PathBuf, Refusal> {
    repo.canonicalize().map_err(|error| {
        Refusal::new(format!(
            "gate: cannot read the repository {}: {error}",
            repo.display()
        ))
    })
}

/// A red run is of the current file (R-63, R-67): the scenario file at the red commit has the hash that the file has now. A
/// scenario file that changed after its red run, or that is not in the red commit, does not get the red kind tdd. `file` is the
/// real path of the scenario file inside the repository.
pub(crate) fn check_red_file(
    repo: &Path,
    commit: &str,
    file: &Path,
    claimed_hash: &str,
) -> Result<(), Refusal> {
    let real = real_repository(repo)?;
    let relative = file.strip_prefix(&real).map_err(|_| {
        Refusal::new(format!(
            "gate: the scenario file {} is not inside the repository {}",
            file.display(),
            real.display()
        ))
    })?;
    let shown = relative.display();
    let id = commit_id(&real, commit)?;
    let blob = git(&real, &["cat-file", "blob", &format!("{id}:./{shown}")])?;
    if !blob.status.success() {
        return Err(Refusal::new(format!(
            "accept: the scenario file {shown} is not in the red commit {commit}; a red run is of the current file"
        )));
    }
    let at_red = h2(&blob.stdout);
    if at_red != claimed_hash {
        return Err(Refusal::new(format!(
            "accept: the scenario file {shown} at the red commit {commit} has the hash {at_red}, and the file now has the hash {claimed_hash}; a red run is of the current file, so a scenario file that changed after its red run does not get the red kind tdd"
        )));
    }
    Ok(())
}

/// What the tree of a red commit is taken from (R-124): the root whose fingerprint is taken, the same way as for the run.
pub(crate) struct RedTree<'a> {
    /// The repository that holds the red commit.
    pub repo: &'a Path,
    /// The red commit.
    pub commit: &'a str,
    /// The real path of the folder of the config, inside the repository.
    pub base: &'a Path,
    /// The root declaration, with its tree, ignore and result paths.
    pub root: &'a RootDecl,
    /// The folders of the run that the fingerprint leaves out.
    pub outside: Outside<'a>,
}

/// A folder that this process made in the system temporary folder. It is the only thing that is ever removed: it holds one
/// worktree, and it is removed when it goes out of scope, so that no path (an error, a panic) leaves it behind (R-153).
struct OwnFolder<'a> {
    repo: &'a Path,
    folder: PathBuf,
    removed: bool,
}

impl<'a> OwnFolder<'a> {
    /// Makes a new folder. One that is already there is refused, so that nothing that someone else made is used or removed.
    fn make(repo: &'a Path) -> Result<Self, Refusal> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let wanted = std::env::temp_dir().join(format!(
            "veral-red-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let fail = |error: std::io::Error| {
            Refusal::new(format!(
                "gate: cannot make the temporary folder {}: {error}",
                wanted.display()
            ))
        };
        std::fs::create_dir(&wanted).map_err(fail)?;
        let mut own = Self {
            repo,
            folder: wanted.clone(),
            removed: false,
        };
        own.folder = wanted.canonicalize().map_err(fail)?;
        Ok(own)
    }

    fn worktree(&self) -> PathBuf {
        self.folder.join("worktree")
    }

    /// Makes the worktree of a commit inside the folder.
    fn check_out(&self, id: &str) -> Result<(), Refusal> {
        let target = self.worktree().to_string_lossy().to_string();
        let added = git(self.repo, &["worktree", "add", "--detach", &target, id])?;
        if added.status.success() {
            Ok(())
        } else {
            Err(Refusal::new(format!(
                "gate: git could not make the worktree {target}: {}",
                String::from_utf8_lossy(&added.stderr).trim()
            )))
        }
    }

    /// Removes the worktree and the folder, and says so when it could not. Git is told of this worktree only: `git worktree
    /// prune` is never run, because it would also drop what git knows of worktrees that someone else made.
    fn remove(&mut self) -> Result<(), Refusal> {
        self.removed = true;
        let target = self.worktree().to_string_lossy().to_string();
        let forget = || git(self.repo, &["worktree", "remove", "--force", &target]);
        let _ = forget();
        std::fs::remove_dir_all(&self.folder).map_err(|error| {
            Refusal::new(format!("gate: cannot remove {}: {error}", self.folder.display()))
        })?;
        // had git not removed the worktree, it takes the record now that the folder is gone
        let _ = forget();
        Ok(())
    }
}

impl Drop for OwnFolder<'_> {
    fn drop(&mut self) {
        if !self.removed {
            let _ = self.remove();
        }
    }
}

/// A red record is of the red commit (R-124): its tree fingerprint is that of a worktree of the red commit, taken with the root
/// declaration, the ignore rules and the folders of the run. The worktree is removed on every path.
pub(crate) fn check_red_tree(red: &RedTree<'_>, red_fingerprint: &str) -> Result<(), Refusal> {
    let id = commit_id(red.repo, red.commit)?;
    let mut own = OwnFolder::make(red.repo)?;
    let taken = own
        .check_out(&id)
        .and_then(|()| fingerprint_at(red, &own.worktree()));
    own.remove()?;
    let at_commit = taken?;
    if at_commit != red_fingerprint {
        return Err(Refusal::new(format!(
            "accept: the red record's tree fingerprint {red_fingerprint} is not the tree fingerprint {at_commit} of the red commit {}; a red run is of the tree at the red commit",
            red.commit
        )));
    }
    Ok(())
}

/// The tree fingerprint of the root in a worktree of the repository: the folder of the config is the same path below it, and a
/// record folder inside that folder is the same path below it.
fn fingerprint_at(red: &RedTree<'_>, worktree: &Path) -> Result<String, Refusal> {
    let real = real_repository(red.repo)?;
    let relative = red.base.strip_prefix(&real).map_err(|_| {
        Refusal::new(format!(
            "gate: the folder of the config {} is not inside the repository {}",
            red.base.display(),
            real.display()
        ))
    })?;
    let base = worktree.join(relative);
    let folder = red.outside.record_folder;
    let real_folder = resolve(folder).unwrap_or_else(|| folder.to_path_buf());
    let record_folder = real_folder
        .strip_prefix(red.base)
        .map_or(real_folder.clone(), |inside| base.join(inside));
    Ok(checked_fingerprint(
        &base,
        red.root,
        Outside {
            record_folder: &record_folder,
        },
    )?
    .value)
}

/// The tests of a record that belong to a scenario token, by id.
fn tests_of<'a>(
    record: &'a RunRecord,
    token: &str,
    adapter: &dyn Adapter,
) -> BTreeMap<&'a str, &'a TestOutcome> {
    record
        .tests
        .iter()
        .filter(|test| adapter.token_of_test(&test.test_id).as_deref() == Some(token))
        .map(|test| (test.test_id.as_str(), test))
        .collect()
}

/// The red run holds the same claimed ids as the green run, each failed with kind `assert` (R-122 to R-125, R-64).
pub fn check_red(
    red: &RunRecord,
    green: &RunRecord,
    token: &str,
    adapter: &dyn Adapter,
) -> Result<(), Refusal> {
    let wanted = tests_of(green, token, adapter);
    let found = tests_of(red, token, adapter);
    if wanted.is_empty() {
        return Err(Refusal::new(format!(
            "red run: the green run holds no test of the scenario `{token}`"
        )));
    }
    for id in wanted.keys() {
        let Some(test) = found.get(id) else {
            return Err(Refusal::new(format!(
                "red run: the test {id} is not in the red run"
            )));
        };
        if test.result != TestResult::Fail {
            return Err(Refusal::new(format!(
                "red run: the test {id} did not fail ({}); a red run fails every claimed test",
                test.result.as_str()
            )));
        }
        if test.failure_kind != Some(FailureKind::Assert) {
            let kind = test.failure_kind.as_ref().map_or("none", FailureKind::as_str);
            return Err(Refusal::new(format!(
                "red run: the test {id} failed with kind {kind}, not assert; write the scenario test to {FIX}"
            )));
        }
    }
    if let Some(extra) = found.keys().find(|id| !wanted.contains_key(*id)) {
        return Err(Refusal::new(format!(
            "red run: the test {extra} is in the red run and not in the green run"
        )));
    }
    Ok(())
}
