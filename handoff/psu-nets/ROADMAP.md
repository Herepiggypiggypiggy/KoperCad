# PSU and transformer output nets

Scope: functional output pins (L+, M, L-), IEC 61666 net names, voltage from device then part, information alert when none. Reporter feedback relayed by the owner 2026-12-07.

Done (PR 2514): pins and two centre-tap symbols; names `-T1:L+`; `novo_wiring::sources` (declare_symbols, refresh, yield_on_net, pending); check `PowerConverterVoltage`; Inspector Output/Secondary voltage; templates, circuits and macros declare outputs; EPLAN map rows.

Next, if wanted: shorter potential display name in the wire list (long tags truncate); legend text for a negative rail ("0 V"); per-rail voltage override for dual rails; a Potential kind for a DC midpoint (needs WS-02).
