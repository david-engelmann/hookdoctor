//! The pins of slice 75, the append flag
//! standings, over synthetic settings and
//! session documents the pins write themselves
//! at the shipped door. AO-2 states the
//! accumulation of the two append flags across
//! the separate and equals forms and AO-3
//! states the reading and the sources in
//! standings order and AO-4 states the pairing
//! of the labels and the count. Every pin
//! stands as a fence on the landed code, this
//! slice moving no production code.

use std::path::{Path, PathBuf};
use std::process::Command;

use hookdoctor::jsonvalue::JsonValue;
use hookdoctor::reader::read_json_document;

/// The synthetic configuration the pins drive
/// the binary over, one command hook under the
/// Read matcher and one under the Write
/// matcher.
const APPEND_FLAG_CONFIG: &str = "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"Read\",\"hooks\":[{\"type\":\"command\",\"command\":\"read-cmd\"}]},{\"matcher\":\"Write\",\"hooks\":[{\"type\":\"command\",\"command\":\"write-cmd\"}]}]}}";

/// The first synthetic session document, one
/// assistant record calling the Read tool.
const APPEND_FLAG_FIRST_SESSION: &str = "{\"type\":\"assistant\",\"timestamp\":\"2026-01-01T09:00:05Z\",\"sessionId\":\"s1\",\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"tool_use\",\"id\":\"c1\",\"name\":\"Read\",\"input\":{}}]}}\n";

/// The second synthetic session document, one
/// assistant record calling the Write tool.
const APPEND_FLAG_SECOND_SESSION: &str = "{\"type\":\"assistant\",\"timestamp\":\"2026-01-01T09:01:05Z\",\"sessionId\":\"s2\",\"message\":{\"role\":\"assistant\",\"content\":[{\"type\":\"tool_use\",\"id\":\"c2\",\"name\":\"Write\",\"input\":{}}]}}\n";

const APPEND_FLAG_COUNT_WORDING: &str = "session labels do not match the session files";

/// A scratch directory that removes itself when
/// it leaves scope, so a panicking assertion
/// leaves no state behind and concurrent test
/// processes never share a path.
struct AppendFlagGuard(PathBuf);

impl AppendFlagGuard {
    fn hold(path: &Path) -> AppendFlagGuard {
        AppendFlagGuard(path.to_path_buf())
    }
}

impl Drop for AppendFlagGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A fresh empty cell directory standing under
/// the scratch root of this process, cleared of
/// any stale standing a panicked run left
/// behind, carrying the synthetic configuration
/// and the two synthetic session documents
/// every cell drives.
fn append_flag_cell(name: &str) -> (AppendFlagGuard, PathBuf) {
    let dir = std::env::temp_dir()
        .join(format!("hookdoctor-ao-standings-{}", std::process::id()))
        .join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("a stale cell directory clears");
    }
    std::fs::create_dir_all(&dir).expect("a cell directory stands");
    std::fs::write(dir.join("settings.json"), APPEND_FLAG_CONFIG)
        .expect("the synthetic configuration writes");
    std::fs::write(dir.join("first.jsonl"), APPEND_FLAG_FIRST_SESSION)
        .expect("the first session writes");
    std::fs::write(dir.join("second.jsonl"), APPEND_FLAG_SECOND_SESSION)
        .expect("the second session writes");
    let guard = AppendFlagGuard::hold(&dir);
    (guard, dir)
}

/// The standing of one invocation of the shipped
/// binary over the arguments given, taken in the
/// directory given.
struct AppendFlagAnswer {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn append_flag_run(dir: &Path, args: &[&str]) -> AppendFlagAnswer {
    let run = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the shipped binary runs");
    AppendFlagAnswer {
        code: run.status.code(),
        stdout: run.stdout,
        stderr: run.stderr,
    }
}

/// The parsed output document standing in the
/// cell directory under the name given.
fn append_flag_output(dir: &Path, name: &str) -> JsonValue {
    let text = std::fs::read_to_string(dir.join(name)).expect("the output document stands");
    read_json_document(&text, "report").expect("the output document parses")
}

/// The session sources the output document
/// carries, in their order.
fn append_flag_session_sources(document: &JsonValue) -> Vec<String> {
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

/// The matched count standing in the evidence
/// of the hook at the place given in the output
/// document.
fn append_flag_hook_matched(document: &JsonValue, place: usize) -> JsonValue {
    document
        .get("hooks")
        .and_then(JsonValue::as_list)
        .expect("the hooks stand as a list")
        .get(place)
        .expect("the hook stands at its place")
        .get("evidence")
        .expect("the hook carries its evidence")
        .get("matched")
        .expect("the evidence carries its matched count")
        .clone()
}

#[test]
fn test_session_standings_taken_in_the_separate_form_and_in_the_equals_form_stand_in_command_line_order_in_the_session_sources(
) {
    // The separate then equals cell. A session
    // standing in the separate form ahead of a
    // session standing in the equals form
    // leaves the session sources in command
    // line order, the equals standing standing
    // behind the separate standing in the one
    // standings list.
    let (_guard, dir) = append_flag_cell("p1-separate-then-equals");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "first.jsonl",
            "--session=second.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = append_flag_output(&dir, "out.json");
    assert_eq!(
        append_flag_session_sources(&document),
        ["first.jsonl".to_string(), "second.jsonl".to_string()]
    );
    // The flipped cell. The equals standing
    // ahead of the separate standing flips the
    // sources whole, the order standing as the
    // order of the words on the line and as no
    // other order.
    let (_guard, dir) = append_flag_cell("p1-equals-then-separate");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session=second.jsonl",
            "--session",
            "first.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = append_flag_output(&dir, "out.json");
    assert_eq!(
        append_flag_session_sources(&document),
        ["second.jsonl".to_string(), "first.jsonl".to_string()]
    );
    // The equals alone cell. Two session
    // standings in the equals form alone
    // accumulate the same way, both sessions
    // standing read and both hooks standing
    // matched at their subjects.
    let (_guard, dir) = append_flag_cell("p1-equals-alone");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session=first.jsonl",
            "--session=second.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = append_flag_output(&dir, "out.json");
    assert_eq!(
        append_flag_session_sources(&document),
        ["first.jsonl".to_string(), "second.jsonl".to_string()]
    );
    assert_eq!(append_flag_hook_matched(&document, 0), JsonValue::Int(1));
    assert_eq!(append_flag_hook_matched(&document, 1), JsonValue::Int(1));
}

#[test]
fn test_session_labels_pair_with_session_files_by_standings_place_across_the_forms_either_standing_was_taken_in(
) {
    // The labels across forms cell. Session
    // files taken in the separate form and the
    // equals form pair with labels taken in
    // the equals form and the separate form by
    // standings place, the first label standing
    // with the first file whatever form either
    // standing was taken in.
    let (_guard, dir) = append_flag_cell("p2-labels-across-forms");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "first.jsonl",
            "--session=second.jsonl",
            "--session-label=label-one",
            "--session-label",
            "label-two",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = append_flag_output(&dir, "out.json");
    assert_eq!(
        append_flag_session_sources(&document),
        ["label-one".to_string(), "label-two".to_string()]
    );
    // The flipped files cell. The session files
    // standing flipped in mixed forms carry
    // their labels by place the same way, the
    // label standing first pairing with the
    // file standing first.
    let (_guard, dir) = append_flag_cell("p2-flipped-files");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session=second.jsonl",
            "--session",
            "first.jsonl",
            "--session-label=label-two",
            "--session-label",
            "label-one",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = append_flag_output(&dir, "out.json");
    assert_eq!(
        append_flag_session_sources(&document),
        ["label-two".to_string(), "label-one".to_string()]
    );
    // The shortened spelling cell. A label
    // taken under the shortened spelling that
    // names the session label flag alone pairs
    // at its standings place beside a label
    // taken in the equals form.
    let (_guard, dir) = append_flag_cell("p2-shortened-label");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "first.jsonl",
            "--session",
            "second.jsonl",
            "--session-l",
            "label-one",
            "--session-label=label-two",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = append_flag_output(&dir, "out.json");
    assert_eq!(
        append_flag_session_sources(&document),
        ["label-one".to_string(), "label-two".to_string()]
    );
}

#[test]
fn test_the_session_label_count_stands_counted_over_the_standings_whole_across_every_form() {
    // The equals label short cell. One label
    // standing in the equals form against two
    // session standings in the separate form
    // refuses under the standing count wording,
    // the equals standing standing counted in
    // the count, and nothing stands written.
    let (_guard, dir) = append_flag_cell("p3-equals-label-short");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "first.jsonl",
            "--session",
            "second.jsonl",
            "--session-label=label-one",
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
        format!("hookdoctor error: {APPEND_FLAG_COUNT_WORDING}\n").into_bytes()
    );
    assert!(!dir.join("out.json").exists());
    assert!(!dir.join("report.md").exists());
    // The mixed counts match cell. Two labels
    // in mixed forms against two session
    // standings in mixed forms stand whole,
    // the count standing counted over the
    // standings whole across every form.
    let (_guard, dir) = append_flag_cell("p3-mixed-counts-match");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "first.jsonl",
            "--session=second.jsonl",
            "--session-label=label-one",
            "--session-label",
            "label-two",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    assert!(dir.join("out.json").exists());
    assert!(dir.join("report.md").exists());
    // The separate label short cell. One label
    // standing in the separate form against
    // two session standings in the equals form
    // refuses the same way, the refusal
    // standing on the standings whole and not
    // on any one form of them.
    let (_guard, dir) = append_flag_cell("p3-separate-label-short");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session=first.jsonl",
            "--session=second.jsonl",
            "--session-label",
            "label-one",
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
        format!("hookdoctor error: {APPEND_FLAG_COUNT_WORDING}\n").into_bytes()
    );
    assert!(!dir.join("out.json").exists());
    assert!(!dir.join("report.md").exists());
}

#[test]
fn test_interleaved_session_and_label_words_keep_their_independent_orders_and_a_third_standing_stands_last_across_forms(
) {
    // The interleaved cell. Session words and
    // session label words standing interleaved
    // on the line keep their independent
    // orders, the session standings standing in
    // their own order and the label standings
    // in theirs, an equals session standing
    // among them moving neither order.
    let (_guard, dir) = append_flag_cell("p4-interleaved");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "first.jsonl",
            "--session-label",
            "label-one",
            "--session=second.jsonl",
            "--session-label",
            "label-two",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = append_flag_output(&dir, "out.json");
    assert_eq!(
        append_flag_session_sources(&document),
        ["label-one".to_string(), "label-two".to_string()]
    );
    // The third standing cell. Three session
    // standings in mixed forms stand in command
    // line order in the sources, the third
    // standing standing last across the forms.
    let (_guard, dir) = append_flag_cell("p4-third-standing");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "second.jsonl",
            "--session=first.jsonl",
            "--session",
            "second.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = append_flag_output(&dir, "out.json");
    assert_eq!(
        append_flag_session_sources(&document),
        [
            "second.jsonl".to_string(),
            "first.jsonl".to_string(),
            "second.jsonl".to_string()
        ]
    );
}

#[test]
fn test_at_the_door_a_mixed_form_call_writes_its_session_sources_in_token_order_in_the_report_and_in_the_markdown(
) {
    // The report cell. A mixed form call at
    // the shipped door writes its output
    // document with the session sources in
    // token order, the equals standing ahead
    // of the separate standing in the sources
    // as on the line.
    let (_guard, dir) = append_flag_cell("p5-report-order");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session=second.jsonl",
            "--session",
            "first.jsonl",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let document = append_flag_output(&dir, "out.json");
    assert_eq!(
        append_flag_session_sources(&document),
        ["second.jsonl".to_string(), "first.jsonl".to_string()]
    );
    // The markdown cell. The same standings at
    // the door print in the markdown in that
    // same order, the labelled sources standing
    // in token order on the sources line.
    let (_guard, dir) = append_flag_cell("p5-markdown-order");
    let answer = append_flag_run(
        &dir,
        &[
            "--config",
            "settings.json",
            "--session",
            "second.jsonl",
            "--session",
            "first.jsonl",
            "--session-label",
            "label-two",
            "--session-label",
            "label-one",
            "--output",
            "out.json",
            "--report",
            "report.md",
        ],
    );
    assert_eq!(answer.code, Some(0));
    let text = std::fs::read_to_string(dir.join("report.md")).expect("the report document stands");
    assert!(text.contains("Session sources label-two, label-one"));
}
