"""Step 2: fetch the history of every repo (for the replay archive, the change rate and the ground truth).

9 requests per repo: metadata, license file, release list, commits to the license file since t0,
last commit up to each of the 5 timepoints. Everything goes into the cache; the script can be resumed.

Usage: uv run --no-project python -I experiments/demo1-research-aging/history.py data/demo1/cache experiments/demo1-research-aging/repos.json [count]
"""
import datetime as dt
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import gh  # noqa: E402

K = json.loads((pathlib.Path(__file__).parent / "config.json").read_text())


def timepoints():
    t0 = dt.datetime.fromisoformat(K["t0"].replace("Z", "+00:00"))
    return [(t0 + dt.timedelta(days=d)).strftime("%Y-%m-%dT%H:%M:%SZ") for d in K["timepoints_days"]]


def releases(repo, cache, pages=5):
    """Releases newest first; further pages until the oldest is before t0 (very active repos)."""
    result = []
    for s in range(1, pages + 1):
        _, page = gh.get(f"/repos/{repo}/releases?" + gh.q(per_page=100, **({"page": s} if s > 1 else {})), cache)
        page = page if isinstance(page, list) else []
        result += page
        if len(page) < 100 or min((r.get("published_at") or "9") for r in page) <= K["t0"]:
            break
    return result


def requests(repo):
    """API paths for one repo, in a fixed order."""
    yield f"/repos/{repo}"
    yield f"/repos/{repo}/license"
    yield f"/repos/{repo}/releases?" + gh.q(per_page=100)
    for t in timepoints():
        yield f"/repos/{repo}/commits?" + gh.q(per_page=1, until=t)


def main(cache, repos_file, count=None):
    repos = json.loads(pathlib.Path(repos_file).read_text())["repos"][: int(count or K["count"])]
    for i, r in enumerate(repos, 1):
        name = r["repo"]
        for path in requests(name):
            gh.get(path, cache)
        releases(name, cache)
        # Commits to the license file since t0 (path from /license, else LICENSE)
        _, lic = gh.get(f"/repos/{name}/license", cache)
        lpath = (lic or {}).get("path") or "LICENSE"
        gh.get(f"/repos/{name}/commits?" + gh.q(path=lpath, since=K["t0"], per_page=5), cache)
        print(f"{i}/{len(repos)} {name}", flush=True)


if __name__ == "__main__":
    main(*sys.argv[1:])
