# PR 2059 evidence

Source at git be9058c5ee (HEAD.txt). Scenario `186853-pdf-3d-cabinet-picture` at 1366x768 and 1920x1080: pass, 0 findings (layout check included). `51-pdf-options-eplan-files` on the same source: pass at both sizes. The new scenario has no clean-main baseline; the existing dialog gained one checkbox.

- `dialog-*.png`: the Export PDF window with "3D picture of the cabinet" ticked.
- `picture-page.png`: page 11 of the written PDF (before Design checks), 60 dpi.
- Pictures are committed here because the project mount is at its file cap.
