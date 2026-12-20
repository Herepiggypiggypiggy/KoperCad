# Output centre (T12 Reports and output): roadmap

Scope: the Export centre as the one place that knows what the project writes and where it went; generated pages; TOC titles. Not in scope: contents of IEC 61439 documents (norms lanes B/E).

Done (PR 1): output log engine (`novo_workflow::outputs`), per-project log in user settings, result line and last-output per tile, recent list, per-project output folder, TOC titles for generated pages.
Done (PR 2): stale marker in the centre (generated pages are live and never stale; what goes stale is a written file), Save dialogs of export commands start in the chosen folder.
Done (PR 4): centre class for the six tile centres.
Next: other full-focus tasks (library manager, learning) onto the centre class; centre class (full-canvas) once window2 centre exists; delivery-set targets (handover, workshop) honouring the chosen folder; auto-refresh option for generated pages.
Open: dialogs that open in a later frame (ask_* handlers) do not get the chosen folder; only Save dialogs inside the running export command do.
