# Heat panel: progress

- 2026-12-07: PR 1 built. Vents window removed, private undo removed, `sim_section` in the UI kit.

- 2026-12-08: step 1 (3D panel) merged as #2536. Step 2: the same panel in the Cabinet, Heat strip row removed, rail
  jump to 3D removed, lesson buttons scroll into view, QA 2540. Next: quiet legend states, kit migration.

- 2026-12-14 (laptop findings): (1) A finished level no longer stays on screen at its last percentage while the next
  level meshes: `heat::run::Event::LevelDone` clears the progress, so the panel names the stage ("meshing", "building
  the flow model"). Each level has a wall budget (Coarse 180 s, Medium 420 s, Fine 900 s), so Thorough can take 25 min.
  Not reproduced in the cloud: Pump station Thorough runs Coarse in 15 s, Medium in 98 s. (2) "Out of date" after a
  finished run not reproduced (crane example, with an add-on installed after the run). `forget_results` now also clears
  `cancel_at`. (3) The 3D triangle on examples was the previous project's flag: `FlagUi::forget_project` in
  `document_replaced`; guard QA 28910. EMC example warnings are by design (README). Open: the 2-minute "Stopping..." on
  the showcase airflow cabinet and the stalled Pump station run need the laptop's app log.
