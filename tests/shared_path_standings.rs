//! The pins of slice 66, the shared path
//! standings, over invocations of the shipped
//! binary the pins build in their own scratch
//! directories. PORT2-3 states the door reading
//! every input whole ahead of every write and
//! DW-5 states the order of the writes, and no
//! sentence states what stands where two seats
//! of one call name one path, and the pins below
//! state those end standings whole, the latest
//! write standing as the whole content of a
//! shared write path and a write path naming a
//! read path standing over the reading taken
//! whole and the check modes writing nothing at
//! any shared naming. Every pin stands as a
//! fence on the landed code, this slice moving
//! no production code.

use std::path::{Path, PathBuf};
use std::process::Command;

const SETTINGS: &str = "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"Bash\",\"hooks\":[{\"type\":\"command\",\"command\":\"guard.sh\"}]}]}}";

const SESSION: &str = "{\"type\":\"assistant\",\"timestamp\":\"2026-01-01T00:00:01Z\",\"sessionId\":\"s1\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Bash\",\"id\":\"c1\"}]}}\n{\"type\":\"user\",\"timestamp\":\"2026-01-01T00:00:02Z\",\"sessionId\":\"s1\",\"message\":{\"content\":[{\"type\":\"tool_result\",\"tool_use_id\":\"c1\",\"content\":\"denied by guard.sh\"}]}}\n";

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
        .join(format!("hookdoctor-sp-standings-{}", std::process::id()))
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

fn run_at_strings(dir: &Path, args: &[String]) -> Answer {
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

fn read_bytes(dir: &Path, name: &str) -> Vec<u8> {
    std::fs::read(dir.join(name)).expect("a standing document reads")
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

/// The two fixture documents of a cell standing in
/// the directory given under their standing names.
fn place_fixtures(dir: &Path) {
    write_bytes(dir, "settings.json", SETTINGS);
    write_bytes(dir, "session.jsonl", SESSION);
}

#[test]
fn test_two_write_seats_naming_one_path_leave_the_latest_document_standing_whole() {
    // The output and report cell. The twin call at
    // separate paths leaves its markdown standing as
    // the control, and the shared call naming one
    // path for the output and the report leaves that
    // path standing as the markdown whole byte for
    // byte, the JSON report standing written at its
    // moment and standing nowhere at the end.
    let (_twin_guard, twin) = fresh_cell("p1-twin-a");
    place_fixtures(&twin);
    let twin_answer = run_at(
        &twin,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "ev.json",
        ],
    );
    assert_eq!(twin_answer.code, Some(0));
    let control_markdown = read_bytes(&twin, "report.md");
    let control_evidence = read_bytes(&twin, "ev.json");
    let (_guard, dir) = fresh_cell("p1-output-report");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "shared.bin",
            "--report",
            "shared.bin",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "shared.bin"), control_markdown);
    // The three path cell. All three write paths
    // naming one path leave that path standing as
    // the evidence document whole byte for byte, the
    // evidence standing last in the order of the
    // writes over the two documents written before
    // it at the same path.
    let (_guard, dir) = fresh_cell("p1-three-paths");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "shared.bin",
            "--report",
            "shared.bin",
            "--evidence",
            "shared.bin",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "shared.bin"), control_evidence);
}

#[test]
fn test_the_evidence_path_sharing_a_path_with_the_output_or_the_report_leaves_the_evidence_document_standing(
) {
    // The output cell. The evidence path naming the
    // output path leaves the shared path standing as
    // the evidence document whole byte for byte, the
    // JSON report standing written at its moment and
    // standing nowhere at the end, and the markdown
    // standing whole at its own path.
    let (_twin_guard, twin) = fresh_cell("p2-twin");
    place_fixtures(&twin);
    let twin_answer = run_at(
        &twin,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "ev.json",
        ],
    );
    assert_eq!(twin_answer.code, Some(0));
    let control_report = read_bytes(&twin, "out.json");
    let control_markdown = read_bytes(&twin, "report.md");
    let control_evidence = read_bytes(&twin, "ev.json");
    let (_guard, dir) = fresh_cell("p2-output-evidence");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "shared.bin",
            "--report",
            "report.md",
            "--evidence",
            "shared.bin",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "shared.bin"), control_evidence);
    assert_eq!(read_bytes(&dir, "report.md"), control_markdown);
    // The report cell. The evidence path naming the
    // report path leaves the shared path standing as
    // the evidence document whole byte for byte, the
    // markdown standing written at its moment and
    // standing nowhere at the end, and the JSON
    // report standing whole at its own path.
    let (_guard, dir) = fresh_cell("p2-report-evidence");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "shared.bin",
            "--evidence",
            "shared.bin",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "shared.bin"), control_evidence);
    assert_eq!(read_bytes(&dir, "out.json"), control_report);
}

#[test]
fn test_a_write_path_naming_an_input_file_stands_over_the_reading_taken_whole() {
    // The configuration cell. The output path naming
    // the configuration file leaves that file
    // standing as the JSON report of the examination
    // its reading built, byte for byte as the twin
    // call at separate paths leaves its output, the
    // run succeeding on the reading it took whole
    // ahead of the write that replaced the file.
    let (_twin_guard, twin) = fresh_cell("p3-twin-a");
    place_fixtures(&twin);
    let twin_answer = run_at(
        &twin,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(twin_answer.code, Some(0));
    let control_report = read_bytes(&twin, "out.json");
    let control_markdown = read_bytes(&twin, "report.md");
    let (_guard, dir) = fresh_cell("p3-output-config");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "settings.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "settings.json"), control_report);
    assert_eq!(read_bytes(&dir, "report.md"), control_markdown);
    // The session cell. The report path naming a
    // session file leaves that file standing as the
    // markdown whole and the output standing whole,
    // the session standing read whole at its seat
    // before the markdown reached its path.
    let (_guard, dir) = fresh_cell("p3-report-session");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "session.jsonl",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "session.jsonl"), control_markdown);
    assert_eq!(read_bytes(&dir, "out.json"), control_report);
    // The second session cell. The output path
    // naming the second of two session files leaves
    // that file standing as the JSON report of the
    // two session examination, its session sources
    // standing at two in the document itself, the
    // last session in the reading order standing
    // read whole before the first write reached
    // its path.
    let (_twin_guard, twin) = fresh_cell("p3-twin-b");
    place_fixtures(&twin);
    write_bytes(&twin, "second.jsonl", SESSION);
    let twin_answer = run_at(
        &twin,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--session",
            "second.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(twin_answer.code, Some(0));
    let control_report_two = read_bytes(&twin, "out.json");
    let control_markdown_two = read_bytes(&twin, "report.md");
    let (_guard, dir) = fresh_cell("p3-output-second-session");
    place_fixtures(&dir);
    write_bytes(&dir, "second.jsonl", SESSION);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--session",
            "second.jsonl",
            "--output",
            "second.jsonl",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "second.jsonl"), control_report_two);
    assert_eq!(read_bytes(&dir, "report.md"), control_markdown_two);
    // The report and configuration cell. The report
    // path naming the configuration file leaves that
    // file standing as the markdown whole, byte for
    // byte as the twin call at separate paths leaves
    // its report, and the output standing whole, the
    // configuration standing read whole at its seat
    // before the markdown reached its path.
    let (_guard, dir) = fresh_cell("p3-report-config");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "settings.json",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "settings.json"), control_markdown);
    assert_eq!(read_bytes(&dir, "out.json"), control_report);
    // The evidence twin. A call at separate paths
    // carrying an evidence flag leaves its three
    // documents standing as the controls for the
    // evidence cell below.
    let (_twin_guard, twin) = fresh_cell("p3-twin-c");
    place_fixtures(&twin);
    let twin_answer = run_at(
        &twin,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "ev.json",
        ],
    );
    assert_eq!(twin_answer.code, Some(0));
    let control_report_full = read_bytes(&twin, "out.json");
    let control_markdown_full = read_bytes(&twin, "report.md");
    let control_evidence_full = read_bytes(&twin, "ev.json");
    // The evidence and session cell. The evidence
    // path naming a session file leaves that file
    // standing as the evidence document whole, byte
    // for byte as the twin call at separate paths
    // leaves its evidence, and the output and the
    // report standing whole at their own paths, the
    // session standing read whole at its seat before
    // the evidence reached its path.
    let (_guard, dir) = fresh_cell("p3-evidence-session");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "session.jsonl",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "session.jsonl"), control_evidence_full);
    assert_eq!(read_bytes(&dir, "out.json"), control_report_full);
    assert_eq!(read_bytes(&dir, "report.md"), control_markdown_full);
}

#[test]
fn test_no_refusal_stands_on_two_seats_naming_one_path() {
    // The write pair cell. A full call whose output
    // and report name one path stands at exit code 0
    // in silence on both streams, no usage refusal
    // and no refusal of the tool standing on the
    // shared naming.
    let (_guard, dir) = fresh_cell("p4-output-report");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "shared.bin",
            "--report",
            "shared.bin",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    // The read path cell. A full call whose evidence
    // names its configuration file stands at exit
    // code 0 in silence on both streams, the shared
    // naming of a write seat and a read seat refusing
    // nowhere of itself.
    let (_guard, dir) = fresh_cell("p4-evidence-config");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "settings.json",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    // The evidence twin. A call at separate paths
    // carrying an evidence flag leaves its three
    // documents standing as the controls for the
    // read back cell below.
    let (_twin_guard, twin) = fresh_cell("p4-twin");
    place_fixtures(&twin);
    let twin_answer = run_at(
        &twin,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "ev.json",
        ],
    );
    assert_eq!(twin_answer.code, Some(0));
    let control_report = read_bytes(&twin, "out.json");
    let control_markdown = read_bytes(&twin, "report.md");
    let control_evidence = read_bytes(&twin, "ev.json");
    // The read back cell. A full call whose evidence
    // names its configuration file stands at exit
    // code 0 in silence on both streams, and the
    // configuration file stands read back as the
    // evidence document whole, byte for byte as the
    // twin call at separate paths leaves its
    // evidence, the output and the report standing
    // whole at their own paths.
    let (_guard, dir) = fresh_cell("p4-evidence-config-standing");
    place_fixtures(&dir);
    let answer = run_at(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "session.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "settings.json",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&dir, "settings.json"), control_evidence);
    assert_eq!(read_bytes(&dir, "out.json"), control_report);
    assert_eq!(read_bytes(&dir, "report.md"), control_markdown);
}

#[test]
fn test_a_check_mode_naming_an_input_path_for_its_document_writes_nothing() {
    // The report cell. A producing call whose output
    // names its own configuration path leaves the
    // report document standing at that path over the
    // reading it took whole, and a report check over
    // the same inputs names the document where it
    // stands and validates at exit code 0, the
    // document and every file of the check call
    // standing byte for byte as they stood and no
    // file created at any seat.
    let (_prod_guard, prod) = fresh_cell("p5-produce-report");
    write_bytes(&prod, "cfg.json", SETTINGS);
    write_bytes(&prod, "s.jsonl", SESSION);
    let produced = run_at(
        &prod,
        &[
            "--config",
            "cfg.json",
            "--session",
            "s.jsonl",
            "--output",
            "cfg.json",
            "--report",
            "r.md",
        ],
    );
    assert_eq!(produced.code, Some(0));
    let document = read_bytes(&prod, "cfg.json");
    let (_guard, dir) = fresh_cell("p5-check-report");
    write_bytes(&dir, "cfg.json", SETTINGS);
    write_bytes(&dir, "s.jsonl", SESSION);
    let config_standing = read_bytes(&dir, "cfg.json");
    let session_standing = read_bytes(&dir, "s.jsonl");
    let document_path = prod.join("cfg.json").to_string_lossy().into_owned();
    let answer = run_at_strings(
        &dir,
        &[
            "--config".to_string(),
            "cfg.json".to_string(),
            "--session".to_string(),
            "s.jsonl".to_string(),
            "--check-report".to_string(),
            document_path,
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&prod, "cfg.json"), document);
    assert_eq!(read_bytes(&dir, "cfg.json"), config_standing);
    assert_eq!(read_bytes(&dir, "s.jsonl"), session_standing);
    assert_eq!(dir_names(&dir), vec!["cfg.json", "s.jsonl"]);
    // The markdown cell. A producing call whose
    // report names its own session path leaves the
    // markdown standing at that path over the
    // reading it took whole, and a markdown check
    // over the same inputs names the document where
    // it stands and validates at exit code 0, every
    // file standing byte for byte as it stood.
    let (_prod_guard, prod) = fresh_cell("p5-produce-markdown");
    write_bytes(&prod, "cfg.json", SETTINGS);
    write_bytes(&prod, "s.jsonl", SESSION);
    let produced = run_at(
        &prod,
        &[
            "--config",
            "cfg.json",
            "--session",
            "s.jsonl",
            "--output",
            "o.json",
            "--report",
            "s.jsonl",
        ],
    );
    assert_eq!(produced.code, Some(0));
    let document = read_bytes(&prod, "s.jsonl");
    let (_guard, dir) = fresh_cell("p5-check-markdown");
    write_bytes(&dir, "cfg.json", SETTINGS);
    write_bytes(&dir, "s.jsonl", SESSION);
    let config_standing = read_bytes(&dir, "cfg.json");
    let session_standing = read_bytes(&dir, "s.jsonl");
    let document_path = prod.join("s.jsonl").to_string_lossy().into_owned();
    let answer = run_at_strings(
        &dir,
        &[
            "--config".to_string(),
            "cfg.json".to_string(),
            "--session".to_string(),
            "s.jsonl".to_string(),
            "--check-markdown".to_string(),
            document_path,
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_eq!(read_bytes(&prod, "s.jsonl"), document);
    assert_eq!(read_bytes(&dir, "cfg.json"), config_standing);
    assert_eq!(read_bytes(&dir, "s.jsonl"), session_standing);
    assert_eq!(dir_names(&dir), vec!["cfg.json", "s.jsonl"]);
}
