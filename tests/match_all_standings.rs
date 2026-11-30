//! The pins of slice 72, the match-all matcher
//! standings, over documents and hooks and
//! records the pins build in code and hand to
//! the library door directly. MA-2 states the
//! match-all standing at the matcher reading,
//! the empty matcher and the star matcher each
//! matching every tool name ahead of the plain
//! reading and the pattern reading, and MA-3
//! states the parting of the two forms at
//! ingestion, the empty text admitted and the
//! star refused in the matcher validity
//! wording, and MA-4 states their seats in the
//! near miss reading. Every pin stands as a
//! fence on the landed code, this slice moving
//! no production code.

use hookdoctor::examine::examine_hooks;
use hookdoctor::ingest::{parse_config, HookConfig, TraceRecord};
use hookdoctor::jsonvalue::JsonValue;

const MATCH_ALL_WORDING: &str = "a matcher is not a valid pattern";

fn match_all_record(kind: &str, line: i64) -> TraceRecord {
    TraceRecord {
        kind: kind.to_string(),
        timestamp: Some("2026-01-01T00:00:00Z".to_string()),
        session: Some("sess".to_string()),
        file_index: 0,
        line,
        tool_name: None,
        call_id: None,
        is_error: false,
        text: String::new(),
        hook_name: None,
        hook_event: None,
        command: None,
        content: String::new(),
        stdout: String::new(),
        exit_code: None,
        attachment_type: None,
        commands: Vec::new(),
        prevented_continuation: false,
        has_output: false,
    }
}

fn match_all_hook(event: &str, matcher: Option<&str>, command: &str, slot: i64) -> HookConfig {
    HookConfig {
        id: format!("{event}:{slot}:0"),
        event: event.to_string(),
        matcher: matcher.map(str::to_string),
        hook_type: "command".to_string(),
        command: command.to_string(),
    }
}

fn match_all_call(tool: &str, id: &str, line: i64) -> TraceRecord {
    let mut built = match_all_record("tool_call", line);
    built.tool_name = Some(tool.to_string());
    built.call_id = Some(id.to_string());
    built
}

fn match_all_outcome(id: &str, line: i64) -> TraceRecord {
    let mut built = match_all_record("tool_outcome", line);
    built.call_id = Some(id.to_string());
    built
}

fn match_all_run(event: &str, command: &str, line: i64) -> TraceRecord {
    let mut built = match_all_record("hook_run", line);
    built.hook_event = Some(event.to_string());
    built.command = Some(command.to_string());
    built
}

fn match_all_document(event: &str, matcher: &str, command: &str) -> JsonValue {
    JsonValue::object(vec![(
        "hooks",
        JsonValue::object(vec![(
            event,
            JsonValue::List(vec![JsonValue::object(vec![
                ("matcher", JsonValue::text(matcher)),
                (
                    "hooks",
                    JsonValue::List(vec![JsonValue::object(vec![
                        ("type", JsonValue::text("command")),
                        ("command", JsonValue::text(command)),
                    ])]),
                ),
            ])]),
        )]),
    )])
}

fn match_all_class_of(entries: &[JsonValue], id: &str) -> String {
    let found = entries
        .iter()
        .find(|e| e.get("id").and_then(JsonValue::as_text) == Some(id))
        .expect("entry stands");
    found
        .get("class")
        .and_then(JsonValue::as_text)
        .expect("class stands")
        .to_string()
}

fn match_all_matched_of(entries: &[JsonValue], id: &str) -> i64 {
    let found = entries
        .iter()
        .find(|e| e.get("id").and_then(JsonValue::as_text) == Some(id))
        .expect("entry stands");
    let evidence = found.get("evidence").expect("the evidence stands");
    match evidence.get("matched") {
        Some(JsonValue::Int(value)) => *value,
        _ => panic!("the matched standing stands"),
    }
}

fn match_all_ran_of(entries: &[JsonValue], id: &str) -> i64 {
    let found = entries
        .iter()
        .find(|e| e.get("id").and_then(JsonValue::as_text) == Some(id))
        .expect("entry stands");
    let evidence = found.get("evidence").expect("the evidence stands");
    match evidence.get("ran") {
        Some(JsonValue::Int(value)) => *value,
        _ => panic!("the ran standing stands"),
    }
}

fn match_all_paired_calls() -> Vec<TraceRecord> {
    vec![
        match_all_call("Bash", "c1", 1),
        match_all_outcome("c1", 2),
        match_all_call("Read", "c2", 3),
        match_all_outcome("c2", 4),
        match_all_call("mcp.tool-x", "c3", 5),
        match_all_outcome("c3", 6),
        match_all_call("X", "c4", 7),
        match_all_outcome("c4", 8),
    ]
}

#[test]
fn test_the_star_matcher_stands_refused_at_ingestion_at_both_events_while_the_empty_matcher_stands_admitted(
) {
    // The star at PreToolUse refuses at ingestion in
    // the exact validity wording, the star standing
    // as a quantifier with no atom ahead of it.
    let document = match_all_document("PreToolUse", "*", "guard.sh");
    let err = parse_config(&document).expect_err("the star refuses at PreToolUse");
    assert_eq!(err.message(), MATCH_ALL_WORDING);
    // The star at Stop refuses in the same wording,
    // the validity reading standing whatever event
    // the matcher stands under.
    let document = match_all_document("Stop", "*", "guard.sh");
    let err = parse_config(&document).expect_err("the star refuses at Stop");
    assert_eq!(err.message(), MATCH_ALL_WORDING);
    // The empty matcher at PreToolUse stands
    // admitted, raising neither matcher reading,
    // with its matcher standing as the empty text.
    let document = match_all_document("PreToolUse", "", "audit-all.sh");
    let hooks = parse_config(&document).expect("the empty matcher stands admitted");
    assert_eq!(hooks.len(), 1);
    assert_eq!(hooks[0].event, "PreToolUse");
    assert_eq!(hooks[0].matcher, Some(String::new()));
    // A plain matcher stands admitted as the
    // control, its matcher standing as its name.
    let document = match_all_document("PreToolUse", "Bash", "guard.sh");
    let hooks = parse_config(&document).expect("the plain matcher stands admitted");
    assert_eq!(hooks.len(), 1);
    assert_eq!(hooks[0].matcher, Some("Bash".to_string()));
    // An out of grammar matcher refuses in the same
    // wording as the control proving the seat of
    // the star cells stands as the validity reading.
    let document = match_all_document("PreToolUse", "a(", "guard.sh");
    let err = parse_config(&document).expect_err("the out of grammar matcher refuses");
    assert_eq!(err.message(), MATCH_ALL_WORDING);
}

#[test]
fn test_the_empty_matcher_and_the_star_matcher_each_match_every_tool_name_at_the_examination() {
    // The empty matcher hook built in code stands
    // matched and ran at all four tool names, a
    // plain name and a second plain name and a name
    // carrying pattern characters and a one letter
    // name alike.
    let records = match_all_paired_calls();
    let h = match_all_hook("PreToolUse", Some(""), "audit-all.sh", 0);
    let (entries, misses) = examine_hooks(&[h], &records, None, None, &[]).unwrap();
    assert_eq!(match_all_matched_of(&entries, "PreToolUse:0:0"), 4);
    assert_eq!(match_all_ran_of(&entries, "PreToolUse:0:0"), 4);
    assert_eq!(
        match_all_class_of(&entries, "PreToolUse:0:0"),
        "firing-without-effect"
    );
    assert!(misses.is_empty());
    // The star matcher hook built in code stands
    // matched and ran at the same four names, the
    // star reaching the examination at the library
    // door alone.
    let h = match_all_hook("PreToolUse", Some("*"), "audit-all.sh", 0);
    let (entries, misses) = examine_hooks(&[h], &records, None, None, &[]).unwrap();
    assert_eq!(match_all_matched_of(&entries, "PreToolUse:0:0"), 4);
    assert_eq!(match_all_ran_of(&entries, "PreToolUse:0:0"), 4);
    assert_eq!(
        match_all_class_of(&entries, "PreToolUse:0:0"),
        "firing-without-effect"
    );
    assert!(misses.is_empty());
    // The plain control stands matched at its own
    // name alone among the four.
    let h = match_all_hook("PreToolUse", Some("Bash"), "guard.sh", 0);
    let (entries, misses) = examine_hooks(&[h], &records, None, None, &[]).unwrap();
    assert_eq!(match_all_matched_of(&entries, "PreToolUse:0:0"), 1);
    assert_eq!(match_all_ran_of(&entries, "PreToolUse:0:0"), 1);
    assert!(misses.is_empty());
    // The pattern control stands matched at the one
    // name its pattern reads among the four.
    let h = match_all_hook("PreToolUse", Some("Re.*"), "guard.sh", 0);
    let (entries, misses) = examine_hooks(&[h], &records, None, None, &[]).unwrap();
    assert_eq!(match_all_matched_of(&entries, "PreToolUse:0:0"), 1);
    assert_eq!(match_all_ran_of(&entries, "PreToolUse:0:0"), 1);
    assert!(misses.is_empty());
}

#[test]
fn test_a_silent_match_all_hook_takes_the_paired_event_reason_and_a_paired_call_stands_matched_with_no_miss(
) {
    // The empty matcher hook at PostToolUse against
    // an unpaired Bash call stands silent with
    // exactly one paired event near miss.
    let h = match_all_hook("PostToolUse", Some(""), "audit-all.sh", 0);
    let (entries, misses) =
        examine_hooks(&[h], &[match_all_call("Bash", "c1", 1)], None, None, &[]).unwrap();
    assert_eq!(match_all_class_of(&entries, "PostToolUse:0:0"), "silent");
    assert_eq!(misses.len(), 1);
    assert_eq!(
        misses[0].get("reason").and_then(JsonValue::as_text),
        Some("paired-event")
    );
    assert_eq!(
        misses[0].get("event").and_then(JsonValue::as_text),
        Some("PreToolUse")
    );
    assert_eq!(
        misses[0].get("tool").and_then(JsonValue::as_text),
        Some("Bash")
    );
    // The star matcher hook at PostToolUse against
    // an unpaired Read call stands silent with
    // exactly one paired event near miss the same
    // way.
    let h = match_all_hook("PostToolUse", Some("*"), "audit-all.sh", 0);
    let (entries, misses) =
        examine_hooks(&[h], &[match_all_call("Read", "c1", 1)], None, None, &[]).unwrap();
    assert_eq!(match_all_class_of(&entries, "PostToolUse:0:0"), "silent");
    assert_eq!(misses.len(), 1);
    assert_eq!(
        misses[0].get("reason").and_then(JsonValue::as_text),
        Some("paired-event")
    );
    assert_eq!(
        misses[0].get("tool").and_then(JsonValue::as_text),
        Some("Read")
    );
    // A pattern hook against an unpaired call its
    // pattern does not match stands silent with no
    // miss as the control.
    let h = match_all_hook("PostToolUse", Some("Re.*"), "guard.sh", 0);
    let (entries, misses) =
        examine_hooks(&[h], &[match_all_call("Bash", "c1", 1)], None, None, &[]).unwrap();
    assert_eq!(match_all_class_of(&entries, "PostToolUse:0:0"), "silent");
    assert!(misses.is_empty());
    // The empty matcher hook at PostToolUse against
    // a paired call stands matched with no miss,
    // the same event closure standing by matching.
    let h = match_all_hook("PostToolUse", Some(""), "audit-all.sh", 0);
    let (entries, misses) = examine_hooks(
        &[h],
        &[match_all_call("Bash", "c1", 1), match_all_outcome("c1", 2)],
        None,
        None,
        &[],
    )
    .unwrap();
    assert_eq!(match_all_matched_of(&entries, "PostToolUse:0:0"), 1);
    assert_eq!(
        match_all_class_of(&entries, "PostToolUse:0:0"),
        "firing-without-effect"
    );
    assert!(misses.is_empty());
    // The star matcher hook at PreToolUse over a
    // run record carrying the subagent event stands
    // silent with exactly one subagent prefix near
    // miss, that arm carrying no matcher condition
    // as MA-4 states.
    let h = match_all_hook("PreToolUse", Some("*"), "audit-all.sh", 0);
    let (entries, misses) = examine_hooks(
        &[h],
        &[match_all_run("SubagentPreToolUse", "audit-all.sh", 1)],
        None,
        None,
        &[],
    )
    .unwrap();
    assert_eq!(match_all_class_of(&entries, "PreToolUse:0:0"), "silent");
    assert_eq!(misses.len(), 1);
    assert_eq!(
        misses[0].get("reason").and_then(JsonValue::as_text),
        Some("subagent-prefix")
    );
    assert_eq!(
        misses[0].get("event").and_then(JsonValue::as_text),
        Some("SubagentPreToolUse")
    );
    assert_eq!(misses[0].get("tool"), Some(&JsonValue::Null));
    // The empty matcher hook at PostToolUse over a
    // run record carrying the subagent event stands
    // silent with exactly one subagent prefix near
    // miss the same way.
    let h = match_all_hook("PostToolUse", Some(""), "audit-all.sh", 0);
    let (entries, misses) = examine_hooks(
        &[h],
        &[match_all_run("SubagentPostToolUse", "audit-all.sh", 1)],
        None,
        None,
        &[],
    )
    .unwrap();
    assert_eq!(match_all_class_of(&entries, "PostToolUse:0:0"), "silent");
    assert_eq!(misses.len(), 1);
    assert_eq!(
        misses[0].get("reason").and_then(JsonValue::as_text),
        Some("subagent-prefix")
    );
}
