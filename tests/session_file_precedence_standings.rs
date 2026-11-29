//! The pins of slice 67, the session file
//! precedence standings, over invocations of the
//! shipped binary the pins build in their own
//! scratch directories. PORT2-3 states the door
//! its order and RD-4 and RD-8 state the wordings
//! of the session seats and DP states the
//! precedence inside one line, and no sentence
//! states the order of the session reading its
//! refusals between one file and the next, and
//! the pins below state that order whole, the
//! earliest defective file naming the one refusal
//! of the call at the session reading, the
//! configuration reading standing ahead of that
//! reading whole, and each file standing taken
//! through its three seats whole before the next
//! file stands touched. Every pin stands as a
//! fence on the landed code, this slice moving
//! no production code.

use std::path::{Path, PathBuf};
use std::process::Command;

const SETTINGS: &str = "{\"hooks\":{}}";

const CLEAN: &str = "{\"type\":\"user\",\"message\":{\"content\":\"hello\"}}\n";

const DUP_ALPHA: &str =
    "{\"alpha\":1,\"alpha\":2,\"type\":\"user\",\"message\":{\"content\":\"x\"}}\n";

const DUP_BETA: &str =
    "{\"beta\":1,\"beta\":2,\"type\":\"user\",\"message\":{\"content\":\"x\"}}\n";

const INVALID: &str = "not json";

const NOT_UTF8: &[u8] = b"\xff\xfe{}";

const W_DUP_ALPHA: &str = "hookdoctor error: a session line carries the key alpha more than once\n";

const W_DUP_BETA: &str = "hookdoctor error: a session line carries the key beta more than once\n";

const W_INVALID: &str = "hookdoctor error: a session line is not valid JSON\n";

const W_MISSING: &str = "hookdoctor error: the session file could not be read\n";

const W_UTF8: &str = "hookdoctor error: the session file is not UTF-8 text\n";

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
        .join(format!("hookdoctor-fp-standings-{}", std::process::id()))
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

fn write_bytes(dir: &Path, name: &str, bytes: &str) {
    std::fs::write(dir.join(name), bytes).expect("a fixture document writes");
}

fn write_raw(dir: &Path, name: &str, bytes: &[u8]) {
    std::fs::write(dir.join(name), bytes).expect("a fixture document writes");
}

fn file_stands(dir: &Path, name: &str) -> bool {
    dir.join(name).exists()
}

/// The refusal standing of one cell asserted whole,
/// the exit code and the exact refusal line on the
/// error stream and empty output on the other, with
/// neither document of the door standing written.
fn assert_refusal(dir: &Path, answer: &Answer, wording: &str) {
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    assert_eq!(answer.stderr, wording.as_bytes());
    assert!(!file_stands(dir, "out.json"));
    assert!(!file_stands(dir, "report.md"));
}

/// The refusal standing of one check mode cell
/// asserted whole, the exit code and the exact
/// refusal line on the error stream and empty
/// output on the other, with the staged document
/// the mode reads standing unmoved in its place.
fn assert_check_refusal(dir: &Path, answer: &Answer, wording: &str, document: &str) {
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    assert_eq!(answer.stderr, wording.as_bytes());
    assert!(file_stands(dir, document));
}

#[test]
fn test_two_duplicate_key_files_refuse_for_the_key_of_the_file_standing_first() {
    // The alpha first cell. Two session files each
    // carrying a line whose object carries a
    // duplicate key, the first naming alpha and the
    // second naming beta, refuse naming alpha, the
    // earliest defective file naming the one refusal
    // of the call and the later file standing unread
    // at every seat.
    let (_guard, dir) = fresh_cell("p1-alpha-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", DUP_ALPHA);
    write_bytes(&dir, "s2.jsonl", DUP_BETA);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_DUP_ALPHA);
    // The beta first cell. The handing flipped, the
    // refusal flips with it and names beta, the
    // standing following the order the files stand
    // handed and no other order.
    let (_guard, dir) = fresh_cell("p1-beta-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", DUP_BETA);
    write_bytes(&dir, "s2.jsonl", DUP_ALPHA);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_DUP_BETA);
    // The label mismatch cell. The same two files
    // standing under a session label count that
    // matches neither of them refuse for the key of
    // the file standing first still, the session
    // refusal firing ahead of the label resolution
    // that stands behind the reading, no label
    // wording standing in the refusal.
    let (_guard, dir) = fresh_cell("p1-label-mismatch");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", DUP_ALPHA);
    write_bytes(&dir, "s2.jsonl", DUP_BETA);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--session-label",
            "only-one-label",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_DUP_ALPHA);
    // The check report alpha first cell. An output
    // document staged by a clean call standing in
    // the cell, the two defective files standing at
    // the check report mode refuse for the key of
    // the file standing first in the handing, the
    // standings of the building mode standing at
    // the check modes alike as FP-5 states.
    let (_guard, dir) = fresh_cell("p1-check-alpha-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", CLEAN);
    let staged = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(staged.code, Some(0));
    assert!(file_stands(&dir, "out.json"));
    write_bytes(&dir, "s1.jsonl", DUP_ALPHA);
    write_bytes(&dir, "s2.jsonl", DUP_BETA);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--check-report",
            "out.json",
        ],
    );
    assert_check_refusal(&dir, &answer, W_DUP_ALPHA, "out.json");
    // The check report beta first cell. The handing
    // flipped at the check report mode, the refusal
    // flips with it and names beta.
    let (_guard, dir) = fresh_cell("p1-check-beta-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", CLEAN);
    let staged = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(staged.code, Some(0));
    assert!(file_stands(&dir, "out.json"));
    write_bytes(&dir, "s1.jsonl", DUP_BETA);
    write_bytes(&dir, "s2.jsonl", DUP_ALPHA);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--check-report",
            "out.json",
        ],
    );
    assert_check_refusal(&dir, &answer, W_DUP_BETA, "out.json");
}

#[test]
fn test_a_file_that_does_not_read_and_a_file_that_does_not_stand_refuse_in_handing_order() {
    // The invalid first cell. A session file
    // carrying a line that does not read standing
    // ahead of a session file that does not stand
    // refuses under the invalid wording, the missing
    // file standing entirely unread, its byte seat
    // never reached behind the parse refusal of the
    // file ahead of it.
    let (_guard, dir) = fresh_cell("p2-invalid-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", INVALID);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_INVALID);
    // The missing first cell. The handing flipped,
    // the file that does not stand refuses under the
    // could not be read wording ahead of the file
    // carrying the line that does not read.
    let (_guard, dir) = fresh_cell("p2-missing-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s2.jsonl", INVALID);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_MISSING);
    // The check evidence invalid first cell. An
    // evidence document staged by a clean call
    // standing in the cell, a file carrying a line
    // that does not read standing ahead of a file
    // that does not stand refuses under the invalid
    // wording at the check evidence mode, the
    // standings of the building mode standing at
    // the check modes alike as FP-5 states.
    let (_guard, dir) = fresh_cell("p2-check-invalid-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", CLEAN);
    let staged = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "ev.json",
        ],
    );
    assert_eq!(staged.code, Some(0));
    assert!(file_stands(&dir, "ev.json"));
    write_bytes(&dir, "s1.jsonl", INVALID);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--check-evidence",
            "ev.json",
        ],
    );
    assert_check_refusal(&dir, &answer, W_INVALID, "ev.json");
    // The check evidence missing first cell. The
    // handing flipped at the check evidence mode,
    // the file that does not stand refuses under
    // the could not be read wording ahead of the
    // file carrying the line that does not read.
    let (_guard, dir) = fresh_cell("p2-check-missing-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "stage.jsonl", CLEAN);
    let staged = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "stage.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "ev.json",
        ],
    );
    assert_eq!(staged.code, Some(0));
    assert!(file_stands(&dir, "ev.json"));
    write_bytes(&dir, "s2.jsonl", INVALID);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--check-evidence",
            "ev.json",
        ],
    );
    assert_check_refusal(&dir, &answer, W_MISSING, "ev.json");
}

#[test]
fn test_a_parse_refusal_of_an_earlier_file_fires_ahead_of_a_decode_refusal_of_a_later_file() {
    // The parse first cell. A session file carrying
    // a line that does not read standing ahead of a
    // session file whose bytes do not decode refuses
    // under the invalid wording, proving the first
    // file stands parsed whole before the second
    // file stands decoded at any seat, the seats of
    // one file standing whole before the next file.
    let (_guard, dir) = fresh_cell("p3-parse-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", INVALID);
    write_raw(&dir, "s2.jsonl", NOT_UTF8);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_INVALID);
    // The decode first cell. The handing flipped,
    // the decode refusal fires under the not UTF-8
    // wording ahead of the line that does not read,
    // the first file standing decoded at its seat
    // before the second file stands parsed.
    let (_guard, dir) = fresh_cell("p3-decode-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_raw(&dir, "s1.jsonl", NOT_UTF8);
    write_bytes(&dir, "s2.jsonl", INVALID);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_UTF8);
    // The check markdown decode first cell. A
    // report document staged by a clean call
    // standing in the cell, a file whose bytes do
    // not decode standing ahead of a duplicate key
    // file refuses under the not UTF-8 wording at
    // the check markdown mode, the standings of
    // the building mode standing at the check
    // modes alike as FP-5 states.
    let (_guard, dir) = fresh_cell("p3-check-decode-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", CLEAN);
    let staged = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(staged.code, Some(0));
    assert!(file_stands(&dir, "report.md"));
    write_raw(&dir, "s1.jsonl", NOT_UTF8);
    write_bytes(&dir, "s2.jsonl", DUP_ALPHA);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--check-markdown",
            "report.md",
        ],
    );
    assert_check_refusal(&dir, &answer, W_UTF8, "report.md");
    // The check markdown duplicate first cell. The
    // handing flipped at the check markdown mode,
    // the duplicate key file refuses for its key
    // ahead of the file whose bytes do not decode.
    let (_guard, dir) = fresh_cell("p3-check-duplicate-first");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", CLEAN);
    let staged = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(staged.code, Some(0));
    assert!(file_stands(&dir, "report.md"));
    write_bytes(&dir, "s1.jsonl", DUP_ALPHA);
    write_raw(&dir, "s2.jsonl", NOT_UTF8);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--check-markdown",
            "report.md",
        ],
    );
    assert_check_refusal(&dir, &answer, W_DUP_ALPHA, "report.md");
}

#[test]
fn test_a_clean_file_ahead_of_a_defective_file_moves_no_refusal() {
    // The clean ahead cell. A clean session file
    // standing ahead of a defective one moves
    // nothing, the call refusing under the defective
    // file its wording with no output written, the
    // records the clean file builds standing inside
    // the reading and in no output of the door.
    let (_guard, dir) = fresh_cell("p4-clean-ahead");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", CLEAN);
    write_bytes(&dir, "s2.jsonl", INVALID);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_INVALID);
    // The control cell. A call of clean session
    // files alone succeeds at exit code 0 in silence
    // on both streams with both documents of the
    // door standing written.
    let (_guard, dir) = fresh_cell("p4-control");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", CLEAN);
    write_bytes(&dir, "s2.jsonl", CLEAN);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert!(file_stands(&dir, "out.json"));
    assert!(file_stands(&dir, "report.md"));
}

#[test]
fn test_of_three_files_the_earliest_defective_file_names_the_refusal() {
    // The clean ahead cell. Of three files a clean
    // file standing ahead of a duplicate alpha file
    // and a duplicate beta file refuses for alpha,
    // the earliest defective file of the three
    // naming the refusal over the defect behind it.
    let (_guard, dir) = fresh_cell("p5-clean-ahead");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", CLEAN);
    write_bytes(&dir, "s2.jsonl", DUP_ALPHA);
    write_bytes(&dir, "s3.jsonl", DUP_BETA);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--session",
            "s3.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_DUP_ALPHA);
    // The defect behind cell. A defect standing
    // behind two clean files refuses in its own
    // wording for beta, no earlier file of the call
    // carrying a defect to name ahead of it.
    let (_guard, dir) = fresh_cell("p5-defect-behind");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "s1.jsonl", CLEAN);
    write_bytes(&dir, "s2.jsonl", CLEAN);
    write_bytes(&dir, "s3.jsonl", DUP_BETA);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "s1.jsonl",
            "--session",
            "s2.jsonl",
            "--session",
            "s3.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_refusal(&dir, &answer, W_DUP_BETA);
}
