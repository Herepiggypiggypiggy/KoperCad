# PR 2085 evidence

Source at git 7abdb368d9e8b4ad1a77af69f9ad66193e29f066 (HEAD.txt). Debug build, Linux Xvfb, software Vulkan, Controllers add-on built from this tree.
Scenarios 639, 1580, 1581/1581b at 1366x768 and 1920x1080: all pass (reports in run-639, run-1580, run-1581), check_layout clean.
Before (main f5d6be0, role A): 639 fail both sizes (clipped text), 1580 fail (add-on target, wizard buttons off screen), 1581 fail (add-on missing).
Unit/CLI tests: cargo test -p novo-plc -p novo-controller -p novo-parts -p novo-cli green.
