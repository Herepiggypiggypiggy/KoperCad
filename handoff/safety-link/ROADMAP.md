# Safety function link (build thread 1 of the safety circuit research)
Scope: functions know their input, logic and output devices from the drawing; DC and category from the wiring; B10d from device data (existing); function sheet in handover (existing, lists devices and where drawn).
Done: `novo_checks::safety_link::propose/missing`, Check > Safety functions > From drawing; fields series_devices, feedback, test_interval_days, fault_exclusions; `SafetyFunction::limits()` gives the PL cap and "Limited by" lines (shown in the window, Issues and the report).
Next: follow inputs through terminals and PLC safe inputs; guard locking and STO outputs; DC from relay data sheet part keys; re-propose when the drawing drifts (compare bound tags to wiring); fault exclusion field.
Open: relay data (cross-monitoring DC, max fuse) as part properties.
