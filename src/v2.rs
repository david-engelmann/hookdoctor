//! Modern Claude Code hook domain and upward-compatible v2 outputs
//! under Slice HD-2 obligations V2-1 through V2-7.
//!
//! This module extends hookdoctor with all five Claude Code handler
//! types, all modern lifecycle events and hook_progress trace
//! ingestion, layered configuration merging, deterministic recursive
//! session discovery, window floor composition, upward-compatible
//! hookdoctor-report/2 and hookdoctor-evidence/2 and Markdown v2
//! formats, and round-trip validators while keeping v1 byte-for-byte
//! identical for single-layer command-only hooks without static
//! findings.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::dates::{civil_from_days, earliest_instant, parse_instant};
use crate::errors::{HookdoctorError, ReportValidationError};
use crate::examine::{
    build_evidence, build_report, denial_by_target_text, is_plain_matcher, levenshtein,
    matcher_matches, name_form_key, window_bound, EVIDENCE_FORMAT, REPORT_FORMAT,
};
use crate::ingest::{py_splitlines, HookConfig, TraceRecord};
use crate::jsonvalue::{parse_json, py_truthy, JsonValue, ParseFailure};
use crate::reader::{parse_output_text, read_json_document, read_json_file};
use crate::regexlite;
use crate::report::render_markdown;

pub const REPORT_FORMAT_V2: &str = "hookdoctor-report/2";
pub const EVIDENCE_FORMAT_V2: &str = "hookdoctor-evidence/2";

const HOOK_ATTACHMENT_TYPES: [&str; 3] = [
    "hook_success",
    "hook_blocking_error",
    "hook_non_blocking_error",
];

const ERROR_ATTACHMENT_TYPES: [&str; 2] = ["hook_blocking_error", "hook_non_blocking_error"];

const V2_MODERN_EVENTS: [&str; 10] = [
    "PostToolUseFailure",
    "PermissionRequest",
    "SessionStart",
    "SessionEnd",
    "Notification",
    "SubagentStart",
    "SubagentStop",
    "PreCompact",
    "PostCompact",
    "StopFailure",
];

/// The five Claude Code hook handler types of obligation V2-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HookType {
    Command,
    Http,
    Prompt,
    Agent,
    McpTool,
}

impl HookType {
    pub fn as_str(&self) -> &'static str {
        match self {
            HookType::Command => "command",
            HookType::Http => "http",
            HookType::Prompt => "prompt",
            HookType::Agent => "agent",
            HookType::McpTool => "mcp_tool",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "command" => Some(HookType::Command),
            "http" => Some(HookType::Http),
            "prompt" => Some(HookType::Prompt),
            "agent" => Some(HookType::Agent),
            "mcp_tool" => Some(HookType::McpTool),
            _ => None,
        }
    }
}

/// The configuration provenance layer of obligation V2-3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigLayer {
    Single,
    User,
    Project,
    Local,
}

impl ConfigLayer {
    pub fn as_str(&self) -> &'static str {
        match self {
            ConfigLayer::Single => "single",
            ConfigLayer::User => "user",
            ConfigLayer::Project => "project",
            ConfigLayer::Local => "local",
        }
    }

    pub fn parse(name: &str) -> Result<Self, HookdoctorError> {
        match name {
            "single" => Ok(ConfigLayer::Single),
            "user" => Ok(ConfigLayer::User),
            "project" => Ok(ConfigLayer::Project),
            "local" => Ok(ConfigLayer::Local),
            _ => Err(HookdoctorError::new(
                "an unknown configuration layer was supplied",
            )),
        }
    }
}

/// One configured v2 hook entry carrying handler type, target,
/// optional handler metadata, and layer provenance.
#[derive(Debug, Clone, PartialEq)]
pub struct HookEntryV2 {
    pub id: String,
    pub event: String,
    pub matcher: Option<String>,
    pub hook_type: HookType,
    pub command: Option<String>,
    pub target: String,
    pub timeout: Option<f64>,
    pub model: Option<String>,
    pub headers: BTreeMap<String, String>,
    pub config_layer: ConfigLayer,
}

impl HookEntryV2 {
    /// Convert a command hook entry into the v1 HookConfig shape.
    pub fn to_v1_hook(&self) -> Option<HookConfig> {
        if self.hook_type != HookType::Command {
            return None;
        }
        Some(HookConfig {
            id: self.id.clone(),
            event: self.event.clone(),
            matcher: self.matcher.clone(),
            hook_type: "command".to_string(),
            command: self.command.clone().unwrap_or_else(|| self.target.clone()),
        })
    }
}

/// Severity level for a static finding attached to a v2 examination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StaticSeverity {
    Error,
    Warning,
}

impl StaticSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            StaticSeverity::Error => "error",
            StaticSeverity::Warning => "warning",
        }
    }
}

/// One static finding carried into hookdoctor-report/2,
/// hookdoctor-evidence/2, and Markdown v2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticFinding {
    pub severity: StaticSeverity,
    pub code: String,
    pub message: String,
    pub hook_id: Option<String>,
    pub path: Option<String>,
}

impl StaticFinding {
    fn as_json(&self) -> JsonValue {
        JsonValue::object(vec![
            ("severity", JsonValue::text(self.severity.as_str())),
            ("code", JsonValue::text(self.code.clone())),
            ("message", JsonValue::text(self.message.clone())),
            ("hook_id", JsonValue::optional_text(&self.hook_id)),
            ("path", JsonValue::optional_text(&self.path)),
        ])
    }
}

/// The three classification outcomes of a hook examination.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuditOutcomeV2 {
    Firing,
    Silent,
    FiringWithoutEffect,
}

impl AuditOutcomeV2 {
    pub fn as_str(&self) -> &'static str {
        match self {
            AuditOutcomeV2::Firing => "firing",
            AuditOutcomeV2::Silent => "silent",
            AuditOutcomeV2::FiringWithoutEffect => "firing-without-effect",
        }
    }
}

/// One examined hook verdict in v2.
#[derive(Debug, Clone, PartialEq)]
pub struct HookVerdictV2 {
    pub hook: HookEntryV2,
    pub outcome: AuditOutcomeV2,
    pub matched_calls: i64,
    pub ran_count: i64,
    pub denial: i64,
    pub modification: i64,
    pub consumed_output: i64,
    pub missing_runs: i64,
    pub first_ran_at: Option<String>,
    pub last_ran_at: Option<String>,
    pub notes: Vec<String>,
}

/// Full structured result of a v2 examination.
#[derive(Debug, Clone, PartialEq)]
pub struct ExaminationV2 {
    pub verdicts: Vec<HookVerdictV2>,
    pub near_misses: Vec<JsonValue>,
    pub unconfigured_runs: Vec<JsonValue>,
    pub static_findings: Vec<StaticFinding>,
}

/// A v2 trace record extending the untouched v1 TraceRecord with
/// modern lifecycle event metadata, handler target details, injected
/// context, and hook_progress provenance.
#[derive(Debug, Clone, PartialEq)]
pub struct TraceRecordV2 {
    pub base: TraceRecord,
    pub lifecycle_event: Option<String>,
    pub subject_value: Option<String>,
    pub hook_type: Option<HookType>,
    pub unknown_hook_type: Option<String>,
    pub target: Option<String>,
    pub injected_context: String,
    pub from_progress: bool,
}

impl TraceRecordV2 {
    fn from_base(base: TraceRecord) -> Self {
        let target = base
            .command
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        TraceRecordV2 {
            base,
            lifecycle_event: None,
            subject_value: None,
            hook_type: None,
            unknown_hook_type: None,
            target,
            injected_context: String::new(),
            from_progress: false,
        }
    }

    fn new_base(
        kind: &str,
        timestamp: Option<String>,
        session: Option<String>,
        file_index: i64,
        line: i64,
    ) -> TraceRecord {
        TraceRecord {
            kind: kind.to_string(),
            timestamp,
            session,
            file_index,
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

    fn effective_target(&self) -> Option<&str> {
        if let Some(target) = self.target.as_deref() {
            if !target.is_empty() {
                return Some(target);
            }
        }
        if let Some(command) = self.base.command.as_deref() {
            if !command.is_empty() {
                return Some(command);
            }
        }
        None
    }
}

fn text_field(value: Option<&JsonValue>) -> Option<String> {
    match value {
        Some(JsonValue::Text(text)) => Some(text.clone()),
        _ => None,
    }
}

fn non_empty_text(value: Option<&JsonValue>) -> Option<String> {
    match value {
        Some(JsonValue::Text(text)) if !text.is_empty() => Some(text.clone()),
        _ => None,
    }
}

fn first_non_empty_field(object: &JsonValue, keys: &[&str]) -> Option<String> {
    for key in keys {
        if let Some(text) = non_empty_text(object.get(key)) {
            return Some(text);
        }
    }
    None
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

fn parse_optional_model(entry: &JsonValue) -> Result<Option<String>, HookdoctorError> {
    match entry.get("model") {
        None => Ok(None),
        Some(JsonValue::Text(text)) if !text.is_empty() => Ok(Some(text.clone())),
        Some(_) => Err(HookdoctorError::new(
            "a hook entry carries an invalid model",
        )),
    }
}

fn parse_optional_headers(entry: &JsonValue) -> Result<BTreeMap<String, String>, HookdoctorError> {
    match entry.get("headers") {
        None => Ok(BTreeMap::new()),
        Some(JsonValue::Object(pairs)) => {
            let mut headers = BTreeMap::new();
            for (key, value) in pairs {
                match value {
                    JsonValue::Text(text) => {
                        headers.insert(key.clone(), text.clone());
                    }
                    _ => {
                        return Err(HookdoctorError::new("a hook entry carries invalid headers"));
                    }
                }
            }
            Ok(headers)
        }
        Some(_) => Err(HookdoctorError::new("a hook entry carries invalid headers")),
    }
}

fn parse_entry_hook_type(entry: &JsonValue) -> Result<HookType, HookdoctorError> {
    match entry.get("type") {
        None => Ok(HookType::Command),
        Some(JsonValue::Text(text)) if text.is_empty() => {
            Err(HookdoctorError::new("a hook entry carries no type"))
        }
        Some(JsonValue::Text(text)) => HookType::parse(text)
            .ok_or_else(|| HookdoctorError::new("a hook entry carries an unknown type")),
        Some(_) => Err(HookdoctorError::new("a hook entry carries no type")),
    }
}

/// Flatten a parsed settings document into v2 hook entries tagged
/// with the supplied configuration layer.
pub fn parse_hooks_v2(
    document: &JsonValue,
    layer: ConfigLayer,
) -> Result<Vec<HookEntryV2>, HookdoctorError> {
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
        Some(pairs) => pairs.clone(),
        None => return Err(HookdoctorError::new("the hooks value is not an object")),
    };
    let mut hooks = Vec::new();
    for (event, groups) in &hooks_object {
        let groups = match groups.as_list() {
            Some(items) => items.clone(),
            None => {
                return Err(HookdoctorError::new(
                    "a hooks event does not carry a list of groups",
                ));
            }
        };
        for (group_index, group) in groups.iter().enumerate() {
            if group.as_object().is_none() {
                return Err(HookdoctorError::new("a matcher group is not an object"));
            }
            let entries = match group.get("hooks").and_then(JsonValue::as_list) {
                Some(items) => items.clone(),
                None => {
                    return Err(HookdoctorError::new(
                        "a matcher group carries no hooks list",
                    ));
                }
            };
            let matcher = match group.get("matcher") {
                None | Some(JsonValue::Null) => None,
                Some(JsonValue::Text(text)) => Some(text.clone()),
                Some(_) => {
                    return Err(HookdoctorError::new("a matcher is not a string"));
                }
            };
            if let Some(pattern) = &matcher {
                if !pattern.is_empty() && pattern != "*" && !regexlite::pattern_compiles(pattern) {
                    return Err(HookdoctorError::new("a matcher is not a valid pattern"));
                }
            }
            for (entry_index, entry) in entries.iter().enumerate() {
                if entry.as_object().is_none() {
                    return Err(HookdoctorError::new("a hook entry is not an object"));
                }
                let hook_type = parse_entry_hook_type(entry)?;
                let required_field = match hook_type {
                    HookType::Command => "command",
                    HookType::Http => "url",
                    HookType::Prompt | HookType::Agent => "prompt",
                    HookType::McpTool => "mcp_tool",
                };
                let target = match entry.get(required_field) {
                    Some(JsonValue::Text(text)) if !text.is_empty() => text.clone(),
                    _ => {
                        return Err(HookdoctorError::new(format!(
                            "a {} hook entry carries no {required_field}",
                            hook_type.as_str()
                        )));
                    }
                };
                let timeout = parse_optional_timeout(entry)?;
                let model = parse_optional_model(entry)?;
                let headers = parse_optional_headers(entry)?;
                let command = if hook_type == HookType::Command {
                    Some(target.clone())
                } else {
                    None
                };
                hooks.push(HookEntryV2 {
                    id: format!("{event}:{group_index}:{entry_index}"),
                    event: event.clone(),
                    matcher: matcher.clone(),
                    hook_type,
                    command,
                    target,
                    timeout,
                    model,
                    headers,
                    config_layer: layer,
                });
            }
        }
    }
    Ok(hooks)
}

/// Parse a single settings document text into single-layer v2 hooks.
pub fn parse_hooks_v2_text(text: &str) -> Result<Vec<HookEntryV2>, HookdoctorError> {
    let document = read_json_document(text, "configuration")?;
    parse_hooks_v2(&document, ConfigLayer::Single)
}

/// Load a single settings file into single-layer v2 hooks.
pub fn load_hooks_v2(path: &Path) -> Result<Vec<HookEntryV2>, HookdoctorError> {
    let document = read_json_file(path, "configuration")?;
    parse_hooks_v2(&document, ConfigLayer::Single)
}

/// Merge ordered configuration layers and assign stable sequential
/// identifiers hook-001, hook-002, and onward per obligation V2-3.
pub fn load_layered_configs(layers: &[(&str, &Path)]) -> Result<Vec<HookEntryV2>, HookdoctorError> {
    let mut merged: Vec<HookEntryV2> = Vec::new();
    for (layer_name, path) in layers {
        let layer = ConfigLayer::parse(layer_name)?;
        let document = read_json_file(path, "configuration")?;
        let mut parsed = parse_hooks_v2(&document, layer)?;
        merged.append(&mut parsed);
    }
    for (index, entry) in merged.iter_mut().enumerate() {
        entry.id = format!("hook-{:03}", index + 1);
    }
    Ok(merged)
}

fn normalized_relative_path(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<String>>()
        .join("/")
}

fn walk_session_dir(
    root: &Path,
    current: &Path,
    collected: &mut Vec<(String, PathBuf)>,
) -> Result<(), HookdoctorError> {
    let entries = std::fs::read_dir(current)
        .map_err(|_| HookdoctorError::new("the session directory could not be read"))?;
    for entry in entries {
        let entry =
            entry.map_err(|_| HookdoctorError::new("the session directory could not be read"))?;
        let path = entry.path();
        let meta = std::fs::symlink_metadata(&path)
            .map_err(|_| HookdoctorError::new("a session entry could not be read"))?;
        let file_type = meta.file_type();
        if file_type.is_symlink() {
            return Err(HookdoctorError::new(
                "a symbolic link is refused in session discovery",
            ));
        }
        if file_type.is_dir() {
            walk_session_dir(root, &path, collected)?;
        } else if file_type.is_file() {
            let is_jsonl = path
                .file_name()
                .map(|name| name.to_string_lossy().ends_with(".jsonl"))
                .unwrap_or(false);
            if is_jsonl {
                let rel_key = normalized_relative_path(root, &path);
                collected.push((rel_key, path));
            }
        }
    }
    Ok(())
}

/// Discover all .jsonl regular files recursively under a directory,
/// refusing symbolic links and sorting lexicographically by
/// normalized forward-slash relative path per obligation V2-4.
pub fn discover_session_files(dir: &Path) -> Result<Vec<PathBuf>, HookdoctorError> {
    let normalized_root: PathBuf = dir.components().collect();
    let meta = std::fs::symlink_metadata(&normalized_root)
        .map_err(|_| HookdoctorError::new("the session directory could not be read"))?;
    let file_type = meta.file_type();
    if file_type.is_symlink() {
        return Err(HookdoctorError::new(
            "a symbolic link is refused in session discovery",
        ));
    }
    if !file_type.is_dir() {
        return Err(HookdoctorError::new("the session path is not a directory"));
    }
    let mut collected: Vec<(String, PathBuf)> = Vec::new();
    walk_session_dir(&normalized_root, &normalized_root, &mut collected)?;
    collected
        .sort_by(|left, right| (&left.0, left.1.as_os_str()).cmp(&(&right.0, right.1.as_os_str())));
    Ok(collected.into_iter().map(|(_, path)| path).collect())
}

fn system_time_to_micros(time: SystemTime) -> i128 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => {
            let mut secs = duration.as_secs() as i128;
            let mut micros = (duration.subsec_nanos() as i128 + 999) / 1_000;
            if micros == 1_000_000 {
                secs += 1;
                micros = 0;
            }
            secs * 1_000_000 + micros
        }
        Err(error) => {
            let duration = error.duration();
            -(duration.as_secs() as i128 * 1_000_000 + duration.subsec_micros() as i128)
        }
    }
}

/// Format a UTC microsecond instant into canonical ISO-8601 UTC text
/// that round-trips identically through dates::parse_instant.
pub fn format_instant_utc(instant_micros: i128) -> String {
    let day_micros: i128 = 86_400_000_000;
    let days = instant_micros.div_euclid(day_micros) as i64;
    let rem = instant_micros.rem_euclid(day_micros);
    let (year, month, day) = civil_from_days(days);
    let total_secs = (rem / 1_000_000) as i64;
    let micros = (rem % 1_000_000) as i64;
    let hour = total_secs / 3600;
    let minute = (total_secs % 3600) / 60;
    let second = total_secs % 60;
    if micros == 0 {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
    } else {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{micros:06}Z")
    }
}

/// Compute the effective window lower-bound timestamp taking the
/// later of since and the newest configuration file modification time
/// when respect_config_mtime stands, per obligation V2-5.
pub fn compose_window_start(
    since: Option<&str>,
    config_paths: &[&Path],
    respect_config_mtime: bool,
) -> Result<Option<String>, HookdoctorError> {
    let since_bound = match since {
        None => None,
        Some(text) => {
            let instant = parse_instant(text)
                .ok_or_else(|| HookdoctorError::new("the window start is not a timestamp"))?;
            Some(instant)
        }
    };
    let mut mtime_max: Option<i128> = None;
    if respect_config_mtime {
        for path in config_paths {
            let meta = std::fs::metadata(path)
                .map_err(|_| HookdoctorError::new("the configuration could not be read"))?;
            let modified = meta.modified().map_err(|_| {
                HookdoctorError::new("the configuration modification time could not be read")
            })?;
            let micros = system_time_to_micros(modified);
            mtime_max = Some(match mtime_max {
                Some(current) => current.max(micros),
                None => micros,
            });
        }
    }
    match (since_bound, mtime_max) {
        (Some(s_inst), Some(m_inst)) => Ok(Some(format_instant_utc(s_inst.max(m_inst)))),
        (Some(s_inst), None) => Ok(Some(format_instant_utc(s_inst))),
        (None, Some(m_inst)) => Ok(Some(format_instant_utc(m_inst))),
        (None, None) => Ok(None),
    }
}

fn text_from_result_content(content: Option<&JsonValue>) -> String {
    match content {
        Some(JsonValue::Text(text)) => text.clone(),
        Some(JsonValue::List(blocks)) => {
            let mut parts: Vec<String> = Vec::new();
            for block in blocks {
                if block.is_object()
                    && block.get("type") == Some(&JsonValue::Text("text".to_string()))
                {
                    if let Some(text) = block.get("text").and_then(JsonValue::as_text) {
                        parts.push(text.to_string());
                    }
                }
            }
            parts.join("\n")
        }
        _ => String::new(),
    }
}

fn line_is_blank(line: &str) -> bool {
    line.chars().all(regexlite::py_is_space)
}

fn extract_hook_infos_targets(value: Option<&JsonValue>) -> Vec<String> {
    let mut targets = Vec::new();
    if let Some(JsonValue::List(infos)) = value {
        for info in infos {
            if info.is_object() {
                if let Some(command) = info.get("command").and_then(JsonValue::as_text) {
                    targets.push(command.to_string());
                } else if let Some(target) =
                    first_non_empty_field(info, &["url", "prompt", "mcp_tool", "target"])
                {
                    targets.push(target);
                }
            }
        }
    }
    targets
}

fn extract_injected_context(object: &JsonValue) -> String {
    first_non_empty_field(
        object,
        &[
            "injectedContext",
            "additionalContext",
            "injected_context",
            "additional_context",
        ],
    )
    .unwrap_or_default()
}

fn extract_prevented_continuation(object: &JsonValue) -> bool {
    if py_truthy(object.get("preventedContinuation"))
        || py_truthy(object.get("prevented_continuation"))
    {
        return true;
    }
    if object.get("continue") == Some(&JsonValue::Bool(false)) {
        return true;
    }
    if let Some(decision) = first_non_empty_field(
        object,
        &["decision", "permissionDecision", "permission_decision"],
    ) {
        if decision == "block" || decision == "deny" {
            return true;
        }
    }
    false
}

fn derive_hook_event(object: &JsonValue, hook_name: &Option<String>) -> Option<String> {
    let mut hook_event = text_field(object.get("hookEvent"));
    if hook_event.as_deref() == Some("") {
        hook_event = None;
    }
    if hook_event.is_none() {
        if let Some(name) = hook_name {
            if !name.is_empty() && name.contains(':') {
                let derived = name.split(':').next().unwrap_or("");
                if !derived.is_empty() {
                    hook_event = Some(derived.to_string());
                }
            }
        }
    }
    hook_event
}

fn extract_target_and_type(
    object: &JsonValue,
) -> (
    Option<String>,
    Option<String>,
    Option<HookType>,
    Option<String>,
) {
    let explicit_raw =
        non_empty_text(object.get("hookType")).or_else(|| non_empty_text(object.get("hook_type")));
    let (explicit_type, unknown_hook_type) = match explicit_raw {
        Some(name) => match HookType::parse(&name) {
            Some(parsed) => (Some(parsed), None),
            None => (None, Some(name)),
        },
        None => (None, None),
    };
    let command = text_field(object.get("command"));
    let non_empty_command = command
        .as_deref()
        .filter(|text| !text.is_empty())
        .map(str::to_string);
    let url = non_empty_text(object.get("url"));
    let prompt = non_empty_text(object.get("prompt"));
    let mcp_tool = non_empty_text(object.get("mcp_tool"));
    let generic_target = non_empty_text(object.get("target"));

    let (target, inferred_type) = if let Some(cmd) = non_empty_command {
        (Some(cmd), None)
    } else if let Some(u) = url {
        (Some(u), Some(HookType::Http))
    } else if let Some(p) = prompt {
        (Some(p), None)
    } else if let Some(tool) = mcp_tool {
        (Some(tool), Some(HookType::McpTool))
    } else if let Some(t) = generic_target {
        (Some(t), None)
    } else {
        (None, None)
    };
    let final_hook_type = if unknown_hook_type.is_some() {
        None
    } else {
        explicit_type.or(inferred_type)
    };
    (command, target, final_hook_type, unknown_hook_type)
}

fn parse_lifecycle_record(
    subtype: &str,
    line_object: &JsonValue,
    timestamp: Option<String>,
    session: Option<String>,
    file_index: i64,
    line_number: i64,
) -> Option<TraceRecordV2> {
    let (event_name, subject_value) = match subtype {
        "post_tool_use_failure" => (
            "PostToolUseFailure",
            first_non_empty_field(line_object, &["tool_name", "toolName", "tool"]),
        ),
        "permission_request" => (
            "PermissionRequest",
            first_non_empty_field(line_object, &["tool_name", "toolName", "tool"]),
        ),
        "session_start" => (
            "SessionStart",
            first_non_empty_field(line_object, &["source"]),
        ),
        "session_end" => (
            "SessionEnd",
            first_non_empty_field(line_object, &["reason"]),
        ),
        "notification" => (
            "Notification",
            first_non_empty_field(line_object, &["notification_type", "notificationType"]),
        ),
        "subagent_start" => (
            "SubagentStart",
            first_non_empty_field(line_object, &["agent_type", "agentType"]),
        ),
        "subagent_stop" | "subagent_stop_hook_summary" => (
            "SubagentStop",
            first_non_empty_field(line_object, &["agent_type", "agentType"]),
        ),
        "pre_compact" => (
            "PreCompact",
            first_non_empty_field(line_object, &["trigger"]),
        ),
        "post_compact" | "compact_boundary" => {
            let trigger = first_non_empty_field(line_object, &["trigger"]).or_else(|| {
                line_object
                    .get("compactMetadata")
                    .and_then(|meta| first_non_empty_field(meta, &["trigger"]))
            });
            ("PostCompact", trigger)
        }
        "stop_failure" => {
            let reason =
                first_non_empty_field(line_object, &["reason", "error"]).unwrap_or_default();
            ("StopFailure", Some(reason))
        }
        _ => return None,
    };

    let mut base =
        TraceRecordV2::new_base("lifecycle", timestamp, session, file_index, line_number);
    base.commands = extract_hook_infos_targets(line_object.get("hookInfos"));
    base.prevented_continuation = extract_prevented_continuation(line_object);
    base.has_output =
        py_truthy(line_object.get("hasOutput")) || py_truthy(line_object.get("has_output"));
    let injected_context = extract_injected_context(line_object);
    if !injected_context.is_empty() {
        base.has_output = true;
    }
    Some(TraceRecordV2 {
        base,
        lifecycle_event: Some(event_name.to_string()),
        subject_value,
        hook_type: None,
        unknown_hook_type: None,
        target: None,
        injected_context,
        from_progress: false,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum DedupTimestamp {
    Instant(i128),
    Raw(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum DedupHandlerType {
    Unspecified,
    Known(HookType),
    Unknown(String),
}

impl DedupHandlerType {
    fn from_record(record: &TraceRecordV2) -> Self {
        if let Some(unknown) = &record.unknown_hook_type {
            DedupHandlerType::Unknown(unknown.clone())
        } else if let Some(known) = record.hook_type {
            DedupHandlerType::Known(known)
        } else {
            DedupHandlerType::Unspecified
        }
    }

    fn compatible_with(&self, other: &Self) -> bool {
        match (self, other) {
            (DedupHandlerType::Unknown(left), DedupHandlerType::Unknown(right)) => left == right,
            (DedupHandlerType::Unknown(_), _) | (_, DedupHandlerType::Unknown(_)) => false,
            (DedupHandlerType::Unspecified, _) | (_, DedupHandlerType::Unspecified) => true,
            (left, right) => left == right,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DedupMeta {
    handler_type: DedupHandlerType,
    tool_use_id: Option<String>,
}

impl DedupMeta {
    fn from_record(record: &TraceRecordV2) -> Self {
        let tool_use_id = record
            .base
            .call_id
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        DedupMeta {
            handler_type: DedupHandlerType::from_record(record),
            tool_use_id,
        }
    }

    fn compatible_with(&self, other: &Self) -> bool {
        let id_compatible = match (&self.tool_use_id, &other.tool_use_id) {
            (Some(left), Some(right)) => left == right,
            _ => true,
        };
        id_compatible && self.handler_type.compatible_with(&other.handler_type)
    }
}

type DedupBaseKey = (DedupTimestamp, Option<String>, String);

fn normalize_dedup_timestamp(ts: &Option<String>) -> DedupTimestamp {
    match ts.as_deref() {
        Some(text) => match parse_instant(text) {
            Some(micros) => DedupTimestamp::Instant(micros),
            None => DedupTimestamp::Raw(Some(text.to_string())),
        },
        None => DedupTimestamp::Raw(None),
    }
}

fn normalize_dedup_target(record: &TraceRecordV2) -> Option<String> {
    if let Some(target) = record.effective_target() {
        return Some(target.to_string());
    }
    let name = record.base.hook_name.as_deref()?;
    if name.is_empty() {
        return None;
    }
    if let Some(event) = record.base.hook_event.as_deref() {
        let prefix = format!("{event}:");
        if let Some(stripped) = name.strip_prefix(&prefix) {
            if !stripped.is_empty() {
                return Some(stripped.to_string());
            }
        }
    }
    Some(name.to_string())
}

fn dedup_parts_of(record: &TraceRecordV2) -> Option<(DedupBaseKey, DedupMeta)> {
    let target = normalize_dedup_target(record)?;
    let base_key = (
        normalize_dedup_timestamp(&record.base.timestamp),
        record.base.hook_event.clone(),
        target,
    );
    Some((base_key, DedupMeta::from_record(record)))
}

/// Build v2 trace records from one session file text, supporting all
/// modern Claude Code lifecycle events and deduplicating hook_progress
/// records against attachment records on (timestamp, event, target)
/// and toolUseID when present on both sides per obligation V2-2.
pub fn parse_session_v2_text(
    text: &str,
    file_index: i64,
) -> Result<Vec<TraceRecordV2>, HookdoctorError> {
    let mut records: Vec<TraceRecordV2> = Vec::new();
    let mut seen_attachments: HashMap<DedupBaseKey, Vec<DedupMeta>> = HashMap::new();
    let mut pending_progress: HashMap<DedupBaseKey, Vec<(DedupMeta, usize)>> = HashMap::new();

    for (offset, raw) in py_splitlines(text).iter().enumerate() {
        let line_number = (offset + 1) as i64;
        if line_is_blank(raw) {
            continue;
        }
        let line_object = match parse_json(raw) {
            Ok(value) => value,
            Err(ParseFailure::DuplicateKey(key)) => {
                return Err(HookdoctorError::new(format!(
                    "a session line carries the key {key} more than once"
                )));
            }
            Err(ParseFailure::Invalid) => {
                return Err(HookdoctorError::new("a session line is not valid JSON"));
            }
        };
        let line_pairs = match line_object.as_object() {
            Some(pairs) => pairs,
            None => return Err(HookdoctorError::new("a session line carries no type")),
        };
        if !line_pairs.iter().any(|(name, _)| name == "type") {
            return Err(HookdoctorError::new("a session line carries no type"));
        }
        let timestamp = text_field(line_object.get("timestamp"));
        let session = text_field(line_object.get("sessionId"));
        let line_type = line_object.get("type").cloned().unwrap_or(JsonValue::Null);

        if line_type == JsonValue::Text("assistant".to_string()) {
            let message = line_object.get("message");
            let content = match message {
                Some(object) if object.is_object() => object.get("content"),
                _ => None,
            };
            let mut placed = false;
            if let Some(JsonValue::List(blocks)) = content {
                for block in blocks {
                    if block.is_object()
                        && block.get("type") == Some(&JsonValue::Text("tool_use".to_string()))
                        && block.get("name").and_then(JsonValue::as_text).is_some()
                        && block.get("id").and_then(JsonValue::as_text).is_some()
                    {
                        let mut base = TraceRecordV2::new_base(
                            "tool_call",
                            timestamp.clone(),
                            session.clone(),
                            file_index,
                            line_number,
                        );
                        base.tool_name = block
                            .get("name")
                            .and_then(JsonValue::as_text)
                            .map(str::to_string);
                        base.call_id = block
                            .get("id")
                            .and_then(JsonValue::as_text)
                            .map(str::to_string);
                        records.push(TraceRecordV2::from_base(base));
                        placed = true;
                    }
                }
            }
            if !placed {
                records.push(TraceRecordV2::from_base(TraceRecordV2::new_base(
                    "other",
                    timestamp,
                    session,
                    file_index,
                    line_number,
                )));
            }
        } else if line_type == JsonValue::Text("user".to_string()) {
            let message = line_object.get("message");
            let content = match message {
                Some(object) if object.is_object() => object.get("content"),
                _ => None,
            };
            match content {
                Some(JsonValue::Text(text)) => {
                    let mut base = TraceRecordV2::new_base(
                        "prompt",
                        timestamp,
                        session,
                        file_index,
                        line_number,
                    );
                    base.text = text.clone();
                    records.push(TraceRecordV2::from_base(base));
                }
                Some(JsonValue::List(blocks)) => {
                    let mut placed = false;
                    let mut prompt_texts: Vec<String> = Vec::new();
                    for block in blocks {
                        if !block.is_object() {
                            continue;
                        }
                        if block.get("type") == Some(&JsonValue::Text("tool_result".to_string()))
                            && block
                                .get("tool_use_id")
                                .and_then(JsonValue::as_text)
                                .is_some()
                        {
                            let mut base = TraceRecordV2::new_base(
                                "tool_outcome",
                                timestamp.clone(),
                                session.clone(),
                                file_index,
                                line_number,
                            );
                            base.call_id = block
                                .get("tool_use_id")
                                .and_then(JsonValue::as_text)
                                .map(str::to_string);
                            base.is_error = py_truthy(block.get("is_error"));
                            base.text = text_from_result_content(block.get("content"));
                            records.push(TraceRecordV2::from_base(base));
                            placed = true;
                        } else if block.get("type") == Some(&JsonValue::Text("text".to_string()))
                            && block.get("text").and_then(JsonValue::as_text).is_some()
                        {
                            if let Some(text) = block.get("text").and_then(JsonValue::as_text) {
                                prompt_texts.push(text.to_string());
                            }
                        }
                    }
                    if !prompt_texts.is_empty() {
                        let mut base = TraceRecordV2::new_base(
                            "prompt",
                            timestamp.clone(),
                            session.clone(),
                            file_index,
                            line_number,
                        );
                        base.text = prompt_texts.join("\n");
                        records.push(TraceRecordV2::from_base(base));
                        placed = true;
                    }
                    if !placed {
                        records.push(TraceRecordV2::from_base(TraceRecordV2::new_base(
                            "other",
                            timestamp,
                            session,
                            file_index,
                            line_number,
                        )));
                    }
                }
                _ => {
                    records.push(TraceRecordV2::from_base(TraceRecordV2::new_base(
                        "other",
                        timestamp,
                        session,
                        file_index,
                        line_number,
                    )));
                }
            }
        } else if line_type == JsonValue::Text("attachment".to_string()) {
            let attachment = line_object.get("attachment");
            let attachment_type = match attachment {
                Some(object) if object.is_object() => text_field(object.get("type")),
                _ => None,
            };
            let is_hook = matches!(
                &attachment_type,
                Some(name) if HOOK_ATTACHMENT_TYPES.contains(&name.as_str())
            );
            if is_hook {
                let attachment = attachment.expect("attachment object stands");
                let hook_name = text_field(attachment.get("hookName"));
                let hook_event = derive_hook_event(attachment, &hook_name);
                let (command, target, hook_type, unknown_hook_type) =
                    extract_target_and_type(attachment);
                let mut base = TraceRecordV2::new_base(
                    "hook_run",
                    timestamp,
                    session,
                    file_index,
                    line_number,
                );
                base.call_id = text_field(attachment.get("toolUseID"));
                base.hook_name = hook_name;
                base.hook_event = hook_event;
                base.command = command;
                base.content = text_field(attachment.get("content")).unwrap_or_default();
                base.stdout = text_field(attachment.get("stdout")).unwrap_or_default();
                base.exit_code = match attachment.get("exitCode") {
                    Some(JsonValue::Int(integer)) => Some(integer.to_string()),
                    Some(JsonValue::BigInt(text)) => Some(text.clone()),
                    _ => None,
                };
                base.attachment_type = attachment_type;
                base.prevented_continuation = extract_prevented_continuation(attachment);
                let injected_context = extract_injected_context(attachment);
                let record = TraceRecordV2 {
                    base,
                    lifecycle_event: None,
                    subject_value: None,
                    hook_type,
                    unknown_hook_type,
                    target,
                    injected_context,
                    from_progress: false,
                };
                if let Some((base_key, meta)) = dedup_parts_of(&record) {
                    let replaced_index = pending_progress.get_mut(&base_key).and_then(|entries| {
                        let match_pos = entries
                            .iter()
                            .position(|(pending_meta, _)| *pending_meta == meta)
                            .or_else(|| {
                                entries.iter().position(|(pending_meta, _)| {
                                    pending_meta.tool_use_id.is_some()
                                        && pending_meta.tool_use_id == meta.tool_use_id
                                        && pending_meta.compatible_with(&meta)
                                })
                            })
                            .or_else(|| {
                                entries.iter().position(|(pending_meta, _)| {
                                    pending_meta.compatible_with(&meta)
                                })
                            });
                        match_pos.map(|pos| entries.remove(pos).1)
                    });
                    seen_attachments.entry(base_key).or_default().push(meta);
                    if let Some(existing_index) = replaced_index {
                        records[existing_index] = record;
                    } else {
                        records.push(record);
                    }
                } else {
                    records.push(record);
                }
            } else {
                records.push(TraceRecordV2::from_base(TraceRecordV2::new_base(
                    "other",
                    timestamp,
                    session,
                    file_index,
                    line_number,
                )));
            }
        } else if line_type == JsonValue::Text("progress".to_string()) {
            let data = line_object.get("data");
            let is_hook_progress = match data {
                Some(object) if object.is_object() => {
                    object.get("type") == Some(&JsonValue::Text("hook_progress".to_string()))
                }
                _ => false,
            };
            if is_hook_progress {
                let data = data.expect("progress data object stands");
                let hook_name = text_field(data.get("hookName"));
                let hook_event = derive_hook_event(data, &hook_name);
                let (command, target, hook_type, unknown_hook_type) = extract_target_and_type(data);
                let mut base = TraceRecordV2::new_base(
                    "hook_run",
                    timestamp,
                    session,
                    file_index,
                    line_number,
                );
                base.call_id = non_empty_text(data.get("toolUseID"))
                    .or_else(|| non_empty_text(line_object.get("toolUseID")));
                base.hook_name = hook_name;
                base.hook_event = hook_event;
                base.command = command;
                base.content = text_field(data.get("content")).unwrap_or_default();
                base.stdout = text_field(data.get("stdout")).unwrap_or_default();
                base.exit_code = match data.get("exitCode") {
                    Some(JsonValue::Int(integer)) => Some(integer.to_string()),
                    Some(JsonValue::BigInt(text)) => Some(text.clone()),
                    _ => None,
                };
                base.attachment_type = match text_field(data.get("status")).as_deref() {
                    Some("blocking_error") | Some("hook_blocking_error") => {
                        Some("hook_blocking_error".to_string())
                    }
                    Some("non_blocking_error") | Some("hook_non_blocking_error") => {
                        Some("hook_non_blocking_error".to_string())
                    }
                    _ => Some("hook_success".to_string()),
                };
                base.prevented_continuation = extract_prevented_continuation(data);
                let injected_context = extract_injected_context(data);
                let record = TraceRecordV2 {
                    base,
                    lifecycle_event: None,
                    subject_value: None,
                    hook_type,
                    unknown_hook_type,
                    target,
                    injected_context,
                    from_progress: true,
                };
                if let Some((base_key, meta)) = dedup_parts_of(&record) {
                    let already_attached = seen_attachments
                        .get(&base_key)
                        .is_some_and(|metas| metas.iter().any(|seen| seen.compatible_with(&meta)));
                    let already_pending = pending_progress.get(&base_key).is_some_and(|entries| {
                        entries
                            .iter()
                            .any(|(pending, _)| pending.compatible_with(&meta))
                    });
                    if !already_attached && !already_pending {
                        let index = records.len();
                        pending_progress
                            .entry(base_key)
                            .or_default()
                            .push((meta, index));
                        records.push(record);
                    }
                } else {
                    records.push(record);
                }
            } else {
                records.push(TraceRecordV2::from_base(TraceRecordV2::new_base(
                    "other",
                    timestamp,
                    session,
                    file_index,
                    line_number,
                )));
            }
        } else if line_type == JsonValue::Text("system".to_string()) {
            let subtype = text_field(line_object.get("subtype")).unwrap_or_default();
            if subtype == "stop_hook_summary" {
                let mut base =
                    TraceRecordV2::new_base("stop", timestamp, session, file_index, line_number);
                base.commands = extract_hook_infos_targets(line_object.get("hookInfos"));
                base.prevented_continuation = py_truthy(line_object.get("preventedContinuation"));
                base.has_output = py_truthy(line_object.get("hasOutput"));
                records.push(TraceRecordV2::from_base(base));
            } else if let Some(lifecycle) = parse_lifecycle_record(
                &subtype,
                &line_object,
                timestamp.clone(),
                session.clone(),
                file_index,
                line_number,
            ) {
                records.push(lifecycle);
            } else {
                records.push(TraceRecordV2::from_base(TraceRecordV2::new_base(
                    "other",
                    timestamp,
                    session,
                    file_index,
                    line_number,
                )));
            }
        } else if let JsonValue::Text(type_name) = &line_type {
            if let Some(lifecycle) = parse_lifecycle_record(
                type_name,
                &line_object,
                timestamp.clone(),
                session.clone(),
                file_index,
                line_number,
            ) {
                records.push(lifecycle);
            } else {
                records.push(TraceRecordV2::from_base(TraceRecordV2::new_base(
                    "other",
                    timestamp,
                    session,
                    file_index,
                    line_number,
                )));
            }
        } else {
            records.push(TraceRecordV2::from_base(TraceRecordV2::new_base(
                "other",
                timestamp,
                session,
                file_index,
                line_number,
            )));
        }
    }
    Ok(records)
}

fn in_window_v2(record: &TraceRecordV2, start: Option<i128>, end: Option<i128>) -> bool {
    if start.is_none() && end.is_none() {
        return true;
    }
    let instant = match record.base.timestamp.as_deref().and_then(parse_instant) {
        Some(instant) => instant,
        None => return false,
    };
    if let Some(start) = start {
        if instant < start {
            return false;
        }
    }
    if let Some(end) = end {
        if instant >= end {
            return false;
        }
    }
    true
}

fn deduplicate_progress_slice(records: &[TraceRecordV2]) -> Vec<TraceRecordV2> {
    let mut attachment_metas: HashMap<(i64, DedupBaseKey), Vec<DedupMeta>> = HashMap::new();
    for record in records {
        if record.base.kind == "hook_run" && !record.from_progress {
            if let Some((base_key, meta)) = dedup_parts_of(record) {
                attachment_metas
                    .entry((record.base.file_index, base_key))
                    .or_default()
                    .push(meta);
            }
        }
    }
    let mut seen_progress: HashMap<(i64, DedupBaseKey), Vec<DedupMeta>> = HashMap::new();
    let mut out = Vec::with_capacity(records.len());
    for record in records {
        if record.base.kind == "hook_run" && record.from_progress {
            if let Some((base_key, meta)) = dedup_parts_of(record) {
                let scoped = (record.base.file_index, base_key);
                let has_attachment = attachment_metas
                    .get(&scoped)
                    .is_some_and(|metas| metas.iter().any(|seen| seen.compatible_with(&meta)));
                if has_attachment {
                    continue;
                }
                let seen_metas = seen_progress.entry(scoped).or_default();
                if seen_metas.iter().any(|seen| seen.compatible_with(&meta)) {
                    continue;
                }
                seen_metas.push(meta);
            }
        }
        out.push(record.clone());
    }
    out
}

#[derive(Default, Clone, Copy)]
struct OutputFactsV2 {
    denial: bool,
    modification: bool,
    consumed_output: bool,
}

fn output_facts_v2(record: &TraceRecordV2) -> OutputFactsV2 {
    let mut facts = OutputFactsV2::default();
    let error_record = matches!(
        &record.base.attachment_type,
        Some(name) if ERROR_ATTACHMENT_TYPES.contains(&name.as_str())
    );
    if record.base.attachment_type.as_deref() == Some("hook_blocking_error")
        || record.base.prevented_continuation
    {
        facts.denial = true;
    }
    if (!record.base.content.is_empty() || !record.injected_context.is_empty()) && !error_record {
        facts.consumed_output = true;
    }
    for text in [&record.base.content, &record.base.stdout] {
        let output = match parse_output_text(text) {
            Some(value) => value,
            None => continue,
        };
        let mut candidates = vec![output.clone()];
        if let Some(specific) = output.get("hookSpecificOutput") {
            if specific.is_object() {
                candidates.push(specific.clone());
            }
        }
        for candidate in &candidates {
            if candidate.get("decision") == Some(&JsonValue::Text("block".to_string())) {
                facts.denial = true;
            }
            if candidate.get("permissionDecision") == Some(&JsonValue::Text("deny".to_string())) {
                facts.denial = true;
            }
            if candidate.get("continue") == Some(&JsonValue::Bool(false))
                || py_truthy(candidate.get("preventedContinuation"))
            {
                facts.denial = true;
            }
            if candidate.get("updatedInput").is_some() {
                facts.modification = true;
            }
            for ctx_key in ["additionalContext", "injectedContext", "systemMessage"] {
                if let Some(JsonValue::Text(text)) = candidate.get(ctx_key) {
                    if !text.is_empty() && !error_record {
                        facts.consumed_output = true;
                    }
                }
            }
        }
    }
    facts
}

fn name_form_agrees_v2(hook: &HookEntryV2, name: &Option<String>) -> Option<bool> {
    let name = match name {
        None => return None,
        Some(value) if value.is_empty() => return None,
        Some(value) => value,
    };
    if *name == hook.target {
        return Some(true);
    }
    if *name == hook.event {
        return Some(hook.matcher.is_none() || hook.matcher.as_deref() == Some(""));
    }
    let prefix = format!("{}:", hook.event);
    if let Some(suffix) = name.strip_prefix(&prefix) {
        return Some(
            suffix == hook.matcher.as_deref().unwrap_or("") || suffix == hook.target.as_str(),
        );
    }
    Some(false)
}

fn hook_type_compatible_v2(hook: &HookEntryV2, record: &TraceRecordV2) -> bool {
    if record.unknown_hook_type.is_some() {
        return false;
    }
    match record.hook_type {
        Some(record_type) => record_type == hook.hook_type,
        None => true,
    }
}

fn run_identifies_v2(hook: &HookEntryV2, record: &TraceRecordV2) -> bool {
    if !hook_type_compatible_v2(hook, record) {
        return false;
    }
    let mut verdicts: Vec<bool> = Vec::new();
    if let Some(target) = record.effective_target() {
        verdicts.push(target == hook.target);
    }
    if let Some(verdict) = name_form_agrees_v2(hook, &record.base.hook_name) {
        verdicts.push(verdict);
    }
    !verdicts.is_empty() && verdicts.iter().all(|verdict| *verdict)
}

fn run_agrees_v2(hook: &HookEntryV2, record: &TraceRecordV2, event: &str) -> bool {
    event == hook.event && run_identifies_v2(hook, record)
}

fn resolved_event_v2(record: &TraceRecordV2, hooks: &[HookEntryV2]) -> Option<String> {
    let mut events: Vec<&str> = Vec::new();
    for hook in hooks {
        if run_identifies_v2(hook, record) && !events.contains(&hook.event.as_str()) {
            events.push(hook.event.as_str());
        }
    }
    if events.len() == 1 {
        Some(events[0].to_string())
    } else {
        None
    }
}

struct SubjectV2 {
    event: String,
    subject_value: Option<String>,
    record_index: usize,
    outcome_index: Option<usize>,
}

fn build_subjects_v2(records: &[TraceRecordV2], hooks: &[HookEntryV2]) -> Vec<SubjectV2> {
    let split_post_tool_failure = hooks.iter().any(|hook| hook.event == "PostToolUseFailure");
    let mut outcome_queues: HashMap<Option<String>, Vec<usize>> = HashMap::new();
    for (index, record) in records.iter().enumerate() {
        if record.base.kind == "tool_outcome" {
            outcome_queues
                .entry(record.base.call_id.clone())
                .or_default()
                .push(index);
        }
    }
    let mut consumed: HashMap<Option<String>, usize> = HashMap::new();
    let mut built: Vec<SubjectV2> = Vec::new();
    for (index, record) in records.iter().enumerate() {
        match record.base.kind.as_str() {
            "tool_call" => {
                let queue = outcome_queues.get(&record.base.call_id);
                let position = consumed.get(&record.base.call_id).copied().unwrap_or(0);
                let outcome_index = queue.and_then(|items| items.get(position).copied());
                if outcome_index.is_some() {
                    consumed.insert(record.base.call_id.clone(), position + 1);
                }
                built.push(SubjectV2 {
                    event: "PreToolUse".to_string(),
                    subject_value: record.base.tool_name.clone(),
                    record_index: index,
                    outcome_index,
                });
                if let Some(outcome) = outcome_index {
                    let event = if split_post_tool_failure && records[outcome].base.is_error {
                        "PostToolUseFailure"
                    } else {
                        "PostToolUse"
                    };
                    built.push(SubjectV2 {
                        event: event.to_string(),
                        subject_value: record.base.tool_name.clone(),
                        record_index: outcome,
                        outcome_index: Some(outcome),
                    });
                }
            }
            "prompt" => built.push(SubjectV2 {
                event: "UserPromptSubmit".to_string(),
                subject_value: None,
                record_index: index,
                outcome_index: None,
            }),
            "stop" => built.push(SubjectV2 {
                event: "Stop".to_string(),
                subject_value: None,
                record_index: index,
                outcome_index: None,
            }),
            "lifecycle" => {
                if let Some(event) = &record.lifecycle_event {
                    built.push(SubjectV2 {
                        event: event.clone(),
                        subject_value: record.subject_value.clone(),
                        record_index: index,
                        outcome_index: None,
                    });
                }
            }
            "hook_run" => {
                let event = match &record.base.hook_event {
                    Some(event) => Some(event.clone()),
                    None => resolved_event_v2(record, hooks),
                };
                if let Some(event) = event {
                    built.push(SubjectV2 {
                        event,
                        subject_value: None,
                        record_index: index,
                        outcome_index: None,
                    });
                }
            }
            _ => {}
        }
    }
    built
}

fn subject_matches_v2(
    hook: &HookEntryV2,
    subject: &SubjectV2,
    records: &[TraceRecordV2],
) -> Result<bool, HookdoctorError> {
    if subject.event != hook.event {
        return Ok(false);
    }
    let record = &records[subject.record_index];
    if record.base.kind == "hook_run" {
        return Ok(run_agrees_v2(hook, record, &subject.event));
    }
    if subject.subject_value.is_none() {
        return match hook.matcher.as_deref() {
            None | Some("") | Some("*") => Ok(true),
            Some(_) => Ok(matches!(
                subject.event.as_str(),
                "UserPromptSubmit" | "Stop"
            )),
        };
    }
    matcher_matches(hook.matcher.as_deref(), subject.subject_value.as_deref())
}

fn subject_ran_v2(hook: &HookEntryV2, subject: &SubjectV2, records: &[TraceRecordV2]) -> bool {
    let record = &records[subject.record_index];
    if record.base.kind == "hook_run" {
        return run_agrees_v2(hook, record, &subject.event);
    }
    if subject.event == "Stop" {
        return record.base.commands.contains(&hook.target);
    }
    if record.base.kind == "lifecycle" && !record.base.commands.is_empty() {
        return record.base.commands.contains(&hook.target);
    }
    true
}

#[derive(Default, Clone, Copy)]
struct EffectCountsV2 {
    denial: i64,
    modification: i64,
    consumed_output: i64,
}

impl EffectCountsV2 {
    fn total(&self) -> i64 {
        self.denial + self.modification + self.consumed_output
    }

    fn add(&mut self, other: &EffectCountsV2) {
        self.denial += other.denial;
        self.modification += other.modification;
        self.consumed_output += other.consumed_output;
    }

    fn as_value(&self) -> JsonValue {
        JsonValue::object(vec![
            ("denial", JsonValue::Int(self.denial)),
            ("modification", JsonValue::Int(self.modification)),
            ("consumed_output", JsonValue::Int(self.consumed_output)),
        ])
    }
}

fn subject_effects_v2(
    hook: &HookEntryV2,
    subject: &SubjectV2,
    records: &[TraceRecordV2],
) -> EffectCountsV2 {
    let mut effects = EffectCountsV2::default();
    let record = &records[subject.record_index];
    if record.base.kind == "hook_run" {
        let facts = output_facts_v2(record);
        if facts.denial {
            effects.denial = 1;
        }
        if facts.modification {
            effects.modification = 1;
        }
        if facts.consumed_output {
            effects.consumed_output = 1;
        }
        return effects;
    }
    if record.base.kind == "stop" {
        if record.base.prevented_continuation {
            effects.denial = 1;
        }
        if record.base.has_output {
            effects.consumed_output = 1;
        }
        return effects;
    }
    if record.base.kind == "lifecycle" {
        if record.base.prevented_continuation {
            effects.denial = 1;
        }
        if record.base.has_output || !record.injected_context.is_empty() {
            effects.consumed_output = 1;
        }
        return effects;
    }
    if subject.event == "PreToolUse" && record.base.kind == "tool_call" {
        if let Some(outcome_index) = subject.outcome_index {
            let outcome = &records[outcome_index];
            let target = match hook.hook_type {
                HookType::Command | HookType::Http | HookType::McpTool => {
                    Some(hook.target.as_str())
                }
                HookType::Prompt | HookType::Agent => None,
            };
            if outcome.base.is_error && denial_by_target_text(target, &outcome.base.text) {
                effects.denial = 1;
            }
        }
        return effects;
    }
    effects
}

fn near_miss_reason_v2(
    hook: &HookEntryV2,
    subject: &SubjectV2,
) -> Result<Option<&'static str>, HookdoctorError> {
    if subject.event == hook.event {
        if let Some(value) = &subject.subject_value {
            if let Some(matcher) = &hook.matcher {
                if is_plain_matcher(matcher) {
                    if value != matcher && name_form_key(value) == name_form_key(matcher) {
                        return Ok(Some("name-form"));
                    }
                    if levenshtein(matcher, value) == 1 {
                        return Ok(Some("one-letter"));
                    }
                    return Ok(None);
                }
            }
        }
    }
    let paired = match hook.event.as_str() {
        "PreToolUse" => Some("PostToolUse"),
        "PostToolUse" => Some("PreToolUse"),
        "PreCompact" => Some("PostCompact"),
        "PostCompact" => Some("PreCompact"),
        "SessionStart" => Some("SessionEnd"),
        "SessionEnd" => Some("SessionStart"),
        "SubagentStart" => Some("SubagentStop"),
        "SubagentStop" => Some("SubagentStart"),
        _ => None,
    };
    if let Some(paired) = paired {
        if subject.event == paired
            && subject.subject_value.is_some()
            && matcher_matches(hook.matcher.as_deref(), subject.subject_value.as_deref())?
        {
            return Ok(Some("paired-event"));
        }
    }
    if subject.event == format!("Subagent{}", hook.event)
        || hook.event == format!("Subagent{}", subject.event)
    {
        return Ok(Some("subagent-prefix"));
    }
    Ok(None)
}

fn near_miss_detail_v2(reason: &str, hook: &HookEntryV2, subject: &SubjectV2) -> String {
    let tool = subject.subject_value.as_deref().unwrap_or("no tool");
    let matcher = hook.matcher.as_deref().unwrap_or("");
    match reason {
        "name-form" => format!(
            "tool {tool} differs from matcher {matcher} by letter case or separator form only"
        ),
        "one-letter" => format!("tool {tool} is one letter away from matcher {matcher}"),
        "paired-event" => format!(
            "event {} is the paired event of {} for tool {tool} the matcher matches",
            subject.event, hook.event
        ),
        _ => format!(
            "event {} differs from {} by the Subagent prefix",
            subject.event, hook.event
        ),
    }
}

fn unconfigured_runs_v2(
    hooks: &[HookEntryV2],
    windowed: &[TraceRecordV2],
    session_sources: &[String],
) -> Vec<JsonValue> {
    let source_of = |record: &TraceRecordV2| -> Option<String> {
        let index = record.base.file_index;
        if index >= 0 && (index as usize) < session_sources.len() {
            Some(session_sources[index as usize].clone())
        } else {
            record.base.session.clone()
        }
    };
    let mut runs: Vec<JsonValue> = Vec::new();
    for record in windowed {
        if record.base.kind == "hook_run" {
            let effective_target = record.effective_target();
            let has_target = effective_target.is_some();
            let has_name = record
                .base
                .hook_name
                .as_deref()
                .is_some_and(|name| !name.is_empty());
            if !has_target && !has_name {
                continue;
            }
            let jointly_identified = hooks.iter().any(|hook| run_identifies_v2(hook, record));
            let target_identifies = has_target
                && hooks.iter().any(|hook| {
                    hook_type_compatible_v2(hook, record)
                        && effective_target == Some(hook.target.as_str())
                });
            let name_identifies = hooks.iter().any(|hook| {
                hook_type_compatible_v2(hook, record)
                    && name_form_agrees_v2(hook, &record.base.hook_name) == Some(true)
            });
            if jointly_identified || (target_identifies && name_identifies) {
                continue;
            }
            let reported_command = effective_target
                .map(str::to_string)
                .or_else(|| record.base.command.clone());
            runs.push(JsonValue::object(vec![
                ("event", JsonValue::optional_text(&record.base.hook_event)),
                ("kind", JsonValue::text("hook_run")),
                ("command", JsonValue::optional_text(&reported_command)),
                ("name", JsonValue::optional_text(&record.base.hook_name)),
                (
                    "timestamp",
                    JsonValue::optional_text(&record.base.timestamp),
                ),
                ("source", JsonValue::optional_text(&source_of(record))),
                ("line", JsonValue::Int(record.base.line)),
            ]));
        } else if record.base.kind == "stop" {
            for target in &record.base.commands {
                let configured = hooks
                    .iter()
                    .any(|hook| hook.event == "Stop" && hook.target == *target);
                if configured {
                    continue;
                }
                runs.push(JsonValue::object(vec![
                    ("event", JsonValue::text("Stop")),
                    ("kind", JsonValue::text("stop")),
                    ("command", JsonValue::text(target.clone())),
                    ("name", JsonValue::Null),
                    (
                        "timestamp",
                        JsonValue::optional_text(&record.base.timestamp),
                    ),
                    ("source", JsonValue::optional_text(&source_of(record))),
                    ("line", JsonValue::Int(record.base.line)),
                ]));
            }
        } else if record.base.kind == "lifecycle" && !record.base.commands.is_empty() {
            if let Some(event) = &record.lifecycle_event {
                for target in &record.base.commands {
                    let configured = hooks
                        .iter()
                        .any(|hook| hook.event == *event && hook.target == *target);
                    if configured {
                        continue;
                    }
                    runs.push(JsonValue::object(vec![
                        ("event", JsonValue::text(event.clone())),
                        ("kind", JsonValue::text("lifecycle")),
                        ("command", JsonValue::text(target.clone())),
                        ("name", JsonValue::Null),
                        (
                            "timestamp",
                            JsonValue::optional_text(&record.base.timestamp),
                        ),
                        ("source", JsonValue::optional_text(&source_of(record))),
                        ("line", JsonValue::Int(record.base.line)),
                    ]));
                }
            }
        }
    }
    runs
}

/// Examine v2 hooks against v2 trace records over an optional time
/// window, supporting all five handler types, all modern lifecycle
/// events, hook_progress deduplication, near misses, unconfigured
/// runs, and static findings pass-through.
pub fn examine_hooks_v2(
    hooks: &[HookEntryV2],
    records: &[TraceRecordV2],
    window_start: Option<&str>,
    window_end: Option<&str>,
    session_sources: &[String],
    static_findings: &[StaticFinding],
) -> Result<ExaminationV2, HookdoctorError> {
    let start_instant = window_bound(window_start, "start")?;
    let end_instant = window_bound(window_end, "end")?;
    let filtered: Vec<TraceRecordV2> = records
        .iter()
        .filter(|record| in_window_v2(record, start_instant, end_instant))
        .cloned()
        .collect();
    let windowed = deduplicate_progress_slice(&filtered);
    let subjects = build_subjects_v2(&windowed, hooks);

    let source_of = |record: &TraceRecordV2| -> Option<String> {
        let index = record.base.file_index;
        if index >= 0 && (index as usize) < session_sources.len() {
            Some(session_sources[index as usize].clone())
        } else {
            record.base.session.clone()
        }
    };

    let mut verdicts: Vec<HookVerdictV2> = Vec::with_capacity(hooks.len());
    let mut near_misses: Vec<JsonValue> = Vec::new();
    for hook in hooks {
        let mut matched: i64 = 0;
        let mut ran_subjects: Vec<&SubjectV2> = Vec::new();
        let mut effect_counts = EffectCountsV2::default();
        for subject in &subjects {
            if !subject_matches_v2(hook, subject, &windowed)? {
                continue;
            }
            matched += 1;
            if !subject_ran_v2(hook, subject, &windowed) {
                continue;
            }
            ran_subjects.push(subject);
            let effects = subject_effects_v2(hook, subject, &windowed);
            effect_counts.add(&effects);
        }
        let outcome = if ran_subjects.is_empty() {
            AuditOutcomeV2::Silent
        } else if effect_counts.total() > 0 {
            AuditOutcomeV2::Firing
        } else {
            AuditOutcomeV2::FiringWithoutEffect
        };
        let mut stamps: Vec<(i128, String)> = Vec::new();
        for subject in &ran_subjects {
            let record = &windowed[subject.record_index];
            if let Some(text) = &record.base.timestamp {
                if let Some(instant) = parse_instant(text) {
                    stamps.push((instant, text.clone()));
                }
            }
        }
        let first_ran_at = stamps.iter().min().map(|(_, text)| text.clone());
        let last_ran_at = stamps.iter().max().map(|(_, text)| text.clone());
        let ran_count = ran_subjects.len() as i64;
        let missing_runs = (matched - ran_count).max(0);
        verdicts.push(HookVerdictV2 {
            hook: hook.clone(),
            outcome,
            matched_calls: matched,
            ran_count,
            denial: effect_counts.denial,
            modification: effect_counts.modification,
            consumed_output: effect_counts.consumed_output,
            missing_runs,
            first_ran_at,
            last_ran_at,
            notes: Vec::new(),
        });
        if outcome == AuditOutcomeV2::Silent {
            let mut seen: HashSet<(String, String, Option<String>, i64, i64)> = HashSet::new();
            for subject in &subjects {
                let reason = match near_miss_reason_v2(hook, subject)? {
                    Some(reason) => reason,
                    None => continue,
                };
                let record = &windowed[subject.record_index];
                let key = (
                    reason.to_string(),
                    subject.event.clone(),
                    subject.subject_value.clone(),
                    record.base.file_index,
                    record.base.line,
                );
                if !seen.insert(key) {
                    continue;
                }
                near_misses.push(JsonValue::object(vec![
                    ("hook_id", JsonValue::text(hook.id.clone())),
                    ("reason", JsonValue::text(reason)),
                    ("event", JsonValue::text(subject.event.clone())),
                    ("tool", JsonValue::optional_text(&subject.subject_value)),
                    (
                        "timestamp",
                        JsonValue::optional_text(&record.base.timestamp),
                    ),
                    ("source", JsonValue::optional_text(&source_of(record))),
                    ("line", JsonValue::Int(record.base.line)),
                    (
                        "detail",
                        JsonValue::text(near_miss_detail_v2(reason, hook, subject)),
                    ),
                ]));
            }
        }
    }

    let order: HashMap<String, usize> = hooks
        .iter()
        .enumerate()
        .map(|(index, hook)| (hook.id.clone(), index))
        .collect();
    let earliest = earliest_instant();
    near_misses.sort_by(|left, right| {
        let key = |miss: &JsonValue| -> (usize, i128, String, i64) {
            let hook_order = order
                .get(
                    miss.get("hook_id")
                        .and_then(JsonValue::as_text)
                        .unwrap_or(""),
                )
                .copied()
                .unwrap_or(usize::MAX);
            let instant = miss
                .get("timestamp")
                .and_then(JsonValue::as_text)
                .and_then(parse_instant)
                .unwrap_or(earliest);
            let source = miss
                .get("source")
                .and_then(JsonValue::as_text)
                .unwrap_or("")
                .to_string();
            let line = match miss.get("line") {
                Some(JsonValue::Int(value)) => *value,
                _ => 0,
            };
            (hook_order, instant, source, line)
        };
        key(left).cmp(&key(right))
    });

    let unconfigured = unconfigured_runs_v2(hooks, &windowed, session_sources);
    Ok(ExaminationV2 {
        verdicts,
        near_misses,
        unconfigured_runs: unconfigured,
        static_findings: static_findings.to_vec(),
    })
}

fn is_v1_compatible(hooks: &[HookEntryV2], static_findings: &[StaticFinding]) -> bool {
    static_findings.is_empty()
        && hooks.iter().all(|hook| {
            hook.hook_type == HookType::Command && hook.config_layer == ConfigLayer::Single
        })
}

fn is_v1_pure_domain(hooks: &[HookEntryV2], records: &[TraceRecordV2]) -> bool {
    let hooks_v1 = hooks
        .iter()
        .all(|hook| !V2_MODERN_EVENTS.contains(&hook.event.as_str()));
    let records_v1 = records.iter().all(|record| {
        record.lifecycle_event.is_none()
            && !record.from_progress
            && matches!(record.hook_type, None | Some(HookType::Command))
            && record.unknown_hook_type.is_none()
            && record.target.as_deref()
                == record
                    .base
                    .command
                    .as_deref()
                    .filter(|text| !text.is_empty())
    });
    hooks_v1 && records_v1
}

fn to_v1_hooks(hooks: &[HookEntryV2]) -> Vec<HookConfig> {
    hooks.iter().filter_map(HookEntryV2::to_v1_hook).collect()
}

fn to_v1_records(records: &[TraceRecordV2]) -> Vec<TraceRecord> {
    records.iter().map(|record| record.base.clone()).collect()
}

fn build_v1_report_from_exam(
    exam: &ExaminationV2,
    config_source: &str,
    session_sources: &[String],
    window_start: Option<&str>,
    window_end: Option<&str>,
) -> JsonValue {
    let entries: Vec<JsonValue> = exam
        .verdicts
        .iter()
        .map(|verdict| {
            let effects = EffectCountsV2 {
                denial: verdict.denial,
                modification: verdict.modification,
                consumed_output: verdict.consumed_output,
            };
            JsonValue::object(vec![
                ("id", JsonValue::text(verdict.hook.id.clone())),
                ("event", JsonValue::text(verdict.hook.event.clone())),
                ("matcher", JsonValue::optional_text(&verdict.hook.matcher)),
                (
                    "command",
                    JsonValue::text(
                        verdict
                            .hook
                            .command
                            .clone()
                            .unwrap_or_else(|| verdict.hook.target.clone()),
                    ),
                ),
                (
                    "hook_type",
                    JsonValue::text(verdict.hook.hook_type.as_str()),
                ),
                ("class", JsonValue::text(verdict.outcome.as_str())),
                (
                    "evidence",
                    JsonValue::object(vec![
                        ("matched", JsonValue::Int(verdict.matched_calls)),
                        ("ran", JsonValue::Int(verdict.ran_count)),
                        ("effects", effects.as_value()),
                        (
                            "first_ran_at",
                            JsonValue::optional_text(&verdict.first_ran_at),
                        ),
                        (
                            "last_ran_at",
                            JsonValue::optional_text(&verdict.last_ran_at),
                        ),
                    ]),
                ),
            ])
        })
        .collect();
    let mut fields = vec![
        ("format", JsonValue::text(REPORT_FORMAT)),
        ("config_source", JsonValue::text(config_source)),
        (
            "session_sources",
            JsonValue::List(
                session_sources
                    .iter()
                    .map(|source| JsonValue::text(source.clone()))
                    .collect(),
            ),
        ),
        (
            "window",
            JsonValue::object(vec![
                (
                    "start",
                    JsonValue::optional_text(&window_start.map(str::to_string)),
                ),
                (
                    "end",
                    JsonValue::optional_text(&window_end.map(str::to_string)),
                ),
            ]),
        ),
        ("hooks", JsonValue::List(entries)),
        ("near_misses", JsonValue::List(exam.near_misses.clone())),
    ];
    if !exam.unconfigured_runs.is_empty() {
        fields.push((
            "unconfigured_runs",
            JsonValue::List(exam.unconfigured_runs.clone()),
        ));
    }
    JsonValue::object(fields)
}

fn build_v1_evidence_from_exam(exam: &ExaminationV2) -> JsonValue {
    let verdicts: Vec<JsonValue> = exam
        .verdicts
        .iter()
        .map(|verdict| {
            let matcher = verdict.hook.matcher.clone().unwrap_or_default();
            let effects = EffectCountsV2 {
                denial: verdict.denial,
                modification: verdict.modification,
                consumed_output: verdict.consumed_output,
            };
            JsonValue::object(vec![
                ("event", JsonValue::text(verdict.hook.event.clone())),
                ("matcher", JsonValue::text(matcher)),
                (
                    "command",
                    JsonValue::text(
                        verdict
                            .hook
                            .command
                            .clone()
                            .unwrap_or_else(|| verdict.hook.target.clone()),
                    ),
                ),
                ("class", JsonValue::text(verdict.outcome.as_str())),
                ("matched", JsonValue::Int(verdict.matched_calls)),
                ("ran", JsonValue::Int(verdict.ran_count)),
                ("effects", effects.as_value()),
                (
                    "first_ran_at",
                    JsonValue::optional_text(&verdict.first_ran_at),
                ),
                (
                    "last_ran_at",
                    JsonValue::optional_text(&verdict.last_ran_at),
                ),
            ])
        })
        .collect();
    JsonValue::object(vec![
        ("format", JsonValue::text(EVIDENCE_FORMAT)),
        ("verdicts", JsonValue::List(verdicts)),
    ])
}

/// Build an upward-compatible report document per obligation V2-6.
/// Produces byte-for-byte identical hookdoctor-report/1 when every
/// hook is command, every config_layer is single, and static_findings
/// is empty, and emits hookdoctor-report/2 otherwise.
pub fn build_report_v2(
    hooks: &[HookEntryV2],
    records: &[TraceRecordV2],
    config_source: &str,
    session_sources: &[String],
    window_start: Option<&str>,
    window_end: Option<&str>,
    static_findings: &[StaticFinding],
) -> Result<JsonValue, HookdoctorError> {
    if is_v1_compatible(hooks, static_findings) {
        if is_v1_pure_domain(hooks, records) {
            let v1_hooks = to_v1_hooks(hooks);
            let v1_records = to_v1_records(records);
            return build_report(
                &v1_hooks,
                &v1_records,
                config_source,
                session_sources,
                window_start,
                window_end,
            );
        }
        let exam = examine_hooks_v2(
            hooks,
            records,
            window_start,
            window_end,
            session_sources,
            static_findings,
        )?;
        return Ok(build_v1_report_from_exam(
            &exam,
            config_source,
            session_sources,
            window_start,
            window_end,
        ));
    }

    let exam = examine_hooks_v2(
        hooks,
        records,
        window_start,
        window_end,
        session_sources,
        static_findings,
    )?;
    let firing = exam
        .verdicts
        .iter()
        .filter(|v| v.outcome == AuditOutcomeV2::Firing)
        .count() as i64;
    let silent = exam
        .verdicts
        .iter()
        .filter(|v| v.outcome == AuditOutcomeV2::Silent)
        .count() as i64;
    let firing_without_effect = exam
        .verdicts
        .iter()
        .filter(|v| v.outcome == AuditOutcomeV2::FiringWithoutEffect)
        .count() as i64;
    let static_errors = exam
        .static_findings
        .iter()
        .filter(|f| f.severity == StaticSeverity::Error)
        .count() as i64;
    let static_warnings = exam
        .static_findings
        .iter()
        .filter(|f| f.severity == StaticSeverity::Warning)
        .count() as i64;

    let hook_entries: Vec<JsonValue> = exam
        .verdicts
        .iter()
        .map(|verdict| {
            let effects = EffectCountsV2 {
                denial: verdict.denial,
                modification: verdict.modification,
                consumed_output: verdict.consumed_output,
            };
            JsonValue::object(vec![
                ("id", JsonValue::text(verdict.hook.id.clone())),
                ("event", JsonValue::text(verdict.hook.event.clone())),
                ("matcher", JsonValue::optional_text(&verdict.hook.matcher)),
                (
                    "hook_type",
                    JsonValue::text(verdict.hook.hook_type.as_str()),
                ),
                ("command", JsonValue::optional_text(&verdict.hook.command)),
                ("target", JsonValue::text(verdict.hook.target.clone())),
                (
                    "config_layer",
                    JsonValue::text(verdict.hook.config_layer.as_str()),
                ),
                ("class", JsonValue::text(verdict.outcome.as_str())),
                ("matched_calls", JsonValue::Int(verdict.matched_calls)),
                ("ran_count", JsonValue::Int(verdict.ran_count)),
                ("effects", effects.as_value()),
                ("missing_runs", JsonValue::Int(verdict.missing_runs)),
                (
                    "notes",
                    JsonValue::List(
                        verdict
                            .notes
                            .iter()
                            .map(|note| JsonValue::text(note.clone()))
                            .collect(),
                    ),
                ),
            ])
        })
        .collect();

    let findings_json: Vec<JsonValue> = exam
        .static_findings
        .iter()
        .map(StaticFinding::as_json)
        .collect();

    Ok(JsonValue::object(vec![
        ("format", JsonValue::text(REPORT_FORMAT_V2)),
        (
            "window",
            JsonValue::object(vec![
                (
                    "start",
                    JsonValue::optional_text(&window_start.map(str::to_string)),
                ),
                (
                    "end",
                    JsonValue::optional_text(&window_end.map(str::to_string)),
                ),
            ]),
        ),
        (
            "summary",
            JsonValue::object(vec![
                ("total_hooks", JsonValue::Int(exam.verdicts.len() as i64)),
                ("firing", JsonValue::Int(firing)),
                ("silent", JsonValue::Int(silent)),
                (
                    "firing_without_effect",
                    JsonValue::Int(firing_without_effect),
                ),
                ("near_misses", JsonValue::Int(exam.near_misses.len() as i64)),
                (
                    "unconfigured_runs",
                    JsonValue::Int(exam.unconfigured_runs.len() as i64),
                ),
                ("static_errors", JsonValue::Int(static_errors)),
                ("static_warnings", JsonValue::Int(static_warnings)),
            ]),
        ),
        ("hooks", JsonValue::List(hook_entries)),
        ("near_misses", JsonValue::List(exam.near_misses)),
        ("unconfigured_runs", JsonValue::List(exam.unconfigured_runs)),
        ("static_findings", JsonValue::List(findings_json)),
    ]))
}

/// Build an upward-compatible evidence document per obligation V2-6.
/// Produces byte-for-byte identical hookdoctor-evidence/1 when every
/// hook is command, every config_layer is single, and static_findings
/// is empty, and emits hookdoctor-evidence/2 otherwise.
pub fn build_evidence_v2(
    hooks: &[HookEntryV2],
    records: &[TraceRecordV2],
    session_sources: &[String],
    window_start: Option<&str>,
    window_end: Option<&str>,
    static_findings: &[StaticFinding],
) -> Result<JsonValue, HookdoctorError> {
    if is_v1_compatible(hooks, static_findings) {
        if is_v1_pure_domain(hooks, records) {
            let v1_hooks = to_v1_hooks(hooks);
            let v1_records = to_v1_records(records);
            return build_evidence(&v1_hooks, &v1_records, window_start, window_end);
        }
        let exam = examine_hooks_v2(
            hooks,
            records,
            window_start,
            window_end,
            &[],
            static_findings,
        )?;
        return Ok(build_v1_evidence_from_exam(&exam));
    }

    let exam = examine_hooks_v2(
        hooks,
        records,
        window_start,
        window_end,
        session_sources,
        static_findings,
    )?;
    let verdicts: Vec<JsonValue> = exam
        .verdicts
        .iter()
        .map(|verdict| {
            let matcher = verdict.hook.matcher.clone().unwrap_or_default();
            let effects = EffectCountsV2 {
                denial: verdict.denial,
                modification: verdict.modification,
                consumed_output: verdict.consumed_output,
            };
            JsonValue::object(vec![
                ("event", JsonValue::text(verdict.hook.event.clone())),
                ("matcher", JsonValue::text(matcher)),
                (
                    "hook_type",
                    JsonValue::text(verdict.hook.hook_type.as_str()),
                ),
                ("command", JsonValue::optional_text(&verdict.hook.command)),
                ("target", JsonValue::text(verdict.hook.target.clone())),
                ("class", JsonValue::text(verdict.outcome.as_str())),
                ("matched", JsonValue::Int(verdict.matched_calls)),
                ("ran", JsonValue::Int(verdict.ran_count)),
                ("effects", effects.as_value()),
                (
                    "first_ran_at",
                    JsonValue::optional_text(&verdict.first_ran_at),
                ),
                (
                    "last_ran_at",
                    JsonValue::optional_text(&verdict.last_ran_at),
                ),
            ])
        })
        .collect();
    let findings_json: Vec<JsonValue> = exam
        .static_findings
        .iter()
        .map(StaticFinding::as_json)
        .collect();

    Ok(JsonValue::object(vec![
        ("format", JsonValue::text(EVIDENCE_FORMAT_V2)),
        (
            "window",
            JsonValue::object(vec![
                (
                    "start",
                    JsonValue::optional_text(&window_start.map(str::to_string)),
                ),
                (
                    "end",
                    JsonValue::optional_text(&window_end.map(str::to_string)),
                ),
            ]),
        ),
        (
            "session_sources",
            JsonValue::List(
                session_sources
                    .iter()
                    .map(|source| JsonValue::text(source.clone()))
                    .collect(),
            ),
        ),
        ("verdicts", JsonValue::List(verdicts)),
        ("unconfigured", JsonValue::List(exam.unconfigured_runs)),
        ("static_findings", JsonValue::List(findings_json)),
    ]))
}

fn md_fstring(value: Option<&JsonValue>) -> String {
    match value {
        None | Some(JsonValue::Null) => "None".to_string(),
        Some(JsonValue::Text(text)) => text.clone(),
        Some(JsonValue::Bool(flag)) => {
            if *flag {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        Some(JsonValue::Int(integer)) => integer.to_string(),
        Some(JsonValue::BigInt(text)) => text.clone(),
        Some(JsonValue::Float(number)) => crate::render::markdown_float_text(*number),
        Some(other) => crate::render::render_json(other),
    }
}

fn md_int(value: Option<&JsonValue>) -> i64 {
    match value {
        Some(JsonValue::Int(integer)) => *integer,
        _ => 0,
    }
}

fn md_effects_line(effects: Option<&JsonValue>) -> String {
    format!(
        "denial {}, modification {}, consumed output {}",
        md_int(effects.and_then(|value| value.get("denial"))),
        md_int(effects.and_then(|value| value.get("modification"))),
        md_int(effects.and_then(|value| value.get("consumed_output"))),
    )
}

/// Render a hookdoctor-report/1 or hookdoctor-report/2 document as
/// Markdown per obligation V2-6. Delegates directly to v1
/// render_markdown when the document carries hookdoctor-report/1.
pub fn render_markdown_v2(report: &JsonValue) -> String {
    if report.get("format") == Some(&JsonValue::Text(REPORT_FORMAT.to_string())) {
        return render_markdown(report);
    }

    let mut lines: Vec<String> = Vec::new();
    lines.push("# hookdoctor examination".to_string());
    lines.push(String::new());
    lines.push(format!("Format {}", md_fstring(report.get("format"))));
    let window = report.get("window");
    lines.push(format!(
        "Window start {} end {}",
        md_fstring(window.and_then(|value| value.get("start"))),
        md_fstring(window.and_then(|value| value.get("end"))),
    ));
    let summary = report.get("summary");
    lines.push(format!(
        "Summary total {}, firing {}, silent {}, firing-without-effect {}, static errors {}, static warnings {}",
        md_int(summary.and_then(|value| value.get("total_hooks"))),
        md_int(summary.and_then(|value| value.get("firing"))),
        md_int(summary.and_then(|value| value.get("silent"))),
        md_int(summary.and_then(|value| value.get("firing_without_effect"))),
        md_int(summary.and_then(|value| value.get("static_errors"))),
        md_int(summary.and_then(|value| value.get("static_warnings"))),
    ));
    lines.push(String::new());
    lines.push("## Hooks".to_string());
    lines.push(String::new());

    let hooks = match report.get("hooks") {
        Some(JsonValue::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    if hooks.is_empty() {
        lines.push("No hooks are configured.".to_string());
        lines.push(String::new());
    }
    for entry in &hooks {
        let hook_type = entry
            .get("hook_type")
            .and_then(JsonValue::as_text)
            .unwrap_or("command");
        if hook_type == "command" {
            let cmd = match entry.get("command") {
                Some(JsonValue::Text(text)) => text.clone(),
                _ => md_fstring(entry.get("target")),
            };
            lines.push(format!("### {cmd}"));
        } else {
            lines.push(format!(
                "### [{hook_type}] {}",
                md_fstring(entry.get("target"))
            ));
        }
        lines.push(String::new());
        lines.push(format!("Identifier {}", md_fstring(entry.get("id"))));
        lines.push(format!("Event {}", md_fstring(entry.get("event"))));
        lines.push(format!("Matcher {}", md_fstring(entry.get("matcher"))));
        lines.push(format!("Type {hook_type}"));
        lines.push(format!("Layer {}", md_fstring(entry.get("config_layer"))));
        lines.push(format!("Class {}", md_fstring(entry.get("class"))));
        lines.push(format!("Matched {}", md_int(entry.get("matched_calls"))));
        lines.push(format!("Ran {}", md_int(entry.get("ran_count"))));
        lines.push(format!(
            "Missing runs {}",
            md_int(entry.get("missing_runs"))
        ));
        lines.push(format!("Effects {}", md_effects_line(entry.get("effects"))));
        lines.push(String::new());
    }

    lines.push("## Near misses".to_string());
    lines.push(String::new());
    let near_misses = match report.get("near_misses") {
        Some(JsonValue::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    if near_misses.is_empty() {
        lines.push("None.".to_string());
        lines.push(String::new());
    }
    for miss in &near_misses {
        lines.push(format!(
            "- Hook {} missed a {} subject at {} in {} on line {}. {}.",
            md_fstring(miss.get("hook_id")),
            md_fstring(miss.get("event")),
            md_fstring(miss.get("timestamp")),
            md_fstring(miss.get("source")),
            md_int(miss.get("line")),
            md_fstring(miss.get("detail")),
        ));
    }
    if !near_misses.is_empty() {
        lines.push(String::new());
    }

    let unconfigured = match report.get("unconfigured_runs") {
        Some(JsonValue::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    if !unconfigured.is_empty() {
        lines.push("## Unconfigured runs".to_string());
        lines.push(String::new());
        for run in &unconfigured {
            let identity = match run.get("command") {
                Some(JsonValue::Text(command)) if !command.is_empty() => command.clone(),
                _ => md_fstring(run.get("name")),
            };
            lines.push(format!(
                "- {} ran at {} in {} on line {}.",
                identity,
                md_fstring(run.get("event")),
                md_fstring(run.get("source")),
                md_int(run.get("line")),
            ));
        }
        lines.push(String::new());
    }

    let static_findings = match report.get("static_findings") {
        Some(JsonValue::List(items)) => items.clone(),
        _ => Vec::new(),
    };
    if !static_findings.is_empty() {
        lines.push("## Static findings".to_string());
        lines.push(String::new());
        for finding in &static_findings {
            lines.push(format!(
                "- [{}] {} {}",
                md_fstring(finding.get("severity")),
                md_fstring(finding.get("code")),
                md_fstring(finding.get("message")),
            ));
        }
        lines.push(String::new());
    }

    let mut text = lines.join("\n");
    while text.ends_with('\n') {
        text.pop();
    }
    text.push('\n');
    text
}

fn has_duplicate_keys(root: &JsonValue) -> bool {
    let mut stack: Vec<&JsonValue> = vec![root];
    while let Some(current) = stack.pop() {
        match current {
            JsonValue::List(items) => {
                for item in items {
                    stack.push(item);
                }
            }
            JsonValue::Object(pairs) => {
                let mut seen: HashSet<&str> = HashSet::with_capacity(pairs.len());
                for (key, value) in pairs {
                    if !seen.insert(key.as_str()) {
                        return true;
                    }
                    stack.push(value);
                }
            }
            _ => {}
        }
    }
    false
}

/// Rebuild the expected v2 or v1-compatible report and refuse any
/// supplied report that differs in any field per obligation V2-7.
#[allow(clippy::too_many_arguments)]
pub fn validate_report_v2(
    report: &JsonValue,
    hooks: &[HookEntryV2],
    records: &[TraceRecordV2],
    config_source: &str,
    session_sources: &[String],
    window_start: Option<&str>,
    window_end: Option<&str>,
    static_findings: &[StaticFinding],
) -> Result<bool, ReportValidationError> {
    let expected = build_report_v2(
        hooks,
        records,
        config_source,
        session_sources,
        window_start,
        window_end,
        static_findings,
    )
    .map_err(|error| ReportValidationError::new(error.message().to_string()))?;
    if has_duplicate_keys(report) || *report != expected {
        return Err(ReportValidationError::new(
            "the report disagrees with the examination",
        ));
    }
    Ok(true)
}

/// Rebuild the expected v2 or v1-compatible evidence document and
/// refuse any supplied document that differs in any field per
/// obligation V2-7.
pub fn validate_evidence_v2(
    evidence: &JsonValue,
    hooks: &[HookEntryV2],
    records: &[TraceRecordV2],
    session_sources: &[String],
    window_start: Option<&str>,
    window_end: Option<&str>,
    static_findings: &[StaticFinding],
) -> Result<bool, ReportValidationError> {
    let expected = build_evidence_v2(
        hooks,
        records,
        session_sources,
        window_start,
        window_end,
        static_findings,
    )
    .map_err(|error| ReportValidationError::new(error.message().to_string()))?;
    if has_duplicate_keys(evidence) || *evidence != expected {
        return Err(ReportValidationError::new(
            "the evidence document disagrees with the examination",
        ));
    }
    Ok(true)
}

/// Rebuild the expected v2 or v1-compatible Markdown rendering and
/// refuse any supplied bytes that disagree per obligation V2-7.
#[allow(clippy::too_many_arguments)]
pub fn validate_markdown_v2(
    supplied: &[u8],
    hooks: &[HookEntryV2],
    records: &[TraceRecordV2],
    config_source: &str,
    session_sources: &[String],
    window_start: Option<&str>,
    window_end: Option<&str>,
    static_findings: &[StaticFinding],
) -> Result<bool, ReportValidationError> {
    let expected = build_report_v2(
        hooks,
        records,
        config_source,
        session_sources,
        window_start,
        window_end,
        static_findings,
    )
    .map_err(|error| ReportValidationError::new(error.message().to_string()))?;
    let rendered = render_markdown_v2(&expected);
    if supplied != rendered.as_bytes() {
        return Err(ReportValidationError::new(
            "the markdown report disagrees with the examination",
        ));
    }
    Ok(true)
}
