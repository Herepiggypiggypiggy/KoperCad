# Handoff: Windows test automation

Branch claude/project-thread-r0wtxw, repo kopercad. Files: scripts/windows-test.ps1, docs/testing/windows-test.md.
State: written, never executed (no PowerShell or Windows in the cloud box). Expect first-run fixes: the QA runner on Windows is "not verified" (docs/testing/qa-suite.md), the graphics-adapter log line match, the Excel COM step, Install mode registry keys (AppId in packaging/windows/novoelectric.iss).
Resume: run `powershell -ExecutionPolicy Bypass -File scripts\windows-test.ps1 -Mode Quick` on the PC, read summary.md, fix the script. Download source is the latest-build branch (kopercad-latest.zip, BUILD_INFO.txt).
Traps: Install mode touches the real per-user install (guarded by -IAcceptReplace). Never run elevated.
