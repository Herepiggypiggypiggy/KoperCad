# Roadmap: Claude lays out the cabinet
1. DONE `build_cabinet` (intent in; Cabinet engines place, heat-aware, ducts, door; wires routed) and `view_cabinet` (picture + problems).
2. DONE cabinet score (placement, layout problems, wire runs) and 3 new benchmark prompts (cabinet-door-pilots, cabinet-fix-the-heap, cabinet-hot-and-cold; cabinet-for-starter now scored).
3. NEXT real-model benchmark run (`--bench --real`, needs an API key) and tune tool descriptions from the transcripts.
4. NEXT move the headless Place all planning (`plan`, plate choice) from novo-app/cabinet_rules.rs into novo-layout so app and Claude share one copy (lane 4 owns novo-app).
5. NEXT heat check inside build_cabinet (call novo-thermal margin and re-plan once when a device is over its limit); cable entry points.
