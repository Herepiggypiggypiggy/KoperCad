# PR 2059 evidence

Source at git a22205d456 (HEAD.txt). Scenario `186853-pdf-3d-cabinet-picture` run at 1366x768 and 1920x1080: pass, 0 findings (layout check included). `51-pdf-options-eplan-files` (the existing dialog scenario) re-run on the same source: pass at both sizes. The new scenario did not exist on main, so there is no regression baseline for it; the only change to the existing dialog is one added checkbox.

- `dialog-1366x768.png`, `dialog-1920x1080.png`: the Export PDF window with "3D picture of the cabinet" ticked (the app is the Linux build under Xvfb and lavapipe).
- `picture-page.png`: page 11 of 12 of the written PDF (the page before Design checks), rendered with pdftoppm at 60 dpi.
- Pictures are here, not on the project mount, which is at its file cap.
