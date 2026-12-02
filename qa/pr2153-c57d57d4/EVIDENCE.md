# Evidence for PR #2153 (terminal name limits, wire drag off the canvas, Ctrl+D on the sheet)

Code head: c57d57d4a234fa13ab842490e9b4f27b886df2d7. Pictures: /mnt/project-files/qa/pr2153-c57d57d4/ (not committed).

- Scenarios 21251, 21252, 21253, 21254, 21257, 21258 at both sizes: 6 runs pass, report.md says "source at git c57d57d4". (Two non-blocking S4 layout notes: the docked Rename window stacks on the Learn card on purpose.)
- Guard: all six fail on clean main 62bb6c3e.
- Tests: novo-terminals (new name-rule test), novo-editor, novo-workflow, novo-app lib 2587 passed.
