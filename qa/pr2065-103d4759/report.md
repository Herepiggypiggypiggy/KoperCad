# PR 2065 evidence, head 103d475995a7260781750d5cae292ceb6f98a4c3

Source at git 103d47599 (the app was built from this exact head). Window sizes 1366x768 and 1920x1080; `check_layout` is in every scenario.

| Scenario | Sizes | Result |
|---|---|---|
| 186723 "no K1" cards and the detail pane draw the contact symbol | 1366x768, 1920x1080 | pass |
| 186724 Parts window opens under the menu bar, Quality tab has its "?" | 1366x768, 1920x1080 | pass |

Pictures are in `shots/`. The refusal-toast rule and the child-row symbol have unit tests (`refusal_toast_tests`, `a_child_of_a_device_is_pictured_by_its_symbol`); `novo-app` lib tests pass (2489) and clippy `-D warnings` is clean.

The only S4 notes ("controls may overlap") are the Parts window over the left tool rail, which is the window's existing position; the window no longer covers the menu bar.
