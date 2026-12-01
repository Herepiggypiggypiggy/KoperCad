Head 1374509e: 20181 and 20183 (Preferences, one size each), 20182 (Show in Cabinet for an unplaced device, both sizes) pass, check_layout clean (summary.md). Pictures: /mnt/project-files/qa/pr2132-1374509e/.
Tests: fmt, clippy --workspace --all-targets -D warnings clean, cargo test --workspace 8837 passed, 0 failed.
Baseline: clean main e119bf1 (baseline-main-e119bf1/summary.md): 20182 fails (the workspace switches to Cabinet). 20181/20183 pass on main too: current main already has short labels in the docked Preferences, so the Hidden segment no longer clips there; the fix is the general guard, covered by the unit test segments_shrink_their_padding_to_fit_a_narrow_row.
No scenario for the link-success tint and the branch dot: they are covered by unit tests (notice_is_refusal in the link test; wires_that_part_after_a_shared_stretch_get_a_dot_where_they_part).
Not fixed: feed label under its triangle (marks placement, needs a coordinated change).
