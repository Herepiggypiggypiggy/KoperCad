2026-12-08 09:50 UTC measured baseline, sharded Linux/Windows tests, nextest on Windows, shared Windows cache; PR pending
2026-12-08 13:10 UTC PR 2579 final shape: Linux 3 shards, cfd 4, Windows main 3, Windows PR 2, debuginfo 0, shared Windows cache saved by main only; ready for review
2026-12-08 13:10 UTC added --no-tests=pass to every nextest run (empty shard must pass); ruleset ProtectMain lists no required status checks
2026-12-09 20:58 UTC speed-budget autosave step now median of 5 saves (one-off disk stalls of 125-458 ms vs 6-11 ms normally; PR)
