"""Change an open project, take the program away (install over it, or a kill when rehearsing), and
compare what comes back. usage: unsaved.py APP WORKDIR FIXTURE MODE SECONDS_BEFORE [SETUP INSTALLDIR]"""
import json, os, pathlib, shutil, socket, subprocess, sys, time

app, work, fixture, mode, wait = sys.argv[1:6]
work = pathlib.Path(work); work.mkdir(parents=True, exist_ok=True)
project = work / f"plant-{wait}.kopercad"
shutil.copy(fixture, project)

class App:
    def __init__(self):
        portfile = work / f"port-{time.time_ns()}.txt"
        env = dict(os.environ, KOPERCAD_CONTROL_PORT_FILE=str(portfile))
        self.proc = subprocess.Popen([app, "--control"], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        for _ in range(120):
            if portfile.exists() and len(portfile.read_text().split()) == 2:
                break
            time.sleep(1)
        port, token = portfile.read_text().split()
        self.f = socket.create_connection(("127.0.0.1", int(port)), 60).makefile("rw", newline="\n")
        self.send(cmd="hello", token=token)
    def send(self, **req):
        self.f.write(json.dumps(req) + "\n"); self.f.flush()
        return json.loads(self.f.readline())

def count(reply):
    """How many symbols, devices and wires the open project's scene lists."""
    def walk(v, out):
        if isinstance(v, dict):
            for k, x in v.items():
                if isinstance(x, list) and k in ("symbols", "devices", "wires"):
                    out[k] = out.get(k, 0) + len(x)
                walk(x, out)
        elif isinstance(v, list):
            for x in v: walk(x, out)
        return out
    return walk(reply, {})

def labels(tree):
    out = []
    def walk(v):
        if isinstance(v, dict):
            if v.get("label") or v.get("value"):
                out.append((v.get("role"), v.get("label") or v.get("value"), v.get("rect")))
            for x in v.values(): walk(x)
        elif isinstance(v, list):
            for x in v: walk(x)
    walk(tree)
    return out

def dismiss(x):
    for role, label, rect in labels(x.send(cmd="ui_tree")):
        if label == "Dismiss":
            x.send(cmd="click", x=(rect[0] + rect[2]) / 2, y=(rect[1] + rect[3]) / 2)

a = App()
dismiss(a)
a.send(cmd="open_file", path=str(project))
time.sleep(3)
print("after open:", [x[1] for x in labels(a.send(cmd="ui_tree"))][:30])
s = a.send(cmd="scene")
print("scene:", json.dumps(s)[:900])
saved = count(s)
a.send(cmd="key", keys="ctrl+a")
a.send(cmd="key", keys="Delete")
time.sleep(1)
changed = count(a.send(cmd="scene"))
print("saved  :", saved); print("changed:", changed)
if saved == changed:
    print("labels:", labels(a.send(cmd="ui_tree"))[:60])
    sys.exit("FAIL: the change did not happen")
time.sleep(float(wait))
taken = time.time()
if mode == "setup":
    setup, dest = sys.argv[6:8]
    r = subprocess.run([setup, "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", f"/DIR={dest}", "/TASKS=",
                        f"/LOG={work / 'update.log'}"], timeout=240)
    print("setup exit code", r.returncode, "after", round(time.time() - taken), "s")
else:
    time.sleep(10); a.proc.kill()
a.proc.wait(timeout=60)
print("old copy ended")
for base in [os.environ.get("APPDATA"), os.environ.get("LOCALAPPDATA"), os.path.expanduser("~/.local/share")]:
    if base:
        for p in pathlib.Path(base).rglob("*.autosave"):
            print("recovery file:", p, p.stat().st_size, "bytes,", round(taken - p.stat().st_mtime, 1), "s before the take")

b = App()
b.send(cmd="open_file", path=str(project))
time.sleep(3)
tree = labels(b.send(cmd="ui_tree"))
offer = [x for x in tree if x[1] in ("Restore unsaved work?", "Restore", "Discard")]
print("offered:", [x[1] for x in offer])
for role, label, rect in offer:
    if label == "Restore":
        b.send(cmd="click", x=(rect[0] + rect[2]) / 2, y=(rect[1] + rect[3]) / 2)
        time.sleep(3)
back = count(b.send(cmd="scene"))
print("after the restart:", back)
json.dump({"tree": tree}, open(work / f"tree-{wait}.json", "w"))
print("RESULT saved", saved, "changed", changed, "back", back)
if back != changed:
    b.proc.kill()
    sys.exit("FAIL: the unsaved change did not come back")
b.proc.kill()
