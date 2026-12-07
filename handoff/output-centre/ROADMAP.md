# Output centre (T12 Reports and output): roadmap

Scope: the Export centre as the one place that knows what the project writes and where it went; generated pages; TOC titles. Not in scope: contents of IEC 61439 documents (norms lanes B/E).

Done (PR 1): output log engine (`novo_workflow::outputs`), per-project log in user settings, result line and last-output per tile, recent list, per-project output folder, TOC titles for generated pages.
Next: generated pages stale marker in the tree; centre class (full-canvas) once window2 centre exists; delivery-set targets (handover, workshop) honouring the chosen folder; auto-refresh option for generated pages.
Open: handlers that ask for their own file dialog ignore the chosen folder (only PDF and spreadsheet exports use it).
