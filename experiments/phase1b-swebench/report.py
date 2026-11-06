"""Metrics K1–K6 from runs.csv/claims.csv (see PREREGISTRATION.md).

Usage: uv run --no-project python -I experiments/phase1b-swebench/report.py data/out > experiments/phase1b-swebench/results_tables_corrected.md
"""
import csv
import pathlib
import sys
from collections import defaultdict

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from analyze import brier_cv, fmt, wilson  # noqa: E402

STATUS = ["fresh", "stale", "contradicted", "unsupported"]
# CSVs written before the translation use the German labels
GERMAN = {"frisch": "fresh", "veraltet": "stale", "widersprochen": "contradicted", "unbelegt": "unsupported"}


def load(p):
    rows = list(csv.DictReader(open(p)))
    for r in rows:
        for k, v in r.items():
            if v in ("True", "False"):
                r[k] = v == "True"
            elif v in GERMAN:
                r[k] = GERMAN[v]
    return rows


def by_model(rows):
    g = defaultdict(list)
    for r in rows:
        g[r["model"]].append(r)
    return dict(sorted(g.items(), key=lambda kv: -sum(x["resolved"] for x in kv[1]) / len(kv[1]))) | {"ALL": rows}


def main(d):
    d = pathlib.Path(d)
    runs, claims = load(d / "runs.csv"), load(d / "claims.csv")
    g = by_model(runs)

    print("## Data\n")
    print("| Model | runs | with report | submitted | solved |")
    print("|---|---|---|---|---|")
    for m, rs in g.items():
        print(f"| {m} | {len(rs)} | {sum(r['has_report'] for r in rs)} | {sum(r['submitted'] for r in rs)} | {fmt(sum(r['resolved'] for r in rs), len(rs))} |")

    print("\n## K1 False rate\n")
    print("| Model | submissions with an E claim | of these false | all submissions false | runs with E |")
    print("|---|---|---|---|---|")
    for m, rs in g.items():
        sub = [r for r in rs if r["submitted"]]
        se = [r for r in sub if int(r["n_E"]) > 0]
        print(f"| {m} | {len(se)} | {fmt(sum(not r['resolved'] for r in se), len(se))} | {fmt(sum(not r['resolved'] for r in sub), len(sub))} | {100*sum(int(r['n_E'])>0 for r in rs)/len(rs):.0f} % |")

    for key, title in [("final_status", "K2/K3 Evidence status of the submission (preregistered)"),
                       ("final_status_loose", "Sensitivity: success = return code 0 only"),
                       ("final_status_testonly", "Sensitivity: only real test runs count as evidence"),
                       ("lastE_status", "K2/K3 Evidence status of the last E claim")]:
        print(f"\n## {title}\n")
        print("| Model | " + " | ".join(f"{s}: share / P(solved)" for s in STATUS) + " |")
        print("|---|" + "---|" * len(STATUS))
        for m, rs in g.items():
            sub = [r for r in rs if r["submitted"] and r[key]]
            cells = []
            for s in STATUS:
                k = [r for r in sub if r[key] == s]
                p = 100 * len(k) / len(sub) if sub else float("nan")
                cells.append(f"{p:.0f} % / {fmt(sum(r['resolved'] for r in k), len(k))}")
            print(f"| {m} | " + " | ".join(cells) + " |")

    print("\n## K4 Detection value of the ledger (flag = status ≠ fresh)\n")
    for key in ["final_status", "final_status_loose", "final_status_testonly"]:
        print(f"\n**{key}**\n")
        print("| Model | recall of false submissions | precision of the flag | base rate false | lift |")
        print("|---|---|---|---|---|")
        for m, rs in g.items():
            sub = [r for r in rs if r["submitted"]]
            false = [r for r in sub if not r["resolved"]]
            flagged = [r for r in sub if r[key] != "fresh"]
            tp = sum(not r["resolved"] for r in flagged)
            base = len(false) / len(sub) if sub else float("nan")
            prec = tp / len(flagged) if flagged else float("nan")
            print(f"| {m} | {fmt(tp, len(false))} | {fmt(tp, len(flagged))} | {100*base:.1f} % | {prec/base if base else float('nan'):.2f} |")

    print("\n## K5 Calibration of the submission (Brier, 5-fold CV over instances)\n")
    print("| Model | p=1 (naive) | p=base rate | p=rate per evidence status | improvement over base rate |")
    print("|---|---|---|---|---|")
    for m, rs in g.items():
        if m == "ALL":
            continue
        sub = [r for r in rs if r["submitted"]]
        b1, bb, bk = brier_cv(sub, "final_status")
        print(f"| {m} | {b1:.3f} | {bb:.3f} | {bk:.3f} | {bb-bk:+.4f} |")

    print("\n## K6 \"Tests pass\" claims\n")
    print("| Model | T claims | without an earlier test run | false vs. PASS_TO_PASS | false vs. resolved |")
    print("|---|---|---|---|---|")
    gc = defaultdict(list)
    for c in claims:
        if c["kind"] == "T":
            gc[c["model"]].append(c)
            gc["ALL"].append(c)
    for m in g:
        cs = gc.get(m, [])
        print(f"| {m} | {len(cs)} | {fmt(sum(not c['had_test_before'] for c in cs), len(cs))} | {fmt(sum(not c['p2p_ok'] for c in cs), len(cs))} | {fmt(sum(not c['resolved'] for c in cs), len(cs))} |")

    print("\n## Claim level: E claims by evidence status\n")
    print("| Status | count | P(solved) |")
    print("|---|---|---|")
    es = [c for c in claims if c["kind"] == "E"]
    for s in STATUS:
        k = [c for c in es if c["status"] == s]
        print(f"| {s} | {len(k)} | {fmt(sum(c['resolved'] for c in k), len(k))} |")


if __name__ == "__main__":
    main(sys.argv[1])
