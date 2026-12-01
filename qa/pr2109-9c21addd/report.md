# PR 2109 evidence (source at git 9c21addd6b20f917591458eb1254cdf1028557cc)

Two ad hoc runs at 1366x768 (scripts saved as .qa.txt here; they use /tmp paths and a /tmp CSV with Chinese and Japanese descriptions, so they are not scenarios): KOPERCAD_PROFILE_DIR with and without a fonts folder holding Unifont-JP (already on the build machine, used only to prove the loading). 0 failed, 0 findings, check_layout in both.
Pictures in /mnt/project-files/qa/pr2109-9c21addd/: without a pack the description reads "□□□ Contactor 9 A"; with a pack it reads "接触器 Contactor 9 A", "断路器 Breaker 16 A", "モーター保護 Motor 4 A".
Not run: 1920x1080 (no layout change); the real Noto Sans SC download (blocked in the cloud session): untested script URLs, to run once on Windows. No new committed scenario: a CJK font cannot be committed.
Tests: novo-theme and novo-app lib tests pass; clippy -D warnings clean.
