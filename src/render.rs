//! Deterministic JSON rendering, byte for byte the Python rendering.
//!
//! Keys are sorted, indentation is two spaces, every character
//! outside the printable ASCII range is escaped, and the document
//! ends with exactly one trailing newline.

use crate::jsonvalue::JsonValue;

fn escape_string(text: &str, out: &mut String) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            ch if ('\u{0020}'..='\u{007E}').contains(&ch) => out.push(ch),
            ch => {
                let code = ch as u32;
                if code <= 0xFFFF {
                    out.push_str(&format!("\\u{code:04x}"));
                } else {
                    let shifted = code - 0x1_0000;
                    let high = 0xD800 + (shifted >> 10);
                    let low = 0xDC00 + (shifted & 0x3FF);
                    out.push_str(&format!("\\u{high:04x}\\u{low:04x}"));
                }
            }
        }
    }
    out.push('"');
}

/// Spell a float the way the Python JSON encoder spells it.
///
/// The shortest digit string that round trips is read off the Rust
/// scientific spelling, then laid out under the Python rule, fixed
/// notation for a leading digit exponent in the range -4 to 15 and
/// scientific notation outside it.
pub fn json_float_text(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value < 0.0 {
            "-Infinity".to_string()
        } else {
            "Infinity".to_string()
        };
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let magnitude = value.abs();
    if magnitude == 0.0 {
        return format!("{sign}0.0");
    }
    let scientific = format!("{magnitude:e}");
    let (mantissa, exponent_text) = scientific
        .split_once('e')
        .expect("scientific spelling always carries an exponent");
    let exponent: i32 = exponent_text
        .parse()
        .expect("scientific exponent always parses");
    let digits: String = mantissa.chars().filter(|ch| *ch != '.').collect();
    if (-4..16).contains(&exponent) {
        // Fixed notation. The point stands after exponent + 1 digits.
        let point = exponent + 1;
        let body = if point <= 0 {
            let mut text = String::from("0.");
            text.push_str(&"0".repeat((-point) as usize));
            text.push_str(&digits);
            text
        } else if (point as usize) >= digits.len() {
            let mut text = digits.clone();
            text.push_str(&"0".repeat(point as usize - digits.len()));
            text.push_str(".0");
            text
        } else {
            let mut text = String::from(&digits[..point as usize]);
            text.push('.');
            text.push_str(&digits[point as usize..]);
            text
        };
        format!("{sign}{body}")
    } else {
        let mut mantissa_text = String::from(&digits[..1]);
        if digits.len() > 1 {
            mantissa_text.push('.');
            mantissa_text.push_str(&digits[1..]);
        }
        let exponent_sign = if exponent < 0 { "-" } else { "+" };
        format!("{sign}{mantissa_text}e{exponent_sign}{:02}", exponent.abs())
    }
}

/// Spell a float the way a Python f-string spells it.
///
/// The two spellings agree on every finite value, so a finite
/// value stands exactly as the JSON encoder spelling lays it
/// out, and the three non-finite values take the lowercase
/// words of the f-string.
pub fn markdown_float_text(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value < 0.0 {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    json_float_text(value)
}

fn write_indent(indent: usize, out: &mut String) {
    const SPACES: &str = "                                                                ";
    let mut remaining = indent * 2;
    while remaining >= SPACES.len() {
        out.push_str(SPACES);
        remaining -= SPACES.len();
    }
    if remaining > 0 {
        out.push_str(&SPACES[..remaining]);
    }
}

enum RenderStep<'a> {
    Value(&'a JsonValue, usize),
    Text(&'static str),
    Indent(usize),
    KeyPrefix(&'a str, usize),
}

fn write_value(root: &JsonValue, indent: usize, out: &mut String) {
    let mut stack = vec![RenderStep::Value(root, indent)];
    while let Some(step) = stack.pop() {
        match step {
            RenderStep::Text(text) => out.push_str(text),
            RenderStep::Indent(level) => write_indent(level, out),
            RenderStep::KeyPrefix(key, level) => {
                write_indent(level, out);
                escape_string(key, out);
                out.push_str(": ");
            }
            RenderStep::Value(value, level) => match value {
                JsonValue::Null => out.push_str("null"),
                JsonValue::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
                JsonValue::Int(integer) => out.push_str(&integer.to_string()),
                JsonValue::BigInt(text) => out.push_str(text),
                JsonValue::Float(number) => out.push_str(&json_float_text(*number)),
                JsonValue::Text(text) => escape_string(text, out),
                JsonValue::List(items) => {
                    if items.is_empty() {
                        out.push_str("[]");
                        continue;
                    }
                    out.push_str("[\n");
                    stack.push(RenderStep::Text("]"));
                    stack.push(RenderStep::Indent(level));
                    for (index, item) in items.iter().enumerate().rev() {
                        stack.push(RenderStep::Text("\n"));
                        if index + 1 < items.len() {
                            stack.push(RenderStep::Text(","));
                        }
                        stack.push(RenderStep::Value(item, level + 1));
                        stack.push(RenderStep::Indent(level + 1));
                    }
                }
                JsonValue::Object(pairs) => {
                    if pairs.is_empty() {
                        out.push_str("{}");
                        continue;
                    }
                    let mut sorted: Vec<&(String, JsonValue)> = pairs.iter().collect();
                    sorted.sort_by(|a, b| a.0.cmp(&b.0));
                    out.push_str("{\n");
                    stack.push(RenderStep::Text("}"));
                    stack.push(RenderStep::Indent(level));
                    for (index, (key, item)) in sorted.iter().enumerate().rev() {
                        stack.push(RenderStep::Text("\n"));
                        if index + 1 < sorted.len() {
                            stack.push(RenderStep::Text(","));
                        }
                        stack.push(RenderStep::Value(item, level + 1));
                        stack.push(RenderStep::KeyPrefix(key.as_str(), level + 1));
                    }
                }
            },
        }
    }
}

/// Render a document exactly as the Python `render_json` renders it.
pub fn render_json(document: &JsonValue) -> String {
    let mut out = String::new();
    write_value(document, 0, &mut out);
    out.push('\n');
    out
}
