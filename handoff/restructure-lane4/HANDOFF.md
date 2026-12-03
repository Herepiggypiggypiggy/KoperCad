# Handoff: restructure lane 4A

Done: 4A-1 (#2351), 4A-2 (#2383). 4A-3 (impl split into app/{construct,queries,messages,lifecycle,frame,chrome}.rs) is in PR from branch claude/lane4a-3-impl. 4A-4 (Workbench split) is its own thread.
Method: script moves contiguous method ranges, private fns become pub(super); compile drives. Proof per PR: novo-app tests 2639 passed/24 ignored, sorted test names equal to main (`cargo test -p novo-app --lib -- --list`), clippy -D warnings, scripts/fmt.sh, QA gate (scripts/qa-gate.sh restructure) at both sizes.
Trap: scripts/public-items.sh stops reading a file at its first `#[cfg(test)] mod` line, so moving pub items out of app.rs makes them appear as "new"; they were already pub.
Trap: cargo fmt misses files declared in app/modules.rs; use scripts/fmt.sh.
Trap: cloud disk fills with debug info; build with CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0.
Next after 4A-3: app.rs is then about 220 lines (free fns, eframe::App impl, hints); optional 4A-5 moves free fns to helpers.rs.
