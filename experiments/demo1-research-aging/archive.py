"""Step 3: build the replay archive (URL × time → response) for `underpin --archive`.

Usage: uv run --no-project python -I experiments/demo1-research-aging/archive.py data/demo1/cache experiments/demo1-research-aging/repos.json data/demo1/archive [count]
Also writes <archive>/uncertain.json: per repo the facts that are not scored in the replay.
"""
import json
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import facts as F  # noqa: E402
import history  # noqa: E402


def main(cache, repos_file, target, count=None):
    target = pathlib.Path(target)
    target.mkdir(parents=True, exist_ok=True)
    repos = json.loads(pathlib.Path(repos_file).read_text())["repos"][: int(count or F.K["count"])]
    index, uncertain = [], {}
    for r in repos:
        name = r["repo"]
        raw = F.raw_data(name, cache)
        for t in history.timepoints():
            resp, unc = F.responses(raw, t)
            uncertain[name] = sorted(set(uncertain.get(name, [])) | unc)
            for kind, fact in (("release", "release"), ("commit", "commit"), ("repo", "stars")):
                file = f"{name.replace('/', '__')}/{t[:10]}/{kind}.json"
                (target / file).parent.mkdir(parents=True, exist_ok=True)
                (target / file).write_text(json.dumps(resp[kind]))
                index.append({"url": F.url(fact, name), "from": t, "file": file})
    (target / "index.jsonl").write_text("".join(json.dumps(e) + "\n" for e in index))
    (target / "uncertain.json").write_text(json.dumps(uncertain, indent=1))
    print(f"{len(repos)} repos, {len(index)} archive entries")


if __name__ == "__main__":
    main(*sys.argv[1:])
