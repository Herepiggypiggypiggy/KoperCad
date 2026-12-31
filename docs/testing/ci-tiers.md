# CI tiers: what a pull request runs

Owner decision 2026-12-17. GitHub's runners are the bottleneck of the project (a personal repository gets a limited number
of jobs at once, and every pull request used to start about ten of them, each building the whole workspace). A pull
request now runs what it can break; the rest runs every night on main.

| Tier | When | What runs |
| --- | --- | --- |
| Pull request | every push to a pull request | **lint**: fmt, `qa-index`, `fmt.sh`, selector test, third-party notices, and clippy on the changed crates plus the crates that build on them. **test** (only once the label `hosted-tests` is on the head, see below): nextest for those same crates (eight shards when that includes `novo-app`, one shard otherwise), doc tests of those crates. A lesson-only pull request (lessons, claims tests, QA scenarios, handoff, docs) runs just the lesson tests and the quality ratchet. `novo-cfd` physics runs only when `crates/novo-cfd` itself changed; the add-on jobs only when add-on parts changed. |
| Main push | every merge | lint (whole workspace clippy) and the whole workspace on Linux, eight shards. |
| Nightly (02:17 UTC, skipped when main has not moved since the last green run) and "Run workflow" | by hand on any branch | everything: Windows clippy and tests, `novo-cfd`, the add-on jobs. Performance (`perf.yml`, budgets and soak, 03:43 UTC), the full QA gate (`restructure-gate.yml`, 03:00), full QA (`full-qa.yml`, 04:00, sixteen parts on at most four runners, about 13 hours by estimate after GitHub's late start, so it runs through the day) and the crane option matrix (`crane-matrix.yml`, 03:29, `docs/testing/crane-option-matrix.md`) are nightly too. |
| `full-ci` label | a reviewer or owner adds it to a pull request | `full-ci.yml` starts `ci.yml` by hand on the branch: the nightly set, shown as checks on the pull request. The ordinary pull request run also runs the whole Linux workspace while the label is on. Use it for a change that reaches wide (a shared crate, Cargo.toml, a build or packaging change), or when a reviewer is unsure. |

Hosted tests on a pull request start when the label `hosted-tests` is added. The merge lead adds it: for program code
once both strict reviewers pass that head, for a lesson or text pull request once its own reviewer passes it. A merge needs every `test (workspace N/8)` job green on that exact head; a skipped test job does not count. A new
push takes the label off (`hosted-tests-label.yml`), so the new head needs approval and the label again. Lint runs on
every push. Pushes to main and the nightly run keep the full set.

A red nightly opens an issue ("Nightly CI red", "Nightly performance red", "Nightly gate red", dated) with the failing
jobs, the pull requests merged since the last green night and the run link. The owner of the suspect change fixes it
the next morning; a second red run the same night comments on the same issue.

## How "the crates it changes" is decided

`scripts/ci/scope.sh` (the lint, test and changes jobs all run it). A changed file under `crates/<name>/` makes `<name>`
affected. Then every crate that builds on an affected crate (normal and build dependencies, transitively) is affected, and
every crate that only dev-depends on one (its tests use it) is affected, without its own dependents. So a change in
`novo-app` runs `novo-app` and `novo-tests`; a change in `novo-core` runs nearly everything. A change that no crate
owns (`Cargo.toml`, `Cargo.lock`, the toolchain, `ci.yml`, assets outside the lessons, anything the script does not
know) runs the whole workspace, and so does a run where GitHub gave no file list. Docs, handoff, QA, scripts and the other
workflows do not run Rust tests. Try it on a file list: `scripts/ci/scope.sh --files LIST [--full]`.

## What this does not cover

- A pull request that changes `novo-core` but breaks only `novo-cfd` or Windows is found by the nightly run, not by the
  pull request. That is the trade for throughput: the issue names the suspects.
- Windows: the experimental build is the Windows build of open pull requests, and the owner's PC runner (`express` label,
  `express.yml`) runs a pull request on Windows on demand. `windows-pr.yml` is gone.

## Build cache

- Hosted jobs keep `Swatinem/rust-cache`: main saves it (from one shard), pull requests restore it.
- The PC runner (`express.yml`) built from scratch on every run, because `actions/checkout` cleans the workspace and
  with it `target/`. It now builds into `../kopercad-target`, next to the workspace, so the next pull request starts from the last build.
- sccache was considered and not added: its GitHub backend has no read-only mode that is documented, so every pull
  request would write to the 10 GB repository cache and evict main's. Revisit with a self-hosted build server or an organisation repository.
