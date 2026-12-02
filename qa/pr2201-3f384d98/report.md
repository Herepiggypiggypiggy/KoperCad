# PR 2201: a user catalog with an unreadable part names the part

Code source at git 3f384d988aac17bc83426c333a491df5931b5877 (HEAD.txt).

Scenario 187501-catalog-error-names-the-bad-part.qa, binaries from exact checkouts:
- PR code 3f384d988a: passes at 1366x768 and 1920x1080 (S4 layout note at 1920 only, not blocking).
- Clean main 511e6638f755c643cf600b384d03fcf2155e3fb7: fails at both sizes (baseline-main-511e6638f/).
Test: a_catalog_with_one_unreadable_part_names_that_part
