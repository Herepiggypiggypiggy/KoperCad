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

## 12-30 kit 0.4.0 rows (PR 4830, branch claude/building-kit-040)
Coded: PW-B-243 (Add a circuit: field "Raise the main fuse to", main_a param; only a fuse size above the present fuse is taken; writes board.main_a and, after every addition, board.demand_a and incoming.demand_a; incoming.rated_a stays what the main switch -Q1 is drawn for, so the incoming-supply check keeps flagging a demand above it; first sheet not redrawn), 244 (refusals of Add a circuit, Charging points, Inspection report, including no open board and no measured way, are Level::Error so the wizard stays open), 245 (circuit schedule and user card name the group RCD), 246 (loop impedance compared and written at two decimals), 247 (board examples keep board.* rows via Plan.rows; example folders and goldens regenerated), 248 (field loads carry bom.skip, BOM leaves them out). Fixture rebuilt after the wizard change.
Open: the strict reviewer's findings on 633b425d are fixed in the next head (demand keys, overloaded switch, fuse sizes, Level::Error, scenario 61810). Golden outputs are regenerated; PW-B-249/250/251/252 are open. Branch is from main without PR 4738 (Chint): expect conflicts in board.rs/draw.rs when both merge.
## 12-30 RR-4329-1 and RR-4329-2
Board examples no longer keep `incoming.rating_ka` (the 6 kA is what the breakers behind the switch break, kept as `board.breaker_rating_ka`): the main switch article states no withstand, so the incoming-supply check says "Short-circuit rating not stated" with the reason, as an information. A typed supply figure no longer hides the maximum a transformer gives (larger of both when a transformer is stated). Goldens of the two example boards changed (checks.txt line, summary hash).
