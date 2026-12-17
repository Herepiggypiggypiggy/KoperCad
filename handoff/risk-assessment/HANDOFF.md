# Risk assessment handoff

Branch: claude/project-thread-j703mx. PR: see PROGRESS.md.

Design: estimate engine is pure (`crates/novo-safety/src/risk.rs`); stored JSON model and findings in `crates/novo-checks/src/risk.rs` (key `risk.assessment`); report tables `crates/novo-reports/src/risk.rs`; window `crates/novo-app/src/app/safety/risk.rs` (command `check.risk`, Check menu, after Safety functions).

Link to safety functions: a hazard stores the function NAME. "Set required level from risk" writes severity/frequency/avoidance (and required SIL on the 62061 route) into the function using the estimate BEFORE measures; it does not change the SafetyFunction struct (another thread adds the requirements spec there).

Traps: the table (severity x class band) is our own copy of the common 62061 method, unverified (marked estimate everywhere). A new command needs: workflow commands/check.rs, language/check.rs (nl), menus.rs, app command_table.rs, run_command.rs, theme presentation.rs, docs/design/information-architecture.md, command-table snapshot (`cargo insta`-style file crates/novo-workflow/tests/snapshots/command-table.txt).
Resume: `cargo test -p novo-safety -p novo-checks --lib risk`, `cargo test -p novo-reports --lib risk`, `cargo test -p novo-workflow`.
Evidence still needed for the PR: QA scenario + screenshots at 1366x768 and 1920x1080 (qa/ on the mount only).
