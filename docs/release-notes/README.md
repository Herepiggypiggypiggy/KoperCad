# Release notes

Where release notes live:

| File | What |
| --- | --- |
| [`unreleased.md`](unreleased.md) | Changes a tester will notice since the last release candidate. Add a line here per change. |
| `v0.1.0-<tag>.md` | One page per release candidate. The release workflows read `docs/release-notes/<tag>.md` into the release body. |
| [`../../RELEASE_NOTES.md`](../../RELEASE_NOTES.md) | The beta overview that ships inside the installer and the zip: what is in the release and what is not. It stays at the repository root because the installer (`packaging/windows/novoelectric.iss`) and `package-windows.yml` copy it from there. |

Do not rename these paths without changing `.github/workflows/set-release-notes.yml`, `package-windows.yml` and the installer script.
