"""Faktenschema von Demo 1 und Rekonstruktion der Fakten zu einem Zeitpunkt aus der Historie.

Wird von archiv.py (Antworten für quipu) und wahrheit.py (Wahrheit, unabhängig von quipu) genutzt.
Beide lesen dieselbe Historie, daher ist K0 im Rückspiel per Konstruktion 1 (siehe VORGABEN).
"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import gh  # noqa: E402
import historie  # noqa: E402

K = json.loads((pathlib.Path(__file__).parent / "konfig.json").read_text())
API = "https://api.github.com"

# fakt: (URL-Vorlage, JSON-Pfad, Zusatzargumente für cite, Verfall, Text-Vorlage)
SCHEMA = {
    "release": ("/repos/{r}/releases/latest", ".tag_name", [], K["verfall_volatil"], "{r}: neuestes Release ist {w}"),
    "commit": ("/repos/{r}/commits?per_page=1", ".[0].commit.committer.date", ["--datum-tag"], K["verfall_volatil"], "{r}: letzter Commit am {w}"),
    "sterne": ("/repos/{r}", ".stargazers_count", ["--stufen", ",".join(str(s) for s in K["stufen_sterne"])], K["verfall_volatil"], "{r}: Sterne-Stufe {w}"),
    "lizenz": ("/repos/{r}", ".license.spdx_id", [], K["verfall_stabil"], "{r}: Lizenz ist {w}"),
    "archiviert": ("/repos/{r}", ".archived", [], K["verfall_stabil"], "{r}: archiviert = {w}"),
}
VOLATIL = {"release", "commit", "sterne"}
NICHT_REKONSTRUIERBAR = {"sterne", "archiviert"}


def url(fakt, repo):
    return API + SCHEMA[fakt][0].format(r=repo)


def stufe(x):
    g = K["stufen_sterne"]
    for i, b in enumerate(g):
        if x < b:
            return f"<{b}" if i == 0 else f"{g[i - 1]}..{b}"
    return f">={g[-1]}"


def rohdaten(repo, cache):
    """Alle gecachten Antworten eines Repos (holt nichts nach, wenn historie.py gelaufen ist)."""
    meta = gh.hole(f"/repos/{repo}", cache)[1]
    rel = historie.releases(repo, cache)
    lic = gh.hole(f"/repos/{repo}/license", cache)[1] or {}
    lpfad = lic.get("path") or "LICENSE"
    lic_commits = gh.hole(f"/repos/{repo}/commits?" + gh.q(path=lpfad, since=K["t0"], per_page=5), cache)[1] or []
    commits = {t: (gh.hole(f"/repos/{repo}/commits?" + gh.q(per_page=1, until=t), cache)[1] or []) for t in historie.zeitpunkte()}
    return {"meta": meta, "releases": rel if isinstance(rel, list) else [], "lizenz_commits": lic_commits, "commits": commits}


def antworten(roh, t):
    """API-Antworten (wie GitHub sie zu t geliefert hätte, auf die genutzten Felder gekürzt) und
    die Menge der Fakten, die zu t nicht verlässlich rekonstruierbar sind."""
    unsicher = set(NICHT_REKONSTRUIERBAR)
    rel = [r for r in roh["releases"] if not r.get("draft") and not r.get("prerelease") and r.get("published_at") and r["published_at"] <= t]
    if len(roh["releases"]) % 100 == 0 and roh["releases"] and min(r.get("published_at") or "9" for r in roh["releases"]) > t:
        unsicher.add("release")  # ältere Releases als die geholten Seiten reichen nicht bis t
    latest = {"tag_name": max(rel, key=lambda r: r["created_at"])["tag_name"]} if rel else {"message": "Not Found"}
    commits = roh["commits"].get(t) or []
    commits = [{"commit": {"committer": {"date": c["commit"]["committer"]["date"]}}} for c in commits[:1]]
    m = roh["meta"] or {}
    if roh["lizenz_commits"]:
        unsicher.add("lizenz")  # Lizenzdatei seit t0 geändert
    repo = {"stargazers_count": m.get("stargazers_count"), "license": {"spdx_id": (m.get("license") or {}).get("spdx_id")}, "archived": m.get("archived")}
    return {"release": latest, "commit": commits, "repo": repo}, unsicher


def werte(ant):
    """Faktwerte aus den Antworten, im selben Format, das quipu speichert (kanonisches JSON bzw. Stufe/Datum)."""
    j = lambda v: json.dumps(v, separators=(",", ":"), ensure_ascii=False)  # noqa: E731
    w = {}
    if "tag_name" in ant["release"]:
        w["release"] = j(ant["release"]["tag_name"])
    if ant["commit"]:
        w["commit"] = ant["commit"][0]["commit"]["committer"]["date"][:10]
    r = ant["repo"]
    if isinstance(r["stargazers_count"], int):
        w["sterne"] = stufe(r["stargazers_count"])
    if r["license"]["spdx_id"] is not None:
        w["lizenz"] = j(r["license"]["spdx_id"])
    if r["archived"] is not None:
        w["archiviert"] = j(r["archived"])
    return w
