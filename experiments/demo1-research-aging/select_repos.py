"""Step 1: select repos via GitHub search and freeze them (experiments/demo1-research-aging/repos.json).

Usage: uv run --no-project python -I experiments/demo1-research-aging/select_repos.py data/demo1/cache experiments/demo1-research-aging/repos.json
"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import gh  # noqa: E402

K = json.loads((pathlib.Path(__file__).parent / "config.json").read_text())


def main(cache, target):
    status, body = gh.get("/search/repositories?" + gh.q(q=K["search"], sort="stars", order="desc", per_page=100), cache)
    assert status == 200, status
    repos = [{"repo": r["full_name"], "stars_at_selection": r["stargazers_count"], "created": r["created_at"],
              "archived_at_selection": r["archived"]} for r in body["items"]]
    pathlib.Path(target).write_text(json.dumps({"search": K["search"], "fetched": "see cache timestamps", "repos": repos}, indent=1) + "\n")
    print(f"{len(repos)} repos, top {K['count']} for demo 1, up to {K['count_extended']} when extended")
    for r in repos[:5]:
        print(" ", r["repo"], r["stars_at_selection"])


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
