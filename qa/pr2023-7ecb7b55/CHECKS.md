Scenarios 2823-macro-wires-numbered and 2824-feed-menu-and-free-wire, program built from git 7ecb7b5576 (HEAD.txt; source at git 7ecb7b5576915cc70e92cda99470f056600a8d85).
Sizes 1366x768 and 1920x1080: 0 failed, 0 findings. check_layout: ok at both sizes in both scenarios.
Baseline on clean main (before this change): the same pre-existing failures as on the branch in 1146, 223/224, 310, 7374, 99/99b (scenario drift, not touched here); 2824 fails on main and passes on the branch; 2823 passes on both (its numbers show in the shot).
Tests on this head: cargo test for novo-editor, novo-terminals, novo-app all pass; fmt and clippy -D warnings clean; full workspace tests passed on the previous merge of main.
