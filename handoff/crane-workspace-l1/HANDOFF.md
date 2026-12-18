# Handoff: crane workspace (L1)

Branch `claude/project-thread-g4c1dd` (from main a289b0af). Code: `crates/novo-app/src/app/addons/crane_workspace.rs` (drawing), `wizard_window.rs` (`workspace` field, `with_workspace`, `current_params`, `all_problems`), `crane_run.rs` (`crane_preview`: runs the same generator as Create without drawing), `crates/novo-addons/src/kit_content/wizard.rs` (`params_unchecked`).

How it works: the preview is made from `params_unchecked` (answers as they are, complete or not) each time the answers change (cached by their JSON). Create still goes through the checked path (`create_workspace` refuses while any answer is wrong). The explain pane shows `Decision` items with a dot: Chosen/Catalogue green, Derived/Calculated/Fixed blue, ToCheck yellow.

Where the user finds it: Ctrl K "Crane project", the Crane project card in the Start centre.

QA: scenarios 28110/28110b (new) and 28100/28100b (rewritten for the workspace; the name field is clicked by coordinates, redo them if the layout moves). Run with `scripts/qa.sh --only crane-workspace` (needs openbox, mesa-vulkan-drivers, libvulkan1, libxkbcommon-x11-0).

Traps: the workspace keys on the generator id; a second wizard with that generator also becomes a workspace. `Panel::show_inside` is deprecated, use `show`. Rail headers scroll into view through `scroll_to_open` (set on the frame after the change).

Privacy: nothing here derives from the original configurator repo. Only feature names from the port plan were used. Provenance list was sent to both screeners before the push.
