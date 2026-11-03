"""Step 4: record the base facts at t0 mechanically in the replay ledger (claim + cite --json-path).

This script records the facts, not agent A (deviation, see PREREGISTRATION.md): quipu does the fetching
and extraction itself anyway, so A saves ~200 tool calls. A only records conclusions.

Usage: uv run --no-project python -I demo1/record_facts.py <quipu binary> data/demo1/cache demo1/repos.json \
        data/demo1/archive data/demo1/ledger [count]
Writes <ledger>/../facts_t0.json: #n → {repo, fact, value, text}.
"""
import json
import os
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).parent))
import facts as F  # noqa: E402


def quipu(binary, ledger, env, *args):
    r = subprocess.run([binary, "--json", *args], cwd=ledger, env=env, capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"quipu {args}: {r.stderr.strip()} {r.stdout.strip()}")
    return json.loads(r.stdout)


def main(binary, cache, repos_file, archive, ledger, count=None):
    ledger = pathlib.Path(ledger)
    if (ledger / ".quipu").exists():
        sys.exit(f"{ledger} already exists; the replay ledger is created only once")
    ledger.mkdir(parents=True)
    t0 = F.K["t0"]
    env = {**os.environ, "QUIPU_NOW": t0, "QUIPU_ARCHIVE": str(pathlib.Path(archive).resolve()), "QUIPU_AUTHOR": "demo1-facts"}
    subprocess.run([binary, "init", "--replay"], cwd=ledger, check=True, capture_output=True)
    repos = json.loads(pathlib.Path(repos_file).read_text())["repos"][: int(count or F.K["count"])]
    mapping, missing = {}, []
    for r in repos:
        name = r["repo"]
        resp, _ = F.responses(F.raw_data(name, cache), t0)
        w = F.values(resp)
        for fact, (_, path, extra, expiry, template) in F.SCHEMA.items():
            if fact not in w:
                missing.append(f"{name}:{fact}")
                continue
            shown = w[fact].strip('"')
            c = quipu(binary, ledger, env, "claim", template.format(r=name, w=shown), "--topic", f"fact:{fact}")
            nr = f"#{c['nr']}"
            b = quipu(binary, ledger, env, "cite", nr, F.url(fact, name), "--json-path", path, *extra, "--expiry", expiry, "--checker", "other")
            assert b["ok"] is True, b
            mapping[nr] = {"repo": name, "fact": fact, "value": w[fact], "text": template.format(r=name, w=shown)}
    (ledger.parent / "facts_t0.json").write_text(json.dumps(mapping, indent=1, ensure_ascii=False))
    print(f"{len(mapping)} base facts recorded, {len(missing)} not available: {missing[:10]}")


if __name__ == "__main__":
    main(*sys.argv[1:])
