# Number feeds (Shift+N)

Command `feeds.number`, key Shift+N on the canvas. Select potential feeds, press it: they are named
L1; L1 L2; L1 L2 L3; L1 L2 L3 PE (four, no N); L1 L2 L3 N PE (five); more than five continue L4.. before N, PE.
DC (all selected feeds DC): L+; L+ M; L+ M PE; L+ L- M PE; five or more DC feeds are refused.
Order: page by page, left to right, or top to bottom when the feeds sit in a column. One undo step.
Code: `novo_wiring::potential::{feed_set, number_feeds}`, `Editor::number_feeds`, app `number_feeds`
(app/potentials.rs). Found in: Shift+N, right-click a feed (Number feeds), Ctrl+K, Edit > Numbering centre.
Open: the 114-run QA gate and a screenshot scenario were not run in the cloud session.
