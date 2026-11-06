"""Step 5a/5c: start agent A or B as a pure text run (isolated Claude Code configuration, no tools).

RUNS ONLY AFTER APPROVAL by the author (account usage). Stores the raw response and the token usage.
The prompts (prompt_a.md, prompt_b.md) are English translations; the recorded run used the German originals (see experiments/demo1-research-aging/README.md).

Usage:
  uv run --no-project python -I experiments/demo1-research-aging/agent_run.py a <model> data/demo1/facts_t0.json experiments/demo1-research-aging/conclusions.json [count] [chains]
  uv run --no-project python -I experiments/demo1-research-aging/agent_run.py b <model> experiments/demo1-research-aging/conclusions.json experiments/demo1-research-aging/predicates.py experiments/demo1-research-aging/repos.json [repo count]
"""
import json
import os
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).parent
K = json.loads((HERE / "config.json").read_text())
CONFIG = os.path.expanduser("~/.underpin-spike-claude")


def claude(prompt, model, raw_target):
    env = {**os.environ, "CLAUDE_CONFIG_DIR": CONFIG}
    cmd = ["claude", "-p", "--model", model, "--tools", "", "--setting-sources", "", "--strict-mcp-config",
           "--no-session-persistence", "--output-format", "json"]
    r = subprocess.run(cmd, input=prompt, env=env, capture_output=True, text=True, timeout=1800, cwd="/tmp")
    pathlib.Path(raw_target).write_text(r.stdout)
    if r.returncode != 0:
        sys.exit(f"claude: {r.returncode} {r.stderr[:500]}")
    out = json.loads(r.stdout)
    print("usage:", json.dumps(out.get("usage"), ensure_ascii=False), "cost:", out.get("total_cost_usd"))
    return out["result"]


def template(name):
    """A prompt file without its leading HTML comment (the translation note)."""
    return re.sub(r"\A<!--.*?-->\n", "", (HERE / name).read_text(), flags=re.S)


def main(role, model, *rest):
    if role == "a":
        facts_file, target, *opt = rest
        count, chains = (int(opt[0]) if opt else K["count_conclusions"]), (int(opt[1]) if len(opt) > 1 else K["count_chains"])
        facts = json.loads(pathlib.Path(facts_file).read_text())
        listing = "\n".join(f"{nr}: {v['text']}" for nr, v in facts.items())
        prompt = template("prompt_a.md").replace("{{T0}}", K["t0"][:10]).replace("{{COUNT}}", str(count)) \
            .replace("{{CHAINS}}", str(chains)).replace("{{FACTS}}", listing)
        text = claude(prompt, model, str(target) + ".raw.json")
        concl = json.loads(text)
        pathlib.Path(target).write_text(json.dumps(concl, indent=1, ensure_ascii=False) + "\n")
        print(f"{len(concl)} conclusions in {target}")
    else:
        concl_file, target, repos_file, *opt = rest
        n = int(opt[0]) if opt else K["count"]
        concl = json.loads(pathlib.Path(concl_file).read_text())
        repos = [r["repo"] for r in json.loads(pathlib.Path(repos_file).read_text())["repos"][:n]]
        # B only sees id and text, never the premises, the rule or the ledger
        claims = "\n".join(f"{f['id']}: {f['text']}" for f in concl)
        prompt = template("prompt_b.md").replace("{{REPOS}}", ", ".join(repos)).replace("{{CLAIMS}}", claims)
        code = claude(prompt, model, str(target) + ".raw.json")
        compile(code, str(target), "exec")
        pathlib.Path(target).write_text(code if code.endswith("\n") else code + "\n")
        print(f"predicates in {target}")


if __name__ == "__main__":
    main(*sys.argv[1:])
