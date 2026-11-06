"""Downloads trajectories and evaluation reports of the mini-SWE-agent v2.0.0 runs
on SWE-bench Verified from the public bucket swe-bench-submissions.

Usage: uv run --no-project python -I experiments/phase1b-swebench/download.py data/swebench
"""
import concurrent.futures as cf
import pathlib
import re
import http.client
import sys
import threading
import urllib.parse
import urllib.request

BUCKET = "https://swe-bench-submissions.s3.amazonaws.com"
RUNS = [
    "20260217_mini-v2.0.0_claude-4-6-opus",
    "20260217_mini-v2.0.0_claude-4-5-sonnet-high",
    "20260217_mini-v2.0.0_claude-4-5-haiku-high",
    "20260217_mini-v2.0.0_gpt-5-2-high",
    "20260217_mini-v2.0.0_gpt-5-mini",
    "20260226_mini-v2.0.0_gemini-3-pro-high",
    "20260217_mini-v2.0.0_gemini-3-flash-high",
    "20260217_mini-v2.0.0_deepseek-3-2-high",
    "20260217_mini-v2.0.0_glm-5-high",
    "20260217_mini-v2.0.0_kimi-k2-5-high",
]


def list_keys(prefix):
    keys, token = [], None
    while True:
        q = {"list-type": "2", "prefix": prefix}
        if token:
            q["continuation-token"] = token
        for attempt in range(5):
            try:
                c = _conn(reset=attempt > 0)
                c.request("GET", "/?" + urllib.parse.urlencode(q))
                xml = c.getresponse().read().decode()
                break
            except Exception:
                if attempt == 4:
                    raise
        keys += re.findall(r"<Key>([^<]+)</Key>", xml)
        m = re.search(r"<NextContinuationToken>([^<]+)</NextContinuationToken>", xml)
        if not m:
            return keys
        token = m.group(1)


_local = threading.local()


def _conn(reset=False):
    # One connection per thread: DNS resolution often hangs here, keep-alive avoids that
    if reset or not hasattr(_local, "c"):
        _local.c = http.client.HTTPSConnection(BUCKET.split("//")[1], timeout=120)
    return _local.c


def fetch(key, dest):
    if dest.exists() and dest.stat().st_size > 0:
        return 0
    dest.parent.mkdir(parents=True, exist_ok=True)
    for attempt in range(5):
        try:
            c = _conn(reset=attempt > 0)
            c.request("GET", "/" + urllib.parse.quote(key))
            r = c.getresponse()
            data = r.read()
            if r.status != 200:
                raise OSError(f"HTTP {r.status} {key}")
            dest.write_bytes(data)
            return len(data)
        except Exception:
            if attempt == 4:
                raise


def main(out):
    out = pathlib.Path(out)
    for run in RUNS:
        keys = [k for k in list_keys(f"bash-only/{run}/")
                if k.endswith(".traj.json") or k.endswith("/report.json")]
        jobs = [(k, out / run / k.split(f"bash-only/{run}/", 1)[1]) for k in keys]
        with cf.ThreadPoolExecutor(16) as ex:
            total = sum(ex.map(lambda j: fetch(*j), jobs))
        n_traj = sum(k.endswith(".traj.json") for k in keys)
        print(f"{run}: {n_traj} trajs, {len(keys) - n_traj} reports, {total / 1e6:.1f} MB neu", flush=True)


if __name__ == "__main__":
    main(sys.argv[1])
