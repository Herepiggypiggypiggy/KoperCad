# Cabinet workspace: handoff
Code: `crates/novo-app/src/app/cabinet/mod.rs` (Unplaced panel, `field_list`), `crates/novo-layout/src/sizing.rs` (`starter_sizes`, `EnclosureCatalog::add_starter`), `app/sizing.rs` (`SizingState::add_starter`), `app/outline/mod.rs` (New cabinet window button).
Where the user finds it: Cabinet, left Unplaced pane, "In the field (n)"; Reports/Enclosures window and New cabinet window, "Add starter sizes".
Rail lengths (PR 2): Place all cuts each rail to its devices plus the 10 mm ends (`rules.rs` emit); a device dropped within 30 mm past the end of a full rail makes it longer, in the same undo step (`mount::snap_to_rail_extending`, `model::place_device`). Ducts keep their full run: shortening them split the example plate into columns and broke the zone order, so it is still open.
Earlier lesson: shortening rails and ducts in Place all to the device extent (rules.rs `emit`) failed 5 app tests, because a drop further along a rail then unmounts the device. Reverted. Do it only together with a rule that extends the rail on drop.
Starter sizes are generic (no maker names). Not auto-added: a non-empty catalog changes every Size enclosure recommendation.
QA: scenario 26100 at both sizes.
