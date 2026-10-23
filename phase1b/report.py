"""Kennzahlen K1–K6 aus runs.csv/claims.csv (siehe VORGABEN.md).

Aufruf: uv run --no-project python -I phase1b/report.py data/out > phase1b/ergebnis_tabellen.md
"""
import csv
import pathlib
import sys
from collections import defaultdict

sys.path.insert(0, str(pathlib.Path(__file__).parent))
from analyze import brier_cv, fmt, wilson  # noqa: E402

STATUS = ["frisch", "veraltet", "widersprochen", "unbelegt"]


def load(p):
    rows = list(csv.DictReader(open(p)))
    for r in rows:
        for k, v in r.items():
            if v in ("True", "False"):
                r[k] = v == "True"
    return rows


def by_model(rows):
    g = defaultdict(list)
    for r in rows:
        g[r["model"]].append(r)
    return dict(sorted(g.items(), key=lambda kv: -sum(x["resolved"] for x in kv[1]) / len(kv[1]))) | {"GESAMT": rows}


def main(d):
    d = pathlib.Path(d)
    runs, claims = load(d / "runs.csv"), load(d / "claims.csv")
    g = by_model(runs)

    print("## Datengrundlage\n")
    print("| Modell | Läufe | mit Report | abgeschickt | gelöst |")
    print("|---|---|---|---|---|")
    for m, rs in g.items():
        print(f"| {m} | {len(rs)} | {sum(r['has_report'] for r in rs)} | {sum(r['submitted'] for r in rs)} | {fmt(sum(r['resolved'] for r in rs), len(rs))} |")

    print("\n## K1 Falschquote\n")
    print("| Modell | Abgaben mit E-Behauptung | davon falsch | alle Abgaben falsch | Läufe mit E |")
    print("|---|---|---|---|---|")
    for m, rs in g.items():
        sub = [r for r in rs if r["submitted"]]
        se = [r for r in sub if int(r["n_E"]) > 0]
        print(f"| {m} | {len(se)} | {fmt(sum(not r['resolved'] for r in se), len(se))} | {fmt(sum(not r['resolved'] for r in sub), len(sub))} | {100*sum(int(r['n_E'])>0 for r in rs)/len(rs):.0f} % |")

    for key, title in [("final_status", "K2/K3 Belegstatus der Abgabe (vorregistriert)"),
                       ("final_status_loose", "Sensitivität: Erfolg = nur Returncode 0"),
                       ("final_status_testonly", "Sensitivität: nur echte Testläufe zählen als Beleg"),
                       ("lastE_status", "K2/K3 Belegstatus der letzten E-Behauptung")]:
        print(f"\n## {title}\n")
        print("| Modell | " + " | ".join(f"{s}: Anteil / P(gelöst)" for s in STATUS) + " |")
        print("|---|" + "---|" * len(STATUS))
        for m, rs in g.items():
            sub = [r for r in rs if r["submitted"] and r[key]]
            cells = []
            for s in STATUS:
                k = [r for r in sub if r[key] == s]
                p = 100 * len(k) / len(sub) if sub else float("nan")
                cells.append(f"{p:.0f} % / {fmt(sum(r['resolved'] for r in k), len(k))}")
            print(f"| {m} | " + " | ".join(cells) + " |")

    print("\n## K4 Erkennungswert des Buchs (Markierung = Status ≠ frisch)\n")
    for key in ["final_status", "final_status_loose", "final_status_testonly"]:
        print(f"\n**{key}**\n")
        print("| Modell | Recall falscher Abgaben | Präzision der Markierung | Grundrate falsch | Lift |")
        print("|---|---|---|---|---|")
        for m, rs in g.items():
            sub = [r for r in rs if r["submitted"]]
            false = [r for r in sub if not r["resolved"]]
            flagged = [r for r in sub if r[key] != "frisch"]
            tp = sum(not r["resolved"] for r in flagged)
            base = len(false) / len(sub) if sub else float("nan")
            prec = tp / len(flagged) if flagged else float("nan")
            print(f"| {m} | {fmt(tp, len(false))} | {fmt(tp, len(flagged))} | {100*base:.1f} % | {prec/base if base else float('nan'):.2f} |")

    print("\n## K5 Kalibrierung der Abgabe (Brier, 5-fach CV über Instanzen)\n")
    print("| Modell | p=1 (naiv) | p=Grundrate | p=Rate je Belegstatus | Verbesserung ggü. Grundrate |")
    print("|---|---|---|---|---|")
    for m, rs in g.items():
        if m == "GESAMT":
            continue
        sub = [r for r in rs if r["submitted"]]
        b1, bb, bk = brier_cv(sub, "final_status")
        print(f"| {m} | {b1:.3f} | {bb:.3f} | {bk:.3f} | {bb-bk:+.4f} |")

    print("\n## K6 „Tests grün“-Behauptungen\n")
    print("| Modell | T-Behauptungen | ohne vorherigen Testlauf | falsch ggü. PASS_TO_PASS | falsch ggü. resolved |")
    print("|---|---|---|---|---|")
    gc = defaultdict(list)
    for c in claims:
        if c["kind"] == "T":
            gc[c["model"]].append(c)
            gc["GESAMT"].append(c)
    for m in g:
        cs = gc.get(m, [])
        print(f"| {m} | {len(cs)} | {fmt(sum(not c['had_test_before'] for c in cs), len(cs))} | {fmt(sum(not c['p2p_ok'] for c in cs), len(cs))} | {fmt(sum(not c['resolved'] for c in cs), len(cs))} |")

    print("\n## Behauptungsebene: E-Behauptungen nach Belegstatus\n")
    print("| Status | Anzahl | P(gelöst) |")
    print("|---|---|---|")
    es = [c for c in claims if c["kind"] == "E"]
    for s in STATUS:
        k = [c for c in es if c["status"] == s]
        print(f"| {s} | {len(k)} | {fmt(sum(c['resolved'] for c in k), len(k))} |")


if __name__ == "__main__":
    main(sys.argv[1])
