//! Multi-harness static hook linter under Slice HD-3 obligations
//! LN-1 through LN-6.
//!
//! Covers Claude Code, Cursor, and Gemini CLI static hook
//! configurations with zero network access and zero hook command
//! execution, reusing StaticSeverity and StaticFinding from v2 so
//! lint findings integrate directly with hookdoctor-report/2,
//! hookdoctor-evidence/2, and Markdown v2 alongside hookdoctor-lint/1.

use std::collections::BTreeSet;
use std::path::Path;

use crate::errors::HookdoctorError;
use crate::examine::levenshtein;
use crate::jsonvalue::JsonValue;
use crate::reader::{read_json_document, read_json_file};
use crate::regexlite;
use crate::v2::{
    parse_hooks_v2, ConfigLayer, HookEntryV2, HookType, StaticFinding, StaticSeverity,
};

/// The format name of the JSON static lint report.
pub const LINT_FORMAT: &str = "hookdoctor-lint/1";

const CLAUDE_KNOWN_EVENTS: [&str; 14] = [
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "UserPromptSubmit",
    "Stop",
    "StopFailure",
    "SessionStart",
    "SessionEnd",
    "Notification",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
];

const CLAUDE_UNMATCHED_EVENTS: [&str; 2] = ["Stop", "UserPromptSubmit"];

const CURSOR_KNOWN_EVENTS: [&str; 9] = [
    "beforeShellExecution",
    "afterShellExecution",
    "beforeMCPExecution",
    "afterMCPExecution",
    "beforeReadFile",
    "afterFileEdit",
    "beforeSubmitPrompt",
    "stop",
    "subagentStop",
];

const CURSOR_UNMATCHED_EVENTS: [&str; 3] = ["beforeSubmitPrompt", "stop", "subagentStop"];

const GEMINI_KNOWN_EVENTS: [&str; 11] = [
    "BeforeAgent",
    "AfterAgent",
    "BeforeModel",
    "AfterModel",
    "BeforeToolSelection",
    "BeforeTool",
    "AfterTool",
    "PreCompress",
    "Notification",
    "SessionStart",
    "SessionEnd",
];

const GEMINI_UNMATCHED_EVENTS: [&str; 4] =
    ["BeforeAgent", "AfterAgent", "SessionStart", "SessionEnd"];

/// Supported coding harness variants of obligation LN-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HarnessKind {
    Claude,
    Cursor,
    Gemini,
}

impl HarnessKind {
    /// Lowercase canonical identifier for the harness.
    pub fn as_str(&self) -> &'static str {
        match self {
            HarnessKind::Claude => "claude",
            HarnessKind::Cursor => "cursor",
            HarnessKind::Gemini => "gemini",
        }
    }

    /// Parse a canonical harness identifier.
    pub fn parse(name: &str) -> Result<Self, HookdoctorError> {
        match name {
            "claude" => Ok(HarnessKind::Claude),
            "cursor" => Ok(HarnessKind::Cursor),
            "gemini" => Ok(HarnessKind::Gemini),
            _ => Err(HookdoctorError::new("an unknown harness name was supplied")),
        }
    }
}

/// Known hook event names for a harness.
pub fn known_events(harness: HarnessKind) -> &'static [&'static str] {
    match harness {
        HarnessKind::Claude => &CLAUDE_KNOWN_EVENTS,
        HarnessKind::Cursor => &CURSOR_KNOWN_EVENTS,
        HarnessKind::Gemini => &GEMINI_KNOWN_EVENTS,
    }
}

/// Events with no matchable subject for a harness.
pub fn unmatched_events(harness: HarnessKind) -> &'static [&'static str] {
    match harness {
        HarnessKind::Claude => &CLAUDE_UNMATCHED_EVENTS,
        HarnessKind::Cursor => &CURSOR_UNMATCHED_EVENTS,
        HarnessKind::Gemini => &GEMINI_UNMATCHED_EVENTS,
    }
}

/// Select the target harness from an optional explicit override and
/// configuration path per obligation LN-1.
///
/// Explicit harness always wins. Otherwise normalized path segments
/// ending in `.cursor/hooks.json` select Cursor, `.gemini/settings.json`
/// select Gemini, and any other path defaults to Claude without
/// inspecting file contents or guessing from unknown event names.
pub fn detect_harness(config_path: &Path, explicit: Option<HarnessKind>) -> HarnessKind {
    if let Some(harness) = explicit {
        return harness;
    }
    let normalized = config_path.to_string_lossy().replace('\\', "/");
    let mut segments: Vec<&str> = Vec::new();
    for segment in normalized.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            if let Some(last) = segments.last() {
                if *last != ".." {
                    segments.pop();
                    continue;
                }
            }
            segments.push("..");
        } else {
            segments.push(segment);
        }
    }
    if segments.len() >= 2 {
        let parent = segments[segments.len() - 2];
        let file_name = segments[segments.len() - 1];
        if parent == ".cursor" && file_name == "hooks.json" {
            return HarnessKind::Cursor;
        }
        if parent == ".gemini" && file_name == "settings.json" {
            return HarnessKind::Gemini;
        }
    }
    HarnessKind::Claude
}

/// One configured Cursor `.cursor/hooks.json` hook entry of LN-2.
#[derive(Debug, Clone, PartialEq)]
pub struct CursorHookEntry {
    pub id: String,
    pub event: String,
    pub matcher: Option<String>,
    pub hook_type: HookType,
    pub command: Option<String>,
    pub target: String,
    pub timeout: Option<f64>,
    pub fail_closed: Option<bool>,
    pub loop_limit: Option<i64>,
}

impl CursorHookEntry {
    /// Convert this Cursor hook entry into the shared HookEntryV2 shape.
    pub fn to_v2_entry(&self, layer: ConfigLayer) -> HookEntryV2 {
        HookEntryV2 {
            id: self.id.clone(),
            event: self.event.clone(),
            matcher: self.matcher.clone(),
            hook_type: self.hook_type,
            command: self.command.clone(),
            target: self.target.clone(),
            timeout: self.timeout,
            model: None,
            headers: std::collections::BTreeMap::new(),
            config_layer: layer,
        }
    }
}

/// One configured Gemini CLI `.gemini/settings.json` hook entry of LN-3.
#[derive(Debug, Clone, PartialEq)]
pub struct GeminiHookEntry {
    pub id: String,
    pub event: String,
    pub matcher: Option<String>,
    pub sequential: Option<bool>,
    pub name: Option<String>,
    pub hook_type: HookType,
    pub command: String,
    pub timeout: Option<f64>,
}

impl GeminiHookEntry {
    /// Convert this Gemini hook entry into the shared HookEntryV2 shape.
    pub fn to_v2_entry(&self, layer: ConfigLayer) -> HookEntryV2 {
        HookEntryV2 {
            id: self.id.clone(),
            event: self.event.clone(),
            matcher: self.matcher.clone(),
            hook_type: self.hook_type,
            command: Some(self.command.clone()),
            target: self.command.clone(),
            timeout: self.timeout,
            model: None,
            headers: std::collections::BTreeMap::new(),
            config_layer: layer,
        }
    }
}

/// One static lint finding emitted under LN-4 and LN-5.
///
/// Reuses `v2::StaticSeverity` directly and converts seamlessly into
/// `v2::StaticFinding` for v2 reports, evidence, and Markdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintFinding {
    pub code: String,
    pub severity: StaticSeverity,
    pub event: Option<String>,
    pub hook_id: Option<String>,
    pub config_path: Option<String>,
    pub message: String,
    pub suggestion: Option<String>,
}

impl LintFinding {
    /// Convert this lint finding into `v2::StaticFinding`.
    pub fn to_static_finding(&self) -> StaticFinding {
        StaticFinding {
            severity: self.severity,
            code: self.code.clone(),
            message: self.message.clone(),
            hook_id: self.hook_id.clone(),
            path: self.config_path.clone(),
        }
    }

    /// Serialize this finding into the `hookdoctor-lint/1` JSON shape.
    pub fn as_json(&self) -> JsonValue {
        JsonValue::object(vec![
            ("code", JsonValue::text(self.code.clone())),
            ("severity", JsonValue::text(self.severity.as_str())),
            ("event", JsonValue::optional_text(&self.event)),
            ("hook_id", JsonValue::optional_text(&self.hook_id)),
            ("config_path", JsonValue::optional_text(&self.config_path)),
            ("message", JsonValue::text(self.message.clone())),
            ("suggestion", JsonValue::optional_text(&self.suggestion)),
        ])
    }
}

impl From<&LintFinding> for StaticFinding {
    fn from(finding: &LintFinding) -> Self {
        finding.to_static_finding()
    }
}

impl From<LintFinding> for StaticFinding {
    fn from(finding: LintFinding) -> Self {
        finding.to_static_finding()
    }
}

/// Convert a slice of lint findings into `v2::StaticFinding` values
/// preserving deterministic order.
pub fn to_static_findings(findings: &[LintFinding]) -> Vec<StaticFinding> {
    findings
        .iter()
        .map(LintFinding::to_static_finding)
        .collect()
}

fn parse_optional_timeout(entry: &JsonValue) -> Result<Option<f64>, HookdoctorError> {
    match entry.get("timeout") {
        None => Ok(None),
        Some(JsonValue::Int(integer)) => {
            let value = *integer as f64;
            if value.is_finite() && value > 0.0 {
                Ok(Some(value))
            } else {
                Err(HookdoctorError::new(
                    "a hook entry carries an invalid timeout",
                ))
            }
        }
        Some(JsonValue::Float(number)) => {
            if number.is_finite() && *number > 0.0 {
                Ok(Some(*number))
            } else {
                Err(HookdoctorError::new(
                    "a hook entry carries an invalid timeout",
                ))
            }
        }
        Some(JsonValue::BigInt(digits)) => match digits.parse::<f64>() {
            Ok(value) if value.is_finite() && value > 0.0 => Ok(Some(value)),
            _ => Err(HookdoctorError::new(
                "a hook entry carries an invalid timeout",
            )),
        },
        Some(_) => Err(HookdoctorError::new(
            "a hook entry carries an invalid timeout",
        )),
    }
}

fn parse_optional_matcher(container: &JsonValue) -> Result<Option<String>, HookdoctorError> {
    let matcher = match container.get("matcher") {
        None | Some(JsonValue::Null) => None,
        Some(JsonValue::Text(text)) => Some(text.clone()),
        Some(_) => return Err(HookdoctorError::new("a matcher is not a string")),
    };
    if let Some(pattern) = &matcher {
        if !pattern.is_empty() && pattern != "*" && !regexlite::pattern_compiles(pattern) {
            return Err(HookdoctorError::new("a matcher is not a valid pattern"));
        }
    }
    Ok(matcher)
}

/// Parse a decoded Cursor `.cursor/hooks.json` document per LN-2.
pub fn parse_cursor_hooks(document: &JsonValue) -> Result<Vec<CursorHookEntry>, HookdoctorError> {
    if document.as_object().is_none() {
        return Err(HookdoctorError::new(
            "the configuration is not a JSON object",
        ));
    }
    match document.get("version") {
        Some(JsonValue::Int(1)) => {}
        _ => {
            return Err(HookdoctorError::new(
                "the Cursor configuration requires integer version 1",
            ));
        }
    }
    let hooks_object = match document.get("hooks").and_then(JsonValue::as_object) {
        Some(pairs) => pairs,
        None => return Err(HookdoctorError::new("the hooks value is not an object")),
    };
    let mut entries = Vec::new();
    for (event, hooks_val) in hooks_object {
        let items = match hooks_val.as_list() {
            Some(list) => list,
            None => {
                return Err(HookdoctorError::new(
                    "a Cursor hooks event does not carry a list of hooks",
                ));
            }
        };
        for (index, item) in items.iter().enumerate() {
            if item.as_object().is_none() {
                return Err(HookdoctorError::new("a hook entry is not an object"));
            }
            let hook_type = match item.get("type") {
                None => HookType::Command,
                Some(JsonValue::Text(text)) if text == "command" => HookType::Command,
                Some(JsonValue::Text(text)) if text == "prompt" => HookType::Prompt,
                Some(JsonValue::Text(text)) if text.is_empty() => {
                    return Err(HookdoctorError::new("a Cursor hook entry carries no type"));
                }
                Some(JsonValue::Text(_)) => {
                    return Err(HookdoctorError::new(
                        "a Cursor hook entry carries an unknown type",
                    ));
                }
                Some(_) => {
                    return Err(HookdoctorError::new("a Cursor hook entry carries no type"));
                }
            };
            let required_field = match hook_type {
                HookType::Command => "command",
                HookType::Prompt => "prompt",
                _ => unreachable!("Cursor only permits command and prompt"),
            };
            let target = match item.get(required_field) {
                Some(JsonValue::Text(text)) if !text.is_empty() => text.clone(),
                _ => {
                    return Err(HookdoctorError::new(format!(
                        "a Cursor {} hook entry carries no {required_field}",
                        hook_type.as_str()
                    )));
                }
            };
            let matcher = parse_optional_matcher(item)?;
            let timeout = parse_optional_timeout(item)?;
            let fail_closed = match item.get("failClosed") {
                None => None,
                Some(JsonValue::Bool(flag)) => Some(*flag),
                Some(_) => {
                    return Err(HookdoctorError::new(
                        "a Cursor hook entry carries an invalid failClosed flag",
                    ));
                }
            };
            let loop_limit = match item.get("loop_limit") {
                None | Some(JsonValue::Null) => None,
                Some(JsonValue::Int(limit)) if *limit >= 0 => Some(*limit),
                Some(_) => {
                    return Err(HookdoctorError::new(
                        "a Cursor hook entry carries an invalid loop_limit",
                    ));
                }
            };
            let command = if hook_type == HookType::Command {
                Some(target.clone())
            } else {
                None
            };
            entries.push(CursorHookEntry {
                id: format!("{event}:{index}"),
                event: event.clone(),
                matcher,
                hook_type,
                command,
                target,
                timeout,
                fail_closed,
                loop_limit,
            });
        }
    }
    Ok(entries)
}

/// Parse Cursor `.cursor/hooks.json` text per LN-2.
pub fn parse_cursor_hooks_text(text: &str) -> Result<Vec<CursorHookEntry>, HookdoctorError> {
    let document = read_json_document(text, "configuration")?;
    parse_cursor_hooks(&document)
}

/// Load and parse a Cursor `.cursor/hooks.json` file per LN-2.
pub fn load_cursor_hooks(path: &Path) -> Result<Vec<CursorHookEntry>, HookdoctorError> {
    let document = read_json_file(path, "configuration")?;
    parse_cursor_hooks(&document)
}

/// Parse a decoded Gemini CLI `.gemini/settings.json` document per LN-3.
pub fn parse_gemini_hooks(document: &JsonValue) -> Result<Vec<GeminiHookEntry>, HookdoctorError> {
    if document.as_object().is_none() {
        return Err(HookdoctorError::new(
            "the configuration is not a JSON object",
        ));
    }
    let hooks_value = document.get("hooks");
    if matches!(hooks_value, None | Some(JsonValue::Null)) {
        return Ok(Vec::new());
    }
    let hooks_object = match hooks_value.and_then(JsonValue::as_object) {
        Some(pairs) => pairs,
        None => return Err(HookdoctorError::new("the hooks value is not an object")),
    };
    let mut entries = Vec::new();
    for (event, groups_val) in hooks_object {
        let groups = match groups_val.as_list() {
            Some(list) => list,
            None => {
                return Err(HookdoctorError::new(
                    "a Gemini hooks event does not carry a list of groups",
                ));
            }
        };
        for (group_index, group) in groups.iter().enumerate() {
            if group.as_object().is_none() {
                return Err(HookdoctorError::new("a matcher group is not an object"));
            }
            let matcher = parse_optional_matcher(group)?;
            let sequential = match group.get("sequential") {
                None => None,
                Some(JsonValue::Bool(flag)) => Some(*flag),
                Some(_) => {
                    return Err(HookdoctorError::new(
                        "a Gemini matcher group carries an invalid sequential flag",
                    ));
                }
            };
            let handlers = match group.get("hooks").and_then(JsonValue::as_list) {
                Some(list) => list,
                None => {
                    return Err(HookdoctorError::new(
                        "a matcher group carries no hooks list",
                    ));
                }
            };
            for (entry_index, handler) in handlers.iter().enumerate() {
                if handler.as_object().is_none() {
                    return Err(HookdoctorError::new("a hook entry is not an object"));
                }
                let name = match handler.get("name") {
                    None => None,
                    Some(JsonValue::Text(text)) if !text.is_empty() => Some(text.clone()),
                    Some(_) => {
                        return Err(HookdoctorError::new(
                            "a Gemini hook entry carries an invalid name",
                        ));
                    }
                };
                match handler.get("type") {
                    None => {}
                    Some(JsonValue::Text(text)) if text == "command" => {}
                    Some(JsonValue::Text(text)) if text.is_empty() => {
                        return Err(HookdoctorError::new("a Gemini hook entry carries no type"));
                    }
                    Some(JsonValue::Text(_)) => {
                        return Err(HookdoctorError::new(
                            "a Gemini hook entry carries an unknown type",
                        ));
                    }
                    Some(_) => {
                        return Err(HookdoctorError::new("a Gemini hook entry carries no type"));
                    }
                }
                let command = match handler.get("command") {
                    Some(JsonValue::Text(text)) if !text.is_empty() => text.clone(),
                    _ => {
                        return Err(HookdoctorError::new(
                            "a Gemini hook entry carries no command",
                        ));
                    }
                };
                let timeout = parse_optional_timeout(handler)?;
                entries.push(GeminiHookEntry {
                    id: format!("{event}:{group_index}:{entry_index}"),
                    event: event.clone(),
                    matcher: matcher.clone(),
                    sequential,
                    name,
                    hook_type: HookType::Command,
                    command,
                    timeout,
                });
            }
        }
    }
    Ok(entries)
}

/// Parse Gemini CLI `.gemini/settings.json` text per LN-3.
pub fn parse_gemini_hooks_text(text: &str) -> Result<Vec<GeminiHookEntry>, HookdoctorError> {
    let document = read_json_document(text, "configuration")?;
    parse_gemini_hooks(&document)
}

/// Load and parse a Gemini CLI `.gemini/settings.json` file per LN-3.
pub fn load_gemini_hooks(path: &Path) -> Result<Vec<GeminiHookEntry>, HookdoctorError> {
    let document = read_json_file(path, "configuration")?;
    parse_gemini_hooks(&document)
}

struct LintHookSpec {
    id: String,
    hook_type: HookType,
    target: String,
    timeout: Option<f64>,
}

struct LintGroupSpec {
    matcher: Option<String>,
    hooks: Vec<LintHookSpec>,
}

struct LintEventSpec {
    event: String,
    groups: Vec<LintGroupSpec>,
}

fn extract_claude_events(document: &JsonValue) -> Result<Vec<LintEventSpec>, HookdoctorError> {
    // Enforce every Slice HD-2 schema validation rule first.
    let _validated = parse_hooks_v2(document, ConfigLayer::Single)?;
    let hooks_value = document.get("hooks");
    if matches!(hooks_value, None | Some(JsonValue::Null)) {
        return Ok(Vec::new());
    }
    let hooks_object = match hooks_value.and_then(JsonValue::as_object) {
        Some(pairs) => pairs,
        None => return Ok(Vec::new()),
    };
    let mut events = Vec::new();
    for (event, groups_val) in hooks_object {
        let mut group_specs = Vec::new();
        if let Some(groups) = groups_val.as_list() {
            for (group_index, group) in groups.iter().enumerate() {
                let matcher = parse_optional_matcher(group)?;
                let mut hook_specs = Vec::new();
                if let Some(entries) = group.get("hooks").and_then(JsonValue::as_list) {
                    for (entry_index, entry) in entries.iter().enumerate() {
                        let hook_type = match entry.get("type").and_then(JsonValue::as_text) {
                            None => HookType::Command,
                            Some(name) => HookType::parse(name).ok_or_else(|| {
                                HookdoctorError::new("a hook entry carries an unknown type")
                            })?,
                        };
                        let required_field = match hook_type {
                            HookType::Command => "command",
                            HookType::Http => "url",
                            HookType::Prompt | HookType::Agent => "prompt",
                            HookType::McpTool => "mcp_tool",
                        };
                        let target = entry
                            .get(required_field)
                            .and_then(JsonValue::as_text)
                            .unwrap_or("")
                            .to_string();
                        let timeout = parse_optional_timeout(entry)?;
                        hook_specs.push(LintHookSpec {
                            id: format!("{event}:{group_index}:{entry_index}"),
                            hook_type,
                            target,
                            timeout,
                        });
                    }
                }
                group_specs.push(LintGroupSpec {
                    matcher,
                    hooks: hook_specs,
                });
            }
        }
        events.push(LintEventSpec {
            event: event.clone(),
            groups: group_specs,
        });
    }
    Ok(events)
}

fn extract_cursor_events(document: &JsonValue) -> Result<Vec<LintEventSpec>, HookdoctorError> {
    let parsed = parse_cursor_hooks(document)?;
    let hooks_object = match document.get("hooks").and_then(JsonValue::as_object) {
        Some(pairs) => pairs,
        None => return Ok(Vec::new()),
    };
    let mut by_event: std::collections::HashMap<String, Vec<CursorHookEntry>> =
        std::collections::HashMap::new();
    for entry in parsed {
        by_event.entry(entry.event.clone()).or_default().push(entry);
    }
    let mut events = Vec::new();
    for (event, _) in hooks_object {
        let entries = by_event.remove(event).unwrap_or_default();
        let groups = entries
            .into_iter()
            .map(|entry| LintGroupSpec {
                matcher: entry.matcher,
                hooks: vec![LintHookSpec {
                    id: entry.id,
                    hook_type: entry.hook_type,
                    target: entry.target,
                    timeout: entry.timeout,
                }],
            })
            .collect();
        events.push(LintEventSpec {
            event: event.clone(),
            groups,
        });
    }
    Ok(events)
}

fn extract_gemini_events(document: &JsonValue) -> Result<Vec<LintEventSpec>, HookdoctorError> {
    let _validated = parse_gemini_hooks(document)?;
    let hooks_value = document.get("hooks");
    if matches!(hooks_value, None | Some(JsonValue::Null)) {
        return Ok(Vec::new());
    }
    let hooks_object = match hooks_value.and_then(JsonValue::as_object) {
        Some(pairs) => pairs,
        None => return Ok(Vec::new()),
    };
    let mut events = Vec::new();
    for (event, groups_val) in hooks_object {
        let mut group_specs = Vec::new();
        if let Some(groups) = groups_val.as_list() {
            for (group_index, group) in groups.iter().enumerate() {
                let matcher = parse_optional_matcher(group)?;
                let mut hook_specs = Vec::new();
                if let Some(handlers) = group.get("hooks").and_then(JsonValue::as_list) {
                    for (entry_index, handler) in handlers.iter().enumerate() {
                        let command = handler
                            .get("command")
                            .and_then(JsonValue::as_text)
                            .unwrap_or("")
                            .to_string();
                        let timeout = parse_optional_timeout(handler)?;
                        hook_specs.push(LintHookSpec {
                            id: format!("{event}:{group_index}:{entry_index}"),
                            hook_type: HookType::Command,
                            target: command,
                            timeout,
                        });
                    }
                }
                group_specs.push(LintGroupSpec {
                    matcher,
                    hooks: hook_specs,
                });
            }
        }
        events.push(LintEventSpec {
            event: event.clone(),
            groups: group_specs,
        });
    }
    Ok(events)
}

fn closest_known_event(harness: HarnessKind, unknown: &str) -> Option<String> {
    let mut best: Option<(usize, &'static str)> = None;
    for &candidate in known_events(harness) {
        let dist = levenshtein(unknown, candidate);
        if dist <= 2 {
            let replace = match best {
                None => true,
                Some((best_dist, best_name)) => (dist, candidate) < (best_dist, best_name),
            };
            if replace {
                best = Some((dist, candidate));
            }
        }
    }
    best.map(|(_, name)| name.to_string())
}

fn is_wildcard_matcher(matcher: Option<&str>) -> bool {
    matches!(matcher, None | Some("") | Some("*"))
}

fn tokenize_first_command(command: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut chars = command.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            ' ' | '\t' | '\r' => {
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }
            }
            '\n' | ';' | '|' | '&' => {
                if in_token {
                    tokens.push(std::mem::take(&mut current));
                    in_token = false;
                }
                break;
            }
            '\'' => {
                in_token = true;
                for inner in chars.by_ref() {
                    if inner == '\'' {
                        break;
                    }
                    current.push(inner);
                }
            }
            '"' => {
                in_token = true;
                while let Some(inner) = chars.next() {
                    if inner == '"' {
                        break;
                    }
                    if inner == '\\' {
                        if let Some(&next_ch) = chars.peek() {
                            if matches!(next_ch, '"' | '\\' | '$' | '`') {
                                chars.next();
                                current.push(next_ch);
                                continue;
                            }
                        }
                    }
                    current.push(inner);
                }
            }
            '\\' => {
                in_token = true;
                if let Some(&next_ch) = chars.peek() {
                    if matches!(
                        next_ch,
                        ' ' | '\t' | '\'' | '"' | '\\' | ';' | '|' | '&' | '\n'
                    ) {
                        chars.next();
                        current.push(next_ch);
                    } else {
                        current.push('\\');
                    }
                } else {
                    current.push('\\');
                }
            }
            other => {
                in_token = true;
                current.push(other);
            }
        }
    }
    if in_token {
        tokens.push(current);
    }
    tokens
}

fn is_env_assignment(token: &str) -> bool {
    let Some((name, _)) = token.split_once('=') else {
        return false;
    };
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn strip_local_script_prefix(token: &str) -> Option<&str> {
    if let Some(rest) = token.strip_prefix("./") {
        if !rest.is_empty() {
            return Some(rest);
        }
        return None;
    }
    if token.starts_with("../") || token == ".." {
        return Some(token);
    }
    if token.starts_with(".claude/")
        || token.starts_with(".cursor/")
        || token.starts_with(".gemini/")
    {
        return Some(token);
    }
    if let Some(rest) = token.strip_prefix("$CLAUDE_PROJECT_DIR/") {
        if !rest.is_empty() {
            return Some(rest);
        }
        return None;
    }
    if let Some(rest) = token.strip_prefix("${CLAUDE_PROJECT_DIR}/") {
        if !rest.is_empty() {
            return Some(rest);
        }
        return None;
    }
    None
}

fn command_basename(token: &str) -> Option<&str> {
    if strip_local_script_prefix(token).is_some() {
        return None;
    }
    if token.contains('/') {
        token.rsplit('/').next()
    } else {
        Some(token)
    }
}

struct ExtractedScript {
    raw: String,
    relative: String,
    used_interpreter: bool,
}

fn extract_local_script(command: &str) -> Option<ExtractedScript> {
    let tokens = tokenize_first_command(command);
    if tokens.is_empty() {
        return None;
    }
    let mut idx = 0usize;
    let mut used_interpreter = false;

    loop {
        while idx < tokens.len() && is_env_assignment(&tokens[idx]) {
            idx += 1;
        }
        if idx < tokens.len() && command_basename(&tokens[idx]) == Some("env") {
            idx += 1;
            while idx < tokens.len() {
                let tok = tokens[idx].as_str();
                if tok == "--" {
                    idx += 1;
                    break;
                }
                if matches!(tok, "-u" | "-C" | "-S" | "--unset" | "--chdir") {
                    idx = (idx + 2).min(tokens.len());
                    continue;
                }
                if tok.starts_with('-') {
                    idx += 1;
                    continue;
                }
                if is_env_assignment(tok) {
                    idx += 1;
                    continue;
                }
                break;
            }
            continue;
        }
        break;
    }

    loop {
        if idx >= tokens.len() {
            return None;
        }
        if idx + 1 < tokens.len()
            && command_basename(&tokens[idx]) == Some("uv")
            && tokens[idx + 1] == "run"
        {
            used_interpreter = true;
            idx += 2;
            while idx < tokens.len() {
                let tok = tokens[idx].as_str();
                if tok == "--" {
                    idx += 1;
                    break;
                }
                if matches!(
                    tok,
                    "-p" | "--python"
                        | "--with"
                        | "--with-requirements"
                        | "--project"
                        | "--directory"
                        | "-C"
                        | "--env-file"
                        | "--group"
                        | "--extra"
                        | "--package"
                ) {
                    idx = (idx + 2).min(tokens.len());
                    continue;
                }
                if tok.starts_with('-') {
                    idx += 1;
                    continue;
                }
                break;
            }
            continue;
        }
        if let Some(interp @ ("sh" | "bash" | "python" | "python3" | "node")) =
            command_basename(&tokens[idx])
        {
            used_interpreter = true;
            idx += 1;
            while idx < tokens.len() {
                let tok = tokens[idx].as_str();
                if tok == "--" {
                    idx += 1;
                    break;
                }
                if (interp == "sh" || interp == "bash") && tok == "-c" {
                    return None;
                }
                if (interp == "python" || interp == "python3") && (tok == "-c" || tok == "-m") {
                    return None;
                }
                if interp == "node" && matches!(tok, "-e" | "--eval" | "-p" | "--print") {
                    return None;
                }
                if tok.starts_with('-') {
                    idx += 1;
                    continue;
                }
                break;
            }
        }
        break;
    }

    if idx >= tokens.len() {
        return None;
    }
    let raw = &tokens[idx];
    let relative = strip_local_script_prefix(raw)?;
    Some(ExtractedScript {
        raw: raw.clone(),
        relative: relative.to_string(),
        used_interpreter,
    })
}

enum ScriptResolution {
    Exists(std::fs::Metadata),
    Missing,
    EscapesRoot,
}

fn resolve_confined_script(project_root: &Path, relative: &str) -> ScriptResolution {
    let mut segments: Vec<&str> = Vec::new();
    for segment in relative.split(['/', '\\']) {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            if segments.pop().is_none() {
                return ScriptResolution::EscapesRoot;
            }
            continue;
        }
        if segments.is_empty() && segment.len() >= 2 && segment.as_bytes()[1] == b':' {
            return ScriptResolution::EscapesRoot;
        }
        segments.push(segment);
    }
    if segments.is_empty() {
        return ScriptResolution::Missing;
    }
    let mut cursor = project_root.to_path_buf();
    let mut saw_symlink = false;
    for segment in &segments {
        cursor.push(segment);
        match std::fs::symlink_metadata(&cursor) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    saw_symlink = true;
                    break;
                }
            }
            Err(_) => return ScriptResolution::Missing,
        }
    }
    let mut target = project_root.to_path_buf();
    for segment in &segments {
        target.push(segment);
    }
    if saw_symlink {
        let Ok(canonical_root) = std::fs::canonicalize(project_root) else {
            return ScriptResolution::Missing;
        };
        let Ok(canonical_target) = std::fs::canonicalize(&target) else {
            return ScriptResolution::Missing;
        };
        if !canonical_target.starts_with(&canonical_root) {
            return ScriptResolution::EscapesRoot;
        }
        match std::fs::metadata(&canonical_target) {
            Ok(meta) if meta.is_file() => ScriptResolution::Exists(meta),
            _ => ScriptResolution::Missing,
        }
    } else {
        match std::fs::symlink_metadata(&target) {
            Ok(meta) if meta.is_file() => ScriptResolution::Exists(meta),
            _ => ScriptResolution::Missing,
        }
    }
}

#[cfg(unix)]
fn check_unix_executable(
    meta: &std::fs::Metadata,
    used_interpreter: bool,
    event: &str,
    hook_id: &str,
    config_path: Option<&str>,
    raw_script: &str,
    findings: &mut Vec<LintFinding>,
) {
    use std::os::unix::fs::PermissionsExt;
    if used_interpreter {
        return;
    }
    let mode = meta.permissions().mode();
    if (mode & 0o111) == 0 {
        findings.push(LintFinding {
            code: "not-executable".to_string(),
            severity: StaticSeverity::Warning,
            event: Some(event.to_string()),
            hook_id: Some(hook_id.to_string()),
            config_path: config_path.map(str::to_string),
            message: format!(
                "direct script {raw_script} is not executable (mode {:#o})",
                mode & 0o777
            ),
            suggestion: None,
        });
    }
}

#[cfg(not(unix))]
fn check_unix_executable(
    _meta: &std::fs::Metadata,
    _used_interpreter: bool,
    _event: &str,
    _hook_id: &str,
    _config_path: Option<&str>,
    _raw_script: &str,
    _findings: &mut Vec<LintFinding>,
) {
}

fn is_valid_http_url(url: &str) -> bool {
    if url.chars().any(char::is_whitespace) {
        return false;
    }
    let rest = if let Some(after) = url.strip_prefix("http://") {
        after
    } else if let Some(after) = url.strip_prefix("https://") {
        after
    } else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return false;
    }
    let host_port = match authority.rsplit_once('@') {
        Some((_, after_at)) => after_at,
        None => authority,
    };
    if host_port.is_empty() {
        return false;
    }
    if let Some(after_open) = host_port.strip_prefix('[') {
        let Some((ipv6_host, after_close)) = after_open.split_once(']') else {
            return false;
        };
        if ipv6_host.is_empty() {
            return false;
        }
        if after_close.is_empty() {
            return true;
        }
        let Some(port) = after_close.strip_prefix(':') else {
            return false;
        };
        !port.is_empty() && port.chars().all(|ch| ch.is_ascii_digit())
    } else {
        let (host, port_opt) = match host_port.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (host_port, None),
        };
        if host.is_empty() {
            return false;
        }
        match port_opt {
            None => true,
            Some(port) => !port.is_empty() && port.chars().all(|ch| ch.is_ascii_digit()),
        }
    }
}

fn lint_event_specs(
    harness: HarnessKind,
    events: &[LintEventSpec],
    config_path: Option<&str>,
    project_root: &Path,
) -> Vec<LintFinding> {
    let known = known_events(harness);
    let unmatched = unmatched_events(harness);
    let mut findings = Vec::new();

    for event_spec in events {
        let event = event_spec.event.as_str();
        if !known.contains(&event) {
            let suggestion = closest_known_event(harness, event);
            let message = match &suggestion {
                Some(suggested) => format!(
                    "unknown {} hook event {event}, did you mean {suggested}",
                    harness.as_str()
                ),
                None => format!("unknown {} hook event {event}", harness.as_str()),
            };
            findings.push(LintFinding {
                code: "unknown-event".to_string(),
                severity: StaticSeverity::Error,
                event: Some(event.to_string()),
                hook_id: None,
                config_path: config_path.map(str::to_string),
                message,
                suggestion,
            });
        }

        let event_is_unmatched = unmatched.contains(&event);
        let mut seen_wildcard = false;
        let mut seen_matchers: BTreeSet<String> = BTreeSet::new();

        for group in &event_spec.groups {
            let first_hook_id = group.hooks.first().map(|hook| hook.id.clone());
            let matcher_ref = group.matcher.as_deref();
            let wildcard = is_wildcard_matcher(matcher_ref);

            if event_is_unmatched && !wildcard {
                let matcher_text = matcher_ref.unwrap_or("");
                findings.push(LintFinding {
                    code: "matcher-on-unmatched-event".to_string(),
                    severity: StaticSeverity::Warning,
                    event: Some(event.to_string()),
                    hook_id: first_hook_id.clone(),
                    config_path: config_path.map(str::to_string),
                    message: format!(
                        "matcher {matcher_text} has no matchable subject on {} event {event}",
                        harness.as_str()
                    ),
                    suggestion: None,
                });
            }

            let is_shadowed = if seen_wildcard {
                true
            } else if let Some(pattern) = matcher_ref {
                !wildcard && seen_matchers.contains(pattern)
            } else {
                false
            };

            if is_shadowed && !group.hooks.is_empty() {
                let reason = if seen_wildcard {
                    "an earlier wildcard matcher group unconditionally shadows this group"
                } else {
                    "an earlier group with an identical matcher unconditionally shadows this group"
                };
                findings.push(LintFinding {
                    code: "shadowed-blocking-matcher".to_string(),
                    severity: StaticSeverity::Warning,
                    event: Some(event.to_string()),
                    hook_id: first_hook_id,
                    config_path: config_path.map(str::to_string),
                    message: reason.to_string(),
                    suggestion: None,
                });
            }

            if !group.hooks.is_empty() {
                if wildcard {
                    seen_wildcard = true;
                } else if let Some(pattern) = matcher_ref {
                    seen_matchers.insert(pattern.to_string());
                }
            }

            for hook in &group.hooks {
                match hook.hook_type {
                    HookType::Command => {
                        if let Some(script) = extract_local_script(&hook.target) {
                            match resolve_confined_script(project_root, &script.relative) {
                                ScriptResolution::EscapesRoot => {
                                    findings.push(LintFinding {
                                        code: "missing-script".to_string(),
                                        severity: StaticSeverity::Error,
                                        event: Some(event.to_string()),
                                        hook_id: Some(hook.id.clone()),
                                        config_path: config_path.map(str::to_string),
                                        message: format!(
                                            "script path {} escapes project root",
                                            script.raw
                                        ),
                                        suggestion: None,
                                    });
                                }
                                ScriptResolution::Missing => {
                                    findings.push(LintFinding {
                                        code: "missing-script".to_string(),
                                        severity: StaticSeverity::Error,
                                        event: Some(event.to_string()),
                                        hook_id: Some(hook.id.clone()),
                                        config_path: config_path.map(str::to_string),
                                        message: format!(
                                            "script path {} does not exist under project root",
                                            script.raw
                                        ),
                                        suggestion: None,
                                    });
                                }
                                ScriptResolution::Exists(meta) => {
                                    check_unix_executable(
                                        &meta,
                                        script.used_interpreter,
                                        event,
                                        &hook.id,
                                        config_path,
                                        &script.raw,
                                        &mut findings,
                                    );
                                }
                            }
                        }
                    }
                    HookType::Http => {
                        if !is_valid_http_url(&hook.target) {
                            findings.push(LintFinding {
                                code: "invalid-http-url".to_string(),
                                severity: StaticSeverity::Error,
                                event: Some(event.to_string()),
                                hook_id: Some(hook.id.clone()),
                                config_path: config_path.map(str::to_string),
                                message: format!(
                                    "http hook url {} is not a valid http or https URL",
                                    hook.target
                                ),
                                suggestion: None,
                            });
                        }
                        if hook.timeout.is_none() {
                            findings.push(LintFinding {
                                code: "missing-http-timeout".to_string(),
                                severity: StaticSeverity::Warning,
                                event: Some(event.to_string()),
                                hook_id: Some(hook.id.clone()),
                                config_path: config_path.map(str::to_string),
                                message: "http hook omits timeout".to_string(),
                                suggestion: None,
                            });
                        }
                    }
                    HookType::Prompt | HookType::Agent | HookType::McpTool => {}
                }
            }
        }
    }

    findings
}

/// Lint a configuration JSON text for the specified harness under
/// obligations LN-2 through LN-6 with zero network access and zero
/// command execution.
pub fn lint_config_text(
    text: &str,
    harness: HarnessKind,
    config_path: Option<&str>,
    project_root: &Path,
) -> Result<Vec<LintFinding>, HookdoctorError> {
    let document = read_json_document(text, "configuration")?;
    let events = match harness {
        HarnessKind::Claude => extract_claude_events(&document)?,
        HarnessKind::Cursor => extract_cursor_events(&document)?,
        HarnessKind::Gemini => extract_gemini_events(&document)?,
    };
    Ok(lint_event_specs(
        harness,
        &events,
        config_path,
        project_root,
    ))
}

/// Detect the harness (honoring any explicit override) and lint a
/// configuration file on disk under obligations LN-1 through LN-6.
pub fn lint_config_file(
    config_path: &Path,
    explicit_harness: Option<HarnessKind>,
    project_root: &Path,
) -> Result<(HarnessKind, Vec<LintFinding>), HookdoctorError> {
    let harness = detect_harness(config_path, explicit_harness);
    let document = read_json_file(config_path, "configuration")?;
    let events = match harness {
        HarnessKind::Claude => extract_claude_events(&document)?,
        HarnessKind::Cursor => extract_cursor_events(&document)?,
        HarnessKind::Gemini => extract_gemini_events(&document)?,
    };
    let display_path = config_path.to_string_lossy().replace('\\', "/");
    let findings = lint_event_specs(harness, &events, Some(display_path.as_str()), project_root);
    Ok((harness, findings))
}

/// Build the `hookdoctor-lint/1` JSON report document per LN-5.
pub fn build_lint_report(harness: HarnessKind, findings: &[LintFinding]) -> JsonValue {
    let errors = findings
        .iter()
        .filter(|finding| finding.severity == StaticSeverity::Error)
        .count() as i64;
    let warnings = findings
        .iter()
        .filter(|finding| finding.severity == StaticSeverity::Warning)
        .count() as i64;
    let finding_values: Vec<JsonValue> = findings.iter().map(LintFinding::as_json).collect();
    JsonValue::object(vec![
        ("format", JsonValue::text(LINT_FORMAT)),
        ("harness", JsonValue::text(harness.as_str())),
        (
            "summary",
            JsonValue::object(vec![
                ("errors", JsonValue::Int(errors)),
                ("warnings", JsonValue::Int(warnings)),
            ]),
        ),
        ("findings", JsonValue::List(finding_values)),
    ])
}

/// Render deterministic human-readable lint output per LN-5.
pub fn render_lint_human(harness: HarnessKind, findings: &[LintFinding]) -> String {
    let errors = findings
        .iter()
        .filter(|finding| finding.severity == StaticSeverity::Error)
        .count();
    let warnings = findings
        .iter()
        .filter(|finding| finding.severity == StaticSeverity::Warning)
        .count();
    let mut lines = Vec::new();
    lines.push(format!(
        "hookdoctor lint [{}] {} errors, {} warnings",
        harness.as_str(),
        errors,
        warnings
    ));
    if findings.is_empty() {
        lines.push("No static findings.".to_string());
    } else {
        for finding in findings {
            let mut location_parts = Vec::new();
            if let Some(path) = &finding.config_path {
                location_parts.push(format!("config {path}"));
            }
            if let Some(event) = &finding.event {
                location_parts.push(format!("event {event}"));
            }
            if let Some(hook_id) = &finding.hook_id {
                location_parts.push(format!("hook {hook_id}"));
            }
            let location = if location_parts.is_empty() {
                String::new()
            } else {
                format!(" ({})", location_parts.join(", "))
            };
            let suggestion = match &finding.suggestion {
                Some(suggested) => format!(" (suggestion {suggested})"),
                None => String::new(),
            };
            lines.push(format!(
                "[{}] {}{} {}{}",
                finding.severity.as_str(),
                finding.code,
                location,
                finding.message,
                suggestion
            ));
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}
