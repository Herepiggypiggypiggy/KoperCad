# CI speed: handoff

Branch `claude/project-thread-v7bww8`. Files: `.github/workflows/ci.yml`, `windows-pr.yml`, `scripts/ci/windows-failing-tests.ps1`.

Baseline (main run 48023847347, 2026-12-08): test (workspace) 23 min (build 6.7 + nextest 14, 4 cores), windows-latest 27 min (build ~11, `cargo test` 24 serial binaries), cfd shards 10-12, windows PR job 30-47 min (cold cache on a fresh PR because its cache key was never saved on main). Repo is public, so runner minutes are free.

Resume: read the PR's check timings with `gh api repos/herepiggypiggypiggy/kopercad/actions/runs/<id>/jobs`.
