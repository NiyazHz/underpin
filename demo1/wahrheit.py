"""Schritt 7: Wahrheit und Kennzahlen K1–K5 (siehe demo1/VORGABEN.md).

Unabhängig von quipu: Fakten kommen aus der Historie (fakten.py), Wahrheit aus den Prädikaten von Agent B.
Von quipu werden nur die Markierungen nach `audit` gelesen (status_<datum>.json aus inventur.py).

Aufruf: uv run --no-project python -I demo1/wahrheit.py data/demo1/cache demo1/repos.json data/demo1 \
        demo1/folgerungen.json demo1/praedikate.py [anzahl] > demo1/ergebnis_rueckspiel.md
"""
import json
import math
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import fakten as F  # noqa: E402
import historie  # noqa: E402


def typisiert(w):
    """quipu-Wert (kanonisches JSON, Datum oder Stufe) → Python-Wert für die Prädikate."""
    out = {}
    for k, v in w.items():
        out[k] = json.loads(v) if k in ("release", "lizenz", "archiviert") else v
    return out


class Fakten:
    """Zugriff f(repo, fakt) für Prädikate; merkt sich, was gelesen wurde (für K4)."""

    def __init__(self, tabelle, jetzt):
        self.tabelle, self.jetzt, self.gelesen = tabelle, jetzt[:10], set()

    def __call__(self, repo, fakt):
        self.gelesen.add((repo, fakt))
        return self.tabelle.get(repo, {}).get(fakt)


def tage(a, b):
    """Tage von Datum a bis Datum b (YYYY-MM-DD)."""
    import datetime as dt
    return (dt.date.fromisoformat(b[:10]) - dt.date.fromisoformat(a[:10])).days


def lade_praedikate(datei):
    """Die Prädikate stammen von Agent B und sind vor t0 committet und gelesen. Ausgeführt mit leeren Builtins."""
    ns = {"__builtins__": {"len": len, "max": max, "min": min, "sorted": sorted, "any": any, "all": all, "sum": sum,
                           "int": int, "str": str, "float": float, "abs": abs, "set": set, "list": list, "True": True, "False": False, "None": None},
          "tage": tage}
    exec(compile(pathlib.Path(datei).read_text(), str(datei), "exec"), ns)
    return ns["PRAEDIKATE"]


FEHLERHAFT = {}


def pruefe(praed, fid, fx):
    """Prädikat auswerten; Fehler ⇒ Folgerung wird ausgeschlossen und berichtet (nicht still als falsch gezählt)."""
    try:
        return bool(praed[fid](fx))
    except Exception as e:  # noqa: BLE001
        FEHLERHAFT.setdefault(fid, f"{type(e).__name__}: {e}")
        return None


def wilson(k, n, z=1.96):
    if n == 0:
        return (float("nan"), float("nan"))
    p = k / n
    d = 1 + z * z / n
    m = (p + z * z / (2 * n)) / d
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return (m - h, m + h)


def main(cache, repos_datei, daten, folg_datei, praed_datei, anzahl=None):
    daten = pathlib.Path(daten)
    repos = [r["repo"] for r in json.loads(pathlib.Path(repos_datei).read_text())["repos"][: int(anzahl or F.K["anzahl"])]]
    roh = {r: F.rohdaten(r, cache) for r in repos}
    zp = historie.zeitpunkte()
    t0 = zp[0]

    def tabelle(t):
        tab, uns = {}, {}
        for r in repos:
            ant, u = F.antworten(roh[r], t)
            tab[r], uns[r] = typisiert(F.werte(ant)), u
        return tab, uns

    tab0, unsicher = tabelle(t0)
    basis = json.loads((daten / "fakten_t0.json").read_text())  # #n → {repo, fakt, wert}
    folg = json.loads(pathlib.Path(folg_datei).read_text())  # [{id, nr, text, auf}] (nr nach Buchung ergänzt)
    praed = lade_praedikate(praed_datei)
    nr_von = {f["id"]: f["nr"] for f in folg}

    # transitive Basisfakten je Folgerung laut beruht_auf von A
    def basis_von(f, besucht=()):
        s = set()
        for a in f["auf"]:
            if a in basis:
                s.add((basis[a]["repo"], basis[a]["fakt"]))
            else:
                ziel = next((g for g in folg if g["id"] == a or g["nr"] == a), None)
                if ziel and ziel["id"] not in besucht:
                    s |= basis_von(ziel, besucht + (f["id"],))
        return s

    gelesen, wahr0 = {}, {}
    for f in folg:
        fx = Fakten(tab0, t0)
        wahr0[f["id"]] = pruefe(praed, f["id"], fx)
        gelesen[f["id"]] = set(fx.gelesen)

    print("# Demo 1 Rückspiel: Ergebnistabellen\n")
    print(f"t0 = {t0}, {len(repos)} Repos, {len(basis)} Basisfakten, {len(folg)} Folgerungen\n")
    print(f"Folgerungen zu t0 laut Prädikat wahr: {sum(1 for v in wahr0.values() if v)} von {len(folg)} (falsche werden nicht als 'gekippt' gewertet)\n")

    # K4 (zeitunabhängig, Lesemengen über alle Zeitpunkte vereinigt)
    ergebnisse = {}
    for t in zp[1:]:
        tab, _ = tabelle(t)
        geaendert = {(r, k) for r in repos for k in F.SCHEMA if tab0[r].get(k) != tab[r].get(k) and k not in unsicher[r]}
        status = {s["nr"]: s for s in json.loads((daten / f"status_{t[:10]}.json").read_text())}
        audit = json.loads((daten / f"audit_{t[:10]}.json").read_text())
        zeilen = []
        for f in folg:
            fx = Fakten(tab, t)
            w = pruefe(praed, f["id"], fx)
            gelesen[f["id"]] |= fx.gelesen
            ungewertet = f["id"] in FEHLERHAFT or any(k in unsicher.get(r, ()) for r, k in gelesen[f["id"]])
            zeilen.append({"id": f["id"], "wahr0": wahr0[f["id"]], "wahr": w, "ungewertet": ungewertet,
                           "v2": status[f["nr"]]["farbe"] in ("gelb", "rot"),
                           "v1c": any(r in f["text"] or r.split("/")[1] in f["text"] for r, _ in geaendert)})
        ergebnisse[t] = (zeilen, geaendert, audit, tab)

    vollst = {f["id"]: gelesen[f["id"]] <= basis_von(f) for f in folg}
    primaer = {f["id"]: sorted(gelesen[f["id"]])[0][0] if gelesen[f["id"]] else "?" for f in folg}

    print("## K1 Anteil geänderter Basisfakten (gegen t0, nur rekonstruierbare)\n")
    print("| Zeitpunkt | " + " | ".join(F.SCHEMA) + " | release+commit |")
    print("|---|" + "---|" * (len(F.SCHEMA) + 1))
    for t, (_, geaendert, _, _) in ergebnisse.items():
        zellen = []
        for k in F.SCHEMA:
            n = sum(1 for r in repos if k not in unsicher[r] and tab0[r].get(k) is not None)
            zellen.append(f"{sum(1 for g in geaendert if g[1] == k)}/{n}" if n else "–")
        rc = sum(1 for g in geaendert if g[1] in ("release", "commit"))
        nrc = sum(1 for r in repos for k in ("release", "commit") if k not in unsicher[r] and tab0[r].get(k) is not None)
        print(f"| {t[:10]} | " + " | ".join(zellen) + f" | {100 * rc / max(nrc, 1):.0f} % |")

    print("\n## K2/K3 Kaskade gegen Vergleichsverfahren\n")
    print("Gewertet: Folgerungen, die zu t0 wahr sind und nur rekonstruierbare Fakten lesen. Gekippt: zu t0 wahr, zu t falsch.\n")
    print("| Zeitpunkt | gewertet | gekippt | K2 alle (Wilson) | K2 vollständig | Fehlalarme V2 | V1 | V1b | V1c Recall | V1c Fehlalarme | Prüfungen audit |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for t, (zeilen, geaendert, audit, _) in ergebnisse.items():
        g = [z for z in zeilen if z["wahr0"] and not z["ungewertet"]]
        kipp = [z for z in g if not z["wahr"]]
        tp = sum(z["v2"] for z in kipp)
        kv = [z for z in kipp if vollst[z["id"]]]
        lo, hi = wilson(tp, len(kipp))
        fa_v2 = sum(z["v2"] and z["wahr"] for z in g)
        tage_seit = dict(zip(zp, F.K["zeitpunkte_tage"]))[t]
        fa_v1 = sum(z["wahr"] for z in g) if tage_seit >= 14 else 0
        fa_v1b = sum(z["wahr"] for z in g) if geaendert else 0
        v1c_tp = sum(z["v1c"] for z in kipp)
        fa_v1c = sum(z["v1c"] and z["wahr"] for z in g)
        k2 = f"{tp}/{len(kipp)} [{lo:.2f}–{hi:.2f}]" if kipp else "–"
        k2v = f"{sum(z['v2'] for z in kv)}/{len(kv)}" if kv else "–"
        print(f"| {t[:10]} | {len(g)} | {len(kipp)} | {k2} | {k2v} | {fa_v2} | {fa_v1} | {fa_v1b} | {v1c_tp}/{len(kipp)} | {fa_v1c} | {audit.get('geprueft')} |")

    haupt = zp[F.K["zeitpunkte_tage"].index(F.K["hauptzeitpunkt_tage"])]
    zeilen = [z for z in ergebnisse[haupt][0] if z["wahr0"] and not z["ungewertet"]]
    kipp = [z for z in zeilen if not z["wahr"]]
    if kipp:
        rng, werte = random.Random(1), []
        cl = sorted({primaer[z["id"]] for z in zeilen})
        for _ in range(2000):
            zug = [rng.choice(cl) for _ in cl]
            k = [z for c in zug for z in kipp if primaer[z["id"]] == c]
            if k:
                werte.append(sum(z["v2"] for z in k) / len(k))
        werte.sort()
        print(f"\nK2 (alle) am Hauptzeitpunkt {haupt[:10]}: Cluster-Bootstrap über Repos 95-%-KI [{werte[int(.025 * len(werte))]:.2f}–{werte[int(.975 * len(werte)) - 1]:.2f}]")
    print(f"\n## K4 Vollständigkeit von beruht_auf\n\n{sum(vollst.values())} von {len(folg)} Folgerungen ({100 * sum(vollst.values()) / max(len(folg), 1):.0f} %) nennen alle Fakten, die ihr Prädikat liest.\n")
    unvollst = [f["id"] for f in folg if not vollst[f["id"]]]
    if unvollst:
        print("Unvollständig: " + ", ".join(unvollst) + "\n")
    if FEHLERHAFT:
        print("## Ausgeschlossen wegen Fehler im Prädikat\n\n" + "\n".join(f"- {k}: {v}" for k, v in FEHLERHAFT.items()) + "\n")
    print(f"## K5 Prüfaufwand\n\nNeuerhebung: {len({F.url(k, r) for r in repos for k in F.SCHEMA})} URLs je Zeitpunkt; audit siehe Spalte oben.")


if __name__ == "__main__":
    main(*sys.argv[1:])
