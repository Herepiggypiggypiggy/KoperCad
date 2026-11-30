# Session state fixes: handoff
Done in this branch:
- Zoom and page come back on reopen (settings.saved_views, per file, 20 kept; canvas `set_view`).
- Start screen shows 10 recent cards (was 6).
- Ctrl+S in a read-only project says why.
- F2 with several objects selected refuses ("Select one device first").
- File menu: Open submenu directly under New project, Revisions last.
- New project tile caption now says what happens ("Name it when you save"); the name is asked at first Save.
- A started-with-a-project launch no longer strands a crashed untitled draft: it is moved to the Unsaved list (`shelve_untitled`).
Not changed: missing recent file click already raises an Error toast and forgets the entry (test exists); the `NovoElectric/untitled` data folder name is deliberate (lib.rs LEGACY_DATA_DIR_NAME).
Tests: app/reopen_state_tests.rs, novo-editor view f2 test.
