#!/usr/bin/env python3
"""Fails when an add-on pack under addons/<id>/pack differs from the package the catalogue serves
under the same id and version: the pack changed, the version did not, so people who install from
File > Add-ons > Available get the old content.

  scripts/ci/addon-version-check.py [--report] [--offline-ok] [--index URL_OR_PATH] [ID ...]

The lint job runs it on every pull request with --offline-ok: the first change to a published kit
must raise its version, and later changes pass until that version is published. A catalogue that
cannot be fetched is then a warning, not a failure.

--report is for the nightly run: it lists which published kits are behind main and always exits 0.

The released package carries a [files] table (sha256 per file). The pack's files are hashed the
way the packer does (dotfiles such as .gitkeep are left out) and compared with it. Files only the package has (built
artifacts) are not compared. An add-on that
is not in the catalogue yet, or whose pack version is newer than the catalogue's, passes.
"""
import hashlib, json, os, sys, tomllib, urllib.request, zipfile, io

INDEX = "https://raw.githubusercontent.com/Herepiggypiggypiggy/kopercad-addons/main/index.json"
root = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


def fetch(src):
    if os.path.exists(src):
        return open(src, "rb").read()
    with urllib.request.urlopen(src, timeout=60) as r:
        return r.read()


def pack_hashes(pack):
    out = {}
    for base, dirs, files in os.walk(pack):
        dirs[:] = [d for d in dirs if not d.startswith(".")]
        for f in files:
            if f.startswith(".") or f in ("manifest.toml", "signature"):
                continue
            p = os.path.join(base, f)
            out[os.path.relpath(p, pack).replace(os.sep, "/")] = hashlib.sha256(open(p, "rb").read()).hexdigest()
    return out


def main(argv):
    index_src = INDEX
    report = False
    offline_ok = False
    ids = []
    it = iter(argv)
    for a in it:
        if a == "--index":
            index_src = next(it)
        elif a == "--report":
            report = True
        elif a == "--offline-ok":
            offline_ok = True
        else:
            ids.append(a)
    try:
        index = json.loads(fetch(index_src))
    except Exception as e:  # network, DNS, bad JSON
        print(f"::warning::catalogue not fetched ({e}): add-on versions not checked")
        return 0 if report or offline_ok else 1
    rows = {(r["id"], r["version"]): r for r in index["addons"]}
    bad = 0
    for name in sorted(os.listdir(os.path.join(root, "addons"))):
        pack = os.path.join(root, "addons", name, "pack")
        if ids and name not in ids or not os.path.isfile(os.path.join(pack, "manifest.toml")):
            continue
        man = tomllib.load(open(os.path.join(pack, "manifest.toml"), "rb"))["addon"]
        row = rows.get((man["id"], man["version"]))
        if row is None:
            print(f"{name}: version {man['version']} is not in the catalogue: ok")
            continue
        try:
            zf = zipfile.ZipFile(io.BytesIO(fetch(row["url"])))
            released = tomllib.loads(zf.read("manifest.toml").decode())["files"]
        except Exception as e:
            print(f"{name}: released package not fetched ({e}): not checked")
            continue
        released = {k: v for k, v in released.items()}
        local = pack_hashes(pack)
        # Only files the pack holds are compared: a package may add built files (engine.wasm, generated
        # modules) that are not in the folder.
        changed = sorted(k for k in local if local[k] != released.get(k))
        if changed:
            bad += 1
            print(f"{name}: BEHIND MAIN: the pack differs from the released {man['id']} {man['version']} in {len(changed)} file(s) "
                  f"(e.g. {', '.join(changed[:4])}). Raise `version` in its manifest.toml.")
        else:
            print(f"{name}: same as released {man['version']}: ok")
    return 0 if report else (1 if bad else 0)


sys.exit(main(sys.argv[1:]))
