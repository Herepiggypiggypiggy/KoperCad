# CI tiers: what a pull request runs

Owner decision 2026-12-31: reviewing carries the checking, and testing is as small as it can be, so that it is never
what work waits for.

| Tier | When | What runs |
| --- | --- | --- |
| Pull request | every push to a pull request | **lint**: fmt, `qa-index`, `fmt.sh`, selector test, third-party notices, and clippy on the changed crates plus the crates that build on them (this type-checks them, tests included; it does not link). **the pull request's own tests**: only the Rust test functions the pull request adds or changes (`scripts/ci/own-tests.py BASE HEAD` lists them; one that should run and does not is a failure), and `lesson lint` when a lesson changed. The review gate (`review-gate.yml`) is what a merge requires. |
| Merge to main | | nothing |
| Nightly (started by hand at 21:05 UTC) and "Run workflow" | by hand on any branch | everything: lint, the whole workspace on Linux (eight shards), Windows clippy and tests, `novo-cfd`, the add-on jobs. Performance (`perf.yml`), the full QA gate (`restructure-gate.yml`), full QA (`full-qa.yml`, sixteen parts on at most eight runners, about 7 hours by estimate) and the crane option matrix (`crane-matrix.yml`, `docs/testing/crane-option-matrix.md`) are started then too. Each also has a schedule from 22:00 UTC as the fallback, which GitHub starts hours late; it skips itself when the night's run was already started (`scripts/ci/nightly.sh`). |
| `full-ci` label | added by hand, only when someone asks for it | `full-ci.yml` starts `ci.yml` on the branch: the nightly set. |

A test that a change breaks without editing it is found by the nightly run, not by the pull request. That is the trade,
and why the nightly result is read every morning.

A red nightly opens an issue ("Nightly CI red", "Nightly performance red", "Nightly gate red", dated) with the failing
jobs, the pull requests merged since the last green night and the run link. The owner of the suspect change fixes it
the next morning; a second red run the same night comments on the same issue.

## How "the crates it changes" is decided

`scripts/ci/scope.sh` (the lint job runs it, for clippy). A changed file under `crates/<name>/` makes `<name>` affected,
and every crate that builds on it. A change that no crate owns (`Cargo.toml`, `Cargo.lock`, the toolchain, `ci.yml`,
anything the script does not know) checks the whole workspace. Try it on a file list:
`scripts/ci/scope.sh --files LIST [--full]`.

## What this does not cover

- A pull request that breaks an existing test, a doc test, Windows or the installer is found by the nightly run (the
  installer only by a release tag or "Run workflow" on `package-windows.yml`). The nightly issue names the suspects.
- A changed test that is ignored, compiled only for Windows or macOS, or behind the `python` feature is not run; the job
  names it in a warning. Windows-only tests run in the nightly Windows job.
- Tests made by a macro (`fn $name()`) and tests outside `crates/` (the add-on engine) run only at night.
- A change to a test helper, fixture or golden file that no `#[test]` function body touches runs no test.
- QA scenarios do not run on GitHub per pull request; the author's evidence folder covers the new and changed ones.
- Windows on demand: the owner's PC runner (`express` label, `express.yml`).

## Build cache

- Hosted jobs keep `Swatinem/rust-cache`: the nightly run on main saves it (from one shard), pull requests restore it.
- The PC runner (`express.yml`) built from scratch on every run, because `actions/checkout` cleans the workspace and
  with it `target/`. It now builds into `../kopercad-target`, next to the workspace, so the next pull request starts from the last build.
- sccache was considered and not added: its GitHub backend has no read-only mode that is documented, so every pull
  request would write to the 10 GB repository cache and evict main's. Revisit with a self-hosted build server or an organisation repository.
