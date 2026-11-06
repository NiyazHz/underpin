"""Evaluate demo 2: hook coverage of the session and the three preregistered changes (see PREREGISTRATION.md).

Every change runs on its own copy of project and ledger: change → status → audit → status.
Ground truth: `truth.json` (committed after the session, before the changes) names the claims that become
false through the break. Neutral and refactoring change no behavior; there all claims are true.

Usage: uv run --no-project python -I experiments/demo2-coding-session/evaluate.py <underpin binary> data/demo2/session experiments/demo2-coding-session/truth.json > experiments/demo2-coding-session/results_tables.md
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).parent
sys.path.insert(0, str(HERE))
import apply_change  # noqa: E402


def underpin(binary, directory, *args):
    env = {**os.environ, "UNDERPIN_AUTHOR": "demo2-evaluation"}
    r = subprocess.run([binary, "--json", *args], cwd=directory, env=env, capture_output=True, text=True)
    if r.returncode != 0:
        raise RuntimeError(f"underpin {args}: {r.stderr.strip()}")
    return json.loads(r.stdout)


def working_copy(project, target):
    """A copy of the recorded project to evaluate. The session was recorded when this project was called quipu, so its
    ledger folder is `.quipu`; the copy gets the new name `.underpin` and the recorded data stay as they are."""
    if target.exists():
        shutil.rmtree(target)
    shutil.copytree(project, target)
    if (target / ".quipu").exists() and not (target / ".underpin").exists():
        (target / ".quipu").rename(target / ".underpin")
    return target


def bash_calls(session):
    """Bash calls according to the session transcript (stream-json) and whether they were allowed to run."""
    calls, denied = {}, set()
    for line in (session / "session.jsonl").read_text().splitlines():
        m = json.loads(line)
        for c in (m.get("message") or {}).get("content") or []:
            if not isinstance(c, dict):
                continue
            if c.get("type") == "tool_use" and c.get("name") == "Bash":
                calls[c["id"]] = c["input"]["command"]
            if c.get("type") == "tool_result" and c.get("is_error") and "permission" in json.dumps(c.get("content"), ensure_ascii=False).lower():
                denied.add(c["tool_use_id"])
    return calls, denied


def main(binary, session, truth_file):
    session = pathlib.Path(session)
    project = working_copy(session / "project", session.parent / "evaluated")
    truth = json.loads(pathlib.Path(truth_file).read_text())
    false_after_break = set(truth["false_after_break"])
    before = {s["nr"]: s for s in underpin(binary, project, "status")}
    end = [json.loads(z) for z in (session / "session.jsonl").read_text().splitlines() if '"type":"result"' in z.replace(" ", "")]

    # The agent wrote its claims in German; the tables show the English translation (originals: claims.json)
    translation = {c["de"]: c["en"] for c in json.loads((HERE / "claims.json").read_text())["claims"].values()}
    english = lambda t: translation.get(t, t)  # noqa: E731

    print("# Demo 2: result tables\n")
    print("Claim texts are English translations of the agent's German originals (`experiments/demo2-coding-session/claims.json`).\n")
    if end:
        e = end[-1]
        print(f"Session: {e.get('num_turns')} turns, {e.get('total_cost_usd')} USD, end: {e.get('subtype')}\n")
    print(f"{len(before)} claims after the session: " + ", ".join(f"{f} {sum(1 for s in before.values() if s['color'] == f)}" for f in ("green", "amber", "grey", "red")) + "\n")

    # Hook coverage: allowed Bash calls against observations in the log
    calls, denied = bash_calls(session)
    log = underpin(binary, project, "log")
    obs = [z for z in log if z["event"].get("kind") == "observation"]
    allowed = {k: v for k, v in calls.items() if k not in denied}
    print("## Hook coverage\n")
    print(f"Bash calls in the transcript: {len(calls)}, denied: {len(denied)}, run: {len(allowed)}. "
          f"Observations in the ledger: {len(obs)}.\n")
    observed = [z["event"].get("command") for z in obs]
    missing = [c for c in allowed.values() if c not in observed]
    if missing:
        print("Not captured: " + "; ".join(f"`{c}`" for c in missing) + "\n")

    print("## Changes\n")
    print("| Change | marked before audit | of these true (false alarm) | audit checks / command evidence | red after audit | green after audit | amber after audit | false but never marked |")
    print("|---|---|---|---|---|---|---|---|")
    everything = underpin(binary, project, "audit", "--all", "--dry-run")
    n_command = sum(1 for b in everything["evidence"] if "derivation" not in b.get("result", ""))
    details = []
    for kind in apply_change.CHANGES:
        copy = session.parent / f"change_{kind}"
        if copy.exists():
            shutil.rmtree(copy)
        shutil.copytree(project, copy)
        apply_change.main(copy, kind)
        s1 = {s["nr"]: s for s in underpin(binary, copy, "status")}
        a = underpin(binary, copy, "audit")
        s2 = {s["nr"]: s for s in underpin(binary, copy, "status")}
        false = false_after_break if kind == "break" else set()
        marked = {n for n, s in s1.items() if s["color"] in ("amber", "red")}
        fa = {n for n in marked if n not in false}
        never = {n for n in false if s1.get(n, {}).get("color") not in ("amber", "red") and s2.get(n, {}).get("color") not in ("amber", "red")}
        color2 = lambda f: sum(1 for n in marked if s2[n]["color"] == f)  # noqa: E731
        print(f"| {kind} | {len(marked)} | {len(fa)} | {a['checked']} / {n_command} | {color2('red')} | {color2('green')} | {color2('amber')} | {len(never)} |")
        details.append((kind, s1, s2, marked, false, a))
    print()
    for kind, s1, s2, marked, false, a in details:
        print(f"### {kind}\n")
        for n in sorted(s1):
            mark = "false" if n in false else "true"
            print(f"- #{n} {s1[n]['color']} → {s2[n]['color']} ({mark}): {english(s1[n]['text'])}")
        unchecked = [b for b in a["evidence"] if not b.get("checked")]
        if unchecked:
            print("\nNot checked: " + "; ".join(f"#{b['nr']}: {b['result']}" for b in unchecked))
        print()


if __name__ == "__main__":
    main(*sys.argv[1:])
