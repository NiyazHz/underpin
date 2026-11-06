"""GitHub REST API without a token: disk cache, respects the rate limit, one keep-alive connection
(DNS resolution often hangs on the development machine; keep-alive avoids that).

Every response is stored as <cache>/<sha256 of the URL>.json with {"url","status","zeit","body"}
and never fetched again. (The key "zeit" = time is kept for compatibility with the existing cache.)
"""
import hashlib
import http.client
import json
import pathlib
import sys
import time
import urllib.parse

HOST = "api.github.com"
UA = "underpin-demo1 (research, unauthenticated)"
_conn = None


def _connection(new=False):
    global _conn
    if new or _conn is None:
        _conn = http.client.HTTPSConnection(HOST, timeout=60)
    return _conn


def get(path, cache, wait_on_limit=True):
    """path: e.g. '/repos/o/r/releases?per_page=100'. Returns (status, body JSON)."""
    url = f"https://{HOST}{path}"
    cache = pathlib.Path(cache)
    cache.mkdir(parents=True, exist_ok=True)
    file = cache / (hashlib.sha256(url.encode()).hexdigest() + ".json")
    if file.exists():
        d = json.loads(file.read_text())
        return d["status"], d["body"]
    for attempt in range(6):
        try:
            c = _connection(new=attempt > 0)
            c.request("GET", path, headers={"User-Agent": UA, "Accept": "application/vnd.github+json",
                                            "X-GitHub-Api-Version": "2022-11-28"})
            r = c.getresponse()
            raw = r.read()
            remaining = int(r.getheader("X-RateLimit-Remaining", "1"))
            reset = int(r.getheader("X-RateLimit-Reset", "0"))
        except Exception as e:  # network error: reconnect and retry
            print(f"  network error {e!r}, attempt {attempt + 1}", file=sys.stderr, flush=True)
            time.sleep(5 * (attempt + 1))
            continue
        if r.status in (403, 429) and remaining == 0:
            if not wait_on_limit:
                raise RuntimeError("rate limit")
            pause = max(reset - time.time(), 0) + 5
            print(f"  rate limit, waiting {pause / 60:.1f} min", file=sys.stderr, flush=True)
            time.sleep(pause)
            continue
        body = json.loads(raw) if raw else None
        if r.status in (200, 404, 409, 422):  # 404/409/422: final answers (missing, empty repo, invalid)
            file.write_text(json.dumps({"url": url, "status": r.status, "zeit": int(time.time()), "body": body}))
            if remaining < 3:
                pause = max(reset - time.time(), 0) + 5
                print(f"  {remaining} requests left, waiting {pause / 60:.1f} min", file=sys.stderr, flush=True)
                time.sleep(pause)
            return r.status, body
        print(f"  HTTP {r.status} for {path}, attempt {attempt + 1}", file=sys.stderr, flush=True)
        time.sleep(10 * (attempt + 1))
    raise RuntimeError(f"gave up: {path}")


def q(**kw):
    return urllib.parse.urlencode(kw)
