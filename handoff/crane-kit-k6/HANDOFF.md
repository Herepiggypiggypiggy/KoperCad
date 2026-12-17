# K6 crane kit packaging: handoff

Done (PR from `claude/crane-kit-packaging`): `addons/crane-kit/` skeleton (manifest header, LICENSE, empty `pack/data/<kind>/`
folders), `scripts/build-crane-kit-addon.sh` (generates `[[contribute]]` from files found, so content threads never touch the
manifest), `scripts/gates/crane-kit.sh` (reproducible pack, install into a throwaway store, never bundled), CI job `crane kit add-on`.

Open: publish only once K1-K5 content exists; catalogue repo needs `addons/crane-kit/README.md` (its check requires it for index rows);
`publish.yml` there runs `scripts/build-<id>-addon.sh` and works as is (needs Actions, the owner to run it); signing key still missing
(unsigned until then); gate has no example gates/scorecard yet (K9 adds the extra example root).
