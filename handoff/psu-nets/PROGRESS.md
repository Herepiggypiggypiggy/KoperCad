2026-12-07 07:08 UTC thread started from reporter feedback
2026-12-07 08:20 UTC symbols, naming, check, refresh built; workspace tests green
2026-12-07 09:20 UTC PR 2514 opened; real app showed templates did not declare outputs, a drawn +24V feed was refused, transformer L- read as live: all fixed
2026-12-07 09:45 UTC Inspector got Output voltage and Secondary voltage; QA 249006
2026-12-07 10:00 UTC five real-app passes green at 1366x768 and 1920x1080 (pass 1 pins, 2 naming, 3 alert and typed voltage, 4 all, 5 clean checkout of 3fe88e88)
2026-12-07 11:00 UTC coordinator gaps closed: wire list Potential column is sized to the longest net name (seen complete at 1366x768); the minus rail of a dual supply is labelled and drawn "DC -" (new conductor look), M stays "0 V"; guard run on clean main 4140315b: 249001, 249003-249006 fail there, 249002 passes (fixture stores the names; comment corrected); evidence rebuilt from the final head in qa/pr2514-<sha8>/ (the newest folder, see its HEAD.txt)
