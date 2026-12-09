2026-12-08 14:40 UTC: engine, nets, inspector section, tests and QA 260002 done locally on top of 2600; waiting for 2600 to merge before the PR.
2026-12-08 21:40 UTC: PR 2616 merged. Follow-up (branch claude/transformer-ratio-1): the secondary follows the winding ratio of the tap the supply is on (novo-sim network.rs tap_ratio), ideal winding, labelled as an assumption in the sim notes.

## 2026-12-09 primary tap vs supply check
Branch claude/transformer-tap-check-1 from main f8676f659. New problem kind `TransformerTap` (Warning, family protection, Model reliance): `novo-checks/src/transformer_taps.rs` using `taps::fed_taps` (nominal voltage between the potentials on the tap and the reference, line-to-neutral divided by root three in a three-phase system). Reports a supply more than 5 % from the tap rating (names the tap that fits) and a supply on several primary taps. Unrated taps and unknown supply voltage are skipped, nothing assumed. QA 260006 (1366) and 260007 (1920) reuse qa/fixtures/transformer-ratio.kopercad (400 V on a 380 V tap). Not done: regulation and load drop.
2026-12-09 03:40 UTC regulation under load built and tested on claude/transformer-regulation-1; PR next
2026-12-09 05:40 UTC upstream impedance, vector groups, magnetising inrush built on claude/transformer-regulation-2
