# Tracking

| Row | What | Owner | Status |
| --- | --- | --- | --- |
| OV-CRANE-1 | default-crane example has about 180 overlapping wire pairs; guard `no_two_wires_overlap_in_the_examples` skips it by name (temporary scope-back of 2026-12-20, not a fix). Fix: generator layout (shared terminal pins, pin fan-out, merged box pins, doubled feeds), regenerate the example, remove `CRANE_KIT_OVERLAPS_TODO`. | L3b crane external devices thread | open; fix PR to follow (branch claude/default-crane-overlaps) |
