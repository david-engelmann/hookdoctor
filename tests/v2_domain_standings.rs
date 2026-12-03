//! Contract standings for Slice HD-2 obligations V2-1 through V2-7.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use hookdoctor::jsonvalue::{parse_json, JsonValue};
use hookdoctor::v2::{
    build_evidence_v2, build_report_v2, compose_window_start, discover_session_files,
    examine_hooks_v2, format_instant_utc, load_layered_configs, parse_hooks_v2,
    parse_hooks_v2_text, parse_session_v2_text, render_markdown_v2, validate_evidence_v2,
    validate_markdown_v2, validate_report_v2, AuditOutcomeV2, ConfigLayer, HookType, StaticFinding,
    StaticSeverity, EVIDENCE_FORMAT_V2, REPORT_FORMAT_V2,
};
use hookdoctor::{
    build_evidence, build_report, parse_config, parse_session_text, render_json, render_markdown,
    EVIDENCE_FORMAT, REPORT_FORMAT,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("hookdoctor_hd2_{label}_{pid}_{id}"));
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

fn object_keys(value: &JsonValue) -> Vec<&str> {
    value
        .as_object()
        .expect("value is a JSON object")
        .iter()
        .map(|(k, _)| k.as_str())
        .collect()
}

fn with_mutated_key(object: &JsonValue, key: &str, new_value: JsonValue) -> JsonValue {
    let pairs = object
        .as_object()
        .expect("object stands")
        .iter()
        .map(|(k, v)| {
            if k == key {
                (k.clone(), new_value.clone())
            } else {
                (k.clone(), v.clone())
            }
        })
        .collect();
    JsonValue::Object(pairs)
}

fn with_extra_key(object: &JsonValue, key: &str, value: JsonValue) -> JsonValue {
    let mut pairs = object.as_object().expect("object stands").clone();
    pairs.push((key.to_string(), value));
    JsonValue::Object(pairs)
}

fn without_key(object: &JsonValue, key: &str) -> JsonValue {
    let pairs = object
        .as_object()
        .expect("object stands")
        .iter()
        .filter(|(k, _)| k != key)
        .cloned()
        .collect();
    JsonValue::Object(pairs)
}

#[test]
fn test_v2_parses_all_five_handler_types_and_refuses_invalid_entries() {
    let config_text = r#"{
        "hooks": {
            "PreToolUse": [
                {
                    "matcher": "Bash",
                    "hooks": [
                        {"command": "./default-cmd.sh", "timeout": 15},
                        {"type": "command", "command": "./explicit-cmd.sh"},
                        {
                            "type": "http",
                            "url": "https://hooks.example.test/pre",
                            "timeout": 5.5,
                            "headers": {"Authorization": "Bearer synthetic-token", "X-Env": "ci"}
                        },
                        {
                            "type": "prompt",
                            "prompt": "Check command safety",
                            "model": "claude-haiku-4-5",
                            "timeout": 10
                        },
                        {
                            "type": "agent",
                            "prompt": "Audit shell command thoroughly",
                            "model": "claude-sonnet-4-6",
                            "timeout": 30
                        },
                        {
                            "type": "mcp_tool",
                            "mcp_tool": "mcp__guard__inspect",
                            "timeout": 12
                        }
                    ]
                }
            ]
        }
    }"#;

    let hooks = parse_hooks_v2_text(config_text).expect("all five handler types parse");
    assert_eq!(hooks.len(), 6);

    assert_eq!(hooks[0].hook_type, HookType::Command);
    assert_eq!(hooks[0].command.as_deref(), Some("./default-cmd.sh"));
    assert_eq!(hooks[0].target, "./default-cmd.sh");
    assert_eq!(hooks[0].timeout, Some(15.0));
    assert_eq!(hooks[0].config_layer, ConfigLayer::Single);

    assert_eq!(hooks[1].hook_type, HookType::Command);
    assert_eq!(hooks[1].command.as_deref(), Some("./explicit-cmd.sh"));
    assert_eq!(hooks[1].target, "./explicit-cmd.sh");

    assert_eq!(hooks[2].hook_type, HookType::Http);
    assert_eq!(hooks[2].command, None);
    assert_eq!(hooks[2].target, "https://hooks.example.test/pre");
    assert_eq!(hooks[2].timeout, Some(5.5));
    let mut expected_headers = BTreeMap::new();
    expected_headers.insert(
        "Authorization".to_string(),
        "Bearer synthetic-token".to_string(),
    );
    expected_headers.insert("X-Env".to_string(), "ci".to_string());
    assert_eq!(hooks[2].headers, expected_headers);

    assert_eq!(hooks[3].hook_type, HookType::Prompt);
    assert_eq!(hooks[3].command, None);
    assert_eq!(hooks[3].target, "Check command safety");
    assert_eq!(hooks[3].model.as_deref(), Some("claude-haiku-4-5"));
    assert_eq!(hooks[3].timeout, Some(10.0));

    assert_eq!(hooks[4].hook_type, HookType::Agent);
    assert_eq!(hooks[4].command, None);
    assert_eq!(hooks[4].target, "Audit shell command thoroughly");
    assert_eq!(hooks[4].model.as_deref(), Some("claude-sonnet-4-6"));
    assert_eq!(hooks[4].timeout, Some(30.0));

    assert_eq!(hooks[5].hook_type, HookType::McpTool);
    assert_eq!(hooks[5].command, None);
    assert_eq!(hooks[5].target, "mcp__guard__inspect");
    assert_eq!(hooks[5].timeout, Some(12.0));

    let err = parse_hooks_v2_text(
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"webhook","url":"https://x.test"}]}]}}"#,
    )
    .expect_err("unknown type refuses");
    assert_eq!(err.message(), "a hook entry carries an unknown type");

    let missing_target_cases = [
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{}]}]}}"#,
            "a command hook entry carries no command",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":""}]}]}}"#,
            "a command hook entry carries no command",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":123}]}]}}"#,
            "a command hook entry carries no command",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"http"}]}]}}"#,
            "a http hook entry carries no url",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"http","url":""}]}]}}"#,
            "a http hook entry carries no url",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"http","url":99}]}]}}"#,
            "a http hook entry carries no url",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"prompt"}]}]}}"#,
            "a prompt hook entry carries no prompt",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"prompt","prompt":""}]}]}}"#,
            "a prompt hook entry carries no prompt",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"agent"}]}]}}"#,
            "a agent hook entry carries no prompt",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"agent","prompt":false}]}]}}"#,
            "a agent hook entry carries no prompt",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"mcp_tool"}]}]}}"#,
            "a mcp_tool hook entry carries no mcp_tool",
        ),
        (
            r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"mcp_tool","mcp_tool":""}]}]}}"#,
            "a mcp_tool hook entry carries no mcp_tool",
        ),
    ];
    for (doc, expected_msg) in missing_target_cases {
        let error = parse_hooks_v2_text(doc).expect_err("missing or empty target refuses");
        assert_eq!(error.message(), expected_msg, "for input {doc}");
    }

    let invalid_optional_cases = [
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"./a.sh","timeout":0}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"./a.sh","timeout":-3}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"./a.sh","timeout":-0.5}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"./a.sh","timeout":"10"}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"./a.sh","timeout":true}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"command":"./a.sh","timeout":null}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"prompt","prompt":"ok","model":""}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"prompt","prompt":"ok","model":7}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"prompt","prompt":"ok","model":null}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"http","url":"https://x.test","headers":["bad"]}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"http","url":"https://x.test","headers":null}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"http","url":"https://x.test","headers":{"X-A":123}}]}]}}"#,
        r#"{"hooks":{"PreToolUse":[{"hooks":[{"type":"http","url":"https://x.test","headers":{"X-A":null}}]}]}}"#,
    ];
    for doc in invalid_optional_cases {
        assert!(
            parse_hooks_v2_text(doc).is_err(),
            "invalid optional field must refuse for {doc}"
        );
    }

    let wildcard_hooks = parse_hooks_v2_text(
        r#"{"hooks":{"PreToolUse":[{"matcher":"*","hooks":[{"command":"./any-tool.sh"}]}]}}"#,
    )
    .expect("wildcard matcher parses");
    assert_eq!(wildcard_hooks.len(), 1);
    assert_eq!(wildcard_hooks[0].matcher.as_deref(), Some("*"));
    let wildcard_session = [
        r#"{"type":"assistant","timestamp":"2026-03-01T09:00:00Z","message":{"content":[{"type":"tool_use","id":"w1","name":"Bash"},{"type":"tool_use","id":"w2","name":"Write"}]}}"#,
        r#"{"type":"user","timestamp":"2026-03-01T09:00:01Z","message":{"content":[{"type":"tool_result","tool_use_id":"w1","is_error":false,"content":"ok"},{"type":"tool_result","tool_use_id":"w2","is_error":false,"content":"ok"}]}}"#,
    ]
    .join("\n");
    let wildcard_records =
        parse_session_v2_text(&wildcard_session, 0).expect("wildcard session parses");
    let wildcard_exam = examine_hooks_v2(&wildcard_hooks, &wildcard_records, None, None, &[], &[])
        .expect("wildcard exam succeeds");
    assert_eq!(wildcard_exam.verdicts[0].matched_calls, 2);
    assert_eq!(wildcard_exam.verdicts[0].ran_count, 2);

    for non_finite in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let entry = JsonValue::object(vec![
            ("type", JsonValue::text("http")),
            ("url", JsonValue::text("https://hooks.example.test/nf")),
            ("timeout", JsonValue::Float(non_finite)),
        ]);
        let doc = JsonValue::object(vec![(
            "hooks",
            JsonValue::object(vec![(
                "PreToolUse",
                JsonValue::List(vec![JsonValue::object(vec![(
                    "hooks",
                    JsonValue::List(vec![entry]),
                )])]),
            )]),
        )]);
        assert!(
            parse_hooks_v2(&doc, ConfigLayer::Single).is_err(),
            "non-finite timeout must refuse"
        );
    }
}

#[test]
fn test_v2_examines_all_modern_lifecycle_events_with_subjects_and_effects() {
    let config_text = r#"{
        "hooks": {
            "PostToolUse": [
                {"matcher": "Read", "hooks": [{"command": "./post-read.sh"}]}
            ],
            "PostToolUseFailure": [
                {"matcher": "Bash", "hooks": [{"command": "./post-bash-fail.sh"}]},
                {"matcher": "Read", "hooks": [{"command": "./post-read-fail.sh"}]}
            ],
            "PermissionRequest": [
                {"matcher": "Write", "hooks": [{"command": "./perm-write.sh"}]}
            ],
            "SessionStart": [
                {"matcher": "startup", "hooks": [{"command": "./on-startup.sh"}]}
            ],
            "SessionEnd": [
                {"matcher": "clear", "hooks": [{"command": "./on-clear.sh"}]}
            ],
            "Notification": [
                {"matcher": "permission_prompt", "hooks": [{"command": "./on-notify.sh"}]}
            ],
            "SubagentStart": [
                {"matcher": "Explore", "hooks": [{"command": "./sub-start.sh"}]}
            ],
            "SubagentStop": [
                {"matcher": "Explore", "hooks": [{"command": "./sub-stop.sh"}]}
            ],
            "PreCompact": [
                {"matcher": "manual", "hooks": [{"command": "./pre-compact.sh"}]}
            ],
            "PostCompact": [
                {"matcher": "auto", "hooks": [{"command": "./post-compact.sh"}]}
            ],
            "StopFailure": [
                {"matcher": "rate_limit", "hooks": [{"command": "./stop-fail-rate.sh"}]},
                {"hooks": [{"command": "./stop-fail-any.sh"}]}
            ]
        }
    }"#;

    let session_text = [
        r#"{"type":"assistant","timestamp":"2026-03-01T10:00:00Z","message":{"content":[{"type":"tool_use","id":"c1","name":"Bash"},{"type":"tool_use","id":"c2","name":"Read"}]}}"#,
        r#"{"type":"user","timestamp":"2026-03-01T10:00:01Z","message":{"content":[{"type":"tool_result","tool_use_id":"c1","is_error":true,"content":"exit 1"},{"type":"tool_result","tool_use_id":"c2","is_error":false,"content":"ok"}]}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T10:00:01Z","attachment":{"type":"hook_success","hookEvent":"PostToolUseFailure","command":"./post-bash-fail.sh","content":"captured failure"}}"#,
        r#"{"type":"system","subtype":"permission_request","timestamp":"2026-03-01T10:00:02Z","tool_name":"Write","hasOutput":true}"#,
        r#"{"type":"system","subtype":"session_start","timestamp":"2026-03-01T10:00:03Z","source":"startup","content":"plain startup body"}"#,
        r#"{"type":"system","subtype":"session_end","timestamp":"2026-03-01T10:00:04Z","reason":"clear"}"#,
        r#"{"type":"system","subtype":"notification","timestamp":"2026-03-01T10:00:05Z","notification_type":"permission_prompt","content":"plain notification body"}"#,
        r#"{"type":"system","subtype":"subagent_start","timestamp":"2026-03-01T10:00:06Z","agent_type":"Explore","preventedContinuation":true}"#,
        r#"{"type":"system","subtype":"subagent_stop","timestamp":"2026-03-01T10:00:07Z","agent_type":"Explore","prevented_continuation":true}"#,
        r#"{"type":"system","subtype":"pre_compact","timestamp":"2026-03-01T10:00:08Z","trigger":"manual","injectedContext":"keep module boundaries"}"#,
        r#"{"type":"system","subtype":"compact_boundary","timestamp":"2026-03-01T10:00:09Z","compactMetadata":{"trigger":"auto"},"additionalContext":"restored notes"}"#,
        r#"{"type":"system","subtype":"stop_failure","timestamp":"2026-03-01T10:00:10Z","reason":"rate_limit"}"#,
        r#"{"type":"system","subtype":"stop_failure","timestamp":"2026-03-01T10:00:11Z"}"#,
    ]
    .join("\n");

    let hooks = parse_hooks_v2_text(config_text).expect("hooks parse");
    let records = parse_session_v2_text(&session_text, 0).expect("session parses");
    let exam = examine_hooks_v2(
        &hooks,
        &records,
        None,
        None,
        &["session.jsonl".to_string()],
        &[],
    )
    .expect("examination succeeds");

    let verdict_for = |target: &str| {
        exam.verdicts
            .iter()
            .find(|v| v.hook.target == target)
            .unwrap_or_else(|| panic!("verdict exists for {target}"))
    };

    assert_eq!(verdict_for("./post-read.sh").matched_calls, 1);
    assert_eq!(verdict_for("./post-read.sh").ran_count, 1);

    assert_eq!(
        verdict_for("./post-bash-fail.sh").outcome,
        AuditOutcomeV2::Firing
    );
    assert_eq!(verdict_for("./post-bash-fail.sh").matched_calls, 2);
    assert_eq!(verdict_for("./post-bash-fail.sh").consumed_output, 1);
    assert_eq!(
        verdict_for("./post-read-fail.sh").outcome,
        AuditOutcomeV2::Silent
    );
    assert_eq!(verdict_for("./post-read-fail.sh").matched_calls, 0);

    assert_eq!(
        verdict_for("./perm-write.sh").outcome,
        AuditOutcomeV2::Firing
    );
    assert_eq!(verdict_for("./perm-write.sh").matched_calls, 1);
    assert_eq!(verdict_for("./perm-write.sh").consumed_output, 1);

    assert_eq!(verdict_for("./on-startup.sh").matched_calls, 1);
    assert_eq!(verdict_for("./on-startup.sh").consumed_output, 0);
    assert_eq!(
        verdict_for("./on-startup.sh").outcome,
        AuditOutcomeV2::FiringWithoutEffect
    );

    assert_eq!(verdict_for("./on-clear.sh").matched_calls, 1);
    assert_eq!(verdict_for("./on-clear.sh").ran_count, 1);

    assert_eq!(verdict_for("./on-notify.sh").matched_calls, 1);
    assert_eq!(verdict_for("./on-notify.sh").ran_count, 1);
    assert_eq!(verdict_for("./on-notify.sh").consumed_output, 0);
    assert_eq!(
        verdict_for("./on-notify.sh").outcome,
        AuditOutcomeV2::FiringWithoutEffect
    );

    assert_eq!(
        verdict_for("./sub-start.sh").outcome,
        AuditOutcomeV2::Firing
    );
    assert_eq!(verdict_for("./sub-start.sh").denial, 1);

    assert_eq!(verdict_for("./sub-stop.sh").outcome, AuditOutcomeV2::Firing);
    assert_eq!(verdict_for("./sub-stop.sh").denial, 1);

    assert_eq!(
        verdict_for("./pre-compact.sh").outcome,
        AuditOutcomeV2::Firing
    );
    assert_eq!(verdict_for("./pre-compact.sh").consumed_output, 1);

    assert_eq!(
        verdict_for("./post-compact.sh").outcome,
        AuditOutcomeV2::Firing
    );
    assert_eq!(verdict_for("./post-compact.sh").consumed_output, 1);

    assert_eq!(verdict_for("./stop-fail-rate.sh").matched_calls, 1);
    assert_eq!(verdict_for("./stop-fail-any.sh").matched_calls, 2);

    let prompt_agent_denial_hooks = parse_hooks_v2_text(
        r#"{
            "hooks": {
                "PreToolUse": [
                    {
                        "matcher": "Bash",
                        "hooks": [
                            {"type": "prompt", "prompt": "exit 1"},
                            {"type": "agent", "prompt": "other-guard.sh"},
                            {"command": "./named-guard.sh"}
                        ]
                    }
                ]
            }
        }"#,
    )
    .expect("prompt agent denial hooks parse");
    let denial_session = [
        r#"{"type":"assistant","timestamp":"2026-03-01T10:10:00Z","message":{"content":[{"type":"tool_use","id":"d1","name":"Bash"},{"type":"tool_use","id":"d2","name":"Bash"}]}}"#,
        r#"{"type":"user","timestamp":"2026-03-01T10:10:01Z","message":{"content":[{"type":"tool_result","tool_use_id":"d1","is_error":true,"content":"command failed with exit 1"},{"type":"tool_result","tool_use_id":"d2","is_error":true,"content":"denied by other-guard.sh"}]}}"#,
    ]
    .join("\n");
    let denial_records = parse_session_v2_text(&denial_session, 0).expect("denial session parses");
    let denial_exam = examine_hooks_v2(
        &prompt_agent_denial_hooks,
        &denial_records,
        None,
        None,
        &[],
        &[],
    )
    .expect("denial exam succeeds");
    assert_eq!(denial_exam.verdicts[0].denial, 0);
    assert_eq!(
        denial_exam.verdicts[0].outcome,
        AuditOutcomeV2::FiringWithoutEffect
    );
    assert_eq!(denial_exam.verdicts[1].denial, 0);
    assert_eq!(
        denial_exam.verdicts[1].outcome,
        AuditOutcomeV2::FiringWithoutEffect
    );
    assert_eq!(denial_exam.verdicts[2].denial, 0);

    let named_cmd_session = [
        r#"{"type":"assistant","timestamp":"2026-03-01T10:11:00Z","message":{"content":[{"type":"tool_use","id":"d3","name":"Bash"}]}}"#,
        r#"{"type":"user","timestamp":"2026-03-01T10:11:01Z","message":{"content":[{"type":"tool_result","tool_use_id":"d3","is_error":true,"content":"blocked by ./named-guard.sh"}]}}"#,
    ]
    .join("\n");
    let named_cmd_records =
        parse_session_v2_text(&named_cmd_session, 0).expect("named cmd session parses");
    let named_cmd_exam = examine_hooks_v2(
        &prompt_agent_denial_hooks,
        &named_cmd_records,
        None,
        None,
        &[],
        &[],
    )
    .expect("named cmd exam succeeds");
    assert_eq!(named_cmd_exam.verdicts[0].denial, 0);
    assert_eq!(named_cmd_exam.verdicts[1].denial, 0);
    assert_eq!(named_cmd_exam.verdicts[2].denial, 1);
    assert_eq!(named_cmd_exam.verdicts[2].outcome, AuditOutcomeV2::Firing);

    let post_only_hooks = parse_hooks_v2_text(
        r#"{"hooks":{"PostToolUse":[{"matcher":"Bash","hooks":[{"command":"./post-only.sh"}]}]}}"#,
    )
    .expect("post only hooks parse");
    let post_error_session = [
        r#"{"type":"assistant","timestamp":"2026-03-01T10:12:00Z","message":{"content":[{"type":"tool_use","id":"pe1","name":"Bash"}]}}"#,
        r#"{"type":"user","timestamp":"2026-03-01T10:12:01Z","message":{"content":[{"type":"tool_result","tool_use_id":"pe1","is_error":true,"content":"exit 1"}]}}"#,
    ]
    .join("\n");
    let post_error_records =
        parse_session_v2_text(&post_error_session, 0).expect("post error session parses");
    let static_note = vec![StaticFinding {
        severity: StaticSeverity::Warning,
        code: "HD-W010".to_string(),
        message: "Synthetic warning".to_string(),
        hook_id: None,
        path: None,
    }];
    let post_exam_with_findings = examine_hooks_v2(
        &post_only_hooks,
        &post_error_records,
        None,
        None,
        &[],
        &static_note,
    )
    .expect("post exam with static findings succeeds");
    assert_eq!(post_exam_with_findings.verdicts[0].matched_calls, 1);
    assert_eq!(post_exam_with_findings.verdicts[0].ran_count, 1);
    assert_eq!(
        post_exam_with_findings.verdicts[0].outcome,
        AuditOutcomeV2::FiringWithoutEffect
    );
    let post_report_with_findings = build_report_v2(
        &post_only_hooks,
        &post_error_records,
        "settings.json",
        &["session.jsonl".to_string()],
        None,
        None,
        &static_note,
    )
    .expect("post report with findings builds");
    assert_eq!(
        post_report_with_findings.get("format"),
        Some(&JsonValue::text(REPORT_FORMAT_V2))
    );
    let post_entries = post_report_with_findings
        .get("hooks")
        .and_then(JsonValue::as_list)
        .expect("post entries");
    assert_eq!(
        post_entries[0].get("class"),
        Some(&JsonValue::text("firing-without-effect"))
    );
    assert_eq!(
        post_entries[0].get("matched_calls"),
        Some(&JsonValue::Int(1))
    );
}

#[test]
fn test_v2_ingests_hook_progress_records_and_deduplicates_against_attachments() {
    let config_text = r#"{
        "hooks": {
            "PreToolUse": [
                {
                    "matcher": "Bash",
                    "hooks": [
                        {"command": "./guard.sh"},
                        {"type": "http", "url": "https://hooks.example.test/audit"}
                    ]
                }
            ]
        }
    }"#;
    let hooks = parse_hooks_v2_text(config_text).expect("hooks parse");

    let progress_only = [
        r#"{"type":"progress","timestamp":"2026-03-01T11:00:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh","content":"progress note"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:00:01Z","data":{"type":"mcp_progress","status":"running"}}"#,
    ]
    .join("\n");
    let parsed_only = parse_session_v2_text(&progress_only, 0).expect("progress parses");
    assert_eq!(parsed_only[0].base.kind, "hook_run");
    assert!(parsed_only[0].from_progress);
    assert_eq!(parsed_only[1].base.kind, "other");
    let exam_only =
        examine_hooks_v2(&hooks, &parsed_only, None, None, &[], &[]).expect("exam succeeds");
    assert_eq!(exam_only.verdicts[0].ran_count, 1);
    assert_eq!(exam_only.verdicts[0].consumed_output, 1);
    assert_eq!(exam_only.verdicts[0].outcome, AuditOutcomeV2::Firing);

    let progress_before_attachment = [
        r#"{"type":"progress","timestamp":"2026-03-01T11:01:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T11:01:00Z","attachment":{"type":"hook_blocking_error","hookEvent":"PreToolUse","command":"./guard.sh","content":"blocked"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:02:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","url":"https://hooks.example.test/audit"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T11:02:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","url":"https://hooks.example.test/audit","content":"logged"}}"#,
    ]
    .join("\n");
    let records_before =
        parse_session_v2_text(&progress_before_attachment, 0).expect("before parses");
    assert_eq!(records_before.len(), 2);
    assert!(!records_before[0].from_progress);
    let exam_before = examine_hooks_v2(&hooks, &records_before, None, None, &[], &[])
        .expect("before exam succeeds");
    assert_eq!(exam_before.verdicts[0].ran_count, 1);
    assert_eq!(exam_before.verdicts[0].denial, 1);
    assert_eq!(exam_before.verdicts[1].ran_count, 1);
    assert_eq!(exam_before.verdicts[1].consumed_output, 1);

    let attachment_before_progress = [
        r#"{"type":"attachment","timestamp":"2026-03-01T11:03:00Z","attachment":{"type":"hook_blocking_error","hookEvent":"PreToolUse","command":"./guard.sh","content":"blocked"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:03:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:04:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh"}}"#,
    ]
    .join("\n");
    let records_after =
        parse_session_v2_text(&attachment_before_progress, 0).expect("after parses");
    assert_eq!(records_after.len(), 2);
    let exam_after = examine_hooks_v2(&hooks, &records_after, None, None, &[], &[])
        .expect("after exam succeeds");
    assert_eq!(exam_after.verdicts[0].ran_count, 2);
    assert_eq!(exam_after.verdicts[0].denial, 1);

    let normalized_progress_first = [
        r#"{"type":"progress","timestamp":"2026-03-01T11:05:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T11:05:00+00:00","attachment":{"type":"hook_blocking_error","hookName":"PreToolUse:./guard.sh","content":"blocked"}}"#,
    ]
    .join("\n");
    let norm_before =
        parse_session_v2_text(&normalized_progress_first, 0).expect("norm before parses");
    assert_eq!(norm_before.len(), 1);
    assert!(!norm_before[0].from_progress);
    let exam_norm_before = examine_hooks_v2(&hooks, &norm_before, None, None, &[], &[])
        .expect("norm before exam succeeds");
    assert_eq!(exam_norm_before.verdicts[0].ran_count, 1);
    assert_eq!(exam_norm_before.verdicts[0].denial, 1);

    let normalized_attachment_first = [
        r#"{"type":"attachment","timestamp":"2026-03-01T11:06:00+00:00","attachment":{"type":"hook_blocking_error","hookEvent":"PreToolUse","command":"./guard.sh","content":"blocked"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:06:00Z","data":{"type":"hook_progress","hookName":"PreToolUse:./guard.sh"}}"#,
    ]
    .join("\n");
    let norm_after =
        parse_session_v2_text(&normalized_attachment_first, 0).expect("norm after parses");
    assert_eq!(norm_after.len(), 1);
    let exam_norm_after = examine_hooks_v2(&hooks, &norm_after, None, None, &[], &[])
        .expect("norm after exam succeeds");
    assert_eq!(exam_norm_after.verdicts[0].ran_count, 1);
    assert_eq!(exam_norm_after.verdicts[0].denial, 1);

    let mut slice_dedup = parse_session_v2_text(
        r#"{"type":"progress","timestamp":"2026-03-01T11:07:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh"}}"#,
        0,
    )
    .expect("slice progress parses");
    slice_dedup.extend(
        parse_session_v2_text(
            r#"{"type":"attachment","timestamp":"2026-03-01T11:07:00+00:00","attachment":{"type":"hook_blocking_error","hookName":"PreToolUse:./guard.sh","content":"blocked"}}"#,
            0,
        )
        .expect("slice attachment parses"),
    );
    let exam_slice = examine_hooks_v2(&hooks, &slice_dedup, None, None, &[], &[])
        .expect("slice dedup exam succeeds");
    assert_eq!(exam_slice.verdicts[0].ran_count, 1);
    assert_eq!(exam_slice.verdicts[0].denial, 1);

    let prompt_agent_hooks = parse_hooks_v2_text(
        r#"{
            "hooks": {
                "PreToolUse": [
                    {
                        "matcher": "Bash",
                        "hooks": [
                            {"type": "prompt", "prompt": "Shared review prompt"},
                            {"type": "agent", "prompt": "Shared review prompt"}
                        ]
                    }
                ]
            }
        }"#,
    )
    .expect("prompt and agent hooks parse");

    let pa_progress_first = [
        r#"{"type":"progress","timestamp":"2026-03-01T11:08:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","hookType":"prompt","prompt":"Shared review prompt"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:08:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","hookType":"agent","prompt":"Shared review prompt"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T11:08:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","hookType":"prompt","prompt":"Shared review prompt","content":"prompt ok"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T11:08:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","hookType":"agent","prompt":"Shared review prompt","content":"agent ok"}}"#,
    ]
    .join("\n");
    let pa_records_before =
        parse_session_v2_text(&pa_progress_first, 0).expect("pa progress first parses");
    assert_eq!(pa_records_before.len(), 2);
    let exam_pa_before = examine_hooks_v2(
        &prompt_agent_hooks,
        &pa_records_before,
        None,
        None,
        &[],
        &[],
    )
    .expect("pa before exam succeeds");
    assert_eq!(exam_pa_before.verdicts[0].ran_count, 1);
    assert_eq!(exam_pa_before.verdicts[0].consumed_output, 1);
    assert_eq!(exam_pa_before.verdicts[1].ran_count, 1);
    assert_eq!(exam_pa_before.verdicts[1].consumed_output, 1);

    let pa_attachment_first = [
        r#"{"type":"attachment","timestamp":"2026-03-01T11:09:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","hookType":"prompt","prompt":"Shared review prompt","content":"prompt ok"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T11:09:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","hookType":"agent","prompt":"Shared review prompt","content":"agent ok"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:09:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","hookType":"prompt","prompt":"Shared review prompt"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:09:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","hookType":"agent","prompt":"Shared review prompt"}}"#,
    ]
    .join("\n");
    let pa_records_after =
        parse_session_v2_text(&pa_attachment_first, 0).expect("pa attachment first parses");
    assert_eq!(pa_records_after.len(), 2);
    let exam_pa_after =
        examine_hooks_v2(&prompt_agent_hooks, &pa_records_after, None, None, &[], &[])
            .expect("pa after exam succeeds");
    assert_eq!(exam_pa_after.verdicts[0].ran_count, 1);
    assert_eq!(exam_pa_after.verdicts[0].consumed_output, 1);
    assert_eq!(exam_pa_after.verdicts[1].ran_count, 1);
    assert_eq!(exam_pa_after.verdicts[1].consumed_output, 1);

    let mut pa_slice = parse_session_v2_text(
        r#"{"type":"progress","timestamp":"2026-03-01T11:10:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","hookType":"prompt","prompt":"Shared review prompt","content":"p"}}"#,
        0,
    )
    .expect("pa slice prompt progress");
    pa_slice.extend(
        parse_session_v2_text(
            r#"{"type":"attachment","timestamp":"2026-03-01T11:10:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","hookType":"agent","prompt":"Shared review prompt","content":"a"}}"#,
            0,
        )
        .expect("pa slice agent attachment"),
    );
    let exam_pa_slice = examine_hooks_v2(&prompt_agent_hooks, &pa_slice, None, None, &[], &[])
        .expect("pa slice exam succeeds");
    assert_eq!(exam_pa_slice.verdicts[0].ran_count, 1);
    assert_eq!(exam_pa_slice.verdicts[1].ran_count, 1);

    let distinct_calls_session = [
        r#"{"type":"progress","timestamp":"2026-03-01T11:11:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh","toolUseID":"c1"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:11:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh","toolUseID":"c2"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T11:11:00Z","attachment":{"type":"hook_blocking_error","hookEvent":"PreToolUse","command":"./guard.sh","toolUseID":"c1","content":"blocked c1"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T11:11:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","command":"./guard.sh","toolUseID":"c2","content":"ok c2"}}"#,
    ]
    .join("\n");
    let distinct_records =
        parse_session_v2_text(&distinct_calls_session, 0).expect("distinct calls parse");
    assert_eq!(distinct_records.len(), 2);
    assert!(!distinct_records[0].from_progress);
    assert!(!distinct_records[1].from_progress);
    let distinct_exam = examine_hooks_v2(&hooks, &distinct_records, None, None, &[], &[])
        .expect("distinct calls exam succeeds");
    assert_eq!(distinct_exam.verdicts[0].ran_count, 2);
    assert_eq!(distinct_exam.verdicts[0].denial, 1);
    assert_eq!(distinct_exam.verdicts[0].consumed_output, 1);

    let distinct_progress_only = [
        r#"{"type":"progress","timestamp":"2026-03-01T11:12:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh","toolUseID":"c1"}}"#,
        r#"{"type":"progress","timestamp":"2026-03-01T11:12:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh","toolUseID":"c2"}}"#,
    ]
    .join("\n");
    let distinct_prog_records =
        parse_session_v2_text(&distinct_progress_only, 0).expect("distinct progress parses");
    assert_eq!(distinct_prog_records.len(), 2);
    let distinct_prog_exam = examine_hooks_v2(&hooks, &distinct_prog_records, None, None, &[], &[])
        .expect("distinct progress exam succeeds");
    assert_eq!(distinct_prog_exam.verdicts[0].ran_count, 2);

    let mut distinct_slice = parse_session_v2_text(
        r#"{"type":"progress","timestamp":"2026-03-01T11:13:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh","toolUseID":"c1"}}"#,
        0,
    )
    .expect("slice c1 progress");
    distinct_slice.extend(
        parse_session_v2_text(
            r#"{"type":"attachment","timestamp":"2026-03-01T11:13:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","command":"./guard.sh","toolUseID":"c2","content":"ok c2"}}"#,
            0,
        )
        .expect("slice c2 attachment"),
    );
    let distinct_slice_exam = examine_hooks_v2(&hooks, &distinct_slice, None, None, &[], &[])
        .expect("distinct slice exam succeeds");
    assert_eq!(distinct_slice_exam.verdicts[0].ran_count, 2);

    let one_sided_id = [
        r#"{"type":"progress","timestamp":"2026-03-01T11:14:00Z","data":{"type":"hook_progress","hookEvent":"PreToolUse","command":"./guard.sh"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T11:14:00Z","attachment":{"type":"hook_blocking_error","hookEvent":"PreToolUse","command":"./guard.sh","toolUseID":"c1","content":"blocked"}}"#,
    ]
    .join("\n");
    let one_sided_records = parse_session_v2_text(&one_sided_id, 0).expect("one sided id parses");
    assert_eq!(one_sided_records.len(), 1);
    assert!(!one_sided_records[0].from_progress);
}

#[test]
fn test_v2_merges_layered_configs_in_order_with_provenance_and_sequential_ids() {
    let dir = TempDir::new("layers");
    let user_path = dir.path().join("user.json");
    let project_path = dir.path().join("project.json");
    let local_path = dir.path().join("local.json");

    std::fs::write(
        &user_path,
        r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"command":"./user-1.sh"},{"type":"http","url":"https://user.example.test/h"}]}]}}"#,
    )
    .expect("write user");
    std::fs::write(
        &project_path,
        r#"{"hooks":{"PostToolUse":[{"matcher":"Write","hooks":[{"type":"prompt","prompt":"Check formatting"}]}]}}"#,
    )
    .expect("write project");
    std::fs::write(
        &local_path,
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"agent","prompt":"Review diff"},{"type":"mcp_tool","mcp_tool":"mcp__local__check"}]}]}}"#,
    )
    .expect("write local");

    let merged = load_layered_configs(&[
        ("user", user_path.as_path()),
        ("project", project_path.as_path()),
        ("local", local_path.as_path()),
    ])
    .expect("layered merge succeeds");

    assert_eq!(merged.len(), 5);
    let ids: Vec<&str> = merged.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(
        ids,
        vec!["hook-001", "hook-002", "hook-003", "hook-004", "hook-005"]
    );
    let layers: Vec<ConfigLayer> = merged.iter().map(|h| h.config_layer).collect();
    assert_eq!(
        layers,
        vec![
            ConfigLayer::User,
            ConfigLayer::User,
            ConfigLayer::Project,
            ConfigLayer::Local,
            ConfigLayer::Local,
        ]
    );
    let targets: Vec<&str> = merged.iter().map(|h| h.target.as_str()).collect();
    assert_eq!(
        targets,
        vec![
            "./user-1.sh",
            "https://user.example.test/h",
            "Check formatting",
            "Review diff",
            "mcp__local__check",
        ]
    );

    let single =
        load_layered_configs(&[("single", project_path.as_path())]).expect("single layer succeeds");
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].id, "hook-001");
    assert_eq!(single[0].config_layer, ConfigLayer::Single);

    let bad = load_layered_configs(&[("enterprise", user_path.as_path())])
        .expect_err("unknown layer name refuses");
    assert!(!bad.message().is_empty());
}

#[test]
fn test_v2_discovers_session_files_recursively_sorted_and_refuses_symlinks_and_bad_roots() {
    let dir = TempDir::new("discover");
    let root = dir.path().join("sessions");
    std::fs::create_dir_all(root.join("a/nested")).expect("mkdir a/nested");
    std::fs::create_dir_all(root.join("b")).expect("mkdir b");

    std::fs::write(root.join("z_root.jsonl"), "{}\n").expect("write z_root");
    std::fs::write(root.join("a/nested/c.jsonl"), "{}\n").expect("write c");
    std::fs::write(root.join("a/b.jsonl"), "{}\n").expect("write b");
    std::fs::write(root.join("a/notes.txt"), "ignore me").expect("write notes");
    std::fs::write(root.join("a/backup.jsonl.bak"), "{}\n").expect("write bak");
    std::fs::write(root.join("b/first.jsonl"), "{}\n").expect("write first");

    let discovered = discover_session_files(&root).expect("discovery succeeds");
    let rels: Vec<String> = discovered
        .iter()
        .map(|p| {
            p.strip_prefix(&root)
                .expect("under root")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect();
    assert_eq!(
        rels,
        vec![
            "a/b.jsonl",
            "a/nested/c.jsonl",
            "b/first.jsonl",
            "z_root.jsonl",
        ]
    );

    let missing = dir.path().join("does-not-exist");
    assert!(discover_session_files(&missing).is_err());

    let dotfile_root = dir.path().join("dotfile_sessions");
    std::fs::create_dir_all(&dotfile_root).expect("mkdir dotfile_sessions");
    std::fs::write(dotfile_root.join(".jsonl"), "{}\n").expect("write literal .jsonl");
    std::fs::write(dotfile_root.join("a.jsonl"), "{}\n").expect("write a.jsonl");
    let dot_discovered = discover_session_files(&dotfile_root).expect("dotfile discovery");
    let dot_rels: Vec<String> = dot_discovered
        .iter()
        .map(|p| {
            p.strip_prefix(&dotfile_root)
                .expect("under dotfile_root")
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/")
        })
        .collect();
    assert_eq!(dot_rels, vec![".jsonl", "a.jsonl"]);

    let regular_file = root.join("z_root.jsonl");
    assert!(discover_session_files(&regular_file).is_err());

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        let link_root = dir.path().join("root_link");
        symlink(&root, &link_root).expect("create root symlink");
        assert!(discover_session_files(&link_root).is_err());

        let trailing_slash_link = PathBuf::from(format!("{}/", link_root.display()));
        assert!(discover_session_files(&trailing_slash_link).is_err());

        let trailing_slash_real = PathBuf::from(format!("{}/", root.display()));
        let discovered_trailing =
            discover_session_files(&trailing_slash_real).expect("real root with trailing slash");
        assert_eq!(discovered_trailing.len(), 4);

        let file_link_tree = dir.path().join("with_file_link");
        std::fs::create_dir_all(&file_link_tree).expect("mkdir file_link_tree");
        symlink(&regular_file, file_link_tree.join("linked.jsonl")).expect("create file symlink");
        assert!(discover_session_files(&file_link_tree).is_err());

        let dir_link_tree = dir.path().join("with_dir_link");
        std::fs::create_dir_all(&dir_link_tree).expect("mkdir dir_link_tree");
        symlink(root.join("b"), dir_link_tree.join("linked_dir")).expect("create dir symlink");
        assert!(discover_session_files(&dir_link_tree).is_err());
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::{symlink_dir, symlink_file};

        let link_root = dir.path().join("root_link");
        if symlink_dir(&root, &link_root).is_ok() {
            assert!(discover_session_files(&link_root).is_err());
        }

        let file_link_tree = dir.path().join("with_file_link");
        std::fs::create_dir_all(&file_link_tree).expect("mkdir file_link_tree");
        if symlink_file(&regular_file, file_link_tree.join("linked.jsonl")).is_ok() {
            assert!(discover_session_files(&file_link_tree).is_err());
        }
    }
}

#[test]
fn test_v2_composes_window_start_from_since_and_config_mtime_and_filters_prior_records() {
    let dir = TempDir::new("window");
    let cfg_path = dir.path().join("settings.json");
    let config_text =
        r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"command":"./w.sh"}]}]}}"#;
    std::fs::write(&cfg_path, config_text).expect("write settings");

    let modified = std::fs::metadata(&cfg_path)
        .expect("metadata")
        .modified()
        .expect("modified");
    let duration = modified
        .duration_since(std::time::UNIX_EPOCH)
        .expect("after unix epoch");
    let expected_mtime_micros =
        duration.as_secs() as i128 * 1_000_000 + (duration.subsec_nanos() as i128 + 999) / 1_000;
    let expected_mtime_utc = format_instant_utc(expected_mtime_micros);

    assert_eq!(
        compose_window_start(None, &[cfg_path.as_path()], false).expect("none"),
        None
    );

    let missing_path = dir.path().join("missing.json");
    assert_eq!(
        compose_window_start(
            Some("2025-05-01T00:00:00Z"),
            &[missing_path.as_path()],
            false
        )
        .expect("since only ignores config paths when flag is false"),
        Some("2025-05-01T00:00:00Z".to_string())
    );

    assert!(compose_window_start(Some("not-a-timestamp"), &[cfg_path.as_path()], false).is_err());
    assert!(compose_window_start(None, &[missing_path.as_path()], true).is_err());

    let mtime_only = compose_window_start(None, &[cfg_path.as_path()], true)
        .expect("mtime only")
        .expect("mtime present");
    assert_eq!(mtime_only, expected_mtime_utc);

    let past_since =
        compose_window_start(Some("2020-01-01T00:00:00Z"), &[cfg_path.as_path()], true)
            .expect("past since")
            .expect("effective start");
    assert_eq!(past_since, expected_mtime_utc);

    let future_since =
        compose_window_start(Some("2099-01-01T00:00:00Z"), &[cfg_path.as_path()], true)
            .expect("future since")
            .expect("effective start");
    assert_eq!(future_since, "2099-01-01T00:00:00Z");

    let future_offset_since = compose_window_start(
        Some("2099-01-01T02:00:00+02:00"),
        &[cfg_path.as_path()],
        true,
    )
    .expect("future offset since")
    .expect("effective start");
    assert_eq!(future_offset_since, "2099-01-01T00:00:00Z");

    let no_mtime_offset = compose_window_start(
        Some("2025-05-01T02:30:00+02:00"),
        &[cfg_path.as_path()],
        false,
    )
    .expect("offset without mtime")
    .expect("effective start");
    assert_eq!(no_mtime_offset, "2025-05-01T00:30:00Z");

    let older_cfg = dir.path().join("older.json");
    let newer_cfg = dir.path().join("newer.json");
    std::fs::write(&older_cfg, config_text).expect("write older");
    std::fs::write(&newer_cfg, config_text).expect("write newer");
    let older_secs: u64 = 1_700_000_000;
    let newer_secs: u64 = 1_700_003_600;
    let older_time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(older_secs);
    let newer_time = std::time::UNIX_EPOCH + std::time::Duration::from_secs(newer_secs);
    std::fs::File::options()
        .write(true)
        .open(&older_cfg)
        .expect("open older")
        .set_modified(older_time)
        .expect("set older mtime");
    std::fs::File::options()
        .write(true)
        .open(&newer_cfg)
        .expect("open newer")
        .set_modified(newer_time)
        .expect("set newer mtime");
    let expected_newer_utc = format_instant_utc(newer_secs as i128 * 1_000_000);
    assert_eq!(
        compose_window_start(None, &[older_cfg.as_path(), newer_cfg.as_path()], true)
            .expect("multi mtime forward"),
        Some(expected_newer_utc.clone())
    );
    assert_eq!(
        compose_window_start(None, &[newer_cfg.as_path(), older_cfg.as_path()], true)
            .expect("multi mtime reverse"),
        Some(expected_newer_utc.clone())
    );
    let mid_since = format_instant_utc((older_secs as i128 + 1800) * 1_000_000);
    assert_eq!(
        compose_window_start(
            Some(mid_since.as_str()),
            &[older_cfg.as_path(), newer_cfg.as_path()],
            true
        )
        .expect("multi mtime beats mid since"),
        Some(expected_newer_utc)
    );

    let before_ts = format_instant_utc(expected_mtime_micros - 1_000_000);
    let exact_ts = expected_mtime_utc.clone();
    let after_ts = format_instant_utc(expected_mtime_micros + 1_000_000);

    let session_text = [
        format!(
            r#"{{"type":"attachment","timestamp":"{before_ts}","attachment":{{"type":"hook_success","hookEvent":"PreToolUse","command":"./w.sh","content":"old"}}}}"#
        ),
        format!(
            r#"{{"type":"attachment","timestamp":"{exact_ts}","attachment":{{"type":"hook_success","hookEvent":"PreToolUse","command":"./w.sh","content":"boundary"}}}}"#
        ),
        format!(
            r#"{{"type":"attachment","timestamp":"{after_ts}","attachment":{{"type":"hook_success","hookEvent":"PreToolUse","command":"./w.sh","content":"new"}}}}"#
        ),
    ]
    .join("\n");

    let hooks = parse_hooks_v2_text(config_text).expect("hooks parse");
    let records = parse_session_v2_text(&session_text, 0).expect("session parses");
    let exam = examine_hooks_v2(
        &hooks,
        &records,
        Some(past_since.as_str()),
        None,
        &["session.jsonl".to_string()],
        &[],
    )
    .expect("examination succeeds");

    assert_eq!(exam.verdicts[0].matched_calls, 2);
    assert_eq!(exam.verdicts[0].ran_count, 2);
    assert_eq!(exam.verdicts[0].consumed_output, 2);
    assert_eq!(
        exam.verdicts[0].first_ran_at.as_deref(),
        Some(exact_ts.as_str())
    );
    assert_eq!(
        exam.verdicts[0].last_ran_at.as_deref(),
        Some(after_ts.as_str())
    );

    let sub_us_cfg = dir.path().join("sub_us.json");
    std::fs::write(&sub_us_cfg, config_text).expect("write sub_us");
    let base_secs: u64 = 1_700_004_000;
    let sub_us_time = std::time::UNIX_EPOCH + std::time::Duration::new(base_secs, 500);
    std::fs::File::options()
        .write(true)
        .open(&sub_us_cfg)
        .expect("open sub_us")
        .set_modified(sub_us_time)
        .expect("set sub_us mtime");
    let read_back = std::fs::metadata(&sub_us_cfg)
        .expect("sub_us metadata")
        .modified()
        .expect("sub_us modified")
        .duration_since(std::time::UNIX_EPOCH)
        .expect("sub_us after epoch");
    if read_back.subsec_nanos() != read_back.subsec_micros() * 1_000 {
        let ceil_micros = read_back.as_secs() as i128 * 1_000_000
            + (read_back.subsec_nanos() as i128 + 999) / 1_000;
        let floor_micros =
            read_back.as_secs() as i128 * 1_000_000 + read_back.subsec_micros() as i128;
        assert_eq!(ceil_micros, floor_micros + 1);
        assert_eq!(
            compose_window_start(None, &[sub_us_cfg.as_path()], true).expect("sub_us ceil"),
            Some(format_instant_utc(ceil_micros))
        );
    }
    let carry_time = std::time::UNIX_EPOCH + std::time::Duration::new(base_secs, 999_999_500);
    std::fs::File::options()
        .write(true)
        .open(&sub_us_cfg)
        .expect("open carry")
        .set_modified(carry_time)
        .expect("set carry mtime");
    let carry_back = std::fs::metadata(&sub_us_cfg)
        .expect("carry metadata")
        .modified()
        .expect("carry modified")
        .duration_since(std::time::UNIX_EPOCH)
        .expect("carry after epoch");
    if carry_back.as_secs() == base_secs && carry_back.subsec_nanos() > 999_999_000 {
        assert_eq!(
            compose_window_start(None, &[sub_us_cfg.as_path()], true).expect("carry ceil"),
            Some(format_instant_utc((base_secs as i128 + 1) * 1_000_000))
        );
    }
}

#[test]
fn test_v2_single_layer_command_hooks_match_v1_report_evidence_and_markdown_byte_for_byte() {
    let config_text = r#"{
        "hooks": {
            "PreToolUse": [
                {"matcher": "Bash", "hooks": [{"command": "./guard-bash.sh"}]},
                {"matcher": "Wrtie", "hooks": [{"command": "./typo-hook.sh"}]}
            ],
            "PostToolUse": [
                {"matcher": "Write", "hooks": [{"command": "./post-write.sh"}]}
            ]
        }
    }"#;

    let session_text = [
        r#"{"type":"assistant","timestamp":"2026-03-01T12:00:00Z","message":{"content":[{"type":"tool_use","id":"t1","name":"Bash"},{"type":"tool_use","id":"t2","name":"Write"}]}}"#,
        r#"{"type":"user","timestamp":"2026-03-01T12:00:01Z","message":{"content":[{"type":"tool_result","tool_use_id":"t1","is_error":true,"content":"blocked by ./guard-bash.sh"},{"type":"tool_result","tool_use_id":"t2","is_error":false,"content":"written"}]}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T12:00:02Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","command":"./mystery.sh"}}"#,
    ]
    .join("\n");

    let doc = parse_json(config_text).expect("json parses");
    let v1_hooks = parse_config(&doc).expect("v1 config parses");
    let v1_records = parse_session_text(&session_text, 0).expect("v1 session parses");

    let v2_hooks = parse_hooks_v2_text(config_text).expect("v2 config parses");
    let v2_records = parse_session_v2_text(&session_text, 0).expect("v2 session parses");

    let sources = vec!["session.jsonl".to_string()];
    let start = Some("2026-03-01T11:59:00Z");
    let end = Some("2026-03-01T12:05:00Z");

    let r1 = build_report(
        &v1_hooks,
        &v1_records,
        "settings.json",
        &sources,
        start,
        end,
    )
    .expect("v1 report builds");
    let r2 = build_report_v2(
        &v2_hooks,
        &v2_records,
        "settings.json",
        &sources,
        start,
        end,
        &[],
    )
    .expect("v2 report builds");
    assert_eq!(r2.get("format"), Some(&JsonValue::text(REPORT_FORMAT)));
    assert_eq!(render_json(&r2), render_json(&r1));

    let e1 = build_evidence(&v1_hooks, &v1_records, start, end).expect("v1 evidence builds");
    let e2 = build_evidence_v2(&v2_hooks, &v2_records, &sources, start, end, &[])
        .expect("v2 evidence builds");
    assert_eq!(e2.get("format"), Some(&JsonValue::text(EVIDENCE_FORMAT)));
    assert_eq!(render_json(&e2), render_json(&e1));

    let m1 = render_markdown(&r1);
    let m2 = render_markdown_v2(&r2);
    assert_eq!(m2.as_bytes(), m1.as_bytes());

    let empty_cmd_config = r#"{
        "hooks": {
            "PreToolUse": [
                {"matcher": "Bash", "hooks": [{"command": "./guard.sh"}]}
            ],
            "Stop": [
                {"hooks": [{"command": "./stop.sh"}]}
            ]
        }
    }"#;
    let empty_cmd_session = [
        r#"{"type":"attachment","timestamp":"2026-03-01T12:10:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","hookName":"PreToolUse:orphan","command":""}}"#,
        r#"{"type":"system","subtype":"stop_hook_summary","timestamp":"2026-03-01T12:10:01Z","hookInfos":[{"command":""}],"preventedContinuation":false,"hasOutput":false}"#,
    ]
    .join("\n");
    let ec_v1_hooks = parse_config(&parse_json(empty_cmd_config).expect("ec json")).expect("ec v1");
    let ec_v1_records = parse_session_text(&empty_cmd_session, 0).expect("ec v1 session");
    let ec_v2_hooks = parse_hooks_v2_text(empty_cmd_config).expect("ec v2");
    let ec_v2_records = parse_session_v2_text(&empty_cmd_session, 0).expect("ec v2 session");
    let ec_r1 = build_report(
        &ec_v1_hooks,
        &ec_v1_records,
        "settings.json",
        &sources,
        None,
        None,
    )
    .expect("ec r1");
    let ec_r2 = build_report_v2(
        &ec_v2_hooks,
        &ec_v2_records,
        "settings.json",
        &sources,
        None,
        None,
        &[],
    )
    .expect("ec r2");
    assert_eq!(render_json(&ec_r2), render_json(&ec_r1));
    let ec_unconf = ec_r2
        .get("unconfigured_runs")
        .and_then(JsonValue::as_list)
        .expect("empty command unconfigured list");
    assert_eq!(ec_unconf.len(), 2);
    assert_eq!(ec_unconf[0].get("command"), Some(&JsonValue::text("")));
    assert_eq!(ec_unconf[1].get("command"), Some(&JsonValue::text("")));
    let ec_e1 = build_evidence(&ec_v1_hooks, &ec_v1_records, None, None).expect("ec e1");
    let ec_e2 =
        build_evidence_v2(&ec_v2_hooks, &ec_v2_records, &sources, None, None, &[]).expect("ec e2");
    assert_eq!(render_json(&ec_e2), render_json(&ec_e1));
    assert_eq!(
        render_markdown_v2(&ec_r2).as_bytes(),
        render_markdown(&ec_r1).as_bytes()
    );

    let legacy_config = r#"{
        "hooks": {
            "SubagentPreToolUse": [
                {"matcher": "Bash", "hooks": [{"command": "./sub-legacy.sh"}]}
            ],
            "": [
                {"hooks": [{"command": "./empty-event.sh"}]}
            ],
            "PostToolUse": [
                {"matcher": "Bash", "hooks": [{"command": "./post-bash.sh"}]}
            ]
        }
    }"#;
    let legacy_session = [
        r#"{"type":"assistant","timestamp":"2026-03-01T12:15:00Z","message":{"content":[{"type":"tool_use","id":"l1","name":"Bash"}]}}"#,
        r#"{"type":"user","timestamp":"2026-03-01T12:15:01Z","message":{"content":[{"type":"tool_result","tool_use_id":"l1","is_error":true,"content":"exit 1"}]}}"#,
    ]
    .join("\n");
    let leg_v1_hooks = parse_config(&parse_json(legacy_config).expect("leg json")).expect("leg v1");
    let leg_v1_records = parse_session_text(&legacy_session, 0).expect("leg v1 session");
    let leg_v2_hooks = parse_hooks_v2_text(legacy_config).expect("leg v2");
    let leg_v2_records = parse_session_v2_text(&legacy_session, 0).expect("leg v2 session");
    let leg_r1 = build_report(
        &leg_v1_hooks,
        &leg_v1_records,
        "settings.json",
        &sources,
        None,
        None,
    )
    .expect("leg r1");
    let leg_r2 = build_report_v2(
        &leg_v2_hooks,
        &leg_v2_records,
        "settings.json",
        &sources,
        None,
        None,
        &[],
    )
    .expect("leg r2");
    assert_eq!(render_json(&leg_r2), render_json(&leg_r1));
    let leg_e1 = build_evidence(&leg_v1_hooks, &leg_v1_records, None, None).expect("leg e1");
    let leg_e2 = build_evidence_v2(&leg_v2_hooks, &leg_v2_records, &sources, None, None, &[])
        .expect("leg e2");
    assert_eq!(render_json(&leg_e2), render_json(&leg_e1));
    assert_eq!(
        render_markdown_v2(&leg_r2).as_bytes(),
        render_markdown(&leg_r1).as_bytes()
    );

    let post_only_config = r#"{
        "hooks": {
            "PostToolUse": [
                {"matcher": "Bash", "hooks": [{"command": "./post-bash.sh"}]}
            ]
        }
    }"#;
    let post_with_unrelated_session_start = [
        r#"{"type":"system","subtype":"session_start","timestamp":"2026-03-01T12:20:00Z","source":"startup"}"#,
        r#"{"type":"assistant","timestamp":"2026-03-01T12:20:01Z","message":{"content":[{"type":"tool_use","id":"p1","name":"Bash"}]}}"#,
        r#"{"type":"user","timestamp":"2026-03-01T12:20:02Z","message":{"content":[{"type":"tool_result","tool_use_id":"p1","is_error":true,"content":"command failed"}]}}"#,
    ]
    .join("\n");
    let po_v1_hooks = parse_config(&parse_json(post_only_config).expect("po json")).expect("po v1");
    let po_v1_records =
        parse_session_text(&post_with_unrelated_session_start, 0).expect("po v1 session");
    let po_v2_hooks = parse_hooks_v2_text(post_only_config).expect("po v2");
    let po_v2_records =
        parse_session_v2_text(&post_with_unrelated_session_start, 0).expect("po v2 session");
    let po_r1 = build_report(
        &po_v1_hooks,
        &po_v1_records,
        "settings.json",
        &sources,
        None,
        None,
    )
    .expect("po r1");
    let po_r2 = build_report_v2(
        &po_v2_hooks,
        &po_v2_records,
        "settings.json",
        &sources,
        None,
        None,
        &[],
    )
    .expect("po r2");
    assert_eq!(render_json(&po_r2), render_json(&po_r1));
    let po_hooks_list = po_r2
        .get("hooks")
        .and_then(JsonValue::as_list)
        .expect("po hooks list");
    assert_eq!(
        po_hooks_list[0].get("class"),
        Some(&JsonValue::text("firing-without-effect"))
    );
    let po_e1 = build_evidence(&po_v1_hooks, &po_v1_records, None, None).expect("po e1");
    let po_e2 =
        build_evidence_v2(&po_v2_hooks, &po_v2_records, &sources, None, None, &[]).expect("po e2");
    assert_eq!(render_json(&po_e2), render_json(&po_e1));
    assert_eq!(
        render_markdown_v2(&po_r2).as_bytes(),
        render_markdown(&po_r1).as_bytes()
    );
}

#[test]
fn test_v2_emits_report_evidence_and_markdown_v2_without_prompt_agent_collision() {
    let dir = TempDir::new("v2_outputs");
    let user_path = dir.path().join("user.json");
    let project_path = dir.path().join("project.json");

    std::fs::write(
        &user_path,
        r#"{
            "hooks": {
                "PreToolUse": [
                    {
                        "matcher": "Bash",
                        "hooks": [
                            {"command": "./cmd-guard.sh"},
                            {"type": "http", "url": "https://hooks.example.test/check"},
                            {"type": "prompt", "prompt": "Verify safety invariants"},
                            {"type": "agent", "prompt": "Verify safety invariants"}
                        ]
                    }
                ]
            }
        }"#,
    )
    .expect("write user");

    std::fs::write(
        &project_path,
        r#"{
            "hooks": {
                "PostToolUse": [
                    {
                        "matcher": "Write",
                        "hooks": [
                            {"type": "mcp_tool", "mcp_tool": "mcp__lint__run"}
                        ]
                    }
                ]
            }
        }"#,
    )
    .expect("write project");

    let hooks = load_layered_configs(&[
        ("user", user_path.as_path()),
        ("project", project_path.as_path()),
    ])
    .expect("layered load");

    let session_text = [
        r#"{"type":"attachment","timestamp":"2026-03-01T13:00:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","command":"./cmd-guard.sh","content":"ok"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T13:00:01Z","attachment":{"type":"hook_blocking_error","hookEvent":"PreToolUse","hookType":"prompt","prompt":"Verify safety invariants","content":"denied"}}"#,
    ]
    .join("\n");
    let records = parse_session_v2_text(&session_text, 0).expect("session parses");
    let sources = vec!["s1.jsonl".to_string()];

    let findings = vec![
        StaticFinding {
            severity: StaticSeverity::Error,
            code: "HD-S001".to_string(),
            message: "Script is not executable".to_string(),
            hook_id: Some("hook-001".to_string()),
            path: Some("./cmd-guard.sh".to_string()),
        },
        StaticFinding {
            severity: StaticSeverity::Warning,
            code: "HD-S002".to_string(),
            message: "HTTP hook uses default timeout".to_string(),
            hook_id: Some("hook-002".to_string()),
            path: None,
        },
    ];

    let report = build_report_v2(&hooks, &records, "layered", &sources, None, None, &findings)
        .expect("report v2 builds");
    assert_eq!(
        report.get("format"),
        Some(&JsonValue::text(REPORT_FORMAT_V2))
    );
    assert_eq!(
        object_keys(&report),
        vec![
            "format",
            "window",
            "summary",
            "hooks",
            "near_misses",
            "unconfigured_runs",
            "static_findings",
        ]
    );

    let summary = report.get("summary").expect("summary exists");
    assert_eq!(summary.get("total_hooks"), Some(&JsonValue::Int(5)));
    assert_eq!(summary.get("firing"), Some(&JsonValue::Int(2)));
    assert_eq!(summary.get("silent"), Some(&JsonValue::Int(3)));
    assert_eq!(summary.get("static_errors"), Some(&JsonValue::Int(1)));
    assert_eq!(summary.get("static_warnings"), Some(&JsonValue::Int(1)));

    let hook_entries = report
        .get("hooks")
        .and_then(JsonValue::as_list)
        .expect("hooks list");
    assert_eq!(hook_entries.len(), 5);
    for entry in hook_entries {
        assert_eq!(
            object_keys(entry),
            vec![
                "id",
                "event",
                "matcher",
                "hook_type",
                "command",
                "target",
                "config_layer",
                "class",
                "matched_calls",
                "ran_count",
                "effects",
                "missing_runs",
                "notes",
            ]
        );
    }

    assert_eq!(
        hook_entries[0].get("command"),
        Some(&JsonValue::text("./cmd-guard.sh"))
    );
    assert_eq!(hook_entries[1].get("command"), Some(&JsonValue::Null));
    assert_eq!(
        hook_entries[1].get("target"),
        Some(&JsonValue::text("https://hooks.example.test/check"))
    );
    assert_eq!(
        hook_entries[2].get("hook_type"),
        Some(&JsonValue::text("prompt"))
    );
    assert_eq!(
        hook_entries[2].get("class"),
        Some(&JsonValue::text("firing"))
    );
    assert_eq!(
        hook_entries[3].get("hook_type"),
        Some(&JsonValue::text("agent"))
    );
    assert_eq!(
        hook_entries[3].get("class"),
        Some(&JsonValue::text("silent"))
    );
    assert_eq!(
        hook_entries[4].get("config_layer"),
        Some(&JsonValue::text("project"))
    );

    let evidence = build_evidence_v2(&hooks, &records, &sources, None, None, &findings)
        .expect("evidence v2 builds");
    assert_eq!(
        evidence.get("format"),
        Some(&JsonValue::text(EVIDENCE_FORMAT_V2))
    );
    assert_eq!(
        object_keys(&evidence),
        vec![
            "format",
            "window",
            "session_sources",
            "verdicts",
            "unconfigured",
            "static_findings",
        ]
    );

    let verdicts = evidence
        .get("verdicts")
        .and_then(JsonValue::as_list)
        .expect("verdicts list");
    assert_eq!(verdicts.len(), 5);
    for verdict in verdicts {
        assert_eq!(
            object_keys(verdict),
            vec![
                "event",
                "matcher",
                "hook_type",
                "command",
                "target",
                "class",
                "matched",
                "ran",
                "effects",
                "first_ran_at",
                "last_ran_at",
            ]
        );
    }
    assert_eq!(
        verdicts[2].get("hook_type"),
        Some(&JsonValue::text("prompt"))
    );
    assert_eq!(
        verdicts[2].get("target"),
        Some(&JsonValue::text("Verify safety invariants"))
    );
    assert_eq!(verdicts[2].get("class"), Some(&JsonValue::text("firing")));
    assert_eq!(verdicts[2].get("ran"), Some(&JsonValue::Int(1)));
    assert_eq!(
        verdicts[3].get("hook_type"),
        Some(&JsonValue::text("agent"))
    );
    assert_eq!(
        verdicts[3].get("target"),
        Some(&JsonValue::text("Verify safety invariants"))
    );
    assert_eq!(verdicts[3].get("class"), Some(&JsonValue::text("silent")));
    assert_eq!(verdicts[3].get("ran"), Some(&JsonValue::Int(0)));

    let md = render_markdown_v2(&report);
    assert!(md.contains("### ./cmd-guard.sh\n"));
    assert!(md.contains("### [http] https://hooks.example.test/check\n"));
    assert!(md.contains("### [prompt] Verify safety invariants\n"));
    assert!(md.contains("### [agent] Verify safety invariants\n"));
    assert!(md.contains("### [mcp_tool] mcp__lint__run\n"));
    assert!(md.contains("## Static findings\n"));
    assert!(md.contains("- [error] HD-S001 Script is not executable\n"));
    assert!(md.contains("- [warning] HD-S002 HTTP hook uses default timeout\n"));

    let report_no_findings =
        build_report_v2(&hooks, &records, "layered", &sources, None, None, &[])
            .expect("v2 report without static findings");
    assert_eq!(
        report_no_findings.get("format"),
        Some(&JsonValue::text(REPORT_FORMAT_V2))
    );
    let md_no_findings = render_markdown_v2(&report_no_findings);
    assert!(!md_no_findings.contains("## Static findings"));

    let single_cmd = parse_hooks_v2_text(
        r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"command":"./only.sh"}]}]}}"#,
    )
    .expect("single cmd");
    let promoted = build_report_v2(
        &single_cmd,
        &[],
        "settings.json",
        &sources,
        None,
        None,
        &findings,
    )
    .expect("static findings promote to v2");
    assert_eq!(
        promoted.get("format"),
        Some(&JsonValue::text(REPORT_FORMAT_V2))
    );

    let project_cmd_path = dir.path().join("project_cmd.json");
    std::fs::write(
        &project_cmd_path,
        r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"command":"./proj-cmd.sh"}]}]}}"#,
    )
    .expect("write project cmd");
    let project_cmd_hooks =
        load_layered_configs(&[("project", project_cmd_path.as_path())]).expect("project cmd load");
    assert_eq!(project_cmd_hooks[0].hook_type, HookType::Command);
    assert_eq!(project_cmd_hooks[0].config_layer, ConfigLayer::Project);
    let project_cmd_report = build_report_v2(
        &project_cmd_hooks,
        &[],
        "project.json",
        &sources,
        None,
        None,
        &[],
    )
    .expect("project layer promotes report to v2");
    assert_eq!(
        project_cmd_report.get("format"),
        Some(&JsonValue::text(REPORT_FORMAT_V2))
    );
    let project_cmd_entries = project_cmd_report
        .get("hooks")
        .and_then(JsonValue::as_list)
        .expect("project cmd hooks list");
    assert_eq!(
        project_cmd_entries[0].get("config_layer"),
        Some(&JsonValue::text("project"))
    );
    let project_cmd_evidence =
        build_evidence_v2(&project_cmd_hooks, &[], &sources, None, None, &[])
            .expect("project layer promotes evidence to v2");
    assert_eq!(
        project_cmd_evidence.get("format"),
        Some(&JsonValue::text(EVIDENCE_FORMAT_V2))
    );

    let prompt_only_hooks = parse_hooks_v2_text(
        r#"{
            "hooks": {
                "PreToolUse": [
                    {
                        "matcher": "Bash",
                        "hooks": [{"type": "prompt", "prompt": "Shared safety check"}]
                    },
                    {
                        "matcher": "Write",
                        "hooks": [{"type": "prompt", "prompt": "Other prompt check"}]
                    }
                ]
            }
        }"#,
    )
    .expect("prompt only hooks parse");
    let unconf_agent_session = [
        r#"{"type":"attachment","timestamp":"2026-03-01T13:10:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","hookType":"agent","prompt":"Shared safety check","hookName":"PreToolUse:Shared safety check","content":"agent ran"}}"#,
        r#"{"type":"attachment","timestamp":"2026-03-01T13:10:01Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","hookType":"agent","prompt":"Shared safety check","hookName":"PreToolUse:Write","content":"agent cross name"}}"#,
    ]
    .join("\n");
    let unconf_agent_records =
        parse_session_v2_text(&unconf_agent_session, 0).expect("unconf agent session parses");
    let unconf_agent_exam = examine_hooks_v2(
        &prompt_only_hooks,
        &unconf_agent_records,
        None,
        None,
        &sources,
        &[],
    )
    .expect("unconf agent exam succeeds");
    assert_eq!(unconf_agent_exam.verdicts[0].ran_count, 0);
    assert_eq!(unconf_agent_exam.verdicts[1].ran_count, 0);
    assert_eq!(unconf_agent_exam.unconfigured_runs.len(), 2);
    assert_eq!(
        unconf_agent_exam.unconfigured_runs[0].get("command"),
        Some(&JsonValue::text("Shared safety check"))
    );
    assert_eq!(
        unconf_agent_exam.unconfigured_runs[1].get("command"),
        Some(&JsonValue::text("Shared safety check"))
    );

    let webhook_session = r#"{"type":"attachment","timestamp":"2026-03-01T13:15:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","hookType":"webhook","command":"./only.sh","content":"from webhook"}}"#;
    let webhook_records =
        parse_session_v2_text(webhook_session, 0).expect("webhook session parses");
    let webhook_exam = examine_hooks_v2(&single_cmd, &webhook_records, None, None, &sources, &[])
        .expect("webhook exam succeeds");
    assert_eq!(webhook_exam.verdicts[0].ran_count, 0);
    assert_eq!(webhook_exam.verdicts[0].outcome, AuditOutcomeV2::Silent);
    assert_eq!(webhook_exam.unconfigured_runs.len(), 1);
    assert_eq!(
        webhook_exam.unconfigured_runs[0].get("command"),
        Some(&JsonValue::text("./only.sh"))
    );
    let webhook_report = build_report_v2(
        &single_cmd,
        &webhook_records,
        "settings.json",
        &sources,
        None,
        None,
        &[],
    )
    .expect("webhook report succeeds");
    let webhook_entries = webhook_report
        .get("hooks")
        .and_then(JsonValue::as_list)
        .expect("webhook hooks");
    assert_eq!(
        webhook_entries[0].get("class"),
        Some(&JsonValue::text("silent"))
    );
    assert_eq!(
        webhook_entries[0]
            .get("evidence")
            .and_then(|ev| ev.get("ran")),
        Some(&JsonValue::Int(0))
    );
}

#[test]
fn test_v2_validators_accept_genuine_outputs_and_refuse_mutations() {
    let config_text = r#"{
        "hooks": {
            "PreToolUse": [
                {
                    "matcher": "Bash",
                    "hooks": [
                        {"command": "./check.sh"},
                        {"type": "prompt", "prompt": "Inspect shell call"}
                    ]
                }
            ]
        }
    }"#;
    let session_text = r#"{"type":"attachment","timestamp":"2026-03-01T14:00:00Z","attachment":{"type":"hook_success","hookEvent":"PreToolUse","command":"./check.sh","content":"passed"}}"#;
    let hooks = parse_hooks_v2_text(config_text).expect("hooks parse");
    let records = parse_session_v2_text(session_text, 0).expect("session parses");
    let sources = vec!["run.jsonl".to_string()];
    let findings = vec![StaticFinding {
        severity: StaticSeverity::Warning,
        code: "HD-W001".to_string(),
        message: "Synthetic warning".to_string(),
        hook_id: None,
        path: None,
    }];

    let report = build_report_v2(
        &hooks,
        &records,
        "settings.json",
        &sources,
        None,
        None,
        &findings,
    )
    .expect("report builds");
    let evidence = build_evidence_v2(&hooks, &records, &sources, None, None, &findings)
        .expect("evidence builds");
    let markdown = render_markdown_v2(&report);

    assert_eq!(
        validate_report_v2(
            &report,
            &hooks,
            &records,
            "settings.json",
            &sources,
            None,
            None,
            &findings,
        ),
        Ok(true)
    );
    let reparsed_report = parse_json(&render_json(&report)).expect("reparses");
    assert_eq!(
        validate_report_v2(
            &reparsed_report,
            &hooks,
            &records,
            "settings.json",
            &sources,
            None,
            None,
            &findings,
        ),
        Ok(true)
    );

    assert_eq!(
        validate_evidence_v2(&evidence, &hooks, &records, &sources, None, None, &findings),
        Ok(true)
    );
    let reparsed_evidence = parse_json(&render_json(&evidence)).expect("reparses");
    assert_eq!(
        validate_evidence_v2(
            &reparsed_evidence,
            &hooks,
            &records,
            &sources,
            None,
            None,
            &findings,
        ),
        Ok(true)
    );

    assert_eq!(
        validate_markdown_v2(
            markdown.as_bytes(),
            &hooks,
            &records,
            "settings.json",
            &sources,
            None,
            None,
            &findings,
        ),
        Ok(true)
    );

    let bad_window_report = validate_report_v2(
        &report,
        &hooks,
        &records,
        "settings.json",
        &sources,
        Some("bad-time"),
        None,
        &findings,
    )
    .expect_err("invalid window refuses");
    assert_eq!(
        bad_window_report.message(),
        "the window start is not a timestamp"
    );
    let bad_window_evidence = validate_evidence_v2(
        &evidence,
        &hooks,
        &records,
        &sources,
        Some("bad-time"),
        None,
        &findings,
    )
    .expect_err("invalid window refuses");
    assert_eq!(
        bad_window_evidence.message(),
        "the window start is not a timestamp"
    );
    let bad_window_md = validate_markdown_v2(
        markdown.as_bytes(),
        &hooks,
        &records,
        "settings.json",
        &sources,
        Some("bad-time"),
        None,
        &findings,
    )
    .expect_err("invalid window refuses");
    assert_eq!(
        bad_window_md.message(),
        "the window start is not a timestamp"
    );

    let wrong_format_report = with_mutated_key(&report, "format", JsonValue::text(REPORT_FORMAT));
    assert!(validate_report_v2(
        &wrong_format_report,
        &hooks,
        &records,
        "settings.json",
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let extra_key_report = with_extra_key(&report, "extra", JsonValue::Bool(true));
    assert!(validate_report_v2(
        &extra_key_report,
        &hooks,
        &records,
        "settings.json",
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let missing_key_report = without_key(&report, "static_findings");
    assert!(validate_report_v2(
        &missing_key_report,
        &hooks,
        &records,
        "settings.json",
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let mutated_summary = with_mutated_key(
        report.get("summary").expect("summary"),
        "firing",
        JsonValue::Int(99),
    );
    let mutated_report = with_mutated_key(&report, "summary", mutated_summary);
    assert!(validate_report_v2(
        &mutated_report,
        &hooks,
        &records,
        "settings.json",
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let wrong_format_evidence =
        with_mutated_key(&evidence, "format", JsonValue::text(EVIDENCE_FORMAT));
    assert!(validate_evidence_v2(
        &wrong_format_evidence,
        &hooks,
        &records,
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());
    let extra_key_evidence = with_extra_key(&evidence, "extra", JsonValue::Int(1));
    assert!(validate_evidence_v2(
        &extra_key_evidence,
        &hooks,
        &records,
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());
    let missing_key_evidence = without_key(&evidence, "unconfigured");
    assert!(validate_evidence_v2(
        &missing_key_evidence,
        &hooks,
        &records,
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let dup_top_report = JsonValue::Object(
        report
            .as_object()
            .expect("report object")
            .iter()
            .map(|(k, v)| {
                if k == "window" {
                    ("format".to_string(), JsonValue::text(REPORT_FORMAT_V2))
                } else {
                    (k.clone(), v.clone())
                }
            })
            .collect(),
    );
    assert_eq!(dup_top_report, report);
    assert!(validate_report_v2(
        &dup_top_report,
        &hooks,
        &records,
        "settings.json",
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let dup_window = JsonValue::Object(vec![
        ("start".to_string(), JsonValue::Null),
        ("start".to_string(), JsonValue::Null),
    ]);
    let dup_nested_report = with_mutated_key(&report, "window", dup_window.clone());
    assert_eq!(dup_nested_report, report);
    assert!(validate_report_v2(
        &dup_nested_report,
        &hooks,
        &records,
        "settings.json",
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let dup_top_evidence = JsonValue::Object(
        evidence
            .as_object()
            .expect("evidence object")
            .iter()
            .map(|(k, v)| {
                if k == "window" {
                    ("format".to_string(), JsonValue::text(EVIDENCE_FORMAT_V2))
                } else {
                    (k.clone(), v.clone())
                }
            })
            .collect(),
    );
    assert_eq!(dup_top_evidence, evidence);
    assert!(validate_evidence_v2(
        &dup_top_evidence,
        &hooks,
        &records,
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let dup_nested_evidence = with_mutated_key(&evidence, "window", dup_window);
    assert_eq!(dup_nested_evidence, evidence);
    assert!(validate_evidence_v2(
        &dup_nested_evidence,
        &hooks,
        &records,
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let altered_md = markdown.replace("Synthetic warning", "Altered warning");
    assert!(validate_markdown_v2(
        altered_md.as_bytes(),
        &hooks,
        &records,
        "settings.json",
        &sources,
        None,
        None,
        &findings,
    )
    .is_err());

    let v1_hooks = parse_hooks_v2_text(
        r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"command":"./check.sh"}]}]}}"#,
    )
    .expect("v1 hooks");
    let v1_report = build_report_v2(
        &v1_hooks,
        &records,
        "settings.json",
        &sources,
        None,
        None,
        &[],
    )
    .expect("v1-compat report");
    let v1_evidence =
        build_evidence_v2(&v1_hooks, &records, &sources, None, None, &[]).expect("v1-compat ev");
    let v1_md = render_markdown_v2(&v1_report);
    assert_eq!(
        validate_report_v2(
            &v1_report,
            &v1_hooks,
            &records,
            "settings.json",
            &sources,
            None,
            None,
            &[],
        ),
        Ok(true)
    );
    assert_eq!(
        validate_evidence_v2(&v1_evidence, &v1_hooks, &records, &sources, None, None, &[]),
        Ok(true)
    );
    assert_eq!(
        validate_markdown_v2(
            v1_md.as_bytes(),
            &v1_hooks,
            &records,
            "settings.json",
            &sources,
            None,
            None,
            &[],
        ),
        Ok(true)
    );
}
