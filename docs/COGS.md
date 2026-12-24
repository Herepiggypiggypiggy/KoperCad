# Cogs: custom device behaviour

A **cog** says how a device behaves in the live view. It is a `.cog.toml` file that binds the device's
terminals to the inputs and outputs of a Structured Text program. Safety relays, timed relays, phase
monitors, ATS controllers, boiler sequencers and anything with a fault output can be simulated this
way, and devices that behave the same share one file.

The idea and the file format come from the GitHub user **thetooth**, who suggested custom device
models on top of the PLC simulator. Thank you.

Where you find it: **Simulate > Cogs: device behaviour** (Ctrl+K "cogs"). Select a device, press **Use** on a
cog, run live (Shift+L). The window lists the cogs, shows what each running cog senses and does
(`in`, `out` and the program's variables) and names what is wrong with a cog or a device.

A cog is a simulation aid. It is not a safety function, not a category or PL/SIL evaluation and not a
certification of the device it imitates.

## The file

```toml
[behavior]
kind = "plc_program"
program = "pnoz-x3p.st"            # a .st file inside the cog's own folder

[behavior.inputs]                  # bits the program reads (%IX)
"%IX0.0" = { sense = "powered", terminals = ["A1", "A2"] }
"%IX0.1" = { sense = "external_paths_closed", pairs = [["S11", "S12"], ["S21", "S22"]] }

[behavior.outputs]                 # bits the program writes (%QX)
"%QX0.0" = { action = "switch_contacts", pairs = [["13", "14"]], rest = "open" }
"%QX0.2" = { action = "drive_potential", terminal = "Y32", source = "Y31", reference = "Y30" }

[behavior.params]                  # optional: numbers and switches the program declares as variables
delay = 3                          # a TIME variable takes seconds
```

- `powered`: the two terminals carry two different potentials (a coil supply, a status supply).
- `external_paths_closed`: every pair is joined outside the device, through closed contacts or wire. The
  device's own contacts never count, so a relay cannot hold itself closed by its own output.
- `switch_contacts`: the output bit is the contact position, closed when the bit is TRUE. `rest` is where the
  contacts sit until the program has scanned once and after a program fault. The contact is a pole of the
  device's symbol when it draws one, otherwise the cog joins the two pins itself (block symbols and custom
  devices draw no contacts).
- `drive_potential`: while the bit is TRUE and `reference` carries a different potential than `source`, the
  `terminal` carries the potential of `source`.
- `params`: set the program's variables of that name before it starts. A device overrides one with the
  property `sim.cog.param.<name>`, so one cog serves devices set to different times.

A device uses a cog through its property `sim.cog` (the cog's file name). The project keeps a copy of every
cog it uses, so it runs on another computer without your cogs folder. Your own cogs live in
`%APPDATA%\KoperCAD\cogs` (Open folder in the window); **Add examples** copies the shipped ones
(`safety-relay-2ch`, `pnoz-x3p`, `on-delay-relay`, `phase-monitor-relay`, `ats-3p`).

A cog reads its inputs from the circuit as it was at the end of the last step, scans once and puts its
outputs back, like a real controller: one scan of delay. The program runs once per frame with the frame
time (at most 100 ms per scan).

## The PNOZ X3P sample

`pnoz-x3p` is the sample from the feedback, unchanged: dual channel, monitored start. The relay starts only
after a healthy scan with the start loop open; a start loop that is closed before the channels are healthy
does not start it. Tests: `crates/novo-sim/tests/it/cog.rs`; real-app scenarios 24800 to 24802.

## The built-in safety relay

A device with the two-channel safety relay symbol (`iec/safety/relay`) that names no cog of its
own runs a built-in model, so a drawn e-stop circuit works in the Live view without any file. The
model is a cog itself (`crates/novo-sim/src/cog/builtin/`), so it runs in the same sandbox.

- Channels S11-S12 and S21-S22 must both be closed, and the supply A1-A2 present.
- Reset: the loop on S34 (the reset button, and the feedback contacts of the output contactors in
  series) must close while the relay is ready and open again. It starts on the release. A loop
  already closed at power-up, or closed while a channel was open, starts nothing, and a stop never
  restarts by itself.
- Discrepancy: one channel open while the other stays closed for longer than the discrepancy time
  (parameter `discrepancy`, 0.5 s) locks the relay out, as does a short between S11 and S21. It
  clears only when both channels are open together.
- Contacts 13-14 and 23-24 and 41-42 follow the relay at once. Contacts 33-34 drop after the
  parameter `stop_delay` (stop category 1, 0 s by default). Set both on the device as
  `sim.cog.param.<name>`.
- To use your own behaviour, name a cog on the device; to switch the model off, name any cog that
  does not exist.

A simulation aid for learning and checking a drawing, not a certified safety function.

## Untrusted input

Cog files and programs are shared between people. What protects the person who opens one:

- The program runs in the built-in interpreter, which has no file, network, clock or process access. There is
  no function to call for any of them.
- A scan is stopped after 10,000 statements and a loop after 1,000 rounds; a stopped program lets go of its
  outputs (they return to `rest`) and the window says why. At most 64 cogs run at once.
- Sizes are capped before anything is parsed: 32 KiB of TOML, 64 KiB of program, 256 variables, 64
  bindings, 16 pairs per binding, nesting and expression size as the interpreter limits them.
- The TOML is read strictly: unknown keys, kinds, senses, actions, a non-canonical or word address, a
  terminal name outside letters, digits and `_ + - . /`, or a program that uses an address the cog does not
  bind are all errors, with the reason shown next to the cog.
- `program=` is a relative path of plain names that stays inside the cog's own folder: no absolute path, no
  `..`, no drive letter or backslash, no hidden or reserved Windows names, `.st` only. Loading also refuses
  symbolic links on the way and checks what the disk resolves to again. Each file is opened once and judged
  from the open handle (kind, size), and the path must still name that same file afterwards, so a swap
  while loading is refused. A file with a second name (a hard link) is refused too: the link count of the open file is read
  (`GetFileInformationByHandle` on Windows, the one `unsafe` call of the feature, in `cog/files.rs`).
- A cog that came inside a project does not run until you press Allow in the Cogs window (it opens by
  itself). A copy identical to one in your own cogs folder needs no question. Allowing is remembered by the
  SHA-256 of the two texts in `trusted.txt` in your cogs folder, so a changed copy asks again.
- Parser nesting is limited to 100 levels, tested on a 1 MiB stack (the Windows main thread).

Engine: `novo_sim::cog`. App: `crates/novo-app/src/app/cogs`.
