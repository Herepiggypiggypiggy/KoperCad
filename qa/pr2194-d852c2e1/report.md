# PR 2194: Save as macro says which terminals and feeds to deselect

Code source at git d852c2e1429dcc776f3e492d3a4e47d6c6c3fbb5 (HEAD.txt).

Scenario 187301-save-macro-with-terminals-says-what-to-deselect.qa, binaries from exact checkouts:
- PR code d852c2e142: passes at 1366x768 and 1920x1080, check_layout clean ("source at git d852c2e142").
- Clean main 8de6c39a46: fails at both sizes (baseline-main-8de6c39a4/, "source at git 8de6c39a46").
Unit test: a_selection_with_a_terminal_says_what_to_deselect_not_a_symbol_id
Also: the .exe fixture is plain text, no MZ bytes.
