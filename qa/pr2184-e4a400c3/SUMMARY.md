# PR 2184 evidence: sheet import refuses impossible wire numbers and colours

Source at git e4a400c3ddf6cc0777eb215345b38d72183eeb31 (see HEAD.txt). Preview logic only, no UI layout change.

- `a_wire_number_and_colour_that_cannot_be_real_are_rejected_in_the_preview`: a 30-digit number and "sparkly" are rejected (not offered as changes); L1-3 with BK, blue, green/yellow pass. Fails on main, where both pass.
- `a_value_the_project_already_holds_is_never_a_reject_on_a_plain_round_trip`: a project holding a 30-character generated number and the colour "RAL 5015", exported and read back without edits: no rejects, no changes (review fix: reject only when the cell differs from the project value).
- `an_unedited_export_of_every_qa_fixture_reads_back_without_rejects`: export then import over every qa/fixtures/*.novo the loader accepts (more than 5): no rejects.
- All sheet import test files pass; clippy -D warnings clean for novo-interop.
