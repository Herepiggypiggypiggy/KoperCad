# One wire verdict (PR 4172)

One sizing result for the wire list, the single line and the design check, with the duct grouping
of each cross-section (NEN 1010 523.5: a circuit at 30 % or less of its own rating is left out).
The hall example is sized with it; motor breakers with a usable setting (`setting_a`) are judged at
the setting. The planner keeps more spare room in the trunk (`HEADROOM` in novo-layout autoplan).

Lessons rewritten with it: calc-load-from-power (4 kW motor, 8.5 A, 10 A breaker against Iz 10.5 A)
and circuit-protects-cable (Iz 14.4 A).

## Known limits, also for the release notes
- Circuits of idle control wiring count towards grouping like any other (no rule found for them).
- A drive's supply cable and breaker are judged on the drive's output current, not an estimated
  input current.
- The single line reads `power_kw`; a motor part stating only `rated_power_kw` gives no current
  (conveyor motors M11 to M17).
- A circuit whose cable has no length reads "not checked" (PR 4241); example lengths still to add.

## Next
1. `rated_power_kw` in the single line, then drive input current.
2. Estimated cable lengths for the examples.
3. Separate trunks for the hall, if its cabinet is redrawn.
