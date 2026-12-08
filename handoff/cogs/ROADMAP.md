# Cogs roadmap

Scope: custom device behaviour models ("Cogs") that run on the PLC simulator in the live view. Requested by user `thetooth` (PNOZ X3P sample).

Done: spec (strict TOML), model, sandboxed engine (`novo-sim/src/cog`), live integration, Cogs window (Simulate > Cogs), five example cogs, docs/COGS.md, security review and fixes, QA scenarios 24800-24802.

Next: verification rounds 3-5 on the exact PR head; confirmation prompt before first run of a foreign embedded cog (F5); hard-link/TOCTOU hardening (F9); `open_folder` child reaping (F10); Windows parser stack depth test.

Open: heat/airflow-style cogs for timed relays and boiler sequencers are covered by examples only for on-delay, phase monitor and ATS.
