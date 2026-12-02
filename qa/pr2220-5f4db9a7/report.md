# PR 2220: custom device creator adds the device to the parts catalog

Code source at git 5f4db9a787ee9af38f1a737ec49458f5388019b0 (HEAD.txt).

Scenario 187901-custom-device-creator-parts-catalog.qa, binaries from exact checkouts:
- PR code 5f4db9a787: passes at 1366x768 and 1920x1080 (S4 note: the window stacks over the menu bar, as the other custom device scenario).
- Clean main 81ff3620f0e84d4fb9ce509302bd0ad0a7406e15: fails at both sizes (baseline-main-81ff3620f/), no Parts catalog tick.
Test: the_creator_can_also_add_the_device_to_the_parts_catalog
