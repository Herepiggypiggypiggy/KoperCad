# CI speed: roadmap

Goal: shorter wall time for pull request and main CI without dropping a test or a Windows check.

Done in the first PR: shard Linux workspace tests (4), novo-cfd (6), Windows main tests (4, nextest), Windows PR tests (3, nextest); clippy as its own Windows job; one shared Windows cache that main saves and pull requests restore; CARGO_INCREMENTAL=0.

Next, by expected gain: measure the first runs and rebalance shards; try rust-lld on Windows through a CI-only env var (not .cargo/config.toml: it carries crt-static); sccache for workspace crates; split the slowest novo-app tests (docs/testing/test-speed.md).

Open: required check names in the ProtectMain ruleset could not be read with the session token; the aggregator jobs keep the old names (`test (workspace)`, `ubuntu-latest`, `windows-latest`, `windows clippy and tests of changed crates`).
