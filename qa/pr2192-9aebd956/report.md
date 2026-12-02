# PR 2192: imported parts show in the picker without a restart

Code source at git 9aebd956dbdc066a7371afe99e0e8073bf65e7a0 (HEAD.txt). The later commits on the branch change evidence files only.

Scenario 187202-import-then-place-from-list.qa, run with binaries built from exact checkouts:
- PR code 9aebd956: passes at 1366x768 and 1920x1080 (check_layout clean). Reports say "source at git 9aebd956db".
- Clean main b65afc1a5ff294a17b466a96db153eac1e93f5cf: fails at both sizes, 2 of 2 runs failed (baseline-main-b65afc1a5/). Reports say "source at git b65afc1a5f".
Unit test: parts_imported_after_the_first_look_are_found_without_a_restart
