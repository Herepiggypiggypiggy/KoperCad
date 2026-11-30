# Handoff: assign parts matching

Branch `claude/project-thread-d3gfm6`. Source: 20 test-user runs in `handoff/qa-weird`.

How it works now:
- Device kind comes from the symbol function (`fit.rs` `role_of_function`); part kind from its text (`role_of_text`). A part of another kind is dropped.
- `rating::sizing` compares the load (stated current, else motor kW at 400 V) with the part (setting range or rated current). Too small: dropped. Not comparable: capped at Likely and never auto-applied (`PartCandidate::size_unchecked`).
- `ProblemKind::PartRating` flags a part already assigned that is too small.
- Dialog: rows where several parts fit show "Pick one" instead of "Certain".

Traps: motor current from kW is an estimate (10 % tolerance). Devices that state no current or power get no size check, by design.
