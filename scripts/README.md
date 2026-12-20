# scripts/

One index of every script here. Bash scripts run on Linux, macOS and Windows with Git for Windows;
`.ps1` scripts are for a standard Windows user (no admin rights, nothing outside the user's profile,
`HKCU` only). Run any of them from the repository root. A script's first comment lines are its
manual: `head -20 scripts/<name>`.

## Restructure gates (`gate.sh`, `gates/`)

The safety net for "no behaviour change" PRs (`handoff/codebase-map/RESTRUCTURE-PLAN.md`
section 1, how to read the output in `docs/testing/restructure-gates.md`). One script per gate;
`scripts/gate.sh gN` is the same thing with a short name.

| Gate | Script | What it proves |
| --- | --- | --- |
| G1 | `gates/g1-build-lint.sh` | fmt, clippy `-D warnings`, third-party notices, headless `novo-editor` checks: the CI `lint` job |
| G2 | `gates/g2-tests.sh` | tests of the changed crates and their dependants, with a pass, fail and ignored count to compare before and after |
| G3 | `gates/g3-public-items.sh` | the list of `pub` items is unchanged (runs `public-items.sh`, lane 7) |
| G4 | `gates/g4-qa-gate.sh` | the QA restructure subset (per change: `--select` runs only the touched areas plus the core, `docs/testing/selective-gate.md`; `qa-select.sh` picks, `qa-compare.sh` compares head and main; a pull request now shows only its own scenarios, `qa-evidence-build.sh`) at 1366x768 and 1920x1080 (runs `qa-gate.sh` and `qa/gates/restructure.list`, lane 7; about 40 minutes) |
| G5 | `gates/g5-golden-outputs.sh` | deterministic exports hash the same (runs `golden-outputs.sh`, lane 7) |

`gates/test-select.sh` tests the selector and the path map (CI runs it). `gates/test-gates.sh` proves the gates fail when they must (a failing `cargo metadata`, a changed golden hash, a missing baseline).
Every gate ends with `GATE Gn: PASS`, `FAIL` or `SKIPPED (reason)` and exits 0, 1 or 3.
`--dry-run` prints the commands only. In CI: `.github/workflows/restructure-gate.yml` runs G3, G4 and G5 on a pull request with the label `restructure-gate`, or by hand from the Actions tab. `scripts/gate.sh all` runs G1, G2, G3 and G5.

## Checking and merging pull requests

| Script | Use |
| --- | --- |
| `check-mechanical-merge.sh <reviewed> <head>` | proves a new head is the reviewed head plus mechanical merges of main, so READY carries over |
| `merge-main.sh` | merges `origin/main` into the PR branch and resolves only crate-list and `Cargo.lock` conflicts |
| `check-windows-imports.sh DIR\|ZIP` | fails when a Windows `.exe` imports a DLL that is neither a system DLL nor beside it (G1 with `--windows-exe`) |
| `free-disk.sh [--deep]` | frees disk in a cloud session before a full workspace test run |

## QA and test tooling

| Script | Use |
| --- | --- |
| `qa.sh [run\|list\|report] [--only X] [--size WxH] [--slow] --out DIR` | the scenario suite against the real app (`docs/testing/qa-suite.md`) |
| `qa-generate.sh [--force]` | writes the big generated projects the `@slow` scenarios open |
| `screenshot.sh out.png -- command...` | one headless screenshot for a PR picture |
| `test-user-mcp.sh` | starts the visual test-user MCP server (`docs/testing/visual-test-user.md`) |
| `scale-bench.sh [--size small\|medium\|large]` | scale benchmark table |
| `ask-claude-eval.sh` / `.ps1` | the Ask Claude co-engineer test, scripted or with your own API key |

## Build, packaging and add-ons

| Script | Use |
| --- | --- |
| `cross-build-windows.sh check\|zip DIR` | Windows clippy or release zip from Linux (MinGW-w64) |
| `build-manual.sh [OUT]` | the user manual with fresh screenshots |
| `build-controllers-addon.sh` | the controller add-on package `target/addons/controllers-<version>.kcaddon` |
| `sign-addon.sh` / `.ps1` | add-on signing, per user, no network |
| `schema-version.sh [--append NOTES.md]` | the project file schema version a build writes |

## Windows PC (standard user)

| Script | Use |
| --- | --- |
| `setup-new-pc.ps1` | one-time "KoperCAD (latest)" desktop shortcut on a new PC |
| `install-desktop-shortcut.ps1` | installs the launcher and the shortcut |
| `run-latest.ps1` | starts the newest `experimental` build, downloading it when newer |
| `build-local.ps1` | builds on this PC and refreshes the shortcut's copy |
| `install-font-pack.ps1` | optional Noto font pack (SIL OFL) |
| `../packaging/latest-build/` | (moved out of scripts/) the files the experimental workflow publishes to the `latest-build` branch |
