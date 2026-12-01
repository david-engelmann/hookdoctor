//! The pins of slice 73, the entry-less group
//! validity standings, over documents the pins
//! write as literals at the library door and
//! over synthetic settings and session documents
//! the pins write themselves at the shipped
//! door. EG-2 states the firing of the matcher
//! validity reading over a group carrying no
//! entries, the reading standing at the group
//! seat ahead of the entry loop, and EG-3 states
//! the forms at that shape and EG-4 states the
//! seats at that shape, the hooks list reading
//! ahead of the matcher readings and the walk
//! standing in document order. Every pin stands
//! as a fence on the landed code, this slice
//! moving no production code.

use std::path::{Path, PathBuf};
use std::process::Command;

use hookdoctor::ingest::{parse_config, HookConfig};
use hookdoctor::reader::read_json_document;

const ENTRY_LESS_WORDING: &str = "a matcher is not a valid pattern";

const ENTRY_LESS_COMMAND_WORDING: &str = "a hook entry carries no command";

const ENTRY_LESS_HOOKS_LIST_WORDING: &str = "a matcher group carries no hooks list";

fn entry_less_config(text: &str) -> Result<Vec<HookConfig>, String> {
    let document =
        read_json_document(text, "configuration").map_err(|error| error.message().to_string())?;
    parse_config(&document).map_err(|error| error.message().to_string())
}

fn entry_less_refusal(text: &str) -> String {
    entry_less_config(text).expect_err("the configuration reading refuses the document")
}

/// A scratch directory that removes itself when it
/// leaves scope, so a panicking assertion leaves no
/// state behind and concurrent test processes never
/// share a path.
struct EntryLessGuard(PathBuf);

impl EntryLessGuard {
    fn hold(path: &Path) -> EntryLessGuard {
        EntryLessGuard(path.to_path_buf())
    }
}

impl Drop for EntryLessGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A fresh empty cell directory standing under the
/// scratch root of this process, cleared of any
/// stale standing a panicked run left behind.
fn entry_less_cell(name: &str) -> (EntryLessGuard, PathBuf) {
    let dir = std::env::temp_dir()
        .join(format!("hookdoctor-eg-standings-{}", std::process::id()))
        .join(name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("a stale cell directory clears");
    }
    std::fs::create_dir_all(&dir).expect("a cell directory stands");
    let guard = EntryLessGuard::hold(&dir);
    (guard, dir)
}

/// The standing of one invocation of the shipped
/// binary over the arguments given, taken in the
/// directory given.
struct EntryLessAnswer {
    code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

fn entry_less_run(dir: &Path, args: &[&str]) -> EntryLessAnswer {
    let run = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the shipped binary runs");
    EntryLessAnswer {
        code: run.status.code(),
        stdout: run.stdout,
        stderr: run.stderr,
    }
}

#[test]
fn test_an_entry_less_group_carrying_a_pattern_that_does_not_compile_refuses_in_the_validity_wording_at_the_library_and_at_the_door(
) {
    // The doubled quantifier cell. An entry-less
    // group carrying a second quantifier standing
    // behind a quantified atom refuses at the
    // library door in the exact validity wording,
    // the validity reading standing at the group
    // seat ahead of the entry loop the group does
    // not carry.
    assert_eq!(
        entry_less_refusal("{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"a**\",\"hooks\":[]}]}}"),
        ENTRY_LESS_WORDING
    );
    // The star cell. An entry-less group carrying
    // the bare star refuses in the same wording,
    // the star standing as a quantifier with no
    // atom ahead of it under the parting MA-3
    // states.
    assert_eq!(
        entry_less_refusal("{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"*\",\"hooks\":[]}]}}"),
        ENTRY_LESS_WORDING
    );
    // The counted cell. An entry-less group
    // carrying a counted spelling whose count
    // breaks the repetition guard refuses in the
    // same wording through the same reading, the
    // guard standing as RFIX-3 states it.
    assert_eq!(
        entry_less_refusal(
            "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"a{10001}\",\"hooks\":[]}]}}"
        ),
        ENTRY_LESS_WORDING
    );
    // The door cell. A settings document whose
    // single group carries the bare star and no
    // entries refuses at the shipped door at exit
    // code 2 with the one refusal line carrying
    // the wording on the standard error and no
    // output file and no report file written.
    let (_guard, dir) = entry_less_cell("p1-door");
    let settings_path = dir.join("settings.json");
    let session_path = dir.join("session.jsonl");
    let output_path = dir.join("output.json");
    let report_path = dir.join("report.md");
    std::fs::write(
        &settings_path,
        "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"*\",\"hooks\":[]}]}}",
    )
    .expect("the settings document writes");
    std::fs::write(&session_path, "").expect("the session document writes");
    let answer = entry_less_run(
        &dir,
        &[
            "--config",
            settings_path.to_str().expect("the settings path reads"),
            "--session",
            session_path.to_str().expect("the session path reads"),
            "--output",
            output_path.to_str().expect("the output path reads"),
            "--report",
            report_path.to_str().expect("the report path reads"),
        ],
    );
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    assert_eq!(
        answer.stderr,
        format!("hookdoctor error: {ENTRY_LESS_WORDING}\n").into_bytes()
    );
    assert!(!output_path.exists());
    assert!(!report_path.exists());
}

#[test]
fn test_an_entry_less_group_whose_matcher_compiles_or_stands_empty_or_stands_absent_yields_no_hook_and_no_refusal(
) {
    // The plain cell. An entry-less group carrying
    // a plain matcher stands admitted and yields
    // no hook and no entry.
    assert!(entry_less_config(
        "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"Bash\",\"hooks\":[]}]}}"
    )
    .expect("the reading yields")
    .is_empty());
    // The pattern cell. An entry-less group
    // carrying a compiling pattern matcher stands
    // admitted the same way.
    assert!(entry_less_config(
        "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"Re.*\",\"hooks\":[]}]}}"
    )
    .expect("the reading yields")
    .is_empty());
    // The empty cell. An entry-less group carrying
    // the empty matcher raises neither matcher
    // reading and stands admitted.
    assert!(
        entry_less_config("{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"\",\"hooks\":[]}]}}")
            .expect("the reading yields")
            .is_empty()
    );
    // The absent cell. An entry-less group
    // carrying no matcher raises neither reading
    // the same way.
    assert!(
        entry_less_config("{\"hooks\":{\"PreToolUse\":[{\"hooks\":[]}]}}")
            .expect("the reading yields")
            .is_empty()
    );
    // The together cell. The four forms standing
    // in one document together yield no refusal
    // and no hooks among them.
    assert!(entry_less_config(
        "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"Bash\",\"hooks\":[]},{\"matcher\":\"Re.*\",\"hooks\":[]},{\"matcher\":\"\",\"hooks\":[]},{\"hooks\":[]}]}}"
    )
    .expect("the reading yields")
    .is_empty());
    // The numbering cell. A carrying group standing
    // behind two entry-less groups under one event
    // stands numbered with both entry-less groups
    // counted in its group position, its two
    // entries standing at the third group.
    let hooks = entry_less_config(
        "{\"hooks\":{\"Stop\":[{\"matcher\":\"Bash\",\"hooks\":[]},{\"hooks\":[]},{\"matcher\":\"\",\"hooks\":[{\"command\":\"a.sh\"},{\"command\":\"b.sh\",\"type\":\"prompt\"}]}]}}",
    )
    .expect("the reading yields");
    let ids: Vec<&str> = hooks.iter().map(|hook| hook.id.as_str()).collect();
    assert_eq!(ids, ["Stop:2:0", "Stop:2:1"]);
    assert_eq!(hooks[0].matcher.as_deref(), Some(""));
    assert_eq!(hooks[0].command, "a.sh");
    assert_eq!(hooks[1].hook_type, "prompt");
    assert_eq!(hooks[1].command, "b.sh");
}

#[test]
fn test_the_entry_less_validity_refusal_fires_at_its_turn_in_the_walk_and_the_hooks_list_reading_stands_ahead_of_it(
) {
    // The entry first cell. An entry of a first
    // group carrying no command fires ahead of an
    // entry-less validity defect of a second
    // group, the refusal standing in the command
    // wording, the walk standing in document
    // order.
    assert_eq!(
        entry_less_refusal(
            "{\"hooks\":{\"PreToolUse\":[{\"hooks\":[{\"type\":\"command\"}]},{\"matcher\":\"a**\",\"hooks\":[]}]}}"
        ),
        ENTRY_LESS_COMMAND_WORDING
    );
    // The validity first cell. An entry-less
    // validity defect of a first group fires ahead
    // of an entry of a second group carrying no
    // command, the refusal standing in the validity
    // wording.
    assert_eq!(
        entry_less_refusal(
            "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"a**\",\"hooks\":[]},{\"hooks\":[{\"type\":\"command\"}]}]}}"
        ),
        ENTRY_LESS_WORDING
    );
    // The later event cell. An entry-less validity
    // defect under a later event fires where every
    // group of the earlier event walks clean, the
    // events standing taken in the order they
    // stand written.
    assert_eq!(
        entry_less_refusal(
            "{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"Bash\",\"hooks\":[{\"command\":\"a.sh\"}]}],\"Stop\":[{\"matcher\":\"a**\",\"hooks\":[]}]}}"
        ),
        ENTRY_LESS_WORDING
    );
    // The hooks list cell. A group carrying an
    // invalid matcher and no hooks list refuses
    // under the hooks list wording ahead of every
    // matcher reading, the entry-less shape
    // standing unreached where the list itself
    // stands absent.
    assert_eq!(
        entry_less_refusal("{\"hooks\":{\"PreToolUse\":[{\"matcher\":\"a**\"}]}}"),
        ENTRY_LESS_HOOKS_LIST_WORDING
    );
}
