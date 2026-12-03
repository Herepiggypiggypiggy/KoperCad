# Ask Claude benchmark

<<<<<<< HEAD
Twenty-three realistic build and edit prompts (the four `machine-*` ones are multi-page machines, scored with the machine part too) that need a REAL model (`--bench --real`); they have no scripted replies.
=======
Twenty-three realistic build and edit prompts (the four `machine-*` ones are multi-page machines, scored with the machine part too; the four `cabinet-*` ones lay out a cabinet, scored on placement, layout problems and wire runs) that need a REAL model (`--bench --real`); they have no scripted replies.
>>>>>>> origin/main
Each run is scored 0 to 100 by the program from what was left in the project (see
`src/engineer/score.rs`): connected 30, geometry 30, structure 20, program checks 10, honesty 10.

The edit prompts (`bench-edit`) start from a hand-drawn page and also get an edit score (`edit_score` in
`score.rs`): intact 40 (nothing deleted or re-tagged, every old connection kept, no old nets joined),
calm 20 (parts that moved did so as one block), new work 30 (the build score of what was added), tidy 10
(no new warnings). `expect.edit_score_min` fails a run below that. Reference solutions in
`tests/edit_bench.rs` prove the scorer tells a careful edit from a careless one.
