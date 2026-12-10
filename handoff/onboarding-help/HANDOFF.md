# Handoff: onboarding and help
Branch claude/project-thread-01b4u5. Resume: `cargo test -p novo-app --lib every_window_has_a_short_help_text -- --nocapture` prints `HELP AUDIT` lines.
`window_help::scope` records every built window; `window_help::built` (test only) lists them with their "?" text.
Rule enforced: each window has a "?" of at most 700 characters. Exceptions are listed with reasons in the test (`NO_HELP_NEEDED`, `LONG_ALLOWED`: the Hoist/Drive run model notes carry the honesty statement).
Trap: panels that share an id (inspector, wire panel, selection sheet) each need their own help call.
