"""Step 2b (before t0): estimate the change rate of the volatile facts and from it the expected flips (power).

Release: from the release history over 26 start weeks in the year before t0 (look-back), per distance 14/28/56/84 days.
Commit date: from the 5 replay timepoints (changes with every commit).
Expected flips: number of volatile conclusions × P(input changes) × q, with q = share of changes that actually
overturn the conclusion. q is unknown; reported for q = 0.2 / 0.35 / 0.5.

Usage: uv run --no-project python -I experiments/demo1-research-aging/change_rate.py data/demo1/cache experiments/demo1-research-aging/repos.json [count]
"""
import datetime as dt
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import facts as F  # noqa: E402
import history  # noqa: E402


def newest(rel, t):
    r = [x for x in rel if not x.get("draft") and not x.get("prerelease") and (x.get("published_at") or "9") <= t]
    return max(r, key=lambda x: x["created_at"])["tag_name"] if r else None


def main(cache, repos_file, count=None):
    n = int(count or F.K["count"])
    repos = [r["repo"] for r in json.loads(pathlib.Path(repos_file).read_text())["repos"][:n]]
    t0 = dt.datetime.fromisoformat(F.K["t0"].replace("Z", "+00:00"))
    fmt = lambda d: d.strftime("%Y-%m-%dT%H:%M:%SZ")  # noqa: E731
    dists = [14, 28, 56, 84]
    tally = {a: [0, 0] for a in dists}
    for r in repos:
        rel = history.releases(r, cache)
        for w in range(26):
            s = t0 - dt.timedelta(days=7 * w + 84)
            a0 = newest(rel, fmt(s))
            if a0 is None:
                continue
            for a in dists:
                tally[a][0] += newest(rel, fmt(s + dt.timedelta(days=a))) != a0
                tally[a][1] += 1
    tp = history.timepoints()
    commit = {a: [0, 0] for a in dists}
    for r in repos:
        raw = F.raw_data(r, cache)
        w0 = F.values(F.responses(raw, tp[0])[0]).get("commit")
        for a, t in zip(dists, tp[1:]):
            w = F.values(F.responses(raw, t)[0]).get("commit")
            if w0 and w:
                commit[a][0] += w != w0
                commit[a][1] += 1
    print(f"{len(repos)} repos\n\n| Distance | P(release changes) | P(commit date changes) |\n|---|---|---|")
    for a in dists:
        pr = tally[a][0] / max(tally[a][1], 1)
        pc = commit[a][0] / max(commit[a][1], 1)
        print(f"| {a} days | {pr:.2f} (n={tally[a][1]}) | {pc:.2f} (n={commit[a][1]}) |")
    p8 = (tally[56][0] / max(tally[56][1], 1) + commit[56][0] / max(commit[56][1], 1)) / 2
    print(f"\nExpected flips for 30 volatile conclusions by week 8 (P≈{p8:.2f}): " +
          ", ".join(f"q={q}: {30 * p8 * q:.1f}" for q in (0.2, 0.35, 0.5)))
    print("Rule (preregistration): expectation < 15 ⇒ extend to 80 repos before t0. q = 0.35 is decisive.")


if __name__ == "__main__":
    main(*sys.argv[1:])
