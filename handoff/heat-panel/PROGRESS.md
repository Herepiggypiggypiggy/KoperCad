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

- 2026-12-16: Heat runs now write lines to the app log (`kopercad.log`): run start (top level, worker threads of logical, enclosure size, devices, openings), every solver stage change with run seconds, each level done (iterations, iterations per second, residual, converged), Cancel asked, worker let go after the grace, run ended (completed, cancelled, failed). Laptop test of 2026-12-16 on main f8d56b1c8 (Quadro P1000, 16 logical processors): Pump station Thorough left Coarse in under a minute and was at Fine 85 % after 15 min; Cancel stopped in about 1 s three times; no "out of date" after finished crane runs. CPU: Fine uses 15 to 25 % of 16 cores. Measured in the cloud (4 cores, release, 50 000 cells): 3.8 it/s on 1 thread, 5.0 on 2 and on 4; per iteration momentum assembly 32 %, pressure 33 %, sweeps 24 %; stack samples of the real Fine run put 11 of 12 in the pressure multigrid smoother (serial Gauss-Seidel). `Smoother::RedBlack` gives 148 s to 132 s (11 %), same answers, as the CFD-E notes said (memory-bound). A real speed-up needs an algorithm change (fewer fine-level pressure sweeps or a looser V-cycle tolerance, restructured momentum assembly), each needing the validation set rerun.
