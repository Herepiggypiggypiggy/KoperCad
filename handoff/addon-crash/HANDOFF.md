# Add-on host crash on Windows (PR #2347)
Cause: the `kopercad.log` host call read the engine memory with `Caller::get_export("memory")`. In wasmi 2.0.0 that goes
through a raw instance pointer (`func/caller.rs`, `unsafe { instance.as_ptr().as_ref() }`) which was invalid when wasmi was
compiled with opt-level 2 in a dev build on Windows: STATUS_ACCESS_VIOLATION on the first log call. Reproduced on Windows CI
with a bisecting probe (log call with fuel only, with get_export, with memory read): crash starts exactly at get_export.
Release builds (thin LTO) did not crash in the probe; Linux never crashed.
Fix: `State.memory` holds the Memory handle once instantiated; the log call uses it (a log line from the start function is
dropped, memory not known yet). Dev profile now optimises wasmi again (`[profile.dev.package."*"]`, pins removed).
Guard: `log_calls_from_calls_loops_and_the_start_function_do_not_crash` (tests/host.rs); red on Windows CI at c5592bad, green after.
Where users meet add-ons: File > Add-ons... and Ctrl+K (Radio panel etc.).
Open: upstream wasmi bug is worth reporting; any other `Caller::get_export` use would hit the same.
