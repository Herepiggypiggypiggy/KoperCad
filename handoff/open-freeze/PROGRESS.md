# Open freeze: progress

- 2026-12-10: PR 2758 (worker build, sweep memo without device ids, guard 27560). Release timings
  before/after: process site 47 s to 37 s total build; the freeze itself is gone (UI thread free).
- 2026-12-11: faster heat sweep (exact): process site 46 s to 35.5 s, hall 43 s to 38.7 s release. See HANDOFF.md for what is left.
