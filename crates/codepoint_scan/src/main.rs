//! Scan text files for em dash and en dash codepoints.
//!
//! A std-only Rust codepoint scanner for the hookdoctor workspace.
//! It counts U+2014 (em dash) and U+2013 (en dash) in every text file
//! under the scan root and exits 1 when either count is nonzero.
//! Directories excluded below the scan root include build and VCS
//! outputs such as `.git` and `target`, and known binary suffixes are
//! skipped. Non-UTF-8 files, missing scan roots, unreadable paths,
//! extra arguments, or stream write failures exit with code 2.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

const EM_DASH: char = '\u{2014}';
const EN_DASH: char = '\u{2013}';
const BINARY_SUFFIXES: [&str; 13] = [
    "png", "jpg", "jpeg", "gif", "ico", "webp", "pdf", "zip", "gz", "tar", "whl", "so", "dylib",
];
const EXCLUDED_DIRS: [&str; 9] = [
    ".git",
    "__pycache__",
    ".pytest_cache",
    ".venv",
    "venv",
    "node_modules",
    "build",
    "dist",
    "target",
];

struct ScanError(String);

fn has_binary_suffix(path: &Path) -> bool {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some(ext) => BINARY_SUFFIXES.contains(&ext.to_lowercase().as_str()),
        None => false,
    }
}

fn collect(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), ScanError> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    let entries = std::fs::read_dir(root)
        .map_err(|err| ScanError(format!("cannot read {}, {err}", root.display())))?;
    for entry in entries {
        let entry =
            entry.map_err(|err| ScanError(format!("cannot read {}, {err}", root.display())))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|err| ScanError(format!("cannot read {}, {err}", path.display())))?;
        if file_type.is_dir() {
            dirs.push(path);
        } else if !file_type.is_symlink() || !path.is_dir() {
            files.push(path);
        }
    }
    dirs.sort();
    files.sort();
    for file in files {
        if !has_binary_suffix(&file) {
            out.push(file);
        }
    }
    for dir in dirs {
        let name = dir
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !EXCLUDED_DIRS.contains(&name.as_str()) {
            collect(&dir, out)?;
        }
    }
    Ok(())
}

fn scan(root: &Path) -> Result<(usize, usize), ScanError> {
    let mut files = Vec::new();
    collect(root, &mut files)?;
    let mut em_count = 0;
    let mut en_count = 0;
    for path in &files {
        let bytes = std::fs::read(path)
            .map_err(|err| ScanError(format!("cannot read {}, {err}", path.display())))?;
        let text = std::str::from_utf8(&bytes).map_err(|err| {
            ScanError(format!("cannot decode {} as UTF-8, {err}", path.display()))
        })?;
        let file_em = text.matches(EM_DASH).count();
        let file_en = text.matches(EN_DASH).count();
        if file_em > 0 || file_en > 0 {
            out_line(format_args!(
                "{}: em dash {file_em}, en dash {file_en}",
                path.display()
            ));
        }
        em_count += file_em;
        en_count += file_en;
    }
    Ok((em_count, en_count))
}

fn out_line(args: std::fmt::Arguments) {
    use std::io::Write;
    let stdout = std::io::stdout();
    let mut lock = stdout.lock();
    if writeln!(lock, "{args}").is_err() {
        std::process::exit(2);
    }
}

fn err_line(args: std::fmt::Arguments) {
    use std::io::Write;
    let stderr = std::io::stderr();
    let mut lock = stderr.lock();
    if writeln!(lock, "{args}").is_err() {
        std::process::exit(2);
    }
}

fn main() -> ExitCode {
    if std::env::args_os().nth(2).is_some() {
        err_line(format_args!(
            "scan error, the scan takes at most one argument, the scan root"
        ));
        return ExitCode::from(2);
    }
    let root = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    match scan(&root) {
        Ok((em_count, en_count)) => {
            out_line(format_args!("em dash U+2014 count {em_count}"));
            out_line(format_args!("en dash U+2013 count {en_count}"));
            if em_count > 0 || en_count > 0 {
                ExitCode::from(1)
            } else {
                ExitCode::from(0)
            }
        }
        Err(ScanError(message)) => {
            err_line(format_args!("scan error, {message}"));
            ExitCode::from(2)
        }
    }
}
