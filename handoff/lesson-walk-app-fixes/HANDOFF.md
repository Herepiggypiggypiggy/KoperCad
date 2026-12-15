# Lesson walk app fixes: handoff
Branch claude/project-thread-2pdlo6. Code: crates/novo-app/src/app/learn/{mod,ui}.rs (my_work cleared in start_lesson_now; learn_open_finished_asking skips the question on the lesson's own scratch drawing; learn_leave_tool when the run reaches Finished; Done card buttons in one row). scene_dump.rs gets "tool_in_words" ("tool is wire") for scenarios.
Guards: framework_tests (two tests, fail without the fix), QA 28121 (no Save question), 28122, 28123.
Traps: start_lesson must keep asking about unsaved work (the replay gate depends on it) except while the finished version is open. Scenario file names must stay short: long names make `shot` fail ("screenshot name must be a bare file name").
L2-10: guide draws in the editor harness after pin drag then W, so no fix was made; check on a real build whether the lesson step leaves the pointer off the canvas (keys need the canvas hovered or focused).
