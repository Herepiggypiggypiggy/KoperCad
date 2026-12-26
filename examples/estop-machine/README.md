# Machine with emergency stop (example)

A small machine with a two-channel emergency stop, a safety relay and two contactors that feed back to the relay.

Where to find it in the app: press Ctrl+K and type "Open example: safety machine", or open it from the example list on the start page.

What it shows:

- Two-channel emergency stop -S0 into safety relay -K1, with reset button -S1 in the start loop.
- The motor protection breaker's make contact feeds the safety relay, so a trip needs a new reset.
- Contactors -K2 and -K3 in series in the motor feed, their auxiliary contacts in the relay feedback loop.
- Relay monitoring contact 41-42 driving the red lamp -H1 ("Stopped").
- The control circuit comes from the macro `estop-safety-relay`.
- A stored safety function (Safety window) with illustrative values: category 3, DC 90 %, required PL d. It meets PL d here. Lessons can change it.

Limits:

- The values are illustrative and no safety claim is made. This is a calculation aid.
- This example has no walkthrough yet: the live view gets a built-in safety relay model in a separate change (PR 2990), after which a walkthrough can be added.
- Gates G-sim, G-visual and G-cabinet are partial; see `example verify estop-machine`.
