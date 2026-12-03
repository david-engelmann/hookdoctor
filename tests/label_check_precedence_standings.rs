//! The pins of slice 68, the label gate
//! precedence standings, over invocations of the
//! shipped binary the pins build in their own
//! scratch directories. PORT2-3 states the door
//! its order for the building modes and names no
//! check seat, and FP-5 states the session
//! reading standing ahead of every check, and
//! WB-5 states the label seats standing ahead of
//! the window refusal and the checked document
//! standing read ahead of that refusal, and no
//! sentence states the order between the label
//! seats and the reading of the checked document,
//! and the pins below state that order whole, the
//! label seats standing discharged whole ahead of
//! the reading of a checked document at the three
//! check modes. Every pin stands as a fence on
//! the landed code, this slice moving no
//! production code.

#[cfg(unix)]
use std::ffi::OsStr;
use std::ffi::OsString;
#[cfg(unix)]
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::Command;

const SETTINGS: &str = "{\"hooks\": {\"PreToolUse\": [{\"matcher\": \"Bash\", \"hooks\": \
    [{\"type\": \"command\", \"command\": \"guard.sh\"}]}], \
    \"Stop\": [{\"hooks\": [{\"type\": \"command\", \"command\": \"wrap.sh\"}]}]}}";

const SESSION: &str = "{\"type\":\"assistant\",\"timestamp\":\"2026-01-01T00:00:02Z\",\
    \"sessionId\":\"s1\",\"message\":{\"content\":[{\"type\":\"tool_use\",\
    \"name\":\"Bash\",\"id\":\"c1\",\"input\":{\"command\":\"ls\"}}]}}\n\
    {\"type\":\"user\",\"timestamp\":\"2026-01-01T00:00:03Z\",\
    \"sessionId\":\"s1\",\"message\":{\"content\":[{\"type\":\"tool_result\",\
    \"tool_use_id\":\"c1\",\"is_error\":false,\"content\":\"ok\"}]}}\n";

#[cfg(unix)]
const INVALID: &str = "not json";

#[cfg(unix)]
const DUP_REPORT: &str = "{\"a\":1,\"a\":2}";

#[cfg(unix)]
const RAW_WORD: &[u8] = b"lab\xffel";

#[cfg(unix)]
const RAW_CONFIG_NAME: &[u8] = b"set\xfftings.json";

#[cfg(unix)]
const RAW_SESSION_NAME: &[u8] = b"sess\xffion.jsonl";

const W_COUNT: &str = "hookdoctor error: session labels do not match the session files\n";

#[cfg(unix)]
const W_CONFIG: &str = "hookdoctor error: the configuration label is not UTF-8 text\n";

#[cfg(unix)]
const W_SESSION: &str = "hookdoctor error: a session label is not UTF-8 text\n";

const W_REPORT_READ: &str = "hookdoctor error: the report could not be read\n";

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
        .join(format!("hookdoctor-lp-standings-{}", std::process::id()))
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

fn run_at(dir: &Path, args: &[OsString]) -> Answer {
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

/// One argument standing as the text given.
fn txt(text: &str) -> OsString {
    OsString::from(text)
}

/// One argument standing as the raw bytes given, a
/// word or a path the shell could hand the door
/// carrying a byte that is not UTF-8 text.
#[cfg(unix)]
fn raw(bytes: &[u8]) -> OsString {
    OsString::from_vec(bytes.to_vec())
}

/// The path of one file of a cell standing as an
/// argument in its plain name.
fn named(dir: &Path, name: &str) -> OsString {
    dir.join(name).into_os_string()
}

/// The path of one file of a cell standing as an
/// argument in a name carrying a raw byte.
#[cfg(unix)]
fn named_raw(dir: &Path, name: &[u8]) -> OsString {
    dir.join(OsStr::from_bytes(name)).into_os_string()
}

fn write_bytes(dir: &Path, name: &str, bytes: &str) {
    std::fs::write(dir.join(name), bytes).expect("a fixture document writes");
}

#[cfg(unix)]
fn try_write_named_raw(dir: &Path, name: &[u8], bytes: &[u8]) -> bool {
    match std::fs::write(dir.join(OsStr::from_bytes(name)), bytes) {
        Ok(()) => true,
        Err(err) => {
            if cfg!(target_os = "linux") {
                panic!("a fixture document writes: {err}");
            }
            false
        }
    }
}

fn file_stands(dir: &Path, name: &str) -> bool {
    dir.join(name).exists()
}

fn read_standing(path: &Path) -> Vec<u8> {
    std::fs::read(path).expect("a staged document reads")
}

/// The refusal standing of one cell asserted whole,
/// the exit code and the exact refusal line on the
/// error stream and empty output on the other.
fn assert_refusal(answer: &Answer, wording: &str) {
    assert_eq!(answer.code, Some(2));
    assert!(answer.stdout.is_empty());
    assert_eq!(answer.stderr, wording.as_bytes());
}

/// A checked document that does not stand standing
/// absent still after the call, its path untaken.
fn assert_absent(dir: &Path, name: &str) {
    assert!(!file_stands(dir, name));
}

/// A staged checked document standing byte for byte
/// as it stood before the call, its bytes unjudged.
fn assert_unmoved(dir: &Path, name: &str, before: &[u8]) {
    assert_eq!(read_standing(&dir.join(name)), before);
}

/// The two session files of a count cell standing
/// written in one cell directory beside its
/// settings, the second file standing empty.
fn write_pair(dir: &Path) {
    write_bytes(dir, "settings.json", SETTINGS);
    write_bytes(dir, "session.jsonl", SESSION);
    write_bytes(dir, "second.jsonl", "");
}

/// The base arguments of a two file call over the
/// settings and the session files of its cell.
fn pair_args(dir: &Path) -> Vec<OsString> {
    vec![
        txt("--config"),
        named(dir, "settings.json"),
        txt("--session"),
        named(dir, "session.jsonl"),
        txt("--session"),
        named(dir, "second.jsonl"),
    ]
}

/// The base arguments of a one file call over the
/// settings and the session file of its cell.
#[cfg(unix)]
fn single_args(dir: &Path) -> Vec<OsString> {
    vec![
        txt("--config"),
        named(dir, "settings.json"),
        txt("--session"),
        named(dir, "session.jsonl"),
    ]
}

#[test]
fn test_the_session_label_count_refusal_fires_ahead_of_a_missing_checked_document_at_every_check_mode(
) {
    // The report cell. Two session files handed
    // with one session label refuse under the count
    // wording ahead of a missing checked report, the
    // count standing checked ahead of every check
    // branch and the checked document standing
    // unread in the call.
    let (_guard, dir) = fresh_cell("p1-report");
    write_pair(&dir);
    let mut args = pair_args(&dir);
    args.push(txt("--session-label"));
    args.push(txt("one"));
    args.push(txt("--check-report"));
    args.push(named(&dir, "checked.bin"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_COUNT);
    assert_absent(&dir, "checked.bin");
    // The evidence cell. The same handing refuses
    // under the count wording ahead of a missing
    // checked evidence document, the modes parting
    // nowhere at the count seat.
    let (_guard, dir) = fresh_cell("p1-evidence");
    write_pair(&dir);
    let mut args = pair_args(&dir);
    args.push(txt("--session-label"));
    args.push(txt("one"));
    args.push(txt("--check-evidence"));
    args.push(named(&dir, "checked.bin"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_COUNT);
    assert_absent(&dir, "checked.bin");
    // The markdown cell. The same handing refuses
    // under the count wording ahead of a missing
    // checked markdown document alike.
    let (_guard, dir) = fresh_cell("p1-markdown");
    write_pair(&dir);
    let mut args = pair_args(&dir);
    args.push(txt("--session-label"));
    args.push(txt("one"));
    args.push(txt("--check-markdown"));
    args.push(named(&dir, "checked.bin"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_COUNT);
    assert_absent(&dir, "checked.bin");
}

#[cfg(unix)]
#[test]
fn test_a_configuration_label_word_carrying_a_raw_byte_fires_ahead_of_a_missing_checked_document_at_every_check_mode(
) {
    // The report cell. A configuration label word
    // carrying a raw byte refuses under the
    // configuration wording ahead of a missing
    // checked report, the configuration source
    // standing resolved ahead of every check branch.
    let (_guard, dir) = fresh_cell("p2-report");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "session.jsonl", SESSION);
    let mut args = single_args(&dir);
    args.push(txt("--config-label"));
    args.push(raw(RAW_WORD));
    args.push(txt("--check-report"));
    args.push(named(&dir, "checked.bin"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_CONFIG);
    assert_absent(&dir, "checked.bin");
    // The evidence cell. The same word refuses under
    // the configuration wording ahead of a missing
    // checked evidence document, at the mode where
    // no label of the call stands in the document
    // compared, the gate standing as a seat of the
    // door and not of the document.
    let (_guard, dir) = fresh_cell("p2-evidence");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "session.jsonl", SESSION);
    let mut args = single_args(&dir);
    args.push(txt("--config-label"));
    args.push(raw(RAW_WORD));
    args.push(txt("--check-evidence"));
    args.push(named(&dir, "checked.bin"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_CONFIG);
    assert_absent(&dir, "checked.bin");
    // The markdown cell. The same word refuses under
    // the configuration wording ahead of a missing
    // checked markdown document alike.
    let (_guard, dir) = fresh_cell("p2-markdown");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "session.jsonl", SESSION);
    let mut args = single_args(&dir);
    args.push(txt("--config-label"));
    args.push(raw(RAW_WORD));
    args.push(txt("--check-markdown"));
    args.push(named(&dir, "checked.bin"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_CONFIG);
    assert_absent(&dir, "checked.bin");
}

#[cfg(unix)]
#[test]
fn test_a_session_label_word_carrying_a_raw_byte_fires_ahead_of_a_checked_document_that_does_not_stand_valid_and_ahead_of_a_missing_markdown_document(
) {
    // The invalid evidence cell. A session label
    // word carrying a raw byte refuses under the
    // session wording ahead of an evidence document
    // that does not stand valid, the session sources
    // standing resolved ahead of the evidence check
    // and the staged document standing unjudged.
    let (_guard, dir) = fresh_cell("p3-evidence");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "session.jsonl", SESSION);
    write_bytes(&dir, "evidence.json", INVALID);
    let before = read_standing(&dir.join("evidence.json"));
    let mut args = single_args(&dir);
    args.push(txt("--session-label"));
    args.push(raw(RAW_WORD));
    args.push(txt("--check-evidence"));
    args.push(named(&dir, "evidence.json"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_SESSION);
    assert_unmoved(&dir, "evidence.json", &before);
    // The duplicate report cell. The same word
    // refuses under the session wording ahead of a
    // report document carrying a duplicate key, the
    // duplicate wording of the reader door standing
    // nowhere in the call, the gate firing before
    // the document stands read at all.
    let (_guard, dir) = fresh_cell("p3-report");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "session.jsonl", SESSION);
    write_bytes(&dir, "report.json", DUP_REPORT);
    let before = read_standing(&dir.join("report.json"));
    let mut args = single_args(&dir);
    args.push(txt("--session-label"));
    args.push(raw(RAW_WORD));
    args.push(txt("--check-report"));
    args.push(named(&dir, "report.json"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_SESSION);
    assert_unmoved(&dir, "report.json", &before);
    // The missing markdown cell. The same word
    // refuses under the session wording ahead of a
    // missing markdown document, the markdown branch
    // standing behind the gate whole.
    let (_guard, dir) = fresh_cell("p3-markdown");
    write_bytes(&dir, "settings.json", SETTINGS);
    write_bytes(&dir, "session.jsonl", SESSION);
    let mut args = single_args(&dir);
    args.push(txt("--session-label"));
    args.push(raw(RAW_WORD));
    args.push(txt("--check-markdown"));
    args.push(named(&dir, "checked.md"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_SESSION);
    assert_absent(&dir, "checked.md");
}

#[cfg(unix)]
#[test]
fn test_a_file_name_carrying_a_raw_byte_at_a_fallback_seat_fires_ahead_of_a_missing_checked_document(
) {
    // The absent label cell. The name of the
    // configuration file carrying a raw byte refuses
    // under the configuration wording ahead of a
    // missing checked report where no configuration
    // label stands, the fallback seat of the
    // resolution reading the name the path carries.
    let (_guard, dir) = fresh_cell("p4-config-name");
    if !try_write_named_raw(&dir, RAW_CONFIG_NAME, SETTINGS.as_bytes()) {
        return;
    }
    write_bytes(&dir, "session.jsonl", SESSION);
    let args = vec![
        txt("--config"),
        named_raw(&dir, RAW_CONFIG_NAME),
        txt("--session"),
        named(&dir, "session.jsonl"),
        txt("--check-report"),
        named(&dir, "checked.bin"),
    ];
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_CONFIG);
    assert_absent(&dir, "checked.bin");
    // The empty label cell. The same name refuses
    // under the configuration wording ahead of a
    // missing checked evidence document where the
    // configuration label stands empty and falls
    // back to that name, the empty label and the
    // absent label sharing the one fallback seat.
    let (_guard, dir) = fresh_cell("p4-config-name-empty");
    if !try_write_named_raw(&dir, RAW_CONFIG_NAME, SETTINGS.as_bytes()) {
        return;
    }
    write_bytes(&dir, "session.jsonl", SESSION);
    let args = vec![
        txt("--config"),
        named_raw(&dir, RAW_CONFIG_NAME),
        txt("--session"),
        named(&dir, "session.jsonl"),
        txt("--config-label"),
        txt(""),
        txt("--check-evidence"),
        named(&dir, "checked.bin"),
    ];
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_CONFIG);
    assert_absent(&dir, "checked.bin");
    // The session name cell. The name of a session
    // file carrying a raw byte refuses under the
    // session wording ahead of a missing checked
    // evidence document where no session labels
    // stand, each source reading as the file name of
    // its session path at that seat.
    let (_guard, dir) = fresh_cell("p4-session-name");
    write_bytes(&dir, "settings.json", SETTINGS);
    if !try_write_named_raw(&dir, RAW_SESSION_NAME, SESSION.as_bytes()) {
        return;
    }
    let args = vec![
        txt("--config"),
        named(&dir, "settings.json"),
        txt("--session"),
        named_raw(&dir, RAW_SESSION_NAME),
        txt("--check-evidence"),
        named(&dir, "checked.bin"),
    ];
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_SESSION);
    assert_absent(&dir, "checked.bin");
}

#[test]
fn test_the_label_gate_fires_ahead_of_the_comparison_and_the_checked_document_stands_read_at_its_seat_where_the_gate_stands_whole(
) {
    // The staging. One clean building call over the
    // two session files of the cell writes the
    // genuine documents the gate cells and the
    // controls of this pin stand over, in silence at
    // exit code 0.
    let (_guard, dir) = fresh_cell("p5-stage");
    write_pair(&dir);
    let mut build = pair_args(&dir);
    build.push(txt("--output"));
    build.push(named(&dir, "report.json"));
    build.push(txt("--report"));
    build.push(named(&dir, "report.md"));
    build.push(txt("--evidence"));
    build.push(named(&dir, "evidence.json"));
    let staged = run_at(&dir, &build);
    assert_eq!(staged.code, Some(0));
    assert!(staged.stdout.is_empty());
    assert!(staged.stderr.is_empty());
    assert!(file_stands(&dir, "report.json"));
    assert!(file_stands(&dir, "evidence.json"));
    let report_before = read_standing(&dir.join("report.json"));
    let evidence_before = read_standing(&dir.join("evidence.json"));
    // The count gate cell. Two session files handed
    // with one session label refuse under the count
    // wording ahead of the comparison of a genuine
    // staged report, the gate standing ahead of the
    // comparison as it stands ahead of the reading.
    let mut args = pair_args(&dir);
    args.push(txt("--session-label"));
    args.push(txt("one"));
    args.push(txt("--check-report"));
    args.push(named(&dir, "report.json"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_COUNT);
    assert_unmoved(&dir, "report.json", &report_before);
    // The configuration gate cell. A configuration
    // label word carrying a raw byte refuses under
    // the configuration wording ahead of the
    // comparison of a genuine staged evidence
    // document, at the mode where no label of the
    // call stands in the document compared.
    #[cfg(unix)]
    {
        let mut args = pair_args(&dir);
        args.push(txt("--config-label"));
        args.push(raw(RAW_WORD));
        args.push(txt("--check-evidence"));
        args.push(named(&dir, "evidence.json"));
        let answer = run_at(&dir, &args);
        assert_refusal(&answer, W_CONFIG);
        assert_unmoved(&dir, "evidence.json", &evidence_before);
    }
    // The reading control cell. Where the gate
    // stands whole a missing checked report refuses
    // under its could not be read wording, the
    // checked document standing read at its seat
    // behind the gate and refusing in its own
    // wording there.
    let mut args = pair_args(&dir);
    args.push(txt("--check-report"));
    args.push(named(&dir, "checked.bin"));
    let answer = run_at(&dir, &args);
    assert_refusal(&answer, W_REPORT_READ);
    assert_absent(&dir, "checked.bin");
    // The silence control cell. Where the gate
    // stands whole a genuine staged evidence
    // document validates in silence at exit code 0,
    // the document standing byte for byte as it
    // stood.
    let mut args = pair_args(&dir);
    args.push(txt("--check-evidence"));
    args.push(named(&dir, "evidence.json"));
    let answer = run_at(&dir, &args);
    assert_eq!(answer.code, Some(0));
    assert!(answer.stdout.is_empty());
    assert!(answer.stderr.is_empty());
    assert_unmoved(&dir, "evidence.json", &evidence_before);
}
