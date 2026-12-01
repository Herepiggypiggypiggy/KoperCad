# Custom enclosures and plate fit: handoff

Branch `claude/project-thread-ig9amp`. Code: `crates/novo-layout/src/sizing.rs` (EnclosureSize wall/ip, EnclosureKind, CSV columns 9 and 10), `model.rs` (device_size fallbacks, `move_to_new_cabinet`), `crates/novo-app/src/app/{sizing,enclosure_pick,cabinet}.rs`.
Where the user finds it: Cabinet > Size the enclosure > Enclosures window (Add type...), New cabinet card list, Place all banner buttons.
IP is now in `EnclosureSpec.ip` (stored as `encl.ip`), shown in the card title and as a heat size line ("Protection IP66: a fan or grille opening lowers it."). No vent-versus-IP check yet. Old CSV files without the new columns still read. Heat-interior thread: no files shared with it.
Resume: `cargo test -p novo-layout`, `cargo test -p novo-app sizing cabinet enclosure`.
