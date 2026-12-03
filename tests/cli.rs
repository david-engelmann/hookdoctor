//! The recorded command line battery of obligation PORT2-4.
//!
//! The recordings were made by running the landed Python command
//! line as a black box over invocations drawn from its own suite
//! and from the argument edges the contract probe recorded. Each
//! case stands in a scratch directory with its input files, and
//! its steps run there in order. The comparison is at content
//! level, the exit code and the standard error text and the
//! written files byte for byte. For a step the Python argument
//! reader refused, the recording carries no standard error text,
//! because the contract states the argument reader texts stand
//! outside the port, and the step instead asserts the binary
//! writes its own usage line byte for byte, the line standing in
//! the runner below as the pin it is, and nothing to standard
//! output.
//!
//! A written file name is read as the platform reads it, so a
//! backslash standing in a name is a character of the name and
//! never a separator on this platform, and the comparison keeps
//! the name as it stands.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use hookdoctor::jsonvalue::JsonValue;
use hookdoctor::reader::read_json_document;

/// The usage line of the shell with its newline, carried here as
/// the pin a usage refusal step byte compares its standard error
/// against, so a step the argument reader refused cannot pass on
/// the tool refusal line standing in its place.
const USAGE_LINE: &str = "usage: hookdoctor --config PATH --session PATH [--session PATH ...] --output PATH --report PATH [--config-label TEXT] [--session-label TEXT ...] [--window-start TIMESTAMP] [--window-end TIMESTAMP] [--evidence PATH] [--check-evidence PATH] [--check-report PATH] [--check-markdown PATH]\n";

fn recordings() -> Vec<JsonValue> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/conformance/cli_cases.json"
    );
    let text = std::fs::read_to_string(path).expect("the battery recordings stand in the tree");
    let document =
        read_json_document(&text, "battery recordings").expect("the battery recordings parse");
    document
        .get("cases")
        .and_then(|cases| cases.as_list())
        .expect("the battery recordings carry a case list")
        .to_vec()
}

fn text_of(value: &JsonValue) -> &str {
    value.as_text().unwrap_or("")
}

fn hex_bytes(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    assert!(
        bytes.len().is_multiple_of(2),
        "hex text carries whole bytes"
    );
    (0..bytes.len())
        .step_by(2)
        .map(|at| {
            let pair = std::str::from_utf8(&bytes[at..at + 2]).expect("hex text is text");
            u8::from_str_radix(pair, 16).expect("hex text is hex")
        })
        .collect()
}

fn case_dir(index: usize, name: &str) -> PathBuf {
    let slug: String = name
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect();
    std::env::temp_dir()
        .join(format!("hookdoctor-cli-battery-{}", std::process::id()))
        .join(format!("case-{index:03}-{slug}"))
}

/// A scratch directory that removes itself when it leaves scope,
/// so a panicking assertion leaves no state behind and concurrent
/// test processes never share a path.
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

fn collect_files(root: &Path, dir: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
    let entries = std::fs::read_dir(dir).expect("a case directory reads");
    for entry in entries {
        let path = entry.expect("a case directory entry reads").path();
        if path.is_dir() {
            collect_files(root, &path, into);
        } else {
            let rel = path
                .strip_prefix(root)
                .expect("a written file stands under the case directory")
                .to_string_lossy()
                .into_owned();
            #[cfg(windows)]
            let rel = rel.replace('\\', "/");
            let bytes = std::fs::read(&path).expect("a written file reads");
            into.insert(rel, bytes);
        }
    }
}

fn run_case(index: usize, case: &JsonValue) {
    let name = text_of(case.get("name").expect("each case carries a name")).to_string();
    let dir = case_dir(index, &name);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("a stale case directory clears");
    }
    std::fs::create_dir_all(&dir).expect("a case directory stands");
    let _scratch = ScratchDir::hold(&dir);
    let inputs = case
        .get("inputs")
        .and_then(|value| value.as_list())
        .expect("each case carries its inputs")
        .clone();
    let mut input_names: Vec<String> = Vec::new();
    for input in &inputs {
        let rel = text_of(input.get("path").expect("an input carries its path"));
        input_names.push(rel.to_string());
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("an input directory stands");
        }
        let bytes = match input.get("hex") {
            Some(hex) => hex_bytes(text_of(hex)),
            None => text_of(input.get("text").expect("an input carries its text"))
                .as_bytes()
                .to_vec(),
        };
        std::fs::write(&path, bytes).expect("an input file is written");
    }
    let dir_text = dir
        .to_str()
        .expect("a case directory path is text")
        .to_string();
    let steps = case
        .get("steps")
        .and_then(|value| value.as_list())
        .expect("each case carries its steps");
    for step in steps {
        let argv: Vec<String> = step
            .get("argv")
            .and_then(|value| value.as_list())
            .expect("each step carries its arguments")
            .iter()
            .map(|part| text_of(part).replace("{DIR}", &dir_text))
            .collect();
        let output = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
            .args(&argv)
            .current_dir(&dir)
            .output()
            .expect("the binary runs");
        let expected_exit = match step.get("exit") {
            Some(JsonValue::Int(code)) => *code,
            _ => panic!("each step carries its exit code"),
        };
        assert_eq!(
            output.status.code(),
            Some(expected_exit as i32),
            "case {name} step {argv:?} exits with a different code"
        );
        match step.get("stderr") {
            Some(JsonValue::Text(expected)) => {
                let stderr =
                    String::from_utf8(output.stderr.clone()).expect("standard error is text");
                assert_eq!(
                    stderr, *expected,
                    "case {name} step {argv:?} speaks a different standard error"
                );
            }
            _ => {
                assert_eq!(
                    output.stderr,
                    USAGE_LINE.as_bytes(),
                    "case {name} step {argv:?} writes its own usage line to standard error"
                );
            }
        }
        let stdout_empty = match step.get("stdout_empty") {
            Some(JsonValue::Bool(standing)) => *standing,
            _ => panic!("each step carries its standard output standing"),
        };
        if stdout_empty {
            assert!(
                output.stdout.is_empty(),
                "case {name} step {argv:?} writes to standard output"
            );
        } else {
            assert!(
                !output.stdout.is_empty(),
                "case {name} step {argv:?} answers the help flag on standard output"
            );
        }
    }
    let mut written: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    collect_files(&dir, &dir, &mut written);
    for rel in &input_names {
        written.remove(rel);
    }
    let mut expected: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    if let Some(outputs) = case.get("outputs").and_then(|value| value.as_list()) {
        for output in outputs {
            let rel = text_of(output.get("path").expect("an output carries its path"));
            let text = text_of(output.get("text").expect("an output carries its text"));
            expected.insert(rel.to_string(), text.as_bytes().to_vec());
        }
    }
    assert_eq!(
        written, expected,
        "case {name} writes different files than the record"
    );
    if name == "the outputs carry no local paths" {
        for bytes in written.values() {
            assert!(
                !bytes
                    .windows(dir_text.len())
                    .any(|window| window == dir_text.as_bytes()),
                "case {name} writes a local path into an output"
            );
        }
    }
    std::fs::remove_dir_all(&dir).expect("a case directory clears");
}

/// One input file of one recorded battery case, standing as the
/// single source of the synthetic documents the named pins below
/// drive the binary over.
fn recorded_input(case_name: &str, input: &str) -> String {
    let cases = recordings();
    let case = cases
        .iter()
        .find(|case| case.get("name").and_then(|value| value.as_text()) == Some(case_name))
        .expect("the named battery case stands in the recordings");
    let inputs = case
        .get("inputs")
        .and_then(|value| value.as_list())
        .expect("the named case carries its inputs");
    inputs
        .iter()
        .find(|entry| entry.get("path").and_then(|value| value.as_text()) == Some(input))
        .and_then(|entry| entry.get("text"))
        .map(|text| text_of(text).to_string())
        .expect("the named input stands in the case")
}

fn pin_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("a stale pin directory clears");
    }
    std::fs::create_dir_all(&dir).expect("a pin directory stands");
    dir
}

#[test]
fn test_cli_battery_matches_the_python_record() {
    let cases = recordings();
    assert_eq!(cases.len(), 45, "the battery carries 45 cases");
    let sections: Vec<(&str, usize)> = vec![
        ("behaviours", 9),
        ("arguments", 25),
        ("refusals", 9),
        ("write_failure", 2),
    ];
    for (section, count) in &sections {
        let standing = cases
            .iter()
            .filter(|case| case.get("section").and_then(|value| value.as_text()) == Some(section))
            .count();
        assert_eq!(
            standing, *count,
            "the battery section {section} carries its recorded count"
        );
    }
    for (index, case) in cases.iter().enumerate() {
        #[cfg(windows)]
        if case.get("name").and_then(|value| value.as_text())
            == Some("a session path whose name carries a backslash")
        {
            continue;
        }
        run_case(index, case);
    }
}

/// The Windows source-name pin of Slice HD-1 amending PORT2-4. On
/// Windows, backslash is a directory separator rather than a filename
/// character, so source_name extracts the final component after the
/// separator for both configuration and session paths.
#[cfg(windows)]
#[test]
fn test_windows_source_name_uses_the_final_path_component_after_the_separator() {
    let dir = pin_dir("hookdoctor-cli-windows-source-name");
    let _scratch = ScratchDir::hold(&dir);
    let sub = dir.join("nested\\dir");
    std::fs::create_dir_all(&sub).expect("the nested directory stands");
    let settings = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-settings.json",
    );
    let session = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-session.jsonl",
    );
    let settings_path = sub.join("win-settings.json");
    let session_path = sub.join("win-session.jsonl");
    std::fs::write(&settings_path, settings.as_bytes()).expect("the configuration stands");
    std::fs::write(&session_path, session.as_bytes()).expect("the session stands");
    let output_path = dir.join("report.json");
    let report_path = dir.join("report.md");
    let output = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .arg("--config")
        .arg(&settings_path)
        .arg("--session")
        .arg(&session_path)
        .arg("--output")
        .arg(&output_path)
        .arg("--report")
        .arg(&report_path)
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let report_text = std::fs::read_to_string(&output_path).expect("the report stands");
    let report = read_json_document(&report_text, "report").expect("the report parses");
    assert_eq!(
        report.get("config_source").and_then(JsonValue::as_text),
        Some("win-settings.json")
    );
    let sources: Vec<Option<&str>> = report
        .get("session_sources")
        .and_then(JsonValue::as_list)
        .expect("session sources stand as a list")
        .iter()
        .map(JsonValue::as_text)
        .collect();
    assert_eq!(sources, vec![Some("win-session.jsonl")]);
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The configuration label pin of obligation PORT2-3. The label
/// flows into the outputs as data, standing in the report as it
/// was given, so a label carrying a byte that is not UTF-8 is
/// refused by the shell in its own wording where the Python dies
/// uncaught on such a word, and nothing is written.
#[cfg(unix)]
#[test]
fn test_a_configuration_label_carrying_a_non_utf8_byte_is_refused() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let dir = pin_dir("hookdoctor-cli-config-label");
    let _scratch = ScratchDir::hold(&dir);
    let settings = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-settings.json",
    );
    let session = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-session.jsonl",
    );
    let settings_path = dir.join("settings.json");
    std::fs::write(&settings_path, settings.as_bytes()).expect("the configuration stands");
    let session_path = dir.join("session.jsonl");
    std::fs::write(&session_path, session.as_bytes()).expect("the session stands");
    let output_path = dir.join("report.json");
    let output = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .arg("--config")
        .arg(&settings_path)
        .arg("--session")
        .arg(&session_path)
        .arg("--config-label")
        .arg(OsString::from_vec(b"lab\xffel".to_vec()))
        .arg("--output")
        .arg(&output_path)
        .arg("--report")
        .arg(dir.join("report.md"))
        .output()
        .expect("the binary runs");
    assert_eq!(
        output.status.code(),
        Some(2),
        "a configuration label carrying a raw byte refuses"
    );
    let stderr = String::from_utf8(output.stderr).expect("standard error is text");
    assert_eq!(
        stderr,
        "hookdoctor error: the configuration label is not UTF-8 text\n"
    );
    assert!(!output_path.exists(), "the refused label writes nothing");
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The session label pin of obligation PORT2-3, the same reading
/// for the repeating label of the session files.
#[cfg(unix)]
#[test]
fn test_a_session_label_carrying_a_non_utf8_byte_is_refused() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let dir = pin_dir("hookdoctor-cli-session-label");
    let _scratch = ScratchDir::hold(&dir);
    let settings = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-settings.json",
    );
    let session = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-session.jsonl",
    );
    let settings_path = dir.join("settings.json");
    std::fs::write(&settings_path, settings.as_bytes()).expect("the configuration stands");
    let session_path = dir.join("session.jsonl");
    std::fs::write(&session_path, session.as_bytes()).expect("the session stands");
    let output_path = dir.join("report.json");
    let output = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .arg("--config")
        .arg(&settings_path)
        .arg("--session")
        .arg(&session_path)
        .arg("--session-label")
        .arg(OsString::from_vec(b"lab\xffel".to_vec()))
        .arg("--output")
        .arg(&output_path)
        .arg("--report")
        .arg(dir.join("report.md"))
        .output()
        .expect("the binary runs");
    assert_eq!(
        output.status.code(),
        Some(2),
        "a session label carrying a raw byte refuses"
    );
    let stderr = String::from_utf8(output.stderr).expect("standard error is text");
    assert_eq!(
        stderr,
        "hookdoctor error: a session label is not UTF-8 text\n"
    );
    assert!(!output_path.exists(), "the refused label writes nothing");
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The nesting band pin of obligation PORT2-3, stated there as a
/// port limit. A value nested inside the configuration at 4500
/// deep in a field the reading does not read completes under the
/// Python, and the port refuses the same document whole at its
/// stated reader bound of 4000, in the reader wording, writing
/// nothing.
#[test]
fn test_a_document_nested_past_the_reader_bound_is_refused_by_the_command_line() {
    let dir = pin_dir("hookdoctor-cli-nesting");
    let _scratch = ScratchDir::hold(&dir);
    let settings = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-settings.json",
    );
    let session = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-session.jsonl",
    );
    let nest = format!("{}{}", "[".repeat(4500), "]".repeat(4500));
    let deep = settings.replacen('{', &format!("{{\"deep\": {nest}, "), 1);
    assert_ne!(
        deep, settings,
        "the configuration object stands in the recording"
    );
    let deep_path = dir.join("deep.json");
    std::fs::write(&deep_path, deep.as_bytes()).expect("the deep document stands");
    let session_path = dir.join("session.jsonl");
    std::fs::write(&session_path, session.as_bytes()).expect("the session stands");
    let output_path = dir.join("report.json");
    let output = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .arg("--config")
        .arg(&deep_path)
        .arg("--session")
        .arg(&session_path)
        .arg("--output")
        .arg(&output_path)
        .arg("--report")
        .arg(dir.join("report.md"))
        .output()
        .expect("the binary runs");
    assert_eq!(
        output.status.code(),
        Some(2),
        "a document nested past the reader bound refuses"
    );
    let stderr = String::from_utf8(output.stderr).expect("standard error is text");
    assert_eq!(
        stderr,
        "hookdoctor error: the configuration is not valid JSON\n"
    );
    assert!(!output_path.exists(), "the refused document writes nothing");
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The argument bytes pin of obligation PORT2-3. The shell takes
/// its arguments as the operating system hands them over, so a
/// configuration and a session whose file names carry a byte
/// that is not UTF-8 read whole under labels the caller gives,
/// and the run they name builds its outputs.
#[cfg(unix)]
#[test]
fn test_a_file_name_carrying_a_non_utf8_byte_is_read() {
    use std::ffi::OsString;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};

    let dir = pin_dir("hookdoctor-cli-nonutf8");
    let _scratch = ScratchDir::hold(&dir);
    let settings = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-settings.json",
    );
    let session = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-session.jsonl",
    );
    let mut bad_settings = dir.as_os_str().as_bytes().to_vec();
    bad_settings.extend_from_slice(b"/set\xfftings.json");
    let bad_settings_path = PathBuf::from(OsString::from_vec(bad_settings));
    if let Err(err) = std::fs::write(&bad_settings_path, settings.as_bytes()) {
        if cfg!(target_os = "linux") {
            panic!("the configuration stands under its byte name: {err}");
        }
        return;
    }
    let mut bad_session = dir.as_os_str().as_bytes().to_vec();
    bad_session.extend_from_slice(b"/sess\xffion.jsonl");
    let bad_session_path = PathBuf::from(OsString::from_vec(bad_session));
    if let Err(err) = std::fs::write(&bad_session_path, session.as_bytes()) {
        if cfg!(target_os = "linux") {
            panic!("the session stands under its byte name: {err}");
        }
        return;
    }
    let output = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .arg("--config")
        .arg(bad_settings_path.as_os_str())
        .arg("--session")
        .arg(bad_session_path.as_os_str())
        .arg("--config-label")
        .arg("given-config")
        .arg("--session-label")
        .arg("given-session")
        .arg("--output")
        .arg(dir.join("report.json"))
        .arg("--report")
        .arg(dir.join("report.md"))
        .output()
        .expect("the binary runs");
    assert_eq!(
        output.status.code(),
        Some(0),
        "documents named with a raw byte build under given labels"
    );
    assert!(output.stderr.is_empty());
    let report = std::fs::read_to_string(dir.join("report.json")).expect("the report stands");
    assert!(
        report.contains("\"config_source\": \"given-config\""),
        "the given configuration label stands in the report"
    );
    assert!(
        report.contains("\"given-session\""),
        "the given session label stands in the report"
    );
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The argument reading helpers of the pins of slice 19. The
/// recorded synthetic configuration and session stand in the
/// pin directory, and each run drives the binary there over
/// the argument words it is given, so a pin varies one seat of
/// an invocation at a time and reads the answer at that seat.
fn ar_dir(name: &str) -> PathBuf {
    let dir = pin_dir(name);
    let settings = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-settings.json",
    );
    let session = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-session.jsonl",
    );
    std::fs::write(dir.join("settings.json"), settings.as_bytes())
        .expect("the configuration stands");
    std::fs::write(dir.join("session.jsonl"), session.as_bytes()).expect("the session stands");
    dir
}

fn ar_run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the binary runs")
}

fn ar_path(dir: &Path, name: &str) -> String {
    dir.join(name)
        .to_str()
        .expect("a pin directory path is text")
        .to_string()
}

fn ar_answers_help(output: &std::process::Output) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "the help answers with exit code 0"
    );
    assert!(
        !output.stdout.is_empty(),
        "the help answers on standard output"
    );
    assert!(
        output.stderr.is_empty(),
        "the help writes nothing to standard error"
    );
}

fn ar_refuses_usage(output: &std::process::Output) {
    assert_eq!(
        output.status.code(),
        Some(2),
        "a usage refusal exits with code 2"
    );
    assert_eq!(
        output.stderr,
        USAGE_LINE.as_bytes(),
        "a usage refusal writes the usage line to standard error"
    );
    assert!(
        output.stdout.is_empty(),
        "a usage refusal writes nothing to standard output"
    );
}

fn ar_refuses_tool(output: &std::process::Output, wording: &str) {
    assert_eq!(
        output.status.code(),
        Some(2),
        "a tool refusal exits with code 2"
    );
    let stderr = String::from_utf8(output.stderr.clone()).expect("standard error is text");
    assert_eq!(
        stderr, wording,
        "the seat the reading reached speaks its own refusal"
    );
    assert!(
        output.stdout.is_empty(),
        "a tool refusal writes nothing to standard output"
    );
}

/// The negative number pin of obligation AR-2. A token that
/// spells a negative number reads as the value at the seat of
/// a value taking flag, so the call passes the argument
/// reading whole and refuses at the reading the value names,
/// at a path flag seat in the tool refusal of the file that
/// does not stand and at the window flag seat in the window
/// refusal, and the digit reading the token matches under is
/// the runtime its own, running wider than the plain digits.
#[test]
fn test_a_negative_number_token_reads_as_the_value_at_the_seats_of_a_path_flag_and_of_the_window_flag(
) {
    let dir = ar_dir("hookdoctor-cli-ar-negative-number");
    let _scratch = ScratchDir::hold(&dir);
    let settings = ar_path(&dir, "settings.json");
    let session = ar_path(&dir, "session.jsonl");
    let output = ar_path(&dir, "report.json");
    let report = ar_path(&dir, "report.md");
    for token in ["-5", "-5.5", "-.5", "-00.5", "-٥", "-５"] {
        let run = ar_run(
            &dir,
            &[
                "--config",
                token,
                "--session",
                &session,
                "--output",
                &output,
                "--report",
                &report,
            ],
        );
        ar_refuses_tool(
            &run,
            "hookdoctor error: the configuration could not be read\n",
        );
    }
    let run = ar_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            "-5",
            "--output",
            &output,
            "--report",
            &report,
        ],
    );
    ar_refuses_tool(
        &run,
        "hookdoctor error: the session file could not be read\n",
    );
    let run = ar_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &output,
            "--report",
            &report,
            "--window-start",
            "-5",
        ],
    );
    ar_refuses_tool(
        &run,
        "hookdoctor error: the window start is not a timestamp\n",
    );
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The option string boundary pin of obligation AR-2. The
/// value seat of a flag reads the next token through the
/// option string reading alone, so the shapes that stand
/// outside the negative number reading refuse there as a
/// flag standing without its value, and a help spelling
/// refuses there too and never answers, while a token
/// carrying a space and a lone dash read as values, and a
/// token that does not stand as UTF-8 text reads as no
/// number and so as an option string.
#[cfg(unix)]
#[test]
fn test_a_value_seat_reads_through_the_option_string_reading_alone_so_the_shapes_outside_the_number_reading_and_a_help_spelling_refuse_there_while_a_space_and_a_lone_dash_read_as_values_and_a_token_that_is_not_text_reads_as_no_number(
) {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let dir = ar_dir("hookdoctor-cli-ar-option-string");
    let _scratch = ScratchDir::hold(&dir);
    let session = ar_path(&dir, "session.jsonl");
    let output = ar_path(&dir, "report.json");
    let report = ar_path(&dir, "report.md");
    for token in ["-5.", "-5e3", "-5x", "-h", "-hx"] {
        let run = ar_run(
            &dir,
            &[
                "--config",
                token,
                "--session",
                &session,
                "--output",
                &output,
                "--report",
                &report,
            ],
        );
        ar_refuses_usage(&run);
    }
    for token in ["-x y", "-"] {
        let run = ar_run(
            &dir,
            &[
                "--config",
                token,
                "--session",
                &session,
                "--output",
                &output,
                "--report",
                &report,
            ],
        );
        ar_refuses_tool(
            &run,
            "hookdoctor error: the configuration could not be read\n",
        );
    }
    let run = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .arg("--config")
        .arg(OsString::from_vec(b"-\xff".to_vec()))
        .arg("--session")
        .arg(&session)
        .arg("--output")
        .arg(&output)
        .arg("--report")
        .arg(&report)
        .current_dir(&dir)
        .output()
        .expect("the binary runs");
    ar_refuses_usage(&run);
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The help cluster pin of obligation AR-3. The help answers
/// at the point it stands, as the first letter of a cluster
/// ahead of letters known or not and with an equals sign
/// standing later in the cluster, and in the long spelling
/// shortened to a prefix that names it alone, and after a
/// word the walk set aside, while a cluster it does not lead
/// and a double dash token never answer it.
#[test]
fn test_the_help_answers_at_the_point_it_stands_in_a_cluster_it_leads_and_in_the_long_spelling_shortened_to_a_prefix_that_names_it_alone_and_after_a_word_set_aside_and_a_cluster_it_does_not_lead_and_a_double_dash_token_never_answer_it(
) {
    let dir = ar_dir("hookdoctor-cli-ar-help-cluster");
    let _scratch = ScratchDir::hold(&dir);
    for args in [
        &["-hx"][..],
        &["-hx=y"][..],
        &["--h"][..],
        &["--hel"][..],
        &["-5", "-h"][..],
    ] {
        ar_answers_help(&ar_run(&dir, args));
    }
    for args in [&["-xh"][..], &["--hx"][..]] {
        ar_refuses_usage(&ar_run(&dir, args));
    }
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The help equals pin of obligation AR-4. A help flag
/// carrying an equals value refuses at the point it stands
/// in both its spellings, with a value and with none, and
/// refuses ahead of a help standing later in the walk.
#[test]
fn test_the_help_flag_carrying_an_equals_value_refuses_at_the_point_it_stands_ahead_of_a_later_help_and_in_both_its_spellings(
) {
    let dir = ar_dir("hookdoctor-cli-ar-help-equals");
    let _scratch = ScratchDir::hold(&dir);
    for args in [
        &["-h="][..],
        &["-h=x"][..],
        &["--help="][..],
        &["--help=x"][..],
        &["-h=x", "-h"][..],
    ] {
        ar_refuses_usage(&ar_run(&dir, args));
    }
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The separator pin of obligation AR-5. The separator ends
/// the option reading where it stands, a full call carrying
/// it refusing at the end of the walk and the words behind
/// it standing set aside, and a help behind it does not
/// answer while a help ahead of it answers first.
#[test]
fn test_the_separator_ends_the_option_reading_where_it_stands_and_refuses_the_call_at_the_end_of_the_walk_and_a_help_behind_it_does_not_answer_and_a_help_ahead_of_it_answers(
) {
    let dir = ar_dir("hookdoctor-cli-ar-separator");
    let _scratch = ScratchDir::hold(&dir);
    let settings = ar_path(&dir, "settings.json");
    let session = ar_path(&dir, "session.jsonl");
    let output = ar_path(&dir, "report.json");
    let report = ar_path(&dir, "report.md");
    let full: &[&str] = &[
        "--config",
        &settings,
        "--session",
        &session,
        "--output",
        &output,
        "--report",
        &report,
    ];
    let mut trailing = full.to_vec();
    trailing.push("--");
    ar_refuses_usage(&ar_run(&dir, &trailing));
    let mut behind = full.to_vec();
    behind.extend(["--", "word"]);
    ar_refuses_usage(&ar_run(&dir, &behind));
    ar_refuses_usage(&ar_run(&dir, &["--", "-h"]));
    ar_answers_help(&ar_run(&dir, &["-h", "--"]));
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}
/// The door helpers of the pins of slice 21. The synthetic
/// configuration and session files stand in the pin directory,
/// and each run drives the binary there over the label words
/// it is given and reads the sources the report carries, so
/// a pin varies the labels of an invocation at a time and
/// reads the answer in the report.
fn sf_fixtures(dir: &Path) {
    std::fs::write(dir.join("settings.json"), "{\"hooks\": {}}\n")
        .expect("the configuration stands");
    let line = "{\"type\": \"user\", \"message\": {\"content\": \"hello\"}}\n";
    std::fs::write(dir.join("first.jsonl"), line).expect("the first session stands");
    std::fs::write(dir.join("second.jsonl"), line).expect("the second session stands");
}

fn sf_run(dir: &Path, extra: &[&str]) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_hookdoctor"));
    command
        .arg("--config")
        .arg(dir.join("settings.json"))
        .arg("--session")
        .arg(dir.join("first.jsonl"))
        .arg("--session")
        .arg(dir.join("second.jsonl"))
        .arg("--output")
        .arg(dir.join("report.json"))
        .arg("--report")
        .arg(dir.join("report.md"));
    for arg in extra {
        command.arg(arg);
    }
    command.output().expect("the binary runs")
}

fn sf_report(dir: &Path) -> JsonValue {
    let text = std::fs::read_to_string(dir.join("report.json")).expect("the report stands");
    read_json_document(&text, "report").expect("the report parses")
}

fn sf_config_source(report: &JsonValue) -> String {
    report
        .get("config_source")
        .and_then(JsonValue::as_text)
        .expect("the configuration source stands as text")
        .to_string()
}

fn sf_sources(report: &JsonValue) -> Vec<Option<String>> {
    report
        .get("session_sources")
        .and_then(JsonValue::as_list)
        .expect("the session sources stand as a list")
        .iter()
        .map(|item| item.as_text().map(str::to_string))
        .collect()
}

/// The empty label pin of obligation SF-8. The door parting
/// stands at the two seats in one run, the empty
/// configuration label falling back to the configuration
/// file name while the empty session label stands as empty
/// text in the report, and an absent configuration label
/// falling back the same way.
#[test]
fn test_an_empty_configuration_label_falls_back_to_the_configuration_file_name_while_an_empty_session_label_stands_as_empty_text_in_the_report(
) {
    let dir = pin_dir("hookdoctor-cli-empty-labels");
    let _scratch = ScratchDir::hold(&dir);
    sf_fixtures(&dir);
    let output = sf_run(
        &dir,
        &[
            "--config-label",
            "",
            "--session-label",
            "",
            "--session-label",
            "second",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "the run completes");
    let report = sf_report(&dir);
    assert_eq!(sf_config_source(&report), "settings.json");
    assert_eq!(
        sf_sources(&report),
        vec![Some("".to_string()), Some("second".to_string())]
    );
    let output = sf_run(&dir, &["--session-label", "first", "--session-label", ""]);
    assert_eq!(output.status.code(), Some(0), "the run completes");
    let report = sf_report(&dir);
    assert_eq!(sf_config_source(&report), "settings.json");
    assert_eq!(
        sf_sources(&report),
        vec![Some("first".to_string()), Some("".to_string())]
    );
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The label order pin of obligation SF-8. A label standing
/// as whitespace stands as it stands at both seats, neither
/// seat trimming it or reading it as empty, and the label
/// count refusal stands ahead of the resolution, a standing
/// count that differs refusing before an empty label can
/// stand as a source.
#[test]
fn test_labels_standing_as_whitespace_stand_as_they_stand_at_both_seats_and_the_label_count_refusal_stands_ahead_of_the_resolution(
) {
    let dir = pin_dir("hookdoctor-cli-label-order");
    let _scratch = ScratchDir::hold(&dir);
    sf_fixtures(&dir);
    let output = sf_run(
        &dir,
        &[
            "--config-label",
            " ",
            "--session-label",
            " ",
            "--session-label",
            "\t",
        ],
    );
    assert_eq!(output.status.code(), Some(0), "the run completes");
    let report = sf_report(&dir);
    assert_eq!(sf_config_source(&report), " ");
    assert_eq!(
        sf_sources(&report),
        vec![Some(" ".to_string()), Some("\t".to_string())]
    );
    std::fs::remove_file(dir.join("report.json")).expect("the first report clears");
    std::fs::remove_file(dir.join("report.md")).expect("the first markdown clears");
    let output = sf_run(&dir, &["--session-label", ""]);
    assert_eq!(
        output.status.code(),
        Some(2),
        "a standing count that differs refuses"
    );
    let stderr = String::from_utf8(output.stderr).expect("standard error is text");
    assert_eq!(
        stderr,
        "hookdoctor error: session labels do not match the session files\n"
    );
    assert!(
        !dir.join("report.json").exists(),
        "the refused count writes nothing"
    );
    #[cfg(unix)]
    {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let output = Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
            .arg("--config")
            .arg(dir.join("settings.json"))
            .arg("--session")
            .arg(dir.join("first.jsonl"))
            .arg("--session")
            .arg(dir.join("second.jsonl"))
            .arg("--session-label")
            .arg(OsString::from_vec(b"lab\xffel".to_vec()))
            .arg("--output")
            .arg(dir.join("report.json"))
            .arg("--report")
            .arg(dir.join("report.md"))
            .output()
            .expect("the binary runs");
        assert_eq!(
            output.status.code(),
            Some(2),
            "a standing count that differs refuses ahead of the label reading"
        );
        let stderr = String::from_utf8(output.stderr).expect("standard error is text");
        assert_eq!(
            stderr,
            "hookdoctor error: session labels do not match the session files\n"
        );
        assert!(
            !dir.join("report.json").exists(),
            "the refused count writes nothing"
        );
    }
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The door write helpers of the pins of slice 38. The
/// recorded synthetic configuration and session stand in the
/// pin directory, and each run drives the binary there, so a
/// pin hands the door the path words it chooses and reads
/// the answer in the files the run leaves standing or in
/// the refusal it speaks.
fn dw_dir(name: &str) -> PathBuf {
    let dir = pin_dir(name);
    let settings = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-settings.json",
    );
    let session = recorded_input(
        "deterministic outputs over the examples",
        "synthetic-session.jsonl",
    );
    std::fs::write(dir.join("settings.json"), settings.as_bytes())
        .expect("the configuration stands");
    std::fs::write(dir.join("session.jsonl"), session.as_bytes()).expect("the session stands");
    dir
}

fn dw_run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_hookdoctor"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the binary runs")
}

fn dw_path(dir: &Path, name: &str) -> String {
    dir.join(name)
        .to_str()
        .expect("a pin directory path is text")
        .to_string()
}

fn dw_completes(output: &std::process::Output) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "a writing run exits with code 0"
    );
    assert!(
        output.stdout.is_empty(),
        "a writing run writes nothing to standard output"
    );
    assert!(
        output.stderr.is_empty(),
        "a writing run writes nothing to standard error"
    );
}

fn dw_refuses_write(output: &std::process::Output) {
    assert_eq!(
        output.status.code(),
        Some(2),
        "a refused write exits with code 2"
    );
    let stderr = String::from_utf8(output.stderr.clone()).expect("standard error is text");
    assert_eq!(
        stderr, "hookdoctor error: an output could not be written\n",
        "a refused write speaks the one wording"
    );
    assert!(
        output.stdout.is_empty(),
        "a refused write writes nothing to standard output"
    );
}

/// The creation pin of obligation DW-2. The door creates
/// the missing parents of its output and of its report at
/// one level in separate trees and at the foot of missing
/// chains and inside one tree the two writes share, and
/// each file stands with its rendered content whole, the
/// content standing identical at every seat because the
/// one examination renders it.
#[test]
fn test_the_door_creates_the_missing_parents_of_its_output_and_its_report_at_one_level_and_at_depth_and_in_a_shared_tree(
) {
    let dir = dw_dir("hookdoctor-cli-dw-creation");
    let _scratch = ScratchDir::hold(&dir);
    let settings = dw_path(&dir, "settings.json");
    let session = dw_path(&dir, "session.jsonl");
    let one_output = dw_path(&dir, "one-a/out.json");
    let one_report = dw_path(&dir, "one-b/report.md");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &one_output,
            "--report",
            &one_report,
        ],
    );
    dw_completes(&run);
    let output_bytes = std::fs::read(dir.join("one-a/out.json")).expect("the output stands");
    let report_bytes = std::fs::read(dir.join("one-b/report.md")).expect("the report stands");
    assert!(
        !output_bytes.is_empty() && !report_bytes.is_empty(),
        "the created parents carry the rendered files whole"
    );
    let deep_output = dw_path(&dir, "deep-a/b/c/out.json");
    let deep_report = dw_path(&dir, "deep-x/y/z/report.md");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &deep_output,
            "--report",
            &deep_report,
        ],
    );
    dw_completes(&run);
    assert_eq!(
        std::fs::read(dir.join("deep-a/b/c/out.json")).expect("the deep output stands"),
        output_bytes,
        "the output at depth carries the same rendered content"
    );
    assert_eq!(
        std::fs::read(dir.join("deep-x/y/z/report.md")).expect("the deep report stands"),
        report_bytes,
        "the report at depth carries the same rendered content"
    );
    let shared_output = dw_path(&dir, "shared/out.json");
    let shared_report = dw_path(&dir, "shared/report.md");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &shared_output,
            "--report",
            &shared_report,
        ],
    );
    dw_completes(&run);
    assert_eq!(
        std::fs::read(dir.join("shared/out.json")).expect("the shared output stands"),
        output_bytes,
        "the output in the shared tree carries the same rendered content"
    );
    assert_eq!(
        std::fs::read(dir.join("shared/report.md")).expect("the shared report stands"),
        report_bytes,
        "the report in the shared tree carries the same rendered content"
    );
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The evidence creation pin of obligation DW-2. The
/// creation reaches the third seat of the door, the
/// evidence write standing under its flag, at the foot of
/// a missing chain beside an output and a report that
/// stand flat.
#[test]
fn test_the_door_creates_the_missing_parents_of_its_evidence_at_depth() {
    let dir = dw_dir("hookdoctor-cli-dw-evidence");
    let _scratch = ScratchDir::hold(&dir);
    let settings = dw_path(&dir, "settings.json");
    let session = dw_path(&dir, "session.jsonl");
    let output = dw_path(&dir, "out.json");
    let report = dw_path(&dir, "report.md");
    let evidence = dw_path(&dir, "ev/deep/evidence.json");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &output,
            "--report",
            &report,
            "--evidence",
            &evidence,
        ],
    );
    dw_completes(&run);
    let evidence_bytes =
        std::fs::read(dir.join("ev/deep/evidence.json")).expect("the evidence stands");
    assert!(
        !evidence_bytes.is_empty(),
        "the created parents carry the rendered evidence whole"
    );
    assert!(dir.join("out.json").is_file(), "the output stands flat");
    assert!(dir.join("report.md").is_file(), "the report stands flat");
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The bare name pin of obligation DW-3. A bare file name
/// carries the empty parent, and the door writes it into
/// the working directory the run stands in. The pin fences
/// the standing and not the empty parent guard of the
/// write, because the creation call the guard stands ahead
/// of succeeds on an empty path as well, so no pin can
/// fail on the guard alone.
#[test]
fn test_the_door_writes_a_bare_file_name_into_the_working_directory() {
    let dir = dw_dir("hookdoctor-cli-dw-bare");
    let _scratch = ScratchDir::hold(&dir);
    let run = dw_run(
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
        ],
    );
    dw_completes(&run);
    assert!(
        dir.join("out.json").is_file(),
        "the bare output name lands in the working directory"
    );
    assert!(
        dir.join("report.md").is_file(),
        "the bare report name lands in the working directory"
    );
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The blocked parent pin of obligation DW-4. A component
/// of the parent path standing as a regular file refuses
/// the write under the one wording, at the head of the
/// output chain and at the head of the report chain with
/// the blocked component standing over a further component
/// below it, and no file stands created at the refused
/// path.
#[test]
fn test_the_door_refuses_where_a_parent_of_its_output_or_its_report_stands_as_a_file() {
    let dir = dw_dir("hookdoctor-cli-dw-blocked");
    let _scratch = ScratchDir::hold(&dir);
    let settings = dw_path(&dir, "settings.json");
    let session = dw_path(&dir, "session.jsonl");
    std::fs::write(
        dir.join("blocker"),
        "a file standing where a parent is asked",
    )
    .expect("the blocking file stands");
    let blocked_output = dw_path(&dir, "blocker/out.json");
    let flat_report = dw_path(&dir, "report.md");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &blocked_output,
            "--report",
            &flat_report,
        ],
    );
    dw_refuses_write(&run);
    assert!(
        !dir.join("blocker/out.json").exists(),
        "no file stands created at the refused output path"
    );
    let flat_output = dw_path(&dir, "out.json");
    let blocked_report = dw_path(&dir, "blocker/sub/report.md");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &flat_output,
            "--report",
            &blocked_report,
        ],
    );
    dw_refuses_write(&run);
    assert!(
        !dir.join("blocker/sub/report.md").exists(),
        "no file stands created at the refused report path"
    );
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The directory path pin of obligation DW-4. A path
/// standing as a directory refuses its own write under
/// the one wording, and the directory stands as it stood.
#[test]
fn test_the_door_refuses_where_its_output_path_stands_as_a_directory() {
    let dir = dw_dir("hookdoctor-cli-dw-dirpath");
    let _scratch = ScratchDir::hold(&dir);
    let settings = dw_path(&dir, "settings.json");
    let session = dw_path(&dir, "session.jsonl");
    std::fs::create_dir_all(dir.join("outdir")).expect("the standing directory stands");
    let output = dw_path(&dir, "outdir");
    let report = dw_path(&dir, "report.md");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &output,
            "--report",
            &report,
        ],
    );
    dw_refuses_write(&run);
    assert!(
        dir.join("outdir").is_dir(),
        "the directory stands as it stood"
    );
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}

/// The partial standing pin of obligation DW-5. A refusal
/// at a later write leaves every earlier file standing
/// written with its content whole, the report blocked
/// after the output writes and the evidence blocked after
/// the output and the report write, and the run removes
/// nothing and alters nothing it already wrote.
#[test]
fn test_the_door_leaves_the_earlier_files_standing_where_a_later_write_is_refused() {
    let dir = dw_dir("hookdoctor-cli-dw-partial");
    let _scratch = ScratchDir::hold(&dir);
    let settings = dw_path(&dir, "settings.json");
    let session = dw_path(&dir, "session.jsonl");
    std::fs::create_dir_all(dir.join("control")).expect("the control directory stands");
    let control_output = dw_path(&dir, "control/out.json");
    let control_report = dw_path(&dir, "control/report.md");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &control_output,
            "--report",
            &control_report,
        ],
    );
    dw_completes(&run);
    let output_bytes =
        std::fs::read(dir.join("control/out.json")).expect("the control output stands");
    let report_bytes =
        std::fs::read(dir.join("control/report.md")).expect("the control report stands");
    std::fs::write(
        dir.join("blocker"),
        "a file standing where a parent is asked",
    )
    .expect("the blocking file stands");
    let output = dw_path(&dir, "out.json");
    let blocked_report = dw_path(&dir, "blocker/report.md");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &output,
            "--report",
            &blocked_report,
        ],
    );
    dw_refuses_write(&run);
    assert_eq!(
        std::fs::read(dir.join("out.json")).expect("the earlier output stands"),
        output_bytes,
        "the earlier output stands written with its content whole"
    );
    let report = dw_path(&dir, "report.md");
    let blocked_evidence = dw_path(&dir, "blocker/evidence.json");
    let run = dw_run(
        &dir,
        &[
            "--config",
            &settings,
            "--session",
            &session,
            "--output",
            &output,
            "--report",
            &report,
            "--evidence",
            &blocked_evidence,
        ],
    );
    dw_refuses_write(&run);
    assert_eq!(
        std::fs::read(dir.join("out.json")).expect("the earlier output stands"),
        output_bytes,
        "the earlier output stands written with its content whole"
    );
    assert_eq!(
        std::fs::read(dir.join("report.md")).expect("the earlier report stands"),
        report_bytes,
        "the earlier report stands written with its content whole"
    );
    std::fs::remove_dir_all(&dir).expect("a pin directory clears");
}
