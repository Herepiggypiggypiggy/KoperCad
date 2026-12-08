# Cogs handoff

Branch `claude/project-thread-vxiu0x`. Engine: `crates/novo-sim/src/cog/`; app: `crates/novo-app/src/app/cogs/`; examples: `crates/novo-app/assets/cogs/`; docs: `docs/COGS.md`.
Tests: `cargo test -p novo-sim --test cog --test cog_models`, `cargo test -p novo-app --lib cogs::`.
QA: `scripts/qa.sh --only 24800|24801|24802` (fixtures from `cargo run -p novo-tests --example cog_fixture [pnoz]`).
Traps: a new command needs the command snapshot, a Dutch entry and the menu ceiling in menus.rs; use CARGO_PROFILE_DEV_DEBUG=0 and a shared target dir; run long cargo commands in the foreground (background ones died with the shell).
Hardening PR (claude/cogs-hardening): Allow prompt for embedded cogs (SHA-256 in cogs/trusted.txt), handle-based loader with hard-link refusal (unix) and swap detection, 1 MiB stack nesting test. Remaining: hard links cannot be detected on Windows with std; not a safety function.
