"""GitHub-REST-API ohne Token: Cache auf Platte, Ratenlimit beachten, eine Keep-alive-Verbindung
(die DNS-Auflösung hängt auf diesem Rechner oft, Keep-alive umgeht das).

Jede Antwort wird unter <cache>/<sha256 der URL>.json als {"url","status","zeit","body"} abgelegt
und nie erneut geholt.
"""
import hashlib
import http.client
import json
import pathlib
import sys
import time
import urllib.parse

HOST = "api.github.com"
UA = "quipu-demo1 (research, unauthenticated)"
_conn = None


def _verbindung(neu=False):
    global _conn
    if neu or _conn is None:
        _conn = http.client.HTTPSConnection(HOST, timeout=60)
    return _conn


def hole(pfad, cache, warte_bei_limit=True):
    """pfad: z. B. '/repos/o/r/releases?per_page=100'. Liefert (status, body-json)."""
    url = f"https://{HOST}{pfad}"
    cache = pathlib.Path(cache)
    cache.mkdir(parents=True, exist_ok=True)
    datei = cache / (hashlib.sha256(url.encode()).hexdigest() + ".json")
    if datei.exists():
        d = json.loads(datei.read_text())
        return d["status"], d["body"]
    for versuch in range(6):
        try:
            c = _verbindung(neu=versuch > 0)
            c.request("GET", pfad, headers={"User-Agent": UA, "Accept": "application/vnd.github+json",
                                            "X-GitHub-Api-Version": "2022-11-28"})
            r = c.getresponse()
            roh = r.read()
            rest = int(r.getheader("X-RateLimit-Remaining", "1"))
            reset = int(r.getheader("X-RateLimit-Reset", "0"))
        except Exception as e:  # Netzfehler: neu verbinden und nochmal
            print(f"  Netzfehler {e!r}, Versuch {versuch + 1}", file=sys.stderr, flush=True)
            time.sleep(5 * (versuch + 1))
            continue
        if r.status in (403, 429) and rest == 0:
            if not warte_bei_limit:
                raise RuntimeError("Ratenlimit")
            pause = max(reset - time.time(), 0) + 5
            print(f"  Ratenlimit, warte {pause / 60:.1f} min", file=sys.stderr, flush=True)
            time.sleep(pause)
            continue
        body = json.loads(roh) if roh else None
        if r.status in (200, 404, 409, 422):  # 404/409/422: endgültige Antworten (fehlt, leeres Repo, ungültig)
            datei.write_text(json.dumps({"url": url, "status": r.status, "zeit": int(time.time()), "body": body}))
            if rest < 3:
                pause = max(reset - time.time(), 0) + 5
                print(f"  noch {rest} Anfragen, warte {pause / 60:.1f} min", file=sys.stderr, flush=True)
                time.sleep(pause)
            return r.status, body
        print(f"  HTTP {r.status} für {pfad}, Versuch {versuch + 1}", file=sys.stderr, flush=True)
        time.sleep(10 * (versuch + 1))
    raise RuntimeError(f"aufgegeben: {pfad}")


def q(**kw):
    return urllib.parse.urlencode(kw)
