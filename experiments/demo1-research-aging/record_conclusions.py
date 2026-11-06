"""Step 5b: record the conclusions of agent A (conclusions.json) in the replay ledger.

A returns [{id, text, on, rule, expiry?}] (on = premises as #n or conclusion id). The recorded run used the
German keys auf/regel/verfall of the original prompt; both are read. Recorded as claim --on and derive (with --expiry, e.g. until:<date>
for "active ≤ 30 days"; the run used the old spelling bis:<date>, which is mapped). Afterwards every conclusion
carries its underpin number `nr`.

Usage: uv run --no-project python -I experiments/demo1-research-aging/record_conclusions.py <underpin binary> data/demo1/archive data/demo1/ledger experiments/demo1-research-aging/conclusions.json
"""
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import facts as F  # noqa: E402
from record_facts import underpin  # noqa: E402


def expiry(v):
    return "until:" + v[4:] if v.startswith("bis:") else v


def premises(f):
    """Premises of a conclusion: `on`, or `auf` in the recorded German run."""
    return f.get("on", f.get("auf", []))


def main(binary, archive, ledger, file):
    env = {**os.environ, "UNDERPIN_NOW": F.K["t0"], "UNDERPIN_ARCHIVE": str(pathlib.Path(archive).resolve()), "UNDERPIN_AUTHOR": "demo1-agent-a"}
    concl = json.loads(pathlib.Path(file).read_text())
    nr = {}
    for f in concl:
        on = [nr.get(a, a) for a in premises(f)]
        c = underpin(binary, ledger, env, "claim", f["text"], "--on", ",".join(on), "--topic", "conclusion")
        nr[f["id"]] = f"#{c['nr']}"
        args = ["derive", nr[f["id"]], "--rule", f.get("rule", f.get("regel"))]
        if f.get("expiry", f.get("verfall")):
            args += ["--expiry", expiry(f.get("expiry", f.get("verfall")))]
        underpin(binary, ledger, env, *args)
        f["nr"] = c["nr"]
    pathlib.Path(file).write_text(json.dumps(concl, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(concl)} conclusions recorded")


if __name__ == "__main__":
    main(*sys.argv[1:])
