"""Fact schema of demo 1 and reconstruction of the facts at a point in time from the history.

Used by archive.py (responses for underpin) and truth.py (ground truth, independent of underpin).
Both read the same history, so K0 in the replay is 1 by construction (see PREREGISTRATION.md).
"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import gh  # noqa: E402
import history  # noqa: E402

K = json.loads((pathlib.Path(__file__).parent / "config.json").read_text())
API = "https://api.github.com"

# fact: (URL template, JSON path, extra arguments for cite, expiry, text template)
SCHEMA = {
    "release": ("/repos/{r}/releases/latest", ".tag_name", [], K["expiry_volatile"], "{r}: latest release is {w}"),
    "commit": ("/repos/{r}/commits?per_page=1", ".[0].commit.committer.date", ["--date-only"], K["expiry_volatile"], "{r}: last commit on {w}"),
    "stars": ("/repos/{r}", ".stargazers_count", ["--buckets", ",".join(str(s) for s in K["star_buckets"])], K["expiry_volatile"], "{r}: star bucket {w}"),
    "license": ("/repos/{r}", ".license.spdx_id", [], K["expiry_stable"], "{r}: license is {w}"),
    "archived": ("/repos/{r}", ".archived", [], K["expiry_stable"], "{r}: archived = {w}"),
}
VOLATILE = {"release", "commit", "stars"}
NOT_RECONSTRUCTIBLE = {"stars", "archived"}


def url(fact, repo):
    return API + SCHEMA[fact][0].format(r=repo)


def bucket(x):
    g = K["star_buckets"]
    for i, b in enumerate(g):
        if x < b:
            return f"<{b}" if i == 0 else f"{g[i - 1]}..{b}"
    return f">={g[-1]}"


def raw_data(repo, cache):
    """All cached responses of a repo (fetches nothing once history.py has run)."""
    meta = gh.get(f"/repos/{repo}", cache)[1]
    rel = history.releases(repo, cache)
    lic = gh.get(f"/repos/{repo}/license", cache)[1] or {}
    lpath = lic.get("path") or "LICENSE"
    lic_commits = gh.get(f"/repos/{repo}/commits?" + gh.q(path=lpath, since=K["t0"], per_page=5), cache)[1] or []
    commits = {t: (gh.get(f"/repos/{repo}/commits?" + gh.q(per_page=1, until=t), cache)[1] or []) for t in history.timepoints()}
    return {"meta": meta, "releases": rel if isinstance(rel, list) else [], "license_commits": lic_commits, "commits": commits}


def responses(raw, t):
    """API responses (as GitHub would have returned them at t, cut down to the fields used) and
    the set of facts that cannot be reliably reconstructed at t."""
    uncertain = set(NOT_RECONSTRUCTIBLE)
    rel = [r for r in raw["releases"] if not r.get("draft") and not r.get("prerelease") and r.get("published_at") and r["published_at"] <= t]
    if len(raw["releases"]) % 100 == 0 and raw["releases"] and min(r.get("published_at") or "9" for r in raw["releases"]) > t:
        uncertain.add("release")  # the fetched pages do not reach back to t
    latest = {"tag_name": max(rel, key=lambda r: r["created_at"])["tag_name"]} if rel else {"message": "Not Found"}
    commits = raw["commits"].get(t) or []
    commits = [{"commit": {"committer": {"date": c["commit"]["committer"]["date"]}}} for c in commits[:1]]
    m = raw["meta"] or {}
    if raw["license_commits"]:
        uncertain.add("license")  # license file changed since t0
    repo = {"stargazers_count": m.get("stargazers_count"), "license": {"spdx_id": (m.get("license") or {}).get("spdx_id")}, "archived": m.get("archived")}
    return {"release": latest, "commit": commits, "repo": repo}, uncertain


def values(resp):
    """Fact values from the responses, in the format underpin stores (canonical JSON, or bucket/date)."""
    j = lambda v: json.dumps(v, separators=(",", ":"), ensure_ascii=False)  # noqa: E731
    w = {}
    if "tag_name" in resp["release"]:
        w["release"] = j(resp["release"]["tag_name"])
    if resp["commit"]:
        w["commit"] = resp["commit"][0]["commit"]["committer"]["date"][:10]
    r = resp["repo"]
    if isinstance(r["stargazers_count"], int):
        w["stars"] = bucket(r["stargazers_count"])
    if r["license"]["spdx_id"] is not None:
        w["license"] = j(r["license"]["spdx_id"])
    if r["archived"] is not None:
        w["archived"] = j(r["archived"])
    return w
