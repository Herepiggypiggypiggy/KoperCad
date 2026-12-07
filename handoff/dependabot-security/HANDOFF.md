# Dependabot security fixes: handoff

Branch `claude/project-thread-amksuj`, PR 2520 (even: even lead, Main A). Dependency-only change (Cargo.toml, Cargo.lock, crates/novo-app/Cargo.toml, THIRD_PARTY_NOTICES.txt).
Dependabot alerts: #1 critical, #2 #3 #4 #5 high/moderate zip, #6 glib. zip 8.6 only came in through rust_xlsxwriter (write only, no extraction); now only zip 9.1.3. glib 0.18 came in through tao 0.37 / gtk 0.18; now glib 0.22.11.
Resume: `scripts/free-disk.sh --deep`, then with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0` run `scripts/gate.sh all` (a debug-info build fills the cloud disk) and `cargo audit`. G3 needs a fresh `git fetch origin main` first.
Trap: after any dependency change regenerate notices with `python3 tools/third-party-notices.py` (G1 fails otherwise).
