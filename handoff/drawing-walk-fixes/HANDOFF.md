# Drawing walk fixes: handoff

PR 3041 (branch claude/project-thread-42wo2u). Items: H2/F10-2 (0V loops: feeds `down = true`, `kit.close` uses feed_down), SO-01/02 (full tag at normal size, right of motor), SO-13/M6 (pin names via `pin_labels` + `place_pin_names`, collision-free so the text-conflict baseline is unchanged), SO-14 (PE tag anchor), SO-17 (lesson pages get structure), SO-05 (estop nested loops), diagonal lesson wires (`tidy` in lesson_projects example).

Open: plc-io builder reroute (`turn()` in tests/lessons/plc.rs, regenerate with UPDATE_LESSONS=1), SO-42 cable band and F19-2 terminal labels (novo-canvas wires.rs / scene.rs; forces full gate, do in a new PR), contact with `no K1` shows no tag (not reproduced).

Gate: `scripts/qa-gate.sh --select --out DIR` then clean main with `--list-file DIR/head/selected.list`, `scripts/qa-compare.sh`. Use CARGO_TARGET_DIR=/tmp/tgt2, debug=0, incremental=0.
Never raise the text-conflict baseline.
