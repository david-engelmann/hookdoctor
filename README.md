# hookdoctor

It examines the hooks configured in an agent harness and reports which fire, which stay silent, and which fire without effect, with the examination shown.

## What this is

Hook tooling logs that a hook fired and checks that it is installed, and never joins a denial to an outcome, so a hook that has never fired and a hook that blocks a disaster weekly receive the same audit verdict. Hookdoctor diffs configured matchers against execution traces from session files and classifies each hook as firing, silent, or firing without effect. Near misses are reported separately, so a rare fire alarm is not mistaken for a corpse. One limit of the evidence stands in the open. An outcome text that names a denial and names no party credits every hook matching the call with that denial, because the text cannot say which hook spoke, and an operating system permission error standing in an outcome text reads exactly the same way, while a text that negates its denial credits none and a text that attributes its denial to a named party the configuration does not hold credits none. Its verdicts join the ledger as evidence, the same as every other check's. The boundary with its sibling is one sentence. Hookdoctor audits the harness's hooks, blindgate audits CI's checks.

## Run it

From a fresh clone, one command examines the bundled synthetic settings and session file and writes the JSON and markdown reports. The run needs a Rust toolchain with the C linker it builds with, and no other crate, because hookdoctor depends on none. The grep prints each hook and its class, and the cmp confirms both reports match the committed examples byte for byte.

```
git clone https://github.com/david-engelmann/hookdoctor.git
cd hookdoctor
cargo run -q --bin hookdoctor -- --config examples/synthetic-settings.json --session examples/synthetic-session.jsonl --output target/report.json --report target/report.md
grep -E '^(### |Class )' target/report.md
cmp target/report.json examples/hookdoctor-report.json && cmp target/report.md examples/hookdoctor-report.md && echo "both reports match the committed examples"
```

```
### guard-bash.sh
Class firing
### lint-edit.py
Class firing-without-effect
### audit-all.sh
Class firing
### log-bash.sh
Class firing-without-effect
### note-prompt.sh
Class firing-without-effect
### wrap-up.sh
Class firing-without-effect
both reports match the committed examples
```

The output is the same on every run. Add --evidence PATH to the same command to also write the hookdoctor-evidence/1 document. To verify a standing document instead, drop --output, --report, and any --evidence, and name exactly one of --check-report, --check-markdown, or --check-evidence. A document that agrees exits 0 and prints nothing.

## Scope and boundaries

| hookdoctor does | hookdoctor does not |
| --- | --- |
| Read a local Claude Code hooks settings document and local session JSONL files | Read anything over a network |
| Classify every configured hook as firing, silent, or firing without effect | Run, install, or edit any hook |
| Report near misses for silent hooks, so a rare fire alarm is not mistaken for a corpse | Say which of several matching hooks spoke when a denial names no party |
| Write deterministic JSON and markdown reports, and an evidence document on request | Audit the checks a CI gate runs, which is the blindgate question |
| Verify a standing report or evidence document against a fresh examination | Ship or accept real session data as a fixture |

## Related repos

- [blindgate](https://github.com/david-engelmann/blindgate) traces what a CI gate actually opened while it ran and diffs that against the surface the gate claims to certify.

## Docs

- [CONTRACT.md](CONTRACT.md) states every obligation the tool holds.
- [examples/](examples) holds the synthetic settings and session fixtures and the two reports the run above reproduces.
- [crates/codepoint_scan](crates/codepoint_scan) is the workspace scanner CI runs with cargo run -p codepoint_scan to keep em and en dashes out of tracked text.
- [AGENTS.md](AGENTS.md) is the operating discipline for work on this repo.

## Status

- Round 5 lands slice 4, publishing the evidence format hookdoctor-evidence/1, one verdict per configured hook carrying the event and the matcher and the command and the class word a ledger joins on, written beside the two reports when the evidence flag stands and validated by a rebuild that refuses a document differing in any field
- Round 4 lands slice 3, resolving a hook run record that names no event against the configuration so the record stands as a subject of the one event its hooks subscribe to, and an eventless record carrying replacement input now classifies its hook as firing
- Round 3 lands the closing slice of the Rust port, carrying the command line whole into the binary and retiring the Python package and suite, proven by a recorded black box battery of 45 invocations beside the standing recordings, so the tree stands Rust whole on both surfaces
- Closed rounds stand at 80 of 100
- Round 2 is built on a local branch and awaits its reviews, carrying the duplicate JSON key refusal in every JSON document the tool accepts and the first Rust port slice with the examination carried end to end in the crate and proven by 305 recorded conformance cases against the landed Python
- Slice 2 is built and proven on synthetic targets only
- Slice 2 ingests a local Claude Code hooks settings document and local session JSONL files and builds dated trace records for tool calls and outcomes and prompts and hook runs and stop summaries
- Slice 2 classifies every configured hook as firing or silent or firing without effect under a stated effect definition covering denials and modifications and consumed output, and it reports near misses for silent hooks under three stated edits so a rare fire alarm is not mistaken for a corpse
- Slice 2 publishes the examination format hookdoctor-report/1 and writes a deterministic JSON report and markdown report through the command line, with each class word stated so a verdict can join the ledger as evidence in a later slice
- Slice 2 is the Round 1 work increment and is built on a local branch, and the round closes only after audit and two-axis review and red team and owner approval
- Seeded in October 2026. Part of the impatient programming portfolio, in the Gate Truth arc

## Licence

MIT. See LICENSE.
