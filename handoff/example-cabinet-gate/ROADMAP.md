# Example cabinet gate (P3)
1. G-cabinet on today's builders, report mode (done, this PR).
2. Rebase the fit checks onto the right-size thread's `novo_layout::fit::report` (waiting for its PR).
3. Plug into P2's gate runner (`Report`/`Finding` shapes in `app/example/gate/mod.rs` are the proposal).
4. Turn fill/oversized/rail-long/no-entries into hard failures once the examples are re-sized and have E2-E4 entries.
