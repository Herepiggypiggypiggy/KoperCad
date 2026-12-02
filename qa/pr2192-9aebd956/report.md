# PR 2192: imported parts show in the picker without a restart

Source at git 9aebd956dbdc066a7371afe99e0e8073bf65e7a0

Scenario 187202-import-then-place-from-list.qa
- this branch: passes at 1366x768 and 1920x1080 (check_layout clean), reports in 1366x768/ and 1920x1080/
- clean main b65afc1a5: fails at both sizes (baseline-main-b65afc1a5/), the imported part is not found
Unit test: parts_imported_after_the_first_look_are_found_without_a_restart
