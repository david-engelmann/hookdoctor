//! Integration tests for the workspace codepoint_scan binary (CS-1).

use std::path::{Path, PathBuf};
use std::process::Command;

struct ScratchDir(PathBuf);

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fresh_dir(label: &str) -> (ScratchDir, PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "hookdoctor-codepoint-scan-{}-{label}",
        std::process::id()
    ));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("stale scratch dir clears");
    }
    std::fs::create_dir_all(&dir).expect("scratch dir creates");
    (ScratchDir(dir.clone()), dir)
}

fn run_scan(args: &[&Path]) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_codepoint_scan"));
    for arg in args {
        cmd.arg(arg);
    }
    cmd.output().expect("codepoint_scan executes")
}

#[test]
fn test_codepoint_scan_accepts_clean_utf8_tree_and_refuses_em_and_en_dashes() {
    // Clean UTF-8 tree (including excluded target/, .git/, and binary .png files) passes with exit 0.
    let (_guard, clean) = fresh_dir("clean");
    std::fs::write(clean.join("ok.md"), "Clean ASCII and UTF-8 cafe\u{00e9}.\n")
        .expect("clean file writes");
    std::fs::create_dir_all(clean.join("target")).expect("target dir creates");
    std::fs::write(clean.join("target/ignored.txt"), "ignored \u{2014} dash\n")
        .expect("ignored target file writes");
    std::fs::create_dir_all(clean.join(".git")).expect(".git dir creates");
    std::fs::write(clean.join(".git/HEAD"), "ref \u{2014} and \u{2013}\n")
        .expect("ignored .git file writes");
    let mut binary_bytes = b"\x89PNG\r\n\x1a\n\xff".to_vec();
    binary_bytes.extend_from_slice("dash \u{2014} \u{2013}".as_bytes());
    std::fs::write(clean.join("diagram.png"), binary_bytes).expect("binary png writes");
    let out = run_scan(&[&clean]);
    assert_eq!(out.status.code(), Some(0));
    let stdout = String::from_utf8(out.stdout).expect("stdout is UTF-8");
    assert!(stdout.contains("em dash U+2014 count 0"));
    assert!(stdout.contains("en dash U+2013 count 0"));

    // Tree with an em dash exits 1 and reports the count.
    let (_guard, em_dir) = fresh_dir("em");
    std::fs::write(em_dir.join("bad.md"), "alpha \u{2014} beta\n").expect("em file writes");
    let out = run_scan(&[&em_dir]);
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8(out.stdout).expect("stdout is UTF-8");
    assert!(stdout.contains("em dash U+2014 count 1"));
    assert!(stdout.contains("en dash U+2013 count 0"));

    // Tree with an en dash exits 1 and reports the count.
    let (_guard, en_dir) = fresh_dir("en");
    std::fs::write(en_dir.join("bad.md"), "alpha \u{2013} beta\n").expect("en file writes");
    let out = run_scan(&[&en_dir]);
    assert_eq!(out.status.code(), Some(1));
    let stdout = String::from_utf8(out.stdout).expect("stdout is UTF-8");
    assert!(stdout.contains("em dash U+2014 count 0"));
    assert!(stdout.contains("en dash U+2013 count 1"));

    // Tree with non-UTF-8 text file exits 2 with a scan error.
    let (_guard, invalid_dir) = fresh_dir("invalid-utf8");
    std::fs::write(invalid_dir.join("raw.txt"), [0x66_u8, 0xff, 0x0a])
        .expect("raw byte file writes");
    let out = run_scan(&[&invalid_dir]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).expect("stderr is UTF-8");
    assert!(stderr.contains("scan error"));

    // Nonexistent scan root exits 2 with a scan error.
    let missing = clean.join("does-not-exist");
    let out = run_scan(&[&missing]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).expect("stderr is UTF-8");
    assert!(stderr.contains("scan error"));

    // Extra CLI arguments exit 2 with a scan error.
    let out = run_scan(&[&clean, &em_dir]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8(out.stderr).expect("stderr is UTF-8");
    assert!(stderr.contains("scan error"));
}
