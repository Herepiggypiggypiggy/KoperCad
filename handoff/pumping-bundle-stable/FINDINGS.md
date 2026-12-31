
## 12-31 (4823, strict C point 10, follow-up)
- process.rs does not ask when a station has no start or stop switch, which every station now waits for (Reset and Start). Not done in 4823; the coordinator moved it to a follow-up.
- The new line "One machine is left out: ..." in the process windows (process_window.rs) has no test of its own.
