# Handoff L3c (2026-12-18)

Branch `claude/project-thread-vmb80u`, PR 3149. After each main sync the screeners clear the new diff before the push. Author KoperVonk with the noreply email. Outlet sizing is lane L3b's engine; this PR holds additions, selector and interface-point fixes and the matrix test.

Run: `cargo test -p novo-drive --lib outlet`, `cargo test -p novo-examples --test crane_outlets` (about 25 s), `cargo test -p novo-tests --test crane_kit_data_sync --test crane_kit_modules --test crane_kit_wizard`.

Provenance (what derives from the original): the idea of three outlet kinds, the 32 A "cabinet breaker one step above the socket breaker" rule, primary setting 1.2 x rated current, and the list of nine additions. All were already in the kit before this lane. New code is re-derived: standard ladders, transformer series, flags. No names, sites, orders or article numbers.

Traps: `hoist.selector.controller` is derived in resolve.rs; do not pass it in answers unless you mean to override. Terminal functions on one strip must be unique (`term:-T4/<fn>` finds the first). `crane.kind` addon and tandem_addon switch off the core crane modules by `when` guards.
