//! The pins of slice 74, the repeated flag
//! standings, over synthetic settings and
//! session documents the pins write themselves
//! at the shipped door. RF-2 states the last
//! standing rule of a single-value flag and
//! RF-3 states its seats and RF-4 states its
//! forms and RF-5 states the append parting of
//! the two repeating flags. Every pin stands
//! as a fence on the landed code, this slice
//! moving no production code.

use std::path::{Path, PathBuf};
use std::process::Command;

use hookdoctor::jsonvalue::JsonValue;
use hookdoctor::reader::read_json_document;

/// The synthetic configuration the pins drive
/// the binary over, one command hook standing
/// under the Bash matcher.
const REPEATED_FLAG_CONFIG: &str =
    "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"Bash\",\"hooks\":[{\"type\":\"command\",\"command\":\"run-me\"}]}]}}";

/// The window bound the pins hand as the good
/// standing of a window flag.
const REPEATED_FLAG_GOOD_BOUND: &str = "2025-01-01T00:00:00Z";

/// The window word the pins hand as the bad
/// standing of a window flag, standing as no
/// timestamp under the grammar.
const REPEATED_FLAG_BAD_BOUND: &str = "not-a-time";

const REPEATED_FLAG_CONFIG_WORDING: &str = "the configuration could not be read";

const REPEATED_FLAG_WINDOW_START_WORDING: &str = "the window start is not a timestamp";

const REPEATED_FLAG_DISAGREEMENT_WORDING: &str = "the report disagrees with the examination";

/// A scratch directory that removes itself when
/// it leaves scope, so a panicking assertion
/// leaves no state behind and concurrent test
/// processes never share a path.
struct RepeatedFlagGuard(PathBuf);

impl RepeatedFlagGuard {
    fn hold(path: &Path) -> RepeatedFlagGuard {
        RepeatedFlagGuard(path.to_path_buf())
    }
}

impl Drop for RepeatedFlagGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A fresh empty cell directory standing under
/// the scratch root of this process, cleared of
/// any stale standing a panicked run left
/// behind, carrying the good configuration and
/// the empty session every cell drives.
fn repeated_flag_cell(name: &str) -> (RepeatedFlagGuard, PathBuf) {
    let dir = std::env::temp_dir()
        .join(format!("hookdoctor-rf-standings-{}", std::process::id()))
        .join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("a stale cell directory clears");
    }
    std::fs::create_dir_all(&dir).expect("a cell directory stands");
    std::fs::write(dir.join("good.json"), REPEATED_FLAG_CONFIG)
        .expect("the good configuration writes");
    std::fs::write(dir.join("empty.jsonl"), "").expect("the empty session writes");
    let guard = RepeatedFlagGuard::hold(&dir);
    (guard, dir)
}

/// The standing of one invocation of the shipped
/// binary over the arguments given, taken in the
/// directory given.
struct RepeatedFlagAnswer {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn repeated_flag_run(dir: &Path, args: &[&str]) -> RepeatedFlagAnswer {
    let run = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the shipped binary runs");
    RepeatedFlagAnswer {
        code: run.status.code(),
        stdout: run.stdout,
        stderr: run.stderr,
    }
}

/// The parsed output document standing in the
/// cell directory under the name given.
fn repeated_flag_output(dir: &Path, name: &str) -> JsonValue {
    let text = std::fs::read_to_string(dir.join(name)).expect("the output document stands");
    read_json_document(&text, "report").expect("the output document parses")
}

/// The configuration source the output document
/// carries.
fn repeated_flag_config_source(document: &JsonValue) -> String {
    document
        .get("config_source")
        .and_then(JsonValue::as_text)
        .expect("the configuration source stands as text")
        .to_string()
}

/// The session sources the output document
/// carries, in their order.
fn repeated_flag_session_sources(document: &JsonValue) -> Vec<String> {
    document
        .get("session_sources")
        .and_then(JsonValue::as_list)
        .expect("the session sources stand as a list")
        .iter()
        .map(|item| {
            item.as_text()
                .expect("a session source stands as text")
                .to_string()
        })
        .collect()
}

/// The window member the output document
/// carries under the name given, standing as
/// text where the bound stands given.
fn repeated_flag_window(document: &JsonValue, member: &str) -> Option<String> {
    document
        .get("window")
        .expect("the output document carries its window")
        .get(member)
        .and_then(JsonValue::as_text)
        .map(str::to_string)
}

/// One normal run of the door in the cell
/// directory, staging the output document the
/// check cells compare against.
fn repeated_flag_stage(dir: &Path) {
    let answer = repeated_flag_run(
        dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "staged.json",
            "--report",
            "staged.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    std::fs::write(dir.join("tampered.json"), "{}").expect("the tampered document writes");
}

#[test]
fn test_the_configuration_the_door_reads_stands_at_the_last_standing_of_its_flag() {
    // The missing first cell. A configuration
    // standing that names no document standing
    // first and the good document standing last
    // reads the good document, the earlier
    // standing moving nothing.
    let (_guard, dir) = repeated_flag_cell("p1-last-reads");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "missing.json",
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = repeated_flag_output(&dir, "out.json");
    assert_eq!(repeated_flag_config_source(&document), "good.json");
    // The flipped cell. The good document
    // standing first and a missing document
    // standing last refuses for the last
    // standing in the configuration wording,
    // and nothing stands written.
    let (_guard, dir) = repeated_flag_cell("p1-flipped-refuses");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--config",
            "missing.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    assert_eq!(
        answer.stderr,
        format!("hookdoctor error: {REPEATED_FLAG_CONFIG_WORDING}\n").into_bytes()
    );
    assert!(!dir.join("out.json").exists());
    assert!(!dir.join("report.md").exists());
    // The equals cell. The two standings
    // standing behind equals signs read the
    // good document the same way, the form of
    // a standing moving nothing in the rule.
    let (_guard, dir) = repeated_flag_cell("p1-equals");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config=missing.json",
            "--config=good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = repeated_flag_output(&dir, "out.json");
    assert_eq!(repeated_flag_config_source(&document), "good.json");
}

#[test]
fn test_each_write_of_the_door_stands_at_the_last_standing_of_its_flag_alone() {
    // The output cell. Two output standings
    // leave the document written at the last
    // standing alone, the earlier path standing
    // absent and its missing parent standing
    // uncreated beside it.
    let (_guard, dir) = repeated_flag_cell("p2-output");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "gone/o1.json",
            "--output",
            "o2.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(dir.join("o2.json").exists());
    assert!(!dir.join("gone").exists());
    // The report cell. Two report standings
    // leave the markdown written at the last
    // standing alone the same way.
    let (_guard, dir) = repeated_flag_cell("p2-report");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "r1.md",
            "--report",
            "r2.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(dir.join("r2.md").exists());
    assert!(!dir.join("r1.md").exists());
    // The three standings cell. Three output
    // standings leave the third standing alone
    // in effect exactly as two leave the
    // second.
    let (_guard, dir) = repeated_flag_cell("p2-three");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "o1.json",
            "--output",
            "o2.json",
            "--output",
            "o3.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(dir.join("o3.json").exists());
    assert!(!dir.join("o1.json").exists());
    assert!(!dir.join("o2.json").exists());
    // The shared parent cell. Two output
    // standings under one parent leave the
    // earlier file absent and the last file
    // written, the shared parent standing
    // created by the last write and no parent
    // standing created on the earlier
    // standing's account.
    let (_guard, dir) = repeated_flag_cell("p2-shared-parent");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "shared/o1.json",
            "--output",
            "shared/o2.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(dir.join("shared").is_dir());
    assert!(dir.join("shared/o2.json").exists());
    assert!(!dir.join("shared/o1.json").exists());
    // The collision cell. An output standing
    // at a first path and a last path with the
    // report flag standing at the first path
    // leaves the first path written as the
    // report document at the report flag its
    // last standing and the last path written
    // as the output document, the earlier
    // output standing standing never written
    // on its own account.
    let (_guard, dir) = repeated_flag_cell("p2-collision");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "earlier.md",
            "--output",
            "final.json",
            "--report",
            "earlier.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = repeated_flag_output(&dir, "final.json");
    assert_eq!(repeated_flag_config_source(&document), "good.json");
    let text = std::fs::read_to_string(dir.join("earlier.md"))
        .expect("the report document stands at the first path");
    assert!(text.starts_with("# hookdoctor examination"));
}

#[test]
fn test_the_window_bound_and_the_label_the_door_reads_stand_at_the_last_standing() {
    // The start last cell. A window start that
    // does not read standing first and a good
    // bound standing last succeeds, the earlier
    // bound standing never converted, and the
    // report spells the window with the last
    // standing.
    let (_guard, dir) = repeated_flag_cell("p3-start-last");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--window-start",
            REPEATED_FLAG_BAD_BOUND,
            "--window-start",
            REPEATED_FLAG_GOOD_BOUND,
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = repeated_flag_output(&dir, "out.json");
    assert_eq!(
        repeated_flag_window(&document, "start"),
        Some(REPEATED_FLAG_GOOD_BOUND.to_string())
    );
    // The start flipped cell. The good bound
    // standing first and the bad bound standing
    // last refuses in the window start wording
    // for the last standing, and nothing stands
    // written.
    let (_guard, dir) = repeated_flag_cell("p3-start-flipped");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--window-start",
            REPEATED_FLAG_GOOD_BOUND,
            "--window-start",
            REPEATED_FLAG_BAD_BOUND,
        ],
    );
    assert_eq!(answer.code, Some(2));
    assert_eq!(
        answer.stderr,
        format!("hookdoctor error: {REPEATED_FLAG_WINDOW_START_WORDING}\n").into_bytes()
    );
    assert!(!dir.join("out.json").exists());
    // The end last cell. A window end pair
    // stands the same way at its bound, the bad
    // standing first moving nothing and the
    // report spelling the last standing.
    let (_guard, dir) = repeated_flag_cell("p3-end-last");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--window-end",
            REPEATED_FLAG_BAD_BOUND,
            "--window-end",
            REPEATED_FLAG_GOOD_BOUND,
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = repeated_flag_output(&dir, "out.json");
    assert_eq!(
        repeated_flag_window(&document, "end"),
        Some(REPEATED_FLAG_GOOD_BOUND.to_string())
    );
    // The label cell. Two configuration label
    // standings leave the configuration source
    // of the report standing as the last label.
    let (_guard, dir) = repeated_flag_cell("p3-label");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--config-label",
            "first-label",
            "--config-label",
            "second-label",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = repeated_flag_output(&dir, "out.json");
    assert_eq!(repeated_flag_config_source(&document), "second-label");
    // The empty label cell. A configuration
    // label standing at a label first and
    // standing empty last leaves the
    // configuration source standing as the
    // file name of the configuration path,
    // the fallback of the lone shape standing
    // inherited by the repeated shape.
    let (_guard, dir) = repeated_flag_cell("p3-label-empty");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--config-label",
            "first-label",
            "--config-label=",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = repeated_flag_output(&dir, "out.json");
    assert_eq!(repeated_flag_config_source(&document), "good.json");
}

#[test]
fn test_the_evidence_and_the_checked_document_stand_at_the_last_standing_of_their_flags() {
    // The evidence cell. Two evidence standings
    // leave the evidence document written at
    // the last standing alone.
    let (_guard, dir) = repeated_flag_cell("p4-evidence");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
            "--evidence",
            "e1.json",
            "--evidence",
            "e2.json",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(dir.join("e2.json").exists());
    assert!(!dir.join("e1.json").exists());
    // The check last cell. A tampered document
    // standing first and the staged document
    // standing last under the report check
    // validates in silence, the comparison
    // standing at the last standing alone.
    let (_guard, dir) = repeated_flag_cell("p4-check-last");
    repeated_flag_stage(&dir);
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--check-report",
            "tampered.json",
            "--check-report",
            "staged.json",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    // The check flipped cell. The staged
    // document standing first and the tampered
    // document standing last refuses at exit
    // code 2 under the disagreement wording.
    let (_guard, dir) = repeated_flag_cell("p4-check-flipped");
    repeated_flag_stage(&dir);
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--check-report",
            "staged.json",
            "--check-report",
            "tampered.json",
        ],
    );
    assert_eq!(answer.code, Some(2));
    assert_eq!(
        answer.stderr,
        format!("hookdoctor error: {REPEATED_FLAG_DISAGREEMENT_WORDING}\n").into_bytes()
    );
}

#[test]
fn test_the_repeating_flags_keep_every_standing_and_a_repeated_check_flag_stands_as_one_check_mode()
{
    // The sessions cell. Two session standings
    // stand both read, the session sources of
    // the report standing in the order given,
    // the append parting standing whole beside
    // the rule.
    let (_guard, dir) = repeated_flag_cell("p5-sessions");
    std::fs::write(dir.join("a.jsonl"), "").expect("the first session writes");
    std::fs::write(dir.join("b.jsonl"), "").expect("the second session writes");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "a.jsonl",
            "--session",
            "b.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = repeated_flag_output(&dir, "out.json");
    assert_eq!(
        repeated_flag_session_sources(&document),
        ["a.jsonl".to_string(), "b.jsonl".to_string()]
    );
    // The labels cell. Two session label
    // standings over two sessions stand as the
    // sources in their order the same way.
    let (_guard, dir) = repeated_flag_cell("p5-labels");
    std::fs::write(dir.join("a.jsonl"), "").expect("the first session writes");
    std::fs::write(dir.join("b.jsonl"), "").expect("the second session writes");
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "a.jsonl",
            "--session",
            "b.jsonl",
            "--session-label",
            "label-one",
            "--session-label",
            "label-two",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = repeated_flag_output(&dir, "out.json");
    assert_eq!(
        repeated_flag_session_sources(&document),
        ["label-one".to_string(), "label-two".to_string()]
    );
    // The check discipline cell. A check flag
    // standing twice beside an output standing
    // refuses as a usage refusal under the
    // check discipline exactly as the output
    // standing refuses once, the repeated check
    // flag standing as the one check mode of
    // its kind and not as two modes.
    let (_guard, dir) = repeated_flag_cell("p5-check-twice");
    repeated_flag_stage(&dir);
    let answer = repeated_flag_run(
        &dir,
        &[
            "--config",
            "good.json",
            "--session",
            "empty.jsonl",
            "--check-report",
            "staged.json",
            "--check-report",
            "staged.json",
            "--output",
            "out.json",
        ],
    );
    assert_eq!(answer.code, Some(2));
    assert!(answer.stderr.starts_with("usage: hookdoctor".as_bytes()));
    assert!(!dir.join("out.json").exists());
}
