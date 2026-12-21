//! The write of an acceptance under stress (R-142): one accept at a time on one lock, a temporary file of its
//! own for every write, an event file that a crash left without a final newline, and a lock row whose red kind is unknown.
mod common;

use common::{Scratch, lock_row, sample_event};
use std::sync::Arc;
use veral_verify::closed::RedKind;
use veral_verify::event::{
    Event, process_may_be_there, replace_stale_guard, write_acceptance, write_acceptances,
};
use veral_verify::lock::Lock;
use veral_verify::refusal::Refusal;

#[test]
fn r142_two_accepts_at_once_on_one_lock_lose_no_row_and_no_event() {
    let scratch = Arc::new(Scratch::new());
    let (events, lock) = (
        scratch.path().join("veral.root-a.events"),
        scratch.path().join("veral.root-a.lock"),
    );
    let handles: Vec<_> = (1..=6)
        .map(|number| {
            let (events, lock) = (events.clone(), lock.clone());
            std::thread::spawn(move || {
                let id = format!("S-{number}");
                let mut event = sample_event();
                event.subject.clone_from(&id);
                for _ in 0..4000 {
                    if write_acceptance(&events, &lock, &event, lock_row(&id)).is_ok() {
                        return true;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                false
            })
        })
        .collect();
    for handle in handles {
        assert!(
            handle.join().expect("a thread"),
            "an accept got through in the end"
        );
    }
    let rows = Lock::read_file(&lock).expect("lock").rows().len();
    let lines = Event::read_all(&std::fs::read_to_string(&events).expect("events"))
        .expect("every line reads")
        .len();
    assert_eq!((rows, lines), (6, 6), "six accepts, six rows and six events");
    assert_eq!(
        scratch.files(),
        ["veral.root-a.events", "veral.root-a.lock"],
        "no guard file and no temporary file is left"
    );
}

#[test]
fn r142_an_accept_that_finds_another_one_running_is_refused_and_writes_nothing() {
    let scratch = Scratch::new();
    let (events, lock) = (
        scratch.path().join("veral.root-a.events"),
        scratch.path().join("veral.root-a.lock"),
    );
    scratch.write("veral.root-a.lock.accepting", "");
    let message = write_acceptance(&events, &lock, &sample_event(), lock_row("S-1"))
        .expect_err("refused")
        .message()
        .to_string();
    assert!(message.contains("another accept"), "{message}");
    assert_eq!(
        scratch.files(),
        ["veral.root-a.lock.accepting"],
        "nothing written, and the other accept's guard stays"
    );
}

#[test]
fn r142_the_lock_is_written_by_many_threads_each_with_a_temporary_file_of_its_own() {
    let scratch = Arc::new(Scratch::new());
    let lock_path = scratch.path().join("veral.root-a.lock");
    let lock = Lock::default().with_row(lock_row("S-1"));
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let (lock, path) = (lock.clone(), lock_path.clone());
            std::thread::spawn(move || (0..30).all(|_| lock.write_file(&path).is_ok()))
        })
        .collect();
    for handle in handles {
        assert!(
            handle.join().expect("a thread"),
            "every write of the lock succeeded"
        );
    }
    assert_eq!(Lock::read_file(&lock_path).expect("read"), lock);
    assert_eq!(scratch.files(), ["veral.root-a.lock"]);
}

#[test]
fn r142_an_event_file_that_a_crash_left_without_a_final_newline_still_reads_after_the_next_append() {
    let scratch = Scratch::new();
    let events = scratch.path().join("veral.root-a.events");
    let first = sample_event().to_line().expect("line");
    scratch.write("veral.root-a.events", &first);
    let mut second = sample_event();
    second.subject = "S-2".to_string();
    second.append(&events).expect("appended");
    let text = std::fs::read_to_string(&events).expect("events");
    assert!(text.starts_with(&first), "the earlier bytes are never changed");
    assert!(text.ends_with('\n'));
    let read = Event::read_all(&text).expect("both lines read");
    assert_eq!(read.len(), 2);
    assert_eq!(read[1].subject, "S-2");
}

#[test]
fn r142_a_lock_row_with_a_red_kind_that_is_not_known_is_refused_before_the_first_write() {
    let scratch = Scratch::new();
    let (events, lock) = (
        scratch.path().join("veral.root-a.events"),
        scratch.path().join("veral.root-a.lock"),
    );
    let mut row = lock_row("S-1");
    row.red_kind = RedKind::parse("future");
    let message = write_acceptance(&events, &lock, &sample_event(), row)
        .expect_err("refused")
        .message()
        .to_string();
    assert!(message.contains("red kind"), "{message}");
    assert!(scratch.files().is_empty(), "no file is written");
}

#[test]
fn r142_a_batch_with_one_event_that_cannot_be_written_changes_no_file_and_no_row_of_the_batch() {
    let scratch = Scratch::new();
    let (events, lock) = (
        scratch.path().join("veral.root-a.events"),
        scratch.path().join("veral.root-a.lock"),
    );
    let mut bad = sample_event();
    bad.subject = "S-3".to_string();
    bad.key = String::new();
    let batch = vec![
        (sample_event(), lock_row("S-1")),
        (sample_event(), lock_row("S-2")),
        (bad, lock_row("S-3")),
    ];
    assert!(write_acceptances(&events, &lock, &batch, &|_| Ok(())).is_err());
    assert!(
        scratch.files().is_empty(),
        "the first rows of the batch are not written: {:?}",
        scratch.files()
    );
    let good = vec![
        (sample_event(), lock_row("S-1")),
        (sample_event(), lock_row("S-2")),
    ];
    write_acceptances(&events, &lock, &good, &|_| Ok(())).expect("a good batch is written");
    assert_eq!(Lock::read_file(&lock).expect("lock").rows().len(), 2);
    assert_eq!(
        std::fs::read_to_string(&events).expect("events").lines().count(),
        2
    );
}

#[test]
fn r60_r142_the_check_of_a_batch_reads_the_lock_under_the_guard_and_its_refusal_writes_nothing() {
    let scratch = Scratch::new();
    let (events, lock) = (
        scratch.path().join("veral.root-a.events"),
        scratch.path().join("veral.root-a.lock"),
    );
    let guard = scratch.path().join("veral.root-a.lock.accepting");
    let under_guard = |_: &Lock| {
        if guard.exists() {
            Ok(())
        } else {
            Err(Refusal::new("the check ran with no guard held"))
        }
    };
    write_acceptances(&events, &lock, &[(sample_event(), lock_row("S-1"))], &under_guard)
        .expect("the check ran under the guard");
    let refused = write_acceptances(&events, &lock, &[(sample_event(), lock_row("S-2"))], &|_| {
        Err(Refusal::new("Placeholder refusal"))
    })
    .expect_err("the check refuses");
    assert_eq!(refused.message(), "Placeholder refusal");
    assert_eq!(Lock::read_file(&lock).expect("lock").rows().len(), 1);
    assert_eq!(
        scratch.files(),
        ["veral.root-a.events", "veral.root-a.lock"],
        "the guard is gone"
    );
}

/// A process id that no process holds: the id of a child that has ended.
fn dead_pid() -> u32 {
    let mut child = std::process::Command::new("/usr/bin/true")
        .spawn()
        .expect("a child");
    let pid = child.id();
    child.wait().expect("the child ends");
    pid
}

fn paths(scratch: &Scratch) -> (std::path::PathBuf, std::path::PathBuf) {
    (
        scratch.path().join("veral.root-a.events"),
        scratch.path().join("veral.root-a.lock"),
    )
}

#[test]
fn a_guard_of_a_process_that_is_gone_is_cleared_with_a_note_and_the_accept_goes_on() {
    let scratch = Scratch::new();
    let (events, lock) = paths(&scratch);
    scratch.write(
        "veral.root-a.lock.accepting",
        &format!("pid={} start=1\n", dead_pid()),
    );
    let note =
        write_acceptance(&events, &lock, &sample_event(), lock_row("S-1")).expect("the accept goes on");
    assert!(
        note.expect("a note is printed").contains("stale"),
        "the note names the cleared guard"
    );
    assert_eq!(
        scratch.files(),
        ["veral.root-a.events", "veral.root-a.lock"],
        "the guard is gone, both files are written"
    );
}

#[test]
fn a_guard_of_a_live_process_an_unreadable_guard_and_a_clearing_in_progress_are_all_refused() {
    let live = format!("pid={} start=1\n", std::process::id());
    let cases = [
        ("live", live, false),
        ("unreadable", "not a guard".to_string(), false),
        ("being cleared", format!("pid={} start=1\n", dead_pid()), true),
    ];
    for (what, guard, clearing) in cases {
        let scratch = Scratch::new();
        let (events, lock) = paths(&scratch);
        scratch.write("veral.root-a.lock.accepting", &guard);
        if clearing {
            scratch.write("veral.root-a.lock.clearing", "");
        }
        let message = write_acceptance(&events, &lock, &sample_event(), lock_row("S-1"))
            .expect_err(what)
            .message()
            .to_string();
        assert!(message.contains("another accept holds"), "{what}: {message}");
        assert!(!events.exists() && !lock.exists(), "{what}: nothing written");
        assert!(
            scratch.path().join("veral.root-a.lock.accepting").exists(),
            "{what}: the guard stays"
        );
    }
}

#[test]
fn a_clearing_file_that_a_crash_left_is_named_in_the_refusal() {
    let scratch = Scratch::new();
    let (events, lock) = paths(&scratch);
    scratch.write(
        "veral.root-a.lock.accepting",
        &format!("pid={} start=1\n", dead_pid()),
    );
    scratch.write("veral.root-a.lock.clearing", "");
    let message = write_acceptance(&events, &lock, &sample_event(), lock_row("S-1"))
        .expect_err("refused")
        .message()
        .to_string();
    assert!(
        message.contains("veral.root-a.lock.clearing"),
        "the file to remove by hand is named: {message}"
    );
}

#[test]
fn a_guard_that_a_live_accept_put_in_place_while_it_was_being_cleared_is_left_alone() {
    let scratch = Scratch::new();
    let guard = scratch.write(
        "veral.root-a.lock.accepting",
        &format!("pid={} start=1\n", std::process::id()),
    );
    let replaced = replace_stale_guard(&guard, dead_pid()).expect("no error");
    assert!(
        !replaced,
        "a guard that no longer names the dead process is not replaced"
    );
    assert_eq!(
        std::fs::read_to_string(&guard).expect("the guard is still there"),
        format!("pid={} start=1\n", std::process::id()),
        "the live guard is untouched"
    );
}

#[test]
fn a_guard_that_still_names_the_dead_process_is_replaced_by_one_of_our_own() {
    let scratch = Scratch::new();
    let dead = dead_pid();
    let guard = scratch.write("veral.root-a.lock.accepting", &format!("pid={dead} start=1\n"));
    assert!(replace_stale_guard(&guard, dead).expect("no error"));
    let text = std::fs::read_to_string(&guard).expect("the guard");
    assert!(
        text.starts_with(&format!("pid={} ", std::process::id())),
        "the guard is ours now: {text}"
    );
}

/// A process folder of our own that lists the given process ids, each as a folder like `/proc/<id>`.
fn proc_folder(scratch: &Scratch, ids: &[u32]) -> std::path::PathBuf {
    let folder = scratch.path().join("proc");
    std::fs::create_dir_all(&folder).expect("the folder");
    for id in ids {
        std::fs::create_dir_all(folder.join(id.to_string())).expect("a process folder");
    }
    folder
}

#[test]
fn a_process_that_the_folder_lists_is_there() {
    let scratch = Scratch::new();
    let folder = proc_folder(&scratch, &[std::process::id(), 1, 4242]);
    assert!(process_may_be_there(&folder, 4242));
}

#[test]
fn a_process_that_a_working_folder_does_not_list_is_gone() {
    let scratch = Scratch::new();
    let folder = proc_folder(&scratch, &[std::process::id(), 1]);
    assert!(!process_may_be_there(&folder, 4242));
}

#[test]
fn a_folder_that_is_missing_counts_the_process_as_there() {
    let scratch = Scratch::new();
    let folder = scratch.path().join("no-such-proc");
    assert!(process_may_be_there(&folder, 4242));
}

#[test]
fn an_empty_folder_counts_the_process_as_there() {
    let scratch = Scratch::new();
    let folder = proc_folder(&scratch, &[]);
    assert!(process_may_be_there(&folder, 4242));
}

#[test]
fn a_folder_that_does_not_list_our_own_process_counts_the_process_as_there() {
    let scratch = Scratch::new();
    let folder = proc_folder(&scratch, &[1]);
    assert!(process_may_be_there(&folder, 4242));
}

#[test]
fn a_folder_that_does_not_list_process_1_counts_the_process_as_there() {
    let scratch = Scratch::new();
    let folder = proc_folder(&scratch, &[std::process::id()]);
    assert!(process_may_be_there(&folder, 4242));
}

/// The error chosen for "any other error": a symbolic link that points at itself, so that the lookup fails with a loop error
/// (not "not found") whoever runs the test, root included.
#[test]
fn a_lookup_that_fails_with_an_error_other_than_not_found_counts_the_process_as_there() {
    let scratch = Scratch::new();
    let folder = proc_folder(&scratch, &[std::process::id(), 1]);
    std::os::unix::fs::symlink("4242", folder.join("4242")).expect("a link to itself");
    assert!(process_may_be_there(&folder, 4242));
}

#[test]
fn an_event_line_cut_in_the_middle_is_refused_with_the_fix_and_the_file_is_not_changed() {
    let scratch = Scratch::new();
    let (events, lock) = paths(&scratch);
    let first = sample_event().to_line().expect("line");
    let cut = format!("{first}\n{{\"claim\":{{\"error_si");
    scratch.write("veral.root-a.events", &cut);
    let message = sample_event()
        .append(&events)
        .expect_err("refused")
        .message()
        .to_string();
    assert!(
        message.contains("cut") && message.contains("remove that line"),
        "{message}"
    );
    assert_eq!(
        std::fs::read_to_string(&events).expect("events"),
        cut,
        "nothing was written"
    );
    let read = Event::read_all(&cut)
        .expect_err("read_all names it too")
        .message()
        .to_string();
    assert!(
        read.contains("cut") && read.contains("remove that line"),
        "{read}"
    );
    let refused = write_acceptance(&events, &lock, &sample_event(), lock_row("S-1")).expect_err("refused");
    assert!(refused.message().contains("cut"), "{refused}");
    assert!(!lock.exists(), "no lock row is written");
}
