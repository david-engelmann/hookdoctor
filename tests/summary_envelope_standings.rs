//! The pins of slice 64, the summary envelope
//! standings, over session texts the pins build
//! in code and hand to the examination through
//! its own readings, and over synthetic session
//! files the door pin writes itself. IN-12
//! states the commands of a stop record and
//! RN-2 states the summary count field standing
//! unread at the taking as at every seat, and no
//! sentence states the error list of the summary
//! at any seat or parts the count field its
//! standing seat by seat, and the pins below
//! state the standings
//! of the two envelope fields whole, the error
//! list standing unread at every seat whatever
//! it carries and however it stands and the
//! count field standing unread at every seat
//! in its general standing, neither field
//! carrying anything into any document the
//! tool builds or any validation it runs.
//! Every pin stands as a fence on the landed
//! code, this slice moving no production code.

use std::path::{Path, PathBuf};
use std::process::Command;

use hookdoctor::examine::{build_evidence, build_report, validate_evidence, validate_report};
use hookdoctor::ingest::{parse_config, parse_session_text, HookConfig, TraceRecord};
use hookdoctor::jsonvalue::JsonValue;
use hookdoctor::render::render_json;
use hookdoctor::report::render_markdown;

fn info(command: &str) -> String {
    format!("{{\"command\":\"{command}\"}}")
}

fn stop_line(
    timestamp: &str,
    infos: &[String],
    prevented: bool,
    has_output: bool,
    envelope: &str,
) -> String {
    format!(
        "{{\"type\":\"system\",\"subtype\":\"stop_hook_summary\",\"timestamp\":\"{timestamp}\",\"sessionId\":\"s1\",\"hookInfos\":[{}],\"preventedContinuation\":{prevented},\"hasOutput\":{has_output}{envelope}}}",
        infos.join(",")
    )
}

fn read(lines: &[String]) -> Vec<TraceRecord> {
    parse_session_text(&lines.join("\n"), 0).expect("the session reads")
}

fn hooks(commands: &[&str]) -> Vec<HookConfig> {
    let entries: Vec<String> = commands
        .iter()
        .map(|command| format!("{{\"type\":\"command\",\"command\":\"{command}\"}}"))
        .collect();
    let text = format!(
        "{{\"hooks\":{{\"Stop\":[{{\"hooks\":[{}]}}]}}}}",
        entries.join(",")
    );
    let parsed = hookdoctor::jsonvalue::parse_json(&text).expect("the settings parse");
    parse_config(&parsed).expect("the configuration reads")
}

fn report(configured: &[HookConfig], records: &[TraceRecord]) -> JsonValue {
    build_report(
        configured,
        records,
        "settings.json",
        &["session.jsonl".to_string()],
        None,
        None,
    )
    .expect("the report builds")
}

fn outputs(configured: &[HookConfig], lines: &[String]) -> (String, String, String) {
    let records = read(lines);
    let built = report(configured, &records);
    let evidence = build_evidence(configured, &records, None, None).expect("the evidence builds");
    let report_valid = validate_report(
        &built,
        configured,
        &records,
        "settings.json",
        &["session.jsonl".to_string()],
        None,
        None,
    );
    assert_eq!(report_valid, Ok(true), "the report validation stands whole");
    let evidence_valid = validate_evidence(&evidence, configured, &records, None, None);
    assert_eq!(
        evidence_valid,
        Ok(true),
        "the evidence validation stands whole"
    );
    (
        render_json(&built),
        render_json(&evidence),
        render_markdown(&built),
    )
}

fn runs(document: &JsonValue) -> Vec<JsonValue> {
    match document.get("unconfigured_runs") {
        Some(JsonValue::List(items)) => items.clone(),
        _ => Vec::new(),
    }
}

fn entry_of<'a>(document: &'a JsonValue, id: &str) -> &'a JsonValue {
    let entries = document
        .get("hooks")
        .and_then(JsonValue::as_list)
        .expect("the hooks stand");
    entries
        .iter()
        .find(|entry| entry.get("id").and_then(JsonValue::as_text) == Some(id))
        .expect("the entry stands")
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

/// The standing of one full call of the door over a
/// session document the suite writes itself.
struct DoorRun {
    _dir: ScratchDir,
    output: PathBuf,
    report: PathBuf,
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn run_door(name: &str, settings: &str, session: &str) -> DoorRun {
    let dir = std::env::temp_dir()
        .join(format!("hookdoctor-se-standings-{}", std::process::id()))
        .join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("a stale cell directory clears");
    }
    std::fs::create_dir_all(&dir).expect("a cell directory stands");
    let settings_path = dir.join("settings.json");
    let session_path = dir.join("session.jsonl");
    std::fs::write(&settings_path, settings).expect("the settings document writes");
    std::fs::write(&session_path, session).expect("the session document writes");
    let output = dir.join("output.json");
    let report_path = dir.join("report.md");
    let run = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .arg("--config")
        .arg(&settings_path)
        .arg("--session")
        .arg(&session_path)
        .arg("--output")
        .arg(&output)
        .arg("--report")
        .arg(&report_path)
        .output()
        .expect("the shipped binary runs");
    DoorRun {
        _dir: ScratchDir::hold(&dir),
        output,
        report: report_path,
        code: run.status.code(),
        stdout: run.stdout,
        stderr: run.stderr,
    }
}

#[test]
fn test_a_stop_summary_error_list_populated_with_texts_naming_a_configured_and_an_unconfigured_command_moves_nothing_at_any_output(
) {
    // The populated cell. A stop record whose error
    // list names the configured command of its event
    // and an unconfigured command beside it stands in
    // its report and its evidence and its markdown
    // byte for byte as its empty list twin, the naming
    // in the list creating no run at any seat.
    let configured = hooks(&["alpha"]);
    let infos = [info("alpha"), info("beta")];
    let populated = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[\"alpha\",\"beta\"],\"hookCount\":2",
    );
    let twin = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[],\"hookCount\":2",
    );
    assert_eq!(
        outputs(&configured, &[populated]),
        outputs(&configured, &[twin])
    );
    // The counting cell. The same envelope naming the
    // unconfigured command twice over leaves the
    // configured hook counting matched one and ran one
    // and denial one, and the unconfigured list stands
    // at the namings of the summary list alone, one
    // entry naming the unconfigured command.
    let populated = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[\"beta\",\"beta\"],\"hookCount\":2",
    );
    let records = read(&[populated]);
    let built = report(&configured, &records);
    let entry = entry_of(&built, "Stop:0:0");
    assert_eq!(entry.get("class"), Some(&JsonValue::text("firing")));
    let evidence = entry.get("evidence").expect("the evidence stands");
    assert_eq!(evidence.get("matched"), Some(&JsonValue::Int(1)));
    assert_eq!(evidence.get("ran"), Some(&JsonValue::Int(1)));
    let effects = evidence.get("effects").expect("the effects stand");
    assert_eq!(effects.get("denial"), Some(&JsonValue::Int(1)));
    assert_eq!(effects.get("modification"), Some(&JsonValue::Int(0)));
    assert_eq!(effects.get("consumed_output"), Some(&JsonValue::Int(0)));
    let list = runs(&built);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].get("command"), Some(&JsonValue::text("beta")));
}

#[test]
fn test_the_error_list_standing_in_another_kind_and_its_entries_standing_in_other_kinds_build_whole_and_move_nothing(
) {
    // The text cell. The field standing as a text
    // builds whole with no refusal and every answer
    // stands as the empty list twin.
    let configured = hooks(&["alpha"]);
    let infos = [info("alpha"), info("beta")];
    let twin = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[],\"hookCount\":2",
    );
    let standing = outputs(&configured, &[twin]);
    let as_text = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":\"boom\",\"hookCount\":2",
    );
    assert_eq!(outputs(&configured, &[as_text]), standing);
    // The object and number and null cell. The field
    // standing in each of those kinds builds whole
    // beside the text, no standing of the field
    // refusing the line or moving any answer.
    for envelope in [
        ",\"hookErrors\":{\"alpha\":\"failed\"},\"hookCount\":2",
        ",\"hookErrors\":3,\"hookCount\":2",
        ",\"hookErrors\":null,\"hookCount\":2",
    ] {
        let line = stop_line("2026-01-01T00:00:05Z", &infos, true, false, envelope);
        assert_eq!(outputs(&configured, &[line]), standing, "{envelope}");
    }
    // The entries cell. A list carrying an object
    // entry and a number entry and a null entry
    // builds whole, the object entry carrying a text
    // command naming no command at any seat.
    let entries = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[{\"command\":\"beta\"},7,null],\"hookCount\":2",
    );
    assert_eq!(outputs(&configured, &[entries]), standing);
}

#[test]
fn test_the_summary_count_field_disagreeing_in_either_direction_moves_nothing_at_the_report_and_the_evidence_and_the_validations(
) {
    // The below cell. A count of zero over two
    // namings leaves the namings of the list whole in
    // every answer, the outputs standing as the
    // agreeing twin and both validations standing
    // whole inside the outputs at every cell.
    let configured = hooks(&["alpha"]);
    let infos = [info("alpha"), info("beta")];
    let agreeing = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[],\"hookCount\":2",
    );
    let standing = outputs(&configured, &[agreeing]);
    let below = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[],\"hookCount\":0",
    );
    assert_eq!(outputs(&configured, &[below]), standing);
    // The above cell. A count standing above the
    // namings pads nothing and moves nothing, the
    // list standing at its two namings whole.
    let above = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[],\"hookCount\":5",
    );
    assert_eq!(outputs(&configured, &[above]), standing);
    // The kind cell. A count standing as a text
    // truncates nothing and pads nothing, the field
    // standing unread in another kind as in its own.
    let as_text = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[],\"hookCount\":\"two\"",
    );
    assert_eq!(outputs(&configured, &[as_text]), standing);
}

#[test]
fn test_a_report_built_over_a_populated_envelope_validates_whole_and_carries_no_field_naming_either_envelope_field(
) {
    // The validation cell. The populated and
    // disagreeing envelope together, its error list
    // naming both commands of the summary and its
    // count standing at zero over the two namings,
    // validates whole at the report validation and
    // at the evidence validation.
    let configured = hooks(&["alpha"]);
    let infos = [info("alpha"), info("beta")];
    let populated = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[\"alpha\",\"beta\"],\"hookCount\":0",
    );
    let records = read(&[populated]);
    let built = report(&configured, &records);
    let evidence = build_evidence(&configured, &records, None, None).expect("the evidence builds");
    let report_valid = validate_report(
        &built,
        &configured,
        &records,
        "settings.json",
        &["session.jsonl".to_string()],
        None,
        None,
    );
    assert_eq!(report_valid, Ok(true), "the whole report validates");
    let evidence_valid = validate_evidence(&evidence, &configured, &records, None, None);
    assert_eq!(evidence_valid, Ok(true), "the whole evidence validates");
    // The naming cell. The bytes of both documents
    // carry neither field name anywhere, and both
    // documents stand byte for byte as the documents
    // of the empty and agreeing twin, the envelope
    // standing in no answer the tool gives.
    let twin = stop_line(
        "2026-01-01T00:00:05Z",
        &infos,
        true,
        false,
        ",\"hookErrors\":[],\"hookCount\":2",
    );
    let twin_records = read(&[twin]);
    let twin_built = report(&configured, &twin_records);
    let twin_evidence =
        build_evidence(&configured, &twin_records, None, None).expect("the evidence builds");
    let document = render_json(&built);
    let evidence_document = render_json(&evidence);
    assert!(!document.contains("hookErrors"), "{document}");
    assert!(!document.contains("hookCount"), "{document}");
    assert!(
        !evidence_document.contains("hookErrors"),
        "{evidence_document}"
    );
    assert!(
        !evidence_document.contains("hookCount"),
        "{evidence_document}"
    );
    let markdown = render_markdown(&built);
    assert!(!markdown.contains("hookErrors"), "{markdown}");
    assert!(!markdown.contains("hookCount"), "{markdown}");
    assert_eq!(document, render_json(&twin_built));
    assert_eq!(evidence_document, render_json(&twin_evidence));
}

#[test]
fn test_at_the_door_a_session_file_carrying_a_populated_error_list_and_a_disagreeing_count_writes_both_outputs_standing_identical_to_its_empty_twin(
) {
    // The door cell. A session file whose one stop
    // summary names the configured command alone in
    // its list and carries a populated error list
    // naming a failure of that command and a failure
    // of an unconfigured command beside it, with its
    // count standing at zero over the one naming,
    // runs at exit zero in silence and writes its
    // report and its markdown byte for byte as the
    // twin run over the emptied and agreeing
    // envelope.
    let settings =
        "{\"hooks\":{\"Stop\":[{\"hooks\":[{\"type\":\"command\",\"command\":\"alpha\"}]}]}}";
    let populated = "{\"type\":\"system\",\"subtype\":\"stop_hook_summary\",\"timestamp\":\"2026-01-01T00:00:05Z\",\"sessionId\":\"s1\",\"hookInfos\":[{\"command\":\"alpha\"}],\"preventedContinuation\":true,\"hasOutput\":false,\"hookErrors\":[\"alpha failed\",\"beta exploded\"],\"hookCount\":0}\n";
    let emptied = "{\"type\":\"system\",\"subtype\":\"stop_hook_summary\",\"timestamp\":\"2026-01-01T00:00:05Z\",\"sessionId\":\"s1\",\"hookInfos\":[{\"command\":\"alpha\"}],\"preventedContinuation\":true,\"hasOutput\":false,\"hookErrors\":[],\"hookCount\":1}\n";
    let first = run_door("populated", settings, populated);
    let second = run_door("emptied", settings, emptied);
    assert_eq!(first.code, Some(0));
    assert_eq!(second.code, Some(0));
    assert!(first.stdout.is_empty(), "the door stands silent");
    assert!(first.stderr.is_empty(), "the door stands silent");
    assert!(second.stdout.is_empty(), "the door stands silent");
    assert!(second.stderr.is_empty(), "the door stands silent");
    let first_output = std::fs::read(&first.output).expect("the report document stands");
    let second_output = std::fs::read(&second.output).expect("the report document stands");
    assert_eq!(first_output, second_output);
    let first_report = std::fs::read(&first.report).expect("the markdown stands");
    let second_report = std::fs::read(&second.report).expect("the markdown stands");
    assert_eq!(first_report, second_report);
}
