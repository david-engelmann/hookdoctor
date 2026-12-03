//! The pins of slice 62, the matcher refusal
//! reach standings, over hooks and records the
//! pins build in code and hand to the
//! examination directly. EX-7 states the reach
//! of the matcher reading in one clause and
//! NR-5 states the paired arm, and the pins
//! below state the population of that reach
//! whole at its partings, which standings of a
//! hook whose matcher is not a valid pattern
//! refuse the examination and which refuse
//! nothing, parted by the hook its silence and
//! by where the trace its tool subjects stand.
//! Every pin stands as a fence on the landed
//! code, this slice moving no production code.

use hookdoctor::examine::examine_hooks;
use hookdoctor::ingest::{parse_config, HookConfig, TraceRecord};
use hookdoctor::jsonvalue::JsonValue;

fn record(kind: &str, line: i64) -> TraceRecord {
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

fn hook(event: &str, matcher: Option<&str>, command: &str) -> HookConfig {
    HookConfig {
        id: format!("{event}:0:0"),
        event: event.to_string(),
        matcher: matcher.map(str::to_string),
        hook_type: "command".to_string(),
        command: command.to_string(),
    }
}

fn call(tool: &str, id: &str, line: i64) -> TraceRecord {
    let mut built = record("tool_call", line);
    built.tool_name = Some(tool.to_string());
    built.call_id = Some(id.to_string());
    built
}

fn outcome(id: &str, line: i64) -> TraceRecord {
    let mut built = record("tool_outcome", line);
    built.call_id = Some(id.to_string());
    built
}

fn run_record(event: &str, command: &str, line: i64) -> TraceRecord {
    let mut built = record("hook_run", line);
    built.hook_event = Some(event.to_string());
    built.command = Some(command.to_string());
    built
}

fn class_of(entries: &[JsonValue], id: &str) -> String {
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

const BAD: Option<&str> = Some("a(");
const WORDING: &str = "a matcher is not a valid pattern";

#[test]
fn test_a_hook_whose_matcher_is_not_a_valid_pattern_refuses_at_the_counting_seat_where_a_tool_subject_stands_at_its_own_event_and_at_the_near_miss_walk_where_a_tool_subject_stands_at_the_paired_event_alone(
) {
    // The counting cell. A call and its drawn outcome
    // stand at the hook its own event, the counting walk
    // judges the matcher against the tool subject there,
    // and the examination refuses in the matcher wording.
    let h = hook("PostToolUse", BAD, "guard.sh");
    let err = examine_hooks(
        std::slice::from_ref(&h),
        &[call("Bash", "c1", 1), outcome("c1", 2)],
        None,
        None,
        &[],
    )
    .expect_err("the counting seat refuses");
    assert_eq!(err.message(), WORDING);
    // The walk cell. The same hook with the tool subject
    // standing at the paired event alone counts nothing,
    // stands silent, and refuses at the near miss walk.
    let err = examine_hooks(&[h], &[call("Bash", "c1", 1)], None, None, &[])
        .expect_err("the walk seat refuses");
    assert_eq!(err.message(), WORDING);
    // The counting cell standing ahead of a ran standing.
    // A run record of the hook its own event stands beside
    // the drawn outcome, and the counting walk judging
    // every subject ahead of the class refuses there still.
    let h = hook("PostToolUse", BAD, "guard.sh");
    let ran = run_record("PostToolUse", "guard.sh", 1);
    let err = examine_hooks(
        &[h],
        &[ran, call("Bash", "c1", 2), outcome("c1", 3)],
        None,
        None,
        &[],
    )
    .expect_err("the counting seat refuses ahead of the ran standing");
    assert_eq!(err.message(), WORDING);
}

#[test]
fn test_a_silent_hook_whose_matcher_is_not_a_valid_pattern_refuses_nothing_where_the_paired_event_carries_no_tool_subject_and_stands_silent_in_the_built_report(
) {
    // A run record subject standing at the paired event
    // carries no tool, the paired arm judges the matcher
    // against a tool subject alone, and the examination
    // builds whole with the hook silent and no miss.
    let h = hook("PostToolUse", BAD, "guard.sh");
    let standing = run_record("PreToolUse", "guard.sh", 1);
    let (entries, misses) =
        examine_hooks(std::slice::from_ref(&h), &[standing], None, None, &[]).unwrap();
    assert_eq!(class_of(&entries, "PostToolUse:0:0"), "silent");
    assert!(misses.is_empty());
    // An empty trace carries no subject at any seat, and
    // the hook builds whole standing silent with no miss.
    let (entries, misses) = examine_hooks(std::slice::from_ref(&h), &[], None, None, &[]).unwrap();
    assert_eq!(class_of(&entries, "PostToolUse:0:0"), "silent");
    assert!(misses.is_empty());
    // A prompt subject stands under no paired event and
    // carries no tool, and the hook builds whole standing
    // silent with no miss.
    let prompt = record("prompt", 1);
    let (entries, misses) = examine_hooks(&[h], &[prompt], None, None, &[]).unwrap();
    assert_eq!(class_of(&entries, "PostToolUse:0:0"), "silent");
    assert!(misses.is_empty());
    // A stop subject standing at the hook its own event
    // carries no tool, the counting walk stands the
    // subject matched with no reading taken, and the
    // examination builds whole with the hook standing
    // silent and no miss, its matched standing standing
    // asserted at one in its evidence.
    let h = hook("Stop", BAD, "guard.sh");
    let mut stop = record("stop", 1);
    stop.commands = vec!["other.sh".to_string()];
    let (entries, misses) = examine_hooks(&[h], &[stop], None, None, &[]).unwrap();
    assert_eq!(class_of(&entries, "Stop:0:0"), "silent");
    assert!(misses.is_empty());
    let evidence = entries[0].get("evidence").expect("the evidence stands");
    assert_eq!(evidence.get("matched"), Some(&JsonValue::Int(1)));
}

#[test]
fn test_a_hook_that_ran_on_a_run_record_of_its_own_event_takes_no_near_miss_walk_and_refuses_nothing_where_a_tool_subject_stands_at_the_paired_event(
) {
    // The hook ran on a run record of its own event
    // carrying no effect, so it takes no near miss walk
    // and the tool subject at the paired event judges its
    // matcher nowhere, the hook standing firing without
    // effect in the built report.
    let h = hook("PostToolUse", BAD, "guard.sh");
    let ran = run_record("PostToolUse", "guard.sh", 1);
    let (entries, misses) = examine_hooks(
        std::slice::from_ref(&h),
        &[ran, call("Bash", "c1", 2)],
        None,
        None,
        &[],
    )
    .unwrap();
    assert_eq!(
        class_of(&entries, "PostToolUse:0:0"),
        "firing-without-effect"
    );
    assert!(misses.is_empty());
    // The same ran standing with the run record carrying
    // a denial in its content stands firing, the matcher
    // still judged nowhere at the paired event.
    let mut ran = run_record("PostToolUse", "guard.sh", 1);
    ran.content = "{\"decision\": \"block\"}".to_string();
    let (entries, misses) =
        examine_hooks(&[h], &[ran, call("Bash", "c1", 2)], None, None, &[]).unwrap();
    assert_eq!(class_of(&entries, "PostToolUse:0:0"), "firing");
    assert!(misses.is_empty());
}

#[test]
fn test_at_the_paired_seat_a_plain_matcher_reads_by_equality_and_a_valid_pattern_reads_by_the_engine_and_neither_refuses(
) {
    // A plain matcher reads by equality at the paired
    // seat, the paired miss standing where the tool name
    // stands equal to it, and no refusal at any standing.
    let h = hook("PostToolUse", Some("Bash"), "guard.sh");
    let (_, misses) = examine_hooks(&[h], &[call("Bash", "c1", 1)], None, None, &[]).unwrap();
    assert_eq!(misses.len(), 1);
    assert_eq!(
        misses[0].get("reason").and_then(JsonValue::as_text),
        Some("paired-event")
    );
    // A valid pattern reads by the engine at the paired
    // seat, the paired miss standing where the pattern
    // matches the tool name.
    let h = hook("PostToolUse", Some("Ba.*"), "guard.sh");
    let (_, misses) = examine_hooks(
        std::slice::from_ref(&h),
        &[call("Bash", "c1", 1)],
        None,
        None,
        &[],
    )
    .unwrap();
    assert_eq!(misses.len(), 1);
    assert_eq!(
        misses[0].get("reason").and_then(JsonValue::as_text),
        Some("paired-event")
    );
    // The same valid pattern standing against a tool name
    // it does not match stands with no miss and no refusal.
    let (entries, misses) =
        examine_hooks(&[h], &[call("Write", "c1", 1)], None, None, &[]).unwrap();
    assert_eq!(class_of(&entries, "PostToolUse:0:0"), "silent");
    assert!(misses.is_empty());
}

#[test]
fn test_the_paired_refusal_takes_the_examination_whole_and_the_population_stands_reachable_at_the_library_door_alone(
) {
    // A sound hook standing ahead of the refusing hook in
    // configuration order saves nothing, the paired
    // refusal returning the examination whole so no entry
    // stands for any hook of the call.
    let sound = hook("Stop", None, "stopper.sh");
    let h = hook("PostToolUse", BAD, "guard.sh");
    let mut stop = record("stop", 1);
    stop.commands = vec!["stopper.sh".to_string()];
    let err = examine_hooks(&[sound, h], &[stop, call("Bash", "c1", 2)], None, None, &[])
        .expect_err("the paired refusal takes the examination whole");
    assert_eq!(err.message(), WORDING);
    // The population of the pins above stands reachable
    // at the library door alone, the configuration
    // reading refusing the same matcher at ingestion in
    // the same wording ahead of every subject.
    let document = JsonValue::object(vec![(
        "hooks",
        JsonValue::object(vec![(
            "PostToolUse",
            JsonValue::List(vec![JsonValue::object(vec![
                ("matcher", JsonValue::text("a(")),
                (
                    "hooks",
                    JsonValue::List(vec![JsonValue::object(vec![
                        ("type", JsonValue::text("command")),
                        ("command", JsonValue::text("guard.sh")),
                    ])]),
                ),
            ])]),
        )]),
    )]);
    let err = parse_config(&document).expect_err("the configuration reading refuses the matcher");
    assert_eq!(err.message(), WORDING);
}
