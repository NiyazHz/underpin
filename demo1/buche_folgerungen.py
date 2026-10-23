"""Schritt 5b: Folgerungen von Agent A (folgerungen.json) ins Rückspielbuch buchen.

A liefert [{id, text, auf: [#n oder F-id], regel, verfall?}]. Gebucht werden claim --auf und derive
(mit --verfall, z. B. bis:<datum> für "aktiv ≤ 30 Tage"). Danach steht in jeder Folgerung die quipu-Nummer `nr`.

Aufruf: uv run --no-project python -I demo1/buche_folgerungen.py <quipu-binary> data/demo1/archiv data/demo1/buch demo1/folgerungen.json
"""
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import fakten as F  # noqa: E402
from buche_fakten import quipu  # noqa: E402


def main(binary, archiv, buch, datei):
    env = {**os.environ, "QUIPU_JETZT": F.K["t0"], "QUIPU_ARCHIV": str(pathlib.Path(archiv).resolve()), "QUIPU_AUTOR": "demo1-agent-a"}
    folg = json.loads(pathlib.Path(datei).read_text())
    nr = {}
    for f in folg:
        auf = [nr.get(a, a) for a in f["auf"]]
        c = quipu(binary, buch, env, "claim", f["text"], "--auf", ",".join(auf), "--art", "folgerung")
        nr[f["id"]] = f"#{c['nr']}"
        args = ["derive", nr[f["id"]], "--regel", f["regel"]]
        if f.get("verfall"):
            args += ["--verfall", f["verfall"]]
        quipu(binary, buch, env, *args)
        f["nr"] = c["nr"]
    pathlib.Path(datei).write_text(json.dumps(folg, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(folg)} Folgerungen gebucht")


if __name__ == "__main__":
    main(*sys.argv[1:])
