"""Demo 2 auswerten: Hook-Abdeckung der Sitzung und die drei vorregistrierten Änderungen (siehe VORGABEN.md).

Jede Änderung läuft auf einer eigenen Kopie von Projekt und Buch: ändern → status → audit → status.
Wahrheit: `wahrheit.json` (nach der Sitzung, vor den Änderungen committet) nennt die Aussagen, die durch den Bruch
falsch werden. Neutral und Refactoring ändern kein Verhalten, dort sind alle Aussagen wahr.

Aufruf: uv run --no-project python -I demo2/auswerten.py <quipu-binary> data/demo2/sitzung demo2/wahrheit.json > demo2/ergebnis.md
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys

HIER = pathlib.Path(__file__).parent
sys.path.insert(0, str(HIER))
import aendern  # noqa: E402


def quipu(binary, verz, *args):
    env = {**os.environ, "QUIPU_AUTOR": "demo2-auswertung"}
    r = subprocess.run([binary, "--json", *args], cwd=verz, env=env, capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"quipu {args}: {r.stderr.strip()}")
    return json.loads(r.stdout)


def bash_aufrufe(sitzung):
    """Bash-Aufrufe laut Sitzungsprotokoll (stream-json) und ob sie erlaubt liefen."""
    aufrufe, abgelehnt = {}, set()
    for zeile in (sitzung / "sitzung.jsonl").read_text().splitlines():
        m = json.loads(zeile)
        for c in (m.get("message") or {}).get("content") or []:
            if not isinstance(c, dict):
                continue
            if c.get("type") == "tool_use" and c.get("name") == "Bash":
                aufrufe[c["id"]] = c["input"]["command"]
            if c.get("type") == "tool_result" and c.get("is_error") and "permission" in json.dumps(c.get("content"), ensure_ascii=False).lower():
                abgelehnt.add(c["tool_use_id"])
    return aufrufe, abgelehnt


def main(binary, sitzung, wahrheit_datei):
    sitzung = pathlib.Path(sitzung)
    projekt = sitzung / "projekt"
    wahrheit = json.loads(pathlib.Path(wahrheit_datei).read_text())
    falsch_nach_bruch = set(wahrheit["falsch_nach_bruch"])
    vorher = {s["nr"]: s for s in quipu(binary, projekt, "status")}
    ende = [json.loads(z) for z in (sitzung / "sitzung.jsonl").read_text().splitlines() if '"type":"result"' in z.replace(" ", "")]

    print("# Demo 2: Ergebnis\n")
    if ende:
        e = ende[-1]
        print(f"Sitzung: {e.get('num_turns')} Turns, {e.get('total_cost_usd')} USD, Ende: {e.get('subtype')}\n")
    print(f"{len(vorher)} Aussagen nach der Sitzung: " + ", ".join(f"{f} {sum(1 for s in vorher.values() if s['farbe'] == f)}" for f in ("gruen", "gelb", "grau", "rot")) + "\n")

    # Hook-Abdeckung: erlaubte Bash-Aufrufe gegen Beobachtungen im Log
    aufrufe, abgelehnt = bash_aufrufe(sitzung)
    log = quipu(binary, projekt, "log")
    beob = [z for z in log if z["ereignis"].get("art") == "beobachtung"]
    erlaubt = {k: v for k, v in aufrufe.items() if k not in abgelehnt}
    print("## Hook-Abdeckung\n")
    print(f"Bash-Aufrufe laut Protokoll: {len(aufrufe)}, davon abgelehnt: {len(abgelehnt)}, ausgeführt: {len(erlaubt)}. "
          f"Beobachtungen im Buch: {len(beob)}.\n")
    befehle_beob = [z["ereignis"].get("befehl") for z in beob]
    fehlend = [c for c in erlaubt.values() if c not in befehle_beob]
    if fehlend:
        print("Nicht erfasst: " + "; ".join(f"`{c}`" for c in fehlend) + "\n")

    print("## Änderungen\n")
    print("| Änderung | markiert vor audit | davon wahr (Fehlalarm) | audit-Prüfungen / Befehlsbelege | nach audit rot | nach audit grün | nach audit gelb | falsch, aber nie markiert |")
    print("|---|---|---|---|---|---|---|---|")
    alle = quipu(binary, projekt, "audit", "--alle", "--trocken")
    n_befehl = sum(1 for b in alle["belege"] if "ableitung" not in b.get("ergebnis", ""))
    details = []
    for art in aendern.AENDERUNGEN:
        kopie = sitzung.parent / f"aenderung_{art}"
        if kopie.exists():
            shutil.rmtree(kopie)
        shutil.copytree(projekt, kopie)
        aendern.main(kopie, art)
        s1 = {s["nr"]: s for s in quipu(binary, kopie, "status")}
        a = quipu(binary, kopie, "audit")
        s2 = {s["nr"]: s for s in quipu(binary, kopie, "status")}
        falsch = falsch_nach_bruch if art == "bruch" else set()
        markiert = {n for n, s in s1.items() if s["farbe"] in ("gelb", "rot")}
        fa = {n for n in markiert if n not in falsch}
        nie = {n for n in falsch if s1.get(n, {}).get("farbe") not in ("gelb", "rot") and s2.get(n, {}).get("farbe") not in ("gelb", "rot")}
        farbe2 = lambda f: sum(1 for n in markiert if s2[n]["farbe"] == f)  # noqa: E731
        print(f"| {art} | {len(markiert)} | {len(fa)} | {a['geprueft']} / {n_befehl} | {farbe2('rot')} | {farbe2('gruen')} | {farbe2('gelb')} | {len(nie)} |")
        details.append((art, s1, s2, markiert, falsch, a))
    print()
    for art, s1, s2, markiert, falsch, a in details:
        print(f"### {art}\n")
        for n in sorted(s1):
            zeichen = "falsch" if n in falsch else "wahr"
            print(f"- #{n} {s1[n]['farbe']} → {s2[n]['farbe']} ({zeichen}): {s1[n]['text']}")
        nicht = [b for b in a["belege"] if not b.get("geprueft")]
        if nicht:
            print("\nNicht geprüft: " + "; ".join(f"#{b['nr']}: {b['ergebnis']}" for b in nicht))
        print()


if __name__ == "__main__":
    main(*sys.argv[1:])
