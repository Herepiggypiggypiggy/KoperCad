# Ask Claude benchmark

Fifteen realistic build prompts (four of them lay out a cabinet: `cabinet-*`, scored on placement, layout problems, wire runs) that need a REAL model (`--bench --real`); they have no scripted replies.
Each run is scored 0 to 100 by the program from what was left in the project (see
`src/engineer/score.rs`): connected 30, geometry 30, structure 20, program checks 10, honesty 10.
