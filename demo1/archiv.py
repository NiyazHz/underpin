"""Schritt 3: Rückspiel-Archiv bauen (URL × Zeitpunkt → Antwort) für `quipu --archiv`.

Aufruf: uv run --no-project python -I demo1/archiv.py data/demo1/cache demo1/repos.json data/demo1/archiv [anzahl]
Schreibt außerdem <archiv>/unsicher.json: je Repo die Fakten, die im Rückspiel nicht gewertet werden.
"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import fakten as F  # noqa: E402
import historie  # noqa: E402


def main(cache, repos_datei, ziel, anzahl=None):
    ziel = pathlib.Path(ziel)
    ziel.mkdir(parents=True, exist_ok=True)
    repos = json.loads(pathlib.Path(repos_datei).read_text())["repos"][: int(anzahl or F.K["anzahl"])]
    index, unsicher = [], {}
    for r in repos:
        name = r["repo"]
        roh = F.rohdaten(name, cache)
        for t in historie.zeitpunkte():
            ant, uns = F.antworten(roh, t)
            unsicher[name] = sorted(set(unsicher.get(name, [])) | uns)
            for art, fakt in (("release", "release"), ("commit", "commit"), ("repo", "sterne")):
                datei = f"{name.replace('/', '__')}/{t[:10]}/{art}.json"
                (ziel / datei).parent.mkdir(parents=True, exist_ok=True)
                (ziel / datei).write_text(json.dumps(ant[art]))
                index.append({"url": F.url(fakt, name), "ab": t, "datei": datei})
    (ziel / "index.jsonl").write_text("".join(json.dumps(e) + "\n" for e in index))
    (ziel / "unsicher.json").write_text(json.dumps(unsicher, indent=1))
    print(f"{len(repos)} Repos, {len(index)} Archiveinträge")


if __name__ == "__main__":
    main(*sys.argv[1:])
