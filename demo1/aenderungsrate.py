"""Schritt 2b (vor t0): Änderungsrate der volatilen Fakten schätzen, daraus erwartete Kippungen (Power).

Release: aus der Release-Historie über 26 Startwochen im Jahr vor t0 (Rückblick), je Abstand 14/28/56/84 Tage.
Commit-Datum: aus den 5 Rückspiel-Zeitpunkten (ändert sich bei jedem Commit).
Erwartete Kippungen: Anzahl volatiler Folgerungen × P(Eingabe ändert sich) × q, mit q = Anteil der Änderungen,
die die Folgerung tatsächlich umwerfen. q ist unbekannt; berichtet für q = 0,2 / 0,35 / 0,5.

Aufruf: uv run --no-project python -I demo1/aenderungsrate.py data/demo1/cache demo1/repos.json [anzahl]
"""
import datetime as dt
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import fakten as F  # noqa: E402
import historie  # noqa: E402


def neuestes(rel, t):
    r = [x for x in rel if not x.get("draft") and not x.get("prerelease") and (x.get("published_at") or "9") <= t]
    return max(r, key=lambda x: x["created_at"])["tag_name"] if r else None


def main(cache, repos_datei, anzahl=None):
    n = int(anzahl or F.K["anzahl"])
    repos = [r["repo"] for r in json.loads(pathlib.Path(repos_datei).read_text())["repos"][:n]]
    t0 = dt.datetime.fromisoformat(F.K["t0"].replace("Z", "+00:00"))
    fmt = lambda d: d.strftime("%Y-%m-%dT%H:%M:%SZ")  # noqa: E731
    abst = [14, 28, 56, 84]
    zaehl = {a: [0, 0] for a in abst}
    for r in repos:
        rel = historie.releases(r, cache)
        for w in range(26):
            s = t0 - dt.timedelta(days=7 * w + 84)
            a0 = neuestes(rel, fmt(s))
            if a0 is None:
                continue
            for a in abst:
                zaehl[a][0] += neuestes(rel, fmt(s + dt.timedelta(days=a))) != a0
                zaehl[a][1] += 1
    zp = historie.zeitpunkte()
    commit = {a: [0, 0] for a in abst}
    for r in repos:
        roh = F.rohdaten(r, cache)
        w0 = F.werte(F.antworten(roh, zp[0])[0]).get("commit")
        for a, t in zip(abst, zp[1:]):
            w = F.werte(F.antworten(roh, t)[0]).get("commit")
            if w0 and w:
                commit[a][0] += w != w0
                commit[a][1] += 1
    print(f"{len(repos)} Repos\n\n| Abstand | P(Release ändert sich) | P(Commit-Datum ändert sich) |\n|---|---|---|")
    for a in abst:
        pr = zaehl[a][0] / max(zaehl[a][1], 1)
        pc = commit[a][0] / max(commit[a][1], 1)
        print(f"| {a} Tage | {pr:.2f} (n={zaehl[a][1]}) | {pc:.2f} (n={commit[a][1]}) |")
    p8 = (zaehl[56][0] / max(zaehl[56][1], 1) + commit[56][0] / max(commit[56][1], 1)) / 2
    print(f"\nErwartete Kippungen bei 30 volatilen Folgerungen bis Woche 8 (P≈{p8:.2f}): " +
          ", ".join(f"q={q}: {30 * p8 * q:.1f}" for q in (0.2, 0.35, 0.5)))
    print("Regel (VORGABEN): Erwartung < 15 ⇒ vor t0 auf 80 Repos erweitern. Maßgeblich ist q = 0,35.")


if __name__ == "__main__":
    main(*sys.argv[1:])
