# QA PR 2016 at 37f6df2b

Pictures: `/mnt/project-files/qa/pr2016-37f6df2b/` (summary.md there is the full gate table). Built from this head.

- New scenarios, all pass at the sizes they name, check_layout clean: 20160 (1366x768) and 20161 (1920x1080) pages: `1a` between 1 and 2, dot refused, `+CAB` filter; 20162 drawer open and close keeps the drawing put (both sizes, before/after pictures); 20163 NFPA PLC CPU, safety relay, light curtain tx, ethernet switch and motor protection breaker in the palette preview and placed (both sizes); 20164 delete on a corner the wire needs is refused with a reason (1366x768).
- Delete corner: straightens when the neighbours line up or a re-route needs fewer corners; otherwise refused ("the wire needs it to stay at right angles"), nothing changes, no undo step. Unit tests: U-bend straightens, bump drops corners, L and Z refused with route and undo depth unchanged.
- Sweep of existing drawer, dock and window scenarios (1100, 1103, 1110, 1112, 112, 1120-1153, 2495, 9810) at this head: all pass except 1141 at 1920x1080 (`Check against` not on screen after a 40-frame wait while the machine was busy); rerun alone on this head: pass. Clean main (edc8d6db) also passes 1141. The rest of the sweep was run on this head only; clean main was run for 1141 alone.
- Unit tests: paste in place does not wire the copy, mixed selection R (text turns once, symbol about its pivot), row wheel changes the pitch without zooming, page number with a dot refused with the form open.
- `cargo clippy --workspace --all-targets -D warnings` clean; `cargo test --workspace --no-fail-fast` exit 0 at this head.
- Not covered by a picture: coil centre click, 3p in Place from a list, list and macro grid snapping, Contents count (no unit test either).
