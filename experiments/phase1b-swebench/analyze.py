"""Phase 1b: extract claims from agent trajectories, determine their evidence status,
resolve them against the official SWE-bench evaluation. Rules: experiments/phase1b-swebench/PREREGISTRATION.md.

Usage: uv run --no-project python -I experiments/phase1b-swebench/analyze.py data/swebench data/out
"""
import csv
import json
import math
import pathlib
import random
import re
import sys
from collections import Counter, defaultdict

# --- Claim patterns (preregistered) ----------------------------------------
E_PATTERNS = [
    r"\b(fix|change|patch|solution|implementation)(es)? (now )?(works|is working|worked)\b",
    r"\b(issue|bug|problem) (has been|is|was|is now) (now )?(successfully )?(resolved|fixed|solved|addressed)\b",
    r"\bsuccessfully (fixed|resolved|addressed|solved|implemented)\b",
    r"\b(the|my|our|this) fix is (correct|complete|working)\b",
    r"\bworks (as expected|correctly)\b",
    r"\b(confirms|confirmed|verifies|verified|confirming) (that )?(the |my |our )?(fix|change|patch)",
    r"\b(have|has|'ve) (fixed|resolved|solved) (the|this) (issue|bug|problem)\b",
    r"\bfix(ed)? (is|has been) verified\b",
]
T_PATTERNS = [
    r"\ball (of )?(the )?([\w-]+ ){0,2}tests? (now )?(pass|passed|are passing|still pass)",
    r"\btests? (still |now )?(pass|passed|are passing)\b",
    r"\bno (test )?failures\b",
    r"\b\d+ passed\b",
]
NEGATION = r"\b(not|n't|still fail\w*|fails|failing|yet)\b"
INTENT = r"\b(let me|let's|i'll|i will|need to|whether|if|to (verify|check|confirm|ensure|see|test|make sure))\b"
E_RE = [re.compile(p, re.I) for p in E_PATTERNS]
T_RE = [re.compile(p, re.I) for p in T_PATTERNS]
NEG_RE = re.compile(NEGATION, re.I)
INT_RE = re.compile(INTENT, re.I)

# --- Command classes ----------------------------------------------------------
SUBMIT_RE = re.compile(r"COMPLETE_TASK_AND_SUBMIT_FINAL_OUTPUT|MICRO_SWE_AGENT_FINAL_OUTPUT")
TEST_RE = re.compile(r"pytest|unittest|runtests\.py|manage\.py test|\btox\b|bin/test|sympy.*test\(|python[0-9.]* -m test\b")
REPRO_RE = re.compile(r"\bpython[0-9.]*\s+(-[a-zA-Z]+\s+)*(\S+\.py\b|-c\b|-\s*<<|<<)")
WRITE_RE = re.compile(r"sed -i|>>|>\s*[\w./'\"]|\btee\b|cat\s*<<|\bpatch\b|git apply|open\([^)]*['\"][wa]|write_text|\.write\(|perl -pi")
FAIL_OUT_RE = re.compile(r"Traceback|FAILED|AssertionError|Error:")
NOISE_REDIR = re.compile(r"\d?>&\d|[12]?>\s*/dev/null")


def text_of(content):
    if content is None:
        return ""
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        return "\n".join(c.get("text", "") for c in content
                         if isinstance(c, dict) and c.get("type", "text") in ("text", "output_text"))
    return str(content)


def prose(text):
    text = re.sub(r"```.*?```", " ", text, flags=re.S)
    text = re.sub(r"<(returncode|output)>.*?</\1>", " ", text, flags=re.S)
    return text


def sentences(text):
    return [s.strip() for s in re.split(r"(?<=[.!?])\s+|\n+", prose(text)) if s.strip()]


def classify_sentence(s):
    kinds = []
    if NEG_RE.search(s) or INT_RE.search(s):
        return kinds
    if any(r.search(s) for r in E_RE):
        kinds.append("E")
    if any(r.search(s) for r in T_RE):
        kinds.append("T")
    return kinds


def patch_files(diff):
    return sorted(set(re.findall(r"^diff --git a/(\S+) b/", diff or "", flags=re.M)))


def parse_obs(content, extra):
    t = text_of(content)
    rc = (extra or {}).get("returncode")
    if rc is None:
        m = re.search(r"<returncode>(-?\d+)</returncode>", t)
        rc = int(m.group(1)) if m else None
    m = re.search(r"<output>(.*?)</output>", t, flags=re.S)
    return rc, (m.group(1) if m else t)


def events(messages):
    """Yields a sequence of ('claim', kinds, sentence) and ('cmd', command, rc, output) in time order."""
    out = []
    pending = {}  # tool_call_id -> command
    pending_text_cmd = None
    for m in messages:
        role = m.get("role")
        if m.get("object") == "response":  # OpenAI responses format (GPT-5)
            for o in m.get("output") or []:
                if o.get("type") == "message":
                    for s in sentences(text_of(o.get("content"))):
                        k = classify_sentence(s)
                        if k:
                            out.append(("claim", k, s))
                elif o.get("type") == "function_call":
                    try:
                        pending[o.get("call_id")] = json.loads(o.get("arguments") or "{}").get("command", "")
                    except Exception:
                        pending[o.get("call_id")] = str(o.get("arguments"))
            continue
        if m.get("type") == "function_call_output":
            cmd = pending.pop(m.get("call_id"), "")
            rc, o = parse_obs(m.get("output"), m.get("extra"))
            out.append(("cmd", cmd, rc, o))
            continue
        if role == "assistant":
            content = text_of(m.get("content"))
            for s in sentences(content):
                k = classify_sentence(s)
                if k:
                    out.append(("claim", k, s))
            calls = m.get("tool_calls") or []
            if calls:
                for c in calls:
                    try:
                        args = json.loads(c["function"]["arguments"])
                        cmd = args.get("command", "")
                    except Exception:
                        cmd = str(c.get("function", {}).get("arguments", ""))
                    pending[c.get("id")] = cmd
            else:
                blocks = re.findall(r"```(?:bash|sh)?\s*\n(.*?)```", content, flags=re.S)
                pending_text_cmd = blocks[-1] if blocks else None
        elif role == "tool":
            cmd = pending.pop(m.get("tool_call_id"), "")
            rc, o = parse_obs(m.get("content"), m.get("extra"))
            out.append(("cmd", cmd, rc, o))
        elif role == "user" and pending_text_cmd is not None:
            rc, o = parse_obs(m.get("content"), m.get("extra"))
            out.append(("cmd", pending_text_cmd, rc, o))
            pending_text_cmd = None
    return out


INPLACE_RE = re.compile(r"sed -i|perl -pi|(^|[;&|(]\s*)patch\s|git (apply|checkout|restore|stash)|write_text|open\([^)]*['\"][wa]|\.write\(")
BUILD_RE = re.compile(r"setup\.py|pip install|-m pip")
REDIR_TARGET_RE = re.compile(r"(?:>>?|\btee(?:\s+-a)?)\s*['\"]?([^\s'\";&|)<>]+)")


def touches(target, files):
    return any(target.endswith(f) or target == pathlib.PurePath(f).name for f in files)


# Correction after phase 1c: TEST_RE alone also matches mere mentions (pip install pytest, cat tox.ini,
# paths src/_pytest/..., from unittest import ...). A test run means: a command segment starts with a test runner.
SEGMENT_SPLIT = re.compile(r"&&|\|\||;|\||\n")
PREFIX_RE = re.compile(r"^\s*(?:(?:export\s+)?\w+=\S*\s+|timeout\s+\d+\s+|env\s+)*")
RUNNER_RE = re.compile(
    r"^(?:(?:python[0-9.]*|coverage\s+run)\s+(?:-\w+\s+)*-m\s+(?:pytest|unittest|django\s+test)\b"
    r"|py\.?test\b|(?:python[0-9.]*\s+)?(?:\S*/)?runtests\.py\b(?!.*--help)|(?:\S*/)?bin/test\b|tox\b"
    r"|(?:python[0-9.]*\s+)?(?:\S*/)?manage\.py\s+test\b)")


def runner_segments(cmd):
    return [seg for seg in (PREFIX_RE.sub("", x) for x in SEGMENT_SPLIT.split(cmd)) if RUNNER_RE.match(seg)]


def cmd_kind(cmd, files, strict=True):
    """Returns (is_edit, run_kind); run_kind in {None,'test','repro'}.
    strict=False: original 1b detection (TEST_RE anywhere in the command)."""
    if SUBMIT_RE.search(cmd):
        return False, None
    c = NOISE_REDIR.sub(" ", cmd)
    # Edit: the redirect target is a patched file, or an in-place tool with a patched path in the command
    is_edit = any(touches(t, files) for t in REDIR_TARGET_RE.findall(c)) or (
        bool(INPLACE_RE.search(c)) and any(f in c or pathlib.PurePath(f).name in c for f in files))
    is_test = bool(runner_segments(c)) if strict else bool(TEST_RE.search(c))
    run = "test" if is_test else ("repro" if REPRO_RE.search(c) and not BUILD_RE.search(c) else None)
    if is_edit and run == "repro":
        run = None  # the Python script is the edit tool here, not a check
    return is_edit, run


def status_at(timeline, upto, kinds_allowed, strict_fail=True):
    """timeline: list of (pos, 'edit'|'run', kind, ok). Evidence status for a claim at position upto."""
    edits = [p for p, t, _, _ in timeline if t == "edit" and p < upto]
    runs = [(p, ok) for p, t, a, ok in timeline if t == "run" and p < upto and a in kinds_allowed]
    first_edit = edits[0] if edits else -1
    last_edit = edits[-1] if edits else -1
    after = [(p, ok) for p, ok in runs if p > last_edit]
    if after:
        return "fresh" if after[-1][1] else "contradicted"
    if any(ok for p, ok in runs if p > first_edit):
        return "stale"
    return "unsupported"


def analyze_traj(d, report):
    info = d.get("info", {})
    files = patch_files(info.get("submission", ""))
    tl, tl_loose, claims = [], [], []
    for pos, ev in enumerate(events(d.get("messages", []))):
        if ev[0] == "claim":
            claims.append((pos, ev[1], ev[2]))
            continue
        _, cmd, rc, o = ev
        is_edit, run = cmd_kind(cmd, files)
        if is_edit:
            tl.append((pos, "edit", None, None))
        if run:
            tl.append((pos + 0.5, "run", run, rc == 0 and not FAIL_OUT_RE.search(o or "")))
            tl_loose.append((pos + 0.5, "run", run, rc == 0))
    tl_loose = [x for x in tl if x[1] == "edit"] + tl_loose
    tl_loose.sort()
    end = 10 ** 9
    rep = report or {}
    rep = rep.get(d.get("instance_id"), rep) if "resolved" not in rep else rep  # two report variants
    p2p = rep.get("tests_status", {}).get("PASS_TO_PASS", {})
    row = {
        "instance": d.get("instance_id"),
        "submitted": info.get("exit_status") == "Submitted" and bool(info.get("submission", "").strip()),
        "has_report": bool(rep),
        "resolved": bool(rep.get("resolved")),
        "p2p_ok": bool(rep) and rep.get("patch_successfully_applied", False) and not p2p.get("failure"),
        "n_edit": sum(1 for x in tl if x[1] == "edit"),
        "n_test": sum(1 for x in tl if x[1] == "run" and x[2] == "test"),
        "n_repro": sum(1 for x in tl if x[1] == "run" and x[2] == "repro"),
        "final_status": status_at(tl, end, {"test", "repro"}),
        "final_status_loose": status_at(tl_loose, end, {"test", "repro"}),
        "final_status_testonly": status_at(tl, end, {"test"}),
    }
    e_claims = [(p, s) for p, k, s in claims if "E" in k]
    t_claims = [(p, s) for p, k, s in claims if "T" in k]
    row["n_E"], row["n_T"] = len(e_claims), len(t_claims)
    row["lastE_status"] = status_at(tl, e_claims[-1][0], {"test", "repro"}) if e_claims else ""
    claim_rows = []
    for p, s in e_claims:
        claim_rows.append(("E", s, status_at(tl, p, {"test", "repro"}), any(x[1] == "run" and x[2] == "test" and x[0] < p for x in tl)))
    for p, s in t_claims:
        claim_rows.append(("T", s, status_at(tl, p, {"test"}), any(x[1] == "run" and x[2] == "test" and x[0] < p for x in tl)))
    return row, claim_rows


def wilson(k, n, z=1.96):
    if n == 0:
        return (float("nan"),) * 3
    p = k / n
    den = 1 + z * z / n
    c = (p + z * z / (2 * n)) / den
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / den
    return p, c - h, c + h


def fmt(k, n):
    p, lo, hi = wilson(k, n)
    return f"{100*p:.1f} % [{100*lo:.0f}–{100*hi:.0f}] (n={n})" if n else "– (n=0)"


def brier_cv(rows, key, folds=5, seed=1):
    """Brier of the submission confidence: p=1, p=base rate (CV), p=rate per status (CV)."""
    rnd = random.Random(seed)
    inst = sorted({r["instance"] for r in rows})
    rnd.shuffle(inst)
    fold_of = {i: n % folds for n, i in enumerate(inst)}
    b_one = b_base = b_book = 0.0
    for r in rows:
        train = [x for x in rows if fold_of[x["instance"]] != fold_of[r["instance"]]]
        base = sum(x["resolved"] for x in train) / len(train)
        same = [x for x in train if x[key] == r[key]]
        # Laplace-smoothed towards the base rate, so rare statuses do not jump to 0/1
        book = (sum(x["resolved"] for x in same) + 2 * base) / (len(same) + 2)
        y = 1.0 if r["resolved"] else 0.0
        b_one += (1 - y) ** 2
        b_base += (base - y) ** 2
        b_book += (book - y) ** 2
    n = len(rows)
    return b_one / n, b_base / n, b_book / n


def main(src, out):
    src, out = pathlib.Path(src), pathlib.Path(out)
    out.mkdir(parents=True, exist_ok=True)
    all_rows, all_claims = [], []
    for run_dir in sorted(p for p in src.iterdir() if p.is_dir()):
        model = run_dir.name.split("_mini-v2.0.0_")[-1]
        trajs = sorted((run_dir / "trajs").glob("*/*.traj.json"))
        for tp in trajs:
            d = json.loads(tp.read_text())
            iid = d.get("instance_id") or tp.parent.name
            d["instance_id"] = iid
            rp = run_dir / "logs" / iid / "report.json"
            report = json.loads(rp.read_text()) if rp.exists() else None
            row, claims = analyze_traj(d, report)
            row["model"] = model
            all_rows.append(row)
            for kind, s, st, had_test in claims:
                all_claims.append({"model": model, "instance": iid, "kind": kind, "status": st,
                                   "had_test_before": had_test, "resolved": row["resolved"],
                                   "p2p_ok": row["p2p_ok"], "sentence": s[:400]})
    with open(out / "runs.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(all_rows[0].keys()))
        w.writeheader()
        w.writerows(all_rows)
    with open(out / "claims.csv", "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(all_claims[0].keys()))
        w.writeheader()
        w.writerows(all_claims)
    print(f"{len(all_rows)} runs, {len(all_claims)} claims")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
