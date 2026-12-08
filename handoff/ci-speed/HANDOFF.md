# CI speed: handoff

PR 2579, branch `claude/project-thread-v7bww8`. Files: `.github/workflows/ci.yml`, `windows-pr.yml`, `scripts/ci/windows-failing-tests.ps1`.

Baseline (main run 48023847347): test (workspace) 23 min, windows-latest 27 min, cfd shards 10-12, Windows PR check 30-47 min. Repo is public, but concurrent runner jobs are limited: jobs queued 10-17 min with ~77 runs active, so total runner minutes matter, not only wall time (hence few shards).

Measured on the PR (cold or evicted caches): Linux test shards 8-12 min each (build ~4.4 min without debuginfo, tests ~3-4 min), cfd 6-15 min (two single tests of 7-10 min are the floor), Windows shards 28-35 min with no cache (build 19 min cold). Warm numbers need main to save the new cache keys (windows-test, windows-clippy).

After merge: read the first main run's job times and fill in the numbers in PROGRESS.md. Open ideas: sccache for workspace crates, rust-lld on Windows (tried once CI-only, no clear gain, dropped), split the two 7-10 min cfd tests, cache size pressure (10 GB repo limit).
