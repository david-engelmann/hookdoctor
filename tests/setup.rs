//! The seed pins of obligation PORT2-5, re-expressing the
//! landed Python setup pins as Rust tests over the tree itself.
//! The count sentence stands alone in its own test here, so the
//! closure moves the README line and this pin in one commit, and
//! the gate sentence is asserted at its new wording, the annex
//! moving in the same commit as this suite.

fn read(rel: &str) -> String {
    let path = format!("{}/{}", env!("CARGO_MANIFEST_DIR"), rel);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("{rel} reads: {err}"))
}

#[test]
fn test_seed_files_present() {
    let readme = read("README.md");
    assert!(readme.contains("# hookdoctor"));
    assert!(readme.contains("It examines the hooks configured in an agent harness"));
    assert!(readme.contains("## Licence"));
    let license = read("LICENSE");
    assert!(license.contains("MIT License"));
    let gitignore = read(".gitignore");
    assert!(gitignore.contains("__pycache__/"));
    assert!(gitignore.contains(".env"));
}

#[test]
fn test_readme_records_the_closed_round_count() {
    let readme = read("README.md");
    assert!(
        readme.contains("Closed rounds stand at 80 of 100"),
        "the README records the closed round count"
    );
}

#[test]
fn test_agents_template_and_annex() {
    let agents = read("AGENTS.md");
    assert!(agents.starts_with("# AGENTS.md"));
    assert!(agents.contains("39 repo storefront perfection program"));
    let marker = "<!-- repo annex below this line -->";
    assert_eq!(agents.matches(marker).count(), 1);
    let annex = agents.split(marker).nth(1).expect("the annex stands");
    assert!(annex.contains("Hookdoctor audits the harness's hooks"));
    assert!(annex.contains("blindgate audits CI's checks"));
    assert!(annex.contains("ingested as local files with synthetic fixtures only"));
    assert!(annex.contains("no network in the tool or the tests"));
    assert!(annex.contains("no real session data may ever become a fixture"));
    assert!(annex.contains("The local gate is cargo test"));
    assert!(annex.contains("closed round count stands in the README and moves only at a closure"));
}

#[test]
fn test_workspace_carries_unpublished_codepoint_scan_with_zero_runtime_dependencies() {
    let root_manifest = read("Cargo.toml").replace("\r\n", "\n");
    assert!(root_manifest.contains("[workspace]"));
    assert!(root_manifest.contains("members = [\".\", \"crates/codepoint_scan\"]"));
    assert!(root_manifest.contains("default-members = [\".\", \"crates/codepoint_scan\"]"));
    assert!(root_manifest.contains("version = \"0.1.0\""));
    let deps_section = root_manifest
        .split("[dependencies]")
        .nth(1)
        .expect("root manifest carries dependencies section")
        .split("\n[")
        .next()
        .unwrap_or("");
    let runtime_deps: Vec<&str> = deps_section
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    assert!(
        runtime_deps.is_empty(),
        "root hookdoctor keeps zero runtime dependencies: {runtime_deps:?}"
    );

    let scanner_manifest = read("crates/codepoint_scan/Cargo.toml").replace("\r\n", "\n");
    assert!(scanner_manifest.contains("name = \"codepoint_scan\""));
    assert!(scanner_manifest.contains("publish = false"));
    assert!(scanner_manifest.contains("rust-version = \"1.87\""));
    assert!(
        !scanner_manifest.contains("[dependencies]"),
        "codepoint_scan carries zero external dependencies"
    );
}

#[test]
fn test_ci_workflow_hardens_permissions_and_runs_multi_os_and_msrv_gates() {
    let ci = read(".github/workflows/ci.yml").replace("\r\n", "\n");
    assert!(ci.contains("permissions:\n  contents: read"));
    let checkouts = ci.matches("actions/checkout@v4").count();
    assert!(
        checkouts >= 3,
        "workflow checks out in at least 3 jobs, found {checkouts}"
    );
    assert_eq!(
        ci.matches("persist-credentials: false").count(),
        checkouts,
        "every checkout step disables credential persistence"
    );

    let after_rust = ci
        .split("\n  rust:\n")
        .nth(1)
        .expect("workflow carries rust job");
    let (rust_job, after_xp) = after_rust
        .split_once("\n  cross-platform:\n")
        .expect("workflow carries cross-platform job");
    let (xp_job, msrv_job) = after_xp
        .split_once("\n  msrv:\n")
        .expect("workflow carries msrv job");

    assert!(rust_job.contains("runs-on: ubuntu-latest"));
    assert!(rust_job.contains("cargo fmt --all -- --check"));
    assert!(rust_job.contains("cargo clippy --workspace --all-targets -- -D warnings"));
    assert!(rust_job.contains("cargo test --workspace"));
    assert!(rust_job.contains("cargo run -p codepoint_scan"));

    assert!(xp_job.contains("macos-latest"));
    assert!(xp_job.contains("windows-latest"));
    assert!(xp_job.contains("cargo test --workspace"));
    assert!(xp_job.contains("cargo clippy --workspace --all-targets -- -D warnings"));

    assert!(msrv_job.contains("runs-on: ubuntu-latest"));
    assert!(msrv_job.contains("1.87.0"));
    assert!(msrv_job.contains("cargo test --workspace"));
}
