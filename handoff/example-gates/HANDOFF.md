# Example gates handoff (lane P2)

PR 2585 merged (b0aedbc4): builders, filing and registry are in novo-examples, no novo-app dependency. Follow-ups are one PR each from main: baseline ratchet (this file's PR), simulation gate, screenshot gate, then the cabinet gate (P3, PR 2584) through `gates::run_with`. Code: `crates/novo-examples/src/gates/` (mod, measure, inventory, golden, report, render, scenario), `crates/novo-app/src/app/example_registry.rs`, `crates/novo-cli/src/commands/example.rs`, tests `crates/novo-examples/tests/gates.rs`. novo-examples now depends on engine crates (checks, layout, parts, pdf, plc, reports, sim, symbols, thermal, wiring) and novo-cli depends on novo-app (headless use of the builders).

Run: `CARGO_TARGET_DIR=/tmp/ct cargo build -p novo-cli` (about 8 min cold), then `/tmp/ct/debug/kopercad-cli example scorecard --repo . -o /tmp/s.md` (22 s).

Interfaces: P3 uses `gates::Report` and `run_with(spec, roots, &[(Gate::Cabinet, f)])`. Status words: done, partial, missing, n/a. A gate passes when done or n/a. `verify` exits 1 unless `--report`.
Traps: templates build with a fixed issue date (2026-01-01); goldens normalise CRLF; G-visual is at best partial (evidence is on the mount, not measurable statically); the roller-door README is still missing so G-docs is partial.
Contact: coordinator relays; P1 and P3 threads in parallel.

Baseline: `examples/baseline.txt`; update with `kopercad-cli example baseline --update` when cells improve.
