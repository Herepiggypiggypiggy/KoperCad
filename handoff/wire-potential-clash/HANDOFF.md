# Wire potential clash: handoff

Reported on the crane example: wiring Q11 pole 4 to K12 pin 3 said "L2.1 and HV, different potentials". That net carries L2.1 through the breaker and HV back through K11 and K12 (`Net::carried`), so it is switched, not shorted. The old rule counted carried potentials as clashes.

Code: `crates/novo-wiring/src/clash.rs` (clash, merge_potential, source labels), `edit/draw.rs` (`refuse_mixed_potentials` reads `Net::defined` via `sources`), editor note in `novo-editor/src/view/render.rs` (`paint_clash`), `Editor::merge_potentials`.
Tests: `potential_audit_tests.rs` (crane wire, real clash, merge); QA 2270, 2270b, 2271, 2271b.
Merge keeps the target potential's name and kind; a source-owned potential is never the side merged away.
