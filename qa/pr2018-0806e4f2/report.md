# QA evidence, PR 2018, source at git 0806e4f2880b6a6909aaeb1576cca199b7ac1bdd

Program built from this source (debug, Linux Xvfb, software Vulkan). Sizes 1366x768 and 1920x1080. Pictures: /mnt/project-files/qa/pr2018-0806e4f2/ (not committed).

Passing at both sizes (check_layout run in each):
06-fixture-eplan-import (was failing on main: Import button was out of reach), 2422-pin-offer-dont-ask, 700-parts-add-cad-files, 701-parts-bmecat-etim-prices, 703-parts-cad-reading, 18640-parts-get-from-supplier, new 186710-parts-esc-search-and-custom-device-menu, new 186711-dxf-background-lists-skipped.

Docked-pane regression sweep (pane code changed): 1120, 1135, 1136, 1140, 1142, 1143, 1144, 1145, 1147, 1151, 1851 pass at both sizes (1136 and 1142 crashed once at 1920 under 4 parallel runs and passed on rerun alone).
1146-terminal-edit-docks-folds-and-cancels fails at 1366x768 on clean main 426b03b3 exactly as on this head (a lesson card stacks above Rename terminals and the click at 1061,72 folds the wrong pane). Not caused by this PR.

check_layout notes (S4, dialogs and docks stacked on purpose): looked at the pictures, nothing cut off.
Unit tests: novo-app lib 2419 pass, novo-parts, novo-workflow, novo-interop pass. fmt and clippy -D warnings clean for novo-app, novo-parts, novo-workflow.
