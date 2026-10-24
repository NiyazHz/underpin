"""Schritt 5a/5c: Agent A bzw. B als reinen Textlauf starten (isolierte Claude-Code-Konfiguration, keine Werkzeuge).

LÄUFT NUR NACH FREIGABE durch den Menschen (Kontoverbrauch). Speichert Rohantwort und Token-Verbrauch.

Aufruf:
  uv run --no-project python -I demo1/agent_lauf.py a <modell> data/demo1/fakten_t0.json demo1/folgerungen.json [anzahl] [ketten]
  uv run --no-project python -I demo1/agent_lauf.py b <modell> demo1/folgerungen.json demo1/praedikate.py demo1/repos.json [anzahl_repos]
"""
import json
import os
import pathlib
import subprocess
import sys

HIER = pathlib.Path(__file__).parent
K = json.loads((HIER / "konfig.json").read_text())
KONFIG = os.path.expanduser("~/.quipu-spike-claude")


def claude(prompt, modell, roh_ziel):
    env = {**os.environ, "CLAUDE_CONFIG_DIR": KONFIG}
    cmd = ["claude", "-p", "--model", modell, "--tools", "", "--setting-sources", "", "--strict-mcp-config",
           "--no-session-persistence", "--output-format", "json"]
    r = subprocess.run(cmd, input=prompt, env=env, capture_output=True, text=True, timeout=1800, cwd="/tmp")
    pathlib.Path(roh_ziel).write_text(r.stdout)
    if r.returncode != 0:
        sys.exit(f"claude: {r.returncode} {r.stderr[:500]}")
    out = json.loads(r.stdout)
    print("Verbrauch:", json.dumps(out.get("usage"), ensure_ascii=False), "Kosten:", out.get("total_cost_usd"))
    return out["result"]


def main(rolle, modell, *rest):
    if rolle == "a":
        fakten_datei, ziel, *opt = rest
        anzahl, ketten = (int(opt[0]) if opt else K["anzahl_folgerungen"]), (int(opt[1]) if len(opt) > 1 else K["anzahl_ketten"])
        fakten = json.loads(pathlib.Path(fakten_datei).read_text())
        liste = "\n".join(f"{nr}: {v['text']}" for nr, v in fakten.items())
        prompt = (HIER / "prompt_a.md").read_text().replace("{{T0}}", K["t0"][:10]).replace("{{ANZAHL}}", str(anzahl)) \
            .replace("{{KETTEN}}", str(ketten)).replace("{{FAKTEN}}", liste)
        text = claude(prompt, modell, str(ziel) + ".roh.json")
        folg = json.loads(text)
        pathlib.Path(ziel).write_text(json.dumps(folg, indent=1, ensure_ascii=False) + "\n")
        print(f"{len(folg)} Folgerungen nach {ziel}")
    else:
        folg_datei, ziel, repos_datei, *opt = rest
        n = int(opt[0]) if opt else K["anzahl"]
        folg = json.loads(pathlib.Path(folg_datei).read_text())
        repos = [r["repo"] for r in json.loads(pathlib.Path(repos_datei).read_text())["repos"][:n]]
        # B sieht nur id und Text, nie `auf`, `regel` oder das Buch
        aussagen = "\n".join(f"{f['id']}: {f['text']}" for f in folg)
        prompt = (HIER / "prompt_b.md").read_text().replace("{{REPOS}}", ", ".join(repos)).replace("{{AUSSAGEN}}", aussagen)
        code = claude(prompt, modell, str(ziel) + ".roh.json")
        compile(code, str(ziel), "exec")
        pathlib.Path(ziel).write_text(code if code.endswith("\n") else code + "\n")
        print(f"Prädikate nach {ziel}")


if __name__ == "__main__":
    main(*sys.argv[1:])
