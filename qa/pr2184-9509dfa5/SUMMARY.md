# PR 2184 evidence: sheet import refuses impossible wire numbers and colours

Source at git 9509dfa51c8b02b589e9a06967f6dab275deaafe (see HEAD.txt). Preview logic only, no UI layout change.

`cargo test -p novo-interop --test sheets wire_number_and_colour`: ok (a 30-digit number and "sparkly" are rejected with "longer than 24 characters" and "is not a wire colour", nothing offered as a change; L1-3 with BK, blue, green/yellow pass). On main both are accepted, so the guard fails there. All 47 sheet import tests pass. Clippy -D warnings clean for novo-interop and novo-numbering.
