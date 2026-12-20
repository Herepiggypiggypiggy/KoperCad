# Factory builder lane S4: handoff

State 2026-12-16: PR stacked on S1 (module interface, branch `claude/s1-module-interface-kzbk9d`) and the empty-crate PR 2975. Rebase onto main after they merge.
Code in `crates/novo-site/src/standin/`, data in `crates/novo-site/modules/core/` and `crates/novo-site/templates/`.
Traps: a mapped port must exist in the descriptor (test `mapped_ports_exist_in_the_descriptor_with_the_same_direction`); the long sims run 2 h at 10 ms in debug (about 10 s); the E-stop starts open, so every run needs one reset pulse; commit author KoperVonk.
