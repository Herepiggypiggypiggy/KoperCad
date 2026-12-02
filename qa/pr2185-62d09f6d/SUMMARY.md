# PR 2185 evidence: CLI exports list the machine the options choose

Source at git 62d09f6de5b84fd393b2a108733eba94a5ed06f6 (see HEAD.txt). Command line only.

`cargo test -p novo-cli --test cli exports_list_the_machine`: ok. Over qa/fixtures/machine-options.novo the fixture's current choice leaves devices out; `export devices` lists every kept device and none of the left-out ones. On main it lists all devices, so the guard fails there (REP-104: app 8, CLI 11). Clippy -D warnings clean for novo-cli.
