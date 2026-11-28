//! The pins of slice 63, the repeated naming
//! standings of a stop record, over settings
//! and session texts the pins build in code
//! and hand to the examination through its
//! own readings. IN-12 states the commands
//! of a stop record and UR-2 and UR-3 state
//! its unconfigured list and EX-3 and EX-4
//! state its counting, and the pins below
//! state the grain at which those words read
//! where a naming repeats inside one record,
//! the list standing at the naming grain and
//! the counting standing at the record grain.
//! Every pin stands as a fence on the landed
//! code, this slice moving no production code.

use hookdoctor::examine::{build_evidence, build_report, validate_evidence, validate_report};
use hookdoctor::ingest::{parse_config, parse_session_text, HookConfig, TraceRecord};
use hookdoctor::jsonvalue::JsonValue;
use hookdoctor::report::render_markdown;

fn info(command: &str) -> String {
    format!("{{\"command\":\"{command}\"}}")
}

fn stop_line(
    timestamp: &str,
    infos: &[String],
    prevented: bool,
    has_output: bool,
    count: Option<i64>,
) -> String {
    let count_field = match count {
        Some(value) => format!(",\"hookCount\":{value}"),
        None => String::new(),
    };
    format!(
        "{{\"type\":\"system\",\"subtype\":\"stop_hook_summary\",\"timestamp\":\"{timestamp}\",\"sessionId\":\"s1\"{count_field},\"hookInfos\":[{}],\"hookErrors\":[],\"preventedContinuation\":{prevented},\"hasOutput\":{has_output}}}",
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

fn runs(report: &JsonValue) -> Vec<JsonValue> {
    match report.get("unconfigured_runs") {
        Some(JsonValue::List(items)) => items.clone(),
        _ => Vec::new(),
    }
}

fn entry_of<'a>(report: &'a JsonValue, id: &str) -> &'a JsonValue {
    let entries = report
        .get("hooks")
        .and_then(JsonValue::as_list)
        .expect("the hooks stand");
    entries
        .iter()
        .find(|entry| entry.get("id").and_then(JsonValue::as_text) == Some(id))
        .expect("the entry stands")
}

#[test]
fn test_a_stop_record_naming_an_unconfigured_command_twice_stands_two_entries_identical_whole_and_a_third_naming_stands_a_third(
) {
    // One record naming alpha and beta and alpha stands
    // three entries in naming order at the naming grain,
    // the two alpha entries standing identical in every
    // field the entry carries.
    let line = stop_line(
        "2026-01-01T00:00:05Z",
        &[info("alpha.sh"), info("beta.sh"), info("alpha.sh")],
        false,
        false,
        None,
    );
    let built = report(&[], &read(&[line]));
    let list = runs(&built);
    assert_eq!(list.len(), 3);
    let commands: Vec<Option<&str>> = list
        .iter()
        .map(|entry| entry.get("command").and_then(JsonValue::as_text))
        .collect();
    assert_eq!(
        commands,
        vec![Some("alpha.sh"), Some("beta.sh"), Some("alpha.sh")]
    );
    assert_eq!(
        list[0], list[2],
        "the repeated entries stand identical whole"
    );
    let first = &list[0];
    assert_eq!(first.get("event"), Some(&JsonValue::text("Stop")));
    assert_eq!(first.get("kind"), Some(&JsonValue::text("stop")));
    assert_eq!(first.get("name"), Some(&JsonValue::Null));
    assert_eq!(
        first.get("timestamp"),
        Some(&JsonValue::text("2026-01-01T00:00:05Z"))
    );
    assert_eq!(first.get("source"), Some(&JsonValue::text("session.jsonl")));
    assert_eq!(first.get("line"), Some(&JsonValue::Int(1)));
    // One record naming alpha three times stands three
    // entries, no naming of the record collapsing at the
    // list however many times it stands in the summary.
    let line = stop_line(
        "2026-01-01T00:00:05Z",
        &[info("alpha.sh"), info("alpha.sh"), info("alpha.sh")],
        false,
        false,
        None,
    );
    let built = report(&[], &read(&[line]));
    let list = runs(&built);
    assert_eq!(list.len(), 3);
    assert!(list.iter().all(|entry| entry == &list[0]));
}

#[test]
fn test_a_configured_stop_command_named_twice_in_one_record_counts_once_and_in_two_records_counts_twice(
) {
    // A configured command named twice in one record
    // counts that record once at the record grain,
    // matched once and ran once with its denial counted
    // once, while the unconfigured command named twice
    // beside it stands two entries at the naming grain.
    let configured = hooks(&["guard.sh"]);
    let line = stop_line(
        "2026-01-01T00:00:05Z",
        &[
            info("guard.sh"),
            info("rogue.sh"),
            info("guard.sh"),
            info("rogue.sh"),
        ],
        true,
        false,
        None,
    );
    let built = report(&configured, &read(&[line]));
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
    assert_eq!(list.len(), 2);
    assert_eq!(list[0], list[1]);
    // Two records naming the configured command once
    // each count two subjects at the same grain, matched
    // two and ran two with the denial counted twice, the
    // parting standing between the records and not
    // inside either one of them.
    let first = stop_line(
        "2026-01-01T00:00:05Z",
        &[info("guard.sh")],
        true,
        false,
        None,
    );
    let second = stop_line(
        "2026-01-01T00:00:06Z",
        &[info("guard.sh")],
        true,
        false,
        None,
    );
    let built = report(&configured, &read(&[first, second]));
    let entry = entry_of(&built, "Stop:0:0");
    let evidence = entry.get("evidence").expect("the evidence stands");
    assert_eq!(evidence.get("matched"), Some(&JsonValue::Int(2)));
    assert_eq!(evidence.get("ran"), Some(&JsonValue::Int(2)));
    let effects = evidence.get("effects").expect("the effects stand");
    assert_eq!(effects.get("denial"), Some(&JsonValue::Int(2)));
    assert!(built.get("unconfigured_runs").is_none());
}

#[test]
fn test_repeated_namings_stand_across_records_in_trace_order_and_print_one_markdown_line_each_and_stand_nowhere_outside_the_window(
) {
    // Two records naming alpha once and twice stand
    // three entries in the order the records stand in
    // the traces, at their records their lines, and the
    // markdown prints one line for each entry.
    let first = stop_line(
        "2026-01-01T00:00:05Z",
        &[info("alpha.sh")],
        false,
        false,
        None,
    );
    let second = stop_line(
        "2026-01-01T00:00:06Z",
        &[info("alpha.sh"), info("alpha.sh")],
        false,
        false,
        None,
    );
    let records = read(&[first, second]);
    let built = report(&[], &records);
    let list = runs(&built);
    assert_eq!(list.len(), 3);
    let lines: Vec<Option<&JsonValue>> = list.iter().map(|entry| entry.get("line")).collect();
    assert_eq!(
        lines,
        vec![
            Some(&JsonValue::Int(1)),
            Some(&JsonValue::Int(2)),
            Some(&JsonValue::Int(2))
        ]
    );
    let markdown = render_markdown(&built);
    let line_one = "- alpha.sh ran at Stop in session.jsonl on line 1.";
    let line_two = "- alpha.sh ran at Stop in session.jsonl on line 2.";
    assert_eq!(markdown.matches(line_one).count(), 1, "{markdown}");
    assert_eq!(markdown.matches(line_two).count(), 2, "{markdown}");
    // The window control. The repeated record standing
    // before the window start stands nowhere in the
    // list, its namings carrying no member, while the
    // record inside the window stands its one entry.
    let early = stop_line(
        "2026-01-01T00:00:05Z",
        &[info("alpha.sh"), info("alpha.sh")],
        false,
        false,
        None,
    );
    let late = stop_line(
        "2026-01-01T00:06:00Z",
        &[info("alpha.sh")],
        false,
        false,
        None,
    );
    let records = read(&[early, late]);
    let windowed = build_report(
        &[],
        &records,
        "settings.json",
        &["session.jsonl".to_string()],
        Some("2026-01-01T00:05:30Z"),
        None,
    )
    .expect("the report builds");
    let list = runs(&windowed);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].get("line"), Some(&JsonValue::Int(2)));
}

#[test]
fn test_a_supplied_report_carrying_a_repeated_entry_once_refuses_the_report_validation() {
    // A supplied report carrying the repeated entry
    // once where the rebuilt list carries it twice
    // refuses the validation as a disagreement in the
    // standing words, the whole report standing as the
    // positive control inside the same pin.
    let line = stop_line(
        "2026-01-01T00:00:05Z",
        &[info("alpha.sh"), info("alpha.sh")],
        false,
        false,
        None,
    );
    let records = read(&[line]);
    let genuine = report(&[], &records);
    assert_eq!(runs(&genuine).len(), 2);
    let whole = validate_report(
        &genuine,
        &[],
        &records,
        "settings.json",
        &["session.jsonl".to_string()],
        None,
        None,
    );
    assert_eq!(whole, Ok(true), "the whole report validates");
    let pairs = genuine
        .as_object()
        .expect("the report stands as an object")
        .clone();
    let kept = runs(&genuine)[0].clone();
    let supplied = JsonValue::object(
        pairs
            .iter()
            .map(|(key, value)| {
                if key == "unconfigured_runs" {
                    (key.as_str(), JsonValue::List(vec![kept.clone()]))
                } else {
                    (key.as_str(), value.clone())
                }
            })
            .collect(),
    );
    let refused = validate_report(
        &supplied,
        &[],
        &records,
        "settings.json",
        &["session.jsonl".to_string()],
        None,
        None,
    );
    let error = refused.expect_err("the once carried list refuses the validation");
    assert_eq!(error.message(), "the report disagrees with the examination");
    // The evidence cell. The evidence document carries
    // no part of the list and no verdict of it moves
    // at any repetition, the evidence of a repeated
    // naming trace standing identical whole to the
    // evidence of its single naming twin at the
    // evidence door, with both documents validating.
    let configured = hooks(&["guard.sh"]);
    let repeated = read(&[stop_line(
        "2026-01-01T00:00:05Z",
        &[
            info("guard.sh"),
            info("rogue.sh"),
            info("guard.sh"),
            info("rogue.sh"),
        ],
        true,
        false,
        None,
    )]);
    let single = read(&[stop_line(
        "2026-01-01T00:00:05Z",
        &[info("guard.sh"), info("rogue.sh")],
        true,
        false,
        None,
    )]);
    assert_ne!(report(&configured, &repeated), report(&configured, &single));
    let evidence_repeated =
        build_evidence(&configured, &repeated, None, None).expect("the evidence builds");
    let evidence_single =
        build_evidence(&configured, &single, None, None).expect("the evidence builds");
    assert_eq!(
        evidence_repeated, evidence_single,
        "the evidence document stands identical between the repeated and the single naming"
    );
    let whole_repeated = validate_evidence(&evidence_repeated, &configured, &repeated, None, None);
    assert_eq!(
        whole_repeated,
        Ok(true),
        "the evidence of the repeated trace validates"
    );
    let whole_single = validate_evidence(&evidence_single, &configured, &single, None, None);
    assert_eq!(
        whole_single,
        Ok(true),
        "the evidence of the single trace validates"
    );
}

#[test]
fn test_the_session_reading_takes_a_repeated_naming_whole_and_an_entry_carrying_no_text_command_names_no_command_and_the_summary_count_field_stands_unread(
) {
    // The reading cell. The ingester takes one record
    // its commands as alpha and beta and alpha whole at
    // the reading itself, collapsing no naming and
    // sorting none at the seat IN-12 states.
    let line = stop_line(
        "2026-01-01T00:00:05Z",
        &[info("alpha.sh"), info("beta.sh"), info("alpha.sh")],
        false,
        false,
        None,
    );
    let records = read(&[line]);
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, "stop");
    assert_eq!(
        records[0].commands,
        vec![
            "alpha.sh".to_string(),
            "beta.sh".to_string(),
            "alpha.sh".to_string()
        ]
    );
    // The no text command cell. The entries of a summary
    // list carrying no text command name no command,
    // a bare word and a number command and an object
    // carrying no command standing passed over, while
    // the namings around them stand whole at two entries.
    let mixed = "{\"type\":\"system\",\"subtype\":\"stop_hook_summary\",\"timestamp\":\"2026-01-01T00:00:05Z\",\"sessionId\":\"s1\",\"hookInfos\":[{\"command\":\"alpha.sh\"},\"loose\",{\"command\":3},{\"other\":1},{\"command\":\"beta.sh\"}],\"hookErrors\":[],\"preventedContinuation\":false,\"hasOutput\":false}".to_string();
    let records = read(&[mixed]);
    assert_eq!(
        records[0].commands,
        vec!["alpha.sh".to_string(), "beta.sh".to_string()]
    );
    let built = report(&[], &records);
    assert_eq!(runs(&built).len(), 2);
    // The count field rider cell. The summary its own
    // count of its list stands unread at this seat as at
    // every seat, a count of one over two namings
    // standing two entries and a count of three over
    // one naming standing one entry, the disagreement
    // moving nothing in either direction.
    let low = stop_line(
        "2026-01-01T00:00:05Z",
        &[info("alpha.sh"), info("alpha.sh")],
        false,
        false,
        Some(1),
    );
    let built = report(&[], &read(&[low]));
    assert_eq!(runs(&built).len(), 2);
    let high = stop_line(
        "2026-01-01T00:00:05Z",
        &[info("alpha.sh")],
        false,
        false,
        Some(3),
    );
    let built = report(&[], &read(&[high]));
    assert_eq!(runs(&built).len(), 1);
}
