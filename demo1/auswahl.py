"""Schritt 1: Repos per GitHub-Suche auswählen und einfrieren (demo1/repos.json).

Aufruf: uv run --no-project python -I demo1/auswahl.py data/demo1/cache demo1/repos.json
"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import gh  # noqa: E402

K = json.loads((pathlib.Path(__file__).parent / "konfig.json").read_text())


def main(cache, ziel):
    status, body = gh.hole("/search/repositories?" + gh.q(q=K["suche"], sort="stars", order="desc", per_page=100), cache)
    assert status == 200, status
    repos = [{"repo": r["full_name"], "sterne_bei_auswahl": r["stargazers_count"], "erstellt": r["created_at"],
              "archiviert_bei_auswahl": r["archived"]} for r in body["items"]]
    pathlib.Path(ziel).write_text(json.dumps({"suche": K["suche"], "abruf": "siehe Cache-Zeitstempel", "repos": repos}, indent=1) + "\n")
    print(f"{len(repos)} Repos, Top {K['anzahl']} für Demo 1, bis {K['anzahl_erweitert']} bei Erweiterung")
    for r in repos[:5]:
        print(" ", r["repo"], r["sterne_bei_auswahl"])


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
