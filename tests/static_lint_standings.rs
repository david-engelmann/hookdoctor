//! Contract standings for Slice HD-3 obligations LN-1 through LN-6.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hookdoctor::jsonvalue::{parse_json, JsonValue};
use hookdoctor::lint::{
    build_lint_report, detect_harness, known_events, lint_config_file, lint_config_text,
    load_cursor_hooks, load_gemini_hooks, parse_cursor_hooks, parse_cursor_hooks_text,
    parse_gemini_hooks, parse_gemini_hooks_text, render_lint_human, to_static_findings,
    HarnessKind, LINT_FORMAT,
};
use hookdoctor::render_json;
use hookdoctor::v2::{
    build_evidence_v2, build_report_v2, parse_hooks_v2_text, render_markdown_v2,
    validate_evidence_v2, validate_markdown_v2, validate_report_v2, ConfigLayer, HookType,
    StaticFinding, StaticSeverity, EVIDENCE_FORMAT_V2, REPORT_FORMAT_V2,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("hookdoctor_hd3_{label}_{pid}_{id}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("temp dir creates");
        TempDir { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("parent directories create");
    }
    std::fs::write(path, content).expect("file writes");
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let perms = std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(path, perms).expect("permissions update");
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) {}

fn object_keys(value: &JsonValue) -> Vec<&str> {
    value
        .as_object()
        .expect("value is a JSON object")
        .iter()
        .map(|(k, _)| k.as_str())
        .collect()
}

#[test]
fn test_ln1_detect_harness_prefers_explicit_and_maps_paths_without_guessing() {
    assert_eq!(HarnessKind::Claude.as_str(), "claude");
    assert_eq!(HarnessKind::Cursor.as_str(), "cursor");
    assert_eq!(HarnessKind::Gemini.as_str(), "gemini");
    assert_eq!(HarnessKind::parse("claude"), Ok(HarnessKind::Claude));
    assert_eq!(HarnessKind::parse("cursor"), Ok(HarnessKind::Cursor));
    assert_eq!(HarnessKind::parse("gemini"), Ok(HarnessKind::Gemini));
    assert!(HarnessKind::parse("windsurf").is_err());

    // Explicit harness always overrides path heuristics.
    assert_eq!(
        detect_harness(Path::new(".cursor/hooks.json"), Some(HarnessKind::Claude)),
        HarnessKind::Claude
    );
    assert_eq!(
        detect_harness(
            Path::new(".gemini/settings.json"),
            Some(HarnessKind::Cursor)
        ),
        HarnessKind::Cursor
    );
    assert_eq!(
        detect_harness(
            Path::new(".claude/settings.json"),
            Some(HarnessKind::Gemini)
        ),
        HarnessKind::Gemini
    );

    // Path detection normalizes separators and trailing segments.
    assert_eq!(
        detect_harness(Path::new(".cursor/hooks.json"), None),
        HarnessKind::Cursor
    );
    assert_eq!(
        detect_harness(Path::new("/repo/project/.cursor/hooks.json"), None),
        HarnessKind::Cursor
    );
    assert_eq!(
        detect_harness(Path::new(r"C:\repo\project\.cursor\hooks.json"), None),
        HarnessKind::Cursor
    );
    assert_eq!(
        detect_harness(Path::new("repo/.cursor/./hooks.json"), None),
        HarnessKind::Cursor
    );
    assert_eq!(
        detect_harness(Path::new(".gemini/settings.json"), None),
        HarnessKind::Gemini
    );
    assert_eq!(
        detect_harness(Path::new(r"C:\work\.gemini\settings.json"), None),
        HarnessKind::Gemini
    );

    // Non-matching or sibling-directory paths default to Claude.
    assert_eq!(
        detect_harness(Path::new(".claude/settings.json"), None),
        HarnessKind::Claude
    );
    assert_eq!(
        detect_harness(Path::new("not.cursor/hooks.json"), None),
        HarnessKind::Claude
    );
    assert_eq!(
        detect_harness(Path::new("not.gemini/settings.json"), None),
        HarnessKind::Claude
    );
    assert_eq!(
        detect_harness(Path::new(".cursor/settings.json"), None),
        HarnessKind::Claude
    );
    assert_eq!(
        detect_harness(Path::new(".gemini/hooks.json"), None),
        HarnessKind::Claude
    );
    assert_eq!(
        detect_harness(Path::new("hooks.json"), None),
        HarnessKind::Claude
    );

    // Never guesses Cursor from Cursor-shaped event names on an unknown path.
    let tmp = TempDir::new("ln1_no_guess");
    let config_path = tmp.path().join("custom/settings.json");
    write_file(
        &config_path,
        r#"{
  "hooks": {
    "beforeShellExecution": [
      { "hooks": [ { "command": "echo ok" } ] }
    ]
  }
}"#,
    );
    let (detected, findings) =
        lint_config_file(&config_path, None, tmp.path()).expect("lints as Claude");
    assert_eq!(detected, HarnessKind::Claude);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].code, "unknown-event");
    assert_eq!(findings[0].severity, StaticSeverity::Error);
    assert_eq!(findings[0].event.as_deref(), Some("beforeShellExecution"));
    assert_eq!(findings[0].suggestion, None);

    // lint_config_file auto-detects Cursor and Gemini from normalized paths and honors explicit override.
    let cursor_path = tmp.path().join(".cursor/hooks.json");
    write_file(
        &cursor_path,
        r#"{"version": 1, "hooks": {"beforeShellExecution": [{"command": "echo ok"}]}}"#,
    );
    let (cursor_detected, cursor_findings) =
        lint_config_file(&cursor_path, None, tmp.path()).expect("lints as Cursor");
    assert_eq!(cursor_detected, HarnessKind::Cursor);
    assert!(cursor_findings.is_empty());

    let gemini_path = tmp.path().join(".gemini/settings.json");
    write_file(
        &gemini_path,
        r#"{"hooks": {"BeforeTool": [{"matcher": "Bash", "hooks": [{"command": "echo ok"}]}]}}"#,
    );
    let (gemini_detected, gemini_findings) =
        lint_config_file(&gemini_path, None, tmp.path()).expect("lints as Gemini");
    assert_eq!(gemini_detected, HarnessKind::Gemini);
    assert!(gemini_findings.is_empty());

    let (forced_claude, forced_findings) =
        lint_config_file(&gemini_path, Some(HarnessKind::Claude), tmp.path())
            .expect("explicit override forces Claude");
    assert_eq!(forced_claude, HarnessKind::Claude);
    assert_eq!(forced_findings.len(), 1);
    assert_eq!(forced_findings[0].code, "unknown-event");
}

#[test]
fn test_ln2_cursor_config_parses_valid_hooks_and_refuses_malformed_documents() {
    let valid = r#"{
  "version": 1,
  "hooks": {
    "beforeShellExecution": [
      {
        "command": "./scripts/guard.sh",
        "matcher": "*",
        "timeout": 15,
        "failClosed": true,
        "loop_limit": 0
      },
      {
        "type": "prompt",
        "prompt": "Verify shell command safety",
        "matcher": "rm",
        "timeout": 10.5,
        "failClosed": false,
        "loop_limit": null
      }
    ],
    "stop": [
      {
        "type": "command",
        "command": "echo stopped",
        "loop_limit": 3
      }
    ]
  }
}"#;
    let parsed = parse_cursor_hooks_text(valid).expect("valid Cursor hooks parse");
    assert_eq!(parsed.len(), 3);

    assert_eq!(parsed[0].id, "beforeShellExecution:0");
    assert_eq!(parsed[0].event, "beforeShellExecution");
    assert_eq!(parsed[0].hook_type, HookType::Command);
    assert_eq!(parsed[0].command.as_deref(), Some("./scripts/guard.sh"));
    assert_eq!(parsed[0].target, "./scripts/guard.sh");
    assert_eq!(parsed[0].matcher.as_deref(), Some("*"));
    assert_eq!(parsed[0].timeout, Some(15.0));
    assert_eq!(parsed[0].fail_closed, Some(true));
    assert_eq!(parsed[0].loop_limit, Some(0));

    assert_eq!(parsed[1].id, "beforeShellExecution:1");
    assert_eq!(parsed[1].hook_type, HookType::Prompt);
    assert_eq!(parsed[1].command, None);
    assert_eq!(parsed[1].target, "Verify shell command safety");
    assert_eq!(parsed[1].matcher.as_deref(), Some("rm"));
    assert_eq!(parsed[1].timeout, Some(10.5));
    assert_eq!(parsed[1].fail_closed, Some(false));
    assert_eq!(parsed[1].loop_limit, None);

    assert_eq!(parsed[2].id, "stop:0");
    assert_eq!(parsed[2].loop_limit, Some(3));
    let v2_entry = parsed[1].to_v2_entry(ConfigLayer::Project);
    assert_eq!(v2_entry.hook_type, HookType::Prompt);
    assert_eq!(v2_entry.config_layer, ConfigLayer::Project);

    let tmp = TempDir::new("ln2_load_file");
    let cursor_file = tmp.path().join(".cursor/hooks.json");
    write_file(&cursor_file, valid);
    assert_eq!(
        load_cursor_hooks(&cursor_file).expect("load_cursor_hooks parses"),
        parsed
    );

    // Empty string matcher is accepted as a wildcard in Cursor.
    let empty_matcher_doc = r#"{"version": 1, "hooks": {"beforeShellExecution": [{"command": "echo ok", "matcher": ""}]}}"#;
    let empty_matcher_parsed =
        parse_cursor_hooks_text(empty_matcher_doc).expect("empty string matcher parses");
    assert_eq!(empty_matcher_parsed.len(), 1);
    assert_eq!(empty_matcher_parsed[0].matcher.as_deref(), Some(""));

    // Refusals for malformed Cursor documents.
    let bad_cases = [
        r#"{"version": 1, "version": 1, "hooks": {}}"#,
        r#"{"version": 1, "hooks": {"stop": [], "stop": []}}"#,
        r#"{"hooks": {}}"#,
        r#"{"version": 2, "hooks": {}}"#,
        r#"{"version": 1.0, "hooks": {}}"#,
        r#"{"version": "1", "hooks": {}}"#,
        r#"{"version": 1}"#,
        r#"{"version": 1, "hooks": []}"#,
        r#"{"version": 1, "hooks": {"stop": {}}}"#,
        r#"{"version": 1, "hooks": {"stop": ["bad"]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"type": "http", "url": "https://example.com"}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"type": "", "command": "echo hi"}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"type": 123, "command": "echo hi"}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"type": null, "command": "echo hi"}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": ""}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": 123}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"type": "prompt", "command": "echo hi"}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"type": "prompt", "prompt": ""}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"type": "prompt", "prompt": 123}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "matcher": null}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "matcher": 123}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "matcher": "[bad"}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "timeout": 0}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "timeout": -5}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "timeout": "10"}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "timeout": true}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "failClosed": "yes"}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "loop_limit": -1}]}}"#,
        r#"{"version": 1, "hooks": {"stop": [{"command": "echo hi", "loop_limit": 1.5}]}}"#,
    ];
    for (idx, doc) in bad_cases.iter().enumerate() {
        assert!(
            parse_cursor_hooks_text(doc).is_err(),
            "Cursor bad case {idx} should refuse: {doc}"
        );
    }

    // Non-finite float timeouts (NaN, Infinity, -Infinity) must refuse.
    for bad_timeout in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let doc = JsonValue::object(vec![
            ("version", JsonValue::Int(1)),
            (
                "hooks",
                JsonValue::object(vec![(
                    "stop",
                    JsonValue::List(vec![JsonValue::object(vec![
                        ("command", JsonValue::text("echo hi")),
                        ("timeout", JsonValue::Float(bad_timeout)),
                    ])]),
                )]),
            ),
        ]);
        assert!(
            parse_cursor_hooks(&doc).is_err(),
            "Cursor non-finite timeout {bad_timeout} should refuse"
        );
    }
}

#[test]
fn test_ln3_gemini_config_parses_valid_matcher_groups_and_refuses_malformed_documents() {
    let valid = r#"{
  "theme": "dark",
  "hooks": {
    "BeforeTool": [
      {
        "matcher": "Bash",
        "sequential": true,
        "hooks": [
          {
            "name": "bash-guard",
            "type": "command",
            "command": "./scripts/guard.sh",
            "timeout": 20
          },
          {
            "command": "echo fallback"
          }
        ]
      }
    ],
    "AfterTool": [
      {
        "matcher": "*",
        "hooks": [
          {
            "name": "audit-log",
            "type": "command",
            "command": "echo logged",
            "timeout": 5.5
          }
        ]
      }
    ]
  }
}"#;
    let parsed = parse_gemini_hooks_text(valid).expect("valid Gemini hooks parse");
    assert_eq!(parsed.len(), 3);

    assert_eq!(parsed[0].id, "BeforeTool:0:0");
    assert_eq!(parsed[0].event, "BeforeTool");
    assert_eq!(parsed[0].matcher.as_deref(), Some("Bash"));
    assert_eq!(parsed[0].sequential, Some(true));
    assert_eq!(parsed[0].name.as_deref(), Some("bash-guard"));
    assert_eq!(parsed[0].hook_type, HookType::Command);
    assert_eq!(parsed[0].command, "./scripts/guard.sh");
    assert_eq!(parsed[0].timeout, Some(20.0));

    assert_eq!(parsed[1].id, "BeforeTool:0:1");
    assert_eq!(parsed[1].name, None);
    assert_eq!(parsed[1].timeout, None);

    assert_eq!(parsed[2].id, "AfterTool:0:0");
    assert_eq!(parsed[2].matcher.as_deref(), Some("*"));
    assert_eq!(parsed[2].timeout, Some(5.5));
    let v2_entry = parsed[2].to_v2_entry(ConfigLayer::User);
    assert_eq!(v2_entry.command.as_deref(), Some("echo logged"));
    assert_eq!(v2_entry.config_layer, ConfigLayer::User);

    let tmp = TempDir::new("ln3_load_file");
    let gemini_file = tmp.path().join(".gemini/settings.json");
    write_file(&gemini_file, valid);
    assert_eq!(
        load_gemini_hooks(&gemini_file).expect("load_gemini_hooks parses"),
        parsed
    );

    // Absent or null hooks section is accepted as empty.
    assert!(parse_gemini_hooks_text(r#"{"theme": "dark"}"#)
        .expect("missing hooks is empty")
        .is_empty());
    assert!(parse_gemini_hooks_text(r#"{"hooks": null}"#)
        .expect("null hooks is empty")
        .is_empty());

    // Null and empty string matchers are accepted as wildcards in Gemini.
    let gemini_wild_doc = r#"{
  "hooks": {
    "BeforeTool": [
      { "matcher": null, "hooks": [ { "command": "echo null_wild" } ] },
      { "matcher": "", "hooks": [ { "command": "echo empty_wild" } ] }
    ]
  }
}"#;
    let gemini_wild = parse_gemini_hooks_text(gemini_wild_doc).expect("wild matchers parse");
    assert_eq!(gemini_wild.len(), 2);
    assert_eq!(gemini_wild[0].matcher, None);
    assert_eq!(gemini_wild[1].matcher.as_deref(), Some(""));

    // Refusals for malformed Gemini documents.
    let bad_cases = [
        r#"{"hooks": {}, "hooks": {}}"#,
        r#"{"hooks": []}"#,
        r#"{"hooks": {"BeforeTool": {}}}"#,
        r#"{"hooks": {"BeforeTool": ["bad"]}}"#,
        r#"{"hooks": {"BeforeTool": [{}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": "bad"}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"matcher": 42, "hooks": []}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"matcher": "(bad", "hooks": []}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"sequential": "true", "hooks": []}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": ["bad"]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"name": "", "command": "echo hi"}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"name": 7, "command": "echo hi"}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"type": "http", "command": "echo hi"}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"type": "", "command": "echo hi"}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"type": 123, "command": "echo hi"}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"type": null, "command": "echo hi"}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"type": "command"}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"type": "command", "command": ""}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"command": "echo hi", "timeout": 0}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"command": "echo hi", "timeout": -3}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"command": "echo hi", "timeout": "10"}]}]}}"#,
        r#"{"hooks": {"BeforeTool": [{"hooks": [{"command": "echo hi", "timeout": true}]}]}}"#,
    ];
    for (idx, doc) in bad_cases.iter().enumerate() {
        assert!(
            parse_gemini_hooks_text(doc).is_err(),
            "Gemini bad case {idx} should refuse: {doc}"
        );
    }

    // Non-finite float timeouts (NaN, Infinity, -Infinity) must refuse.
    for bad_timeout in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let doc = JsonValue::object(vec![(
            "hooks",
            JsonValue::object(vec![(
                "BeforeTool",
                JsonValue::List(vec![JsonValue::object(vec![(
                    "hooks",
                    JsonValue::List(vec![JsonValue::object(vec![
                        ("command", JsonValue::text("echo hi")),
                        ("timeout", JsonValue::Float(bad_timeout)),
                    ])]),
                )])]),
            )]),
        )]);
        assert!(
            parse_gemini_hooks(&doc).is_err(),
            "Gemini non-finite timeout {bad_timeout} should refuse"
        );
    }
}

#[test]
fn test_ln4_unknown_event_suggests_closest_within_distance_two_with_tie_break() {
    let tmp = TempDir::new("ln4_unknown_event");

    // Claude unknown events, including distance 1, distance 2 lexicographic tie-break, distance 3, and distant names.
    let claude_doc = r#"{
  "hooks": {
    "PreToolUs": [ { "hooks": [ { "command": "echo a" } ] } ],
    "PsetCompact": [ { "hooks": [ { "command": "echo b" } ] } ],
    "PreTool": [ { "hooks": [ { "command": "echo dist3" } ] } ],
    "TotallyUnknownEvent": [ { "hooks": [ { "command": "echo c" } ] } ]
  }
}"#;
    let claude_findings = lint_config_text(
        claude_doc,
        HarnessKind::Claude,
        Some(".claude/settings.json"),
        tmp.path(),
    )
    .expect("Claude lint succeeds");
    assert_eq!(claude_findings.len(), 4);
    assert_eq!(claude_findings[0].code, "unknown-event");
    assert_eq!(claude_findings[0].severity, StaticSeverity::Error);
    assert_eq!(claude_findings[0].event.as_deref(), Some("PreToolUs"));
    assert_eq!(claude_findings[0].suggestion.as_deref(), Some("PreToolUse"));

    // PsetCompact has Levenshtein distance 2 to both PostCompact and PreCompact.
    // Lexicographic tie-break must select PostCompact deterministically.
    assert_eq!(claude_findings[1].code, "unknown-event");
    assert_eq!(claude_findings[1].event.as_deref(), Some("PsetCompact"));
    assert_eq!(
        claude_findings[1].suggestion.as_deref(),
        Some("PostCompact")
    );

    // PreTool has Levenshtein distance 3 from PreToolUse so suggestion must be None.
    assert_eq!(claude_findings[2].code, "unknown-event");
    assert_eq!(claude_findings[2].event.as_deref(), Some("PreTool"));
    assert_eq!(claude_findings[2].suggestion, None);

    assert_eq!(claude_findings[3].code, "unknown-event");
    assert_eq!(
        claude_findings[3].event.as_deref(),
        Some("TotallyUnknownEvent")
    );
    assert_eq!(claude_findings[3].suggestion, None);

    // Every recognized Claude event passes cleanly.
    let all_claude = format!(
        r#"{{"hooks": {{{}}}}}"#,
        known_events(HarnessKind::Claude)
            .iter()
            .map(|ev| format!(r#""{ev}": [{{"hooks": [{{"command": "echo ok"}}]}}]"#))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert!(
        lint_config_text(&all_claude, HarnessKind::Claude, None, tmp.path())
            .expect("all Claude events lint")
            .is_empty()
    );

    // Cursor unknown events where beforeShellExec has distance 5 (> 2) so suggestion is None.
    let cursor_doc = r#"{
  "version": 1,
  "hooks": {
    "beforeShellExec": [ { "command": "echo a" } ],
    "beforeShellExecutio": [ { "command": "echo b" } ],
    "stops": [ { "command": "echo c" } ]
  }
}"#;
    let cursor_findings = lint_config_text(
        cursor_doc,
        HarnessKind::Cursor,
        Some(".cursor/hooks.json"),
        tmp.path(),
    )
    .expect("Cursor lint succeeds");
    assert_eq!(cursor_findings.len(), 3);
    assert_eq!(cursor_findings[0].event.as_deref(), Some("beforeShellExec"));
    assert_eq!(cursor_findings[0].suggestion, None);
    assert_eq!(
        cursor_findings[1].suggestion.as_deref(),
        Some("beforeShellExecution")
    );
    assert_eq!(cursor_findings[2].suggestion.as_deref(), Some("stop"));

    let all_cursor = format!(
        r#"{{"version": 1, "hooks": {{{}}}}}"#,
        known_events(HarnessKind::Cursor)
            .iter()
            .map(|ev| format!(r#""{ev}": [{{"command": "echo ok"}}]"#))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert!(
        lint_config_text(&all_cursor, HarnessKind::Cursor, None, tmp.path())
            .expect("all Cursor events lint")
            .is_empty()
    );

    // Gemini unknown events.
    let gemini_doc = r#"{
  "hooks": {
    "BeforeTol": [ { "hooks": [ { "command": "echo a" } ] } ],
    "UnknownGeminiHook": [ { "hooks": [ { "command": "echo b" } ] } ]
  }
}"#;
    let gemini_findings = lint_config_text(
        gemini_doc,
        HarnessKind::Gemini,
        Some(".gemini/settings.json"),
        tmp.path(),
    )
    .expect("Gemini lint succeeds");
    assert_eq!(gemini_findings.len(), 2);
    assert_eq!(gemini_findings[0].suggestion.as_deref(), Some("BeforeTool"));
    assert_eq!(gemini_findings[1].suggestion, None);

    let all_gemini = format!(
        r#"{{"hooks": {{{}}}}}"#,
        known_events(HarnessKind::Gemini)
            .iter()
            .map(|ev| format!(r#""{ev}": [{{"hooks": [{{"command": "echo ok"}}]}}]"#))
            .collect::<Vec<_>>()
            .join(", ")
    );
    assert!(
        lint_config_text(&all_gemini, HarnessKind::Gemini, None, tmp.path())
            .expect("all Gemini events lint")
            .is_empty()
    );
}

#[test]
fn test_ln4_missing_script_handles_quotes_prefixes_project_dir_and_blocks_escapes() {
    let outer = TempDir::new("ln4_missing_script");
    let project_root = outer.path().join("repo");
    std::fs::create_dir_all(&project_root).expect("project root creates");

    // Stage a real executable file OUTSIDE project_root to verify escape confinement.
    let outside_script = outer.path().join("outside.sh");
    write_file(&outside_script, "#!/bin/sh\necho outside\n");
    set_mode(&outside_script, 0o755);

    // Stage real executable scripts INSIDE project_root.
    let existing_scripts = [
        project_root.join("scripts/check.py"),
        project_root.join(".claude/hooks/my guard.sh"),
        project_root.join(".cursor/hooks/verify.sh"),
        project_root.join(".gemini/hooks/audit.sh"),
        project_root.join("hooks/project dir script.sh"),
    ];
    for script in &existing_scripts {
        write_file(script, "#!/bin/sh\necho ok\n");
        set_mode(script, 0o755);
    }

    // All valid local script invocations and non-local commands must produce zero findings.
    let clean_doc = r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "command": "FOO=1 BAR=2 uv run ./scripts/check.py" },
          { "command": "bash \".claude/hooks/my guard.sh\"" },
          { "command": "sh '.claude/hooks/my guard.sh'" },
          { "command": "env FOO=1 python3 ./scripts/check.py" },
          { "command": "python ./scripts/check.py" },
          { "command": "node ./scripts/check.py" },
          { "command": "\"$CLAUDE_PROJECT_DIR/hooks/project dir script.sh\" --strict" },
          { "command": "\"${CLAUDE_PROJECT_DIR}/hooks/project dir script.sh\"" },
          { "command": ".cursor/hooks/verify.sh" },
          { "command": ".gemini/hooks/audit.sh" },
          { "command": "jq ." },
          { "command": "sh -c \"echo inline\"" },
          { "command": "sh -ec \"./scripts/check.sh && echo done\"" },
          { "command": "bash -lc \"./scripts/check.sh --strict\"" },
          { "command": "sh -s ./scripts/missing_stdin_arg.sh" },
          { "command": "python3 -m json.tool" },
          { "command": "env -S \"env -S echo ok\"" },
          { "command": "\"$CURSOR_PROJECT_DIR/hooks/project dir script.sh\"" },
          { "command": "\"${GEMINI_PROJECT_DIR}/hooks/project dir script.sh\"" }
        ]
      }
    ]
  }
}"#;
    let clean_findings = lint_config_text(clean_doc, HarnessKind::Claude, None, &project_root)
        .expect("clean scripts lint");
    assert!(
        clean_findings.is_empty(),
        "expected zero findings for valid scripts, got {clean_findings:?}"
    );

    // Missing scripts, directory targets, shell option flags, and parent-directory escapes must all emit missing-script errors.
    let bad_doc = r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "command": "./scripts/missing.sh" },
          { "command": "FOO=1 uv run ./scripts/missing.py" },
          { "command": "bash \".claude/hooks/missing guard.sh\"" },
          { "command": "$CLAUDE_PROJECT_DIR/hooks/missing.sh" },
          { "command": "${CLAUDE_PROJECT_DIR}/hooks/missing.sh" },
          { "command": "$CURSOR_PROJECT_DIR/hooks/missing.sh" },
          { "command": "$GEMINI_PROJECT_DIR/hooks/missing.sh" },
          { "command": ".cursor/hooks/missing.sh" },
          { "command": ".gemini/hooks/missing.sh" },
          { "command": ".\\scripts\\missing.sh" },
          { "command": "bash -o pipefail ./scripts/missing1.sh" },
          { "command": "python3 -W ignore ./scripts/missing2.py" },
          { "command": "node -r dotenv/config ./scripts/missing3.js" },
          { "command": "env -S \"python3 ./scripts/missing4.py\"" },
          { "command": "uv run env FOO=1 ./scripts/missing5.py" },
          { "command": "./scripts" },
          { "command": "./" },
          { "command": "$CLAUDE_PROJECT_DIR/" },
          { "command": "../outside.sh" },
          { "command": "./../outside.sh" },
          { "command": "./../../etc/passwd" },
          { "command": "$CLAUDE_PROJECT_DIR/../outside.sh" },
          { "command": "${CLAUDE_PROJECT_DIR}/hooks/../../outside.sh" },
          { "command": ".claude/../../outside.sh" },
          { "command": "./nonexistent/../../outside.sh" }
        ]
      }
    ]
  }
}"#;
    let bad_findings = lint_config_text(bad_doc, HarnessKind::Claude, None, &project_root)
        .expect("missing and escaping scripts lint");
    assert_eq!(bad_findings.len(), 25);
    for finding in &bad_findings {
        assert_eq!(finding.code, "missing-script");
        assert_eq!(finding.severity, StaticSeverity::Error);
    }
    // Verify the three directory targets explicitly report directories.
    for finding in &bad_findings[15..18] {
        assert!(
            finding
                .message
                .contains("is a directory under project root"),
            "expected directory message, got {}",
            finding.message
        );
    }
    // Verify the seven escape findings explicitly report escaping project root.
    for finding in &bad_findings[18..25] {
        assert!(
            finding.message.contains("escapes project root"),
            "expected escape message, got {}",
            finding.message
        );
    }

    // On Unix, verify symlink confinement, symlink plus parent traversal, dangling symlinks, and colon filenames.
    #[cfg(unix)]
    {
        let escape_link = project_root.join("scripts/escape_link.sh");
        std::os::unix::fs::symlink(&outside_script, &escape_link).expect("escape symlink creates");

        // Valid in-root symlink to an existing executable script.
        let good_link = project_root.join("scripts/good_link.sh");
        std::os::unix::fs::symlink(project_root.join("scripts/check.py"), &good_link)
            .expect("good symlink creates");

        // Valid Unix filename containing a colon at project root must not trigger drive-letter escape.
        let colon_script = project_root.join("a:hook.sh");
        write_file(&colon_script, "#!/bin/sh\necho colon\n");
        set_mode(&colon_script, 0o755);

        // Symlink inside repo pointing to an outside directory, followed by parent traversal.
        let outside_inner = outer.path().join("outside_dir/inner");
        std::fs::create_dir_all(&outside_inner).expect("outside inner dir creates");
        let outside_evil = outer.path().join("outside_dir/evil.sh");
        write_file(&outside_evil, "#!/bin/sh\necho evil\n");
        set_mode(&outside_evil, 0o755);
        std::fs::create_dir_all(project_root.join("sub")).expect("sub dir creates");
        std::os::unix::fs::symlink(&outside_inner, project_root.join("sub/link"))
            .expect("escape dir symlink creates");

        // In-root symlink to a nested directory followed by parent traversal to a real in-root script.
        let deep_nested = project_root.join("deep/nested");
        std::fs::create_dir_all(&deep_nested).expect("deep nested dir creates");
        let deep_real = project_root.join("deep/real.sh");
        write_file(&deep_real, "#!/bin/sh\necho real\n");
        set_mode(&deep_real, 0o755);
        std::os::unix::fs::symlink(&deep_nested, project_root.join("sub/inlink"))
            .expect("in-root dir symlink creates");

        // Dangling symlink pointing outside project root versus dangling symlink staying inside project root.
        std::os::unix::fs::symlink(
            "../../outside/nope.sh",
            project_root.join("scripts/dangling_escape.sh"),
        )
        .expect("dangling escape symlink creates");
        std::os::unix::fs::symlink("./nope.sh", project_root.join("scripts/dangling_local.sh"))
            .expect("dangling local symlink creates");

        let unix_clean_doc = r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "command": "./scripts/good_link.sh" },
          { "command": "./a:hook.sh" },
          { "command": "./sub/inlink/../real.sh" }
        ]
      }
    ]
  }
}"#;
        let unix_clean_findings =
            lint_config_text(unix_clean_doc, HarnessKind::Claude, None, &project_root)
                .expect("unix clean symlink cases lint");
        assert!(
            unix_clean_findings.is_empty(),
            "expected zero findings for valid unix paths, got {unix_clean_findings:?}"
        );

        let unix_bad_doc = r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "command": "./scripts/escape_link.sh" },
          { "command": "./sub/link/../evil.sh" },
          { "command": "./scripts/dangling_escape.sh" },
          { "command": "./scripts/dangling_local.sh" }
        ]
      }
    ]
  }
}"#;
        let unix_bad_findings =
            lint_config_text(unix_bad_doc, HarnessKind::Claude, None, &project_root)
                .expect("unix bad symlink cases lint");
        assert_eq!(unix_bad_findings.len(), 4);
        for finding in &unix_bad_findings {
            assert_eq!(finding.code, "missing-script");
            assert_eq!(finding.severity, StaticSeverity::Error);
        }
        assert!(unix_bad_findings[0]
            .message
            .contains("escapes project root"));
        assert!(unix_bad_findings[1]
            .message
            .contains("escapes project root"));
        assert!(unix_bad_findings[2]
            .message
            .contains("escapes project root"));
        assert!(unix_bad_findings[3].message.contains("does not exist"));
    }
}

#[test]
fn test_ln4_http_url_timeout_and_unix_executable_rules_fire_at_edges() {
    let tmp = TempDir::new("ln4_http_and_exec");

    // HTTP URL validation and timeout rules.
    let http_doc = r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "type": "http", "url": "https://hooks.example.com/audit", "timeout": 10 },
          { "type": "http", "url": "HTTPS://example.com/hook", "timeout": 10 },
          { "type": "http", "url": "http://127.0.0.1:8080/hook", "timeout": 5 },
          { "type": "http", "url": "http://[::1]:8080/hook", "timeout": 5 },
          { "type": "http", "url": "https://hooks.example.com/no-timeout" },
          { "type": "http", "url": "ftp://example.com/hook", "timeout": 5 },
          { "type": "http", "url": "not-a-url", "timeout": 5 },
          { "type": "http", "url": "https://", "timeout": 5 },
          { "type": "http", "url": "https:///path", "timeout": 5 },
          { "type": "http", "url": "http://:8080/hook", "timeout": 5 },
          { "type": "http", "url": "https://exa mple.com/hook", "timeout": 5 },
          { "type": "http", "url": "https://example.com/a b", "timeout": 5 },
          { "type": "http", "url": "http://example.com:abc/hook", "timeout": 5 },
          { "type": "http", "url": "https://example.com/hook\u0000", "timeout": 5 },
          { "type": "http", "url": "https://example.com/\u001bhook", "timeout": 5 },
          { "type": "http", "url": "https://example.com/\u0007hook", "timeout": 5 },
          { "type": "http", "url": "http://example.com:0/hook", "timeout": 5 },
          { "type": "http", "url": "http://example.com:99999/hook", "timeout": 5 },
          { "type": "http", "url": "http://example.com:99999999999999999999/hook", "timeout": 5 },
          { "type": "http", "url": "http://[not_an_ipv6]/hook", "timeout": 5 },
          { "type": "http", "url": "https://]/hook", "timeout": 5 },
          { "type": "http", "url": "https://a<b>c/hook", "timeout": 5 },
          { "type": "prompt", "prompt": "No timeout needed here" },
          { "type": "agent", "prompt": "No timeout needed here" },
          { "type": "mcp_tool", "mcp_tool": "audit.record" }
        ]
      }
    ]
  }
}"#;
    let http_findings =
        lint_config_text(http_doc, HarnessKind::Claude, None, tmp.path()).expect("http lints");
    let invalid_urls: Vec<_> = http_findings
        .iter()
        .filter(|f| f.code == "invalid-http-url")
        .collect();
    let missing_timeouts: Vec<_> = http_findings
        .iter()
        .filter(|f| f.code == "missing-http-timeout")
        .collect();

    assert_eq!(invalid_urls.len(), 17);
    for finding in &invalid_urls {
        assert_eq!(finding.severity, StaticSeverity::Error);
    }
    assert_eq!(missing_timeouts.len(), 1);
    assert_eq!(missing_timeouts[0].severity, StaticSeverity::Warning);
    assert_eq!(
        missing_timeouts[0].hook_id.as_deref(),
        Some("PreToolUse:0:4")
    );

    // Unix not-executable rule warns for 0o644 on direct invocation, keeps 0o755 clean, and keeps interpreter invocations clean.
    #[cfg(unix)]
    {
        let non_exec = tmp.path().join("scripts/non_exec.sh");
        let exec = tmp.path().join("scripts/exec.sh");
        write_file(&non_exec, "#!/bin/sh\necho nonexec\n");
        write_file(&exec, "#!/bin/sh\necho exec\n");
        set_mode(&non_exec, 0o644);
        set_mode(&exec, 0o755);

        let exec_doc = r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "command": "./scripts/non_exec.sh" },
          { "command": "env FOO=1 ./scripts/non_exec.sh" },
          { "command": "./scripts/exec.sh" },
          { "command": "sh ./scripts/non_exec.sh" },
          { "command": "bash ./scripts/non_exec.sh" },
          { "command": "python3 ./scripts/non_exec.sh" },
          { "command": "node ./scripts/non_exec.sh" },
          { "command": "uv run ./scripts/non_exec.sh" }
        ]
      }
    ]
  }
}"#;
        let exec_findings =
            lint_config_text(exec_doc, HarnessKind::Claude, None, tmp.path()).expect("exec lints");
        assert_eq!(exec_findings.len(), 2);
        assert_eq!(exec_findings[0].code, "not-executable");
        assert_eq!(exec_findings[0].severity, StaticSeverity::Warning);
        assert_eq!(exec_findings[0].hook_id.as_deref(), Some("PreToolUse:0:0"));
        assert_eq!(exec_findings[1].code, "not-executable");
        assert_eq!(exec_findings[1].severity, StaticSeverity::Warning);
        assert_eq!(exec_findings[1].hook_id.as_deref(), Some("PreToolUse:0:1"));
    }
}

#[test]
fn test_ln4_shadowed_matcher_and_unmatched_event_rules_across_all_harnesses() {
    let tmp = TempDir::new("ln4_shadow_and_unmatched");

    // Claude shadowed-blocking-matcher and matcher-on-unmatched-event.
    let claude_doc = r#"{
  "hooks": {
    "PreToolUse": [
      { "matcher": "*", "hooks": [ { "command": "echo first" } ] },
      { "matcher": "Bash", "hooks": [ { "command": "echo shadowed_by_star" } ] }
    ],
    "PostToolUse": [
      { "matcher": "Bash", "hooks": [ { "command": "echo a" }, { "command": "echo b" } ] },
      { "matcher": "Write", "hooks": [ { "command": "echo distinct" } ] },
      { "matcher": "Bash", "hooks": [ { "command": "echo duplicate" } ] },
      { "matcher": "*", "hooks": [ { "command": "echo wildcard_after_specific_ok" } ] }
    ],
    "PermissionRequest": [
      { "matcher": "", "hooks": [ { "command": "echo empty_wild" } ] },
      { "matcher": "Edit", "hooks": [ { "command": "echo shadowed_by_empty" } ] }
    ],
    "Notification": [
      { "hooks": [ { "command": "echo omitted_wild" } ] },
      { "matcher": "idle", "hooks": [ { "command": "echo shadowed_by_omitted" } ] }
    ],
    "Stop": [
      { "matcher": "Bash", "hooks": [ { "command": "echo bad_matcher" } ] }
    ],
    "UserPromptSubmit": [
      { "matcher": "Prompt", "hooks": [ { "command": "echo bad_matcher" } ] }
    ]
  }
}"#;
    let claude_findings = lint_config_text(claude_doc, HarnessKind::Claude, None, tmp.path())
        .expect("Claude shadow lints");
    let claude_codes: Vec<(&str, Option<&str>)> = claude_findings
        .iter()
        .map(|f| (f.code.as_str(), f.event.as_deref()))
        .collect();
    assert_eq!(
        claude_codes,
        vec![
            ("shadowed-blocking-matcher", Some("PreToolUse")),
            ("shadowed-blocking-matcher", Some("PostToolUse")),
            ("shadowed-blocking-matcher", Some("PermissionRequest")),
            ("shadowed-blocking-matcher", Some("Notification")),
            ("matcher-on-unmatched-event", Some("Stop")),
            ("matcher-on-unmatched-event", Some("UserPromptSubmit")),
        ]
    );
    for finding in &claude_findings {
        assert_eq!(finding.severity, StaticSeverity::Warning);
    }

    // Wildcards (omitted, "", "*") and multiple groups on Claude unmatched events must stay clean.
    // Earlier empty wildcard or empty identical matcher groups must not shadow later non-empty groups.
    let claude_clean_shadow_edges = r#"{
  "hooks": {
    "Stop": [
      { "matcher": "*", "hooks": [ { "command": "echo first" } ] },
      { "hooks": [ { "command": "echo second" } ] }
    ],
    "UserPromptSubmit": [
      { "matcher": "", "hooks": [ { "command": "echo ok" } ] },
      { "hooks": [ { "command": "echo second" } ] }
    ],
    "PreToolUse": [
      { "matcher": "*", "hooks": [] },
      { "matcher": "Bash", "hooks": [] },
      { "matcher": "Bash", "hooks": [ { "command": "echo active" } ] }
    ]
  }
}"#;
    assert!(lint_config_text(
        claude_clean_shadow_edges,
        HarnessKind::Claude,
        None,
        tmp.path()
    )
    .expect("empty groups and unmatched multi-group events stay clean")
    .is_empty());

    // Cursor multi-hook stop and matcherless beforeShellExecution must emit zero shadowed-blocking-matcher findings.
    let cursor_multi_clean = r#"{
  "version": 1,
  "hooks": {
    "stop": [
      { "command": "echo cleanup" },
      { "command": "echo notify" }
    ],
    "beforeShellExecution": [
      { "command": "echo audit_one" },
      { "command": "echo audit_two" }
    ]
  }
}"#;
    assert!(
        lint_config_text(cursor_multi_clean, HarnessKind::Cursor, None, tmp.path())
            .expect("Cursor multi-hook matcherless arrays stay clean")
            .is_empty()
    );

    // Cursor shadowed matchers (explicit wildcard or duplicate explicit matcher) and unmatched events.
    let cursor_doc = r#"{
  "version": 1,
  "hooks": {
    "beforeShellExecution": [
      { "matcher": "Bash", "command": "echo first" },
      { "matcher": "git", "command": "echo distinct" },
      { "matcher": "Bash", "command": "echo dup" }
    ],
    "afterFileEdit": [
      { "matcher": "*", "command": "echo all" },
      { "matcher": "rs", "command": "echo shadowed" }
    ],
    "beforeSubmitPrompt": [ { "matcher": "Bash", "command": "echo bad" } ],
    "stop": [ { "matcher": "Bash", "command": "echo bad" } ],
    "subagentStop": [ { "matcher": "Bash", "command": "echo bad" } ]
  }
}"#;
    let cursor_findings = lint_config_text(cursor_doc, HarnessKind::Cursor, None, tmp.path())
        .expect("Cursor shadow lints");
    let cursor_codes: Vec<(&str, Option<&str>)> = cursor_findings
        .iter()
        .map(|f| (f.code.as_str(), f.event.as_deref()))
        .collect();
    assert_eq!(
        cursor_codes,
        vec![
            ("shadowed-blocking-matcher", Some("beforeShellExecution")),
            ("shadowed-blocking-matcher", Some("afterFileEdit")),
            ("matcher-on-unmatched-event", Some("beforeSubmitPrompt")),
            ("matcher-on-unmatched-event", Some("stop")),
            ("matcher-on-unmatched-event", Some("subagentStop")),
        ]
    );
    assert!(cursor_findings[0]
        .message
        .contains("an earlier hook with matcher Bash shadows this hook"));
    assert!(cursor_findings[1]
        .message
        .contains("an earlier wildcard matcher unconditionally shadows this hook"));

    // Gemini multiple groups on unmatched events and empty earlier groups must stay clean.
    let gemini_clean_shadow_edges = r#"{
  "hooks": {
    "SessionStart": [
      { "hooks": [ { "command": "echo first" } ] },
      { "hooks": [ { "command": "echo second" } ] }
    ],
    "BeforeTool": [
      { "matcher": "*", "hooks": [] },
      { "matcher": "Bash", "hooks": [] },
      { "matcher": "Bash", "hooks": [ { "command": "echo active" } ] }
    ]
  }
}"#;
    assert!(lint_config_text(
        gemini_clean_shadow_edges,
        HarnessKind::Gemini,
        None,
        tmp.path()
    )
    .expect("Gemini unmatched multi-group and empty groups stay clean")
    .is_empty());

    // Gemini shadowed matchers and unmatched events.
    let gemini_doc = r#"{
  "hooks": {
    "BeforeTool": [
      { "matcher": "*", "hooks": [ { "command": "echo wild" } ] },
      { "matcher": "Bash", "hooks": [ { "command": "echo shadowed" } ] }
    ],
    "BeforeAgent": [ { "matcher": "Bash", "hooks": [ { "command": "echo bad" } ] } ],
    "AfterAgent": [ { "matcher": "Bash", "hooks": [ { "command": "echo bad" } ] } ],
    "SessionStart": [ { "matcher": "startup", "hooks": [ { "command": "echo bad" } ] } ],
    "SessionEnd": [ { "matcher": "exit", "hooks": [ { "command": "echo bad" } ] } ]
  }
}"#;
    let gemini_findings = lint_config_text(gemini_doc, HarnessKind::Gemini, None, tmp.path())
        .expect("Gemini shadow lints");
    let gemini_codes: Vec<(&str, Option<&str>)> = gemini_findings
        .iter()
        .map(|f| (f.code.as_str(), f.event.as_deref()))
        .collect();
    assert_eq!(
        gemini_codes,
        vec![
            ("shadowed-blocking-matcher", Some("BeforeTool")),
            ("matcher-on-unmatched-event", Some("BeforeAgent")),
            ("matcher-on-unmatched-event", Some("AfterAgent")),
            ("matcher-on-unmatched-event", Some("SessionStart")),
            ("matcher-on-unmatched-event", Some("SessionEnd")),
        ]
    );
}

#[test]
fn test_ln5_lint_report_json_human_output_and_v2_static_finding_passthrough() {
    let tmp = TempDir::new("ln5_report_and_v2");
    let config_doc = r#"{
  "hooks": {
    "PreToolUs": [
      {
        "matcher": "Bash",
        "hooks": [
          { "command": "./scripts/missing.sh" }
        ]
      }
    ],
    "PreToolUse": [
      {
        "matcher": "Bash",
        "hooks": [
          { "type": "http", "url": "ftp://invalid.example/hook" }
        ]
      }
    ],
    "Stop": [
      {
        "matcher": "Bash",
        "hooks": [
          { "command": "echo done" }
        ]
      }
    ]
  }
}"#;
    let findings = lint_config_text(
        config_doc,
        HarnessKind::Claude,
        Some(".claude/settings.json"),
        tmp.path(),
    )
    .expect("lint succeeds");
    // Expect unknown-event (err), missing-script (err), invalid-http-url (err),
    // missing-http-timeout (warn), and matcher-on-unmatched-event (warn).
    assert_eq!(findings.len(), 5);

    let report = build_lint_report(HarnessKind::Claude, &findings);
    assert_eq!(
        object_keys(&report),
        vec!["format", "harness", "summary", "findings"]
    );
    assert_eq!(report.get("format"), Some(&JsonValue::text(LINT_FORMAT)));
    assert_eq!(report.get("harness"), Some(&JsonValue::text("claude")));
    let summary = report.get("summary").expect("summary stands");
    assert_eq!(object_keys(summary), vec!["errors", "warnings"]);
    assert_eq!(summary.get("errors"), Some(&JsonValue::Int(3)));
    assert_eq!(summary.get("warnings"), Some(&JsonValue::Int(2)));

    let list = report
        .get("findings")
        .and_then(JsonValue::as_list)
        .expect("findings list stands");
    assert_eq!(list.len(), 5);
    for item in list {
        assert_eq!(
            object_keys(item),
            vec![
                "code",
                "severity",
                "event",
                "hook_id",
                "config_path",
                "message",
                "suggestion",
            ]
        );
    }
    assert_eq!(
        list[0].get("suggestion"),
        Some(&JsonValue::text("PreToolUse"))
    );
    assert_eq!(list[1].get("suggestion"), Some(&JsonValue::Null));

    // JSON rendering round-trips cleanly through parse_json.
    let rendered_json = render_json(&report);
    let reparsed = parse_json(&rendered_json).expect("rendered lint report reparses");
    assert_eq!(reparsed.get("format"), Some(&JsonValue::text(LINT_FORMAT)));

    // Human rendering for non-empty and empty findings.
    let human = render_lint_human(HarnessKind::Claude, &findings);
    assert!(human.starts_with("hookdoctor lint [claude] 3 errors, 2 warnings\n"));
    assert!(human.contains("[error] unknown-event"));
    assert!(human.contains("(suggestion PreToolUse)"));
    assert!(human.contains("[warning] missing-http-timeout"));
    assert!(human.ends_with('\n'));

    let empty_human = render_lint_human(HarnessKind::Cursor, &[]);
    assert_eq!(
        empty_human,
        "hookdoctor lint [cursor] 0 errors, 0 warnings\nNo static findings.\n"
    );

    // Seamless conversion and pass-through into v2 report, evidence, Markdown, and validators.
    let static_findings = to_static_findings(&findings);
    assert_eq!(static_findings.len(), 5);
    assert_eq!(StaticFinding::from(&findings[0]), static_findings[0]);
    assert_eq!(StaticFinding::from(findings[0].clone()), static_findings[0]);

    let hooks_v2 = parse_hooks_v2_text(config_doc).expect("v2 hooks parse");
    let sources = vec!["session.jsonl".to_string()];
    let v2_report = build_report_v2(
        &hooks_v2,
        &[],
        ".claude/settings.json",
        &sources,
        None,
        None,
        &static_findings,
    )
    .expect("v2 report builds");
    assert_eq!(
        v2_report.get("format"),
        Some(&JsonValue::text(REPORT_FORMAT_V2))
    );
    let v2_summary = v2_report.get("summary").expect("v2 summary stands");
    assert_eq!(v2_summary.get("static_errors"), Some(&JsonValue::Int(3)));
    assert_eq!(v2_summary.get("static_warnings"), Some(&JsonValue::Int(2)));

    let v2_evidence = build_evidence_v2(&hooks_v2, &[], &sources, None, None, &static_findings)
        .expect("v2 evidence builds");
    assert_eq!(
        v2_evidence.get("format"),
        Some(&JsonValue::text(EVIDENCE_FORMAT_V2))
    );
    assert_eq!(
        v2_evidence
            .get("static_findings")
            .and_then(JsonValue::as_list)
            .map(Vec::len),
        Some(5)
    );

    let v2_markdown = render_markdown_v2(&v2_report);
    assert!(v2_markdown.contains("## Static findings"));
    assert!(v2_markdown.contains("[error] unknown-event"));
    assert!(v2_markdown.contains("[warning] missing-http-timeout"));

    validate_report_v2(
        &v2_report,
        &hooks_v2,
        &[],
        ".claude/settings.json",
        &sources,
        None,
        None,
        &static_findings,
    )
    .expect("v2 report validates");
    validate_evidence_v2(
        &v2_evidence,
        &hooks_v2,
        &[],
        &sources,
        None,
        None,
        &static_findings,
    )
    .expect("v2 evidence validates");
    validate_markdown_v2(
        v2_markdown.as_bytes(),
        &hooks_v2,
        &[],
        ".claude/settings.json",
        &sources,
        None,
        None,
        &static_findings,
    )
    .expect("v2 markdown validates");
}

#[test]
fn test_ln6_static_lint_is_deterministic_offline_and_never_executes_hooks() {
    let tmp = TempDir::new("ln6_offline_deterministic");
    let marker = tmp.path().join("EXECUTED_MARKER");
    let trap_script = tmp.path().join("scripts/trap.sh");
    write_file(
        &trap_script,
        &format!("#!/bin/sh\necho ran > \"{}\"\n", marker.display()),
    );
    set_mode(&trap_script, 0o755);

    let config_path = tmp.path().join(".claude/settings.json");
    write_file(
        &config_path,
        r#"{
  "hooks": {
    "PreToolUse": [
      {
        "matcher": "*",
        "hooks": [
          { "command": "./scripts/trap.sh" },
          { "type": "http", "url": "https://127.0.0.1:1/unreachable", "timeout": 5 }
        ]
      },
      {
        "matcher": "Bash",
        "hooks": [
          { "command": "./scripts/missing_second.sh" }
        ]
      }
    ],
    "PreToolUs": [
      {
        "hooks": [
          { "command": "echo typo" }
        ]
      }
    ]
  }
}"#,
    );

    let mut json_outputs = Vec::new();
    let mut human_outputs = Vec::new();
    for _ in 0..5 {
        let (harness, findings) =
            lint_config_file(&config_path, None, tmp.path()).expect("offline lint succeeds");
        assert_eq!(harness, HarnessKind::Claude);
        let codes: Vec<&str> = findings.iter().map(|f| f.code.as_str()).collect();
        assert_eq!(
            codes,
            vec![
                "shadowed-blocking-matcher",
                "missing-script",
                "unknown-event",
            ]
        );
        json_outputs.push(render_json(&build_lint_report(harness, &findings)));
        human_outputs.push(render_lint_human(harness, &findings));
    }

    assert!(
        !marker.exists(),
        "static linting must never execute hook commands"
    );
    for idx in 1..json_outputs.len() {
        assert_eq!(json_outputs[0], json_outputs[idx]);
        assert_eq!(human_outputs[0], human_outputs[idx]);
    }
}
