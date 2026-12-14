2026-12-09 15:30 UTC thread started; script, doc and handoff written; not run on Windows yet
2026-12-09 17:20 UTC Install mode fixes: -Installer, public KoperCAD-setup.exe via workflow_dispatch on main, INS-03..07 skipped when INS-02 fails (laptop run 20261209-181440 tested nothing).
2026-12-09 15:05 UTC PR 2676 merged. First real Windows Quick run (main a1e9816): QA runner did not set KOPERCAD_PROFILE_DIR on Windows so state leaked between scenarios; APP-01 regex matched the adapter list; results folder on network Documents; font pack no retry. Fix PR opened.
2026-12-10 11:30 UTC Installer workflow: bounded waits in the update-over-running-copy step (runs hung 38 and 73 min despite timeout-minutes).
