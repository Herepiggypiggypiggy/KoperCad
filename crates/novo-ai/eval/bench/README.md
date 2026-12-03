# Ask Claude benchmark

Sixteen realistic build prompts (the four `machine-*` ones are multi-page machines, scored with the machine part too) that need a REAL model (`--bench --real`); they have no scripted replies.
Each run is scored 0 to 100 by the program from what was left in the project (see
`src/engineer/score.rs`): connected 30, geometry 30, structure 20, program checks 10, honesty 10.
