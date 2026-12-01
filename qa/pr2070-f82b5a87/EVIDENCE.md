# PR 2070 evidence

Built and run from a clean tree at git f82b5a87d7 (HEAD.txt; both reports name it). That commit's code is identical to 0718c4f41b: it differs only by the earlier evidence folder under qa/. The first run of this evidence came from an uncommitted tree and was replaced.

- `report.md`, `summary.md`: scenario `186871-print-preview-3d-picture`, 1366x768 and 1920x1080, pass. Its S4 note (3 control pairs, the dialog over the app) is also reported by the regression scenario below.
- `report-21-print-preview.md`, `summary-21-print-preview.md`: regression `21-print-preview`, pass at both sizes.
- `preview-*.png`: the preview on paper 11 of 12, the 3D page with its image and caption.
- Pictures are committed here because the project mount is at its file cap.
