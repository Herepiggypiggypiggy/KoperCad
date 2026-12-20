# Handoff: safety-link
Branch claude/project-thread-udlbdc. Code: crates/novo-checks/src/safety_link.rs, tests/safety_link.rs, button in crates/novo-app/src/app/safety/functions.rs.
Rules: relay = symbol key safety/relay*; inputs = stop devices wired directly to S1x (ch1) and S2x (ch2); outputs = coils reached from numeric pins over contacts/fuses/terminals (3 hops); feedback = break contact of the contactor in a chain from S34/Y/X nets.
Defaults (cautious): two-channel input cat 3 DC 60 %; one channel cat 1 DC 0; monitored 2 contactors cat 4 DC 99 %; unmonitored cat 3 DC 0.
Traps: break contact keys are `nc` and `*_nc`; classify() in standards/symbols.rs is pub(crate). B10d still must be on devices or parts, else rating says so.
