# Building kit progress

- 2026-12-23: first thread's output was five machine modules only. This thread added the planner (`novo_examples::board`), the board wizard and check, two examples, kit 0.2.0, fixture and tests. Contract question from the Factory builder thread answered (into-site mode waits for its `into_site` field).

- 2026-12-24: breaker let-through energy planning values (Hager, 6 kA) on both example boards; calculations pass on both; fixture rebuilt.

## 2026-12-26: incoming supply check (PW-B-077, PW-B-152)

`novo_checks::ProblemKind::IncomingSupply` compares the incoming switch or main fuse (`incoming.rated_a`)
with the estimated demand (`incoming.demand_a`) and the supply fault current with its short-circuit rating
(`incoming.rating_ka`, `incoming.rating_basis`); a missing figure is reported as "not known" (info). The board
builder keeps the figures (fallback to `board.main_a` / `board.demand_a`), the MCC wizard keeps them next to
`mcc.config.*` (`LineupConfig::incoming_pairs`). Shipped MCC examples (hall, process site) keep no demand figure,
so the check says nothing about them. Over the 39 shipped examples it flagged apartment-board (49.8 A on 35 A)
and house-board-ev (38.7 A on 35 A); the presets now ship 63 A and 40 A and their goldens and the kit fixture
were refreshed.
- 2026-12-24: kit 0.3.0: earth-fault inputs on the boards, board check reads the drawing, circuit wizard, board generator into-site, manifest and fixture 0.3.0.

## 12-30 Chint breakers in the board
Board reads breaker parts from the add-on parts (`board_breaker_parts` in app/addons/content.rs) into `BoardInput.breaker_parts`. Above the 6 kA planning class `choose_breakers` picks per circuit the smallest-icu part of the right current, poles, curve and RCBO rating that covers the fault level; boards with group or main RCD stay refused (the library's 10 kA is a conditional sccr, not a breaking capacity), as do 20 kA and a three-phase RCBO board (no 4-pole RCBO row). The refusal names the weakest device and says what to change. `novo_examples::board::max_fault_ka` gives the limit for the Factory builder. Without the maker-parts add-on nothing above 6 kA is drawn. All part values are `not_confirmed`; the board notes say so.
Follow-ups: second reader for the Chint values; read the maker's back-up table so group-RCD boards can follow; PW-B-274 (charging_points_on_a_small_one_phase_board test fails on main: 10 mm2 wires on 2.5 mm2 terminal blocks, also fails without this change).
## 12-30 RR-4329-1 and RR-4329-2
Board examples no longer keep `incoming.rating_ka` (the 6 kA is what the breakers behind the switch break, kept as `board.breaker_rating_ka`): the main switch article states no withstand, so the incoming-supply check says "Short-circuit rating not stated" with the reason, as an information. A typed supply figure no longer hides the maximum a transformer gives (larger of both when a transformer is stated). Goldens of the two example boards changed (checks.txt line, summary hash).
