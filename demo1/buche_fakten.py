"""Schritt 4: Basisfakten zu t0 mechanisch ins Rückspielbuch buchen (claim + cite --json-pfad).

Die Fakten bucht dieses Skript, nicht Agent A (Abweichung, siehe VORGABEN.md): Abruf und Extraktion
macht ohnehin quipu selbst, so spart A ~200 Werkzeugaufrufe. A bucht nur Folgerungen.

Aufruf: uv run --no-project python -I demo1/buche_fakten.py <quipu-binary> data/demo1/cache demo1/repos.json \
        data/demo1/archiv data/demo1/buch [anzahl]
Schreibt <buch>/../fakten_t0.json: #n → {repo, fakt, wert}.
"""
import json
import os
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import fakten as F  # noqa: E402


def quipu(binary, buch, env, *args):
    r = subprocess.run([binary, "--json", *args], cwd=buch, env=env, capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"quipu {args}: {r.stderr.strip()} {r.stdout.strip()}")
    return json.loads(r.stdout)


def main(binary, cache, repos_datei, archiv, buch, anzahl=None):
    buch = pathlib.Path(buch)
    if (buch / ".quipu").exists():
        sys.exit(f"{buch} existiert schon; Rückspielbuch wird nur einmal angelegt")
    buch.mkdir(parents=True)
    t0 = F.K["t0"]
    env = {**os.environ, "QUIPU_JETZT": t0, "QUIPU_ARCHIV": str(pathlib.Path(archiv).resolve()), "QUIPU_AUTOR": "demo1-fakten"}
    subprocess.run([binary, "init", "--rueckspiel"], cwd=buch, check=True, capture_output=True)
    repos = json.loads(pathlib.Path(repos_datei).read_text())["repos"][: int(anzahl or F.K["anzahl"])]
    abbildung, fehlend = {}, []
    for r in repos:
        name = r["repo"]
        ant, _ = F.antworten(F.rohdaten(name, cache), t0)
        w = F.werte(ant)
        for fakt, (_, pfad, zusatz, verfall, vorlage) in F.SCHEMA.items():
            if fakt not in w:
                fehlend.append(f"{name}:{fakt}")
                continue
            anzeige = w[fakt].strip('"')
            c = quipu(binary, buch, env, "claim", vorlage.format(r=name, w=anzeige), "--art", f"fakt:{fakt}")
            nr = f"#{c['nr']}"
            b = quipu(binary, buch, env, "cite", nr, F.url(fakt, name), "--json-pfad", pfad, *zusatz, "--verfall", verfall, "--pruefmittel", "fremd")
            assert b["ok"] is True, b
            abbildung[nr] = {"repo": name, "fakt": fakt, "wert": w[fakt], "text": vorlage.format(r=name, w=anzeige)}
    (buch.parent / "fakten_t0.json").write_text(json.dumps(abbildung, indent=1, ensure_ascii=False))
    print(f"{len(abbildung)} Basisfakten gebucht, {len(fehlend)} nicht vorhanden: {fehlend[:10]}")


if __name__ == "__main__":
    main(*sys.argv[1:])
