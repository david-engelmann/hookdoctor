//! The iterative heap-stack JSON pins of Slice HD-1 (IH-1 to IH-4).
//!
//! Every pin runs inside a spawned thread carrying a 512 KiB stack so
//! recursive parsing, rendering, or deallocation at depth 4000 would
//! overflow the call stack and abort, proving that all three execute
//! iteratively on the heap while preserving exact grammar, ordering,
//! duplicate-key refusal, and refusal bounds.

use hookdoctor::jsonvalue::{parse_json, parse_json_lenient, JsonValue, ParseFailure};
use hookdoctor::render::render_json;

const SMALL_STACK: usize = 512 * 1024;

fn on_small_stack<F>(name: &str, f: F)
where
    F: FnOnce() + Send + 'static,
{
    let handle = std::thread::Builder::new()
        .name(name.to_string())
        .stack_size(SMALL_STACK)
        .spawn(f)
        .expect("small-stack thread spawns");
    handle.join().expect("small-stack thread completes");
}

#[test]
fn test_four_thousand_nested_arrays_parse_and_render_on_a_small_stack() {
    on_small_stack("ih1-arrays", || {
        let input = format!("{}1{}", "[".repeat(4000), "]".repeat(4000));
        let strict = parse_json(&input).expect("depth 4000 nested arrays parse strictly");
        let lenient = parse_json_lenient(&input).expect("depth 4000 nested arrays parse leniently");
        let rendered_strict = render_json(&strict);
        let rendered_lenient = render_json(&lenient);
        assert_eq!(rendered_strict, rendered_lenient);
        assert!(rendered_strict.starts_with("[\n  [\n    [\n"));
        assert!(rendered_strict.ends_with("\n  ]\n]\n"));
        assert!(rendered_strict.contains("1\n"));
        let reparsed = parse_json(&rendered_strict).expect("rendered depth 4000 arrays reparse");
        let mut cursor = &reparsed;
        for _ in 0..4000 {
            let list = cursor.as_list().expect("each level stands as a list");
            assert_eq!(list.len(), 1);
            cursor = &list[0];
        }
        assert_eq!(cursor, &JsonValue::Int(1));
    });
}

#[test]
fn test_four_thousand_nested_objects_parse_and_render_on_a_small_stack() {
    on_small_stack("ih2-objects", || {
        let input = format!("{}42{}", "{\"k\":".repeat(4000), "}".repeat(4000));
        let strict = parse_json(&input).expect("depth 4000 nested objects parse strictly");
        let lenient =
            parse_json_lenient(&input).expect("depth 4000 nested objects parse leniently");
        let rendered_strict = render_json(&strict);
        let rendered_lenient = render_json(&lenient);
        assert_eq!(rendered_strict, rendered_lenient);
        assert!(rendered_strict.starts_with("{\n  \"k\": {\n    \"k\": {\n"));
        assert!(rendered_strict.ends_with("\n  }\n}\n"));
        assert!(rendered_strict.contains("\"k\": 42\n"));
        let reparsed = parse_json(&rendered_strict).expect("rendered depth 4000 objects reparse");
        let mut cursor = &reparsed;
        for _ in 0..4000 {
            cursor = cursor.get("k").expect("each level carries key k");
        }
        assert_eq!(cursor, &JsonValue::Int(42));
    });
}

#[test]
fn test_four_thousand_and_one_nested_arrays_and_objects_refuse_as_invalid_on_a_small_stack() {
    on_small_stack("ih3-refusal", || {
        let arrays = format!("{}{}", "[".repeat(4001), "]".repeat(4001));
        assert_eq!(parse_json(&arrays), Err(ParseFailure::Invalid));
        assert_eq!(parse_json_lenient(&arrays), Err(ParseFailure::Invalid));

        let objects = format!("{}{{}}{}", "{\"k\":".repeat(4000), "}".repeat(4000));
        assert_eq!(parse_json(&objects), Err(ParseFailure::Invalid));
        assert_eq!(parse_json_lenient(&objects), Err(ParseFailure::Invalid));
    });
}

#[test]
fn test_mixed_deep_nesting_preserves_escapes_numbers_order_and_duplicate_key_refusal_on_a_small_stack(
) {
    on_small_stack("ih4-mixed", || {
        // Build 3998 alternating array/object wrappers around a depth-3999 leaf object
        // carrying escapes, surrogate pairs, booleans, null, int, bigint, and float.
        let pairs = 1999;
        let mut open = String::new();
        let mut close = String::new();
        for _ in 0..pairs {
            open.push_str("[{\"n\":");
            close.push_str("}]");
        }
        let leaf = concat!(
            "{",
            "\"z_esc\":\"line\\n\\\"quote\\\"\\u00e9\\uD83D\\uDE00\",",
            "\"a_bools\":[true,false,null],",
            "\"m_nums\":[-7,999999999999999999999999999999,1.5]",
            "}"
        );
        let input = format!("{open}{leaf}{close}");
        let parsed = parse_json(&input).expect("mixed depth 3999 document parses");

        let mut cursor = &parsed;
        for _ in 0..pairs {
            let list = cursor.as_list().expect("outer alternating level is a list");
            cursor = list[0].get("n").expect("inner alternating level carries n");
        }
        let leaf_pairs = cursor.as_object().expect("leaf stands as an object");
        let keys: Vec<&str> = leaf_pairs.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(keys, vec!["z_esc", "a_bools", "m_nums"]);
        assert_eq!(
            cursor.get("z_esc"),
            Some(&JsonValue::Text(
                "line\n\"quote\"\u{e9}\u{1F600}".to_string()
            ))
        );
        assert_eq!(
            cursor.get("a_bools"),
            Some(&JsonValue::List(vec![
                JsonValue::Bool(true),
                JsonValue::Bool(false),
                JsonValue::Null,
            ]))
        );
        assert_eq!(
            cursor.get("m_nums"),
            Some(&JsonValue::List(vec![
                JsonValue::Int(-7),
                JsonValue::BigInt("999999999999999999999999999999".to_string()),
                JsonValue::Float(1.5),
            ]))
        );

        let rendered = render_json(&parsed);
        let a_pos = rendered.find("\"a_bools\":").expect("a_bools renders");
        let m_pos = rendered.find("\"m_nums\":").expect("m_nums renders");
        let z_pos = rendered.find("\"z_esc\":").expect("z_esc renders");
        assert!(
            a_pos < m_pos && m_pos < z_pos,
            "render_json sorts leaf object keys"
        );
        assert!(rendered.contains("\\u00e9\\ud83d\\ude00"));

        // Duplicate key refusal at depth 3999 (3999 enclosing lists + duplicated object),
        // verifying that the first repeated key in written order ("b", not "a") is named.
        let dup_input = format!(
            "{}{{\"a\":1,\"b\":2,\"b\":3,\"a\":4}}{}",
            "[".repeat(3999),
            "]".repeat(3999)
        );
        assert_eq!(
            parse_json(&dup_input),
            Err(ParseFailure::DuplicateKey("b".to_string()))
        );
        let lenient_dup =
            parse_json_lenient(&dup_input).expect("lenient mode samples duplicate at depth 3999");
        let mut dup_cursor = &lenient_dup;
        for _ in 0..3999 {
            dup_cursor = &dup_cursor.as_list().expect("enclosing list stands")[0];
        }
        assert_eq!(
            dup_cursor.as_object(),
            Some(&vec![
                ("a".to_string(), JsonValue::Int(4)),
                ("b".to_string(), JsonValue::Int(3)),
            ])
        );
    });
}
