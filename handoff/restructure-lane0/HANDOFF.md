Branch claude/project-thread-fgjx1p (kopercad), one PR from main, "Restructure, no behaviour change."
Archive: /mnt/project-files/qa-archive/ holds 253 folders, 2,493 files (21 more removed in the main merge of 2026-12-02); non-image files byte-identical, 1,352 images pixel-identical (the mount re-encodes PNG/JPG, so bytes differ).
Kept in qa/: scenarios, fixtures, gates, replay (scenarios use KOPERCAD_AI_REPLAY=qa/replay/...), README.md.
Guard: .github/workflows/qa-evidence-guard.yml runs scripts/check-qa-evidence.sh; PRs created before 2026-12-03 only warn. Separate workflow file, not ci.yml, because #2206 edits ci.yml.
Old references: 51 files under handoff/ and docs/release-notes name qa/pr*/ as history; left as is, qa/README.md and the qa-suite doc say where they went.
Resume: git log on the branch; nothing half-done.
