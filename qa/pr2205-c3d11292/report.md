# PR 2205: database and text parts imports record their file name and date

Code source at git c3d11292c084d1f1390b8dc9c8e54a21e779e664 (HEAD.txt).

Scenario 187701-eod-import-records-its-file.qa, binaries from exact checkouts:
- PR code c3d11292c0: passes at 1366x768 and 1920x1080 (the Review queue says invented-articles.eod; S4 layout note at 1920 only, not blocking).
- Clean main d2f5ffe31c3f5b7bba0ab20b624dadbdedd178b6: fails at both sizes (baseline-main-d2f5ffe31/).
Test: eplan_ui_tests::a_parts_database_is_read_on_a_worker_merged_by_maker_and_the_names_are_kept
