# Lane 6 handoff
Branch claude/project-thread-zm99yl in kopercad. Baseline PR: docs only (see PROGRESS.md for number and head).
Resume: install nextest per user (`cargo install cargo-nextest --locked`; piping a download into ~/.cargo/bin was blocked by the classifier), then
`CARGO_TARGET_DIR=... CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 cargo nextest run --workspace --exclude novo-cfd --no-fail-fast --config-file <toml with [profile.default.junit] path>` for per-test times (about 10 min on 4 cores).
Traps: full debug info overflows the cloud disk; run scripts/free-disk.sh. Do not touch QA scenarios or files lanes 5a-5d/2 split.
Routing: even PR number to even lead and Main A, odd to odd lead and Main B; the coordinator relays.
