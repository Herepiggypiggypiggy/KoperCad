# Tracking

| Row | What | Owner | Status |
| --- | --- | --- | --- |
| OV-CRANE-1 | default-crane example has about 180 overlapping wire pairs; guard `no_two_wires_overlap_in_the_examples` skips it by name (temporary ratchet of 2026-12-20, not a fix). Fix: generator layout (shared terminal pins, pin fan-out, merged box pins, doubled feeds), regenerate the example, remove `CRANE_KIT_OVERLAPS_TODO`. | L3b crane external devices thread | closed by PR 3173 (fan-out T junctions, detour routes); every example is held at 0, ratchet removed |
