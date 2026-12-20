# Factory builder S2 handoff

Branch claude/project-thread-jn0bv9 (kopercad). Code: crates/novo-addons/src/{deps.rs,capabilities.rs,manifest.rs,catalogue.rs,store.rs}; tests crates/novo-addons/tests/site_kinds.rs; docs docs/design/addons.md last section.
Decisions: unmet `requires` shows as Status::Incompatible (no new Status variant, so the app and CLI match arms stay unchanged); recommended never blocks; header tables [module]/[library]/[template] with id/version/name/domain are the host's only reading of the new kinds; crane kit thread owns the other API 3 kinds, content() already serves the new kinds because CONTENT_KINDS holds them.
Resume: cargo test -p novo-addons; full gate cargo clippy --workspace --all-targets -- -D warnings.
Traps: the common test helper app() speaks API 1, build a Store with API_VERSION for API 3 packages; the plan says `site::capabilities()` lives in novo-site, here it is `novo_addons::Capabilities` because novo-site does not exist yet (S1 may wrap it).
