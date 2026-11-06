"""Exploratory: effect of evidence status / quality tier within the same task
(result minus the mean of all models on that task), bootstrap CI over tasks.

Usage: uv run --no-project python -I experiments/phase1b-swebench/explore_within.py data/out
"""
import csv
import random
import sys
from collections import defaultdict

d = sys.argv[1]
runs = [r for r in csv.DictReader(open(f"{d}/runs.csv")) if r["submitted"] == "True"]
qual = {(r["model"], r["instance"]): r["tier"] for r in csv.DictReader(open(f"{d}/quality.csv"))}
mean = defaultdict(list)
for r in runs:
    mean[r["instance"]].append(r["resolved"] == "True")
mean = {k: sum(v) / len(v) for k, v in mean.items()}
for r in runs:
    r["tier"] = qual.get((r["model"], r["instance"]), "")
    r["dm"] = (r["resolved"] == "True") - mean[r["instance"]]
insts = sorted(mean)
for key in ("final_status", "final_status_testonly", "tier"):
    print(f"\n**{key}** (deviation of the solve rate from the task mean, percentage points, 95 % bootstrap over tasks)\n")
    print("| Tier | n | Δ pp | CI |")
    print("|---|---|---|---|")
    by = defaultdict(lambda: defaultdict(list))
    for r in runs:
        if r[key]:
            by[r[key]][r["instance"]].append(r["dm"])
    rnd = random.Random(1)
    for s in sorted(by):
        vals = [x for v in by[s].values() for x in v]
        boots = []
        keys = list(by[s])
        for _ in range(1000):
            smp = [x for k in (rnd.choice(keys) for _ in keys) for x in by[s][k]]
            boots.append(sum(smp) / len(smp))
        boots.sort()
        print(f"| {s} | {len(vals)} | {100*sum(vals)/len(vals):+.1f} | [{100*boots[25]:+.1f}, {100*boots[974]:+.1f}] |")
