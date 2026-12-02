# What uses the network

KoperCAD works offline. These four things use the network, each only when you use it. About (Help > About) lists the same four.

| Feature | What is sent | To where | Off or on |
| --- | --- | --- | --- |
| Ask Claude | Your question and the project data it needs to answer | Anthropic, with your own key | Off until you enter a key and ask |
| Send datasheet (in Ask Claude) | The datasheet file you pick | Anthropic, with your own key | Only when you press Send datasheet |
| Check for updates | Nothing from your project; a request for the release list | GitHub | Only when you press the button |
| TraceParts lookup | Part numbers you look up, with your TraceParts tenant id and key | api-gateway.traceparts.com | Off until a key is saved (or set in `KOPERCAD_TRACEPARTS_TENANT` and `KOPERCAD_TRACEPARTS_KEY`) |

The TraceParts key is kept per user in `%APPDATA%\KoperCAD\traceparts.json`, never in a project, the catalog, a library bundle or the repository. It is plain JSON, not encrypted: the Windows per-user store (DPAPI) needs `unsafe` calls, which this workspace denies, so for now the file relies on the profile's access rights. Setting the two environment variables keeps the key off disk.

Links to supplier pages (for example "Get parts from supplier") open your own browser; KoperCAD itself does not call those sites.

Not part of KoperCAD, and not one of the four: the script `scripts/install-font-pack.ps1`, which you run yourself, downloads the optional fonts (Noto Sans SC for CJK by default, Noto Sans Hebrew with `-Pack Hebrew`, Noto Sans Arabic with `-Pack Arabic`, Noto Emoji with `-Pack Emoji`, each with its licence) from github.com. KoperCAD itself never downloads a font; it only reads `.ttf`, `.otf` and `.ttc` files from `%APPDATA%\KoperCAD\fonts`.
