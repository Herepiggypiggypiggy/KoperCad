# K3 handoff

Branch `claude/project-thread-hnxxpo` (author KoperVonk, Claude only as Co-Authored-By). One PR from main, see PROGRESS.md for the number and head.

Where things are:
- `crates/novo-addons/src/content.rs` (reader, 3 tests), `crates/novo-learn/src/pack.rs` (merge, 3 tests), `crates/novo-checks/src/safety_set.rs` (parser, 3 tests).
- App: `app/addons/mod.rs` (`lesson_packs`, `safety_sets`, called from `refresh_addons`), `app/learn/mod.rs` (`set_packs`, merge in `reload`, after built-in files and before the user's folders), `app/safety/functions.rs` (`add_from_sets`), test `app/addons/tests/content.rs`.
- QA: `qa/fixtures/addons/src/kit-content` packed to `kit-content-0.1.0.kcaddon` (regenerate: `KOPERCAD_REGENERATE=1 cargo test -p novo-tests --test addons_fixtures`), scenario `27660-addon-lessons-and-safety-set.qa`.

Traps: Cargo.lock change (toml for novo-checks) forces the full selective gate; evidence used the list computed without it. The Learn rail needs `scroll 300 500 -600` to reach a new track at 1366x768. Learn is being redone full-screen in PR 2766; the scenario's Learn steps may need a touch after it merges.

Resume: `cargo test -p novo-addons content`, `-p novo-learn pack`, `-p novo-checks safety_set`, `-p novo-app --lib addons::tests::content`.
