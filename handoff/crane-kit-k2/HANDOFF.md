# Crane kit K2 handoff
Branch claude/project-thread-6j30rp. State and PR number: see PROGRESS.md (last lines).
Code: crates/novo-addons/src/kit_content/ (pure), crates/novo-parts/src/addon_rows.rs, crates/novo-app/src/app/addons/content.rs (draws and runs), hook in app/centre/mod.rs (`start_addon_cards`), `Leaving::AddonTemplate` in app/state.rs.
Rebuild the fixture package after editing qa/fixtures/addons/src/kit-demo: `KOPERCAD_REGENERATE=1 cargo test -p novo-tests --test addons_fixtures` (that run itself reports one failing test, a known quirk of regenerate mode; run it again without the variable).
Traps: state.rs and queries.rs/actions.rs select the full QA gate (48 minutes per side). Parts rows live in a process-wide registry (`set_addon_parts`), set on every `refresh_addons`.
K1 (examples and cogs readers) adds its own cards next to `start_addon_cards`; merge both by listing add-on sections in the same function.
