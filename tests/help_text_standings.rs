//! The pins of slice 65, the help text
//! standings, over invocations of the shipped
//! binary the pins build in their own scratch
//! directories. AR-1 states the texts of the
//! argument reader standing outside parity and
//! AR-3 and PP state where the help answers,
//! and no sentence states the text the answer
//! prints and no pin before this slice carried
//! that text as its subject, and the pins below
//! state the text whole at its seats, its parts
//! and its ending and its seat on standard
//! output at exit code 0, the answer standing
//! alone with no reading taken and no file
//! written, and the sentence standing at no
//! other seat of the door its own printing, a
//! configured command spelling it standing
//! echoed in the documents a run writes as
//! data of the examination and no part of the
//! door its answers. Every pin stands as
//! a fence on the landed code, this slice
//! moving no production code.

use std::path::{Path, PathBuf};
use std::process::Command;

const USAGE_LINE: &str = "usage: hookdoctor --config PATH --session PATH [--session PATH ...] --output PATH --report PATH [--config-label TEXT] [--session-label TEXT ...] [--window-start TIMESTAMP] [--window-end TIMESTAMP] [--evidence PATH] [--check-evidence PATH] [--check-report PATH] [--check-markdown PATH]";

const SENTENCE: &str = "examine configured hooks against session execution traces";

const SETTINGS: &str =
    "{\"hooks\":{\"Stop\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"alpha\"}]}]}}";

const SESSION: &str = "{\"type\":\"system\",\"subtype\":\"stop_hook_summary\",\"timestamp\":\"2026-01-01T00:00:05Z\",\"sessionId\":\"s1\",\"hookInfos\":[{\"command\":\"alpha\"}],\"preventedContinuation\":true,\"hasOutput\":false,\"hookErrors\":[],\"hookCount\":1}\n";

fn help_bytes() -> Vec<u8> {
    format!("{USAGE_LINE}\n\n{SENTENCE}\n").into_bytes()
}

fn usage_refusal_bytes() -> Vec<u8> {
    format!("{USAGE_LINE}\n").into_bytes()
}

fn carries(bytes: &[u8], needle: &str) -> bool {
    bytes
        .windows(needle.len())
        .any(|window| window == needle.as_bytes())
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
        .join(format!("hookdoctor-ht-standings-{}", std::process::id()))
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

fn dir_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("the cell directory reads")
        .map(|entry| {
            entry
                .expect("a directory entry stands")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn test_the_help_answer_prints_the_usage_line_and_one_blank_line_and_the_one_sentence_and_exactly_one_trailing_newline_and_nothing_else(
) {
    // The short cell and the long cell. Each spelling
    // prints the one text whole byte for byte, the
    // usage line and one blank line and the one
    // sentence and exactly one trailing newline and
    // nothing else, on standard output at exit code 0
    // with standard error standing empty.
    for (cell, args) in [
        ("p1-short", vec!["-h"]),
        ("p1-long", vec!["--help"]),
        // The shortened cell. A shortened spelling that
        // names the help alone prints the same text
        // whole, no shortened spelling of the help
        // standing apart from the one text.
        ("p1-shortened", vec!["--hel"]),
        // The cluster cell. A cluster the help leads,
        // carrying a letter behind it the door does not
        // know, prints the same text whole, the help
        // firing where it stands first in the cluster.
        ("p1-cluster", vec!["-hx"]),
    ] {
        let (_guard, dir) = fresh_cell(cell);
        let answer = run_at(&dir, &args);
        assert_eq!(answer.code, Some(0), "{cell}");
        assert_eq!(answer.stdout, help_bytes(), "{cell}");
        assert!(answer.stderr.is_empty(), "{cell}");
    }
}

#[test]
fn test_the_help_answers_standing_alone_with_no_other_word_and_no_file_read_and_no_output_written()
{
    // The short cell and the long cell, each standing
    // alone in an empty directory with no other word
    // on the command line, and the unreadable cell, a
    // help standing beside a configuration flag naming
    // a file that does not stand, where a door that
    // read its configuration before it answered would
    // refuse instead of answering. The answer stands
    // whole and the directory stands as it stood, no
    // file created at any seat, the answer taking no
    // reading of the door and writing no file.
    for (cell, args) in [
        ("p2-short", vec!["-h"]),
        ("p2-long", vec!["--help"]),
        ("p2-unreadable", vec!["--config", "missing.json", "--help"]),
    ] {
        let (_guard, dir) = fresh_cell(cell);
        let answer = run_at(&dir, &args);
        assert_eq!(answer.code, Some(0), "{cell}");
        assert_eq!(answer.stdout, help_bytes(), "{cell}");
        assert!(answer.stderr.is_empty(), "{cell}");
        assert!(dir_names(&dir).is_empty(), "{cell}");
    }
}

#[test]
fn test_a_usage_refusal_prints_the_usage_line_alone_on_standard_error_without_the_sentence() {
    // The unknown cell. A flag the door does not take
    // refuses the reading and the refusal prints the
    // usage line alone on standard error with exactly
    // one newline after it, the sentence standing
    // nowhere in that output and standard output
    // standing empty at exit code 2.
    for (cell, args) in [
        ("p3-unknown", vec!["--bogus"]),
        // The ambiguous cell. A shortened flag naming
        // more than one flag of the door refuses at the
        // point it stands with the same lone usage line
        // on standard error and no sentence in it.
        ("p3-ambiguous", vec!["--c"]),
    ] {
        let (_guard, dir) = fresh_cell(cell);
        let answer = run_at(&dir, &args);
        assert_eq!(answer.code, Some(2), "{cell}");
        assert!(answer.stdout.is_empty(), "{cell}");
        assert_eq!(answer.stderr, usage_refusal_bytes(), "{cell}");
        assert!(!carries(&answer.stderr, SENTENCE), "{cell}");
    }
}

#[test]
fn test_the_sentence_stands_at_no_other_seat_of_the_door() {
    // The full run cell. A run over synthetic
    // settings and session files succeeds in silence
    // on both streams, and the sentence stands in
    // neither output the run writes, the report
    // document and the markdown carrying the
    // examination alone.
    let (_guard, dir) = fresh_cell("p4-full");
    std::fs::write(dir.join("settings.json"), SETTINGS).expect("the settings document writes");
    std::fs::write(dir.join("session.jsonl"), SESSION).expect("the session document writes");
    let answer = run_at(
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
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    let output = std::fs::read(dir.join("output.json")).expect("the report document stands");
    let report = std::fs::read(dir.join("report.md")).expect("the markdown stands");
    assert!(!carries(&output, SENTENCE));
    assert!(!carries(&report, SENTENCE));
    // The refusal cell. A run refusing at a missing
    // configuration file prints its one refusal line
    // on standard error at exit code 2, the sentence
    // standing nowhere in that line, and writes no
    // output at any seat of the call.
    let (_guard, dir) = fresh_cell("p4-missing");
    std::fs::write(dir.join("session.jsonl"), SESSION).expect("the session document writes");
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
    assert!(!carries(&answer.stderr, SENTENCE));
    assert!(!dir.join("output.json").exists());
    assert!(!dir.join("report.md").exists());
}

#[test]
fn test_every_help_spelling_prints_the_one_text_byte_for_byte() {
    // The set aside cell. A help standing after a
    // word the door does not take, that word standing
    // set aside for the end of the scan, answers with
    // the one text whole byte for byte as the text of
    // the first pin.
    let (_guard, dir) = fresh_cell("p5-aside");
    let answer = run_at(&dir, &["--bogus", "--help"]);
    assert_eq!(answer.code, Some(0));
    assert_eq!(answer.stdout, help_bytes());
    assert!(answer.stderr.is_empty());
    // The separator cell. A help standing ahead of
    // the separator answers before the separator
    // stands, printing the one text whole.
    let (_guard, dir) = fresh_cell("p5-separator");
    let answer = run_at(&dir, &["--help", "--"]);
    assert_eq!(answer.code, Some(0));
    assert_eq!(answer.stdout, help_bytes());
    assert!(answer.stderr.is_empty());
    // The full call cell. A help standing in a full
    // call of the door, every required flag standing
    // with its value, answers with the one text whole
    // and no output stands written at any seat of
    // that call, the call never reaching the door.
    let (_guard, dir) = fresh_cell("p5-full");
    std::fs::write(dir.join("settings.json"), SETTINGS).expect("the settings document writes");
    std::fs::write(dir.join("session.jsonl"), SESSION).expect("the session document writes");
    let answer = run_at(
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
            "--help",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert_eq!(answer.stdout, help_bytes());
    assert!(answer.stderr.is_empty());
    assert!(!dir.join("output.json").exists());
    assert!(!dir.join("report.md").exists());
}
