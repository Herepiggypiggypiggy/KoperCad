# Library gaps: handoff

Branch `claude/project-thread-96igj7`. New symbol folders: `distribution` and `loads` (icons in `place_palette.rs::category_icon`). Symbols are plain TOML under `crates/novo-symbols/symbols/iec/`; letter codes are pinned in `novo-symbols/src/letter.rs` (`table_is_pinned` lists every function type).

Catalog: `library-gaps.json` is read by `Catalog::starter()` after `generic.json`. All parts are `Generic`, typical values marked estimated; cables use maker `Generic cable` (no box size). Motors above 7.5 kW use the IE3 minimum efficiency and a typical power factor.

Part matching: new kinds are `Role::Named(label)` in `novo-parts/src/fit.rs` (`NAMED` table: device function prefixes and exact part `function` texts). A new part kind needs a line there or it is proposed for every device with its letter code.

Search: `fuzzy::SCATTER_FROM` is now 3, so a three-letter word must lie inside words, not across them.

Traps: symbol alias must be unique per pack (`co` was taken); `terminal.*` functions must be drawn as a clamp; `novo-checks` `classify` maps folders to device classes (supplies other than the plain PSUs are `Other`).
