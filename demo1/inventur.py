"""Schritt 6: Inventur zu jedem Zeitpunkt nach t0: `audit --faellig`, dann `status` sichern.

Aufruf: uv run --no-project python -I demo1/inventur.py <quipu-binary> data/demo1/archiv data/demo1/buch data/demo1
"""
import json
import os
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import fakten as F  # noqa: E402
import historie  # noqa: E402
from buche_fakten import quipu  # noqa: E402


def main(binary, archiv, buch, ziel):
    for t in historie.zeitpunkte()[1:]:
        env = {**os.environ, "QUIPU_JETZT": t, "QUIPU_ARCHIV": str(pathlib.Path(archiv).resolve()), "QUIPU_AUTOR": "demo1-inventur"}
        a = quipu(binary, buch, env, "audit")
        s = quipu(binary, buch, env, "status")
        pathlib.Path(ziel, f"audit_{t[:10]}.json").write_text(json.dumps(a, ensure_ascii=False))
        pathlib.Path(ziel, f"status_{t[:10]}.json").write_text(json.dumps(s, ensure_ascii=False))
        farben = {}
        for x in s:
            farben[x["farbe"]] = farben.get(x["farbe"], 0) + 1
        print(t[:10], "geprüft", a["geprueft"], farben)


if __name__ == "__main__":
    main(*sys.argv[1:])
