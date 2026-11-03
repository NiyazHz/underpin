"""Step 5b: record the conclusions of agent A (conclusions.json) in the replay ledger.

A returns [{id, text, auf, regel, verfall?}] (German keys as in the recorded run: auf = premises as #n or
conclusion id, regel = rule, verfall = expiry). Recorded as claim --on and derive (with --expiry, e.g. until:<date>
for "active ≤ 30 days"; the run used the old spelling bis:<date>, which is mapped). Afterwards every conclusion
carries its quipu number `nr`.

Usage: uv run --no-project python -I demo1/record_conclusions.py <quipu binary> data/demo1/archive data/demo1/ledger demo1/conclusions.json
"""
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import facts as F  # noqa: E402
from record_facts import quipu  # noqa: E402


def expiry(v):
    return "until:" + v[4:] if v.startswith("bis:") else v


def main(binary, archive, ledger, file):
    env = {**os.environ, "QUIPU_NOW": F.K["t0"], "QUIPU_ARCHIVE": str(pathlib.Path(archive).resolve()), "QUIPU_AUTHOR": "demo1-agent-a"}
    concl = json.loads(pathlib.Path(file).read_text())
    nr = {}
    for f in concl:
        on = [nr.get(a, a) for a in f["auf"]]
        c = quipu(binary, ledger, env, "claim", f["text"], "--on", ",".join(on), "--topic", "conclusion")
        nr[f["id"]] = f"#{c['nr']}"
        args = ["derive", nr[f["id"]], "--rule", f["regel"]]
        if f.get("verfall"):
            args += ["--expiry", expiry(f["verfall"])]
        quipu(binary, ledger, env, *args)
        f["nr"] = c["nr"]
    pathlib.Path(file).write_text(json.dumps(concl, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(concl)} conclusions recorded")


if __name__ == "__main__":
    main(*sys.argv[1:])
