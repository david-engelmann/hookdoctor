//! The pins of slice 71, the stream answer
//! standings, over invocations of the shipped
//! binary the pins build in their own scratch
//! directories. HT states the text of the help
//! answer and AR and PP state the exit discipline
//! of the door and DW states the write seat where
//! a failed file write refuses the call, and no
//! sentence states what stands where a stream
//! refuses the bytes of an answer and no pin
//! before this slice handed an answer a refusing
//! stream, and the pins below state that standing
//! at its seats, the help answer standing at exit
//! code 0 and the usage and refusal answers
//! standing at exit code 2 where their streams
//! refuse whole, the parting from the file writes
//! of the same door standing fenced beside them
//! at the fourth pin. The refusing stream of the
//! cells stands at the device that refuses every
//! write, handed to the child process through its
//! stream redirection, and the cells that drive
//! it stand gated to the systems carrying that
//! device. Every pin stands as a fence on the
//! landed code, this slice moving no production
//! code.

use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(unix)]
use std::process::Stdio;

const USAGE_LINE: &str = "usage: hookdoctor --config PATH --session PATH [--session PATH ...] --output PATH --report PATH [--config-label TEXT] [--session-label TEXT ...] [--window-start TIMESTAMP] [--window-end TIMESTAMP] [--evidence PATH] [--check-evidence PATH] [--check-report PATH] [--check-markdown PATH]";

const SENTENCE: &str = "examine configured hooks against session execution traces";

const SETTINGS: &str =
    "{\"hooks\":{\"Stop\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"alpha\"}]}]}}";

const SESSION: &str = "{\"type\":\"system\",\"subtype\":\"stop_hook_summary\",\"timestamp\":\"2026-01-01T00:00:05Z\",\"sessionId\":\"s1\",\"hookInfos\":[{\"command\":\"alpha\"}],\"preventedContinuation\":true,\"hasOutput\":false,\"hookErrors\":[],\"hookCount\":1}\n";

/// The device that refuses every write handed to
/// it, standing on the unix systems as the stream
/// that takes no byte of any answer.
#[cfg(unix)]
const REFUSING_DEVICE: &str = "/dev/full";

fn help_bytes() -> Vec<u8> {
    format!("{USAGE_LINE}\n\n{SENTENCE}\n").into_bytes()
}

fn usage_refusal_bytes() -> Vec<u8> {
    format!("{USAGE_LINE}\n").into_bytes()
}

/// A scratch directory that removes itself when it
/// leaves scope, so a panicking assertion leaves no
/// state behind and concurrent test processes never
/// share a path.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn hold(path: &Path) -> ScratchDir {
        ScratchDir(path.to_path_buf())
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A fresh empty cell directory standing under the
/// scratch root of this process, cleared of any
/// stale standing a panicked run left behind.
fn fresh_cell(name: &str) -> (ScratchDir, PathBuf) {
    let dir = std::env::temp_dir()
        .join(format!("hookdoctor-st-standings-{}", std::process::id()))
        .join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("a stale cell directory clears");
    }
    std::fs::create_dir_all(&dir).expect("a cell directory stands");
    let guard = ScratchDir::hold(&dir);
    (guard, dir)
}

/// The standing of one invocation of the shipped
/// binary over the arguments given, taken in the
/// directory given.
struct Answer {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn run_at(dir: &Path, args: &[&str]) -> Answer {
    let run = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the shipped binary runs");
    Answer {
        code: run.status.code(),
        stdout: run.stdout,
        stderr: run.stderr,
    }
}

/// The standing of one invocation whose named
/// stream stands redirected at the device that
/// refuses every write, the other stream standing
/// captured through a pipe the pin reads back.
#[cfg(unix)]
fn run_at_refusing(dir: &Path, args: &[&str], refuse_stdout: bool) -> Answer {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hookdoctor"));
    command.args(args).current_dir(dir);
    if refuse_stdout {
        let refusing = std::fs::OpenOptions::new()
            .write(true)
            .open(REFUSING_DEVICE)
            .expect("the refusing device stands");
        command.stdout(Stdio::from(refusing));
        command.stderr(Stdio::piped());
    } else {
        let refusing = std::fs::OpenOptions::new()
            .write(true)
            .open(REFUSING_DEVICE)
            .expect("the refusing device stands");
        command.stdout(Stdio::piped());
        command.stderr(Stdio::from(refusing));
    }
    let run = command.output().expect("the shipped binary runs");
    Answer {
        code: run.status.code(),
        stdout: run.stdout,
        stderr: run.stderr,
    }
}

#[cfg(unix)]
#[test]
fn test_a_help_answer_whose_stream_refuses_its_bytes_still_exits_at_zero() {
    // The short cell and the long cell and the
    // cluster cell. Each spelling of the help stands
    // handed a standard output that refuses every
    // byte, and each answers exit code 0 exactly as
    // a help answer standing printed whole, with
    // standard error standing empty and no second
    // answer raised anywhere.
    for (cell, args) in [
        ("p1-short", vec!["-h"]),
        ("p1-long", vec!["--help"]),
        ("p1-cluster", vec!["-hx"]),
    ] {
        let (_guard, dir) = fresh_cell(cell);
        let answer = run_at_refusing(&dir, &args, true);
        assert_eq!(answer.code, Some(0), "{cell}");
        assert!(answer.stderr.is_empty(), "{cell}");
    }
}

#[cfg(unix)]
#[test]
fn test_a_usage_answer_whose_stream_refuses_its_bytes_still_exits_at_two() {
    // The unknown cell and the empty cell and the
    // equals cell. Each reading the door refuses
    // stands handed a standard error that refuses
    // every byte, and each stands refused at exit
    // code 2 exactly as a usage answer standing
    // printed whole, with standard output standing
    // empty.
    for (cell, args) in [
        ("p2-unknown", vec!["--bogus"]),
        ("p2-empty", vec![]),
        ("p2-equals", vec!["-h=x"]),
    ] {
        let (_guard, dir) = fresh_cell(cell);
        let answer = run_at_refusing(&dir, &args, false);
        assert_eq!(answer.code, Some(2), "{cell}");
        assert!(answer.stdout.is_empty(), "{cell}");
    }
}

#[cfg(unix)]
#[test]
fn test_a_refusal_answer_whose_stream_refuses_its_bytes_still_exits_at_two() {
    // The missing cell. A configuration file that
    // does not stand refuses the reading before any
    // other seat of the door, and the refusal answer
    // stands handed a standard error that refuses
    // every byte.
    let (_guard, dir) = fresh_cell("p3-missing");
    let answer = run_at_refusing(
        &dir,
        &[
            "--config",
            "missing.json",
            "--session",
            "session.jsonl",
            "--output",
            "output.json",
            "--report",
            "report.md",
        ],
        false,
    );
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    // The window cell. A window word that reads as
    // no timestamp refuses the examination at its
    // window seat over sound settings and a sound
    // session, and the refusal answer stands handed
    // the refusing standard error the same way.
    let (_guard, dir) = fresh_cell("p3-window");
    std::fs::write(dir.join("settings.json"), SETTINGS).expect("the settings document writes");
    std::fs::write(dir.join("session.jsonl"), SESSION).expect("the session document writes");
    let answer = run_at_refusing(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "output.json",
            "--report",
            "report.md",
            "--window-start",
            "banana",
        ],
        false,
    );
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    // The checked cell. A checked document standing
    // in disagreement with the examination refuses
    // at the check seat, and the refusal answer
    // stands handed the refusing standard error the
    // same way.
    let (_guard, dir) = fresh_cell("p3-checked");
    std::fs::write(dir.join("settings.json"), SETTINGS).expect("the settings document writes");
    std::fs::write(dir.join("session.jsonl"), SESSION).expect("the session document writes");
    std::fs::write(dir.join("supplied.json"), "{}").expect("the supplied document writes");
    let answer = run_at_refusing(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "output.json",
            "--report",
            "report.md",
            "--check-report",
            "supplied.json",
        ],
        false,
    );
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
}

#[test]
fn test_the_stream_answers_stand_whole_at_a_healthy_stream_and_a_file_write_still_surfaces_its_failure(
) {
    // The help control. The help answer at a healthy
    // stream stands printed whole byte for byte at
    // exit code 0 with standard error standing
    // empty, the control of the first pin.
    let (_guard, dir) = fresh_cell("p4-help");
    let answer = run_at(&dir, &["-h"]);
    assert_eq!(answer.code, Some(0));
    assert_eq!(answer.stdout, help_bytes());
    assert!(answer.stderr.is_empty());
    // The usage control. The usage answer at a
    // healthy stream stands printed whole at exit
    // code 2 with standard output standing empty,
    // the control of the second pin.
    let (_guard, dir) = fresh_cell("p4-usage");
    let answer = run_at(&dir, &["--bogus"]);
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    assert_eq!(answer.stderr, usage_refusal_bytes());
    // The refusal control. A refusal answer at a
    // healthy stream stands printed whole at exit
    // code 2 with standard output standing empty,
    // the control of the third pin.
    let (_guard, dir) = fresh_cell("p4-refusal");
    let answer = run_at(
        &dir,
        &[
            "--config",
            "missing.json",
            "--session",
            "session.jsonl",
            "--output",
            "output.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    assert_eq!(
        answer.stderr,
        b"hookdoctor error: the configuration could not be read\n".to_vec()
    );
    // The contrast cell. A sound call whose output
    // path stands at a directory standing where a
    // file is called for, a place whose writing
    // fails on every system, refuses the call at
    // the write seat, its failure standing surfaced
    // as the one refusal line whole on a healthy
    // standard error at exit code 2, where the
    // stream answers of the pins before it swallow
    // the failure of their own writes whole, and no
    // report document stands written at any seat of
    // the call.
    let (_guard, dir) = fresh_cell("p4-contrast");
    std::fs::write(dir.join("settings.json"), SETTINGS).expect("the settings document writes");
    std::fs::write(dir.join("session.jsonl"), SESSION).expect("the session document writes");
    std::fs::create_dir(dir.join("blocked")).expect("the blocking directory stands");
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "blocked",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    assert_eq!(
        answer.stderr,
        b"hookdoctor error: an output could not be written\n".to_vec()
    );
    assert!(!dir.join("report.md").exists());
}
