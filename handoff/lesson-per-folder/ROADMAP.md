# Roadmap: lesson files per folder

Goal: a new or changed lesson touches only files in its own folder, so lesson PRs and batches never conflict on shared lists.

- [x] Per-lesson claims, ratchet row, quality allow-list, path slots, programme membership.
- [x] Programmes and paths as one file each; courses as one file each.
- [x] Claims test modules found by build.rs.
- [x] Real `git merge` proof of two parallel lessons.
- [ ] A new shipped example still needs an arm in `learn/mod.rs` : make that a registry if it starts to conflict.
