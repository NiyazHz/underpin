"""Exploratory (NOT preregistered): quality tier of the evidence.

Question: after the last edit, did a test from the module that contains the hidden
FAIL_TO_PASS tests run successfully? Module derived from report.json:
pytest names -> file path, Django names -> module path, else unknown (e.g. sympy).

Usage: uv run --no-project python -I experiments/phase1b-swebench/explore_quality.py data/swebench data/out
"""
import csv
import json
import pathlib
import re
import sys
from collections import defaultdict

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import analyze as a  # noqa: E402


def module_tokens(rep):
    names = [n for part in ("FAIL_TO_PASS",) for k in ("success", "failure")
             for n in rep.get("tests_status", {}).get(part, {}).get(k, [])]
    toks = set()
    for n in names:
        if "::" in n:
            path = n.split("::")[0]
            toks.add(path)
            toks.add(pathlib.PurePath(path).stem)
        else:
            m = re.search(r"\(([\w.]+)\)", n)
            if m:
                mod = m.group(1).rsplit(".", 1)[0]  # cut off the class
                toks.add(mod)
                toks.add(mod.split(".")[0])
    return {t for t in toks if len(t) > 3 and t not in ("tests", "test")}


def tier(d, rep):
    files = a.patch_files(d.get("info", {}).get("submission", ""))
    toks = module_tokens(rep)
    if not toks:
        return "unknown"
    last_edit, runs = -1, []
    for pos, ev in enumerate(a.events(d.get("messages", []))):
        if ev[0] != "cmd":
            continue
        is_edit, run = a.cmd_kind(ev[1], files)
        if is_edit:
            last_edit, runs = pos, []
        if run:
            ok = ev[2] == 0 and not a.FAIL_OUT_RE.search(ev[3] or "")
            runs.append((run, ok, any(t in ev[1] for t in toks)))
    if any(r == "test" and ok and rel for r, ok, rel in runs):
        return "A relevant tests green"
    if any(r == "test" and ok for r, ok, _ in runs):
        return "B other tests green"
    if any(r == "repro" and ok for r, ok, _ in runs):
        return "C only own repro green"
    return "D no green run after the last edit"


def main(src, out):
    src, out = pathlib.Path(src), pathlib.Path(out)
    res = defaultdict(lambda: defaultdict(lambda: [0, 0]))
    rows = []
    for run_dir in sorted(p for p in src.iterdir() if p.is_dir()):
        model = run_dir.name.split("_mini-v2.0.0_")[-1]
        for tp in sorted((run_dir / "trajs").glob("*/*.traj.json")):
            d = json.loads(tp.read_text())
            iid = d.get("instance_id") or tp.parent.name
            rp = run_dir / "logs" / iid / "report.json"
            if not rp.exists() or d.get("info", {}).get("exit_status") != "Submitted":
                continue
            rep = json.loads(rp.read_text())
            rep = rep.get(iid, rep) if "resolved" not in rep else rep
            t = tier(d, rep)
            for m in (model, "ALL"):
                res[m][t][0] += bool(rep.get("resolved"))
                res[m][t][1] += 1
            rows.append({"model": model, "instance": iid, "tier": t, "resolved": bool(rep.get("resolved"))})
    with open(out / "quality.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        w.writeheader()
        w.writerows(rows)
    tiers = sorted({t for m in res.values() for t in m})
    print("| Model | " + " | ".join(f"{t}: share / P(solved)" for t in tiers) + " |")
    print("|---|" + "---|" * len(tiers))
    for m in sorted(res, key=lambda m: m == "ALL"):
        tot = sum(v[1] for v in res[m].values())
        print(f"| {m} | " + " | ".join(
            f"{100*res[m][t][1]/tot:.0f} % / {a.fmt(*res[m][t])}" for t in tiers) + " |")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
