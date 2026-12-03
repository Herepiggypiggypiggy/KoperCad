# Handoff: Claude machines (multi-page)
Branch claude/project-thread-cjvr94, PR #2377 (head be85f1a8f41ca76c0c60318b639ca2b4111d0273), build_machine included; evidence qa/pr2377-be85f1a8.
State: link.rs, supply.rs, score.rs machine part, agent.rs prompt, eval bench and scripted scenario done and pushed; cargo test -p novo-ai passes, clippy clean.
Resume: `export CARGO_TARGET_DIR=/tmp/kc-target; cargo test -p novo-ai`; scripted run report: ASK_CLAUDE_EVAL_REPORT=/tmp/rep cargo test -p novo-ai --test eval_scripted.
Traps: place_macro answer names the symbol id of the PE terminal (15 in a fresh project, not 14); place_symbol without x/y fills from the top left, so terminate_pin above it leaves the frame (use x/y or distance).
Conflicts to expect with #2371: actions.rs run() match and catalogue(), engineer/mod.rs, eval.rs. Rebase, do not merge stacked.
Coordinator: session_015gECXUDnyA5t5UZZCZfdAx.
