# Lane 5d handoff

Branch for PR 1: claude/project-thread-tv8yig (repo kopercad), from main 8465815. Throwaway golden script: golden/golden.sh (usage: golden.sh <binary named kopercad-cli> <outdir>; needs /tmp/5d/example.kopercad = Motor starter example written by a temporary example in novo-tests that calls `novo_tests::motor_starter::motor_starter` and `Session::create`; not committed).
How to prove G5: build main and the head, copy each binary to a dir as `kopercad-cli`, run golden.sh on both, `cat files.sums run.sums | sha256sum` must match. PDFs, xlsx, .kopercad, .aml are size-only (timestamps); main-8465815 sums are in golden/.
Layout after PR 1: src/lib.rs (docs, exit, Failure, run, dispatch), src/cli.rs (clap), src/commands/{mod,calc,check,commissioning,import,info,manual,query,revisions}.rs, src/commands/export/{interchange,pdf,plate,reports}.rs. Other subcommand files (addons, audit, eplan, macros, parts, testuser, qa) unchanged except `use crate::commands::{print, read}`.
Traps: Cli derive attribute spans lines (`#[command(` multi line); struct fields used across modules are pub(crate).
Next: PR 2 qa.rs split (see ROADMAP).
