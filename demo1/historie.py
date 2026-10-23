"""Schritt 2: Historie je Repo holen (für Rückspiel-Archiv, Änderungsrate und Wahrheit).

Je Repo 9 Anfragen: Metadaten, Lizenz-Datei, Release-Liste, Commits auf die Lizenzdatei seit t0,
letzter Commit bis zu jedem der 5 Zeitpunkte. Alles landet im Cache; das Skript ist wiederaufnehmbar.

Aufruf: uv run --no-project python -I demo1/historie.py data/demo1/cache demo1/repos.json [anzahl]
"""
import datetime as dt
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import gh  # noqa: E402

K = json.loads((pathlib.Path(__file__).parent / "konfig.json").read_text())


def zeitpunkte():
    t0 = dt.datetime.fromisoformat(K["t0"].replace("Z", "+00:00"))
    return [(t0 + dt.timedelta(days=d)).strftime("%Y-%m-%dT%H:%M:%SZ") for d in K["zeitpunkte_tage"]]


def releases(repo, cache, seiten=5):
    """Releases neueste zuerst; weitere Seiten, bis das älteste vor t0 liegt (sehr aktive Repos)."""
    alle = []
    for s in range(1, seiten + 1):
        _, seite = gh.hole(f"/repos/{repo}/releases?" + gh.q(per_page=100, **({"page": s} if s > 1 else {})), cache)
        seite = seite if isinstance(seite, list) else []
        alle += seite
        if len(seite) < 100 or min((r.get("published_at") or "9") for r in seite) <= K["t0"]:
            break
    return alle


def anfragen(repo):
    """Liste der API-Pfade für ein Repo, in fester Reihenfolge."""
    yield f"/repos/{repo}"
    yield f"/repos/{repo}/license"
    yield f"/repos/{repo}/releases?" + gh.q(per_page=100)
    for t in zeitpunkte():
        yield f"/repos/{repo}/commits?" + gh.q(per_page=1, until=t)


def main(cache, repos_datei, anzahl=None):
    repos = json.loads(pathlib.Path(repos_datei).read_text())["repos"][: int(anzahl or K["anzahl"])]
    for i, r in enumerate(repos, 1):
        name = r["repo"]
        for pfad in anfragen(name):
            gh.hole(pfad, cache)
        releases(name, cache)
        # Commits auf die Lizenzdatei seit t0 (Pfad aus /license, sonst LICENSE)
        _, lic = gh.hole(f"/repos/{name}/license", cache)
        lpfad = (lic or {}).get("path") or "LICENSE"
        gh.hole(f"/repos/{name}/commits?" + gh.q(path=lpfad, since=K["t0"], per_page=5), cache)
        print(f"{i}/{len(repos)} {name}", flush=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
